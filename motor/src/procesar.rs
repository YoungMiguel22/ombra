//! Anonimiza un archivo de principio a fin: fotos (caras), vídeos (caras que
//! se siguen + voz) y audios (voz). Se hace en dos pasos, `analizar` y
//! `guardar`, para poder revisar entre medias qué se tapa (ver `revision.rs`).
//! El resultado se guarda como `nombre_anonimo.ext`, sin metadatos
//! (ubicación GPS, móvil, fecha...).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::ffmpeg::{self, AudioSalida, Codificador, LectorFotogramas};
use crate::imagen::{bloques_para, miniatura, tapar};
use crate::revision::{Analisis, CaraHallada, Plan};
use crate::seguimiento::Seguidor;
use crate::tipos::{
    Caja, Cara, Control, Detector, Error, Fase, Imagen, Opciones, Precision, PresetVoz, Progreso, Resultado,
};
use crate::voz::{anonimizar, FRECUENCIA_VOZ};

pub const EXT_IMAGEN: &[&str] = &["jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp"];
pub const EXT_VIDEO: &[&str] = &["mp4", "mov", "m4v", "mkv", "avi", "webm", "wmv", "3gp", "mts", "m2ts", "mpg", "mpeg"];
pub const EXT_AUDIO: &[&str] = &["mp3", "wav", "m4a", "aac", "ogg", "opus", "flac", "wma", "amr"];

/// Los vídeos se analizan a esta resolución máxima (las caras se tapan a resolución completa).
const LADO_ANALISIS: usize = 1280;
/// Lado de los recortes de cada cara que se enseñan al revisar.
pub const LADO_MINIATURA: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    detector: Option<&dyn Detector>,
    emitir: &mut dyn FnMut(Progreso),
    control: &Control,
) -> Resultado<PathBuf> {
    let analisis = analizar(ruta, op, detector, emitir, control)?;
    guardar(ruta, &analisis, &Plan::default(), op, emitir, control)
}

/// Paso 1: busca las caras (en vídeos, siguiéndolas) sin guardar nada.
pub fn analizar(
    ruta: &Path,
    op: &Opciones,
    detector: Option<&dyn Detector>,
    emitir: &mut dyn FnMut(Progreso),
    control: &Control,
) -> Resultado<Analisis> {
    let mut av = Avisador::new(emitir);
    match tipo_de(ruta) {
        Some(Tipo::Imagen) => crate::foto::analizar_foto(ruta, detector.ok_or("falta el detector")?, &mut av, control),
        Some(Tipo::Video) => analizar_video(ruta, op, detector.ok_or("falta el detector")?, &mut av, control),
        Some(Tipo::Audio) => Ok(Analisis::solo_audio()),
        None => Err(Error::Formato),
    }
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
    let mut av = Avisador::new(emitir);
    let mut op = op.clone();
    if let Some(e) = plan.efecto {
        op.efecto = e;
    }
    control.comprobar()?;
    match analisis.tipo {
        Tipo::Imagen => crate::foto::guardar_foto(ruta, analisis, plan, &op, &mut av, control),
        Tipo::Video => guardar_video(ruta, analisis, plan, &op, &mut av, control),
        Tipo::Audio => {
            // un vídeo sin imagen se guarda como audio
            let ext = (tipo_de(ruta) == Some(Tipo::Video)).then_some("m4a");
            procesar_audio(ruta, &op, &mut av, control, ext)
        }
    }
}

