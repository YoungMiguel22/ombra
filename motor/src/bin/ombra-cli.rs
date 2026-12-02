//! Ombra por consola (para procesar carpetas en lote o en scripts).
//!
//!   ombra-cli foto.jpg video.mp4 carpeta/ [--voz neutra|grave|aguda|robot|ninguna]
//!                 [--efecto pixelar|desenfocar|negro] [--precision normal|alta]
//!                 [--salida CARPETA] [--confianza 0.45] [--idioma ca|es|en]
//!
//! El idioma de los mensajes sale de --idioma, de OMBRA_IDIOMA o de LANG.

use std::io::Write;
use std::path::PathBuf;

use ombra_motor::{
    es_resultado, idioma_valido, modelo, procesar_archivo, tipo_de, tr, Control, Detector, Efecto, Fase, Opciones,
    Precision, PresetVoz, Tipo,
};

fn idioma_del_sistema() -> &'static str {
    for var in ["OMBRA_IDIOMA", "LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(v) = std::env::var(var) {
            if !v.is_empty() && v != "C" && v != "POSIX" {
                return idioma_valido(&v);
            }
        }
    }
    "en"
}

fn nombre_fase(idioma: &str, f: Fase) -> &'static str {
    match f {
        Fase::Analizando => tr(idioma, "cares", "caras", "faces"),
        Fase::Revision => tr(idioma, "revisió", "revisión", "review"),
        Fase::Voz => tr(idioma, "veu", "voz", "voice"),
        Fase::Guardando => tr(idioma, "desant", "guardando", "saving"),
        Fase::Listo => tr(idioma, "fet", "listo", "done"),
        Fase::Error => "error",
        Fase::Cancelado => tr(idioma, "cancel·lat", "cancelado", "cancelled"),
    }
}

fn main() {
    // primero el idioma, para que todos los mensajes salgan ya traducidos
    let crudos: Vec<String> = std::env::args().skip(1).collect();
    let mut idioma = idioma_del_sistema();
    if let Some(i) = crudos.iter().position(|a| a == "--idioma") {
        if let Some(v) = crudos.get(i + 1) {
            idioma = idioma_valido(v);
        }
    }

    let mut op = Opciones::default();
    let mut rutas = Vec::new();
    let mut args = crudos.into_iter();
    while let Some(a) = args.next() {
        let mut valor = |nombre: &str| {
            args.next().unwrap_or_else(|| {
                salir(
                    idioma,
                    &format!("{} {nombre}", tr(idioma, "falta el valor de", "falta el valor de", "missing value for")),
                )
            })
        };
        match a.as_str() {
            "--voz" => op.voz = PresetVoz::desde(&valor("--voz")).unwrap_or_else(|| no_valido(idioma, "--voz")),
            "--efecto" => {
                op.efecto = Efecto::desde(&valor("--efecto")).unwrap_or_else(|| no_valido(idioma, "--efecto"))
            }
            "--precision" => {
                op.precision =
                    Precision::desde(&valor("--precision")).unwrap_or_else(|| no_valido(idioma, "--precision"))
            }
            "--salida" => op.carpeta_salida = Some(PathBuf::from(valor("--salida"))),
            "--confianza" => {
                op.confianza = valor("--confianza").parse().unwrap_or_else(|_| no_valido(idioma, "--confianza"))
            }
            "--idioma" => {
                valor("--idioma");
            }
            "-h" | "--help" | "--ayuda" | "--ajuda" => salir(idioma, ""),
            _ => rutas.push(PathBuf::from(a)),
        }
    }

    let mut archivos = Vec::new();
    for r in rutas {
        if r.is_dir() {
            let mut hijos: Vec<PathBuf> =
                std::fs::read_dir(&r).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default();
            hijos.sort();
            archivos.extend(hijos.into_iter().filter(|p| tipo_de(p).is_some() && !es_resultado(p)));
        } else {
            archivos.push(r);
        }
    }
    if archivos.is_empty() {
        salir(idioma, "");
    }

    let mut detector: Option<Box<dyn Detector>> = None;
    let total = archivos.len();
    let mut errores = 0;
    for (i, ruta) in archivos.iter().enumerate() {
        println!("[{}/{}] {}", i + 1, total, ruta.display());
        if tipo_de(ruta) != Some(Tipo::Audio) && detector.is_none() {
            match modelo::crear_yunet(op.confianza) {
                Ok(d) => detector = Some(Box::new(d)),
                Err(e) => salir(idioma, &e.mensaje(idioma)),
            }
        }
        let mut emitir = |p: ombra_motor::Progreso| {
            print!("\r   {:<10} {:>3} %   ", nombre_fase(idioma, p.fase), (p.avance * 100.0).round());
            let _ = std::io::stdout().flush();
        };
        match procesar_archivo(ruta, &op, detector.as_deref(), &mut emitir, &Control::new()) {
            Ok(s) => println!("\n   -> {}", s.display()),
            Err(e) => {
                errores += 1;
                println!("\n   {}", e.mensaje(idioma));
            }
        }
    }
    std::process::exit(if errores > 0 { 1 } else { 0 });
}

fn no_valido(idioma: &str, que: &str) -> ! {
    salir(idioma, &format!("{} {que}", tr(idioma, "valor no vàlid per a", "valor no válido para", "invalid value for")))
}

fn salir(idioma: &str, msg: &str) -> ! {
    if !msg.is_empty() {
        eprintln!("Error: {msg}\n");
    }
    eprintln!(
        "{}",
        tr(
            idioma,
            "Ús: ombra-cli FITXERS_O_CARPETES... [opcions]\n\n\
             \x20 --voz neutra|grave|aguda|robot|ninguna   canvi de veu (per defecte: neutra)\n\
             \x20 --efecto pixelar|desenfocar|negro        com es tapen les cares (per defecte: pixelar)\n\
             \x20 --precision normal|alta                  alta = troba cares petites en vídeos (més lent)\n\
             \x20 --salida CARPETA                         on es desa (per defecte: al costat de l'original)\n\
             \x20 --confianza 0.45                         més baix = troba més cares\n\
             \x20 --idioma ca|es|en                        idioma dels missatges",
            "Uso: ombra-cli ARCHIVOS_O_CARPETAS... [opciones]\n\n\
             \x20 --voz neutra|grave|aguda|robot|ninguna   cambio de voz (por defecto: neutra)\n\
             \x20 --efecto pixelar|desenfocar|negro        cómo se tapan las caras (por defecto: pixelar)\n\
             \x20 --precision normal|alta                  alta = encuentra caras pequeñas en vídeos (más lento)\n\
             \x20 --salida CARPETA                         dónde se guarda (por defecto: junto al original)\n\
             \x20 --confianza 0.45                         más bajo = encuentra más caras\n\
             \x20 --idioma ca|es|en                        idioma de los mensajes",
            "Usage: ombra-cli FILES_OR_FOLDERS... [options]\n\n\
             \x20 --voz neutra|grave|aguda|robot|ninguna   voice change (default: neutra = another person)\n\
             \x20 --efecto pixelar|desenfocar|negro        how faces are covered (default: pixelar = pixelate)\n\
             \x20 --precision normal|alta                  alta = finds small faces in videos (slower)\n\
             \x20 --salida FOLDER                          where to save (default: next to the original)\n\
             \x20 --confianza 0.45                         lower = finds more faces\n\
             \x20 --idioma ca|es|en                        message language",
        )
    );
    std::process::exit(if msg.is_empty() { 0 } else { 2 })
}
