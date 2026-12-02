//! Pruebas del motor: `cargo test -p ombra-motor --release`
//! Necesitan ffmpeg (el de src-tauri/binaries vía OMBRA_FFMPEG, o el del sistema).

use std::path::PathBuf;

use std::collections::BTreeMap;

use ombra_motor::{
    analizar, ffmpeg, guardar, modelo, procesar_archivo, voz, Cara, CaraHallada, Control, Detector, Efecto, Imagen,
    Opciones, Plan, PresetVoz, Resultado, ZonaManual,
};

/// Detector simulado: una "cara" fija en el centro.
struct Falso;
impl Detector for Falso {
    fn detectar(&self, img: &Imagen, _alta: bool) -> Resultado<Vec<Cara>> {
        let (w, h) = (img.w as f32, img.h as f32);
        Ok(vec![Cara { caja: [w * 0.4, h * 0.3, w * 0.6, h * 0.7], puntuacion: 0.9 }])
    }
}

fn carpeta(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ombra-test-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ff(args: &[&str]) {
    ffmpeg::ejecutar(args, None).expect("ffmpeg falló");
}

fn opciones() -> Opciones {
    Opciones::default()
}

fn f0(x: &[f32], sr: usize) -> f32 {
    let n = 2048;
    let ini = x.len() / 2;
    let (mut mejor, mut lag) = (0f32, 1usize);
    for l in sr / 500..sr / 60 {
        let c: f32 = (0..n).map(|j| x[ini + j] * x[ini + j + l]).sum();
        if c > mejor {
            mejor = c;
            lag = l;
        }
    }
    sr as f32 / lag as f32
}

#[test]
fn voz_cambia_el_tono_y_conserva_la_duracion() {
    let sr = 24_000;
    let x: Vec<f32> = (0..sr * 2)
        .map(|i| {
            (1..=8)
                .map(|h| 0.3 / h as f32 * (2.0 * std::f32::consts::PI * 150.0 * h as f32 * i as f32 / sr as f32).sin())
                .sum()
        })
        .collect();
    let y = voz::anonimizar(&x, sr, PresetVoz::Grave, 1.0, &mut |_| {});
    assert_eq!(y.len(), x.len());
    let razon = f0(&y, sr) / f0(&x, sr);
    let esperado = voz::parametros(PresetVoz::Grave).unwrap().tono as f32;
    assert!((razon - esperado).abs() < 0.05, "razón de tono {razon}");
}

#[test]
fn ffmpeg_lee_la_rotacion_y_los_fps() {
    let i = ffmpeg::analizar_info(
        "  Duration: 00:00:03.00, start: 0.000000, bitrate: 143 kb/s\n\
         \x20 Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(progressive), 640x360, 64 kb/s, 29.97 fps, 29.97 tbr, 30k tbn (default)\n\
         \x20   Side data:\n\
         \x20     displaymatrix: rotation of -90.00 degrees\n\
         \x20 Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 48000 Hz, stereo, fltp, 128 kb/s (default)\n",
    );
    let v = i.video.unwrap();
    assert_eq!((v.w, v.h), (360, 640));
    assert_eq!(v.fps, "29.97");
    assert!(i.audio);
    assert_eq!(i.duracion, 3.0);
}

#[test]
fn video_tapa_cambia_la_voz_y_borra_metadatos() {
    let d = carpeta("video");
    let entrada = d.join("vídeo con tildes ñ.mp4");
    let e = entrada.to_str().unwrap();
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc=size=320x240:rate=25:duration=2",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=220:duration=2",
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-shortest",
        "-metadata",
        "location=+41.1189+001.2445/",
        "-metadata",
        "comment=secreto",
        e,
    ]);
    let mut fases = Vec::new();
    let salida =
        procesar_archivo(&entrada, &opciones(), Some(&Falso), &mut |p| fases.push(p.fase), &Control::new()).unwrap();
    assert!(salida.exists());
    let info = ffmpeg::informacion(&salida).unwrap();
    assert!(info.audio, "falta el audio");
    assert!((info.duracion - 2.0).abs() < 0.2);
    // metadatos: ffmpeg los mostraría al abrir el archivo
    let texto = String::from_utf8_lossy(
        &std::process::Command::new(ffmpeg::ruta_ffmpeg()).arg("-i").arg(&salida).output().unwrap().stderr,
    )
    .to_string();
    assert!(!texto.contains("41.1189") && !texto.contains("secreto"), "quedan metadatos");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn foto_aplica_la_orientacion_y_quita_exif() {
    let d = carpeta("foto");
    let entrada = d.join("foto.jpg");
    // JPEG 200x100 con un bloque EXIF que dice "girar 90°" (orientación 6)
    let img = image::RgbImage::from_pixel(200, 100, image::Rgb([128, 128, 128]));
    let mut jpg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 90).encode_image(&img).unwrap();
    let mut exif = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
    let mut app1 = vec![0xFF, 0xE1];
    app1.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
    app1.append(&mut exif);
    let mut con_exif = jpg[..2].to_vec();
    con_exif.extend(app1);
    con_exif.extend_from_slice(&jpg[2..]);
    std::fs::write(&entrada, con_exif).unwrap();

    let op = Opciones { efecto: Efecto::Negro, ..opciones() };
    let salida = procesar_archivo(&entrada, &op, Some(&Falso), &mut |_| {}, &Control::new()).unwrap();
    let res = image::open(&salida).unwrap();
    assert_eq!((res.width(), res.height()), (100, 200), "no se aplicó la orientación");
    let bytes = std::fs::read(&salida).unwrap();
    assert!(!bytes.windows(4).any(|w| w == b"Exif"), "quedan datos EXIF");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn audio_cambia_la_voz() {
    let d = carpeta("audio");
    let entrada = d.join("nota.wav");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=200:duration=1",
        "-metadata",
        "artist=Alguien",
        entrada.to_str().unwrap(),
    ]);
    let salida = procesar_archivo(&entrada, &opciones(), None, &mut |_| {}, &Control::new()).unwrap();
    assert!(salida.to_string_lossy().ends_with("_anonimo.wav"));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn cancelar_no_deja_archivos_a_medias() {
    let d = carpeta("cancelar");
    let entrada = d.join("largo.mp4");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc=size=640x360:rate=25:duration=8",
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        entrada.to_str().unwrap(),
    ]);
    let control = Control::new();
    let c2 = control.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        c2.cancelar();
    });
    assert!(procesar_archivo(&entrada, &opciones(), Some(&Falso), &mut |_| {}, &control).is_err());
    let parciales = std::fs::read_dir(&d)
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains("parcial"))
        .count();
    assert_eq!(parciales, 0);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn detector_real_carga_y_no_ve_caras_en_gris() {
    let det = modelo::crear_yunet(0.6).expect("no carga el modelo");
    let gris = Imagen { data: vec![128; 800 * 600 * 3], w: 800, h: 600 };
    let caras = det.detectar(&gris, true).expect("el modelo falla al ejecutarse");
    assert!(caras.is_empty(), "ve caras donde no hay: {caras:?}");
}

