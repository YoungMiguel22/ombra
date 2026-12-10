//! Ombra: aplicación de escritorio (Tauri 2).
//!
//! La interfaz (carpeta `ui/`) solo muestra y pide cosas; todo el trabajo lo
//! hace el motor en Rust, en un hilo aparte que procesa la cola de archivos.
//!
//! Cada archivo pasa por dos tareas: analizar (buscar caras y texto, y
//! transcribir la voz) y guardar.
//! Con la revisión activada, entre una y otra el archivo espera a que la
//! persona decida en la pantalla de revisión qué se tapa.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use ombra_motor::imagen::{a_jpeg, base64, encoger, escalar, tapar_zona};
use ombra_motor::transcripcion::{buscar_modelo, Whisper, NOMBRE_MODELO};
use ombra_motor::{
    analizar, es_resultado, ffmpeg, foto, guardar, idioma_valido, modelo, tipo_de, tr, Analisis, Calidad, Clase,
    Control, Detector, Detectores, Efecto, Error, Fase, Imagen, Opciones, Pitido, Plan, Precision, PresetVoz, Progreso,
    Tipo, Transcriptor, ZonaManual,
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
    /// "ca", "es", "en", "eu", "fr", "gl" o "pt". `None` = aún no elegido: la interfaz lo pregunta al abrir.
    idioma: Option<String>,
    /// revisar qué se tapa antes de guardar cada foto o vídeo
    revisar: bool,
    /// tapar también el texto (matrículas, carteles, documentos...)
    texto: bool,
    /// datos personales dichos en voz alta: "pitido", "silencio" o "ninguno"
    pitido: String,
    /// "normal", "alta" o "reducida"
    calidad: String,
    /// usar la tarjeta gráfica para guardar vídeo (si falla, se usa la CPU)
    gpu: bool,
    // --- accesibilidad y aspecto (solo los usa la interfaz) ---
    /// "sistema", "claro" u "oscuro"
    tema: String,
    /// "normal", "grande" o "muy-grande"
    tamano_texto: String,
    contraste: bool,
    /// "sistema" o "reducido"
    movimiento: String,
    /// aviso del sistema cuando termina la cola (si Ombra no está delante)
    avisar: bool,
    /// modelo de voz: "basico" (incluido) o "preciso" (se descarga una vez)
    modelo_voz: String,
    /// idioma de lo que se dice: "auto", "ca", "es", "en"...
    idioma_voz: String,
    /// mirar al abrir si hay una versión nueva (en GitHub)
    buscar_actualizaciones: bool,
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
            revisar: true,
            texto: true,
            pitido: "pitido".into(),
            calidad: "normal".into(),
            gpu: true,
            tema: "sistema".into(),
            tamano_texto: "normal".into(),
            contraste: false,
            movimiento: "sistema".into(),
            avisar: true,
            modelo_voz: "basico".into(),
            idioma_voz: "auto".into(),
            buscar_actualizaciones: true,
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
            texto: self.texto,
            pitido: Pitido::desde(&self.pitido).unwrap_or(Pitido::Pitido),
            calidad: Calidad::desde(&self.calidad).unwrap_or(Calidad::Normal),
            idioma_voz: (self.idioma_voz != "auto" && !self.idioma_voz.is_empty()).then(|| self.idioma_voz.clone()),
            gpu: self.gpu,
        }
    }
}

/// ¿Es la versión portable? (junto al .exe hay un archivo `portable.txt`)
fn es_portable() -> bool {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("portable.txt").exists())).unwrap_or(false)
}

