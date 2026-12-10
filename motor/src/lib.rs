//! Motor de Ombra: detecta y tapa caras en fotos y vídeos, y cambia la
//! voz en vídeos y audios. No depende de la interfaz: lo usan la app de
//! escritorio y la herramienta de consola.

pub mod detector;
pub mod ffmpeg;
pub mod foto;
pub mod imagen;
pub mod informe;
pub mod modelo;
pub mod procesar;
pub mod revision;
pub mod seguimiento;
pub mod seguir;
pub mod texto;
pub mod tipos;
pub mod traducciones;
pub mod transcripcion;
pub mod voz;

pub use imagen::Forma;
pub use procesar::{analizar, es_resultado, escuchar, guardar, procesar_archivo, tipo_de, Tipo};
pub use revision::{Analisis, Clase, Hallazgo, Plan, ZonaManual};
pub use tipos::*;
pub use transcripcion::{Palabra, Pitido, Transcriptor};
