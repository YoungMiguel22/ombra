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

    // Mac: whisper.cpp (Metal) usa `@available`, que necesita
    // `___isPlatformVersionAtLeast` de la librería de compilador de clang.
    // Rust enlaza sin las librerías por defecto, así que hay que añadirla.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let salida = std::process::Command::new("xcrun")
            .args(["clang", "--print-resource-dir"])
            .output()
            .expect("no se encuentra clang (xcrun)");
        let dir = String::from_utf8_lossy(&salida.stdout).trim().to_string();
        println!("cargo:rustc-link-search=native={dir}/lib/darwin");
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
    }
}
