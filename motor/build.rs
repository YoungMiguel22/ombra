// Comprueba que el modelo de caras está descargado antes de compilar
// (va incrustado dentro del ejecutable).
use std::path::Path;

fn main() {
    let modelo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../modelos/face_detection_yunet_2023mar.onnx");
    println!("cargo:rerun-if-changed={}", modelo.display());
    let ok = std::fs::metadata(&modelo).map(|m| m.len() > 100_000).unwrap_or(false);
    if !ok {
        panic!(
            "\n\nFalta el modelo de caras en {}.\nEjecuta primero:\n  Windows:  powershell -ExecutionPolicy Bypass -File scripts\\preparar.ps1\n  Linux:    bash scripts/preparar.sh\n\n",
            modelo.display()
        );
    }
}
