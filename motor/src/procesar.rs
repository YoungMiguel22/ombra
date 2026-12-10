//! Anonimiza un archivo de principio a fin: fotos (caras y texto), vídeos
//! (caras y texto que se siguen + voz) y audios (voz). En vídeos y audios,
//! además, se pitan los datos personales dichos en voz alta. Se hace en dos pasos, `analizar` y
//! `guardar`, para poder revisar entre medias qué se tapa (ver `revision.rs`).
//! El resultado se guarda como `nombre_anonimo.ext`, sin metadatos
//! (ubicación GPS, móvil, fecha...).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::ffmpeg::{self, AudioSalida, CodecVideo, Codificador, LectorFotogramas, ParamsSalida};
use crate::imagen::{miniatura, tapar_zona};
use crate::revision::{Analisis, Clase, Hallazgo, Plan};
use crate::seguimiento::{Seguidor, RELLENO};
use crate::tipos::{
    Caja, Cara, Control, Detectores, Error, Fase, Imagen, Opciones, Precision, PresetVoz, Progreso, Resultado,
};
use crate::transcripcion::{pitar, Palabra, Pitido, FRECUENCIA_WHISPER};
use crate::voz::{anonimizar, FRECUENCIA_VOZ};

/// HEIC/HEIF (iPhone) y AVIF se abren con ffmpeg y se guardan como JPEG.
pub const EXT_IMAGEN: &[&str] = &["jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp", "heic", "heif", "avif"];
/// Los GIF se tratan como vídeos (pueden ser animados) y se guardan como GIF.
pub const EXT_VIDEO: &[&str] =
    &["mp4", "mov", "m4v", "mkv", "avi", "webm", "wmv", "3gp", "mts", "m2ts", "mpg", "mpeg", "gif"];
pub const EXT_AUDIO: &[&str] = &["mp3", "wav", "m4a", "aac", "ogg", "opus", "flac", "wma", "amr"];

/// Los vídeos se analizan a esta resolución máxima (las caras se tapan a resolución completa).
const LADO_ANALISIS: usize = 1280;
/// Lado de los recortes de cada cara que se enseñan al revisar.
pub const LADO_MINIATURA: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Imagen,
    Video,
    Audio,
}

pub fn tipo_de(ruta: &Path) -> Option<Tipo> {
    let e = ruta.extension()?.to_str()?.to_lowercase();
    if EXT_IMAGEN.contains(&e.as_str()) {
        Some(Tipo::Imagen)
    } else if EXT_VIDEO.contains(&e.as_str()) {
        Some(Tipo::Video)
    } else if EXT_AUDIO.contains(&e.as_str()) {
        Some(Tipo::Audio)
    } else {
        None
    }
}

/// ¿Es un resultado nuestro? (para no volver a procesarlo al soltar una carpeta)
pub fn es_resultado(ruta: &Path) -> bool {
    let nombre = ruta.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    nombre.ends_with("_anonimo")
        || nombre.rsplit_once("_anonimo_").is_some_and(|(_, n)| n.chars().all(|c| c.is_ascii_digit()))
}

pub fn ruta_salida(ruta: &Path, carpeta: Option<&Path>, ext: &str) -> Resultado<PathBuf> {
    let base = ruta.file_stem().and_then(|s| s.to_str()).unwrap_or("archivo");
    let dir = carpeta.map(Path::to_path_buf).unwrap_or_else(|| ruta.parent().unwrap_or(Path::new(".")).to_path_buf());
    std::fs::create_dir_all(&dir)?;
    let mut destino = dir.join(format!("{base}_anonimo.{ext}"));
    let mut n = 2;
    while destino.exists() {
        destino = dir.join(format!("{base}_anonimo_{n}.{ext}"));
        n += 1;
    }
    Ok(destino)
}

fn extension(ruta: &Path) -> String {
    ruta.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// Avisa del progreso como mucho ~8 veces por segundo.
pub struct Avisador<'a> {
    emitir: &'a mut dyn FnMut(Progreso),
    ultimo: Option<Instant>,
}

impl<'a> Avisador<'a> {
    pub fn new(emitir: &'a mut dyn FnMut(Progreso)) -> Self {
        Self { emitir, ultimo: None }
    }
    pub fn avisar(&mut self, p: Progreso) {
        let forzar = p.avance <= 0.0 || p.avance >= 1.0 || matches!(p.fase, Fase::Listo);
        if forzar || self.ultimo.is_none_or(|t| t.elapsed().as_millis() > 120) {
            self.ultimo = Some(Instant::now());
            (self.emitir)(p);
        }
    }
}

