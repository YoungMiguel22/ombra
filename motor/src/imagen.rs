//! Operaciones sobre imágenes RGB en memoria: redimensionar, recortar y los
//! efectos que tapan las caras. Solo usa `image` para codificar las vistas previas.

use crate::tipos::{Caja, Efecto, Imagen};

impl Imagen {
    pub fn nueva(w: usize, h: usize) -> Self {
        Self { data: vec![0; w * h * 3], w, h }
    }
}

/// Redimensionado bilineal (suficiente para detectar caras).
pub fn redimensionar(img: &Imagen, nw: usize, nh: usize) -> Imagen {
    let mut out = Imagen::nueva(nw, nh);
    let sx = img.w as f32 / nw as f32;
    let sy = img.h as f32 / nh as f32;
    let (w, h) = (img.w, img.h);
    for y in 0..nh {
        let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (h - 1) as f32);
        let y0 = fy as usize;
        let y1 = (y0 + 1).min(h - 1);
        let ay = fy - y0 as f32;
        for x in 0..nw {
            let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (w - 1) as f32);
            let x0 = fx as usize;
            let x1 = (x0 + 1).min(w - 1);
            let ax = fx - x0 as f32;
            let i00 = (y0 * w + x0) * 3;
            let i01 = (y0 * w + x1) * 3;
            let i10 = (y1 * w + x0) * 3;
            let i11 = (y1 * w + x1) * 3;
            let o = (y * nw + x) * 3;
            for c in 0..3 {
                let arriba = img.data[i00 + c] as f32 * (1.0 - ax) + img.data[i01 + c] as f32 * ax;
                let abajo = img.data[i10 + c] as f32 * (1.0 - ax) + img.data[i11 + c] as f32 * ax;
                out.data[o + c] = (arriba * (1.0 - ay) + abajo * ay + 0.5) as u8;
            }
        }
    }
    out
}

pub fn recortar(img: &Imagen, x: usize, y: usize, w: usize, h: usize) -> Imagen {
    let mut out = Imagen::nueva(w, h);
    for fy in 0..h {
        let s = ((y + fy) * img.w + x) * 3;
        out.data[fy * w * 3..(fy + 1) * w * 3].copy_from_slice(&img.data[s..s + w * 3]);
    }
    out
}

/// Agranda la caja (pelo, orejas, barbilla) y la recorta a la imagen.
pub fn ampliar(c: Caja, margen: f32, w: usize, h: usize) -> [usize; 4] {
    let cw = c[2] - c[0];
    let ch = c[3] - c[1];
    let x1 = (c[0] - cw * margen).floor().max(0.0) as usize;
    let y1 = (c[1] - ch * margen * 1.4).floor().max(0.0) as usize;
    let x2 = ((c[2] + cw * margen).ceil().max(0.0) as usize).min(w);
    let y2 = ((c[3] + ch * margen).ceil().max(0.0) as usize).min(h);
    [x1, y1, x2.max(x1), y2.max(y1)]
}

#[inline]
fn dentro_elipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    let dx = (x - cx) / rx;
    let dy = (y - cy) / ry;
    dx * dx + dy * dy <= 1.0
}

/// Cuadrados del pixelado según el tamaño de la cara (siempre irreconocible).
pub fn bloques_para(c: Caja) -> usize {
    (((c[2] - c[0]) / 12.0).round() as usize).clamp(4, 9)
}

/// Cómo se tapa una zona.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forma {
    /// caras: óvalo con margen para el pelo, las orejas y la barbilla
    Ovalo,
    /// texto y zonas marcadas a mano: el rectángulo entero
    Rectangulo,
}

