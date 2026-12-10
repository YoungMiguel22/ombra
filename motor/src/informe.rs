//! Informe de cada archivo: qué datos ocultos tenía el original (solo por
//! categorías, nunca sus valores), si el resultado ya no los tiene y qué se ha
//! tapado.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::procesar::{tipo_de, Tipo};
use crate::revision::{Analisis, Clase, Plan};
use crate::tipos::{tr, Opciones, PresetVoz};
use crate::transcripcion::Pitido;

/// Tipo de dato oculto que puede llevar un archivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dato {
    /// coordenadas GPS o lugar
    Ubicacion,
    /// marca y modelo del móvil o la cámara
    Dispositivo,
    /// cuándo se hizo
    Fecha,
    /// nombre del autor o del propietario
    Autor,
    /// programa o versión del sistema
    Software,
    /// títulos, descripciones, comentarios
    Comentario,
    /// números de serie e identificadores únicos
    Identificador,
    /// una copia pequeña de la foto original, sin tapar
    Miniatura,
    /// otros datos (del fabricante, XMP, pistas de datos...)
    Otros,
}

impl Dato {
    /// Nombre corto, para la consola.
    pub fn nombre(self, idioma: &str) -> &'static str {
        match self {
            Dato::Ubicacion => tr(idioma, "ubicació", "ubicación", "location"),
            Dato::Dispositivo => tr(idioma, "mòbil o càmera", "móvil o cámara", "phone or camera"),
            Dato::Fecha => tr(idioma, "data", "fecha", "date"),
            Dato::Autor => tr(idioma, "autor", "autor", "author"),
            Dato::Software => tr(idioma, "programa", "programa", "software"),
            Dato::Comentario => tr(idioma, "comentaris", "comentarios", "comments"),
            Dato::Identificador => tr(idioma, "números de sèrie", "números de serie", "serial numbers"),
            Dato::Miniatura => tr(idioma, "miniatura", "miniatura", "thumbnail"),
            Dato::Otros => tr(idioma, "altres", "otros", "other"),
        }
    }
}

/// Lo que se le ha hecho a un archivo.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Informe {
    /// datos ocultos que tenía el original
    pub datos: Vec<Dato>,
    /// los que aún tiene el archivo guardado (debería estar vacío)
    pub quedan: Vec<Dato>,
    /// (tapadas, encontradas)
    pub caras: (usize, usize),
    pub textos: (usize, usize),
    /// zonas tapadas a mano
    pub zonas: usize,
    /// palabras tapadas con pitido o silencio
    pub palabras: usize,
    pub silencio: bool,
    /// se ha cambiado la voz
    pub voz: bool,
    /// (pistas de audio extra, subtítulos) quitados
    pub quitado: (usize, usize),
}

impl Informe {
    pub fn crear(original: &Path, salida: &Path, a: &Analisis, plan: &Plan, op: &Opciones) -> Self {
        let cuenta = |clase: Clase| {
            let de: Vec<_> = a.hallazgos.iter().filter(|h| h.clase == clase).collect();
            (de.iter().filter(|h| !plan.visibles.contains(&h.id)).count(), de.len())
        };
        let sonido = a.tipo == Tipo::Audio || (a.tipo == Tipo::Video && a.audio);
        let palabras = if op.pitido == Pitido::Ninguno { 0 } else { a.palabras_pitadas(plan).len() };
        Self {
            datos: datos_ocultos(original),
            quedan: datos_ocultos(salida),
            caras: cuenta(Clase::Cara),
            textos: cuenta(Clase::Texto),
            zonas: plan.manuales.len(),
            palabras,
            silencio: op.pitido == Pitido::Silencio,
            voz: sonido && op.voz != PresetVoz::Ninguna,
            quitado: a.quitado,
        }
    }
}

/// Qué datos ocultos lleva un archivo (por categorías, sin sus valores).
pub fn datos_ocultos(ruta: &Path) -> Vec<Dato> {
    let mut d = BTreeSet::new();
    if tipo_de(ruta) == Some(Tipo::Imagen) {
        exif(ruta, &mut d);
        segmentos(ruta, &mut d);
    }
    etiquetas(ruta, &mut d);
    d.into_iter().collect()
}

/// EXIF (JPEG, TIFF, HEIF, PNG, WebP).
fn exif(ruta: &Path, d: &mut BTreeSet<Dato>) {
    use exif::{Context, In, Tag};
    let Ok(f) = File::open(ruta) else { return };
    let Ok(e) = exif::Reader::new().read_from_container(&mut BufReader::new(f)) else { return };
    for c in e.fields() {
        let t = c.tag;
        let vacio = c.display_value().to_string().trim_matches(|c: char| c == '"' || c.is_whitespace()).is_empty();
        let dato = match t {
            _ if t.context() == Context::Gps => (t != Tag::GPSVersionID).then_some(Dato::Ubicacion),
            Tag::JPEGInterchangeFormat if c.ifd_num == In::THUMBNAIL => Some(Dato::Miniatura),
            _ if vacio => None,
            Tag::Make | Tag::Model | Tag::LensMake | Tag::LensModel => Some(Dato::Dispositivo),
            Tag::DateTime
            | Tag::DateTimeOriginal
            | Tag::DateTimeDigitized
            | Tag::OffsetTime
            | Tag::OffsetTimeOriginal
            | Tag::OffsetTimeDigitized => Some(Dato::Fecha),
            Tag::Artist | Tag::Copyright | Tag::CameraOwnerName => Some(Dato::Autor),
            Tag::Software => Some(Dato::Software),
            Tag::ImageDescription | Tag::UserComment => Some(Dato::Comentario),
            Tag::BodySerialNumber | Tag::LensSerialNumber | Tag::ImageUniqueID => Some(Dato::Identificador),
            Tag::MakerNote => Some(Dato::Otros),
            // ajustes de la foto (exposición, tamaño, orientación...): no identifican
            _ => None,
        };
        if let Some(x) = dato {
            d.insert(x);
        }
    }
}