/// Versión portable: los ajustes se guardan al lado del programa (no deja
/// rastro en el equipo).
fn carpeta_datos(app: &AppHandle) -> PathBuf {
    if es_portable() {
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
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
        0x2d => "eu", // euskara (1069)
        0x0c => "fr", // français (1036...)
        0x56 => "gl", // galego (1110)
        0x16 => "pt", // português (2070, 1046)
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
enum Tarea {
    /// buscar las caras; después, guardar o esperar a la revisión
    Analizar { revisar: bool },
    /// guardar con lo decidido al revisar
    Guardar { analisis: Arc<Analisis>, plan: Plan },
}

struct Trabajo {
    id: String,
    ruta: PathBuf,
    opciones: Opciones,
    control: Control,
    tarea: Tarea,
}

/// Archivo ya analizado que espera a que alguien lo revise.
struct EnRevision {
    ruta: PathBuf,
    opciones: Opciones,
    analisis: Arc<Analisis>,
    /// decisiones a medias en la pantalla de revisión (las guarda la interfaz)
    borrador: Option<serde_json::Value>,
    /// zonas a mano que siguen el movimiento: id -> caja en cada fotograma
    seguidas: Seguidas,
}

/// Zonas a mano que siguen el movimiento de un archivo en revisión.
type Seguidas = HashMap<u32, BTreeMap<usize, [f32; 4]>>;

// ---------------------------------------------------------------------------
// La cola en disco: si se cierra Ombra, al volver a abrirlo sigue donde estaba
// ---------------------------------------------------------------------------
#[derive(Serialize, Deserialize, Default)]
struct ColaGuardada {
    /// por analizar, o ya revisados y por guardar
    pendientes: Vec<PendienteGuardado>,
    revisiones: Vec<RevisionGuardada>,
}

#[derive(Serialize, Deserialize)]
struct PendienteGuardado {
    ruta: PathBuf,
    opciones: Opciones,
    revisar: bool,
    /// si ya se revisó: lo analizado y lo decidido
    guardar: Option<(Analisis, Plan)>,
}

#[derive(Serialize, Deserialize)]
struct RevisionGuardada {
    ruta: PathBuf,
    opciones: Opciones,
    analisis: Analisis,
    borrador: Option<serde_json::Value>,
    #[serde(default)]
    seguidas: Seguidas,
}

impl PendienteGuardado {
    fn de(t: &Trabajo) -> Self {
        let (revisar, guardar) = match &t.tarea {
            Tarea::Analizar { revisar } => (*revisar, None),
            Tarea::Guardar { analisis, plan } => (true, Some(((**analisis).clone(), plan.clone()))),
        };
        Self { ruta: t.ruta.clone(), opciones: t.opciones.clone(), revisar, guardar }
    }
}

fn ruta_cola(app: &AppHandle) -> PathBuf {
    carpeta_datos(app).join("cola.json")
}

/// Escribe la cola en disco (o la borra si no queda nada).
fn guardar_cola(app: &AppHandle) {
    let estado = app.state::<Estado>();
    let mut cola = ColaGuardada::default();
    cola.pendientes.extend(estado.en_curso.lock().unwrap().as_ref().map(|(_, p)| PendienteGuardado {
        ruta: p.ruta.clone(),
        opciones: p.opciones.clone(),
        revisar: p.revisar,
        guardar: p.guardar.clone(),
    }));
    cola.pendientes.extend(estado.cola.pendientes.lock().unwrap().iter().map(PendienteGuardado::de));
    cola.revisiones.extend(estado.revisiones.lock().unwrap().values().map(|r| RevisionGuardada {
        ruta: r.ruta.clone(),
        opciones: r.opciones.clone(),
        analisis: (*r.analisis).clone(),
        borrador: r.borrador.clone(),
        seguidas: r.seguidas.clone(),
    }));
    let ruta = ruta_cola(app);
    if cola.pendientes.is_empty() && cola.revisiones.is_empty() {
        let _ = std::fs::remove_file(&ruta);
        return;
    }
    if let (Some(dir), Ok(texto)) = (ruta.parent(), serde_json::to_vec(&cola)) {
        let _ = std::fs::create_dir_all(dir);
        // primero a un archivo aparte y luego se cambia el nombre: nunca queda a medias
        let tmp = ruta.with_extension("json.tmp");
        if std::fs::write(&tmp, texto).is_ok() {
            let _ = std::fs::rename(&tmp, &ruta);
        }
    }
}

/// Último fotograma enseñado en la revisión (para no volver a leerlo al
/// cambiar qué se tapa).
struct VistaGuardada {
    id: String,
    fotograma: usize,
    img: Imagen,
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
    revisiones: Mutex<HashMap<String, EnRevision>>,
    vista: Mutex<Option<VistaGuardada>>,
    /// el trabajo que se está haciendo ahora (para guardarlo si se cierra Ombra)
    en_curso: Mutex<Option<(String, PendienteGuardado)>>,
    /// la cola de la última vez ya se ha recuperado
    restaurado: std::sync::atomic::AtomicBool,
    /// archivos recibidos antes de que la interfaz estuviera lista
    iniciales: Mutex<Vec<PathBuf>>,
    interfaz_lista: std::sync::atomic::AtomicBool,
    /// descarga del modelo de voz preciso en marcha / pedido de cancelarla
    descargando: std::sync::atomic::AtomicBool,
    cancelar_descarga: std::sync::atomic::AtomicBool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EventoProgreso {
    id: String,
    fase: &'static str,
    avance: f32,
    caras: Option<usize>,
    palabras: Option<usize>,
    /// [pistas de audio extra, subtítulos] que no se han conservado
    quitado: Option<(usize, usize)>,
    codificador: Option<String>,
    salida: Option<String>,
    mensaje: Option<String>,
    /// qué datos ocultos tenía, si el resultado aún tiene alguno y qué se tapó
    informe: Option<ombra_motor::informe::Informe>,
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
            palabras: p.palabras,
            quitado: p.quitado,
            codificador: p.codificador.clone(),
            salida: p.salida.as_ref().map(|s| s.to_string_lossy().into_owned()),
            mensaje: p.mensaje.clone(),
            informe: p.informe.clone(),
        },
    );
}

/// Modelo de Whisper: entre los recursos de la aplicación instalada o, si no,
/// junto al programa (versión portable) o en `modelos/` (al desarrollar).
fn modelo_whisper(app: &AppHandle) -> Option<PathBuf> {
    app.path().resource_dir().ok().map(|d| d.join(NOMBRE_MODELO)).filter(|p| p.is_file()).or_else(buscar_modelo)
}

// ---------------------------------------------------------------------------
// Modelo de voz preciso (Whisper "small"): se descarga una vez, si se pide
// ---------------------------------------------------------------------------
const NOMBRE_PRECISO: &str = "ggml-small-q5_1.bin";
const URL_PRECISO: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin";
const TAM_PRECISO: u64 = 190_085_487;
const SHA_PRECISO: &str = "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb";

fn ruta_preciso(app: &AppHandle) -> PathBuf {
    carpeta_datos(app).join("modelos").join(NOMBRE_PRECISO)
}

fn preciso_listo(ruta: &Path) -> bool {
    std::fs::metadata(ruta).is_ok_and(|m| m.len() == TAM_PRECISO)
}

/// Descarga `url` en `destino` comprobando tamaño y huella SHA-256. Primero a
/// un `.parte` y solo al final con su nombre: nunca queda un modelo a medias.
fn descargar(
    url: &str,
    destino: &Path,
    tam: u64,
    sha: &str,
    avance: &mut dyn FnMut(f32),
    cancelado: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    use std::sync::atomic::Ordering;
    let parte = destino.with_extension("parte");
    if let Some(dir) = destino.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // el proxy del sistema (redes de empresa), salvo para direcciones locales
    let local = ["://127.0.0.1", "://localhost", "://[::1]"].iter().any(|l| url.contains(l));
    let agente = ureq::AgentBuilder::new().try_proxy_from_env(!local).build();
    let respuesta = agente.get(url).call().map_err(|e| e.to_string())?;
    let mut leer = respuesta.into_reader();
    let mut archivo = std::io::BufWriter::new(std::fs::File::create(&parte).map_err(|e| e.to_string())?);
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut total = 0u64;
    let resultado = (|| -> Result<(), String> {
        loop {
            if cancelado.load(Ordering::SeqCst) {
                return Err("cancelado".into());
            }
            let n = leer.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            archivo.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            total += n as u64;
            avance((total as f32 / tam.max(1) as f32).min(1.0));
        }
        archivo.flush().map_err(|e| e.to_string())?;
        let huella: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if total != tam || huella != sha {
            return Err(format!("el archivo descargado no es el esperado ({total} bytes)"));
        }
        Ok(())
    })();
    drop(archivo);
    match resultado {
        Ok(()) => std::fs::rename(&parte, destino).map_err(|e| e.to_string()),
        Err(e) => {
            let _ = std::fs::remove_file(&parte);
            Err(e)
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AvanceDescarga {
    avance: f32,
}

/// ¿Está ya descargado el modelo de voz preciso?
#[tauri::command]
fn modelo_preciso(app: AppHandle) -> bool {
    preciso_listo(&ruta_preciso(&app))
}

/// La tarjeta gráfica con la que se transcribiría la voz (o nada: el procesador).
#[tauri::command]
async fn tarjeta_grafica() -> Option<String> {
    tauri::async_runtime::spawn_blocking(ombra_motor::transcripcion::tarjeta_grafica).await.ok().flatten()
}

/// Descarga el modelo de voz preciso (evento "descarga" con el avance).
#[tauri::command]
async fn descargar_modelo_preciso(app: AppHandle) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    let destino = ruta_preciso(&app);
    if preciso_listo(&destino) {
        return Ok(());
    }
    let estado = app.state::<Estado>();
    if estado.descargando.swap(true, Ordering::SeqCst) {
        return Err("ya se está descargando".into());
    }
    estado.cancelar_descarga.store(false, Ordering::SeqCst);
    let app2 = app.clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let estado = app2.state::<Estado>();
        let mut ultimo = -1.0f32;
        let mut avance = |f: f32| {
            if f - ultimo >= 0.005 || f >= 1.0 {
                ultimo = f;
                let _ = app2.emit("descarga", AvanceDescarga { avance: f });
            }
        };
        descargar(URL_PRECISO, &destino, TAM_PRECISO, SHA_PRECISO, &mut avance, &estado.cancelar_descarga)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    estado.descargando.store(false, Ordering::SeqCst);
    r
}

#[tauri::command]
fn cancelar_descarga(estado: State<Estado>) {
    estado.cancelar_descarga.store(true, std::sync::atomic::Ordering::SeqCst);
}

// ---------------------------------------------------------------------------
// Actualizaciones (GitHub Releases, firmadas)
// ---------------------------------------------------------------------------
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ActualizacionUi {
    version: String,
    notas: Option<String>,
    /// se puede instalar desde Ombra (si no, solo se avisa y se descarga a mano)
    automatica: bool,
}

/// Las versiones portables y el .deb no se pueden actualizar solos.
fn se_actualiza_sola() -> bool {
    if es_portable() {
        return false;
    }
    if cfg!(target_os = "linux") {
        return std::env::var_os("APPIMAGE").is_some();
    }
    true
}

/// ¿Hay una versión nueva? `None` si no, si no se quiere mirar o si no se puede saber.
#[tauri::command]
async fn buscar_actualizacion(app: AppHandle) -> Option<ActualizacionUi> {
    use tauri_plugin_updater::UpdaterExt;
    if !app.state::<Estado>().ajustes.lock().unwrap().buscar_actualizaciones {
        return None;
    }
    let u = app.updater().ok()?.check().await.ok()??;
    Some(ActualizacionUi { version: u.version.clone(), notas: u.body.clone(), automatica: se_actualiza_sola() })
}

/// Descarga e instala la versión nueva (evento "actualizacion" con el avance) y reinicia.
#[tauri::command]
async fn instalar_actualizacion(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    let Some(u) = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let mut bajado = 0usize;
    let app2 = app.clone();
    u.download_and_install(
        move |trozo, total| {
            bajado += trozo;
            let avance = total.map_or(0.0, |t| bajado as f32 / t.max(1) as f32);
            let _ = app2.emit("actualizacion", AvanceDescarga { avance });
        },
        || {},
    )
    .await
    .map_err(|e| e.to_string())?;
    app.restart();
}

/// Abre en el navegador la página de descargas (para las versiones que no se actualizan solas).
#[tauri::command]
fn abrir_descargas(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url("https://github.com/YoungMiguel22/ombra/releases/latest", None::<&str>)
        .map_err(|e| e.to_string())
}

/// (modelo de voz, con tarjeta gráfica)
type ClaveWhisper = (Option<PathBuf>, bool);

/// Los modelos se cargan la primera vez que hacen falta y se reutilizan.
#[derive(Default)]
struct Modelos {
    /// (confianza con la que se creó, detector)
    caras: Option<(f32, Box<dyn Detector>)>,
    texto: Option<Box<dyn Detector>>,
    /// (qué se cargó, Whisper); `None` dentro = se buscó y no está
    whisper: Option<(ClaveWhisper, Option<Whisper>)>,
}

impl Modelos {
    fn preparar(&mut self, app: &AppHandle, ruta: &Path, op: &Opciones) -> Result<Detectores<'_>, Error> {
        let tipo = tipo_de(ruta);
        if tipo != Some(Tipo::Audio) {
            if self.caras.as_ref().is_none_or(|(u, _)| *u != op.confianza) {
                self.caras = Some((op.confianza, Box::new(modelo::crear_yunet(op.confianza)?)));
            }
            if op.texto && self.texto.is_none() {
                self.texto = Some(Box::new(modelo::crear_texto()?));
            }
        }
        if tipo != Some(Tipo::Imagen) && op.pitido != Pitido::Ninguno {
            // el preciso si se ha elegido y está descargado; si no, el que viene con Ombra
            let preciso = app.state::<Estado>().ajustes.lock().unwrap().modelo_voz == "preciso";
            let ruta = Some(ruta_preciso(app)).filter(|r| preciso && preciso_listo(r)).or_else(|| modelo_whisper(app));
            let clave = (ruta, op.gpu);
            if self.whisper.as_ref().is_none_or(|(cargado, _)| *cargado != clave) {
                let w = match &clave.0 {
                    Some(m) => Some(Whisper::cargar(m, op.gpu)?),
                    None => None,
                };
                self.whisper = Some((clave, w));
            }
        }
        Ok(Detectores {
            caras: self.caras.as_ref().map(|(_, d)| &**d),
            texto: self.texto.as_deref(),
            voz: self.whisper.as_ref().and_then(|(_, w)| w.as_ref()).map(|w| w as &dyn Transcriptor),
        })
    }
}

/// Hilo que procesa la cola de uno en uno (el motor ya usa todos los núcleos).
fn hilo_trabajo(app: AppHandle, cola: Arc<Cola>) {
    let mut modelos = Modelos::default();
    // desde el último aviso: (listos, para revisar, con error)
    let mut cuenta = (0usize, 0usize, 0usize);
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
        *app.state::<Estado>().en_curso.lock().unwrap() = Some((trabajo.id.clone(), PendienteGuardado::de(&trabajo)));
        let Trabajo { id, ruta, opciones, control, tarea } = trabajo;
        let mut emitir_aqui = |p: Progreso| emitir(&app, &id, &p);
        // Ok(true) = queda esperando a la revisión
        let resultado = (|| -> Result<bool, Error> {
            control.comprobar()?;
            match tarea {
                Tarea::Analizar { revisar } => {
                    let det = modelos.preparar(&app, &ruta, &opciones)?;
                    let mut a = analizar(&ruta, &opciones, &det, &mut emitir_aqui, &control)?;
                    control.comprobar()?;
                    // un audio solo se revisa si hay algo que decidir (lo que se dice)
                    if revisar && (a.tipo != Tipo::Audio || !a.palabras.is_empty()) {
                        a.aligerar();
                        let encontrados = a.hallazgos.len();
                        let sugeridas = a.palabras.iter().filter(|p| p.sugerida).count();
                        let estado = app.state::<Estado>();
                        // el control se quita antes: al guardar la revisión se crea otro
                        cola.controles.lock().unwrap().remove(&id);
                        estado.revisiones.lock().unwrap().insert(
                            id.clone(),
                            EnRevision {
                                ruta,
                                opciones,
                                analisis: Arc::new(a),
                                borrador: None,
                                seguidas: Seguidas::new(),
                            },
                        );
                        emitir_aqui(
                            Progreso::nuevo(Fase::Revision, 1.0).con_caras(encontrados).con_palabras(sugeridas),
                        );
                        return Ok(true);
                    }
                    guardar(&ruta, &a, &Plan::default(), &opciones, &mut emitir_aqui, &control)?;
                }
                Tarea::Guardar { analisis, plan } => {
                    guardar(&ruta, &analisis, &plan, &opciones, &mut emitir_aqui, &control)?;
                }
            }
            Ok(false)
        })();
        let en_revision = matches!(resultado, Ok(true));
        match resultado {
            // el motor ya avisó con la fase "listo" (o se espera a la revisión)
            Ok(true) => cuenta.1 += 1,
            Ok(false) => cuenta.0 += 1,
            Err(Error::Cancelado) => emitir(&app, &id, &Progreso::nuevo(Fase::Cancelado, 0.0)),
            Err(e) => {
                cuenta.2 += 1;
                let idioma = app.state::<Estado>().ajustes.lock().unwrap().idioma.clone().unwrap_or_default();
                let mut p = Progreso::nuevo(Fase::Error, 0.0);
                p.mensaje = Some(e.mensaje(&idioma));
                emitir(&app, &id, &p);
            }
        }
        if !en_revision {
            cola.controles.lock().unwrap().remove(&id);
        }
        *app.state::<Estado>().en_curso.lock().unwrap() = None;
        guardar_cola(&app);
        if cola.pendientes.lock().unwrap().is_empty() && cuenta != (0, 0, 0) {
            avisar_fin(&app, cuenta);
            cuenta = (0, 0, 0);
        }
    }
}

/// Aviso del sistema al vaciarse la cola, si Ombra no está en primer plano.
fn avisar_fin(app: &AppHandle, (listos, revisar, errores): (usize, usize, usize)) {
    use tauri_plugin_notification::NotificationExt;
    let estado = app.state::<Estado>();
    let (activado, i) = {
        let a = estado.ajustes.lock().unwrap();
        (a.avisar, a.idioma.clone().unwrap_or_default())
    };
    let delante = app.get_webview_window("main").and_then(|v| v.is_focused().ok()).unwrap_or(false);
    if !activado || delante {
        return;
    }
    let mut partes = Vec::new();
    if listos > 0 {
        partes.push(format!("{listos} {}", tr(&i, "llestos", "listos", "done")));
    }
    if revisar > 0 {
        partes.push(format!("{revisar} {}", tr(&i, "per revisar", "para revisar", "to review")));
    }
    if errores > 0 {
        partes.push(format!("{errores} {}", tr(&i, "amb error", "con error", "with errors")));
    }
    let titulo = if revisar > 0 {
        tr(&i, "Ombra: hi ha fitxers per revisar", "Ombra: hay archivos para revisar", "Ombra: files to review")
    } else {
        tr(&i, "Ombra ha acabat", "Ombra ha terminado", "Ombra has finished")
    };
    let _ = app.notification().builder().title(titulo).body(partes.join(" · ")).show();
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
    let (opciones, revisar) = {
        let a = estado.ajustes.lock().unwrap();
        (a.opciones(), a.revisar)
    };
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
            nuevos.push(anadido(&id, &ruta));
            pendientes.push_back(Trabajo {
                id,
                ruta,
                opciones: opciones.clone(),
                control,
                tarea: Tarea::Analizar { revisar },
            });
        }
    }
    let n = nuevos.len();
    // primero se avisa a la interfaz y luego se despierta al hilo de trabajo
    let _ = app.emit("anadidos", nuevos);
    estado.cola.hay_trabajo.notify_all();
    if n > 0 {
        guardar_cola(app);
    }
    n
}

