//! Lectura y escritura de vídeo y audio con ffmpeg.
//!
//! ffmpeg va incluido junto al programa como `ombra-ffmpeg` (para no
//! chocar con un ffmpeg instalado en el sistema). Se puede forzar otro con la
//! variable de entorno `OMBRA_FFMPEG`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::tipos::{Error, Resultado};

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
}

#[derive(Clone, Debug, PartialEq)]
pub struct InfoMedio {
    pub video: Option<InfoVideo>,
    pub audio: bool,
    pub duracion: f64,
}

pub fn informacion(ruta: &Path) -> Resultado<InfoMedio> {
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
    let mut video: Option<(usize, usize, f64)> = None;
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
                if let Some(v) = resto.trim_start_matches([' ', ':']).trim().parse::<f64>().ok() {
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
        InfoVideo { w, h, fps, fps_num, fotogramas }
    });
    InfoMedio { video, audio, duracion }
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
    pub fn abrir(ruta: &Path, fps: &str, w: usize, h: usize) -> Resultado<Self> {
        let mut child = comando()
            .args(["-v", "error", "-i"])
            .arg(ruta)
            .args(["-map", "0:v:0", "-vf"])
            .arg(format!("fps={fps},scale={w}:{h}:flags=area"))
            .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::SinFfmpeg(e.to_string()))?;
        let (err, _) = recoger_stderr(&mut child);
        let stdout = child.stdout.take().ok_or_else(|| Error::SinFfmpeg("stdout".into()))?;
        Ok(Self { child, stdout, tam: w * h * 3, err })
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
pub fn fotograma(ruta: &Path, t: f64, w: usize, h: usize) -> Resultado<Vec<u8>> {
    let tam = w * h * 3;
    // cerca del final la duración es aproximada: si no sale nada, se prueba un poco antes
    for atras in [0.0, 0.5, 2.0] {
        let ts = format!("{:.3}", (t - atras).max(0.0));
        let out = comando()
            .args(["-v", "error", "-ss", &ts, "-i"])
            .arg(ruta)
            .args(["-map", "0:v:0", "-frames:v", "1", "-vf"])
            .arg(format!("scale={w}:{h}:flags=area"))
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

/// ffmpeg que recibe fotogramas RGB por stdin y escribe un MP4 sin metadatos.
pub struct Codificador {
    child: Child,
    stdin: Option<ChildStdin>,
    err: Arc<Mutex<String>>,
    hilo_err: Option<JoinHandle<()>>,
}

impl Codificador {
    pub fn crear(salida: &Path, w: usize, h: usize, fps: &str, audio: &AudioSalida) -> Resultado<Self> {
        let mut c = comando();
        c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s"]).arg(format!("{w}x{h}")).args([
            "-framerate",
            fps,
            "-i",
            "pipe:0",
        ]);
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
        c.args([
            "-vf",
            "scale=trunc(iw/2)*2:trunc(ih/2)*2",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-ar",
            "48000",
            // sin metadatos: ni ubicación, ni móvil, ni fecha, ni capítulos
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
            "-movflags",
            "+faststart",
        ])
        .arg(salida);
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
    let r = ruta.to_string_lossy();
    let srs = sr.to_string();
    let b = ejecutar(
        &["-v", "error", "-i", &r, "-map", "0:a:0", "-vn", "-ac", "1", "-ar", &srs, "-f", "f32le", "pipe:1"],
        None,
    )
    .map_err(|e| match e {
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
pub fn guardar_audio(salida: &Path, x: &[f32], sr: usize) -> Resultado<()> {
    let ext = salida.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let codec: &[&str] = match ext.as_str() {
        "wav" => &["-c:a", "pcm_s16le"],
        "mp3" => &["-c:a", "libmp3lame", "-q:a", "2"],
        "flac" => &["-c:a", "flac"],
        "ogg" | "opus" => &["-c:a", "libopus", "-b:a", "96k"],
        _ => &["-c:a", "aac", "-b:a", "160k"],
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