/// Analiza y guarda de una vez, tapando todo lo que se encuentre.
pub fn procesar_archivo(
    ruta: &Path,
    op: &Opciones,
    detectores: &Detectores,
    emitir: &mut dyn FnMut(Progreso),
    control: &Control,
) -> Resultado<PathBuf> {
    let analisis = analizar(ruta, op, detectores, emitir, control)?;
    guardar(ruta, &analisis, &Plan::default(), op, emitir, control)
}

/// Paso 1: busca las caras y el texto (en vídeos, siguiéndolos) sin guardar nada.
pub fn analizar(
    ruta: &Path,
    op: &Opciones,
    detectores: &Detectores,
    emitir: &mut dyn FnMut(Progreso),
    control: &Control,
) -> Resultado<Analisis> {
    let mut av = Avisador::new(emitir);
    match tipo_de(ruta) {
        Some(Tipo::Imagen) => crate::foto::analizar_foto(ruta, op, detectores, &mut av, control),
        Some(Tipo::Video) => analizar_video(ruta, op, detectores, &mut av, control),
        Some(Tipo::Audio) => analizar_audio(ruta, op, detectores, &mut av, control),
        None => Err(Error::Formato),
    }
}

/// Pasa la voz a texto para encontrar datos personales dichos en voz alta.
fn transcribir(
    ruta: &Path,
    op: &Opciones,
    detectores: &Detectores,
    av: &mut Avisador,
    control: &Control,
) -> Resultado<(Vec<Palabra>, Option<String>)> {
    let Some(t) = detectores.voz.filter(|_| op.pitido != Pitido::Ninguno) else {
        return Ok((Vec::new(), None));
    };
    av.avisar(Progreso::nuevo(Fase::Transcribiendo, 0.0));
    let x = ffmpeg::audio_mono(ruta, FRECUENCIA_WHISPER)?;
    control.comprobar()?;
    t.transcribir(&x, op.idioma_voz.as_deref(), &mut |f| av.avisar(Progreso::nuevo(Fase::Transcribiendo, f)), control)
}

fn analizar_audio(
    ruta: &Path,
    op: &Opciones,
    detectores: &Detectores,
    av: &mut Avisador,
    control: &Control,
) -> Resultado<Analisis> {
    let (palabras, idioma_voz) = transcribir(ruta, op, detectores, av, control)?;
    let quitado =
        ffmpeg::informacion(ruta).map(|i| (i.pistas_audio.saturating_sub(1), i.subtitulos)).unwrap_or_default();
    Ok(Analisis { palabras, idioma_voz, quitado, ..Analisis::solo_audio() })
}

/// La voz anonimizada y con los datos personales pitados (mono, `FRECUENCIA_VOZ`).
fn voz_final(
    ruta: &Path,
    a: &Analisis,
    plan: &Plan,
    op: &Opciones,
    av: &mut Avisador,
    control: &Control,
) -> Resultado<Vec<f32>> {
    av.avisar(Progreso::nuevo(Fase::Voz, 0.0));
    let x = ffmpeg::audio_mono(ruta, FRECUENCIA_VOZ)?;
    control.comprobar()?;
    let mut y =
        anonimizar(&x, FRECUENCIA_VOZ, op.voz, semilla(), &mut |f| av.avisar(Progreso::nuevo(Fase::Voz, f * 0.95)));
    pitar(&mut y, FRECUENCIA_VOZ, &a.tramos_pitido(plan), op.pitido);
    control.comprobar()?;
    Ok(y)
}

/// Un trozo del audio para escucharlo en la revisión, en WAV (mono, 16 bits):
/// tal cual o como quedará (con la voz cambiada y los datos personales pitados).
pub fn escuchar(
    ruta: &Path,
    a: &Analisis,
    plan: &Plan,
    op: &Opciones,
    desde: f64,
    segundos: f64,
    como_queda: bool,
) -> Resultado<Vec<u8>> {
    let desde = desde.max(0.0);
    let segundos = segundos.clamp(0.1, 60.0);
    let x = ffmpeg::audio_mono_tramo(ruta, FRECUENCIA_VOZ, Some((desde, segundos)))?;
    let y = if como_queda {
        // la misma semilla siempre: al repetir un trozo suena igual
        let mut y = anonimizar(&x, FRECUENCIA_VOZ, op.voz, 1.0, &mut |_| {});
        let tramos: Vec<(f64, f64)> = a
            .tramos_pitido(plan)
            .into_iter()
            .map(|(i, f)| ((i - desde).max(0.0), f - desde))
            .filter(|(_, f)| *f > 0.0)
            .collect();
        pitar(&mut y, FRECUENCIA_VOZ, &tramos, op.pitido);
        y
    } else {
        x
    };
    Ok(wav(&y, FRECUENCIA_VOZ))
}