// ---------------------------------------------------------------------------
// Vídeos
// ---------------------------------------------------------------------------
fn analizar_video(
    ruta: &Path,
    op: &Opciones,
    det: &dyn Detector,
    av: &mut Avisador,
    control: &Control,
) -> Resultado<Analisis> {
    let info = ffmpeg::informacion(ruta)?;
    let Some(v) = info.video.clone() else {
        // vídeo sin imagen (p. ej. un .mp4 solo de audio)
        return Ok(Analisis::solo_audio());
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
    // por cada cara, su mejor recorte (el más grande y claro)
    let mut minis: HashMap<u32, (f32, Imagen)> = HashMap::new();
    let mut lector = LectorFotogramas::abrir(ruta, &v.fps, wa, ha)?;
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
        let resultados: Vec<Resultado<Vec<Cara>>> = std::thread::scope(|s| {
            let trozos: Vec<_> = lote
                .chunks(lote.len().div_ceil(hilos))
                .map(|trozo| s.spawn(move || trozo.iter().map(|im| det.detectar(im, alta)).collect::<Vec<_>>()))
                .collect();
            trozos.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
        });
        if resultados.len() != lote.len() {
            return Err(Error::Otro("analizar".into()));
        }
        for (r, im) in resultados.into_iter().zip(&lote) {
            let caras = r?;
            let cajas: Vec<Caja> =
                caras.iter().map(|c| [c.caja[0] * kx, c.caja[1] * ky, c.caja[2] * kx, c.caja[3] * ky]).collect();
            let ids = seguidor.actualizar(n, &cajas);
            for (c, id) in caras.iter().zip(ids) {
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
    let caras = seguidor
        .pistas_completas(n)
        .into_iter()
        .map(|(id, cajas)| CaraHallada { id, cajas, miniatura: minis.remove(&id).map(|(_, m)| m) })
        .collect();
    Ok(Analisis {
        tipo: Tipo::Video,
        w,
        h,
        fotogramas: n,
        fps: v.fps_num,
        caras,
        fps_texto: v.fps.clone(),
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
    let (w, h) = (a.w, a.h);
    let tapadas = a.tapadas(plan);

    // --- voz ---
    let tmp = std::env::temp_dir().join(format!("ombra-{}-{}", std::process::id(), nanos()));
    std::fs::create_dir_all(&tmp)?;
    let _limpiar = BorrarAlSalir(tmp.clone());
    let audio = if !a.audio {
        AudioSalida::Ninguno
    } else if op.voz == PresetVoz::Ninguna {
        AudioSalida::Original(ruta.to_path_buf())
    } else {
        av.avisar(Progreso::nuevo(Fase::Voz, 0.0));
        let x = ffmpeg::audio_mono(ruta, FRECUENCIA_VOZ)?;
        control.comprobar()?;
        let y = anonimizar(&x, FRECUENCIA_VOZ, op.voz, semilla(), &mut |f| av.avisar(Progreso::nuevo(Fase::Voz, f)));
        let r = tmp.join("voz.f32");
        std::fs::write(&r, ffmpeg::a_bytes(&y))?;
        AudioSalida::Crudo { ruta: r, sr: FRECUENCIA_VOZ }
    };
    control.comprobar()?;

    // --- tapar y guardar ---
    let destino = ruta_salida(ruta, op.carpeta_salida.as_deref(), "mp4")?;
    let parcial = destino.with_extension("parcial.mp4");
    let resultado = (|| -> Resultado<()> {
        let mut cod = Codificador::crear(&parcial, w, h, &a.fps_texto, &audio)?;
        let mut lector = LectorFotogramas::abrir(ruta, &a.fps_texto, w, h)?;
        let mut f = 0usize;
        av.avisar(Progreso::nuevo(Fase::Guardando, 0.0).con_caras(tapadas));
        while let Some(datos) = lector.siguiente()? {
            control.comprobar()?;
            let mut im = Imagen { data: datos, w, h };
            for c in a.cajas_en(f, plan) {
                tapar(&mut im, c, op.efecto, bloques_para(c));
            }
            cod.escribir(&im.data)?;
            f += 1;
            av.avisar(
                Progreso::nuevo(Fase::Guardando, (f as f32 / a.fotogramas.max(1) as f32).min(0.99)).con_caras(tapadas),
            );
        }
        control.comprobar()?;
        cod.terminar()
    })();
    if let Err(e) = resultado {
        let _ = std::fs::remove_file(&parcial);
        return Err(e);
    }
    std::fs::rename(&parcial, &destino)?;
    let mut fin = Progreso::nuevo(Fase::Listo, 1.0).con_caras(tapadas);
    fin.salida = Some(destino.clone());
    av.avisar(fin);
    Ok(destino)
}

// ---------------------------------------------------------------------------
// Audios
// ---------------------------------------------------------------------------
fn procesar_audio(
    ruta: &Path,
    op: &Opciones,
    av: &mut Avisador,
    control: &Control,
    ext_forzada: Option<&str>,
) -> Resultado<PathBuf> {
    av.avisar(Progreso::nuevo(Fase::Voz, 0.0));
    let x = ffmpeg::audio_mono(ruta, FRECUENCIA_VOZ)?;
    control.comprobar()?;
    let y = anonimizar(&x, FRECUENCIA_VOZ, op.voz, semilla(), &mut |f| av.avisar(Progreso::nuevo(Fase::Voz, f * 0.95)));
    control.comprobar()?;
    let ext = ext_forzada.map(str::to_string).unwrap_or_else(|| extension(ruta));
    let ext_salida =
        if ["wav", "mp3", "flac", "ogg", "opus", "m4a"].contains(&ext.as_str()) { ext } else { "m4a".into() };
    let destino = ruta_salida(ruta, op.carpeta_salida.as_deref(), &ext_salida)?;
    av.avisar(Progreso::nuevo(Fase::Guardando, 0.97));
    ffmpeg::guardar_audio(&destino, &y, FRECUENCIA_VOZ)?;
    let mut fin = Progreso::nuevo(Fase::Listo, 1.0);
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
