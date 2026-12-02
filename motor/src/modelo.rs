//! Carga del modelo de caras YuNet con tract (ONNX en Rust puro: no hace
//! falta ninguna DLL, así la versión portable funciona en cualquier equipo).
//! El modelo va incrustado dentro del ejecutable.

use std::io::Cursor;

use tract_onnx::prelude::*;

use crate::detector::{DetectorYuNet, Salidas, LADO};
use crate::tipos::{Error, Resultado};

/// face_detection_yunet_2023mar.onnx (OpenCV Zoo, MIT). Lo descarga `scripts/preparar`.
static MODELO: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../modelos/face_detection_yunet_2023mar.onnx"));

pub fn crear_yunet(umbral: f32) -> Resultado<DetectorYuNet> {
    let error = |e: TractError| Error::Modelo(e.to_string());
    let modelo = tract_onnx::onnx()
        .model_for_read(&mut Cursor::new(MODELO))
        .map_err(error)?
        .with_input_fact(0, f32::fact([1, 3, LADO, LADO]).into())
        .map_err(error)?
        .into_optimized()
        .map_err(error)?
        .into_runnable()
        .map_err(error)?;

    let ejecutar = move |datos: Vec<f32>| -> Resultado<Salidas> {
        let entrada: Tensor = tract_ndarray::Array4::from_shape_vec((1, 3, LADO, LADO), datos)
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
    };
    Ok(DetectorYuNet::con_ejecutor(Box::new(ejecutar), umbral))
}
