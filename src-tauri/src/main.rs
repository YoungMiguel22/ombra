//! Ombra: aplicación de escritorio (Tauri 2).
//!
//! La interfaz (carpeta `ui/`) solo muestra y pide cosas; todo el trabajo lo
//! hace el motor en Rust, en un hilo aparte que procesa la cola de archivos.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use ombra_motor::{
    es_resultado, idioma_valido, modelo, procesar_archivo, tipo_de, tr, Control, Detector, Efecto, Error, Fase,
    Opciones, Precision, PresetVoz, Progreso, Tipo,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

// ---------------------------------------------------------------------------
// Ajustes (se guardan en ajustes.json)
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Ajustes {
    efecto: String,
    voz: String,
    precision: String,
    carpeta_salida: Option<String>,
    confianza: f32,
    /// "ca", "es" o "en". `None` = aún no elegido: la interfaz lo pregunta al abrir.
    idioma: Option<String>,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            efecto: "pixelar".into(),
            voz: "neutra".into(),
            precision: "normal".into(),
            carpeta_salida: None,
            confianza: 0.45,
            idioma: None,
        }
    }
}

impl Ajustes {
    fn opciones(&self) -> Opciones {
        Opciones {
            efecto: Efecto::desde(&self.efecto).unwrap_or(Efecto::Pixelar),
            voz: PresetVoz::desde(&self.voz).unwrap_or(PresetVoz::Neutra),
            precision: Precision::desde(&self.precision).unwrap_or(Precision::Normal),
            carpeta_salida: self.carpeta_salida.as_ref().map(PathBuf::from),
            confianza: self.confianza.clamp(0.2, 0.9),
        }
    }
}

/// Versión portable: si junto al .exe hay un archivo `portable.txt`, los
/// ajustes se guardan ahí al lado (no deja rastro en el equipo).
fn carpeta_datos(app: &AppHandle) -> PathBuf {
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        if dir.join("portable.txt").exists() {
            return dir.join("Ombra-datos");
        }
    }
    app.path().app_config_dir().unwrap_or_else(|_| std::env::temp_dir().join("ombra"))
}

fn ruta_ajustes(app: &AppHandle) -> PathBuf {
    carpeta_datos(app).join("ajustes.json")
}

fn leer_ajustes_disco(app: &AppHandle) -> Ajustes {
    let mut a: Ajustes =
        std::fs::read_to_string(ruta_ajustes(app)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if a.carpeta_salida.as_ref().is_some_and(|c| !Path::new(c).is_dir()) {
        a.carpeta_salida = None;
    }
    a.idioma = a.idioma.as_deref().map(|i| idioma_valido(i).to_string());
    if a.idioma.is_none() {
        if let Some(i) = idioma_del_instalador() {
            a.idioma = Some(i);
            guardar_ajustes_disco(app, &a);
        }
    }
    a
}

/// Idioma elegido en el asistente de instalación de Windows: el instalador
/// deja su código de idioma (LANGID) en `idioma-instalador.txt`.
fn idioma_del_instalador() -> Option<String> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let texto = std::fs::read_to_string(dir.join("idioma-instalador.txt")).ok()?;
    let id: u32 = texto.trim().parse().ok()?;
    let idioma = match id & 0x3ff {
        0x03 => "ca", // català (1027)
        0x0a => "es", // castellano (1034, 3082...)
        _ => "en",
    };
    Some(idioma.to_string())
}

fn idioma_actual(estado: &Estado) -> String {
    estado.ajustes.lock().unwrap().idioma.clone().unwrap_or_else(|| "en".into())
}

fn guardar_ajustes_disco(app: &AppHandle, a: &Ajustes) {
    let ruta = ruta_ajustes(app);
    if let Some(dir) = ruta.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(t) = serde_json::to_string_pretty(a) {
        let _ = std::fs::write(ruta, t);
    }
}

// ---------------------------------------------------------------------------
// Cola de trabajos
// ---------------------------------------------------------------------------
struct Trabajo {
    id: String,
    ruta: PathBuf,
    opciones: Opciones,
    control: Control,
}

#[derive(Default)]
struct Cola {
    pendientes: Mutex<VecDeque<Trabajo>>,
    hay_trabajo: Condvar,
    /// id -> control de cancelación (en cola o en marcha)
    controles: Mutex<HashMap<String, Control>>,
    siguiente_id: Mutex<u64>,
}