/// Foto con colores distintos en cada píxel (para notar si se ha tapado algo).
fn foto_de_colores(ruta: &std::path::Path, w: u32, h: u32) -> image::RgbImage {
    let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, 200]));
    img.save(ruta).unwrap();
    img
}

#[test]
fn revision_deja_caras_a_la_vista_y_tapa_zonas_a_mano() {
    let d = carpeta("revision-foto");
    let entrada = d.join("grupo.png");
    let original = foto_de_colores(&entrada, 300, 200);
    let op = Opciones { efecto: Efecto::Negro, ..opciones() };

    let a = analizar(&entrada, &op, Some(&Falso), &mut |_| {}, &Control::new()).unwrap();
    assert_eq!((a.w, a.h, a.caras.len()), (300, 200, 1));
    assert!(a.caras[0].miniatura.is_some(), "falta la miniatura de la cara");

    // la cara encontrada se deja a la vista y se tapa una esquina a mano
    let plan = Plan {
        visibles: vec![a.caras[0].id],
        manuales: vec![ZonaManual { caja: [10.0, 10.0, 60.0, 60.0], desde: 0, hasta: 0 }],
        efecto: None,
    };
    assert_eq!(a.tapadas(&plan), 1);
    let salida = guardar(&entrada, &a, &plan, &op, &mut |_| {}, &Control::new()).unwrap();
    let res = image::open(&salida).unwrap().to_rgb8();
    assert_eq!(res.get_pixel(150, 100), original.get_pixel(150, 100), "se tapó una cara que debía quedar a la vista");
    assert_eq!(res.get_pixel(35, 35).0, [0, 0, 0], "no se tapó la zona añadida a mano");

    // sin revisar (plan por defecto) se tapa la cara
    let salida = guardar(&entrada, &a, &Plan::default(), &op, &mut |_| {}, &Control::new()).unwrap();
    let res = image::open(&salida).unwrap().to_rgb8();
    assert_eq!(res.get_pixel(150, 100).0, [0, 0, 0], "no se tapó la cara");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn revision_de_video_sigue_la_cara_y_respeta_el_plan() {
    let d = carpeta("revision-video");
    let entrada = d.join("clip.mp4");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc=size=320x240:rate=25:duration=2",
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        entrada.to_str().unwrap(),
    ]);
    let op = Opciones { efecto: Efecto::Negro, voz: PresetVoz::Ninguna, ..opciones() };
    let a = analizar(&entrada, &op, Some(&Falso), &mut |_| {}, &Control::new()).unwrap();
    assert!((48..=52).contains(&a.fotogramas), "fotogramas: {}", a.fotogramas);
    assert_eq!(a.caras.len(), 1, "la misma cara en todos los fotogramas es una sola");
    assert_eq!(a.caras[0].tramos(), vec![(0, a.fotogramas - 1)]);
    assert!((a.segundo(25) - 1.0).abs() < 1e-6);

    // un fotograma suelto para la vista previa
    let f = ffmpeg::fotograma(&entrada, a.segundo(10), 160, 120).unwrap();
    assert_eq!(f.len(), 160 * 120 * 3);

    // la cara se deja a la vista; se tapa una esquina solo en el primer segundo
    let plan = Plan {
        visibles: vec![a.caras[0].id],
        manuales: vec![ZonaManual { caja: [0.0, 0.0, 120.0, 120.0], desde: 0, hasta: 24 }],
        efecto: None,
    };
    let salida = guardar(&entrada, &a, &plan, &op, &mut |_| {}, &Control::new()).unwrap();
    let brillo = |t: f64, x: usize, y: usize| {
        let f = ffmpeg::fotograma(&salida, t, 320, 240).unwrap();
        let i = (y * 320 + x) * 3;
        f[i..i + 3].iter().map(|v| *v as u32).sum::<u32>()
    };
    assert!(brillo(0.4, 50, 50) < 40, "la zona añadida no se tapó");
    assert!(brillo(1.6, 50, 50) > 40, "la zona se tapó fuera de su tramo");
    assert!(brillo(1.0, 160, 120) > 40, "se tapó la cara que debía quedar a la vista");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn tramos_de_una_cara() {
    let cajas: BTreeMap<usize, [f32; 4]> = [0, 1, 2, 7, 8, 20].into_iter().map(|f| (f, [0.0; 4])).collect();
    let c = CaraHallada { id: 1, cajas, miniatura: None };
    assert_eq!(c.tramos(), vec![(0, 2), (7, 8), (20, 20)]);
    assert_eq!(c.primera(), 0);
}
