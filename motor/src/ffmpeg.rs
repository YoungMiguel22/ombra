//! Lectura y escritura de vídeo y audio con ffmpeg.
//!
//! ffmpeg va incluido junto al programa como `ombra-ffmpeg` (para no
//! chocar con un ffmpeg instalado en el sistema). Se puede forzar otro con la
//! variable de entorno `OMBRA_FFMPEG`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

use crate::tipos::{Calidad, Error, Resultado};

pub fn ruta_ffmpeg() -> PathBuf {
    if let Some(p) = std::env::var_os("OMBRA_FFMPEG") {
        return PathBuf::from(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let junto = dir.join(format!("ombra-ffmpeg{}", std::env::consts::EXE_SUFFIX));
            if junto.exists() {
                return junto;
            }
        }
    }
    PathBuf::from("ffmpeg")
}

/// ffprobe (lee la información de los archivos): `OMBRA_FFPROBE`, junto al
/// programa como `ombra-ffprobe`, junto a ffmpeg o el del sistema.
pub fn ruta_ffprobe() -> PathBuf {
    if let Some(p) = std::env::var_os("OMBRA_FFPROBE") {
        return PathBuf::from(p);
    }
    let sufijo = std::env::consts::EXE_SUFFIX;
    let mut sitios = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            sitios.push(dir.join(format!("ombra-ffprobe{sufijo}")));
        }
    }
    // junto al ffmpeg que se usa (p. ej. OMBRA_FFMPEG=.../ombra-ffmpeg-<triple>)
    let ffmpeg = ruta_ffmpeg();
    if let (Some(dir), Some(nombre)) = (ffmpeg.parent(), ffmpeg.file_name().and_then(|n| n.to_str())) {
        sitios.push(dir.join(nombre.replacen("ffmpeg", "ffprobe", 1)));
    }
    sitios.into_iter().find(|p| p.is_file()).unwrap_or_else(|| PathBuf::from("ffprobe"))
}

/// Comando ffmpeg que no abre ventanas de consola en Windows.
pub fn comando() -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(ruta_ffmpeg());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// Recoge stderr en segundo plano (si no, ffmpeg podría bloquearse).
fn recoger_stderr(child: &mut Child) -> (Arc<Mutex<String>>, Option<JoinHandle<()>>) {
    let texto = Arc::new(Mutex::new(String::new()));
    let hilo = child.stderr.take().map(|mut err| {
        let t = texto.clone();
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            *t.lock().unwrap() = s;
        })
    });
    (texto, hilo)
}

fn ultimas_lineas(s: &str) -> String {
    let l: Vec<&str> = s.trim().lines().collect();
    l[l.len().saturating_sub(3)..].join(" ")
}

pub fn ejecutar(args: &[&str], entrada: Option<&[u8]>) -> Resultado<Vec<u8>> {
    let mut child = comando()
        .args(args)
        .stdin(if entrada.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::SinFfmpeg(e.to_string()))?;
    let (err, hilo_err) = recoger_stderr(&mut child);
    // escribir la entrada en otro hilo para no bloquearse con la salida
    let escritor = match (entrada, child.stdin.take()) {
        (Some(d), Some(mut stdin)) => {
            let d = d.to_vec();
            Some(std::thread::spawn(move || {
                let _ = stdin.write_all(&d);
            }))
        }
        _ => None,
    };
    let mut salida = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        out.read_to_end(&mut salida)?;
    }
    if let Some(h) = escritor {
        let _ = h.join();
    }
    let estado = child.wait()?;
    if let Some(h) = hilo_err {
        let _ = h.join();
    }
    if !estado.success() {
        return Err(Error::Otro(ultimas_lineas(&err.lock().unwrap())));
    }
    Ok(salida)
}