struct Estado {
    ajustes: Mutex<Ajustes>,
    cola: Arc<Cola>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EventoProgreso {
    id: String,
    fase: &'static str,
    avance: f32,
    caras: Option<usize>,
    salida: Option<String>,
    mensaje: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Anadido {
    id: String,
    ruta: String,
    nombre: String,
    tipo: &'static str,
}

fn emitir(app: &AppHandle, id: &str, p: &Progreso) {
    let _ = app.emit(
        "progreso",
        EventoProgreso {
            id: id.to_string(),
            fase: p.fase.como_texto(),
            avance: p.avance,
            caras: p.caras,
            salida: p.salida.as_ref().map(|s| s.to_string_lossy().into_owned()),
            mensaje: p.mensaje.clone(),
        },
    );
}

/// Hilo que procesa la cola de uno en uno (el motor ya usa todos los núcleos).
fn hilo_trabajo(app: AppHandle, cola: Arc<Cola>) {
    let mut detector: Option<(f32, Box<dyn Detector>)> = None;
    loop {
        let trabajo = {
            let mut p = cola.pendientes.lock().unwrap();
            loop {
                if let Some(t) = p.pop_front() {
                    break t;
                }
                p = cola.hay_trabajo.wait(p).unwrap();
            }
        };
        let id = trabajo.id.clone();
        let resultado = (|| -> Result<PathBuf, Error> {
            trabajo.control.comprobar()?;
            let necesita_caras = tipo_de(&trabajo.ruta) != Some(Tipo::Audio);
            if necesita_caras && detector.as_ref().is_none_or(|(u, _)| *u != trabajo.opciones.confianza) {
                let nuevo: Box<dyn Detector> = Box::new(modelo::crear_yunet(trabajo.opciones.confianza)?);
                detector = Some((trabajo.opciones.confianza, nuevo));
            }
            let det: Option<&dyn Detector> = if necesita_caras { detector.as_ref().map(|(_, d)| &**d) } else { None };
            procesar_archivo(&trabajo.ruta, &trabajo.opciones, det, &mut |p| emitir(&app, &id, &p), &trabajo.control)
        })();
        match resultado {
            Ok(_) => {} // el motor ya avisó con la fase "listo"
            Err(Error::Cancelado) => emitir(&app, &id, &Progreso::nuevo(Fase::Cancelado, 0.0)),
            Err(e) => {
                let idioma = app.state::<Estado>().ajustes.lock().unwrap().idioma.clone().unwrap_or_default();
                let mut p = Progreso::nuevo(Fase::Error, 0.0);
                p.mensaje = Some(e.mensaje(&idioma));
                emitir(&app, &id, &p);
            }
        }
        cola.controles.lock().unwrap().remove(&id);
    }
}

/// Expande carpetas (hasta 4 niveles) y se queda con lo compatible.
fn expandir(rutas: &[PathBuf], nivel: usize, out: &mut Vec<PathBuf>) {
    for r in rutas {
        if r.is_dir() {
            if nivel >= 4 {
                continue;
            }
            if let Ok(d) = std::fs::read_dir(r) {
                let mut hijos: Vec<PathBuf> = d.filter_map(|e| e.ok().map(|e| e.path())).collect();
                hijos.sort();
                expandir(&hijos, nivel + 1, out);
            }
        } else if r.is_file() && tipo_de(r).is_some() && !es_resultado(r) {
            out.push(r.clone());
        }
    }
}

fn anadir_rutas(app: &AppHandle, estado: &Estado, rutas: Vec<PathBuf>) -> usize {
    let mut archivos = Vec::new();
    expandir(&rutas, 0, &mut archivos);
    let opciones = estado.ajustes.lock().unwrap().opciones();
    let mut nuevos = Vec::new();
    {
        let mut pendientes = estado.cola.pendientes.lock().unwrap();
        let mut controles = estado.cola.controles.lock().unwrap();
        let mut sig = estado.cola.siguiente_id.lock().unwrap();
        for ruta in archivos {
            *sig += 1;
            let id = sig.to_string();
            let control = Control::new();
            controles.insert(id.clone(), control.clone());
            nuevos.push(Anadido {
                id: id.clone(),
                ruta: ruta.to_string_lossy().into_owned(),
                nombre: ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                tipo: match tipo_de(&ruta) {
                    Some(Tipo::Imagen) => "imagen",
                    Some(Tipo::Video) => "video",
                    _ => "audio",
                },
            });
            pendientes.push_back(Trabajo { id, ruta, opciones: opciones.clone(), control });
        }
    }
    let n = nuevos.len();
    // primero se avisa a la interfaz y luego se despierta al hilo de trabajo
    let _ = app.emit("anadidos", nuevos);
    estado.cola.hay_trabajo.notify_all();
    n
}

// ---------------------------------------------------------------------------
// Comandos que llama la interfaz
// ---------------------------------------------------------------------------
const EXTENSIONES: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "tif", "tiff", "bmp", "mp4", "mov", "m4v", "mkv", "avi", "webm", "wmv", "3gp", "mts",
    "m2ts", "mpg", "mpeg", "mp3", "wav", "m4a", "aac", "ogg", "opus", "flac", "wma", "amr",
];

#[tauri::command]
fn leer_ajustes(estado: State<Estado>) -> Ajustes {
    estado.ajustes.lock().unwrap().clone()
}

#[tauri::command]
fn guardar_ajustes(app: AppHandle, estado: State<Estado>, cambios: serde_json::Value) -> Result<Ajustes, String> {
    let mut a = estado.ajustes.lock().unwrap();
    let mut valor = serde_json::to_value(&*a).map_err(|e| e.to_string())?;
    if let (Some(obj), Some(c)) = (valor.as_object_mut(), cambios.as_object()) {
        for (k, v) in c {
            obj.insert(k.clone(), v.clone());
        }
    }
    *a = serde_json::from_value(valor).map_err(|e| e.to_string())?;
    a.idioma = a.idioma.as_deref().map(|i| idioma_valido(i).to_string());
    guardar_ajustes_disco(&app, &a);
    Ok(a.clone())
}

#[tauri::command]
async fn elegir_archivos(app: AppHandle, estado: State<'_, Estado>) -> Result<usize, String> {
    let i = idioma_actual(&estado);
    let elegidos = app
        .dialog()
        .file()
        .set_title(tr(
            &i,
            "Tria fotos, vídeos o àudios",
            "Elige fotos, vídeos o audios",
            "Choose photos, videos or audio",
        ))
        .add_filter(tr(&i, "Fotos, vídeos i àudios", "Fotos, vídeos y audios", "Photos, videos and audio"), EXTENSIONES)
        .blocking_pick_files();
    let rutas: Vec<PathBuf> = elegidos.unwrap_or_default().into_iter().filter_map(|f| f.into_path().ok()).collect();
    Ok(anadir_rutas(&app, &estado, rutas))
}

#[tauri::command]
async fn elegir_carpeta_entrada(app: AppHandle, estado: State<'_, Estado>) -> Result<usize, String> {
    let i = idioma_actual(&estado);
    let titulo = tr(
        &i,
        "Tria una carpeta per anonimitzar tot el que contingui",
        "Elige una carpeta para anonimizar todo lo que tenga",
        "Choose a folder to anonymize everything in it",
    );
    let elegida = app.dialog().file().set_title(titulo).blocking_pick_folder();
    let rutas: Vec<PathBuf> = elegida.and_then(|f| f.into_path().ok()).into_iter().collect();
    Ok(anadir_rutas(&app, &estado, rutas))
}

#[tauri::command]
async fn elegir_carpeta_salida(app: AppHandle, estado: State<'_, Estado>) -> Result<Ajustes, String> {
    let i = idioma_actual(&estado);
    let titulo = tr(
        &i,
        "On deso els fitxers anonimitzats?",
        "¿Dónde guardo los archivos anonimizados?",
        "Where should the anonymized files be saved?",
    );
    let elegida = app.dialog().file().set_title(titulo).blocking_pick_folder();
    let mut a = estado.ajustes.lock().unwrap();
    if let Some(r) = elegida.and_then(|f| f.into_path().ok()) {
        a.carpeta_salida = Some(r.to_string_lossy().into_owned());
        guardar_ajustes_disco(&app, &a);
    }
    Ok(a.clone())
}

#[tauri::command]
fn anadir(app: AppHandle, estado: State<Estado>, rutas: Vec<String>) -> usize {
    anadir_rutas(&app, &estado, rutas.into_iter().map(PathBuf::from).collect())
}

/// Archivos pasados al abrir el programa ("Abrir con", arrastrar sobre el icono).
#[tauri::command]
fn archivos_iniciales(app: AppHandle, estado: State<Estado>) -> usize {
    let rutas: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.exists()).collect();
    anadir_rutas(&app, &estado, rutas)
}

#[tauri::command]
fn cancelar(estado: State<Estado>, id: Option<String>) {
    let controles = estado.cola.controles.lock().unwrap();
    match id {
        Some(id) => {
            if let Some(c) = controles.get(&id) {
                c.cancelar();
            }
        }
        None => controles.values().for_each(Control::cancelar),
    }
}

#[tauri::command]
fn mostrar(ruta: String) -> Result<(), String> {
    tauri_plugin_opener::reveal_item_in_dir(ruta).map_err(|e| e.to_string())
}

#[tauri::command]
fn abrir(app: AppHandle, ruta: String) -> Result<(), String> {
    app.opener().open_path(ruta, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let cola = Arc::new(Cola::default());
            app.manage(Estado { ajustes: Mutex::new(leer_ajustes_disco(&handle)), cola: cola.clone() });
            std::thread::Builder::new().name("ombra-trabajo".into()).spawn(move || hilo_trabajo(handle, cola))?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            leer_ajustes,
            guardar_ajustes,
            elegir_archivos,
            elegir_carpeta_entrada,
            elegir_carpeta_salida,
            anadir,
            archivos_iniciales,
            cancelar,
            mostrar,
            abrir,
            version
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Ombra");
}
