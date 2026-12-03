//! Seguimiento de caras en vídeo.
//!
//! Pasada 1: en cada fotograma se emparejan las caras detectadas con las ya
//! conocidas. Después cada cara se "completa": se rellenan los huecos en los
//! que el detector la perdió (perfil, mano delante, desenfoque) interpolando,
//! y se tapa unos fotogramas de más al principio y al final. Mejor tapar de más.

use std::collections::{BTreeMap, HashMap};

use crate::detector::iou;
use crate::tipos::Caja;

pub const MAX_HUECO: usize = 45; // fotogramas sin ver la cara que se rellenan
pub const RELLENO: usize = 8; // fotogramas extra antes y después
pub const MIN_VISTAS: usize = 2; // vista una sola vez suele ser un error

struct Pista {
    id: u32,
    caja: Caja,
    vel: Caja,
    perdidos: usize,
}

pub struct Seguidor {
    pistas: Vec<Pista>,
    sig: u32,
    /// fotogramas extra que se tapan antes y después de cada aparición
    relleno: usize,
    /// veces que hay que verlo para que cuente (una sola suele ser un error)
    min_vistas: usize,
    /// id -> (fotograma -> caja detectada)
    vistas: HashMap<u32, BTreeMap<usize, Caja>>,
}

fn suma(a: Caja, b: Caja) -> Caja {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
}

fn dist_centros(a: Caja, b: Caja) -> f32 {
    let dx = (a[0] + a[2]) / 2.0 - (b[0] + b[2]) / 2.0;
    let dy = (a[1] + a[3]) / 2.0 - (b[1] + b[3]) / 2.0;
    let tam = ((a[2] - a[0] + b[2] - b[0]) / 2.0).max(1.0);
    dx.hypot(dy) / tam
}

impl Default for Seguidor {
    fn default() -> Self {
        Self::new()
    }
}

impl Seguidor {
    pub fn new() -> Self {
        Self::con(1, RELLENO, MIN_VISTAS)
    }

    /// Ids a partir de `primer_id` (para que no choquen con los de otro
    /// seguidor), `relleno` fotogramas de margen y `min_vistas` para contar.
    pub fn con(primer_id: u32, relleno: usize, min_vistas: usize) -> Self {
        Self {
            pistas: Vec::new(),
            sig: primer_id.saturating_sub(1),
            relleno,
            min_vistas: min_vistas.max(1),
            vistas: HashMap::new(),
        }
    }

    /// Empareja las cajas de un fotograma con las caras conocidas.
    /// Devuelve a qué cara (id) se asignó cada caja, en el mismo orden.
    pub fn actualizar(&mut self, fotograma: usize, cajas: &[Caja]) -> Vec<u32> {
        let mut asignadas = vec![0u32; cajas.len()];
        let pred: Vec<Caja> = self.pistas.iter().map(|p| suma(p.caja, p.vel)).collect();
        let mut pares: Vec<(f32, usize, usize)> = Vec::new();
        for (i, pp) in pred.iter().enumerate() {
            for (j, c) in cajas.iter().enumerate() {
                let mut s = iou(*pp, *c);
                if s < 0.05 && dist_centros(*pp, *c) < 0.8 {
                    s = 0.05;
                }
                if s > 0.0 {
                    pares.push((s, i, j));
                }
            }
        }
        pares.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut usada_p = vec![false; self.pistas.len()];
        let mut usada_c = vec![false; cajas.len()];
        for (_, i, j) in pares {
            if usada_p[i] || usada_c[j] {
                continue;
            }
            usada_p[i] = true;
            usada_c[j] = true;
            let p = &mut self.pistas[i];
            let nueva = cajas[j];
            for ((v, n), c) in p.vel.iter_mut().zip(nueva).zip(p.caja) {
                *v = (n - c) * 0.6 + *v * 0.4;
            }
            p.caja = nueva;
            p.perdidos = 0;
            let id = p.id;
            asignadas[j] = id;
            self.anotar(id, fotograma, nueva);
        }
        for (i, p) in self.pistas.iter_mut().enumerate() {
            if !usada_p[i] {
                p.perdidos += 1;
                p.caja = pred[i];
                p.vel = p.vel.map(|v| v * 0.7);
            }
        }
        for (j, c) in cajas.iter().enumerate() {
            if !usada_c[j] {
                self.sig += 1;
                let id = self.sig;
                self.pistas.push(Pista { id, caja: *c, vel: [0.0; 4], perdidos: 0 });
                asignadas[j] = id;
                self.anotar(id, fotograma, *c);
            }
        }
        self.pistas.retain(|p| p.perdidos <= MAX_HUECO);
        asignadas
    }

    fn anotar(&mut self, id: u32, fotograma: usize, c: Caja) {
        self.vistas.entry(id).or_default().insert(fotograma, c);
    }

    /// Número de caras distintas (vistas al menos `min_vistas` veces).
    pub fn num_caras(&self) -> usize {
        self.vistas.values().filter(|v| v.len() >= self.min_vistas).count()
    }

    /// Cada cara (vista al menos `min_vistas` veces) con sus cajas finales por
    /// fotograma: huecos rellenados y unos fotogramas de margen. Ordenadas por
    /// su primera aparición.
    pub fn pistas_completas(&self, total: usize) -> Vec<(u32, BTreeMap<usize, Caja>)> {
        let mut out = Vec::new();
        for (id, vistas) in &self.vistas {
            if vistas.len() < self.min_vistas {
                continue;
            }
            let mut cajas = BTreeMap::new();
            let mut poner = |f: i64, c: Caja| {
                if f >= 0 && (f as usize) < total {
                    cajas.insert(f as usize, c);
                }
            };
            let fr: Vec<(usize, Caja)> = vistas.iter().map(|(f, c)| (*f, *c)).collect();
            let (primero, c0) = fr[0];
            for g in (primero as i64 - self.relleno as i64)..primero as i64 {
                poner(g, c0);
            }
            let (ultimo, cu) = *fr.last().unwrap();
            for g in ultimo + 1..=ultimo + self.relleno {
                poner(g as i64, cu);
            }
            for (k, (f, c)) in fr.iter().enumerate() {
                poner(*f as i64, *c);
                if let Some((sig, cs)) = fr.get(k + 1) {
                    let hueco = sig - f;
                    if hueco > 1 && hueco <= MAX_HUECO {
                        for g in f + 1..*sig {
                            let t = (g - f) as f32 / hueco as f32;
                            let mut ci = [0f32; 4];
                            for n in 0..4 {
                                ci[n] = c[n] * (1.0 - t) + cs[n] * t;
                            }
                            poner(g as i64, ci);
                        }
                    }
                }
            }
            if !cajas.is_empty() {
                out.push((*id, cajas));
            }
        }
        out.sort_by_key(|(id, c)| (c.keys().next().copied().unwrap_or(0), *id));
        out
    }

    /// Cajas finales por fotograma, con huecos rellenados.
    pub fn cajas_por_fotograma(&self, total: usize) -> Vec<Vec<Caja>> {
        let mut out = vec![Vec::new(); total];
        for (_, cajas) in self.pistas_completas(total) {
            for (f, c) in cajas {
                out[f].push(c);
            }
        }
        out
    }
}