// ---------------------------------------------------------------------------
// Información del archivo (leyendo lo que ffmpeg escribe al abrirlo)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq)]
pub struct InfoVideo {
    /// ya girados según la rotación del móvil
    pub w: usize,
    pub h: usize,
    /// fotogramas por segundo, como texto para el filtro fps (p. ej. "29.97")
    pub fps: String,
    pub fps_num: f64,
    /// estimado (para la barra de progreso)
    pub fotogramas: usize,
    /// HDR (HLG o PQ, como los vídeos del iPhone): se pasa a colores normales al leerlo
    pub hdr: bool,
}

/// Transferencias HDR: HLG (iPhone, Android, Dolby Vision 8.4) y PQ (HDR10).
fn es_hdr(transferencia: &str) -> bool {
    matches!(transferencia, "arib-std-b67" | "smpte2084")
}

/// Filtro para reescalar a w x h. En HDR, además, pasa los colores a SDR (BT.709)
/// comprimiendo con suavidad las luces altas en vez de quemarlas.
pub(crate) fn escala(w: usize, h: usize, hdr: bool) -> String {
    let color =
        if hdr { ":out_primaries=bt709:out_transfer=bt709:out_color_matrix=bt709:intent=perceptual" } else { "" };
    format!("scale={w}:{h}:flags=area{color}")
}

#[derive(Clone, Debug, PartialEq)]
pub struct InfoMedio {
    pub video: Option<InfoVideo>,
    pub audio: bool,
    pub duracion: f64,
    /// pistas de audio (solo se conserva la primera)
    pub pistas_audio: usize,
    /// pistas de subtítulos (no se conservan: pueden contener nombres)
    pub subtitulos: usize,
}

/// Información del archivo: con ffprobe (JSON) y, si no está o falla, leyendo
/// lo que escribe `ffmpeg -i`.
pub fn informacion(ruta: &Path) -> Resultado<InfoMedio> {
    if let Some(info) = informacion_ffprobe(ruta) {
        return Ok(info);
    }
    informacion_texto(ruta)
}

fn informacion_ffprobe(ruta: &Path) -> Option<InfoMedio> {
    let info = analizar_ffprobe(&ffprobe_json(ruta)?)?;
    (info.video.is_some() || info.audio).then_some(info)
}

/// Lo que dice ffprobe del archivo (formato, pistas y capítulos), en JSON.
pub fn ffprobe_json(ruta: &Path) -> Option<String> {
    #[allow(unused_mut)]
    let mut c = Command::new(ruta_ffprobe());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams", "-show_chapters"])
        .arg(ruta)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Interpreta el JSON de `ffprobe -show_format -show_streams` (separado para poder probarlo).
pub fn analizar_ffprobe(json: &str) -> Option<InfoMedio> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let num = |x: &serde_json::Value| -> Option<f64> { x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())) };
    // "30000/1001" -> 29.97
    let fraccion = |s: &str| -> Option<f64> {
        let (a, b) = s.split_once('/').unwrap_or((s, "1"));
        let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
        (a > 0.0 && b > 0.0).then_some(a / b)
    };
    let mut duracion = num(&v["format"]["duration"]).unwrap_or(0.0);
    let (mut pistas_audio, mut subtitulos) = (0, 0);
    let mut video = None;
    for st in v["streams"].as_array()? {
        match st["codec_type"].as_str() {
            Some("audio") => pistas_audio += 1,
            Some("subtitle") => subtitulos += 1,
            Some("video") if video.is_none() && st["disposition"]["attached_pic"].as_i64() != Some(1) => {
                let (Some(mut w), Some(mut h)) = (st["width"].as_u64(), st["height"].as_u64()) else { continue };
                // giro del móvil: "displaymatrix" (nuevo) o la etiqueta "rotate" (antiguo)
                let giro = st["side_data_list"]
                    .as_array()
                    .and_then(|l| l.iter().find_map(|d| num(&d["rotation"])))
                    .or_else(|| num(&st["tags"]["rotate"]))
                    .unwrap_or(0.0);
                if (giro.abs().round() as i64) % 180 == 90 {
                    std::mem::swap(&mut w, &mut h);
                }
                let texto_fps = [&st["avg_frame_rate"], &st["r_frame_rate"]]
                    .into_iter()
                    .filter_map(|x| x.as_str())
                    .find(|s| fraccion(s).is_some_and(|f| f > 0.0 && f < 1000.0));
                let (fps, fps_num) = match texto_fps {
                    Some(t) => (t.to_string(), fraccion(t).unwrap_or(30.0)),
                    None => ("30".to_string(), 30.0),
                };
                if duracion <= 0.0 {
                    duracion = num(&st["duration"]).unwrap_or(0.0);
                }
                let fotogramas = st["nb_frames"]
                    .as_str()
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|n| *n > 0)
                    .unwrap_or(((duracion * fps_num).round() as usize).max(1));
                let hdr = st["color_transfer"].as_str().is_some_and(es_hdr);
                video = Some(InfoVideo { w: w as usize, h: h as usize, fps, fps_num, fotogramas, hdr });
            }
            _ => {}
        }
    }
    Some(InfoMedio { video, audio: pistas_audio > 0, duracion, pistas_audio, subtitulos })
}