/// Tapa una zona con la forma y el efecto elegidos (modifica `img`).
/// `escala` es el tamaño de `img` respecto al original (1 al guardar; menos en
/// las vistas previas), para que la vista previa se vea igual que el resultado.
pub fn tapar_zona(img: &mut Imagen, caja: Caja, forma: Forma, efecto: Efecto, escala: f32) {
    match forma {
        Forma::Ovalo => tapar(img, caja, efecto, bloques_para(escalar(caja, 1.0 / escala.max(1e-6)))),
        Forma::Rectangulo => {
            let (w, h) = (caja[2] - caja[0], caja[3] - caja[1]);
            let m = w.min(h) * 0.12;
            let x1 = (caja[0] - m).floor().max(0.0) as usize;
            let y1 = (caja[1] - m).floor().max(0.0) as usize;
            let x2 = ((caja[2] + m).ceil().max(0.0) as usize).min(img.w);
            let y2 = ((caja[3] + m).ceil().max(0.0) as usize).min(img.h);
            if x2 < x1 + 2 || y2 < y1 + 2 {
                return;
            }
            // cuadrados de media letra de alto: el texto queda ilegible
            let lado = ((y2 - y1).min(x2 - x1) as f32 / 2.0).max(1.0);
            let bx = (((x2 - x1) as f32 / lado).round() as usize).clamp(1, 64);
            let by = (((y2 - y1) as f32 / lado).round() as usize).clamp(1, 64);
            tapar_region(img, [x1, y1, x2, y2], efecto, (bx, by), (bx, by), false);
        }
    }
}

/// Tapa una caja (cara) con el efecto elegido (modifica `img`).
pub fn tapar(img: &mut Imagen, caja: Caja, efecto: Efecto, bloques: usize) {
    let [x1, y1, x2, y2] = ampliar(caja, 0.22, img.w, img.h);
    let (cw, ch) = (x2 - x1, y2 - y1);
    if cw < 2 || ch < 2 {
        return;
    }
    let bx = bloques.max(1);
    let by = ((bloques as f32 * ch as f32 / cw as f32).round() as usize).max(1);
    let gx = ((bloques as f32 * 0.75).round() as usize).max(4);
    let gy = ((gx as f32 * ch as f32 / cw as f32).round() as usize).max(1);
    tapar_region(img, [x1, y1, x2, y2], efecto, (bx, by), (gx, gy), true);
}

/// Tapa la región [x1, y1, x2, y2]: entera o solo el óvalo inscrito.
/// `pixeles` es la rejilla del pixelado y `borroso` la del desenfoque.
fn tapar_region(
    img: &mut Imagen,
    [x1, y1, x2, y2]: [usize; 4],
    efecto: Efecto,
    (bx, by): (usize, usize),
    (gx, gy): (usize, usize),
    ovalo: bool,
) {
    let (cw, ch) = (x2 - x1, y2 - y1);
    let cx = (x1 + x2) as f32 / 2.0;
    let cy = (y1 + y2) as f32 / 2.0;
    let rx = cw as f32 / 2.0;
    let ry = ch as f32 / 2.0;
    let w = img.w;
    let dentro = |x: usize, y: usize| !ovalo || dentro_elipse(x as f32 + 0.5, y as f32 + 0.5, cx, cy, rx, ry);

    match efecto {
        Efecto::Negro => {
            for y in y1..y2 {
                for x in x1..x2 {
                    if dentro(x, y) {
                        let i = (y * w + x) * 3;
                        img.data[i..i + 3].fill(0);
                    }
                }
            }
        }
        Efecto::Pixelar => {
            let (bx, by) = (bx.max(1), by.max(1));
            let mut medias = vec![0f64; bx * by * 3];
            let mut cuenta = vec![0f64; bx * by];
            let bloque = |x: usize, y: usize| {
                let j = ((y - y1) * by / ch).min(by - 1);
                let k = ((x - x1) * bx / cw).min(bx - 1);
                j * bx + k
            };
            for y in y1..y2 {
                for x in x1..x2 {
                    let b = bloque(x, y);
                    let i = (y * w + x) * 3;
                    for c in 0..3 {
                        medias[b * 3 + c] += img.data[i + c] as f64;
                    }
                    cuenta[b] += 1.0;
                }
            }
            for b in 0..bx * by {
                if cuenta[b] > 0.0 {
                    for c in 0..3 {
                        medias[b * 3 + c] /= cuenta[b];
                    }
                }
            }
            for y in y1..y2 {
                for x in x1..x2 {
                    if dentro(x, y) {
                        let b = bloque(x, y);
                        let i = (y * w + x) * 3;
                        for c in 0..3 {
                            img.data[i + c] = medias[b * 3 + c].round() as u8;
                        }
                    }
                }
            }
        }
        Efecto::Desenfocar => {
            // parte de un pixelado: así el desenfoque no se puede "deshacer"
            let mini = redimensionar(&recortar(img, x1, y1, cw, ch), gx.max(1), gy.max(1));
            let suave = redimensionar(&mini, cw, ch);
            for y in y1..y2 {
                for x in x1..x2 {
                    if dentro(x, y) {
                        let i = (y * w + x) * 3;
                        let s = ((y - y1) * cw + (x - x1)) * 3;
                        img.data[i..i + 3].copy_from_slice(&suave.data[s..s + 3]);
                    }
                }
            }
        }
    }
}

