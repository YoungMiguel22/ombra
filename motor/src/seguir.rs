//! Seguir el movimiento de una zona marcada a mano en un vídeo (una
//! matrícula, un tatuaje, un objeto...), hacia delante y hacia atrás desde el
//! fotograma en el que se marcó.
//!
//! - Se lee el vídeo entero en escala de grises y pequeño (lo justo para que
//!   quepa en memoria).
//! - Lo que hay dentro de la zona es la "plantilla". En cada fotograma se busca
//!   alrededor de donde se espera que esté el sitio que más se le parece
//!   (correlación cruzada normalizada), probando también un poco más grande y
//!   un poco más pequeño.
//! - La plantilla se va actualizando poco a poco (el objeto gira, cambia la luz).
//! - Si durante unos fotogramas nada se le parece, se da por perdido y la zona
//!   termina ahí.

use std::collections::BTreeMap;
use std::path::Path;

use crate::ffmpeg::LectorFotogramas;
use crate::revision::Analisis;
use crate::tipos::{Caja, Control, Error, Resultado};

/// Memoria máxima para los fotogramas en gris.
const MEMORIA: usize = 400 * 1024 * 1024;
/// Lado mayor de los fotogramas (más no hace falta para seguir algo).
const LADO_MAX: usize = 480;
/// Puntos de la plantilla por lado (como mucho).
const REJILLA: usize = 24;
/// Por debajo de esta semejanza (−1..1) el fotograma no cuenta como encontrado.
const SEMEJANZA_MIN: f32 = 0.45;
/// Fotogramas seguidos sin encontrarlo para darlo por perdido.
const PERDIDO: usize = 4;

/// Fotogramas del vídeo en gris, pequeños.
struct Fotogramas {
    w: usize,
    h: usize,
    datos: Vec<Vec<u8>>,
}

impl Fotogramas {
    fn leer(ruta: &Path, a: &Analisis, avance: &mut dyn FnMut(f32), control: &Control) -> Resultado<Self> {
        let n = a.fotogramas.max(1);
        // tamaño: el que quepa en memoria, sin pasar de LADO_MAX
        let k_memoria = ((MEMORIA / n) as f32 / (a.w * a.h).max(1) as f32).sqrt();
        let k = (LADO_MAX as f32 / a.w.max(a.h) as f32).min(k_memoria).min(1.0);
        let w = ((a.w as f32 * k).round() as usize).max(16);
        let h = ((a.h as f32 * k).round() as usize).max(16);
        let mut lector = LectorFotogramas::abrir_gris(ruta, &a.fps_texto, w, h, a.hdr)?;
        let mut datos = Vec::with_capacity(n);
        while let Some(f) = lector.siguiente()? {
            control.comprobar()?;
            datos.push(f);
            if datos.len() % 32 == 0 {
                avance((datos.len() as f32 / n as f32).min(1.0));
            }
        }
        Ok(Self { w, h, datos })
    }

    #[inline]
    fn pixel(&self, f: usize, x: f32, y: f32) -> f32 {
        let xi = (x.max(0.0) as usize).min(self.w - 1);
        let yi = (y.max(0.0) as usize).min(self.h - 1);
        self.datos[f][yi * self.w + xi] as f32
    }

    /// Muestrea la caja [cx, cy, w, h] (centro y tamaño) en una rejilla gw x gh.
    fn muestra(&self, f: usize, c: [f32; 4], gw: usize, gh: usize, out: &mut Vec<f32>) {
        out.clear();
        let [cx, cy, bw, bh] = c;
        for j in 0..gh {
            let y = cy - bh / 2.0 + (j as f32 + 0.5) * bh / gh as f32;
            for i in 0..gw {
                let x = cx - bw / 2.0 + (i as f32 + 0.5) * bw / gw as f32;
                out.push(self.pixel(f, x, y));
            }
        }
    }
}

/// Quita la media y normaliza (para comparar sin que importe el brillo).
fn normalizar(v: &mut [f32]) -> bool {
    let n = v.len() as f32;
    let media = v.iter().sum::<f32>() / n;
    let mut suma = 0.0;
    for x in v.iter_mut() {
        *x -= media;
        suma += *x * *x;
    }
    let norma = suma.sqrt();
    if norma < 1e-3 * n.sqrt() {
        return false; // zona lisa: no hay nada que seguir
    }
    v.iter_mut().for_each(|x| *x /= norma);
    true
}

fn semejanza(plantilla: &[f32], muestra: &mut [f32]) -> f32 {
    if !normalizar(muestra) {
        return -1.0;
    }
    plantilla.iter().zip(muestra.iter()).map(|(a, b)| a * b).sum()
}