fn informacion_texto(ruta: &Path) -> Resultado<InfoMedio> {
    let out = comando()
        .arg("-hide_banner")
        .arg("-i")
        .arg(ruta)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| Error::SinFfmpeg(e.to_string()))?;
    let texto = String::from_utf8_lossy(&out.stderr);
    let info = analizar_info(&texto);
    if info.video.is_none() && !info.audio {
        return Err(Error::Abrir(ultimas_lineas(&texto)));
    }
    Ok(info)
}

/// Interpreta la salida de `ffmpeg -i` (separado para poder probarlo).
pub fn analizar_info(texto: &str) -> InfoMedio {
    let mut duracion = 0.0;
    let mut audio = false;
    let mut pistas_audio = 0;
    let mut subtitulos = 0;
    let mut video: Option<(usize, usize, f64)> = None;
    let mut hdr = false;
    let mut rotacion = 0.0f64;
    let mut en_video = false;

    for linea in texto.lines() {
        let l = linea.trim();
        if let Some(resto) = l.strip_prefix("Duration:") {
            let t = resto.split(',').next().unwrap_or("").trim();
            let partes: Vec<f64> = t.split(':').filter_map(|p| p.parse().ok()).collect();
            if partes.len() == 3 {
                duracion = partes[0] * 3600.0 + partes[1] * 60.0 + partes[2];
            }
        } else if l.starts_with("Stream #") {
            en_video = false;
            if l.contains(": Audio:") {
                audio = true;
                pistas_audio += 1;
            } else if l.contains(": Subtitle:") {
                subtitulos += 1;
            } else if l.contains(": Video:") && !l.contains("attached pic") && video.is_none() {
                let mut dims = None;
                let mut fps = None;
                let palabras: Vec<&str> =
                    l.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()).collect();
                for (k, p) in palabras.iter().enumerate() {
                    if dims.is_none() {
                        if let Some((a, b)) = p.split_once('x') {
                            if a.len() >= 2 && b.len() >= 2 {
                                if let (Ok(w), Ok(h)) = (a.parse::<usize>(), b.parse::<usize>()) {
                                    dims = Some((w, h));
                                }
                            }
                        }
                    }
                    if (*p == "fps" || (*p == "tbr" && fps.is_none())) && k > 0 {
                        if let Some(v) = numero_ffmpeg(palabras[k - 1]) {
                            fps = Some(v);
                        }
                    }
                }
                if let Some((w, h)) = dims {
                    // "yuv420p10le(tv, bt2020nc/bt2020/arib-std-b67)"
                    hdr = palabras.iter().any(|p| p.split(['/', '(', ')']).any(es_hdr));
                    video = Some((w, h, fps.unwrap_or(30.0)));
                    en_video = true;
                }
            }
        } else if en_video {
            // ffmpeg 5+: "displaymatrix: rotation of -90.00 degrees"; antiguos: "rotate : 90"
            if let Some(pos) = l.find("rotation of") {
                if let Some(v) = l[pos + 11..].split_whitespace().next().and_then(|s| s.parse::<f64>().ok()) {
                    rotacion = v;
                }
            } else if let Some(resto) = l.strip_prefix("rotate") {
                if let Ok(v) = resto.trim_start_matches([' ', ':']).trim().parse::<f64>() {
                    rotacion = v;
                }
            }
        }
    }

    let video = video.map(|(mut w, mut h, mut fps_num)| {
        if (rotacion.abs().round() as i64) % 180 == 90 {
            std::mem::swap(&mut w, &mut h);
        }
        if !(fps_num > 0.0 && fps_num < 1000.0) {
            fps_num = 30.0;
        }
        let fps = format!("{fps_num}");
        let fotogramas = ((duracion * fps_num).round() as usize).max(1);
        InfoVideo { w, h, fps, fps_num, fotogramas, hdr }
    });
    InfoMedio { video, audio, duracion, pistas_audio, subtitulos }
}

