//! Revisión antes de guardar.
//!
//! El trabajo se hace en dos pasos: primero se analiza el archivo (qué caras
//! hay y en qué fotogramas aparecen) y después se guarda siguiendo un `Plan`:
//! qué caras se dejan a la vista y qué zonas se tapan además a mano. Sin
//! revisión, el plan por defecto lo tapa todo.

use std::collections::BTreeMap;

use crate::procesar::Tipo;
use crate::tipos::{Caja, Efecto, Imagen};

/// Una cara encontrada (en un vídeo, la misma persona seguida en el tiempo).
#[derive(Clone)]
pub struct CaraHallada {
    pub id: u32,
    /// fotograma -> caja en píxeles del original, con los huecos ya rellenados
    pub cajas: BTreeMap<usize, Caja>,
    /// recorte pequeño de la cara, para reconocerla en la lista
    pub miniatura: Option<Imagen>,
}

impl CaraHallada {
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

/// Resultado de analizar un archivo, listo para revisar y guardar.
#[derive(Clone)]
pub struct Analisis {
    pub tipo: Tipo,
    /// tamaño del original (ya girado según la orientación del móvil)
    pub w: usize,
    pub h: usize,
    /// fotogramas analizados (1 en una foto, 0 en un audio)
    pub fotogramas: usize,
    /// fotogramas por segundo (0 si no es un vídeo)
    pub fps: f64,
    pub caras: Vec<CaraHallada>,
    pub(crate) fps_texto: String,
    pub(crate) audio: bool,
    /// la foto ya abierta, para no volver a leerla al guardar sin revisar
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
            caras: Vec::new(),
            fps_texto: String::new(),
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

    /// Caras que aparecen en el fotograma `f`: (id, caja).
    pub fn caras_en(&self, f: usize) -> Vec<(u32, Caja)> {
        self.caras.iter().filter_map(|c| c.cajas.get(&f).map(|caja| (c.id, *caja))).collect()
    }

    /// Lo que hay que tapar en el fotograma `f` según el plan.
    pub fn cajas_en(&self, f: usize, plan: &Plan) -> Vec<Caja> {
        let mut out: Vec<Caja> =
            self.caras_en(f).into_iter().filter(|(id, _)| !plan.visibles.contains(id)).map(|(_, c)| c).collect();
        out.extend(plan.manuales.iter().filter(|z| z.desde <= f && f <= z.hasta).map(|z| z.caja));
        out
    }

    /// Cuántas cosas se tapan en total (caras tapadas + zonas añadidas a mano).
    pub fn tapadas(&self, plan: &Plan) -> usize {
        self.caras.iter().filter(|c| !plan.visibles.contains(&c.id)).count() + plan.manuales.len()
    }
}

/// Zona que se tapa a mano. En un vídeo, entre dos fotogramas (ambos incluidos).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZonaManual {
    pub caja: Caja,
    pub desde: usize,
    pub hasta: usize,
}

/// Lo que se ha decidido al revisar.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// caras (por id) que se dejan a la vista
    pub visibles: Vec<u32>,
    /// zonas que se tapan además de las caras encontradas
    pub manuales: Vec<ZonaManual>,
    /// efecto distinto al de los ajustes, si se cambió al revisar
    pub efecto: Option<Efecto>,
}
