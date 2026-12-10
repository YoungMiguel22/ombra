//! Tipos compartidos por todo el motor.

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::transcripcion::{Pitido, Transcriptor};

/// Imagen RGB de 8 bits, píxeles seguidos fila a fila.
#[derive(Clone)]
pub struct Imagen {
    pub data: Vec<u8>,
    pub w: usize,
    pub h: usize,
}

/// Caja [x1, y1, x2, y2] en píxeles.
pub type Caja = [f32; 4];

#[derive(Clone, Copy, Debug)]
pub struct Cara {
    pub caja: Caja,
    pub puntuacion: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Efecto {
    Pixelar,
    Desenfocar,
    Negro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PresetVoz {
    Neutra,
    Grave,
    Aguda,
    Robot,
    Ninguna,
}

/// Calidad de lo que se guarda.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Calidad {
    Normal,
    /// más fiel al original, archivos más grandes
    Alta,
    /// archivos más pequeños (para enviar), algo menos de calidad
    Reducida,
}

impl Calidad {
    pub fn desde(s: &str) -> Option<Self> {
        Some(match s {
            "normal" => Self::Normal,
            "alta" => Self::Alta,
            "reducida" => Self::Reducida,
            _ => return None,
        })
    }

    /// Elige el valor que toca: (normal, alta, reducida).
    pub fn elegir<T>(self, normal: T, alta: T, reducida: T) -> T {
        match self {
            Self::Normal => normal,
            Self::Alta => alta,
            Self::Reducida => reducida,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Precision {
    Normal,
    Alta,
}

impl Efecto {
    pub fn desde(s: &str) -> Option<Self> {
        Some(match s {
            "pixelar" => Self::Pixelar,
            "desenfocar" => Self::Desenfocar,
            "negro" => Self::Negro,
            _ => return None,
        })
    }
}

impl PresetVoz {
    pub fn desde(s: &str) -> Option<Self> {
        Some(match s {
            "neutra" => Self::Neutra,
            "grave" => Self::Grave,
            "aguda" => Self::Aguda,
            "robot" => Self::Robot,
            "ninguna" => Self::Ninguna,
            _ => return None,
        })
    }
}

impl Precision {
    pub fn desde(s: &str) -> Option<Self> {
        Some(match s {
            "normal" => Self::Normal,
            "alta" => Self::Alta,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Opciones {
    pub efecto: Efecto,
    pub voz: PresetVoz,
    pub precision: Precision,
    /// `None` = guardar junto al original
    pub carpeta_salida: Option<PathBuf>,
    /// 0..1: más bajo encuentra más caras (y algún falso positivo)
    pub confianza: f32,
    /// buscar y tapar también texto (matrículas, carteles, documentos...)
    pub texto: bool,
    /// cómo se tapan los datos personales dichos en voz alta (o no se buscan)
    pub pitido: Pitido,
    pub calidad: Calidad,
    /// idioma de lo que se dice ("ca", "es", "en"...); `None` = detectarlo
    pub idioma_voz: Option<String>,
    /// usar la tarjeta gráfica para guardar vídeo, si la hay (si falla, se usa la CPU)
    pub gpu: bool,
}

impl Default for Opciones {
    fn default() -> Self {
        Self {
            efecto: Efecto::Pixelar,
            voz: PresetVoz::Neutra,
            precision: Precision::Normal,
            carpeta_salida: None,
            confianza: 0.45,
            texto: true,
            pitido: Pitido::Pitido,
            calidad: Calidad::Normal,
            idioma_voz: None,
            gpu: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fase {
    Analizando,
    /// pasando la voz a texto para encontrar datos personales
    Transcribiendo,
    /// analizado: esperando a que alguien revise qué se tapa
    Revision,
    Voz,
    Guardando,
    Listo,
    Error,
    Cancelado,
}

impl Fase {
    pub fn como_texto(self) -> &'static str {
        match self {
            Fase::Analizando => "analizando",
            Fase::Transcribiendo => "transcribiendo",
            Fase::Revision => "revision",
            Fase::Voz => "voz",
            Fase::Guardando => "guardando",
            Fase::Listo => "listo",
            Fase::Error => "error",
            Fase::Cancelado => "cancelado",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Progreso {
    pub fase: Fase,
    /// 0..1 dentro de la fase actual
    pub avance: f32,
    pub caras: Option<usize>,
    /// palabras que se pitan (al terminar)
    pub palabras: Option<usize>,
    /// pistas de audio extra y subtítulos que no se han conservado (al terminar)
    pub quitado: Option<(usize, usize)>,
    /// con qué se codificó el vídeo ("libx264", "h264_nvenc"...), al terminar
    pub codificador: Option<String>,
    pub salida: Option<PathBuf>,
    pub mensaje: Option<String>,
    /// qué se ha hecho con el archivo (al terminar)
    pub informe: Option<crate::informe::Informe>,
}

impl Progreso {
    pub fn nuevo(fase: Fase, avance: f32) -> Self {
        Self {
            fase,
            avance,
            caras: None,
            palabras: None,
            quitado: None,
            codificador: None,
            salida: None,
            mensaje: None,
            informe: None,
        }
    }
    pub fn con_caras(mut self, n: usize) -> Self {
        self.caras = Some(n);
        self
    }
    pub fn con_palabras(mut self, n: usize) -> Self {
        self.palabras = Some(n);
        self
    }
}

/// Idiomas de la aplicación: català, castellano, English, euskara, français,
/// galego y português ("ca", "es", "en", "eu", "fr", "gl", "pt").
pub fn idioma_valido(s: &str) -> &'static str {
    match s.get(..2).unwrap_or("").to_ascii_lowercase().as_str() {
        "ca" => "ca",
        "es" => "es",
        "eu" => "eu",
        "fr" => "fr",
        "gl" => "gl",
        "pt" => "pt",
        _ => "en",
    }
}

/// Elige el texto en el idioma pedido. Los textos en euskara, français, galego
/// y português están en `traducciones.rs`, buscados por el texto en castellano.
pub fn tr(idioma: &str, ca: &'static str, es: &'static str, en: &'static str) -> &'static str {
    let otro = |i: usize, si_falta: &'static str| {
        crate::traducciones::OTROS.iter().find(|(clave, _)| *clave == es).map_or(si_falta, |(_, t)| t[i])
    };
    match idioma_valido(idioma) {
        "ca" => ca,
        "es" => es,
        "gl" => otro(0, es),
        "eu" => otro(1, es),
        "fr" => otro(2, en),
        "pt" => otro(3, es),
        _ => en,
    }
}

#[derive(Debug)]
pub enum Error {
    Cancelado,
    /// no se encuentra o no arranca ffmpeg
    SinFfmpeg(String),
    /// tipo de archivo que no se sabe procesar
    Formato,
    /// el archivo no se puede abrir o leer (dañado, formato raro...)
    Abrir(String),
    /// no se pudo escribir el resultado
    Guardar(String),
    /// el modelo de caras no carga o falla
    Modelo(String),
    Otro(String),
}

impl Error {
    /// Mensaje para la persona usuaria, en su idioma, con el detalle técnico al final.
    pub fn mensaje(&self, idioma: &str) -> String {
        let (base, detalle) = match self {
            Error::Cancelado => (tr(idioma, "Cancel·lat", "Cancelado", "Cancelled"), None),
            Error::SinFfmpeg(d) => (
                tr(
                    idioma,
                    "No s'ha trobat ffmpeg (hauria d'estar al costat del programa)",
                    "No se encuentra ffmpeg (debería estar junto al programa)",
                    "ffmpeg was not found (it should be next to the program)",
                ),
                Some(d),
            ),
            Error::Formato => (tr(idioma, "Format no compatible", "Formato no compatible", "Unsupported format"), None),
            Error::Abrir(d) => (
                tr(
                    idioma,
                    "No s'ha pogut obrir el fitxer (potser està malmès)",
                    "No se pudo abrir el archivo (quizá está dañado)",
                    "The file could not be opened (it may be damaged)",
                ),
                Some(d),
            ),
            Error::Guardar(d) => (
                tr(
                    idioma,
                    "No s'ha pogut desar el resultat",
                    "No se pudo guardar el resultado",
                    "The result could not be saved",
                ),
                Some(d),
            ),
            Error::Modelo(d) => (
                tr(idioma, "Error del detector de cares", "Error del detector de caras", "Face detector error"),
                Some(d),
            ),
            Error::Otro(d) => (tr(idioma, "Error", "Error", "Error"), Some(d)),
        };
        match detalle {
            Some(d) if !d.trim().is_empty() => format!("{base}: {}", d.trim()),
            _ => base.to_string(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.mensaje("es"))
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Otro(e.to_string())
    }
}

impl From<String> for Error {
    fn from(e: String) -> Self {
        Error::Otro(e)
    }
}

impl From<&str> for Error {
    fn from(e: &str) -> Self {
        Error::Otro(e.to_string())
    }
}

pub type Resultado<T> = Result<T, Error>;

/// Algo que encuentra caras. Tiene que poder usarse desde varios hilos.
pub trait Detector: Send + Sync {
    fn detectar(&self, img: &Imagen, alta: bool) -> Resultado<Vec<Cara>>;
}

/// Los detectores que se usan al analizar. Los que falten no se usan
/// (p. ej. un audio no necesita ninguno).
#[derive(Clone, Copy, Default)]
pub struct Detectores<'a> {
    pub caras: Option<&'a dyn Detector>,
    pub texto: Option<&'a dyn Detector>,
    pub voz: Option<&'a dyn Transcriptor>,
}

impl<'a> Detectores<'a> {
    pub fn caras(caras: &'a dyn Detector) -> Self {
        Self { caras: Some(caras), ..Self::default() }
    }
}

/// Permite cancelar un trabajo desde otro hilo.
#[derive(Clone, Default)]
pub struct Control {
    cancelado: Arc<AtomicBool>,
}

impl Control {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancelar(&self) {
        self.cancelado.store(true, Ordering::SeqCst);
    }
    pub fn esta_cancelado(&self) -> bool {
        self.cancelado.load(Ordering::SeqCst)
    }
    pub fn comprobar(&self) -> Resultado<()> {
        if self.esta_cancelado() {
            Err(Error::Cancelado)
        } else {
            Ok(())
        }
    }
}