// ---------------------------------------------------------------------------
// Comandos que llama la interfaz
// ---------------------------------------------------------------------------
/// Todo lo que se sabe abrir (en minúsculas y en mayúsculas: hay sistemas que distinguen).
fn extensiones() -> Vec<String> {
    use ombra_motor::procesar::{EXT_AUDIO, EXT_IMAGEN, EXT_VIDEO};
    EXT_IMAGEN.iter().chain(EXT_VIDEO).chain(EXT_AUDIO).flat_map(|e| [e.to_string(), e.to_uppercase()]).collect()
}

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
        .add_filter(
            tr(&i, "Fotos, vídeos i àudios", "Fotos, vídeos y audios", "Photos, videos and audio"),
            &extensiones().iter().map(String::as_str).collect::<Vec<_>>(),
        )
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

/// Guarda el informe de un archivo como texto, donde elija quien lo usa
/// (por defecto junto al archivo guardado). Devuelve dónde, o nada si se cancela.
#[tauri::command]
async fn guardar_informe(
    app: AppHandle,
    estado: State<'_, Estado>,
    texto: String,
    salida: String,
) -> Result<Option<String>, String> {
    let i = idioma_actual(&estado);
    let salida = PathBuf::from(salida);
    let base = salida.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "ombra".into());
    let sufijo = tr(&i, "informe", "informe", "report");
    let mut dialogo = app
        .dialog()
        .file()
        .set_title(tr(&i, "Desa l'informe", "Guardar el informe", "Save the report"))
        .set_file_name(format!("{base}_{sufijo}.txt"))
        .add_filter(tr(&i, "Text", "Texto", "Text"), &["txt"]);
    if let Some(dir) = salida.parent().filter(|d| d.is_dir()) {
        dialogo = dialogo.set_directory(dir);
    }
    let Some(destino) = dialogo.blocking_save_file().and_then(|f| f.into_path().ok()) else {
        return Ok(None);
    };
    // saltos de línea de Windows para que lo abra bien el Bloc de notas
    let texto = if cfg!(windows) { texto.replace('\n', "\r\n") } else { texto };
    std::fs::write(&destino, texto).map_err(|e| e.to_string())?;
    Ok(Some(destino.to_string_lossy().into_owned()))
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
    let mut rutas: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|p| p.exists()).collect();
    // los que llegaron antes de que la interfaz estuviera lista (Mac: "Abrir con")
    rutas.append(&mut estado.iniciales.lock().unwrap());
    estado.interfaz_lista.store(true, std::sync::atomic::Ordering::SeqCst);
    anadir_rutas(&app, &estado, rutas)
}