/// WAV PCM de 16 bits, mono.
pub fn wav(x: &[f32], sr: usize) -> Vec<u8> {
    let datos = (x.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + datos as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + datos).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&1u16.to_le_bytes()); // mono
    w.extend_from_slice(&(sr as u32).to_le_bytes());
    w.extend_from_slice(&(sr as u32 * 2).to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&datos.to_le_bytes());
    for v in x {
        w.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    w
}

/// Paso 2: tapa lo que diga el plan, cambia la voz y guarda el resultado.
pub fn guardar(
    ruta: &Path,
    analisis: &Analisis,
    plan: &Plan,
    op: &Opciones,
    emitir: &mut dyn FnMut(Progreso),
    control: &Control,
) -> Resultado<PathBuf> {
    let mut op = op.clone();
    if let Some(e) = plan.efecto {
        op.efecto = e;
    }
    control.comprobar()?;
    // el aviso de "listo" se retiene para añadirle el informe
    let mut fin: Option<Progreso> = None;
    let salida = {
        let mut retener = |p: Progreso| {
            if p.fase == Fase::Listo {
                fin = Some(p);
            } else {
                emitir(p);
            }
        };
        let mut av = Avisador::new(&mut retener);
        match analisis.tipo {
            Tipo::Imagen => crate::foto::guardar_foto(ruta, analisis, plan, &op, &mut av, control),
            Tipo::Video => guardar_video(ruta, analisis, plan, &op, &mut av, control),
            Tipo::Audio => {
                // un vídeo sin imagen se guarda como audio
                let ext = (tipo_de(ruta) == Some(Tipo::Video)).then_some("m4a");
                guardar_audio(ruta, analisis, plan, &op, &mut av, control, ext)
            }
        }?
    };
    let mut fin = fin.unwrap_or_else(|| Progreso::nuevo(Fase::Listo, 1.0));
    fin.salida = Some(salida.clone());
    fin.informe = Some(crate::informe::Informe::crear(ruta, &salida, analisis, plan, &op));
    emitir(fin);
    Ok(salida)
}

