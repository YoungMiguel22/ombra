//! Datos personales dichos en voz alta: se transcribe el audio en el propio
//! equipo (Whisper, con whisper.cpp) y se pitan o silencian las palabras
//! elegidas: nombres, teléfonos, direcciones, correos...
//!
//! - `Whisper` transcribe palabra a palabra, con el momento en que se dice cada una.
//! - `sugerir` marca las que parecen datos personales (números, nombres propios,
//!   correos). Al revisar se pueden quitar o añadir otras.
//! - `pitar` tapa esos momentos del audio ya anonimizado con un pitido o con silencio.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

use crate::tipos::{Control, Error, Resultado};

/// Frecuencia que necesita Whisper.
pub const FRECUENCIA_WHISPER: usize = 16_000;
/// Nombre del modelo junto al programa.
pub const NOMBRE_MODELO: &str = "ombra-whisper.bin";
/// Margen que se tapa antes y después de cada palabra (segundos).
const MARGEN: f64 = 0.08;

/// Cómo se tapan las palabras elegidas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pitido {
    /// pitido de 1 kHz, como en la tele
    Pitido,
    Silencio,
    /// no se transcribe ni se tapa nada
    Ninguno,
}

impl Pitido {
    pub fn desde(s: &str) -> Option<Self> {
        Some(match s {
            "pitido" => Self::Pitido,
            "silencio" => Self::Silencio,
            "ninguno" => Self::Ninguno,
            _ => return None,
        })
    }
}

/// Una palabra dicha, con el momento en que se dice (segundos).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Palabra {
    pub texto: String,
    pub desde: f64,
    pub hasta: f64,
    /// parece un dato personal: se tapa salvo que se diga lo contrario al revisar
    pub sugerida: bool,
}

/// Algo que convierte voz en palabras. Tiene que poder usarse desde varios hilos.
pub trait Transcriptor: Send + Sync {
    /// `audio`: mono a `FRECUENCIA_WHISPER`; `idioma`: "ca", "es", "en"... o
    /// `None` para detectarlo. Devuelve las palabras y el idioma (el detectado o el dado).
    fn transcribir(
        &self,
        audio: &[f32],
        idioma: Option<&str>,
        avance: &mut dyn FnMut(f32),
        control: &Control,
    ) -> Resultado<(Vec<Palabra>, Option<String>)>;
}

/// Busca el modelo de Whisper: `OMBRA_WHISPER`, junto al programa o, al
/// desarrollar, en `modelos/`.
pub fn buscar_modelo() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("OMBRA_WHISPER") {
        return Some(PathBuf::from(p));
    }
    let mut sitios = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        sitios.push(dir.join(NOMBRE_MODELO));
    }
    sitios.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../modelos/ggml-base-q8_0.bin"));
    sitios.into_iter().find(|p| p.is_file())
}

pub struct Whisper {
    ctx: whisper_rs::WhisperContext,
    tarjeta: Option<String>,
}

/// Nombre de la tarjeta gráfica que usaría Whisper (Vulkan en Windows y Linux,
/// Metal en Mac), o `None` si no hay ninguna que sirva y va con el procesador.
pub fn tarjeta_grafica() -> Option<String> {
    static TARJETA: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    TARJETA.get_or_init(buscar_tarjeta).clone()
}

fn buscar_tarjeta() -> Option<String> {
    use std::ffi::CStr;
    use whisper_rs::whisper_rs_sys as sys;
    whisper_rs::install_logging_hooks();
    // SAFETY: funciones de consulta de ggml; las cadenas que devuelven son
    // estáticas del propio ggml y se copian antes de seguir.
    unsafe {
        (0..sys::ggml_backend_dev_count()).find_map(|i| {
            let d = sys::ggml_backend_dev_get(i);
            // la misma que elige whisper.cpp: la primera tarjeta, aparte o integrada
            let tipo = if d.is_null() { None } else { Some(sys::ggml_backend_dev_type(d)) };
            if tipo != Some(sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU)
                && tipo != Some(sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU)
            {
                return None;
            }
            let texto = |p: *const std::os::raw::c_char| {
                (!p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().trim().to_string()).filter(|t| !t.is_empty())
            };
            texto(sys::ggml_backend_dev_description(d)).or_else(|| texto(sys::ggml_backend_dev_name(d)))
        })
    }
}

