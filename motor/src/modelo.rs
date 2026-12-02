//! Carga de los modelos con tract (ONNX en Rust puro: no hace falta ninguna
//! DLL, así la versión portable funciona en cualquier equipo). Los modelos van
//! incrustados dentro del ejecutable.

use std::io::Cursor;

use tract_onnx::prelude::*;

use crate::detector::{DetectorYuNet, Ejecutor, Salidas, LADO};
use crate::texto::{DetectorTexto, LADO_TEXTO};
use crate::tipos::{Error, Resultado};

/// face_detection_yunet_2023mar.onnx (OpenCV Zoo, MIT). Lo descarga `scripts/preparar`.
static MODELO_CARAS: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../modelos/face_detection_yunet_2023mar.onnx"));

/// text_detection_en_ppocrv3_2023may.onnx (PaddleOCR vía OpenCV Zoo, Apache 2.0).
static MODELO_TEXTO: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../modelos/text_detection_en_ppocrv3_2023may.onnx"));

/// Prepara un modelo con entrada [1, 3, lado, lado] y devuelve quién lo ejecuta.
fn cargar(bytes: &'static [u8], lado: usize) -> Resultado<Ejecutor> {
    let error = |e: TractError| Error::Modelo(e.to_string());
    let modelo = tract_onnx::onnx()
        .model_for_read(&mut Cursor::new(bytes))
        .map_err(error)?
        .with_input_fact(0, f32::fact([1, 3, lado, lado]).into())
        .map_err(error)?
        .into_optimized()
        .map_err(error)?
        .into_runnable()
        .map_err(error)?;

    Ok(Box::new(move |datos: Vec<f32>| -> Resultado<Salidas> {
        let entrada: Tensor = tract_ndarray::Array4::from_shape_vec((1, 3, lado, lado), datos)
            .map_err(|e| Error::Modelo(e.to_string()))?
            .into();
        let salidas = modelo.run(tvec!(entrada.into())).map_err(|e| Error::Modelo(e.to_string()))?;
        salidas
            .iter()
            .map(|t| {
                let datos = t.as_slice::<f32>().map_err(|e| Error::Modelo(e.to_string()))?.to_vec();
                Ok((t.shape().to_vec(), datos))
            })
            .collect()
    }))
}

pub fn crear_yunet(umbral: f32) -> Resultado<DetectorYuNet> {
    Ok(DetectorYuNet::con_ejecutor(cargar(MODELO_CARAS, LADO)?, umbral))
}

pub fn crear_texto() -> Resultado<DetectorTexto> {
    Ok(DetectorTexto::con_ejecutor(cargar(MODELO_TEXTO, LADO_TEXTO)?))
}