/// Reduce la imagen para que su lado mayor sea como mucho `lado` (no amplía).
pub fn encoger(img: &Imagen, lado: usize) -> Imagen {
    let mayor = img.w.max(img.h);
    if mayor <= lado {
        return img.clone();
    }
    let k = lado as f32 / mayor as f32;
    let nw = ((img.w as f32 * k).round() as usize).max(1);
    let nh = ((img.h as f32 * k).round() as usize).max(1);
    redimensionar(img, nw, nh)
}

/// Recorte pequeño de una cara (con algo de margen) para enseñarla en la revisión.
pub fn miniatura(img: &Imagen, caja: Caja, lado: usize) -> Option<Imagen> {
    let [x1, y1, x2, y2] = ampliar(caja, 0.25, img.w, img.h);
    if x2 - x1 < 2 || y2 - y1 < 2 {
        return None;
    }
    Some(encoger(&recortar(img, x1, y1, x2 - x1, y2 - y1), lado))
}

/// Codifica en JPEG (para las vistas previas de la interfaz).
pub fn a_jpeg(img: &Imagen, calidad: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, calidad).encode(
        &img.data,
        img.w as u32,
        img.h as u32,
        image::ExtendedColorType::Rgb8,
    );
    out
}

/// Multiplica una caja por un factor (cambio de escala de la imagen).
pub fn escalar(c: Caja, k: f32) -> Caja {
    [c[0] * k, c[1] * k, c[2] * k, c[3] * k]
}

const ALFABETO: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 estándar (para imágenes en la interfaz y en el disco).
pub fn base64(datos: &[u8]) -> String {
    let mut out = String::with_capacity(datos.len().div_ceil(3) * 4);
    for trozo in datos.chunks(3) {
        let b = [trozo[0], *trozo.get(1).unwrap_or(&0), *trozo.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for k in 0..4 {
            if k <= trozo.len() {
                out.push(ALFABETO[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Lo contrario de `base64` (None si no es base64 válido).
pub fn desde_base64(texto: &str) -> Option<Vec<u8>> {
    let valor = |c: u8| ALFABETO.iter().position(|&x| x == c).map(|v| v as u32);
    let limpio: Vec<u8> = texto.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if limpio.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(limpio.len() / 4 * 3);
    for grupo in limpio.chunks(4) {
        let relleno = grupo.iter().rev().take_while(|&&c| c == b'=').count();
        let mut n = 0u32;
        for &c in &grupo[..4 - relleno] {
            n = n << 6 | valor(c)?;
        }
        n <<= 6 * relleno as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&bytes[..3 - relleno]);
    }
    Some(out)
}

/// serde para `Option<Imagen>` pequeñas (miniaturas): se guardan como JPEG en base64.
pub mod como_jpeg {
    use super::{a_jpeg, base64, desde_base64};
    use crate::tipos::Imagen;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(img: &Option<Imagen>, s: S) -> Result<S::Ok, S::Error> {
        match img {
            Some(i) => s.serialize_some(&base64(&a_jpeg(i, 90))),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Imagen>, D::Error> {
        let texto: Option<String> = Option::deserialize(d)?;
        Ok(texto.and_then(|t| {
            let bytes = desde_base64(&t)?;
            let rgb = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).ok()?.to_rgb8();
            let (w, h) = (rgb.width() as usize, rgb.height() as usize);
            Some(Imagen { data: rgb.into_raw(), w, h })
        }))
    }
}