/// "29.97" -> 29.97, "30k" -> 30000
fn numero_ffmpeg(s: &str) -> Option<f64> {
    if let Some(n) = s.strip_suffix('k') {
        return n.parse::<f64>().ok().map(|v| v * 1000.0);
    }
    s.parse().ok()
}

// ---------------------------------------------------------------------------
// Fotogramas
// ---------------------------------------------------------------------------
/// Decodifica fotogramas RGB a fps constante, reescalados a w x h.
pub struct LectorFotogramas {
    child: Child,
    stdout: ChildStdout,
    tam: usize,
    err: Arc<Mutex<String>>,
}

impl LectorFotogramas {
    pub fn abrir(ruta: &Path, fps: &str, w: usize, h: usize, hdr: bool) -> Resultado<Self> {
        Self::con_formato(ruta, fps, w, h, hdr, "rgb24", 3)
    }

    /// Igual, pero en escala de grises (1 byte por píxel).
    pub fn abrir_gris(ruta: &Path, fps: &str, w: usize, h: usize, hdr: bool) -> Resultado<Self> {
        Self::con_formato(ruta, fps, w, h, hdr, "gray", 1)
    }

    fn con_formato(ruta: &Path, fps: &str, w: usize, h: usize, hdr: bool, pix: &str, bytes: usize) -> Resultado<Self> {
        let mut child = comando()
            .args(["-v", "error", "-i"])
            .arg(ruta)
            .args(["-map", "0:v:0", "-vf"])
            .arg(format!("fps={fps},{}", escala(w, h, hdr)))
            .args(["-f", "rawvideo", "-pix_fmt", pix, "pipe:1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::SinFfmpeg(e.to_string()))?;
        let (err, _) = recoger_stderr(&mut child);
        let stdout = child.stdout.take().ok_or_else(|| Error::SinFfmpeg("stdout".into()))?;
        Ok(Self { child, stdout, tam: w * h * bytes, err })
    }

    /// Siguiente fotograma (None al terminar).
    pub fn siguiente(&mut self) -> Resultado<Option<Vec<u8>>> {
        let mut buf = vec![0u8; self.tam];
        let mut leido = 0;
        while leido < self.tam {
            let n = self.stdout.read(&mut buf[leido..])?;
            if n == 0 {
                break;
            }
            leido += n;
        }
        if leido == self.tam {
            return Ok(Some(buf));
        }
        let estado = self.child.wait()?;
        if !estado.success() {
            let e = self.err.lock().unwrap().clone();
            return Err(Error::Abrir(ultimas_lineas(&e)));
        }
        Ok(None)
    }
}

impl Drop for LectorFotogramas {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Un solo fotograma del vídeo en el segundo `t`, reescalado a w x h (para la revisión).
pub fn fotograma(ruta: &Path, t: f64, w: usize, h: usize, hdr: bool) -> Resultado<Vec<u8>> {
    let tam = w * h * 3;
    // cerca del final la duración es aproximada: si no sale nada, se prueba un poco antes
    for atras in [0.0, 0.5, 2.0] {
        let ts = format!("{:.3}", (t - atras).max(0.0));
        let out = comando()
            .args(["-v", "error", "-ss", &ts, "-i"])
            .arg(ruta)
            .args(["-map", "0:v:0", "-frames:v", "1", "-vf"])
            .arg(escala(w, h, hdr))
            .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"])
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| Error::SinFfmpeg(e.to_string()))?;
        if out.stdout.len() >= tam {
            return Ok(out.stdout[..tam].to_vec());
        }
        if !out.status.success() {
            return Err(Error::Abrir(ultimas_lineas(&String::from_utf8_lossy(&out.stderr))));
        }
    }
    Err(Error::Abrir("sin fotograma".into()))
}

/// Audio de entrada del codificador.
pub enum AudioSalida {
    Ninguno,
    Original(PathBuf),
    /// float32 mono crudo en disco
    Crudo {
        ruta: PathBuf,
        sr: usize,
    },
}

/// Con qué se comprime el vídeo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecVideo {
    /// CPU (siempre disponible)
    X264,
    /// tarjetas NVIDIA
    Nvenc,
    /// gráficos Intel (Quick Sync)
    Qsv,
    /// tarjetas AMD
    Amf,
    /// Mac
    VideoToolbox,
}

impl CodecVideo {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::X264 => "libx264",
            Self::Nvenc => "h264_nvenc",
            Self::Qsv => "h264_qsv",
            Self::Amf => "h264_amf",
            Self::VideoToolbox => "h264_videotoolbox",
        }
    }

    /// Opciones del codificador para cada calidad.
    fn opciones(self, calidad: Calidad) -> Vec<String> {
        let q = |n: u32, a: u32, r: u32| calidad.elegir(n, a, r).to_string();
        let v: Vec<String> = match self {
            Self::X264 => vec![
                "-preset".into(),
                calidad.elegir("veryfast", "medium", "medium").into(),
                "-crf".into(),
                q(20, 17, 26),
                "-pix_fmt".into(),
                "yuv420p".into(),
            ],
            Self::Nvenc => ["-preset", "p4", "-rc", "vbr", "-b:v", "0", "-cq"]
                .into_iter()
                .map(String::from)
                .chain([q(23, 19, 29), "-pix_fmt".into(), "yuv420p".into()])
                .collect(),
            Self::Qsv => vec!["-preset".into(), "medium".into(), "-global_quality".into(), q(23, 19, 29)]
                .into_iter()
                .chain(["-pix_fmt".into(), "nv12".into()])
                .collect(),
            Self::Amf => vec![
                "-quality".into(),
                "balanced".into(),
                "-rc".into(),
                "cqp".into(),
                "-qp_i".into(),
                q(21, 18, 27),
                "-qp_p".into(),
                q(23, 20, 29),
                "-pix_fmt".into(),
                "nv12".into(),
            ],
            Self::VideoToolbox => vec!["-q:v".into(), q(60, 75, 45), "-pix_fmt".into(), "yuv420p".into()],
        };
        let mut out = vec!["-c:v".to_string(), self.nombre().to_string()];
        out.extend(v);
        out
    }
}