/// Archivos que llegan desde fuera ("Anonimizar con Ombra", "Abrir con"): a la
/// cola si la interfaz ya está, o para cuando lo esté.
fn recibir_archivos(app: &AppHandle, rutas: Vec<PathBuf>) {
    let estado = app.state::<Estado>();
    let rutas: Vec<PathBuf> = rutas.into_iter().filter(|p| p.exists()).collect();
    if rutas.is_empty() {
        return;
    }
    if estado.interfaz_lista.load(std::sync::atomic::Ordering::SeqCst) {
        anadir_rutas(app, &estado, rutas);
    } else {
        estado.iniciales.lock().unwrap().extend(rutas);
    }
    if let Some(v) = app.get_webview_window("main") {
        let _ = v.unminimize();
        let _ = v.set_focus();
    }
}

/// Cancela un archivo (o todos): en la cola, en marcha o esperando a la revisión.
#[tauri::command]
fn cancelar(app: AppHandle, estado: State<Estado>, id: Option<String>) {
    {
        let controles = estado.cola.controles.lock().unwrap();
        match &id {
            Some(id) => {
                if let Some(c) = controles.get(id) {
                    c.cancelar();
                }
            }
            None => controles.values().for_each(Control::cancelar),
        }
    }
    let descartadas: Vec<String> = {
        let mut r = estado.revisiones.lock().unwrap();
        match &id {
            Some(id) => r.remove(id).map(|_| id.clone()).into_iter().collect(),
            None => r.drain().map(|(k, _)| k).collect(),
        }
    };
    if !descartadas.is_empty() {
        *estado.vista.lock().unwrap() = None;
    }
    for d in descartadas {
        emitir(&app, &d, &Progreso::nuevo(Fase::Cancelado, 0.0));
    }
    guardar_cola(&app);
}

