//! Motor de Ombra: detecta y tapa caras en fotos y vídeos, y cambia la
//! voz en vídeos y audios. No depende de la interfaz: lo usan la app de
//! escritorio y la herramienta de consola.

pub mod detector;
pub mod ffmpeg;
pub mod foto;
pub mod imagen;
pub mod modelo;
pub mod procesar;
pub mod seguimiento;
pub mod tipos;
pub mod voz;

pub use procesar::{es_resultado, procesar_archivo, tipo_de, Tipo};
pub use tipos::*;
