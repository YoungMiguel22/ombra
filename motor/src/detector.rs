//! Detector de caras YuNet (OpenCV Zoo, licencia MIT).
//!
//! - La imagen se encaja (letterbox) en 640x640.
//! - En precisión "alta" se analiza además por mosaicos solapados, para
//!   encontrar caras pequeñas o lejanas en imágenes grandes.
//!
//! Este archivo no depende de ninguna librería: la ejecución del modelo la
//! hace un `Ejecutor` (ver `modelo.rs`, que usa tract).

use crate::imagen::{recortar, redimensionar};
use crate::tipos::{Caja, Cara, Detector, Imagen, Resultado};

pub const LADO: usize = 640;
const PASOS: [usize; 3] = [8, 16, 32];

/// Salida del modelo: (forma, datos) de cada tensor.
pub type Salidas = Vec<(Vec<usize>, Vec<f32>)>;
/// Ejecuta un modelo sobre su tensor de entrada (p. ej. BGR [1, 3, 640, 640]).
pub type Ejecutor = Box<dyn Fn(Vec<f32>) -> Resultado<Salidas> + Send + Sync>;

pub struct DetectorYuNet {
    ejecutar: Ejecutor,
    umbral: f32,
    nms: f32,
}

impl DetectorYuNet {
    pub fn con_ejecutor(ejecutar: Ejecutor, umbral: f32) -> Self {
        Self { ejecutar, umbral, nms: 0.3 }
    }

    /// Detecta en `img` encajada en 640x640; devuelve cajas desplazadas (dx, dy).
    fn detectar_encajado(&self, img: &Imagen, dx: f32, dy: f32) -> Resultado<Vec<Cara>> {
        let esc = (LADO as f32 / img.w as f32).min(LADO as f32 / img.h as f32);
        let nw = ((img.w as f32 * esc).round() as usize).clamp(1, LADO);
        let nh = ((img.h as f32 * esc).round() as usize).clamp(1, LADO);
        let redim;
        let peq = if nw == img.w && nh == img.h {
            img
        } else {
            redim = redimensionar(img, nw, nh);
            &redim
        };
        // tensor BGR float32 [1, 3, 640, 640], valores 0..255, relleno con ceros
        let plano = LADO * LADO;
        let mut datos = vec![0f32; 3 * plano];
        for y in 0..nh {
            for x in 0..nw {
                let s = (y * nw + x) * 3;
                let o = y * LADO + x;
                datos[o] = peq.data[s + 2] as f32;
                datos[plano + o] = peq.data[s + 1] as f32;
                datos[2 * plano + o] = peq.data[s] as f32;
            }
        }
        let salidas = (self.ejecutar)(datos)?;
        Ok(nms(decodificar(&salidas, self.umbral, esc, dx, dy)?, self.nms))
    }
}

impl Detector for DetectorYuNet {
    fn detectar(&self, img: &Imagen, alta: bool) -> Resultado<Vec<Cara>> {
        let mut caras = self.detectar_encajado(img, 0.0, 0.0)?;
        if alta && img.w.max(img.h) as f32 > LADO as f32 * 1.2 {
            for [x, y, w, h] in mosaicos(img.w, img.h) {
                let trozo = recortar(img, x, y, w, h);
                caras.extend(self.detectar_encajado(&trozo, x as f32, y as f32)?);
            }
            caras = nms(caras, self.nms);
        }
        Ok(caras)
    }
}

/// Convierte las 12 salidas de YuNet (cls, obj, bbox, kps por paso 8/16/32)
/// en caras. Las salidas se reconocen por su forma, no por su nombre:
/// [1, N, 1] = cls/obj, [1, N, 4] = bbox, con N = (640/paso)².
pub fn decodificar(salidas: &Salidas, umbral: f32, esc: f32, dx: f32, dy: f32) -> Resultado<Vec<Cara>> {
    let mut caras = Vec::new();
    for paso in PASOS {
        let lado = LADO / paso;
        let n = lado * lado;
        let ultimo = |s: &Vec<usize>| s.last().copied().unwrap_or(0);
        let con_n = |s: &Vec<usize>| s.iter().product::<usize>() / ultimo(s).max(1) == n;
        let puntuaciones: Vec<&Vec<f32>> =
            salidas.iter().filter(|(s, _)| ultimo(s) == 1 && con_n(s)).map(|(_, d)| d).collect();
        let bbox = salidas.iter().find(|(s, _)| ultimo(s) == 4 && con_n(s)).map(|(_, d)| d);
        let (Some(bbox), [cls, obj]) = (bbox, puntuaciones.as_slice()) else {
            return Err(crate::tipos::Error::Modelo(format!("salidas inesperadas (paso {paso})")));
        };
        for r in 0..lado {
            for c in 0..lado {
                let i = r * lado + c;
                // score = sqrt(cls * obj): el orden de cls/obj da igual
                let p = (cls[i].clamp(0.0, 1.0) * obj[i].clamp(0.0, 1.0)).sqrt();
                if p < umbral {
                    continue;
                }
                let paso_f = paso as f32;
                let cx = (c as f32 + bbox[i * 4]) * paso_f;
                let cy = (r as f32 + bbox[i * 4 + 1]) * paso_f;
                let w = bbox[i * 4 + 2].exp() * paso_f;
                let h = bbox[i * 4 + 3].exp() * paso_f;
                caras.push(Cara {
                    caja: [
                        (cx - w / 2.0) / esc + dx,
                        (cy - h / 2.0) / esc + dy,
                        (cx + w / 2.0) / esc + dx,
                        (cy + h / 2.0) / esc + dy,
                    ],
                    puntuacion: p,
                });
            }
        }
    }
    Ok(caras)
}

/// Mosaicos de ~640 px con un 25 % de solape que cubren la imagen: [x, y, w, h].
pub fn mosaicos(w: usize, h: usize) -> Vec<[usize; 4]> {
    mosaicos_de(w, h, LADO)
}

/// Mosaicos cuadrados de `lado` px con un 25 % de solape que cubren la imagen.
pub fn mosaicos_de(w: usize, h: usize, lado: usize) -> Vec<[usize; 4]> {
    let lado = lado.min(w).min(h);
    let paso = (lado * 3 / 4).max(1);
    let posiciones = |total: usize| {
        let mut v = Vec::new();
        let mut p = 0;
        loop {
            v.push(p.min(total - lado));
            if p + lado >= total {
                break;
            }
            p += paso;
        }
        v
    };
    let mut out = Vec::new();
    for y in posiciones(h) {
        for x in posiciones(w) {
            out.push([x, y, lado, lado]);
        }
    }
    out
}

pub fn iou(a: Caja, b: Caja) -> f32 {
    let ix = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let iy = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let inter = ix * iy;
    let union = (a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - inter;
    if union > 0.0 {
        inter / union
    } else {
        0.0
    }
}

fn contenida(a: Caja, b: Caja) -> f32 {
    let ix = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let iy = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let area = (a[2] - a[0]) * (a[3] - a[1]);
    if area > 0.0 {
        ix * iy / area
    } else {
        0.0
    }
}

/// Supresión de no máximos (también quita cajas casi contenidas en otras).
pub fn nms(mut caras: Vec<Cara>, umbral: f32) -> Vec<Cara> {
    caras.sort_by(|a, b| b.puntuacion.total_cmp(&a.puntuacion));
    let mut out: Vec<Cara> = Vec::new();
    for c in caras {
        if out.iter().all(|o| iou(o.caja, c.caja) < umbral && contenida(c.caja, o.caja) < 0.8) {
            out.push(c);
        }
    }
    out
}