impl Whisper {
    /// Carga el modelo. Con `gpu`, usa la tarjeta gráfica si hay alguna que
    /// sirva; si no, o si falla, sigue con el procesador.
    pub fn cargar(ruta: &Path, gpu: bool) -> Resultado<Self> {
        // sin esto, whisper.cpp escribe mucho en la consola
        whisper_rs::install_logging_hooks();
        let error = |e: whisper_rs::WhisperError| Error::Modelo(format!("Whisper: {e}"));
        let crear = |gpu: bool| {
            let mut p = whisper_rs::WhisperContextParameters::default();
            p.use_gpu(gpu);
            whisper_rs::WhisperContext::new_with_params(ruta, p)
        };
        let tarjeta = if gpu { tarjeta_grafica() } else { None };
        let (ctx, tarjeta) = match crear(tarjeta.is_some()) {
            Ok(ctx) => (ctx, tarjeta),
            // la tarjeta no ha podido con el modelo (poca memoria, controlador…)
            Err(_) if tarjeta.is_some() => (crear(false).map_err(error)?, None),
            Err(e) => return Err(error(e)),
        };
        Ok(Self { ctx, tarjeta })
    }

    /// La tarjeta gráfica con la que transcribe, o `None` si va con el procesador.
    pub fn tarjeta(&self) -> Option<&str> {
        self.tarjeta.as_deref()
    }
}

impl Transcriptor for Whisper {
    fn transcribir(
        &self,
        audio: &[f32],
        idioma: Option<&str>,
        avance: &mut dyn FnMut(f32),
        control: &Control,
    ) -> Resultado<(Vec<Palabra>, Option<String>)> {
        use whisper_rs::{FullParams, SamplingStrategy};
        let error = |e: whisper_rs::WhisperError| Error::Modelo(format!("Whisper: {e}"));
        if audio.len() < FRECUENCIA_WHISPER / 4 {
            return Ok((Vec::new(), None));
        }
        let mut estado = self.ctx.create_state().map_err(error)?;
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        let hilos = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
        p.set_n_threads(hilos as i32);
        // indicar el idioma ayuda mucho (sobre todo en catalán); si no, se detecta
        p.set_language(Some(idioma.unwrap_or("auto")));
        // una palabra por segmento, con su momento
        p.set_token_timestamps(true);
        p.set_max_len(1);
        p.set_split_on_word(true);
        p.set_suppress_nst(true);
        p.set_print_special(false);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        let progreso = Arc::new(AtomicI32::new(0));
        let p2 = progreso.clone();
        p.set_progress_callback_safe(move |pct: i32| p2.store(pct, Ordering::Relaxed));
        // (no se usa set_abort_callback_safe: en whisper-rs 0.16 lee el dato con
        // el tipo equivocado y a veces cancela solo la transcripción)
        unsafe extern "C" fn cancelado(dato: *mut std::ffi::c_void) -> bool {
            // SAFETY: `dato` es el `Control` de esta llamada, que vive más que `full`
            unsafe { (*(dato as *const Control)).esta_cancelado() }
        }
        // SAFETY: `control` sigue vivo hasta que acaba `full` (dentro del `scope` de abajo)
        unsafe {
            p.set_abort_callback(Some(cancelado));
            p.set_abort_callback_user_data(control as *const Control as *mut std::ffi::c_void);
        }

        // whisper trabaja en otro hilo; este avisa del avance mientras tanto
        let resultado = std::thread::scope(|s| {
            let h = s.spawn(|| estado.full(p, audio).map(|_| estado));
            while !h.is_finished() {
                avance((progreso.load(Ordering::Relaxed) as f32 / 100.0).clamp(0.0, 0.99));
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            h.join().map_err(|_| Error::Modelo("Whisper".into()))
        })?;
        control.comprobar()?;
        let estado = resultado.map_err(error)?;

        let mut palabras = Vec::new();
        for seg in estado.as_iter() {
            let texto = seg.to_str_lossy().map(|t| t.trim().to_string()).unwrap_or_default();
            if !texto.chars().any(char::is_alphanumeric) {
                continue;
            }
            palabras.push(Palabra {
                texto,
                desde: seg.start_timestamp() as f64 / 100.0,
                hasta: seg.end_timestamp() as f64 / 100.0,
                sugerida: false,
            });
        }
        let idioma = whisper_rs::get_lang_str(estado.full_lang_id_from_state()).map(str::to_string);
        sugerir(&mut palabras);
        avance(1.0);
        Ok((palabras, idioma))
    }
}

/// Números dichos con letras (ca / es / en): en serie o junto a cifras suelen
/// ser un teléfono, un DNI o una dirección.
const NUMEROS: &[&str] = &[
    "cero", "uno", "una", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "zero", "u",
    "un", "quatre", "cinc", "sis", "set", "vuit", "nou", "deu", "one", "two", "three", "four", "five", "six", "seven",
    "eight", "nine", "ten", "oh",
];

/// Palabras con mayúscula que no son nombres propios.
const NO_NOMBRES: &[&str] = &["i", "i'm", "i'll", "i've", "i'd", "ok", "okay", "sí", "si", "no", "yo", "jo"];

/// Después de estas palabras suele venir un nombre o una dirección.
const DISPARADORES: &[&str] = &[
    "llamo",
    "llama",
    "apellido",
    "apellidos",
    "dic",
    "diu",
    "cognom",
    "cognoms",
    "name",
    "surname",
    "calle",
    "carrer",
    "avenida",
    "avinguda",
    "plaza",
    "plaça",
    "paseo",
    "passeig",
    "camino",
    "camí",
    "street",
    "avenue",
    "road",
    "lane",
];

/// Palabras de enlace que no se marcan aunque vayan detrás de un disparador.
const ENLACES: &[&str] =
    &["de", "del", "la", "el", "los", "las", "les", "l'", "d'", "en", "es", "is", "the", "of", "y", "i", "and", "a"];

fn limpia(t: &str) -> String {
    t.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '@').to_lowercase()
}

