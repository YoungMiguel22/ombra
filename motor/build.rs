// Comprueba que los modelos están descargados antes de compilar
// (van incrustados dentro del ejecutable).
use std::path::Path;

fn main() {
    for nombre in ["face_detection_yunet_2023mar.onnx", "text_detection_en_ppocrv3_2023may.onnx"] {
        let modelo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../modelos").join(nombre);
        println!("cargo:rerun-if-changed={}", modelo.display());
        let ok = std::fs::metadata(&modelo).map(|m| m.len() > 100_000).unwrap_or(false);
        if !ok {
            panic!(
                "\n\nFalta el modelo {}.\nEjecuta primero:\n  Windows:  powershell -ExecutionPolicy Bypass -File scripts\\preparar.ps1\n  Linux:    bash scripts/preparar.sh\n\n",
                modelo.display()
            );
        }
    }
}
