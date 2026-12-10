//! Fotos: se abren aplicando la orientación EXIF del móvil, se buscan las
//! caras y el texto, se tapan (las que diga el plan) y se guardan de nuevo. Al
//! recodificar no se copia ningún metadato (EXIF, GPS, modelo del móvil...).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};

use crate::ffmpeg;
use crate::imagen::{miniatura, tapar_zona};
use crate::procesar::{ruta_salida, Avisador, Tipo, LADO_MINIATURA};
use crate::revision::{Analisis, Clase, Hallazgo, Plan};
use crate::tipos::{Control, Detectores, Error, Fase, Imagen, Opciones, Progreso, Resultado};

/// Abre la foto ya girada según la orientación EXIF del móvil.
pub fn abrir(ruta: &Path) -> Resultado<Imagen> {
    let intento = (|| -> Result<RgbImage, image::ImageError> {
        let mut dec = ImageReader::open(ruta)?.with_guessed_format()?.into_decoder()?;
        let orientacion = dec.orientation()?;
        let mut img = DynamicImage::from_decoder(dec)?;
        img.apply_orientation(orientacion);
        Ok(img.to_rgb8())
    })();
    match intento {
        Ok(rgb) => {
            let (w, h) = (rgb.width() as usize, rgb.height() as usize);
            Ok(Imagen { data: rgb.into_raw(), w, h })
        }
        Err(e) => {
            // último recurso: que lo abra ffmpeg
            let info = ffmpeg::informacion(ruta).map_err(|_| Error::Abrir(e.to_string()))?;
            let v = info.video.ok_or_else(|| Error::Abrir(e.to_string()))?;
            let r = ruta.to_string_lossy();
            let datos = ffmpeg::ejecutar(
                &[
                    "-v",
                    "error",
                    "-i",
                    &r,
                    "-frames:v",
                    "1",
                    "-vf",
                    &ffmpeg::escala(v.w, v.h, v.hdr),
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgb24",
                    "pipe:1",
                ],
                None,
            )?;
            if datos.len() < v.w * v.h * 3 {
                return Err(Error::Abrir(e.to_string()));
            }
            Ok(Imagen { data: datos[..v.w * v.h * 3].to_vec(), w: v.w, h: v.h })
        }
    }
}

/// Busca las caras (y el texto) de la foto. Siempre a fondo: una foto se
/// analiza una sola vez.
pub fn analizar_foto(
    ruta: &Path,
    op: &Opciones,
    det: &Detectores,
    av: &mut Avisador,
    control: &Control,
) -> Resultado<Analisis> {
    av.avisar(Progreso::nuevo(Fase::Analizando, 0.0));
    let img = abrir(ruta)?;
    control.comprobar()?;
    let mut caras = det.caras.ok_or("falta el detector de caras")?.detectar(&img, true)?;
    control.comprobar()?;
    av.avisar(Progreso::nuevo(Fase::Analizando, 0.5).con_caras(caras.len()));
    let mut textos = match det.texto {
        Some(t) if op.texto => t.detectar(&img, true)?,
        _ => Vec::new(),
    };
    control.comprobar()?;
    // de izquierda a derecha, como se leen
    caras.sort_by(|a, b| a.caja[0].total_cmp(&b.caja[0]));
    textos.sort_by(|a, b| a.caja[1].total_cmp(&b.caja[1]).then(a.caja[0].total_cmp(&b.caja[0])));
    let hallazgos = caras
        .iter()
        .map(|c| (Clase::Cara, c))
        .chain(textos.iter().map(|t| (Clase::Texto, t)))
        .enumerate()
        .map(|(i, (clase, c))| Hallazgo {
            id: i as u32 + 1,
            clase,
            cajas: BTreeMap::from([(0, c.caja)]),
            miniatura: miniatura(&img, c.caja, LADO_MINIATURA),
        })
        .collect::<Vec<_>>();
    av.avisar(Progreso::nuevo(Fase::Analizando, 0.99).con_caras(hallazgos.len()));
    Ok(Analisis {
        tipo: Tipo::Imagen,
        w: img.w,
        h: img.h,
        fotogramas: 1,
        fps: 0.0,
        hallazgos,
        palabras: Vec::new(),
        idioma_voz: None,
        quitado: (0, 0),
        fps_texto: String::new(),
        hdr: false,
        audio: false,
        imagen: Some(img),
    })
}

/// Tapa lo que diga el plan y guarda la foto sin metadatos.
pub fn guardar_foto(
    ruta: &Path,
    a: &Analisis,
    plan: &Plan,
    op: &Opciones,
    av: &mut Avisador,
    control: &Control,
) -> Resultado<PathBuf> {
    let tapadas = a.tapadas(plan);
    av.avisar(Progreso::nuevo(Fase::Guardando, 0.5).con_caras(tapadas));
    let mut img = match &a.imagen {
        Some(i) => i.clone(),
        None => abrir(ruta)?,
    };
    control.comprobar()?;
    for (c, forma) in a.cajas_en(0, plan) {
        tapar_zona(&mut img, c, forma, op.efecto, 1.0);
    }

    let ext = ruta.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let ext_salida = match ext.as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "tif" | "tiff" => ext.clone(),
        // HEIC (iPhone) y AVIF no se pueden escribir: JPEG, que abre cualquier programa
        "heic" | "heif" | "avif" => "jpg".to_string(),
        _ => "png".to_string(),
    };
    let destino = ruta_salida(ruta, op.carpeta_salida.as_deref(), &ext_salida)?;
    let rgb = RgbImage::from_raw(img.w as u32, img.h as u32, img.data).ok_or_else(|| Error::Abrir("RGB".into()))?;
    let guardar = || -> Result<(), image::ImageError> {
        match ext_salida.as_str() {
            "jpg" | "jpeg" => {
                let f = BufWriter::new(File::create(&destino)?);
                JpegEncoder::new_with_quality(f, op.calidad.elegir(92, 97, 85)).encode_image(&rgb)
            }
            "webp" => rgb.save_with_format(&destino, ImageFormat::WebP),
            "tif" | "tiff" => rgb.save_with_format(&destino, ImageFormat::Tiff),
            _ => rgb.save_with_format(&destino, ImageFormat::Png),
        }
    };
    if let Err(e) = guardar() {
        let _ = std::fs::remove_file(&destino);
        return Err(Error::Guardar(e.to_string()));
    }
    let mut fin = Progreso::nuevo(Fase::Listo, 1.0).con_caras(tapadas);
    fin.salida = Some(destino.clone());
    av.avisar(fin);
    Ok(destino)
}
