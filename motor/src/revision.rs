//! Revisión antes de guardar.
//!
//! El trabajo se hace en dos pasos: primero se analiza el archivo (qué caras
//! y textos hay y en qué fotogramas aparecen) y después se guarda siguiendo un
//! `Plan`: qué se deja a la vista y qué zonas se tapan además a mano. Sin
//! revisión, el plan por defecto lo tapa todo.

use std::collections::BTreeMap;

use crate::imagen::Forma;
use crate::procesar::Tipo;
use crate::tipos::{Caja, Efecto, Imagen};
use crate::transcripcion::{tramos, Palabra};

/// Qué es lo encontrado.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clase {
    Cara,
    /// matrículas, carteles, documentos, pantallas...
    Texto,
}

impl Clase {
    pub fn forma(self) -> Forma {
        match self {
            Clase::Cara => Forma::Ovalo,
            Clase::Texto => Forma::Rectangulo,
        }
    }
}

/// Algo encontrado que se puede tapar: una cara o un texto (en un vídeo,
/// seguido en el tiempo).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Hallazgo {
    pub id: u32,
    pub clase: Clase,
    /// fotograma -> caja en píxeles del original, con los huecos ya rellenados
    pub cajas: BTreeMap<usize, Caja>,
    /// recorte pequeño, para reconocerlo en la lista (se guarda en disco como JPEG)
    #[serde(with = "crate::imagen::como_jpeg")]
    pub miniatura: Option<Imagen>,
}

impl Hallazgo {
    pub fn primera(&self) -> usize {
        self.cajas.keys().next().copied().unwrap_or(0)
    }

    /// Tramos seguidos de fotogramas en los que aparece: [(desde, hasta)], ambos incluidos.
    pub fn tramos(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for &f in self.cajas.keys() {
            match out.last_mut() {
                Some((_, fin)) if *fin + 1 == f => *fin = f,
                _ => out.push((f, f)),
            }
        }
        out
    }
}

/// Resultado de analizar un archivo, listo para revisar y guardar. Se puede
/// guardar en disco (serde) para seguir otro día.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Analisis {
    pub tipo: Tipo,
    /// tamaño del original (ya girado según la orientación del móvil)
    pub w: usize,
    pub h: usize,
    /// fotogramas analizados (1 en una foto, 0 en un audio)
    pub fotogramas: usize,
    /// fotogramas por segundo (0 si no es un vídeo)
    pub fps: f64,
    /// caras y textos, cada uno con un id distinto
    pub hallazgos: Vec<Hallazgo>,
    /// lo que se dice, palabra a palabra (vacío si no se ha transcrito)
    pub palabras: Vec<Palabra>,
    /// idioma detectado al transcribir ("es", "ca", "en"...)
    pub idioma_voz: Option<String>,
    /// (pistas de audio extra, subtítulos) que no se conservan al guardar
    pub quitado: (usize, usize),
    pub(crate) fps_texto: String,
    pub(crate) audio: bool,
    /// vídeo HDR: sus fotogramas se leen pasándolos a colores normales
    #[serde(default)]
    pub hdr: bool,
    /// la foto ya abierta, para no volver a leerla al guardar sin revisar
    #[serde(skip)]
    pub(crate) imagen: Option<Imagen>,
}

impl Analisis {
    pub(crate) fn solo_audio() -> Self {
        Self {
            tipo: Tipo::Audio,
            w: 0,
            h: 0,
            fotogramas: 0,
            fps: 0.0,
            hallazgos: Vec::new(),
            palabras: Vec::new(),
            idioma_voz: None,
            quitado: (0, 0),
            fps_texto: String::new(),
            hdr: false,
            audio: true,
            imagen: None,
        }
    }

    /// Libera la foto guardada en memoria (si se va a esperar a que alguien la revise).
    pub fn aligerar(&mut self) {
        self.imagen = None;
    }

    /// Segundo en el que empieza el fotograma `f`.
    pub fn segundo(&self, f: usize) -> f64 {
        if self.fps > 0.0 {
            f as f64 / self.fps
        } else {
            0.0
        }
    }

    /// Lo encontrado en el fotograma `f`: (id, clase, caja).
    pub fn hallazgos_en(&self, f: usize) -> Vec<(u32, Clase, Caja)> {
        self.hallazgos.iter().filter_map(|h| h.cajas.get(&f).map(|caja| (h.id, h.clase, *caja))).collect()
    }

    /// Lo que hay que tapar en el fotograma `f` según el plan, con su forma.
    pub fn cajas_en(&self, f: usize, plan: &Plan) -> Vec<(Caja, Forma)> {
        let mut out: Vec<(Caja, Forma)> = self
            .hallazgos_en(f)
            .into_iter()
            .filter(|(id, _, _)| !plan.visibles.contains(id))
            .map(|(_, clase, c)| (c, clase.forma()))
            .collect();
        out.extend(plan.manuales.iter().filter_map(|z| z.en(f)).map(|c| (c, Forma::Rectangulo)));
        out
    }

    /// Palabras que se tapan según el plan (por defecto, las sugeridas).
    pub fn palabras_pitadas(&self, plan: &Plan) -> Vec<&Palabra> {
        match &plan.pitar {
            Some(elegidas) => elegidas.iter().filter_map(|&i| self.palabras.get(i)).collect(),
            None => self.palabras.iter().filter(|p| p.sugerida).collect(),
        }
    }

    /// Momentos del audio (segundos) que se pitan según el plan.
    pub fn tramos_pitido(&self, plan: &Plan) -> Vec<(f64, f64)> {
        tramos(&self.palabras_pitadas(plan))
    }

    /// Cuántas cosas se tapan en total (lo encontrado que se tapa + zonas añadidas a mano).
    pub fn tapadas(&self, plan: &Plan) -> usize {
        self.hallazgos.iter().filter(|h| !plan.visibles.contains(&h.id)).count() + plan.manuales.len()
    }
}

/// Zona que se tapa a mano. En un vídeo, entre dos fotogramas (ambos incluidos).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZonaManual {
    pub caja: Caja,
    pub desde: usize,
    pub hasta: usize,
    /// si sigue el movimiento: la caja en cada fotograma (ver `seguir.rs`)
    #[serde(default)]
    pub seguida: Option<BTreeMap<usize, Caja>>,
}

impl ZonaManual {
    /// Zona quieta entre dos fotogramas.
    pub fn quieta(caja: Caja, desde: usize, hasta: usize) -> Self {
        Self { caja, desde, hasta, seguida: None }
    }

    /// Dónde está en el fotograma `f` (si está).
    pub fn en(&self, f: usize) -> Option<Caja> {
        if f < self.desde || f > self.hasta {
            return None;
        }
        match &self.seguida {
            Some(m) => m.get(&f).copied(),
            None => Some(self.caja),
        }
    }
}

/// Lo que se ha decidido al revisar.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Plan {
    /// caras y textos (por id) que se dejan a la vista
    pub visibles: Vec<u32>,
    /// zonas que se tapan además de lo encontrado
    pub manuales: Vec<ZonaManual>,
    /// efecto distinto al de los ajustes, si se cambió al revisar
    pub efecto: Option<Efecto>,
    /// palabras (por posición) que se pitan; `None` = las sugeridas
    pub pitar: Option<Vec<usize>>,
}