fn anadido(id: &str, ruta: &Path) -> Anadido {
    Anadido {
        id: id.to_string(),
        ruta: ruta.to_string_lossy().into_owned(),
        nombre: ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        tipo: match tipo_de(ruta) {
            Some(Tipo::Imagen) => "imagen",
            Some(Tipo::Video) => "video",
            _ => "audio",
        },
    }
}

/// Recupera la cola de la última vez (lo pendiente y lo que esperaba revisión).
/// Devuelve cuántos archivos se han recuperado. Solo hace algo la primera vez.
#[tauri::command]
fn restaurar(app: AppHandle, estado: State<Estado>) -> usize {
    use std::sync::atomic::Ordering;
    if estado.restaurado.swap(true, Ordering::SeqCst) {
        return 0;
    }
    let Some(guardada) =
        std::fs::read(ruta_cola(&app)).ok().and_then(|t| serde_json::from_slice::<ColaGuardada>(&t).ok())
    else {
        return 0;
    };
    let nuevo_id = || {
        let mut sig = estado.cola.siguiente_id.lock().unwrap();
        *sig += 1;
        sig.to_string()
    };
    let mut nuevos = Vec::new();
    let mut avisos = Vec::new();
    for r in guardada.revisiones.into_iter().filter(|r| r.ruta.is_file()) {
        let id = nuevo_id();
        nuevos.push(anadido(&id, &r.ruta));
        let p = Progreso::nuevo(Fase::Revision, 1.0)
            .con_caras(r.analisis.hallazgos.len())
            .con_palabras(r.analisis.palabras.iter().filter(|p| p.sugerida).count());
        avisos.push((id.clone(), p));
        estado.revisiones.lock().unwrap().insert(
            id,
            EnRevision {
                ruta: r.ruta,
                opciones: r.opciones,
                analisis: Arc::new(r.analisis),
                borrador: r.borrador,
                seguidas: r.seguidas,
            },
        );
    }
    {
        let mut pendientes = estado.cola.pendientes.lock().unwrap();
        let mut controles = estado.cola.controles.lock().unwrap();
        for p in guardada.pendientes.into_iter().filter(|p| p.ruta.is_file()) {
            let id = nuevo_id();
            nuevos.push(anadido(&id, &p.ruta));
            let control = Control::new();
            controles.insert(id.clone(), control.clone());
            let tarea = match p.guardar {
                Some((analisis, plan)) => Tarea::Guardar { analisis: Arc::new(analisis), plan },
                None => Tarea::Analizar { revisar: p.revisar },
            };
            pendientes.push_back(Trabajo { id, ruta: p.ruta, opciones: p.opciones, control, tarea });
        }
    }
    let n = nuevos.len();
    let _ = app.emit("anadidos", nuevos);
    for (id, p) in avisos {
        emitir(&app, &id, &p);
    }
    estado.cola.hay_trabajo.notify_all();
    guardar_cola(&app);
    n
}