// ---------------------------------------------------------------------------
// Vídeos
// ---------------------------------------------------------------------------
fn analizar_video(
    ruta: &Path,
    op: &Opciones,
    detectores: &Detectores,
    av: &mut Avisador,
    control: &Control,
) -> Resultado<Analisis> {
    let det = detectores.caras.ok_or("falta el detector de caras")?;
    let det_texto = detectores.texto.filter(|_| op.texto);
    let info = ffmpeg::informacion(ruta)?;
    let Some(v) = info.video.clone() else {
        // vídeo sin imagen (p. ej. un .mp4 solo de audio)
        return analizar_audio(ruta, op, detectores, av, control);
    };
    let (w, h) = (v.w, v.h);
    let esc = (LADO_ANALISIS as f32 / w.max(h) as f32).min(1.0);
    let wa = (((w as f32 * esc) / 2.0).round() as usize * 2).max(2);
    let ha = (((h as f32 * esc) / 2.0).round() as usize * 2).max(2);
    let (kx, ky) = (w as f32 / wa as f32, h as f32 / ha as f32);

    // buscar caras (en paralelo, varios fotogramas a la vez) y seguirlas
    let hilos = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
    let alta = op.precision == Precision::Alta;
    let mut seguidor = Seguidor::new();
    // el texto se busca unas dos veces por segundo (es más lento) y el
    // seguimiento rellena el resto; ids aparte para no chocar con las caras
    let paso_texto = ((v.fps_num / 2.0).round() as usize).clamp(1, 20);
    let mut seguidor_texto = Seguidor::con(1_000_000, paso_texto + RELLENO, 1);
    // por cada cara, su mejor recorte (el más grande y claro)
    let mut minis: HashMap<u32, (f32, Imagen)> = HashMap::new();
    let mut lector = LectorFotogramas::abrir(ruta, &v.fps, wa, ha, v.hdr)?;
    let mut n = 0usize;
    av.avisar(Progreso::nuevo(Fase::Analizando, 0.0));
    loop {
        control.comprobar()?;
        let mut lote = Vec::with_capacity(hilos * 2);
        while lote.len() < hilos * 2 {
            match lector.siguiente()? {
                Some(f) => lote.push(Imagen { data: f, w: wa, h: ha }),
                None => break,
            }
        }
        if lote.is_empty() {
            break;
        }
        // (caras, texto si toca en este fotograma)
        type Encontrado = Resultado<(Vec<Cara>, Option<Vec<Cara>>)>;
        let primero = n;
        let resultados: Vec<Encontrado> = std::thread::scope(|s| {
            let trozo = lote.len().div_ceil(hilos);
            let trozos: Vec<_> = lote
                .chunks(trozo)
                .enumerate()
                .map(|(t, ims)| {
                    s.spawn(move || {
                        ims.iter()
                            .enumerate()
                            .map(|(k, im)| {
                                let f = primero + t * trozo + k;
                                let caras = det.detectar(im, alta)?;
                                let texto = match det_texto {
                                    Some(dt) if f % paso_texto == 0 => Some(dt.detectar(im, alta)?),
                                    _ => None,
                                };
                                Ok((caras, texto))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            trozos.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
        });
        if resultados.len() != lote.len() {
            return Err(Error::Otro("analizar".into()));
        }
        let original = |c: &Cara| [c.caja[0] * kx, c.caja[1] * ky, c.caja[2] * kx, c.caja[3] * ky];
        for (r, im) in resultados.into_iter().zip(&lote) {
            let (caras, texto) = r?;
            let ids = seguidor.actualizar(n, &caras.iter().map(original).collect::<Vec<Caja>>());
            let mut vistos: Vec<(u32, &Cara)> = ids.into_iter().zip(&caras).collect();
            if let Some(texto) = &texto {
                let ids = seguidor_texto.actualizar(n, &texto.iter().map(original).collect::<Vec<Caja>>());
                vistos.extend(ids.into_iter().zip(texto));
            }
            for (id, c) in vistos {
                let nota = (c.caja[2] - c.caja[0]) * (c.caja[3] - c.caja[1]) * c.puntuacion;
                if minis.get(&id).is_none_or(|(mejor, _)| nota > mejor * 1.15) {
                    if let Some(m) = miniatura(im, c.caja, LADO_MINIATURA) {
                        minis.insert(id, (nota, m));
                    }
                }
            }
            n += 1;
        }
        av.avisar(
            Progreso::nuevo(Fase::Analizando, (n as f32 / v.fotogramas as f32).min(0.99))
                .con_caras(seguidor.num_caras()),
        );
    }
    drop(lector);
    control.comprobar()?;
    let (palabras, idioma_voz) =
        if info.audio { transcribir(ruta, op, detectores, av, control)? } else { (Vec::new(), None) };
    let quitado = (info.pistas_audio.saturating_sub(1), info.subtitulos);
    let caras = seguidor.pistas_completas(n).into_iter().map(|p| (Clase::Cara, p));
    let textos = seguidor_texto.pistas_completas(n).into_iter().map(|p| (Clase::Texto, p));
    let hallazgos = caras
        .chain(textos)
        .map(|(clase, (id, cajas))| Hallazgo { id, clase, cajas, miniatura: minis.remove(&id).map(|(_, m)| m) })
        .collect();
    Ok(Analisis {
        tipo: Tipo::Video,
        w,
        h,
        fotogramas: n,
        fps: v.fps_num,
        hallazgos,
        palabras,
        idioma_voz,
        quitado,
        fps_texto: v.fps.clone(),
        hdr: v.hdr,
        audio: info.audio,
        imagen: None,
    })
}

fn guardar_video(
    ruta: &Path,
    a: &Analisis,
    plan: &Plan,
    op: &Opciones,
    av: &mut Avisador,
    control: &Control,
) -> Resultado<PathBuf> {
    let tapadas = a.tapadas(plan);

    // --- voz ---
    let tmp = std::env::temp_dir().join(format!("ombra-{}-{}", std::process::id(), nanos()));
    std::fs::create_dir_all(&tmp)?;
    let _limpiar = BorrarAlSalir(tmp.clone());
    let pitadas = if op.pitido == Pitido::Ninguno { 0 } else { a.palabras_pitadas(plan).len() };
    let audio = if !a.audio {
        AudioSalida::Ninguno
    } else if op.voz == PresetVoz::Ninguna && pitadas == 0 {
        AudioSalida::Original(ruta.to_path_buf())
    } else {
        let y = voz_final(ruta, a, plan, op, av, control)?;
        let r = tmp.join("voz.f32");
        std::fs::write(&r, ffmpeg::a_bytes(&y))?;
        AudioSalida::Crudo { ruta: r, sr: FRECUENCIA_VOZ }
    };
    control.comprobar()?;

    // --- tapar y guardar ---
    let gif = extension(ruta) == "gif";
    let ext = if gif { "gif" } else { "mp4" };
    let destino = ruta_salida(ruta, op.carpeta_salida.as_deref(), ext)?;
    let parcial = destino.with_extension(format!("parcial.{ext}"));
    // primero la tarjeta gráfica (si se quiere y la hay); si falla, la CPU
    let mut codecs = Vec::new();
    if op.gpu && !gif {
        codecs.extend(ffmpeg::codec_gpu());
    }
    codecs.push(CodecVideo::X264);
    let mut ultimo_error = None;
    let mut usado = None;
    for codec in codecs {
        let params = ParamsSalida { codec, calidad: op.calidad, gif };
        match tapar_y_codificar(ruta, a, plan, op, &params, &audio, &parcial, av, control, tapadas) {
            Ok(()) => {
                usado = Some(codec);
                break;
            }
            Err(Error::Cancelado) => {
                let _ = std::fs::remove_file(&parcial);
                return Err(Error::Cancelado);
            }
            Err(e) => {
                let _ = std::fs::remove_file(&parcial);
                ultimo_error = Some(e);
            }
        }
    }
    let Some(usado) = usado else {
        return Err(ultimo_error.unwrap_or_else(|| Error::Guardar("vídeo".into())));
    };
    std::fs::rename(&parcial, &destino)?;
    let mut fin = Progreso::nuevo(Fase::Listo, 1.0).con_caras(tapadas).con_palabras(pitadas);
    fin.quitado = Some(a.quitado);
    fin.codificador = Some(if gif { "gif".into() } else { usado.nombre().into() });
    fin.salida = Some(destino.clone());
    av.avisar(fin);
    Ok(destino)
}

/// Lee el vídeo, tapa lo que diga el plan en cada fotograma y lo comprime en `parcial`.
#[allow(clippy::too_many_arguments)]
fn tapar_y_codificar(
    ruta: &Path,
    a: &Analisis,
    plan: &Plan,
    op: &Opciones,
    params: &ParamsSalida,
    audio: &AudioSalida,
    parcial: &Path,
    av: &mut Avisador,
    control: &Control,
    tapadas: usize,
) -> Resultado<()> {
    let (w, h) = (a.w, a.h);
    let mut cod = Codificador::crear(parcial, w, h, &a.fps_texto, audio, params)?;
    let mut lector = LectorFotogramas::abrir(ruta, &a.fps_texto, w, h, a.hdr)?;
    let mut f = 0usize;
    av.avisar(Progreso::nuevo(Fase::Guardando, 0.0).con_caras(tapadas));
    while let Some(datos) = lector.siguiente()? {
        control.comprobar()?;
        let mut im = Imagen { data: datos, w, h };
        for (c, forma) in a.cajas_en(f, plan) {
            tapar_zona(&mut im, c, forma, op.efecto, 1.0);
        }
        cod.escribir(&im.data)?;
        f += 1;
        av.avisar(
            Progreso::nuevo(Fase::Guardando, (f as f32 / a.fotogramas.max(1) as f32).min(0.99)).con_caras(tapadas),
        );
    }
    control.comprobar()?;
    cod.terminar()
}

// ---------------------------------------------------------------------------
// Audios
// ---------------------------------------------------------------------------
fn guardar_audio(
    ruta: &Path,
    a: &Analisis,
    plan: &Plan,
    op: &Opciones,
    av: &mut Avisador,
    control: &Control,
    ext_forzada: Option<&str>,
) -> Resultado<PathBuf> {
    let y = voz_final(ruta, a, plan, op, av, control)?;
    let pitadas = if op.pitido == Pitido::Ninguno { 0 } else { a.palabras_pitadas(plan).len() };
    let ext = ext_forzada.map(str::to_string).unwrap_or_else(|| extension(ruta));
    let ext_salida =
        if ["wav", "mp3", "flac", "ogg", "opus", "m4a"].contains(&ext.as_str()) { ext } else { "m4a".into() };
    let destino = ruta_salida(ruta, op.carpeta_salida.as_deref(), &ext_salida)?;
    av.avisar(Progreso::nuevo(Fase::Guardando, 0.97));
    ffmpeg::guardar_audio(&destino, &y, FRECUENCIA_VOZ, op.calidad)?;
    let mut fin = Progreso::nuevo(Fase::Listo, 1.0).con_palabras(pitadas);
    fin.quitado = Some(a.quitado);
    fin.salida = Some(destino.clone());
    av.avisar(fin);
    Ok(destino)
}

fn nanos() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

/// Semilla distinta en cada archivo para la variación de la voz.
fn semilla() -> f64 {
    (nanos() % 1_000_000) as f64 / 1000.0
}

struct BorrarAlSalir(PathBuf);

impl Drop for BorrarAlSalir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