/// Lo que el EXIF no cubre: XMP, IPTC y comentarios en JPEG; textos en PNG.
fn segmentos(ruta: &Path, d: &mut BTreeSet<Dato>) {
    let mut b = Vec::new();
    // basta con el principio: los metadatos van antes de la imagen
    if File::open(ruta).and_then(|f| f.take(4 << 20).read_to_end(&mut b)).is_err() {
        return;
    }
    if b.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 4 <= b.len() && b[i] == 0xFF {
            let marca = b[i + 1];
            if marca == 0xDA || marca == 0xD9 {
                break; // empieza la imagen
            }
            let largo = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
            let datos = &b[(i + 4).min(b.len())..(i + 2 + largo).min(b.len())];
            match marca {
                0xE1 if datos.starts_with(b"http://ns.adobe.com/xap/") => {
                    d.insert(Dato::Otros);
                }
                0xED => {
                    d.insert(Dato::Otros); // IPTC (Photoshop)
                }
                0xFE if datos.iter().any(|c| !c.is_ascii_whitespace() && *c != 0) => {
                    d.insert(Dato::Comentario);
                }
                _ => {}
            }
            i += 2 + largo;
        }
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut i = 8;
        while i + 8 <= b.len() {
            let largo = u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
            let tipo = &b[i + 4..i + 8];
            if matches!(tipo, b"tEXt" | b"iTXt" | b"zTXt") {
                let datos = &b[(i + 8).min(b.len())..(i + 8 + largo).min(b.len())];
                let clave = datos.split(|c| *c == 0).next().unwrap_or_default();
                d.insert(dato_de_clave(&String::from_utf8_lossy(clave), "x").unwrap_or(Dato::Otros));
            }
            if tipo == b"IDAT" {
                break;
            }
            i += 12 + largo;
        }
    }
}

/// Etiquetas que da ffprobe (vídeos, audios y algunas fotos), y pistas de datos.
fn etiquetas(ruta: &Path, d: &mut BTreeSet<Dato>) {
    let Some(json) = crate::ffmpeg::ffprobe_json(ruta) else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else { return };
    let mirar = |d: &mut BTreeSet<Dato>, tags: &serde_json::Value| {
        for (k, valor) in tags.as_object().into_iter().flatten() {
            if let Some(x) = dato_de_clave(k, valor.as_str().unwrap_or("x")) {
                d.insert(x);
            }
        }
    };
    mirar(d, &v["format"]["tags"]);
    for st in v["streams"].as_array().into_iter().flatten() {
        mirar(d, &st["tags"]);
        // pistas de datos (GPS de cámaras de acción, metadatos temporizados...) y carátulas
        if st["codec_type"].as_str() == Some("data") && st["codec_tag_string"].as_str() != Some("tmcd") {
            d.insert(Dato::Otros);
        }
        if st["disposition"]["attached_pic"].as_i64() == Some(1) {
            d.insert(Dato::Otros);
        }
    }
    for c in v["chapters"].as_array().into_iter().flatten() {
        mirar(d, &c["tags"]);
    }
}

/// A qué categoría pertenece una etiqueta (por su nombre); `None` si no dice nada de nadie.
pub fn dato_de_clave(clave: &str, valor: &str) -> Option<Dato> {
    let k = clave.to_lowercase();
    let v = valor.trim();
    let tiene = |l: &[&str]| l.iter().any(|x| k.contains(x));
    // lo que escribe el propio ffmpeg o el contenedor, y ajustes que no identifican
    let inocuas = [
        "major_brand",
        "minor_version",
        "compatible_brands",
        "handler_name",
        "vendor_id",
        "language",
        "duration",
        "timecode",
        "rotate",
        "capture.fps",
        "full-frame-rate",
        "variant_bitrate",
        "bps",
        "number_of_frames",
        "number_of_bytes",
        "_statistics",
        "encoder-settings",
    ];
    if v.is_empty() || inocuas.iter().any(|x| k == *x || k.contains(x)) {
        return None;
    }
    if k == "encoder" && (v.starts_with("Lav") || v.starts_with("x264")) {
        return None;
    }
    Some(if tiene(&["location", "iso6709", "xyz", "gps", "latitude", "longitude"]) {
        Dato::Ubicacion
    } else if tiene(&["identifier", "serial", "uuid", "signature", "unique"]) {
        Dato::Identificador
    } else if tiene(&["software", "encoder", "encoded_by", "android.version", "tool", "creator_tool"]) {
        Dato::Software
    } else if tiene(&["make", "model", "manufacturer", "camera", "lens", "device"]) {
        Dato::Dispositivo
    } else if tiene(&["date", "creation_time", "time", "year"]) {
        Dato::Fecha
    } else if tiene(&["artist", "author", "copyright", "composer", "performer", "owner", "publisher"]) {
        Dato::Autor
    } else if tiene(&["comment", "description", "title", "synopsis", "lyrics", "keyword", "subject", "album"]) {
        Dato::Comentario
    } else {
        Dato::Otros
    })
}
