//! Pruebas del motor: `cargo test -p ombra-motor --release`
//! Necesitan ffmpeg (el de src-tauri/binaries vía OMBRA_FFMPEG, o el del sistema).

use std::path::PathBuf;

use std::collections::BTreeMap;

use ombra_motor::{
    analizar, ffmpeg, guardar, modelo, procesar_archivo, texto, voz, Calidad, Cara, Clase, Control, Detector,
    Detectores, Efecto, Hallazgo, Imagen, Opciones, Pitido, Plan, PresetVoz, Resultado, Transcriptor, ZonaManual,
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
    assert!(!v.hdr);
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
    let salida = procesar_archivo(
        &entrada,
        &opciones(),
        &Detectores::caras(&Falso),
        &mut |p| fases.push(p.fase),
        &Control::new(),
    )
    .unwrap();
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
    let salida = procesar_archivo(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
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
    let salida = procesar_archivo(&entrada, &opciones(), &Detectores::default(), &mut |_| {}, &Control::new()).unwrap();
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
    assert!(procesar_archivo(&entrada, &opciones(), &Detectores::caras(&Falso), &mut |_| {}, &control).is_err());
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

    let a = analizar(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    assert_eq!((a.w, a.h, a.hallazgos.len()), (300, 200, 1));
    assert!(a.hallazgos[0].miniatura.is_some(), "falta la miniatura de la cara");

    // la cara encontrada se deja a la vista y se tapa una esquina a mano
    let plan = Plan {
        visibles: vec![a.hallazgos[0].id],
        manuales: vec![ZonaManual::quieta([10.0, 10.0, 60.0, 60.0], 0, 0)],
        efecto: None,
        pitar: None,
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
    let a = analizar(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    assert!((48..=52).contains(&a.fotogramas), "fotogramas: {}", a.fotogramas);
    assert_eq!(a.hallazgos.len(), 1, "la misma cara en todos los fotogramas es una sola");
    assert_eq!(a.hallazgos[0].tramos(), vec![(0, a.fotogramas - 1)]);
    assert!((a.segundo(25) - 1.0).abs() < 1e-6);

    // un fotograma suelto para la vista previa
    let f = ffmpeg::fotograma(&entrada, a.segundo(10), 160, 120, false).unwrap();
    assert_eq!(f.len(), 160 * 120 * 3);

    // la cara se deja a la vista; se tapa una esquina solo en el primer segundo
    let plan = Plan {
        visibles: vec![a.hallazgos[0].id],
        manuales: vec![ZonaManual::quieta([0.0, 0.0, 120.0, 120.0], 0, 24)],
        efecto: None,
        pitar: None,
    };
    let salida = guardar(&entrada, &a, &plan, &op, &mut |_| {}, &Control::new()).unwrap();
    let brillo = |t: f64, x: usize, y: usize| {
        let f = ffmpeg::fotograma(&salida, t, 320, 240, false).unwrap();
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
    let c = Hallazgo { id: 1, clase: Clase::Cara, cajas, miniatura: None };
    assert_eq!(c.tramos(), vec![(0, 2), (7, 8), (20, 20)]);
    assert_eq!(c.primera(), 0);
}

/// Detector de texto simulado: un "cartel" fijo en la esquina de arriba a la izquierda.
struct FalsoTexto;
impl Detector for FalsoTexto {
    fn detectar(&self, img: &Imagen, _alta: bool) -> Resultado<Vec<Cara>> {
        let (w, h) = (img.w as f32, img.h as f32);
        Ok(vec![Cara { caja: [w * 0.05, h * 0.05, w * 0.35, h * 0.15], puntuacion: 0.9 }])
    }
}

#[test]
fn el_texto_se_tapa_entero_como_un_rectangulo() {
    let d = carpeta("texto-foto");
    let entrada = d.join("calle.png");
    foto_de_colores(&entrada, 300, 200);
    let op = Opciones { efecto: Efecto::Negro, ..opciones() };
    let det = Detectores { caras: Some(&Falso), texto: Some(&FalsoTexto), voz: None };
    let a = analizar(&entrada, &op, &det, &mut |_| {}, &Control::new()).unwrap();
    let clases: Vec<Clase> = a.hallazgos.iter().map(|h| h.clase).collect();
    assert_eq!(clases, vec![Clase::Cara, Clase::Texto]);
    let ids: Vec<u32> = a.hallazgos.iter().map(|h| h.id).collect();
    assert_ne!(ids[0], ids[1], "cara y texto con el mismo id");

    let salida = guardar(&entrada, &a, &Plan::default(), &op, &mut |_| {}, &Control::new()).unwrap();
    let res = image::open(&salida).unwrap().to_rgb8();
    // las esquinas del recuadro del texto también quedan tapadas (no es un óvalo)
    assert_eq!(res.get_pixel(16, 11).0, [0, 0, 0], "esquina del texto sin tapar");
    assert_eq!(res.get_pixel(104, 29).0, [0, 0, 0], "esquina del texto sin tapar");

    // sin buscar texto, solo queda la cara
    let op = Opciones { texto: false, ..op };
    let a = analizar(&entrada, &op, &det, &mut |_| {}, &Control::new()).unwrap();
    assert_eq!(a.hallazgos.len(), 1);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn el_texto_de_un_video_se_sigue_aunque_se_busque_a_saltos() {
    let d = carpeta("texto-video");
    let entrada = d.join("calle.mp4");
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
    let det = Detectores { caras: Some(&Falso), texto: Some(&FalsoTexto), voz: None };
    let a = analizar(&entrada, &opciones(), &det, &mut |_| {}, &Control::new()).unwrap();
    let texto = a.hallazgos.iter().find(|h| h.clase == Clase::Texto).expect("no se encontró el texto");
    // se busca cada ~medio segundo, pero se tapa en todos los fotogramas
    assert_eq!(texto.tramos(), vec![(0, a.fotogramas - 1)]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn manchas_de_texto_a_recuadros() {
    // mapa 40x20 con una "línea de texto" de 20x4 y un píxel suelto
    let (w, h) = (40, 20);
    let mut mapa = vec![0f32; w * h];
    for y in 8..12 {
        for x in 10..30 {
            mapa[y * w + x] = 0.9;
        }
    }
    mapa[2 * w + 2] = 0.95;
    let cajas = texto::cajas_de_texto(&mapa, w, h);
    assert_eq!(cajas.len(), 1, "{cajas:?}");
    let c = cajas[0].caja;
    assert!(c[0] < 10.0 && c[2] > 30.0 && c[1] < 8.0 && c[3] > 12.0, "no se agrandó: {c:?}");
}

#[test]
fn detector_de_texto_real_encuentra_una_matricula() {
    // 900x300 con una matrícula "4821 KLM" en x 210..590, y 135..195 aprox.
    let img = image::open(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/datos/matricula.png")).unwrap().to_rgb8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let im = Imagen { data: img.into_raw(), w, h };
    let det = modelo::crear_texto().expect("no carga el modelo de texto");
    let cajas = det.detectar(&im, false).expect("el modelo de texto falla al ejecutarse");
    assert_eq!(cajas.len(), 1, "{cajas:?}");
    let c = cajas[0].caja;
    assert!(c[0] < 220.0 && c[2] > 580.0 && c[1] < 145.0 && c[3] > 190.0, "no cubre la matrícula: {c:?}");
    // a fondo (imagen entera + mosaicos) sigue siendo una sola matrícula
    let a_fondo = det.detectar(&im, true).unwrap();
    assert_eq!(a_fondo.len(), 1, "{a_fondo:?}");
    // y en una imagen gris no ve texto
    let gris = Imagen { data: vec![128; 800 * 600 * 3], w: 800, h: 600 };
    assert!(det.detectar(&gris, true).unwrap().is_empty());
}

#[test]
fn whisper_transcribe_y_sugiere_datos_personales() {
    // necesita el modelo (scripts/preparar) y una voz grabada en OMBRA_PRUEBA_VOZ
    let (Some(modelo), Ok(voz)) = (ombra_motor::transcripcion::buscar_modelo(), std::env::var("OMBRA_PRUEBA_VOZ"))
    else {
        eprintln!("sin modelo de Whisper o sin OMBRA_PRUEBA_VOZ: se salta la prueba");
        return;
    };
    // OMBRA_GPU=1: con la tarjeta gráfica, si hay
    let gpu = std::env::var("OMBRA_GPU").is_ok_and(|v| v == "1");
    let w = ombra_motor::transcripcion::Whisper::cargar(&modelo, gpu).expect("no carga Whisper");
    eprintln!("tarjeta: {:?}", w.tarjeta());
    let x = ffmpeg::audio_mono(std::path::Path::new(&voz), ombra_motor::transcripcion::FRECUENCIA_WHISPER).unwrap();
    let t = std::time::Instant::now();
    let forzado = std::env::var("OMBRA_IDIOMA_VOZ").ok();
    let (palabras, idioma) = w.transcribir(&x, forzado.as_deref(), &mut |_| {}, &Control::new()).unwrap();
    eprintln!("{:.1} s de audio en {:?} · idioma {idioma:?}", x.len() as f32 / 16000.0, t.elapsed());
    for p in &palabras {
        eprintln!("{:6.2}-{:6.2} {}{}", p.desde, p.hasta, if p.sugerida { "* " } else { "  " }, p.texto);
    }
    assert!(!palabras.is_empty());
    // el mismo modelo sirve para varias transcripciones seguidas (cada archivo de la cola)
    for _ in 0..3 {
        let (otra, _) = w.transcribir(&x, forzado.as_deref(), &mut |_| {}, &Control::new()).unwrap();
        assert_eq!(otra.len(), palabras.len());
    }
    // y se puede cancelar
    let cancelado = Control::new();
    cancelado.cancelar();
    assert!(matches!(w.transcribir(&x, None, &mut |_| {}, &cancelado), Err(ombra_motor::Error::Cancelado)));

    // de principio a fin: analizar, pitar lo sugerido y guardar
    let d = carpeta("whisper");
    let entrada = d.join("nota.wav");
    std::fs::copy(&voz, &entrada).unwrap();
    let det = Detectores { voz: Some(&w), ..Detectores::default() };
    let op = Opciones { voz: PresetVoz::Ninguna, ..opciones() };
    let a = analizar(&entrada, &op, &det, &mut |_| {}, &Control::new()).unwrap();
    assert!(a.palabras.iter().any(|p| p.sugerida), "no sugiere nada");
    let mut pitadas = None;
    let salida =
        guardar(&entrada, &a, &Plan::default(), &op, &mut |p| pitadas = p.palabras.or(pitadas), &Control::new())
            .unwrap();
    assert!(salida.exists());
    assert_eq!(pitadas, Some(a.palabras.iter().filter(|p| p.sugerida).count()));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn sugerencias_de_datos_personales() {
    use ombra_motor::transcripcion::{sugerir, tramos, Palabra};
    let frase = "Hola, buenos días. Me llamo laura martínez y vivo en Valencia, en la calle mayor número 23. \
                 Mi teléfono es 654. Tres más uno, nueve ocho siete. I think so. Gracias.";
    let mut p: Vec<Palabra> = frase
        .split_whitespace()
        .enumerate()
        .map(|(i, t)| Palabra { texto: t.into(), desde: i as f64 * 0.4, hasta: i as f64 * 0.4 + 0.3, sugerida: false })
        .collect();
    sugerir(&mut p);
    let marcadas: Vec<&str> = p.iter().filter(|p| p.sugerida).map(|p| p.texto.as_str()).collect();
    assert_eq!(
        marcadas,
        ["laura", "martínez", "Valencia,", "mayor", "número", "23.", "654.", "Tres", "uno,", "nueve", "ocho", "siete."]
    );
    // "Tres" y "uno," se tapan de un tirón, con "más" en medio
    let t = tramos(&p.iter().filter(|p| p.sugerida).collect::<Vec<_>>());
    assert!(t.iter().any(|(a, b)| *a < p[23].desde && *b > p[25].hasta), "{t:?}");
}

#[test]
fn el_pitido_tapa_solo_su_tramo() {
    use ombra_motor::transcripcion::pitar;
    let sr = 16_000;
    let mut y = vec![0.5f32; sr * 2];
    pitar(&mut y, sr, &[(0.5, 1.0)], Pitido::Silencio);
    assert_eq!(y[sr / 4], 0.5, "se tocó fuera del tramo");
    assert_eq!(y[sr * 3 / 4], 0.0, "no se silenció");
    assert_eq!(y[sr * 3 / 2], 0.5, "se tocó fuera del tramo");
    let mut y = vec![0.0f32; sr * 2];
    pitar(&mut y, sr, &[(0.5, 1.0)], Pitido::Pitido);
    assert!(y[sr * 3 / 4 - 20..sr * 3 / 4 + 20].iter().any(|v| v.abs() > 0.2), "no hay pitido");
}

#[test]
fn foto_heic_del_iphone_se_guarda_como_jpeg() {
    let d = carpeta("heic");
    let entrada = d.join("IMG_0001.HEIC");
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/datos/foto.heic"), &entrada).unwrap();
    let op = Opciones { efecto: Efecto::Negro, ..opciones() };
    let salida = procesar_archivo(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    assert!(salida.to_string_lossy().ends_with("IMG_0001_anonimo.jpg"), "{salida:?}");
    let res = image::open(&salida).unwrap().to_rgb8();
    assert_eq!((res.width(), res.height()), (320, 240));
    let c = res.get_pixel(160, 120).0;
    assert!(c.iter().all(|v| *v < 10), "no se tapó la cara: {c:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn gif_animado_se_tapa_y_se_guarda_como_gif() {
    let d = carpeta("gif");
    let entrada = d.join("meme.gif");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc=size=160x120:rate=10:duration=1",
        entrada.to_str().unwrap(),
    ]);
    let op = Opciones { efecto: Efecto::Negro, ..opciones() };
    let salida = procesar_archivo(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    assert!(salida.to_string_lossy().ends_with("meme_anonimo.gif"), "{salida:?}");
    let info = ffmpeg::informacion(&salida).unwrap();
    assert!((info.duracion - 1.0).abs() < 0.2, "duración {}", info.duracion);
    let f = ffmpeg::fotograma(&salida, 0.5, 160, 120, false).unwrap();
    let i = (60 * 160 + 80) * 3;
    assert!(f[i..i + 3].iter().all(|v| *v < 30), "no se tapó la cara en el GIF");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn se_avisa_de_pistas_de_audio_y_subtitulos_quitados() {
    let d = carpeta("pistas");
    let srt = d.join("subs.srt");
    std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:01,000\nMe llamo Laura\n").unwrap();
    let entrada = d.join("peli.mkv");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc=size=160x120:rate=10:duration=1",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=200:duration=1",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=400:duration=1",
        "-i",
        srt.to_str().unwrap(),
        "-map",
        "0",
        "-map",
        "1",
        "-map",
        "2",
        "-map",
        "3",
        "-c:v",
        "libx264",
        "-c:a",
        "aac",
        "-c:s",
        "srt",
        entrada.to_str().unwrap(),
    ]);
    let op = Opciones { voz: PresetVoz::Ninguna, ..opciones() };
    let a = analizar(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    assert_eq!(a.quitado, (1, 1));
    let mut quitado = None;
    let salida =
        guardar(&entrada, &a, &Plan::default(), &op, &mut |p| quitado = p.quitado.or(quitado), &Control::new())
            .unwrap();
    assert_eq!(quitado, Some((1, 1)));
    let info = ffmpeg::informacion(&salida).unwrap();
    assert_eq!((info.pistas_audio, info.subtitulos), (1, 0));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn la_calidad_reducida_ocupa_menos_que_la_alta() {
    let d = carpeta("calidad");
    let entrada = d.join("clip.mp4");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=640x360:rate=25:duration=2",
        "-c:v",
        "libx264",
        "-crf",
        "10",
        "-pix_fmt",
        "yuv420p",
        entrada.to_str().unwrap(),
    ]);
    let tam = |calidad| {
        let op = Opciones { calidad, gpu: false, voz: PresetVoz::Ninguna, ..opciones() };
        let s = procesar_archivo(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
        std::fs::metadata(s).unwrap().len()
    };
    let (alta, reducida) = (tam(Calidad::Alta), tam(Calidad::Reducida));
    assert!(reducida * 2 < alta, "alta {alta} B, reducida {reducida} B");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn ffprobe_lee_el_giro_las_pistas_y_los_subtitulos() {
    let json = r#"{
      "streams": [
        { "codec_type": "video", "width": 1920, "height": 1080, "avg_frame_rate": "30000/1001",
          "r_frame_rate": "30000/1001", "nb_frames": "300",
          "side_data_list": [ { "side_data_type": "Display Matrix", "rotation": -90 } ] },
        { "codec_type": "audio" },
        { "codec_type": "audio" },
        { "codec_type": "subtitle" },
        { "codec_type": "video", "width": 600, "height": 600, "disposition": { "attached_pic": 1 } }
      ],
      "format": { "duration": "10.010000" }
    }"#;
    let i = ffmpeg::analizar_ffprobe(json).unwrap();
    let v = i.video.unwrap();
    assert_eq!((v.w, v.h), (1080, 1920), "no se aplicó el giro");
    assert_eq!(v.fps, "30000/1001");
    assert!((v.fps_num - 29.97).abs() < 0.01);
    assert_eq!(v.fotogramas, 300);
    assert!(!v.hdr);
    assert_eq!((i.audio, i.pistas_audio, i.subtitulos), (true, 2, 1));
    assert!((i.duracion - 10.01).abs() < 1e-6);
    // un MP3 con carátula es un audio, no un vídeo
    let mp3 = r#"{"streams":[{"codec_type":"audio"},{"codec_type":"video","width":500,"height":500,
                  "disposition":{"attached_pic":1}}],"format":{"duration":"3.0"}}"#;
    assert!(ffmpeg::analizar_ffprobe(mp3).unwrap().video.is_none());
}

#[test]
fn el_analisis_se_puede_guardar_en_disco_y_recuperar() {
    let d = carpeta("guardar-analisis");
    let entrada = d.join("grupo.png");
    foto_de_colores(&entrada, 300, 200);
    let a = analizar(&entrada, &opciones(), &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    let json = serde_json::to_string(&a).unwrap();
    let b: ombra_motor::Analisis = serde_json::from_str(&json).unwrap();
    assert_eq!((b.w, b.h, b.hallazgos.len()), (a.w, a.h, a.hallazgos.len()));
    assert_eq!(b.hallazgos[0].cajas, a.hallazgos[0].cajas);
    let m = b.hallazgos[0].miniatura.as_ref().expect("se perdió la miniatura");
    let o = a.hallazgos[0].miniatura.as_ref().unwrap();
    assert_eq!((m.w, m.h), (o.w, o.h));
    // y con lo recuperado se guarda igual
    let salida = guardar(&entrada, &b, &Plan::default(), &opciones(), &mut |_| {}, &Control::new()).unwrap();
    assert!(salida.exists());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn base64_ida_y_vuelta() {
    use ombra_motor::imagen::{base64, desde_base64};
    for datos in [&b""[..], b"f", b"fo", b"foo", b"foobar", &[0, 255, 7, 128, 64]] {
        assert_eq!(desde_base64(&base64(datos)).unwrap(), datos);
    }
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    assert!(desde_base64("no es base64!").is_none());
}

#[test]
fn una_zona_marcada_a_mano_sigue_el_movimiento() {
    // un cuadrado con dibujo que cruza la imagen de izquierda a derecha en 2 s
    let d = carpeta("seguir");
    let entrada = d.join("movil.mp4");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "color=c=gray:s=320x240:r=25:d=2",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=s=40x40:r=25:d=2",
        "-filter_complex",
        "[0:v][1:v]overlay=x='20+t*120':y=100",
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        entrada.to_str().unwrap(),
    ]);
    let op = Opciones { voz: PresetVoz::Ninguna, texto: false, ..opciones() };
    let a = analizar(&entrada, &op, &Detectores::caras(&Sin), &mut |_| {}, &Control::new()).unwrap();
    // marcada en el segundo 1 (x ≈ 140..180)
    let cajas =
        ombra_motor::seguir::seguir_zona(&entrada, &a, [140.0, 100.0, 180.0, 140.0], 25, &mut |_| {}, &Control::new())
            .unwrap();
    assert!(cajas.len() > 40, "solo se siguió en {} fotogramas", cajas.len());
    let centro = |f: usize| cajas.get(&f).map(|c| (c[0] + c[2]) / 2.0);
    // el centro va de x = 50 (fotograma 2) a x = 266 (fotograma 47)
    let (ini, fin) = (centro(2).expect("no llegó al principio"), centro(47).expect("no llegó al final"));
    assert!((ini - 50.0).abs() < 10.0, "al principio está en {ini}");
    assert!((fin - 266.0).abs() < 10.0, "al final está en {fin}");

    // al guardar se tapa donde está en cada fotograma, no donde se marcó
    let desde = *cajas.keys().next().unwrap();
    let hasta = *cajas.keys().last().unwrap();
    let zona = ZonaManual { caja: [140.0, 100.0, 180.0, 140.0], desde, hasta, seguida: Some(cajas) };
    let plan = Plan { manuales: vec![zona], ..Plan::default() };
    let op = Opciones { efecto: Efecto::Negro, ..op };
    let salida = guardar(&entrada, &a, &plan, &op, &mut |_| {}, &Control::new()).unwrap();
    let brillo = |t: f64, x: usize, y: usize| {
        let f = ffmpeg::fotograma(&salida, t, 320, 240, false).unwrap();
        let i = (y * 320 + x) * 3;
        f[i..i + 3].iter().map(|v| *v as u32).sum::<u32>()
    };
    // en el fotograma 10 (0,4 s) el cuadrado está hacia x = 88
    assert!(brillo(0.4, 88, 120) < 40, "no se tapó el objeto en su sitio");
    assert!(brillo(0.4, 160, 120) > 200, "se tapó donde se marcó en lugar de donde estaba");
    let _ = std::fs::remove_dir_all(d);
}

/// Detector que no encuentra nada.
struct Sin;
impl Detector for Sin {
    fn detectar(&self, _img: &Imagen, _alta: bool) -> Resultado<Vec<Cara>> {
        Ok(Vec::new())
    }
}

/// Color de la barra `i` (de 7) de unas barras de colores en la fila `y`.
fn barra(f: &[u8], w: usize, y: usize, i: usize) -> [u8; 3] {
    let k = (y * w + (i * 2 + 1) * w / 14) * 3;
    [f[k], f[k + 1], f[k + 2]]
}

#[test]
fn video_hdr_del_iphone_se_ve_con_sus_colores() {
    // HLG 10 bits en BT.2020, como graba un iPhone (barras de colores)
    let d = carpeta("hdr");
    let entrada = d.join("IMG_0002.MOV");
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/datos/hlg.mov"), &entrada).unwrap();
    let info = ffmpeg::informacion(&entrada).unwrap();
    assert!(info.video.as_ref().unwrap().hdr, "no se detectó el HDR");
    let texto = "  Stream #0:0: Video: hevc (Main 10) (hvc1 / 0x31637668), yuv420p10le(tv, bt2020nc/bt2020/arib-std-b67), 640x360, 30 fps\n";
    assert!(ffmpeg::analizar_info(texto).video.unwrap().hdr);

    // leído tal cual, sale apagado: el cian tiene demasiado rojo
    let apagado = ffmpeg::fotograma(&entrada, 0.5, 320, 180, false).unwrap();
    assert!(barra(&apagado, 320, 50, 2)[0] > 65, "{:?}", barra(&apagado, 320, 50, 2));
    let bien = ffmpeg::fotograma(&entrada, 0.5, 320, 180, true).unwrap();
    let cian = barra(&bien, 320, 50, 2);
    assert!(cian[0] < 55 && cian[2] > 100, "cian {cian:?}");

    // el análisis y el vídeo guardado usan los colores corregidos
    let op = Opciones { voz: PresetVoz::Ninguna, ..opciones() };
    let a = analizar(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    assert!(a.hdr);
    let salida = procesar_archivo(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    let s = ffmpeg::informacion(&salida).unwrap().video.unwrap();
    assert!(!s.hdr, "la salida debe ser SDR");
    let f = ffmpeg::fotograma(&salida, 0.5, 320, 180, false).unwrap();
    let cian = barra(&f, 320, 50, 2);
    assert!(cian[0] < 60 && cian[2] > 95, "cian guardado {cian:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn el_video_guardado_conserva_los_colores() {
    // los reproductores leen los vídeos HD con la matriz BT.709: el rojo
    // tiene que seguir siendo el mismo rojo, sin desviarse
    let d = carpeta("colores");
    let entrada = d.join("barras.mp4");
    let e = entrada.to_str().unwrap();
    // barras de colores al 75 %
    let cols = [[191, 191, 191], [191, 191, 0], [0, 191, 191], [0, 191, 0], [191, 0, 191], [191, 0, 0], [0, 0, 191]];
    let png = d.join("barras.png");
    image::RgbImage::from_fn(640, 360, |x, _| image::Rgb(cols[(x as usize * 7) / 640])).save(&png).unwrap();
    ff(&[
        "-v",
        "error",
        "-y",
        "-loop",
        "1",
        "-framerate",
        "25",
        "-t",
        "1",
        "-i",
        png.to_str().unwrap(),
        "-c:v",
        "libx264",
        "-crf",
        "0",
        "-vf",
        "scale=out_color_matrix=bt709:out_range=tv:out_primaries=bt709:out_transfer=bt709,format=yuv444p",
        e,
    ]);
    let op = Opciones { voz: PresetVoz::Ninguna, calidad: Calidad::Alta, ..opciones() };
    let salida = procesar_archivo(&entrada, &op, &Detectores::caras(&Falso), &mut |_| {}, &Control::new()).unwrap();
    let crudo = d.join("crudo.rgb");
    ff(&[
        "-v",
        "error",
        "-y",
        "-i",
        salida.to_str().unwrap(),
        "-frames:v",
        "1",
        "-vf",
        "scale=in_color_matrix=bt709:in_range=tv",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        crudo.to_str().unwrap(),
    ]);
    let f = std::fs::read(&crudo).unwrap();
    let rojo = barra(&f, 640, 100, 5);
    assert!((rojo[0] as i32 - 191).abs() < 10 && rojo[1] < 12 && rojo[2] < 12, "rojo {rojo:?}");
    let amarillo = barra(&f, 640, 100, 1);
    assert!((amarillo[1] as i32 - 190).abs() < 10, "amarillo {amarillo:?}");
    let _ = std::fs::remove_dir_all(d);
}

/// Transcriptor simulado: dice "Laura" entre 1,0 y 1,5 s.
struct FalsoVoz;
impl Transcriptor for FalsoVoz {
    fn transcribir(
        &self,
        _audio: &[f32],
        _idioma: Option<&str>,
        _avance: &mut dyn FnMut(f32),
        _control: &Control,
    ) -> Resultado<(Vec<ombra_motor::Palabra>, Option<String>)> {
        let p = |t: &str, desde, hasta, sugerida| ombra_motor::Palabra { texto: t.into(), desde, hasta, sugerida };
        Ok((vec![p("Soy", 0.4, 0.8, false), p("Laura", 1.0, 1.5, true)], Some("es".into())))
    }
}

/// Energía de la frecuencia `hz` en un trozo (Goertzel).
fn energia(x: &[f32], sr: usize, hz: f32) -> f32 {
    let w = 2.0 * std::f32::consts::PI * hz / sr as f32;
    let (mut s1, mut s2) = (0f32, 0f32);
    for v in x {
        let s = v + 2.0 * w.cos() * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    (s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2) / x.len() as f32
}

#[test]
fn se_puede_escuchar_un_trozo_tal_cual_y_como_quedara() {
    let d = carpeta("escuchar");
    let entrada = d.join("nota.wav");
    ff(&["-v", "error", "-y", "-f", "lavfi", "-i", "sine=frequency=220:duration=3", entrada.to_str().unwrap()]);
    let det = Detectores { voz: Some(&FalsoVoz), ..Detectores::default() };
    let op = Opciones { voz: PresetVoz::Ninguna, ..opciones() };
    let a = analizar(&entrada, &op, &det, &mut |_| {}, &Control::new()).unwrap();
    let plan = Plan::default();
    let leer = |wav: &[u8]| -> (usize, Vec<f32>) {
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        let sr = u32::from_le_bytes(wav[24..28].try_into().unwrap()) as usize;
        let x = wav[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32767.0).collect();
        (sr, x)
    };
    // de 0,5 a 2,5 s: "Laura" queda entre 0,5 y 1,0 s del trozo
    let (sr, original) = leer(&ombra_motor::escuchar(&entrada, &a, &plan, &op, 0.5, 2.0, false).unwrap());
    assert!((original.len() as f32 / sr as f32 - 2.0).abs() < 0.05, "{} muestras", original.len());
    let (_, queda) = leer(&ombra_motor::escuchar(&entrada, &a, &plan, &op, 0.5, 2.0, true).unwrap());
    let trozo = |x: &[f32], a: f32, b: f32| x[(a * sr as f32) as usize..(b * sr as f32) as usize].to_vec();
    let pitido = trozo(&queda, 0.6, 0.9);
    assert!(energia(&pitido, sr, 1000.0) > 10.0 * energia(&pitido, sr, 220.0), "no suena el pitido");
    let fuera = trozo(&queda, 1.3, 1.8);
    assert!(energia(&fuera, sr, 220.0) > 10.0 * energia(&fuera, sr, 1000.0), "se pitó fuera de la palabra");
    let antes = trozo(&original, 0.6, 0.9);
    assert!(energia(&antes, sr, 220.0) > 10.0 * energia(&antes, sr, 1000.0), "el original no debe pitar");
    // si se deja "Laura" sin tapar, no pita
    let sin = Plan { pitar: Some(vec![]), ..Plan::default() };
    let (_, libre) = leer(&ombra_motor::escuchar(&entrada, &a, &sin, &op, 0.5, 2.0, true).unwrap());
    let t = trozo(&libre, 0.6, 0.9);
    assert!(energia(&t, sr, 220.0) > 10.0 * energia(&t, sr, 1000.0));
    let _ = std::fs::remove_dir_all(d);
}

/// En qué esquinas hay rojo (la marca de las pruebas de giro).
fn esquinas_rojas(f: &[u8], w: usize, h: usize) -> Vec<&'static str> {
    let rojo = |x: usize, y: usize| {
        let k = (y * w + x) * 3;
        f[k] > 180 && f[k + 2] < 90
    };
    [("arriba-izq", 5, 5), ("arriba-der", w - 6, 5), ("abajo-izq", 5, h - 6), ("abajo-der", w - 6, h - 6)]
        .into_iter()
        .filter(|(_, x, y)| rojo(*x, *y))
        .map(|(n, _, _)| n)
        .collect()
}

/// Detector simulado que no encuentra caras, pero apunta en qué esquinas ve la
/// marca roja (para saber si al análisis le llegan las imágenes derechas).
#[derive(Default)]
struct MiraEsquinas(std::sync::Mutex<Vec<Vec<&'static str>>>);
impl Detector for MiraEsquinas {
    fn detectar(&self, img: &Imagen, _alta: bool) -> Resultado<Vec<Cara>> {
        self.0.lock().unwrap().push(esquinas_rojas(&img.data, img.w, img.h));
        Ok(Vec::new())
    }
}

impl MiraEsquinas {
    /// Lo que ha visto (y lo olvida).
    fn visto(&self) -> Vec<Vec<&'static str>> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

#[test]
fn fotos_giradas_del_movil_salen_derechas() {
    // guardadas apaisadas (320x240) con la marca arriba a la izquierda y la orden
    // de girarlas 90° a la derecha: el HEIC como un iPhone (en el contenedor y en
    // el EXIF a la vez, que no se debe aplicar dos veces) y el JPG solo en el EXIF
    let d = carpeta("fotos-giradas");
    let op = Opciones { voz: PresetVoz::Ninguna, texto: false, ..opciones() };
    for nombre in ["girada.heic", "girada.jpg"] {
        let entrada = d.join(nombre);
        std::fs::copy(format!("{}/tests/datos/{nombre}", env!("CARGO_MANIFEST_DIR")), &entrada).unwrap();
        let mira = MiraEsquinas::default();
        let a = analizar(&entrada, &op, &Detectores::caras(&mira), &mut |_| {}, &Control::new()).unwrap();
        assert_eq!((a.w, a.h), (240, 320), "{nombre}: tamaño analizado");
        let visto = mira.visto();
        assert!(!visto.is_empty() && visto.iter().all(|e| e == &["arriba-der"]), "{nombre}: análisis {visto:?}");
        let salida = guardar(&entrada, &a, &Plan::default(), &op, &mut |_| {}, &Control::new()).unwrap();
        let img = image::open(&salida).unwrap().to_rgb8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        assert_eq!((w, h), (240, 320), "{nombre}: tamaño guardado");
        assert_eq!(esquinas_rojas(img.as_raw(), w, h), ["arriba-der"], "{nombre}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn videos_girados_del_movil_salen_derechos() {
    let d = carpeta("videos-girados");
    let base = d.join("base.mp4");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "color=c=0x2828c8:s=320x240:r=25:d=1[b];color=c=0xe61414:s=80x60:r=25[r];[b][r]overlay=0:0:shortest=1",
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        base.to_str().unwrap(),
    ]);
    // giro (en el sentido de las agujas del reloj, como lo guardan los móviles) -> tamaño y esquina esperados
    let casos = [("-90", (240, 320), "arriba-der"), ("180", (320, 240), "abajo-der"), ("90", (240, 320), "abajo-izq")];
    let op = Opciones { voz: PresetVoz::Ninguna, texto: false, ..opciones() };
    for (giro, tam, esquina) in casos {
        let entrada = d.join(format!("girado{giro}.mp4"));
        ff(&[
            "-v",
            "error",
            "-y",
            "-display_rotation:v:0",
            giro,
            "-i",
            base.to_str().unwrap(),
            "-c",
            "copy",
            entrada.to_str().unwrap(),
        ]);
        let mira = MiraEsquinas::default();
        let a = analizar(&entrada, &op, &Detectores::caras(&mira), &mut |_| {}, &Control::new()).unwrap();
        assert_eq!((a.w, a.h), tam, "giro {giro}: tamaño analizado");
        let visto = mira.visto();
        assert!(!visto.is_empty() && visto.iter().all(|e| e == &[esquina]), "giro {giro}: análisis {visto:?}");
        // lo que se ve en la revisión
        let vista = ffmpeg::fotograma(&entrada, 0.5, tam.0, tam.1, false).unwrap();
        assert_eq!(esquinas_rojas(&vista, tam.0, tam.1), [esquina], "giro {giro}: revisión");
        let salida = guardar(&entrada, &a, &Plan::default(), &op, &mut |_| {}, &Control::new()).unwrap();
        let v = ffmpeg::informacion(&salida).unwrap().video.unwrap();
        assert_eq!((v.w, v.h), tam, "giro {giro}: tamaño guardado");
        let f = ffmpeg::fotograma(&salida, 0.5, tam.0, tam.1, false).unwrap();
        assert_eq!(esquinas_rojas(&f, tam.0, tam.1), [esquina], "giro {giro}: guardado");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn categorias_de_las_etiquetas_de_los_moviles() {
    use ombra_motor::informe::{dato_de_clave, Dato};
    let casos = [
        // iPhone (MOV)
        ("com.apple.quicktime.location.ISO6709", "+40.4168-003.7038+650.000/", Some(Dato::Ubicacion)),
        ("com.apple.quicktime.location.accuracy.horizontal", "4.7", Some(Dato::Ubicacion)),
        ("com.apple.quicktime.make", "Apple", Some(Dato::Dispositivo)),
        ("com.apple.quicktime.model", "iPhone", Some(Dato::Dispositivo)),
        ("com.apple.quicktime.software", "17.0", Some(Dato::Software)),
        ("com.apple.quicktime.creationdate", "2024-05-01T10:00:00+0200", Some(Dato::Fecha)),
        ("com.apple.quicktime.content.identifier", "ABCD-1234", Some(Dato::Identificador)),
        ("com.apple.quicktime.full-frame-rate-playback-intent", "1", None),
        // Android (MP4)
        ("location", "+40.4168-003.7038/", Some(Dato::Ubicacion)),
        ("location-eng", "+40.4168-003.7038/", Some(Dato::Ubicacion)),
        ("com.android.version", "14", Some(Dato::Software)),
        ("com.android.capture.fps", "30.000000", None),
        ("creation_time", "2024-05-01T08:00:00.000000Z", Some(Dato::Fecha)),
        // lo que escribe el contenedor o el propio ffmpeg
        ("major_brand", "isom", None),
        ("handler_name", "VideoHandle", None),
        ("vendor_id", "[0][0][0][0]", None),
        ("encoder", "Lavf61.7.100", None),
        ("encoder", "Lavc61.19.100 libx264", None),
        ("language", "und", None),
        // audios
        ("artist", "Ana", Some(Dato::Autor)),
        ("title", "Entrevista", Some(Dato::Comentario)),
        ("comment", "x", Some(Dato::Comentario)),
        ("date", "2024", Some(Dato::Fecha)),
        ("encoder", "Grabadora 2.1", Some(Dato::Software)),
        ("comment", "", None),
    ];
    for (k, v, esperado) in casos {
        assert_eq!(dato_de_clave(k, v), esperado, "{k} = {v}");
    }
}

/// Guarda sin revisar y devuelve el informe del aviso de "listo".
fn informe_de(entrada: &std::path::Path, op: &Opciones, det: &Detectores) -> ombra_motor::informe::Informe {
    let a = analizar(entrada, op, det, &mut |_| {}, &Control::new()).unwrap();
    let mut informe = None;
    guardar(entrada, &a, &Plan::default(), op, &mut |p| informe = p.informe.or(informe.take()), &Control::new())
        .unwrap();
    informe.expect("sin informe al terminar")
}

#[test]
fn el_informe_dice_que_datos_ocultos_tenia_la_foto_y_que_ya_no_estan() {
    use ombra_motor::informe::{datos_ocultos, Dato::*};
    let d = carpeta("informe-foto");
    let op = Opciones { texto: false, ..opciones() };
    let datos = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/datos/");
    for (nombre, esperado) in [
        ("con-datos.jpg", vec![Ubicacion, Dispositivo, Fecha, Autor, Software, Identificador, Otros]),
        ("con-datos.png", vec![Autor, Comentario]),
        // una copia pequeña de la foto sin tapar, dentro del EXIF
        ("con-miniatura.jpg", vec![Miniatura]),
        ("matricula.png", vec![]),
    ] {
        let entrada = d.join(nombre);
        std::fs::copy(format!("{datos}{nombre}"), &entrada).unwrap();
        assert_eq!(datos_ocultos(&entrada), esperado, "{nombre}");
        let inf = informe_de(&entrada, &op, &Detectores::caras(&Falso));
        assert_eq!(inf.datos, esperado, "{nombre}");
        assert!(inf.quedan.is_empty(), "{nombre}: el resultado aún tiene {:?}", inf.quedan);
        assert_eq!(inf.caras, (1, 1));
        assert!(!inf.voz, "una foto no tiene voz");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn el_informe_de_un_video_y_un_audio_del_movil() {
    use ombra_motor::informe::Dato::*;
    let d = carpeta("informe-video");
    let video = d.join("VID_20240501.mp4");
    let etiquetas = [
        "location=+40.4168-003.7038/",
        "com.android.version=14",
        "creation_time=2024-05-01T08:00:00Z",
        "make=Fabricante Falso",
        "comment=prueba",
    ];
    let mut args = vec!["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=160x120:rate=10:duration=1"];
    args.extend(["-f", "lavfi", "-i", "sine=frequency=220:duration=1", "-c:v", "libx264", "-c:a", "aac"]);
    for e in &etiquetas {
        args.extend(["-metadata", e]);
    }
    args.extend(["-movflags", "use_metadata_tags", video.to_str().unwrap()]);
    ff(&args);
    let op = Opciones { texto: false, ..opciones() };
    let inf = informe_de(&video, &op, &Detectores::caras(&Falso));
    assert_eq!(inf.datos, [Ubicacion, Dispositivo, Fecha, Software, Comentario]);
    assert!(inf.quedan.is_empty(), "el vídeo guardado aún tiene {:?}", inf.quedan);
    assert!(inf.caras.1 >= 1 && inf.caras.0 == inf.caras.1);
    assert!(inf.voz, "se cambió la voz");

    let audio = d.join("nota.mp3");
    ff(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=220:duration=1",
        "-metadata",
        "artist=Ana Ejemplo",
        "-metadata",
        "title=Entrevista",
        "-metadata",
        "date=2024",
        audio.to_str().unwrap(),
    ]);
    let inf = informe_de(&audio, &opciones(), &Detectores::default());
    assert_eq!(inf.datos, [Fecha, Autor, Comentario]);
    assert!(inf.quedan.is_empty(), "el audio guardado aún tiene {:?}", inf.quedan);
    assert_eq!(inf.caras, (0, 0));
    let _ = std::fs::remove_dir_all(d);
}