/// Sigue la zona en una dirección (+1 hacia delante, −1 hacia atrás) desde `f0`.
#[allow(clippy::too_many_arguments)]
fn seguir_direccion(
    fot: &Fotogramas,
    inicio: [f32; 4],
    plantilla0: &[f32],
    (gw, gh): (usize, usize),
    f0: usize,
    paso: isize,
    hecho: &mut dyn FnMut(),
    control: &Control,
) -> Resultado<Vec<(usize, [f32; 4])>> {
    let mut plantilla = plantilla0.to_vec();
    let mut actual = inicio;
    let mut vel = [0f32; 2];
    let mut perdidos = 0;
    let mut out = Vec::new();
    let mut m = Vec::with_capacity(gw * gh);
    let mut f = f0 as isize + paso;
    while f >= 0 && (f as usize) < fot.datos.len() {
        control.comprobar()?;
        let fi = f as usize;
        let [_, _, bw, bh] = actual;
        let pred = [actual[0] + vel[0], actual[1] + vel[1], bw, bh];
        let radio = (0.5 * bw.max(bh)).clamp(4.0, 60.0);
        // 1) búsqueda gruesa (de 2 en 2 píxeles), 2) fina alrededor, 3) tamaño
        let mut mejor = (f32::MIN, pred);
        let mut probar = |c: [f32; 4], mejor: &mut (f32, [f32; 4])| {
            fot.muestra(fi, c, gw, gh, &mut m);
            let s = semejanza(&plantilla, &mut m);
            if s > mejor.0 {
                *mejor = (s, c);
            }
        };
        let r = radio as i32;
        for dy in (-r..=r).step_by(2) {
            for dx in (-r..=r).step_by(2) {
                probar([pred[0] + dx as f32, pred[1] + dy as f32, bw, bh], &mut mejor);
            }
        }
        let base = mejor.1;
        for dy in -1..=1 {
            for dx in -1..=1 {
                probar([base[0] + dx as f32, base[1] + dy as f32, bw, bh], &mut mejor);
            }
        }
        let base = mejor.1;
        for k in [0.94f32, 1.06] {
            probar([base[0], base[1], base[2] * k, base[3] * k], &mut mejor);
        }
        let (s, c) = mejor;
        if s < SEMEJANZA_MIN {
            perdidos += 1;
            if perdidos >= PERDIDO {
                break;
            }
            // mientras tanto sigue donde se esperaba (mejor tapar de más)
            actual = pred;
            vel = [vel[0] * 0.7, vel[1] * 0.7];
            out.push((fi, actual));
        } else {
            perdidos = 0;
            vel = [(c[0] - actual[0]) * 0.6 + vel[0] * 0.4, (c[1] - actual[1]) * 0.6 + vel[1] * 0.4];
            actual = c;
            out.push((fi, actual));
            // la plantilla se adapta poco a poco a cómo se ve ahora
            if s > 0.7 {
                fot.muestra(fi, c, gw, gh, &mut m);
                if normalizar(&mut m) {
                    for (p, (n, o)) in plantilla.iter_mut().zip(m.iter().zip(plantilla0)) {
                        *p = *p * 0.8 + n * 0.15 + o * 0.05;
                    }
                    normalizar(&mut plantilla);
                }
            }
        }
        hecho();
        f += paso;
    }
    // los fotogramas "esperados" del final, si se perdió, no cuentan
    while out.len() > 1 && perdidos > 0 {
        out.pop();
        perdidos -= 1;
    }
    Ok(out)
}

/// Sigue la zona `caja` (píxeles del original) marcada en el fotograma `f0`.
/// Devuelve dónde está en cada fotograma en que se ha podido seguir.
pub fn seguir_zona(
    ruta: &Path,
    a: &Analisis,
    caja: Caja,
    f0: usize,
    avance: &mut dyn FnMut(f32),
    control: &Control,
) -> Resultado<BTreeMap<usize, Caja>> {
    let mut leer = |f: f32| avance(f * 0.5);
    let fot = Fotogramas::leer(ruta, a, &mut leer, control)?;
    if fot.datos.is_empty() {
        return Err(Error::Abrir("sin fotogramas".into()));
    }
    let f0 = f0.min(fot.datos.len() - 1);
    let (kx, ky) = (fot.w as f32 / a.w as f32, fot.h as f32 / a.h as f32);
    let bw = ((caja[2] - caja[0]) * kx).max(3.0);
    let bh = ((caja[3] - caja[1]) * ky).max(3.0);
    let inicio = [(caja[0] + caja[2]) / 2.0 * kx, (caja[1] + caja[3]) / 2.0 * ky, bw, bh];
    // rejilla de la plantilla: como mucho REJILLA puntos por lado, con su proporción
    let gw = (bw.round() as usize).clamp(4, REJILLA);
    let gh = ((gw as f32 * bh / bw).round() as usize).clamp(4, REJILLA);
    let mut plantilla = Vec::with_capacity(gw * gh);
    fot.muestra(f0, inicio, gw, gh, &mut plantilla);
    let mut cajas = BTreeMap::new();
    cajas.insert(f0, caja);
    if !normalizar(&mut plantilla) {
        // zona lisa (sin dibujo): no se puede seguir, se queda quieta solo en su fotograma
        return Ok(cajas);
    }
    let total = fot.datos.len().max(1) as f32;
    let mut n = 0usize;
    let mut hecho = || {
        n += 1;
        if n % 16 == 0 {
            avance(0.5 + 0.5 * (n as f32 / total).min(1.0));
        }
    };
    let mut pasos = seguir_direccion(&fot, inicio, &plantilla, (gw, gh), f0, 1, &mut hecho, control)?;
    pasos.extend(seguir_direccion(&fot, inicio, &plantilla, (gw, gh), f0, -1, &mut hecho, control)?);
    for (f, [cx, cy, w, h]) in pasos {
        cajas.insert(f, [(cx - w / 2.0) / kx, (cy - h / 2.0) / ky, (cx + w / 2.0) / kx, (cy + h / 2.0) / ky]);
    }
    avance(1.0);
    Ok(cajas)
}
