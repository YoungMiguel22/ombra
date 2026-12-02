//! Si la tarjeta gráfica falla al guardar, el vídeo se guarda igual con la CPU.
//! Va en un archivo aparte porque fuerza `OMBRA_GPU` para todo el proceso.

use ombra_motor::{procesar_archivo, Cara, Control, Detector, Detectores, Imagen, Opciones, PresetVoz, Resultado};

struct Falso;
impl Detector for Falso {
    fn detectar(&self, img: &Imagen, _alta: bool) -> Resultado<Vec<Cara>> {
        let (w, h) = (img.w as f32, img.h as f32);
        Ok(vec![Cara { caja: [w * 0.4, h * 0.3, w * 0.6, h * 0.7], puntuacion: 0.9 }])
    }
}

#[test]
fn si_la_tarjeta_grafica_falla_se_usa_la_cpu() {
    // NVENC "forzado": en un equipo sin tarjeta NVIDIA falla al empezar a guardar
    std::env::set_var("OMBRA_GPU", "nvenc");
    let d = std::env::temp_dir().join(format!("ombra-test-gpu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let entrada = d.join("clip.mp4");
    let e = entrada.to_str().unwrap();
    ombra_motor::ffmpeg::ejecutar(
        &[
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=320x240:rate=25:duration=1",
            "-pix_fmt",
            "yuv420p",
            e,
        ],
        None,
    )
    .unwrap();
    let op = Opciones { voz: PresetVoz::Ninguna, gpu: true, ..Opciones::default() };
    let mut codificador = None;
    let salida = procesar_archivo(
        &entrada,
        &op,
        &Detectores::caras(&Falso),
        &mut |p| codificador = p.codificador.or(codificador.take()),
        &Control::new(),
    )
    .expect("no se guardó el vídeo");
    assert!(salida.exists());
    let usado = codificador.unwrap();
    assert!(usado == "h264_nvenc" || usado == "libx264", "{usado}");
    let parciales = std::fs::read_dir(&d)
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains("parcial"))
        .count();
    assert_eq!(parciales, 0);
    eprintln!("guardado con {usado}");
    let _ = std::fs::remove_dir_all(d);
}
