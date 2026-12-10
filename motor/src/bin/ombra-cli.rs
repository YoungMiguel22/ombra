//! Ombra por consola (para procesar carpetas en lote o en scripts).
//!
//!   ombra-cli foto.jpg video.mp4 carpeta/ [--voz neutra|grave|aguda|robot|ninguna]
//!                 [--efecto pixelar|desenfocar|negro] [--precision normal|alta]
//!                 [--texto si|no] [--pitido pitido|silencio|ninguno]
//!                 [--calidad normal|alta|reducida] [--gpu si|no] [--idioma-voz auto|ca|es|en|eu|fr|gl|pt]
//!                 [--salida CARPETA] [--confianza 0.45] [--idioma ca|es|en|eu|fr|gl|pt]
//!
//! El idioma de los mensajes sale de --idioma, de OMBRA_IDIOMA o de LANG.

use std::io::Write;
use std::path::PathBuf;

use ombra_motor::transcripcion::{buscar_modelo, Whisper};

use ombra_motor::{
    es_resultado, idioma_valido, modelo, procesar_archivo, tipo_de, tr, Calidad, Control, Detector, Detectores, Efecto,
    Fase, Opciones, Pitido, Precision, PresetVoz, Tipo, Transcriptor,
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
        Fase::Transcribiendo => tr(idioma, "transcrivint", "transcribiendo", "transcribing"),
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
            "--texto" => {
                op.texto = match valor("--texto").as_str() {
                    "si" | "sí" | "yes" | "1" => true,
                    "no" | "0" => false,
                    _ => no_valido(idioma, "--texto"),
                }
            }
            "--idioma-voz" => {
                let v = valor("--idioma-voz");
                op.idioma_voz = (v != "auto").then_some(v);
            }
            "--calidad" => {
                op.calidad = Calidad::desde(&valor("--calidad")).unwrap_or_else(|| no_valido(idioma, "--calidad"))
            }
            "--gpu" => {
                op.gpu = match valor("--gpu").as_str() {
                    "si" | "sí" | "yes" | "1" => true,
                    "no" | "0" => false,
                    _ => no_valido(idioma, "--gpu"),
                }
            }
            "--pitido" => {
                op.pitido = Pitido::desde(&valor("--pitido")).unwrap_or_else(|| no_valido(idioma, "--pitido"))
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

    let mut caras: Option<Box<dyn Detector>> = None;
    let mut texto: Option<Box<dyn Detector>> = None;
    let mut whisper: Option<Option<Whisper>> = None;
    let total = archivos.len();
    let mut errores = 0;
    for (i, ruta) in archivos.iter().enumerate() {
        println!("[{}/{}] {}", i + 1, total, ruta.display());
        if tipo_de(ruta) != Some(Tipo::Audio) && caras.is_none() {
            match modelo::crear_yunet(op.confianza) {
                Ok(d) => caras = Some(Box::new(d)),
                Err(e) => salir(idioma, &e.mensaje(idioma)),
            }
            if op.texto {
                match modelo::crear_texto() {
                    Ok(d) => texto = Some(Box::new(d)),
                    Err(e) => salir(idioma, &e.mensaje(idioma)),
                }
            }
        }
        if tipo_de(ruta) != Some(Tipo::Imagen) && op.pitido != Pitido::Ninguno && whisper.is_none() {
            whisper = Some(match buscar_modelo().map(|m| Whisper::cargar(&m, op.gpu)) {
                Some(Ok(w)) => {
                    if let Some(tarjeta) = w.tarjeta() {
                        let texto = tr(
                            idioma,
                            "La veu es transcriu amb",
                            "La voz se transcribe con",
                            "Speech is transcribed with",
                        );
                        eprintln!("{texto}: {tarjeta}");
                    }
                    Some(w)
                }
                Some(Err(e)) => salir(idioma, &e.mensaje(idioma)),
                None => {
                    eprintln!(
                        "{}",
                        tr(
                            idioma,
                            "Avís: no s'ha trobat el model de Whisper; no es taparan les dades personals dites en veu alta.",
                            "Aviso: no se encuentra el modelo de Whisper; no se pitarán datos personales dichos en voz alta.",
                            "Warning: the Whisper model was not found; spoken personal data will not be bleeped.",
                        )
                    );
                    None
                }
            });
        }
        let voz = whisper.as_ref().and_then(|w| w.as_ref()).map(|w| w as &dyn Transcriptor);
        let detectores = Detectores { caras: caras.as_deref(), texto: texto.as_deref(), voz };
        let mut informe = None;
        let mut emitir = |p: ombra_motor::Progreso| {
            print!("\r   {:<10} {:>3} %   ", nombre_fase(idioma, p.fase), (p.avance * 100.0).round());
            let _ = std::io::stdout().flush();
            if p.informe.is_some() {
                informe = p.informe;
            }
        };
        match procesar_archivo(ruta, &op, &detectores, &mut emitir, &Control::new()) {
            Ok(s) => {
                println!("\n   -> {}", s.display());
                if let Some(i) = informe {
                    let lista = |l: &[ombra_motor::informe::Dato]| {
                        l.iter().map(|d| d.nombre(idioma)).collect::<Vec<_>>().join(", ")
                    };
                    if !i.quedan.is_empty() {
                        println!(
                            "   {} {}",
                            tr(
                                idioma,
                                "ATENCIÓ: encara té dades ocultes:",
                                "ATENCIÓN: aún tiene datos ocultos:",
                                "WARNING: still has hidden data:"
                            ),
                            lista(&i.quedan)
                        );
                    } else if !i.datos.is_empty() {
                        println!(
                            "   {} {}",
                            tr(idioma, "dades ocultes esborrades:", "datos ocultos borrados:", "hidden data removed:"),
                            lista(&i.datos)
                        );
                    }
                }
            }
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
             \x20 --texto si|no                            tapar també el text: matrícules, cartells... (per defecte: si)\n\
             \x20 --pitido pitido|silencio|ninguno         dades personals dites en veu alta (per defecte: pitido)\n\
             \x20 --idioma-voz auto|ca|es|en|eu|fr|gl|pt   idioma del que es diu (per defecte: auto)\n\
             \x20 --calidad normal|alta|reducida           qualitat del que es desa (reducida = fitxers petits)\n\
             \x20 --gpu si|no                              fer servir la targeta gràfica: transcriure i desar vídeo (per defecte: si)\n\
             \x20 --salida CARPETA                         on es desa (per defecte: al costat de l'original)\n\
             \x20 --confianza 0.45                         més baix = troba més cares\n\
             \x20 --idioma ca|es|en|eu|fr|gl|pt            idioma dels missatges",
            "Uso: ombra-cli ARCHIVOS_O_CARPETAS... [opciones]\n\n\
             \x20 --voz neutra|grave|aguda|robot|ninguna   cambio de voz (por defecto: neutra)\n\
             \x20 --efecto pixelar|desenfocar|negro        cómo se tapan las caras (por defecto: pixelar)\n\
             \x20 --precision normal|alta                  alta = encuentra caras pequeñas en vídeos (más lento)\n\
             \x20 --texto si|no                            tapar también el texto: matrículas, carteles... (por defecto: si)\n\
             \x20 --pitido pitido|silencio|ninguno         datos personales dichos en voz alta (por defecto: pitido)\n\
             \x20 --idioma-voz auto|ca|es|en|eu|fr|gl|pt   idioma de lo que se dice (por defecto: auto)\n\
             \x20 --calidad normal|alta|reducida           calidad de lo que se guarda (reducida = archivos pequeños)\n\
             \x20 --gpu si|no                              usar la tarjeta gráfica: transcribir y guardar vídeo (por defecto: si)\n\
             \x20 --salida CARPETA                         dónde se guarda (por defecto: junto al original)\n\
             \x20 --confianza 0.45                         más bajo = encuentra más caras\n\
             \x20 --idioma ca|es|en|eu|fr|gl|pt            idioma de los mensajes",
            "Usage: ombra-cli FILES_OR_FOLDERS... [options]\n\n\
             \x20 --voz neutra|grave|aguda|robot|ninguna   voice change (default: neutra = another person)\n\
             \x20 --efecto pixelar|desenfocar|negro        how faces are covered (default: pixelar = pixelate)\n\
             \x20 --precision normal|alta                  alta = finds small faces in videos (slower)\n\
             \x20 --texto si|no                            also cover text: licence plates, signs... (default: si)\n\
             \x20 --pitido pitido|silencio|ninguno         spoken personal data: bleep, silence or none (default: pitido)\n\
             \x20 --idioma-voz auto|ca|es|en|eu|fr|gl|pt   language that is spoken (default: auto)\n\
             \x20 --calidad normal|alta|reducida           output quality (reducida = small files)\n\
             \x20 --gpu si|no                              use the graphics card: transcription and video saving (default: si)\n\
             \x20 --salida FOLDER                          where to save (default: next to the original)\n\
             \x20 --confianza 0.45                         lower = finds more faces\n\
             \x20 --idioma ca|es|en|eu|fr|gl|pt            message language",
        )
    );
    std::process::exit(if msg.is_empty() { 0 } else { 2 })
}