/// Marca las palabras que parecen datos personales.
pub fn sugerir(palabras: &mut [Palabra]) {
    let l: Vec<String> = palabras.iter().map(|p| limpia(&p.texto)).collect();
    let cifras: Vec<bool> = palabras.iter().map(|p| p.texto.chars().any(|c| c.is_ascii_digit())).collect();
    let numero: Vec<bool> = l.iter().map(|w| NUMEROS.contains(&w.as_str())).collect();
    let n = palabras.len();
    let mut marcar = vec![false; n];

    // cifras, y números con letras en serie (3 o más) o junto a cifras
    for i in 0..n {
        if cifras[i] {
            marcar[i] = true;
        }
        if numero[i] {
            let cerca = |d: isize| {
                let j = i as isize + d;
                (0..n as isize).contains(&j) && (cifras[j as usize] || numero[j as usize])
            };
            let seguidos = (-2..=2).filter(|&d| d != 0 && cerca(d)).count();
            let junto_a_cifras = (-2..=2).any(|d| {
                let j = i as isize + d;
                (0..n as isize).contains(&j) && cifras[j as usize]
            });
            if seguidos >= 2 || junto_a_cifras {
                marcar[i] = true;
            }
        }
    }

    let mut inicio_frase = true;
    let mut tras_disparador = 0;
    for i in 0..n {
        let t = palabras[i].texto.trim();
        let correo_o_web = t.contains('@') || l[i].starts_with("www") || l[i].contains(".com") || l[i].contains("http");
        let mayuscula =
            t.trim_start_matches(|c: char| !c.is_alphanumeric()).chars().next().is_some_and(char::is_uppercase);
        let nombre = mayuscula && !inicio_frase && !NO_NOMBRES.contains(&l[i].as_str());
        if correo_o_web || nombre {
            marcar[i] = true;
        }
        // "me llamo ___", "calle ___": las dos palabras siguientes (sin contar enlaces)
        if tras_disparador > 0 && !ENLACES.contains(&l[i].as_str()) {
            marcar[i] = true;
            tras_disparador -= 1;
        }
        if DISPARADORES.contains(&l[i].as_str()) {
            tras_disparador = 2;
        }
        inicio_frase = t.ends_with(['.', '?', '!', ':']) || t.starts_with(['¿', '¡']);
        if inicio_frase {
            tras_disparador = 0;
        }
    }
    for (p, m) in palabras.iter_mut().zip(marcar) {
        p.sugerida = m;
    }
}

/// Momentos que se tapan: las palabras elegidas, con un poco de margen y juntando
/// las que van seguidas.
pub fn tramos(palabras: &[&Palabra]) -> Vec<(f64, f64)> {
    let mut t: Vec<(f64, f64)> = palabras.iter().map(|p| ((p.desde - MARGEN).max(0.0), p.hasta + MARGEN)).collect();
    t.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in t {
        match out.last_mut() {
            // un hueco corto entre dos palabras tapadas (p. ej. dentro de un teléfono) también se tapa
            Some((_, fin)) if a <= *fin + 0.3 => *fin = fin.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// Tapa los `tramos` (segundos) del audio `y` (mono, frecuencia `sr`).
pub fn pitar(y: &mut [f32], sr: usize, tramos: &[(f64, f64)], modo: Pitido) {
    if modo == Pitido::Ninguno {
        return;
    }
    let rampa = (sr as f64 * 0.005) as usize; // 5 ms para que no chasque
    let w = 2.0 * PI * 1000.0 / sr as f64;
    for &(a, b) in tramos {
        let i0 = ((a * sr as f64) as usize).min(y.len());
        let i1 = ((b * sr as f64).ceil() as usize).min(y.len());
        let n = i1.saturating_sub(i0);
        for k in 0..n {
            // envolvente: entra y sale suave
            let env = (k.min(n - 1 - k) as f64 / rampa.max(1) as f64).min(1.0);
            let i = i0 + k;
            let tono = if modo == Pitido::Pitido { 0.25 * (w * i as f64).sin() } else { 0.0 };
            y[i] = (y[i] as f64 * (1.0 - env) + tono * env) as f32;
        }
    }
}