/// ¿Funciona de verdad este codificador en este equipo? (que ffmpeg lo traiga
/// no quiere decir que haya una tarjeta que lo sepa usar)
fn funciona(codec: CodecVideo) -> bool {
    comando()
        .args(["-v", "error", "-f", "lavfi", "-i", "color=c=black:s=256x256:r=25:d=0.2"])
        .args(codec.opciones(Calidad::Normal))
        .args(["-f", "null", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// La tarjeta gráfica que sabe comprimir vídeo en este equipo, si hay alguna.
/// Se prueba una sola vez. `OMBRA_GPU` lo fuerza ("nvenc", "qsv", "amf",
/// "videotoolbox" o "no"), sin probarlo.
pub fn codec_gpu() -> Option<CodecVideo> {
    static ELEGIDO: OnceLock<Option<CodecVideo>> = OnceLock::new();
    *ELEGIDO.get_or_init(|| {
        let forzado = std::env::var("OMBRA_GPU").ok();
        let candidatos: Vec<CodecVideo> = match forzado.as_deref() {
            Some("nvenc") => return Some(CodecVideo::Nvenc),
            Some("qsv") => return Some(CodecVideo::Qsv),
            Some("amf") => return Some(CodecVideo::Amf),
            Some("videotoolbox") => return Some(CodecVideo::VideoToolbox),
            Some("no") => return None,
            _ if cfg!(target_os = "macos") => vec![CodecVideo::VideoToolbox],
            _ => vec![CodecVideo::Nvenc, CodecVideo::Qsv, CodecVideo::Amf],
        };
        candidatos.into_iter().find(|c| funciona(*c))
    })
}

/// Formato de lo que se guarda.
#[derive(Clone, Copy, Debug)]
pub struct ParamsSalida {
    pub codec: CodecVideo,
    pub calidad: Calidad,
    /// GIF animado (sin audio) en lugar de MP4
    pub gif: bool,
}

/// ffmpeg que recibe fotogramas RGB por stdin y escribe un MP4 (o un GIF) sin metadatos.
pub struct Codificador {
    child: Child,
    stdin: Option<ChildStdin>,
    err: Arc<Mutex<String>>,
    hilo_err: Option<JoinHandle<()>>,
}

impl Codificador {
    pub fn crear(
        salida: &Path,
        w: usize,
        h: usize,
        fps: &str,
        audio: &AudioSalida,
        params: &ParamsSalida,
    ) -> Resultado<Self> {
        let mut c = comando();
        c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s"]).arg(format!("{w}x{h}")).args([
            "-framerate",
            fps,
            "-i",
            "pipe:0",
        ]);
        if params.gif {
            // paleta propia del vídeo para que los colores se vean bien
            c.args([
                "-filter_complex",
                "[0:v]split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4",
                "-loop",
                "0",
                "-map_metadata",
                "-1",
            ]);
        } else {
            match audio {
                AudioSalida::Ninguno => {}
                AudioSalida::Original(r) => {
                    c.arg("-i").arg(r);
                }
                AudioSalida::Crudo { ruta, sr } => {
                    c.args(["-f", "f32le", "-ar", &sr.to_string(), "-ac", "1", "-i"]).arg(ruta);
                }
            }
            c.args(["-map", "0:v:0"]);
            if !matches!(audio, AudioSalida::Ninguno) {
                c.args(["-map", "1:a:0?"]);
            }
            // RGB -> YUV con la matriz BT.709 y etiquetado como tal: es lo que
            // suponen los reproductores (sin esto, verdes y rojos salen desviados)
            c.args([
                "-vf",
                "scale=trunc(iw/2)*2:trunc(ih/2)*2:out_color_matrix=bt709:out_range=tv:out_primaries=bt709:out_transfer=bt709",
            ]);
            c.args(params.codec.opciones(params.calidad));
            c.args([
                "-c:a",
                "aac",
                "-b:a",
                params.calidad.elegir("160k", "256k", "96k"),
                "-ar",
                "48000",
                // sin metadatos: ni ubicación, ni móvil, ni fecha, ni capítulos
                "-map_metadata",
                "-1",
                "-map_chapters",
                "-1",
                "-movflags",
                "+faststart",
            ]);
        }
        c.arg(salida);
        let mut child = c
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::SinFfmpeg(e.to_string()))?;
        let (err, hilo_err) = recoger_stderr(&mut child);
        let stdin = child.stdin.take();
        Ok(Self { child, stdin, err, hilo_err })
    }

    pub fn escribir(&mut self, fotograma: &[u8]) -> Resultado<()> {
        let stdin = self.stdin.as_mut().ok_or_else(|| Error::Guardar("stdin".into()))?;
        if let Err(e) = stdin.write_all(fotograma) {
            let detalle = ultimas_lineas(&self.err.lock().unwrap());
            return Err(Error::Guardar(format!("{e} {detalle}")));
        }
        Ok(())
    }

    pub fn terminar(mut self) -> Resultado<()> {
        drop(self.stdin.take());
        let estado = self.child.wait()?;
        if let Some(h) = self.hilo_err.take() {
            let _ = h.join();
        }
        if !estado.success() {
            return Err(Error::Guardar(ultimas_lineas(&self.err.lock().unwrap())));
        }
        Ok(())
    }
}