/// La interfaz guarda aquí las decisiones a medias de una revisión.
#[tauri::command]
fn borrador_revision(app: AppHandle, estado: State<Estado>, id: String, borrador: serde_json::Value) {
    if let Some(r) = estado.revisiones.lock().unwrap().get_mut(&id) {
        r.borrador = Some(borrador);
    } else {
        return;
    }
    guardar_cola(&app);
}

// ---------------------------------------------------------------------------
// Revisión
// ---------------------------------------------------------------------------
/// Lado mayor de las imágenes que se enseñan al revisar.
const LADO_VISTA: usize = 1280;

fn efecto_texto(e: Efecto) -> &'static str {
    match e {
        Efecto::Pixelar => "pixelar",
        Efecto::Desenfocar => "desenfocar",
        Efecto::Negro => "negro",
    }
}

fn jpeg_url(img: &Imagen) -> String {
    format!("data:image/jpeg;base64,{}", base64(&a_jpeg(img, 85)))
}

/// Datos de un archivo en revisión: (ruta, opciones, análisis).
fn en_revision(app: &AppHandle, id: &str) -> Result<(PathBuf, Opciones, Arc<Analisis>), String> {
    let estado = app.state::<Estado>();
    let r = estado.revisiones.lock().unwrap();
    let e = r.get(id).ok_or("ya no está en revisión")?;
    Ok((e.ruta.clone(), e.opciones.clone(), e.analisis.clone()))
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HallazgoUi {
    id: u32,
    /// "cara" o "texto"
    clase: &'static str,
    miniatura: Option<String>,
    tramos: Vec<(usize, usize)>,
    primera: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DatosRevision {
    id: String,
    tipo: &'static str,
    nombre: String,
    ancho: usize,
    alto: usize,
    fotogramas: usize,
    fps: f64,
    efecto: &'static str,
    hallazgos: Vec<HallazgoUi>,
    palabras: Vec<PalabraUi>,
    /// "pitido" o "silencio": cómo se tapan las palabras
    pitido: &'static str,
    idioma_voz: Option<String>,
    /// [pistas de audio extra, subtítulos] que no se conservan
    quitado: (usize, usize),
    /// decisiones a medias de la última vez que se abrió
    borrador: Option<serde_json::Value>,
    /// duración en segundos (para escuchar el audio)
    duracion: f64,
    /// tiene sonido que escuchar
    sonido: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PalabraUi {
    texto: String,
    desde: f64,
    hasta: f64,
    sugerida: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct PlanUi {
    visibles: Vec<u32>,
    manuales: Vec<ZonaUi>,
    efecto: Option<String>,
    /// palabras (por posición) que se pitan; sin indicar, las sugeridas
    pitar: Option<Vec<usize>>,
}

#[derive(Debug, Deserialize)]
struct ZonaUi {
    caja: [f32; 4],
    desde: usize,
    hasta: usize,
    /// sigue el movimiento (id devuelto por `seguir_zona`)
    #[serde(default)]
    seguida: Option<u32>,
}

impl PlanUi {
    #[cfg(test)]
    fn plan(&self) -> Plan {
        self.plan_con(&Seguidas::new())
    }

    /// El plan del motor; las zonas seguidas se buscan en `seguidas`.
    fn plan_con(&self, seguidas: &Seguidas) -> Plan {
        Plan {
            visibles: self.visibles.clone(),
            manuales: self
                .manuales
                .iter()
                .map(|z| {
                    let [a, b, c, d] = z.caja;
                    ZonaManual {
                        caja: [a.min(c), b.min(d), a.max(c), b.max(d)],
                        desde: z.desde.min(z.hasta),
                        hasta: z.desde.max(z.hasta),
                        seguida: z.seguida.and_then(|i| seguidas.get(&i).cloned()),
                    }
                })
                .collect(),
            efecto: self.efecto.as_deref().and_then(Efecto::desde),
            pitar: self.pitar.clone(),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CajaUi {
    id: u32,
    clase: &'static str,
    caja: [f32; 4],
    tapada: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct VistaUi {
    fotograma: usize,
    original: String,
    tapada: String,
    cajas: Vec<CajaUi>,
    /// dónde están en este fotograma las zonas que siguen el movimiento
    seguidas: Vec<(u32, [f32; 4])>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SeguidaUi {
    seguida: u32,
    desde: usize,
    hasta: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AvanceSeguimiento {
    id: String,
    avance: f32,
}

#[tauri::command]
async fn datos_revision(app: AppHandle, id: String) -> Result<DatosRevision, String> {
    let (ruta, opciones, a) = en_revision(&app, &id)?;
    let borrador = app.state::<Estado>().revisiones.lock().unwrap().get(&id).and_then(|r| r.borrador.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let info = ffmpeg::informacion(&ruta).ok();
        DatosRevision {
            duracion: info.as_ref().map(|i| i.duracion).unwrap_or(0.0),
            sonido: a.tipo != Tipo::Imagen && info.as_ref().is_some_and(|i| i.audio),
            id,
            tipo: match a.tipo {
                Tipo::Video => "video",
                Tipo::Imagen => "imagen",
                Tipo::Audio => "audio",
            },
            nombre: ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            ancho: a.w,
            alto: a.h,
            fotogramas: a.fotogramas,
            fps: a.fps,
            efecto: efecto_texto(opciones.efecto),
            pitido: if opciones.pitido == Pitido::Silencio { "silencio" } else { "pitido" },
            idioma_voz: a.idioma_voz.clone(),
            quitado: a.quitado,
            borrador,
            palabras: a
                .palabras
                .iter()
                .map(|p| PalabraUi { texto: p.texto.clone(), desde: p.desde, hasta: p.hasta, sugerida: p.sugerida })
                .collect(),
            hallazgos: a
                .hallazgos
                .iter()
                .map(|c| HallazgoUi {
                    id: c.id,
                    clase: if c.clase == Clase::Texto { "texto" } else { "cara" },
                    miniatura: c.miniatura.as_ref().map(jpeg_url),
                    tramos: c.tramos(),
                    primera: c.primera(),
                })
                .collect(),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Un trozo del audio en WAV (como enlace data:), tal cual o como quedará.
#[tauri::command]
async fn escuchar(
    app: AppHandle,
    id: String,
    desde: f64,
    segundos: f64,
    como_queda: bool,
    plan: PlanUi,
) -> Result<String, String> {
    let (ruta, opciones, a) = en_revision(&app, &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let plan = plan.plan_con(&Seguidas::new());
        ombra_motor::escuchar(&ruta, &a, &plan, &opciones, desde, segundos, como_queda)
            .map(|wav| format!("data:audio/wav;base64,{}", base64(&wav)))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Un fotograma (o la foto) tal cual y con lo que se tapa según el plan.
#[tauri::command]
async fn ver_fotograma(app: AppHandle, id: String, fotograma: usize, plan: PlanUi) -> Result<VistaUi, String> {
    let (ruta, opciones, a) = en_revision(&app, &id)?;
    if a.tipo == Tipo::Audio {
        return Err("un audio no tiene imagen".into());
    }
    let seguidas =
        app.state::<Estado>().revisiones.lock().unwrap().get(&id).map(|r| r.seguidas.clone()).unwrap_or_default();
    let idioma = idioma_actual(&app.state::<Estado>());
    tauri::async_runtime::spawn_blocking(move || {
        let f = fotograma.min(a.fotogramas.saturating_sub(1));
        let estado = app.state::<Estado>();
        let guardada =
            estado.vista.lock().unwrap().as_ref().filter(|v| v.id == id && v.fotograma == f).map(|v| v.img.clone());
        let img = match guardada {
            Some(i) => i,
            None => {
                let img = if a.tipo == Tipo::Video {
                    let k = (LADO_VISTA as f32 / a.w.max(a.h) as f32).min(1.0);
                    let (w, h) =
                        (((a.w as f32 * k).round() as usize).max(2), ((a.h as f32 * k).round() as usize).max(2));
                    Imagen { data: ffmpeg::fotograma(&ruta, a.segundo(f), w, h, a.hdr)?, w, h }
                } else {
                    encoger(&foto::abrir(&ruta)?, LADO_VISTA)
                };
                *estado.vista.lock().unwrap() = Some(VistaGuardada { id: id.clone(), fotograma: f, img: img.clone() });
                img
            }
        };
        let plan = plan.plan_con(&seguidas);
        let en_este: Vec<(u32, [f32; 4])> = seguidas.iter().filter_map(|(i, m)| m.get(&f).map(|c| (*i, *c))).collect();
        let efecto = plan.efecto.unwrap_or(opciones.efecto);
        let k = img.w as f32 / a.w.max(1) as f32;
        let mut tapada = img.clone();
        for (c, forma) in a.cajas_en(f, &plan) {
            tapar_zona(&mut tapada, escalar(c, k), forma, efecto, k);
        }
        let cajas = a
            .hallazgos_en(f)
            .into_iter()
            .map(|(id, clase, caja)| CajaUi {
                id,
                clase: if clase == Clase::Texto { "texto" } else { "cara" },
                caja,
                tapada: !plan.visibles.contains(&id),
            })
            .collect();
        Ok::<_, Error>(VistaUi {
            fotograma: f,
            original: jpeg_url(&img),
            tapada: jpeg_url(&tapada),
            cajas,
            seguidas: en_este,
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.mensaje(&idioma))
}

/// Sigue el movimiento de una zona marcada a mano en el fotograma `fotograma`.
/// Avisa del avance con el evento "seguimiento".
#[tauri::command]
async fn seguir_zona(app: AppHandle, id: String, caja: [f32; 4], fotograma: usize) -> Result<SeguidaUi, String> {
    let (ruta, _, a) = en_revision(&app, &id)?;
    let idioma = idioma_actual(&app.state::<Estado>());
    let app2 = app.clone();
    let id2 = id.clone();
    let cajas = tauri::async_runtime::spawn_blocking(move || {
        let mut ultimo = -1.0f32;
        let mut avance = |f: f32| {
            if f - ultimo >= 0.02 || f >= 1.0 {
                ultimo = f;
                let _ = app2.emit("seguimiento", AvanceSeguimiento { id: id2.clone(), avance: f });
            }
        };
        ombra_motor::seguir::seguir_zona(&ruta, &a, caja, fotograma, &mut avance, &Control::new())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.mensaje(&idioma))?;
    let desde = cajas.keys().next().copied().unwrap_or(fotograma);
    let hasta = cajas.keys().last().copied().unwrap_or(fotograma);
    let estado = app.state::<Estado>();
    let seguida = {
        let mut r = estado.revisiones.lock().unwrap();
        let rev = r.get_mut(&id).ok_or("ya no está en revisión")?;
        let n = rev.seguidas.keys().max().map_or(1, |m| m + 1);
        rev.seguidas.insert(n, cajas);
        n
    };
    guardar_cola(&app);
    Ok(SeguidaUi { seguida, desde, hasta })
}

/// Guarda un archivo revisado: pasa a la cola, delante de los que aún se analizan.
#[tauri::command]
fn guardar_revision(app: AppHandle, estado: State<Estado>, id: String, plan: PlanUi) -> Result<(), String> {
    let e = estado.revisiones.lock().unwrap().remove(&id).ok_or("ya no está en revisión")?;
    {
        let mut v = estado.vista.lock().unwrap();
        if v.as_ref().is_some_and(|v| v.id == id) {
            *v = None;
        }
    }
    let control = Control::new();
    estado.cola.controles.lock().unwrap().insert(id.clone(), control.clone());
    estado.cola.pendientes.lock().unwrap().push_front(Trabajo {
        id,
        ruta: e.ruta,
        opciones: e.opciones,
        control,
        tarea: Tarea::Guardar { analisis: e.analisis, plan: plan.plan_con(&e.seguidas) },
    });
    estado.cola.hay_trabajo.notify_all();
    guardar_cola(&app);
    Ok(())
}

/// Miniatura de una foto o un vídeo para la lista (JPEG en data URL).
#[tauri::command]
async fn miniatura(ruta: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ruta = PathBuf::from(ruta);
        let img = match tipo_de(&ruta)? {
            Tipo::Imagen => encoger(&foto::abrir(&ruta).ok()?, LADO_MINIATURA_LISTA),
            Tipo::Video => {
                let info = ffmpeg::informacion(&ruta).ok()?;
                let v = info.video?;
                let k = LADO_MINIATURA_LISTA as f32 / v.w.max(v.h) as f32;
                let (w, h) = (((v.w as f32 * k).round() as usize).max(2), ((v.h as f32 * k).round() as usize).max(2));
                let t = (info.duracion / 3.0).min(2.0);
                Imagen { data: ffmpeg::fotograma(&ruta, t, w, h, v.hdr).ok()?, w, h }
            }
            Tipo::Audio => return None,
        };
        Some(jpeg_url(&img))
    })
    .await
    .ok()
    .flatten()
}

/// Lado de las miniaturas de la lista (en píxeles reales, para pantallas de alta densidad).
const LADO_MINIATURA_LISTA: usize = 112;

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
        // va primero: si Ombra ya está abierto, los archivos se mandan a esa ventana
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            recibir_archivos(app, argv.iter().skip(1).map(PathBuf::from).collect());
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let cola = Arc::new(Cola::default());
            app.manage(Estado {
                ajustes: Mutex::new(leer_ajustes_disco(&handle)),
                cola: cola.clone(),
                revisiones: Mutex::new(HashMap::new()),
                vista: Mutex::new(None),
                en_curso: Mutex::new(None),
                restaurado: Default::default(),
                iniciales: Default::default(),
                interfaz_lista: Default::default(),
                descargando: Default::default(),
                cancelar_descarga: Default::default(),
            });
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
            datos_revision,
            escuchar,
            guardar_informe,
            ver_fotograma,
            guardar_revision,
            borrador_revision,
            seguir_zona,
            modelo_preciso,
            tarjeta_grafica,
            descargar_modelo_preciso,
            cancelar_descarga,
            buscar_actualizacion,
            instalar_actualizacion,
            abrir_descargas,
            restaurar,
            miniatura,
            mostrar,
            abrir,
            version
        ])
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Ombra")
        .run(|_app, _evento| {
            // Mac: "Abrir con Ombra" llega como evento, no como argumentos
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _evento {
                recibir_archivos(_app, urls.iter().filter_map(|u| u.to_file_path().ok()).collect());
            }
        });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_descarga_comprueba_tamano_y_huella() {
        use std::io::{Read, Write};
        use std::sync::atomic::AtomicBool;
        let datos: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let huella = "f4c3aa6e3b02d1d6d6f24e4b6ac30b6a4ad7b8c35e18f0b1f1a6a3d5f0c2c1b0"; // falsa a propósito
        let servidor = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let puerto = servidor.local_addr().unwrap().port();
        let d2 = datos.clone();
        std::thread::spawn(move || {
            for c in servidor.incoming().take(2) {
                let mut c = c.unwrap();
                let mut peticion = [0u8; 1024];
                let _ = c.read(&mut peticion);
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", d2.len());
                let _ = c.write_all(&d2);
            }
        });
        let dir = std::env::temp_dir().join(format!("ombra-descarga-{}", std::process::id()));
        let destino = dir.join("modelo.bin");
        let url = format!("http://127.0.0.1:{puerto}/modelo.bin");
        let no = AtomicBool::new(false);
        // con una huella que no coincide, no se queda nada
        let r = descargar(&url, &destino, datos.len() as u64, huella, &mut |_| {}, &no);
        assert!(r.is_err() && !destino.exists() && !destino.with_extension("parte").exists());
        // con la buena, se queda el archivo completo
        use sha2::{Digest, Sha256};
        let buena: String = Sha256::digest(&datos).iter().map(|b| format!("{b:02x}")).collect();
        let mut ultimo = 0.0;
        descargar(&url, &destino, datos.len() as u64, &buena, &mut |f| ultimo = f, &no).unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), datos);
        assert_eq!(ultimo, 1.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Necesita internet: `cargo test -p ombra -- --ignored`
    #[test]
    #[ignore]
    fn se_llega_a_hugging_face() {
        let agente = ureq::AgentBuilder::new().try_proxy_from_env(true).build();
        let r = agente.get(URL_PRECISO).set("Range", "bytes=0-1023").call().expect("no se llega a Hugging Face");
        assert!(r.status() == 206 || r.status() == 200);
    }

    #[test]
    fn base64_como_el_estandar() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn el_plan_de_la_interfaz_se_ordena() {
        let ui: PlanUi = serde_json::from_str(
            r#"{"visibles":[3],"manuales":[{"caja":[50,60,10,20],"desde":9,"hasta":2}],"efecto":"negro"}"#,
        )
        .unwrap();
        let p = ui.plan();
        assert_eq!(p.visibles, vec![3]);
        assert_eq!(p.manuales[0], ZonaManual::quieta([10.0, 20.0, 50.0, 60.0], 2, 9));
        assert_eq!(p.efecto, Some(Efecto::Negro));
        // sin nada: se tapa todo con el efecto de los ajustes
        let p: PlanUi = serde_json::from_str("{}").unwrap();
        assert!(p.plan().visibles.is_empty() && p.plan().efecto.is_none() && p.plan().pitar.is_none());
        let p: PlanUi = serde_json::from_str(r#"{"pitar":[0,4]}"#).unwrap();
        assert_eq!(p.plan().pitar, Some(vec![0, 4]));
    }
}
