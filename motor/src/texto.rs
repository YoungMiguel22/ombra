//! Detector de texto PP-OCRv3 (PaddleOCR, vía OpenCV Zoo, licencia Apache 2.0).
//!
//! Encuentra texto escrito en la imagen: matrículas, carteles, acreditaciones,
//! documentos, pantallas, números de portal... No lo lee: solo dice dónde está,
//! que es lo que hace falta para taparlo.
//!
//! - La imagen se estira a 736x736 y el modelo devuelve, para cada píxel, la
//!   probabilidad de que sea texto.
//! - Las manchas de píxeles probables se convierten en recuadros, que se
//!   agrandan un poco (el modelo marca el "corazón" de cada línea de texto).
//! - En precisión "alta" se analiza además por mosaicos solapados, para el
//!   texto pequeño de las imágenes grandes.
//!
//! Igual que `detector.rs`, no depende de ninguna librería: el modelo lo
//! ejecuta un `Ejecutor` (ver `modelo.rs`).

use crate::detector::{mosaicos_de, Ejecutor};
use crate::imagen::{recortar, redimensionar};
use crate::tipos::{Caja, Cara, Detector, Imagen, Resultado};

pub const LADO_TEXTO: usize = 736;
/// Un píxel con más probabilidad que esta es "texto".
const UMBRAL_PIXEL: f32 = 0.3;
/// Una mancha cuenta como texto si su probabilidad media pasa de esta.
const UMBRAL_CAJA: f32 = 0.6;
/// Cuánto se agranda cada mancha (como el "unclip" de DB).
const AGRANDAR: f32 = 1.8;

pub struct DetectorTexto {
    ejecutar: Ejecutor,
}

impl DetectorTexto {
    pub fn con_ejecutor(ejecutar: Ejecutor) -> Self {
        Self { ejecutar }
    }

    /// Texto en `img` (estirada a 736x736); cajas desplazadas (dx, dy).
    fn detectar_estirado(&self, img: &Imagen, dx: f32, dy: f32) -> Resultado<Vec<Cara>> {
        let peq;
        let im = if img.w == LADO_TEXTO && img.h == LADO_TEXTO {
            img
        } else {
            peq = redimensionar(img, LADO_TEXTO, LADO_TEXTO);
            &peq
        };
        // tensor BGR float32 [1, 3, 736, 736], normalizado como en PaddleOCR
        const MEDIA: [f32; 3] = [123.675, 116.28, 103.53];
        const DESV: [f32; 3] = [0.229, 0.224, 0.225];
        let plano = LADO_TEXTO * LADO_TEXTO;
        let mut datos = vec![0f32; 3 * plano];
        for i in 0..plano {
            let s = i * 3;
            for (c, origen) in [2usize, 1, 0].into_iter().enumerate() {
                datos[c * plano + i] = (im.data[s + origen] as f32 - MEDIA[c]) / (255.0 * DESV[c]);
            }
        }
        let salidas = (self.ejecutar)(datos)?;
        let (_, mapa) = salidas
            .into_iter()
            .find(|(forma, d)| d.len() == plano && forma.iter().product::<usize>() == plano)
            .ok_or_else(|| crate::tipos::Error::Modelo("salida inesperada del detector de texto".into()))?;
        let kx = img.w as f32 / LADO_TEXTO as f32;
        let ky = img.h as f32 / LADO_TEXTO as f32;
        Ok(cajas_de_texto(&mapa, LADO_TEXTO, LADO_TEXTO)
            .into_iter()
            .map(|c| Cara {
                caja: [c.caja[0] * kx + dx, c.caja[1] * ky + dy, c.caja[2] * kx + dx, c.caja[3] * ky + dy],
                puntuacion: c.puntuacion,
            })
            .collect())
    }
}

impl Detector for DetectorTexto {
    fn detectar(&self, img: &Imagen, alta: bool) -> Resultado<Vec<Cara>> {
        let mut cajas = self.detectar_estirado(img, 0.0, 0.0)?;
        if alta && img.w.max(img.h) as f32 > LADO_TEXTO as f32 * 1.2 {
            for [x, y, w, h] in mosaicos_de(img.w, img.h, LADO_TEXTO) {
                let trozo = recortar(img, x, y, w, h);
                cajas.extend(self.detectar_estirado(&trozo, x as f32, y as f32)?);
            }
        }
        // la misma línea vista en la imagen entera y en un mosaico se junta en una
        Ok(fusionar(cajas))
    }
}

/// Junta en un solo recuadro los que se solapan mucho (más del 30 % del menor).
pub fn fusionar(mut cajas: Vec<Cara>) -> Vec<Cara> {
    let solape = |a: &Caja, b: &Caja| {
        let ix = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
        let iy = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
        let area = |c: &Caja| ((c[2] - c[0]) * (c[3] - c[1])).max(1e-6);
        ix * iy / area(a).min(area(b))
    };
    loop {
        let mut junto = false;
        'fuera: for i in 0..cajas.len() {
            for j in i + 1..cajas.len() {
                if solape(&cajas[i].caja, &cajas[j].caja) > 0.3 {
                    let (a, b) = (cajas[i].caja, cajas.swap_remove(j).caja);
                    cajas[i].caja = [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
                    junto = true;
                    break 'fuera;
                }
            }
        }
        if !junto {
            return cajas;
        }
    }
}

/// Convierte el mapa de probabilidad (w x h) en recuadros de texto.
pub fn cajas_de_texto(mapa: &[f32], w: usize, h: usize) -> Vec<Cara> {
    let mut visto = vec![false; w * h];
    let mut pila = Vec::new();
    let mut out = Vec::new();
    for inicio in 0..w * h {
        if visto[inicio] || mapa[inicio] <= UMBRAL_PIXEL {
            continue;
        }
        // mancha de píxeles vecinos por encima del umbral (4-vecindad)
        visto[inicio] = true;
        pila.push(inicio);
        let (mut x1, mut y1, mut x2, mut y2) = (w, h, 0usize, 0usize);
        let (mut suma, mut n) = (0f32, 0usize);
        while let Some(i) = pila.pop() {
            let (x, y) = (i % w, i / w);
            x1 = x1.min(x);
            y1 = y1.min(y);
            x2 = x2.max(x);
            y2 = y2.max(y);
            suma += mapa[i];
            n += 1;
            let vecinos = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then(|| i + w),
            ];
            for j in vecinos.into_iter().flatten() {
                if !visto[j] && mapa[j] > UMBRAL_PIXEL {
                    visto[j] = true;
                    pila.push(j);
                }
            }
        }
        let (bw, bh) = ((x2 - x1 + 1) as f32, (y2 - y1 + 1) as f32);
        let media = suma / n as f32;
        if media < UMBRAL_CAJA || bw.min(bh) < 3.0 {
            continue;
        }
        // agrandar como DB: distancia = área * ratio / perímetro
        let d = bw * bh * AGRANDAR / (2.0 * (bw + bh));
        out.push(Cara {
            caja: [
                (x1 as f32 - d).max(0.0),
                (y1 as f32 - d).max(0.0),
                (x2 as f32 + 1.0 + d).min(w as f32),
                (y2 as f32 + 1.0 + d).min(h as f32),
            ],
            puntuacion: media,
        });
    }
    out
}