impl Drop for Codificador {
    fn drop(&mut self) {
        if self.stdin.is_some() {
            // no terminó bien (error o cancelación): parar ffmpeg
            drop(self.stdin.take());
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

// ---------------------------------------------------------------------------
// Audio
// ---------------------------------------------------------------------------
/// Decodifica el primer audio a mono float32 a la frecuencia `sr`.
pub fn audio_mono(ruta: &Path, sr: usize) -> Resultado<Vec<f32>> {
    audio_mono_tramo(ruta, sr, None)
}

/// Igual, pero solo `(desde, segundos)` del audio.
pub fn audio_mono_tramo(ruta: &Path, sr: usize, tramo: Option<(f64, f64)>) -> Resultado<Vec<f32>> {
    let r = ruta.to_string_lossy();
    let srs = sr.to_string();
    let mut args: Vec<String> = vec!["-v".into(), "error".into()];
    if let Some((desde, segundos)) = tramo {
        args.extend(["-ss".into(), format!("{:.3}", desde.max(0.0)), "-t".into(), format!("{:.3}", segundos.max(0.0))]);
    }
    args.extend(["-i", &r, "-map", "0:a:0", "-vn", "-ac", "1", "-ar", &srs, "-f", "f32le", "pipe:1"].map(String::from));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let b = ejecutar(&args, None).map_err(|e| match e {
        Error::Otro(d) => Error::Abrir(d),
        otro => otro,
    })?;
    Ok(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

pub fn a_bytes(x: &[f32]) -> Vec<u8> {
    let mut b = Vec::with_capacity(x.len() * 4);
    for v in x {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

/// Guarda audio mono float32 en un archivo (formato según la extensión), sin metadatos.
pub fn guardar_audio(salida: &Path, x: &[f32], sr: usize, calidad: Calidad) -> Resultado<()> {
    let ext = salida.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let codec: &[&str] = match ext.as_str() {
        "wav" => &["-c:a", "pcm_s16le"],
        "mp3" => &["-c:a", "libmp3lame", "-q:a", calidad.elegir("2", "0", "5")],
        "flac" => &["-c:a", "flac"],
        "ogg" | "opus" => &["-c:a", "libopus", "-b:a", calidad.elegir("96k", "160k", "48k")],
        _ => &["-c:a", "aac", "-b:a", calidad.elegir("160k", "256k", "96k")],
    };
    let ar = if ext == "ogg" || ext == "opus" { "48000" } else { "44100" };
    let srs = sr.to_string();
    let s = salida.to_string_lossy();
    let mut args = vec!["-v", "error", "-y", "-f", "f32le", "-ar", &srs, "-ac", "1", "-i", "pipe:0", "-ar", ar];
    args.extend_from_slice(codec);
    args.extend_from_slice(&["-map_metadata", "-1", &s]);
    ejecutar(&args, Some(&a_bytes(x))).map_err(|e| match e {
        Error::Otro(d) => Error::Guardar(d),
        otro => otro,
    })?;
    Ok(())
}
