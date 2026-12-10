// Interfaz de Ombra: arrastrar y soltar, ajustes y lista con el progreso.
// Habla con el motor en Rust a través de Tauri (window.__TAURI__).
"use strict";

const tauri = window.__TAURI__;
const invoke = (cmd, args) => tauri.core.invoke(cmd, args);

const api = {
  leerAjustes: () => invoke("leer_ajustes"),
  guardarAjustes: (cambios) => invoke("guardar_ajustes", { cambios }),
  elegirArchivos: () => invoke("elegir_archivos"),
  elegirCarpetaEntrada: () => invoke("elegir_carpeta_entrada"),
  elegirCarpetaSalida: () => invoke("elegir_carpeta_salida"),
  anadir: (rutas) => invoke("anadir", { rutas }),
  archivosIniciales: () => invoke("archivos_iniciales"),
  cancelar: (id) => invoke("cancelar", { id: id ?? null }),
  datosRevision: (id) => invoke("datos_revision", { id }),
  escuchar: (id, desde, segundos, comoQueda, plan) => invoke("escuchar", { id, desde, segundos, comoQueda, plan }),
  verFotograma: (id, fotograma, plan) => invoke("ver_fotograma", { id, fotograma, plan }),
  guardarRevision: (id, plan) => invoke("guardar_revision", { id, plan }),
  borradorRevision: (id, borrador) => invoke("borrador_revision", { id, borrador }),
  restaurar: () => invoke("restaurar"),
  buscarActualizacion: () => invoke("buscar_actualizacion"),
  instalarActualizacion: () => invoke("instalar_actualizacion"),
  abrirDescargas: () => invoke("abrir_descargas"),
  alActualizar: (cb) => tauri.event.listen("actualizacion", (e) => cb(e.payload)),
  modeloPreciso: () => invoke("modelo_preciso"),
  tarjetaGrafica: () => invoke("tarjeta_grafica"),
  descargarModeloPreciso: () => invoke("descargar_modelo_preciso"),
  cancelarDescarga: () => invoke("cancelar_descarga"),
  alDescargar: (cb) => tauri.event.listen("descarga", (e) => cb(e.payload)),
  seguirZona: (id, caja, fotograma) => invoke("seguir_zona", { id, caja, fotograma }),
  alSeguir: (cb) => tauri.event.listen("seguimiento", (e) => cb(e.payload)),
  mostrar: (ruta) => invoke("mostrar", { ruta }),
  abrir: (ruta) => invoke("abrir", { ruta }),
  version: () => invoke("version"),
  guardarInforme: (texto, salida) => invoke("guardar_informe", { texto, salida }),
  miniatura: (ruta) => invoke("miniatura", { ruta }),
  zoom: (factor) => tauri.webview.getCurrentWebview().setZoom(factor),
  alProgreso: (cb) => tauri.event.listen("progreso", (e) => cb(e.payload)),
  alAnadir: (cb) => tauri.event.listen("anadidos", (e) => cb(e.payload)),
  alArrastrar: (cb) => tauri.webview.getCurrentWebview().onDragDropEvent((e) => cb(e.payload)),
};

const $ = (id) => document.getElementById(id);

const ICONOS = {
  imagen: '<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="9" cy="10" r="2"/><path d="m21 16-5-5-9 9"/></svg>',
  video: '<svg viewBox="0 0 24 24"><rect x="3" y="5" width="13" height="14" rx="3"/><path d="m16 10 5-3v10l-5-3z"/></svg>',
  audio: '<svg viewBox="0 0 24 24"><path d="M4 10v4M8 7v10M12 4v16M16 8v8M20 11v2"/></svg>',
};
const TERMINADO = ["listo", "error", "cancelado"];
const PLAN_VACIO = { visibles: [], manuales: [], efecto: null };

/** id -> { datos, fase, avance, caras, salida, mensaje, voz, li } */
const items = new Map();
let ajustes;

// ------------------------------------------------------------------ ajustes
function pintarAjustes() {
  document.querySelectorAll(".segmentos[data-clave]").forEach((grupo) => {
    const clave = grupo.dataset.clave;
    grupo.querySelectorAll("button").forEach((b) => {
      const sel = String(ajustes[clave]) === b.dataset.valor;
      b.setAttribute("aria-checked", String(sel));
      b.tabIndex = sel ? 0 : -1;
    });
  });
  $("txtSalida").textContent = ajustes.carpetaSalida ?? t("juntoOriginal");
  $("txtSalida").title = ajustes.carpetaSalida ?? "";
  $("btnSalidaOriginal").hidden = !ajustes.carpetaSalida;
}

/** Grupo de botones que funciona como un grupo de radio (también con las flechas). */
function grupoRadio(grupo, alElegir) {
  const botones = [...grupo.querySelectorAll("button")];
  botones.forEach((b, i) => {
    b.addEventListener("click", () => alElegir(b));
    b.addEventListener("keydown", (e) => {
      const d = ["ArrowRight", "ArrowDown"].includes(e.key) ? 1 : ["ArrowLeft", "ArrowUp"].includes(e.key) ? -1 : 0;
      if (!d) return;
      e.preventDefault();
      e.stopPropagation();
      alElegir(botones[(i + d + botones.length) % botones.length]);
    });
  });
}

function marcarRadio(grupo, valor) {
  grupo.querySelectorAll("button").forEach((b) => {
    const sel = b.dataset.valor === String(valor);
    b.setAttribute("aria-checked", String(sel));
    b.tabIndex = sel ? 0 : -1;
  });
}

function prepararSegmentos() {
  document.querySelectorAll(".segmentos[data-clave]").forEach((grupo) => {
    const clave = grupo.dataset.clave;
    grupoRadio(grupo, async (b) => {
      const v = b.dataset.valor;
      const valor = v === "true" ? true : v === "false" ? false : /^\d+(\.\d+)?$/.test(v) ? Number(v) : v;
      ajustes = await api.guardarAjustes({ [clave]: valor });
      pintarAjustes();
      aplicarAspecto();
      b.focus();
      if (clave === "modeloVoz") comprobarModelo(true);
      if (clave === "gpu") pintarGpu();
    });
  });
}

// ------------------------------------------------------------------ lista
/** "1 pista de audio extra, 2 subtítulos" (vacío si no se quita nada). */
function listaQuitado([pistas, subtitulos] = [0, 0]) {
  const partes = [];
  if (pistas) partes.push(pistas === 1 ? t("pistaExtra") : t("pistasExtra", { n: pistas }));
  if (subtitulos) partes.push(subtitulos === 1 ? t("subtitulo1") : t("subtitulosN", { n: subtitulos }));
  return partes.join(", ");
}

function textoEstado(e) {
  return textoFase(e) + (["analizando", "transcribiendo", "voz", "guardando"].includes(e.fase) ? tiempoRestante(e) : "");
}

function textoFase(e) {
  const pct = `${Math.round(e.avance * 100)} %`;
  const caras = e.caras != null ? ` · ${e.caras} ${e.caras === 1 ? t("cara") : t("caras_n")}` : "";
  switch (e.fase) {
    case "espera":
      return t("enCola");
    case "analizando":
      return t(e.datos.tipo === "video" ? "buscandoSeguir" : "buscando", { pct }) + caras;
    case "transcribiendo":
      return t("transcribiendo", { pct });
    case "voz":
      return t("cambiandoVoz", { pct });
    case "guardando":
      return (e.datos.tipo === "video" ? t("tapandoGuardando", { pct }) : t("guardando")) + caras;
    case "listo": {
      const partes = [];
      if (e.datos.tipo !== "audio")
        partes.push(e.caras ? `${e.caras} ${e.caras === 1 ? t("caraTapada") : t("carasTapadas")}` : t("sinCaras"));
      // con el informe se sabe de verdad si había voz que cambiar (un vídeo puede no tener sonido)
      const voz = e.informe ? e.informe.voz : e.datos.tipo !== "imagen" && e.voz !== "ninguna";
      if (voz) partes.push(t("vozCambiada"));
      if (e.palabras) partes.push(e.palabras === 1 ? t("palabraPitada") : t("palabrasPitadas", { n: e.palabras }));
      if (e.codificador && !["libx264", "gif"].includes(e.codificador)) partes.push(t("conGpu"));
      const quitado = listaQuitado(e.quitado);
      if (quitado) partes.push(t("quitados", { lista: quitado }));
      if (e.informe?.quedan.length) partes.push(t("quedanDatos"));
      else if (e.informe?.datos.length) partes.push(t("datosBorrados"));
      return [t("listo"), ...partes].join(" · ");
    }
    case "revision": {
      const partes = [];
      const n = e.caras ?? 0;
      const p = e.palabras ?? 0;
      if (n) partes.push(n === 1 ? t("encontrado1") : t("encontradosN", { n }));
      if (p) partes.push(p === 1 ? t("palabra1") : t("palabrasN", { n: p }));
      return t("paraRevisar", { caras: partes.join(" · ") || t("nadaEncontrado") });
    }
    case "cancelado":
      return t("cancelado");
    case "error":
      return e.mensaje ?? t("error") + ": " + t("desconocido");
  }
  return "";
}

function crearItem(d) {
  const li = document.createElement("li");
  li.className = "item espera";
  li.innerHTML = `
    <div class="item-icono" aria-hidden="true">${ICONOS[d.tipo] ?? ICONOS.imagen}</div>
    <div class="item-texto">
      <div class="item-nombre"></div>
      <div class="item-estado"></div>
      <div class="barra"><div></div></div>
    </div>
    <div class="item-acciones"></div>`;
  const nombre = li.querySelector(".item-nombre");
  nombre.textContent = d.nombre;
  nombre.title = d.ruta;
  const barra = li.querySelector(".barra");
  barra.setAttribute("role", "progressbar");
  barra.setAttribute("aria-valuemin", "0");
  barra.setAttribute("aria-valuemax", "100");
  barra.setAttribute("aria-label", d.nombre);
  if (d.tipo !== "audio")
    api
      .miniatura(d.ruta)
      .then((src) => {
        if (!src) return;
        const img = document.createElement("img");
        img.src = src;
        img.alt = "";
        const icono = li.querySelector(".item-icono");
        icono.replaceChildren(img);
        icono.classList.add("con-miniatura");
      })
      .catch(() => {});
  $("lista").append(li);
  li.scrollIntoView({ block: "nearest" });
  const e = { datos: d, fase: "espera", avance: 0, voz: ajustes.voz, li };
  items.set(d.id, e);
  pintarItem(e);
}

function boton(texto, clase, accion) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "btn pequeno " + clase;
  b.textContent = texto;
  b.addEventListener("click", accion);
  return b;
}

/** Avance total del archivo: cada fase pesa distinto según el tipo. */
const PESOS = {
  video: { analizando: 0.45, transcribiendo: 0.1, voz: 0.1, guardando: 0.35 },
  audio: { transcribiendo: 0.45, voz: 0.45, guardando: 0.1 },
  imagen: { analizando: 0.5, guardando: 0.5 },
};
function pesoFase(e) {
  if (e.fase === "listo") return 1;
  const pesos = PESOS[e.datos.tipo] ?? {};
  let antes = 0;
  for (const [fase, peso] of Object.entries(pesos)) {
    if (fase === e.fase) return antes + e.avance * peso;
    antes += peso;
  }
  return e.avance;
}

function pintarItem(e) {
  e.li.className = "item " + e.fase;
  e.li.querySelector(".item-estado").textContent = textoEstado(e);
  const avance = Math.round(pesoFase(e) * 100);
  e.li.querySelector(".barra > div").style.width = `${avance}%`;
  e.li.querySelector(".barra").setAttribute("aria-valuenow", String(avance));
  const acc = e.li.querySelector(".item-acciones");
  acc.replaceChildren();
  if (e.fase === "revision") {
    acc.append(
      boton(t("descartar"), "fantasma peligro", () => api.cancelar(e.datos.id)),
      boton(t("guardar"), "", () => guardarSinCambios(e)),
      boton(t("revisar"), "primario", () => abrirRevision(e.datos.id)),
    );
  } else if (e.fase === "listo" && e.salida) {
    if (e.informe) acc.append(boton(t("informe"), "fantasma", () => abrirInforme(e)));
    acc.append(
      boton(t("abrir"), "fantasma", () => api.abrir(e.salida)),
      boton(t("mostrar"), "", () => api.mostrar(e.salida)),
    );
  } else if (!TERMINADO.includes(e.fase)) {
    acc.append(boton(t("cancelar"), "fantasma peligro", () => api.cancelar(e.datos.id)));
  }
  pintarResumen();
}

function pintarResumen() {
  const todos = [...items.values()];
  const activos = todos.filter((e) => !TERMINADO.includes(e.fase)).length;
  const hechos = todos.filter((e) => e.fase === "listo").length;
  const enRevision = todos.filter((e) => e.fase === "revision").length;
  $("btnGuardarTodo").hidden = enRevision < 2;
  $("btnGuardarTodo").textContent = t("guardarTodo", { n: enRevision });
  $("vacio").hidden = todos.length > 0;
  $("zona").classList.toggle("compacta", todos.length > 0);
  $("contador").textContent = todos.length ? t("listos", { hechos, total: todos.length }) : "";
  $("btnCancelarTodo").hidden = activos === 0;
  $("btnLimpiar").hidden = todos.length === activos;
  const procesando = activos - enRevision;
  document.title = procesando ? `Ombra · ${t("enProceso", { n: procesando })}` : "Ombra";
}

/** Aviso informativo arriba de la lista (desaparece solo). */
function informar(texto) {
  const li = document.createElement("li");
  li.className = "item info";
  li.innerHTML = '<div class="item-icono"></div><div class="item-texto"><div class="item-estado"></div></div><div></div>';
  li.querySelector(".item-estado").textContent = texto;
  $("lista").prepend(li);
  anunciar(texto);
  setTimeout(() => li.remove(), 7000);
}

function avisar(t) {
  const li = document.createElement("li");
  li.className = "item error";
  li.innerHTML = '<div class="item-icono"></div><div class="item-texto"><div class="item-estado"></div></div><div></div>';
  li.querySelector(".item-estado").textContent = t;
  $("lista").prepend(li);
  setTimeout(() => li.remove(), 5000);
}

// ------------------------------------------------------------------ actualizaciones
let actualizacion = null;

function pintarActualizacion(avance = null) {
  const caja = $("actualizacion");
  caja.hidden = !actualizacion;
  if (!actualizacion) return;
  $("actualizacionTexto").textContent =
    avance == null
      ? t("hayVersion", { version: actualizacion.version })
      : t("actualizando", { pct: `${Math.round(avance * 100)} %` });
  $("actualizacionSi").textContent = actualizacion.automatica ? t("actualizar") : t("descargarVersion");
  $("actualizacionSi").disabled = avance != null;
  $("actualizacionNo").hidden = avance != null;
}

async function prepararActualizaciones() {
  $("actualizacionNo").addEventListener("click", () => {
    actualizacion = null;
    pintarActualizacion();
  });
  $("actualizacionSi").addEventListener("click", async () => {
    if (!actualizacion.automatica) return api.abrirDescargas();
    pintarActualizacion(0);
    try {
      await api.instalarActualizacion(); // al terminar, Ombra se reinicia solo
    } catch (err) {
      pintarActualizacion();
      avisar(`${t("actFallida")} ${err}`);
    }
  });
  await api.alActualizar((p) => pintarActualizacion(p.avance));
  // un poco después de abrir, para no retrasar el arranque
  setTimeout(async () => {
    actualizacion = await api.buscarActualizacion().catch(() => null);
    if (actualizacion) {
      pintarActualizacion();
      anunciar(t("hayVersion", { version: actualizacion.version }));
    }
  }, 3000);
}

// ------------------------------------------------------------------ modelo de voz preciso
const modelo = { estado: "basico", avance: 0 };

/** Qué se ve debajo del ajuste "Transcripción". */
function pintarModelo() {
  const caja = $("estadoModelo");
  caja.replaceChildren();
  caja.hidden = modelo.estado === "basico";
  const texto = (t2) => {
    const p = document.createElement("span");
    p.textContent = t2;
    return p;
  };
  if (modelo.estado === "descargando") {
    const barra = document.createElement("div");
    barra.className = "barra";
    barra.setAttribute("role", "progressbar");
    barra.setAttribute("aria-valuemin", "0");
    barra.setAttribute("aria-valuemax", "100");
    barra.setAttribute("aria-valuenow", String(Math.round(modelo.avance * 100)));
    barra.innerHTML = "<div></div>";
    barra.firstChild.style.width = `${modelo.avance * 100}%`;
    caja.append(
      texto(t("descargando", { pct: `${Math.round(modelo.avance * 100)} %` })),
      boton(t("cancelar2"), "fantasma", () => api.cancelarDescarga()),
      barra,
      texto(t("descargaNota")),
    );
  } else if (modelo.estado === "falta") {
    caja.append(texto(t("modeloFalta")), boton(t("descargar"), "", () => descargarModelo()), texto(t("descargaNota")));
  } else if (modelo.estado === "listo") {
    caja.append(texto(t("modeloListo")));
  }
}

/** Mira si el modelo preciso está; si se acaba de elegir y falta, lo descarga. */
async function comprobarModelo(recienElegido = false) {
  if (ajustes.modeloVoz !== "preciso") {
    modelo.estado = "basico";
    return pintarModelo();
  }
  if (modelo.estado === "descargando") return;
  const hay = await api.modeloPreciso().catch(() => false);
  modelo.estado = hay ? "listo" : "falta";
  pintarModelo();
  if (!hay && recienElegido) descargarModelo();
}

async function descargarModelo() {
  modelo.estado = "descargando";
  modelo.avance = 0;
  pintarModelo();
  try {
    await api.descargarModeloPreciso();
    modelo.estado = "listo";
    anunciar(t("modeloListo"));
  } catch (err) {
    // si no se pudo, se sigue con el básico
    modelo.estado = "basico";
    ajustes = await api.guardarAjustes({ modeloVoz: "basico" });
    pintarAjustes();
    if (!String(err).includes("cancelado")) avisar(`${t("descargaFallida")} ${err}`);
  }
  pintarModelo();
}

// ------------------------------------------------------------------ tarjeta gráfica
/** undefined: sin mirar; null: no hay ninguna que sirva; texto: su nombre. */
let tarjeta;

/** Qué se ve debajo del ajuste "Tarjeta gráfica": con cuál se transcribe la voz. */
async function pintarGpu() {
  const caja = $("estadoGpu");
  if (!ajustes?.gpu) {
    caja.hidden = true;
    return;
  }
  if (tarjeta === undefined) tarjeta = await api.tarjetaGrafica().catch(() => null);
  if (!ajustes.gpu) return;
  caja.textContent = tarjeta ? t("gpuVoz", { tarjeta }) : t("gpuVozNo");
  caja.hidden = false;
}

// ------------------------------------------------------------------ aspecto y accesibilidad
const ZOOM = { normal: 1, grande: 1.15, "muy-grande": 1.3 };
const sistemaClaro = window.matchMedia?.("(prefers-color-scheme: light)");

/** Tema, contraste, animaciones y tamaño del texto según los ajustes. */
function aplicarAspecto() {
  if (!ajustes) return;
  const raiz = document.documentElement;
  const tema = ajustes.tema ?? "sistema";
  const claro = tema === "claro" || (tema === "sistema" && sistemaClaro?.matches);
  raiz.dataset.tema = tema;
  raiz.dataset.temaEfectivo = claro ? "claro" : "oscuro";
  raiz.dataset.contraste = ajustes.contraste ? "alto" : "normal";
  raiz.dataset.movimiento = ajustes.movimiento ?? "sistema";
  const zoom = ZOOM[ajustes.tamanoTexto] ?? 1;
  if (zoom !== aplicarAspecto.zoom) {
    aplicarAspecto.zoom = zoom;
    Promise.resolve()
      .then(() => api.zoom(zoom))
      .catch(() => {});
  }
}
sistemaClaro?.addEventListener?.("change", aplicarAspecto);

/** Cuenta algo a los lectores de pantalla (sin robar el foco). */
function anunciar(texto) {
  const zona = $("anuncios");
  zona.textContent = "";
  setTimeout(() => (zona.textContent = texto), 50);
}

let focoAntesDialogo = null;
function abrirAccesibilidad() {
  const d = $("dlgAccesibilidad");
  if (!d.hidden) return;
  focoAntesDialogo = document.activeElement;
  d.hidden = false;
  (d.querySelector('[aria-checked="true"]') ?? $("accCerrar")).focus();
}
function cerrarAccesibilidad() {
  const d = $("dlgAccesibilidad");
  if (d.hidden) return;
  d.hidden = true;
  focoAntesDialogo?.focus?.();
}

/** El Tab no sale de un diálogo abierto. */
function atraparFoco(e, contenedor) {
  if (e.key !== "Tab") return;
  const enfocables = [...contenedor.querySelectorAll("button, input, select, [tabindex='0']")].filter(
    (el) => !el.hidden && el.offsetParent !== null && el.tabIndex >= 0,
  );
  if (!enfocables.length) return;
  const [primero, final] = [enfocables[0], enfocables[enfocables.length - 1]];
  if (e.shiftKey && document.activeElement === primero) {
    e.preventDefault();
    final.focus();
  } else if (!e.shiftKey && document.activeElement === final) {
    e.preventDefault();
    primero.focus();
  }
}

// ------------------------------------------------------------------ informe
/** Orden y nombre de cada tipo de dato oculto. */
const DATOS_OCULTOS = [
  "ubicacion",
  "dispositivo",
  "fecha",
  "autor",
  "software",
  "comentario",
  "identificador",
  "miniatura",
  "otros",
];
const nombreDato = (d) => t("dato_" + d);
const nombreArchivo = (ruta) => (ruta || "").split(/[\\/]/).pop();

/**
 * El informe por secciones: [{ titulo, lineas, aviso }]. Solo dice qué tipo de
 * datos había, nunca su contenido.
 */
function seccionesInforme(e) {
  const i = e.informe;
  const orden = (l) => [...l].sort((a, b) => DATOS_OCULTOS.indexOf(a) - DATOS_OCULTOS.indexOf(b));
  const secciones = [];
  secciones.push({
    titulo: t("infDatos"),
    lineas: i.datos.length ? orden(i.datos).map(nombreDato) : [t("infSinDatos")],
  });
  secciones.push({
    titulo: t("infComprobacion"),
    lineas: [
      i.quedan.length
        ? t("infQuedan", { lista: orden(i.quedan).map(nombreDato).join(", ") })
        : i.datos.length
          ? t("infLimpio")
          : t("infLimpioSin"),
    ],
    aviso: i.quedan.length > 0,
    bien: i.quedan.length === 0,
  });
  const tapado = [];
  if (i.caras[1]) tapado.push(t("infCaras", { n: i.caras[0], total: i.caras[1] }));
  if (i.textos[1]) tapado.push(t("infTextos", { n: i.textos[0], total: i.textos[1] }));
  if (i.zonas) tapado.push(t("infZonas", { n: i.zonas }));
  if (i.palabras) tapado.push(t(i.silencio ? "infSilenciadas" : "infPitadas", { n: i.palabras }));
  if (i.voz) tapado.push(t("infVoz"));
  if (i.quitado[0]) tapado.push(t("infPistas", { n: i.quitado[0] }));
  if (i.quitado[1]) tapado.push(t("infSubtitulos", { n: i.quitado[1] }));
  secciones.push({ titulo: t("infTapado"), lineas: tapado.length ? tapado : [t("infNada")] });
  return secciones;
}

/** El informe como texto, para copiarlo o guardarlo. */
function textoInforme(e) {
  const fecha = new Date().toLocaleString(idiomaActual);
  const cab = [
    t("infTitulo", { nombre: e.datos.nombre }),
    "",
    `${t("infOriginal")}: ${e.datos.nombre}`,
    `${t("infGuardado")}: ${nombreArchivo(e.salida)}`,
    `${t("infFecha")}: ${fecha} · Ombra ${$("version").textContent.replace(/^v/, "")}`,
  ];
  const cuerpo = seccionesInforme(e).flatMap((s) => ["", s.titulo, ...s.lineas.map((l) => `  - ${l}`)]);
  return [...cab, ...cuerpo, "", t("infPrivado"), ""].join("\n");
}

let informeAbierto = null;
function abrirInforme(e) {
  const d = $("dlgInforme");
  informeAbierto = e;
  if (d.hidden) focoAntesDialogo = document.activeElement;
  $("tituloInf").textContent = t("infTitulo", { nombre: e.datos.nombre });
  const cuerpo = $("infCuerpo");
  cuerpo.replaceChildren();
  const archivos = document.createElement("dl");
  archivos.className = "informe-archivos";
  for (const [k, v] of [
    [t("infOriginal"), e.datos.nombre],
    [t("infGuardado"), nombreArchivo(e.salida)],
  ]) {
    const dt = document.createElement("dt");
    dt.textContent = k;
    const dd = document.createElement("dd");
    dd.textContent = v;
    archivos.append(dt, dd);
  }
  cuerpo.append(archivos);
  for (const s of seccionesInforme(e)) {
    const sec = document.createElement("section");
    sec.className = "informe-seccion" + (s.aviso ? " aviso" : "") + (s.bien ? " bien" : "");
    const h = document.createElement("h3");
    h.textContent = s.titulo;
    const ul = document.createElement("ul");
    for (const l of s.lineas) {
      const li = document.createElement("li");
      li.textContent = l;
      ul.append(li);
    }
    sec.append(h, ul);
    cuerpo.append(sec);
  }
  const nota = document.createElement("p");
  nota.className = "rev-vacio";
  nota.textContent = t("infPrivado");
  cuerpo.append(nota);
  $("infEstado").textContent = "";
  d.hidden = false;
  $("infGuardar").focus();
}

function cerrarInforme() {
  const d = $("dlgInforme");
  if (d.hidden) return;
  d.hidden = true;
  informeAbierto = null;
  focoAntesDialogo?.focus?.();
}

async function copiarTexto(texto) {
  try {
    await navigator.clipboard.writeText(texto);
    return true;
  } catch {
    // sin permiso para el portapapeles: a la antigua
    const area = document.createElement("textarea");
    area.value = texto;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.append(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    return ok;
  }
}

function prepararInforme() {
  $("infCerrar").addEventListener("click", cerrarInforme);
  $("dlgInforme").addEventListener("click", (e) => {
    if (e.target === $("dlgInforme")) cerrarInforme();
  });
  $("dlgInforme").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      cerrarInforme();
    }
    atraparFoco(e, $("dlgInforme"));
  });
  $("infCopiar").addEventListener("click", async () => {
    if (!informeAbierto) return;
    $("infEstado").textContent = (await copiarTexto(textoInforme(informeAbierto))) ? t("copiado") : t("noCopiado");
  });
  $("infGuardar").addEventListener("click", async () => {
    if (!informeAbierto) return;
    try {
      const donde = await api.guardarInforme(textoInforme(informeAbierto), informeAbierto.salida);
      if (donde) $("infEstado").textContent = t("informeGuardado", { nombre: nombreArchivo(donde) });
    } catch (err) {
      $("infEstado").textContent = String(err);
    }
  });
}

function prepararAccesibilidad() {
  $("btnAccesibilidad").addEventListener("click", abrirAccesibilidad);
  $("accCerrar").addEventListener("click", cerrarAccesibilidad);
  $("dlgAccesibilidad").addEventListener("click", (e) => {
    if (e.target === $("dlgAccesibilidad")) cerrarAccesibilidad();
  });
  $("dlgAccesibilidad").addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      cerrarAccesibilidad();
    }
    atraparFoco(e, $("dlgAccesibilidad"));
  });
  // atajos de teclado generales
  document.addEventListener("keydown", (e) => {
    const ctrl = e.ctrlKey || e.metaKey;
    if (e.key === "F1") {
      e.preventDefault();
      abrirAccesibilidad();
    } else if (ctrl && e.key.toLowerCase() === "o" && !rev.id && $("dlgAccesibilidad").hidden) {
      e.preventDefault();
      e.shiftKey ? api.elegirCarpetaEntrada() : api.elegirArchivos();
    } else if (ctrl && e.key === "Enter" && rev.id) {
      e.preventDefault();
      guardarRevisionActual();
    }
  });
}

/** "~40 s", "~3 min" */
function duracionCorta(seg) {
  if (seg < 60) return `${Math.max(5, Math.round(seg / 5) * 5)} s`;
  return `${Math.round(seg / 60)} min`;
}

/** Tiempo que le queda a un archivo, a partir de cómo avanza. */
function tiempoRestante(e) {
  const p = pesoFase(e);
  if (!e.inicio || p <= (e.p0 ?? 0) + 0.03) return "";
  const pasado = (performance.now() - e.inicio) / 1000;
  if (pasado < 4) return "";
  const resto = (pasado * (1 - p)) / (p - e.p0);
  return resto > 2 ? ` · ${t("quedan", { tiempo: duracionCorta(resto) })}` : "";
}

// ------------------------------------------------------------------ idioma
/** La primera vez (sin idioma guardado) se pregunta antes de mostrar nada. */
function preguntarIdioma() {
  return new Promise((resolver) => {
    const pantalla = $("pantallaIdioma");
    const caja = $("botonesIdioma");
    const sugerido = idiomaDelSistema();
    aplicarIdioma(sugerido);
    caja.replaceChildren();
    for (const { codigo, nombre } of IDIOMAS) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "btn-idioma" + (codigo === sugerido ? " sugerido" : "");
      b.lang = codigo;
      b.innerHTML = `<span></span><small>${codigo}</small>`;
      b.querySelector("span").textContent = nombre;
      b.addEventListener("mouseenter", () => aplicarIdioma(codigo));
      b.addEventListener("focus", () => aplicarIdioma(codigo));
      b.addEventListener("click", () => {
        pantalla.hidden = true;
        resolver(codigo);
      });
      caja.append(b);
    }
    pantalla.hidden = false;
    caja.querySelector(".sugerido")?.focus();
  });
}

function prepararSelectorIdioma() {
  const sel = $("selIdioma");
  sel.replaceChildren(
    ...IDIOMAS.map(({ codigo, nombre }) => {
      const o = document.createElement("option");
      o.value = codigo;
      o.textContent = nombre;
      return o;
    }),
  );
  sel.value = idiomaActual;
  sel.addEventListener("change", async () => {
    ajustes = await api.guardarAjustes({ idioma: sel.value });
    cambiarIdioma(ajustes.idioma);
  });
}

function cambiarIdioma(codigo) {
  aplicarIdioma(codigo);
  $("selIdioma").value = idiomaActual;
  pintarAjustes();
  for (const e of items.values()) pintarItem(e);
  pintarResumen();
  pintarModelo();
  pintarGpu();
  pintarActualizacion();
  if (rev.datos) pintarRevisionCompleta();
}

// ------------------------------------------------------------------ revisión
/**
 * Pantalla de revisión: enseña lo encontrado y deja decidir qué se tapa.
 * Las coordenadas de cajas y zonas van siempre en píxeles del original.
 */
const rev = {
  id: null,
  datos: null,
  visibles: new Set(),
  manuales: [],
  efecto: null,
  /** posiciones de las palabras que se tapan */
  pitar: new Set(),
  f: 0,
  ver: "comparar",
  cajas: [],
  peticion: 0,
  espera: null,
  resaltada: null,
  autoAbrir: true,
  /** pidiendo los datos de una revisión (para no abrir dos a la vez) */
  abriendo: false,
  foco: null,
  /** la última palabra que se ha tocado (para escuchar desde ahí) */
  ultimaPalabra: null,
  /** escuchar: "queda" (como quedará) u "original"; trozo que suena */
  oido: { modo: "queda", sonando: false, desde: 0, pedido: 0, siguiente: null },
};

function planActual() {
  return {
    visibles: [...rev.visibles],
    manuales: rev.manuales.map(({ caja, desde, hasta, seguida }) => ({ caja, desde, hasta, seguida: seguida ?? null })),
    efecto: rev.efecto,
    pitar: [...rev.pitar].sort((a, b) => a - b),
  };
}

function guardarSinCambios(e) {
  api.guardarRevision(e.datos.id, PLAN_VACIO).catch((err) => avisar(String(err)));
  e.fase = "espera";
  pintarItem(e);
}

function pendientesDeRevision() {
  return [...items.values()].filter((e) => e.fase === "revision" && e.datos.id !== rev.id);
}

function reloj(seg) {
  const s = Math.max(0, Math.floor(seg));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

const segundoDe = (f) => (rev.datos?.fps ? f / rev.datos.fps : 0);
const esVideo = () => rev.datos?.tipo === "video";
const ultimo = () => Math.max(0, (rev.datos?.fotogramas ?? 1) - 1);
const esAudio = () => rev.datos?.tipo === "audio";
const deClase = (clase) => rev.datos.hallazgos.filter((h) => h.clase === clase);
/** "Cara 2", "Texto 1"... (numerados por separado) */
/** Caras (o textos) unidas porque son la misma: se deciden juntas. */
const grupoDe = (id) => rev.grupos.find((g) => g.includes(id)) ?? [id];
/** Uno por grupo (el que sale antes): son los que se enseñan en la lista. */
const representantes = (clase) => deClase(clase).filter((h) => grupoDe(h.id)[0] === h.id);
const hallazgo = (id) => rev.datos.hallazgos.find((x) => x.id === id);

function numeroDe(id) {
  const h = hallazgo(id);
  return representantes(h?.clase ?? "cara").findIndex((x) => x.id === grupoDe(id)[0]) + 1;
}
/** "Cara 2", "Texto 1"... (numerados por separado; los unidos comparten número) */
function nombreDe(id) {
  const n = numeroDe(id);
  return hallazgo(id)?.clase === "texto" ? t("textoN", { n }) : t("caraN", { n });
}
const etiquetaDe = (id, clase) => (clase === "texto" ? `T${numeroDe(id)}` : String(numeroDe(id)));

function unir(a, b) {
  const [ga, gb] = [grupoDe(a), grupoDe(b)];
  const primera = (id) => hallazgo(id)?.primera ?? 0;
  const nuevo = [...new Set([...ga, ...gb])].sort((x, y) => primera(x) - primera(y) || x - y);
  rev.grupos = rev.grupos.filter((g) => g !== ga && g !== gb).concat([nuevo]);
  // todas quedan como estaba la primera elegida
  const visible = rev.visibles.has(a);
  for (const id of nuevo) visible ? rev.visibles.add(id) : rev.visibles.delete(id);
  rev.uniendo = null;
  pintarCaras();
  pintarCapa();
  pintarResumenRevision();
  pedirFotograma(true);
}

function separar(id) {
  rev.grupos = rev.grupos.filter((g) => !g.includes(id));
  pintarCaras();
  pintarCapa();
  pintarResumenRevision();
}

async function abrirRevision(id) {
  const e = items.get(id);
  if (!e || e.fase !== "revision") return;
  let datos;
  rev.abriendo = true;
  try {
    datos = await api.datosRevision(id);
  } catch (err) {
    avisar(String(err));
    return;
  } finally {
    rev.abriendo = false;
  }
  if (!rev.id) rev.foco = document.activeElement;
  Object.assign(rev, {
    id,
    datos,
    visibles: new Set(),
    manuales: [],
    efecto: datos.efecto,
    pitar: new Set(datos.palabras.flatMap((p, i) => (p.sugerida ? [i] : []))),
    f: datos.hallazgos[0]?.primera ?? 0,
    cajas: [],
    resaltada: null,
    grupos: [],
    uniendo: null,
    ultimaPalabra: null,
  });
  pararEscucha();
  const b = datos.borrador;
  if (b) {
    // decisiones a medias de la última vez
    rev.visibles = new Set(b.visibles ?? []);
    rev.manuales = b.manuales ?? [];
    rev.pitar = new Set(b.pitar ?? [...rev.pitar]);
    rev.efecto = b.efecto ?? rev.efecto;
    rev.grupos = b.grupos ?? [];
    if (Number.isFinite(b.f)) rev.f = b.f;
  }
  $("revNombre").textContent = datos.nombre;
  $("revNombre").title = e.datos.ruta;
  $("revTiempo").hidden = !esVideo();
  $("revision").dataset.tipo = datos.tipo;
  // en un audio, lo que se dice ocupa el centro; si no, va en el lateral, tras los textos
  if (esAudio()) $("revEscenario").parentElement.append($("revBloqueVoz"));
  else $("revBloqueTextos").after($("revBloqueVoz"));
  $("revFotograma").max = ultimo();
  $("revOriginal").removeAttribute("src");
  $("revTapada").removeAttribute("src");
  $("revision").hidden = false;
  document.body.classList.add("con-revision");
  encajar();
  pintarRevisionCompleta();
  if (!esAudio()) pedirFotograma(true);
  $("revGuardar").focus();
}

function cerrarRevision() {
  if (!rev.id) return;
  pararEscucha();
  clearTimeout(rev.espera);
  rev.id = null;
  rev.datos = null;
  rev.peticion++;
  $("revision").hidden = true;
  document.body.classList.remove("con-revision");
  rev.foco?.focus?.();
}

/** Abre la siguiente revisión pendiente (si hay), o cierra. */
function seguirOCerrar() {
  const siguiente = pendientesDeRevision()[0];
  cerrarRevision();
  if (siguiente) abrirRevision(siguiente.datos.id);
}

async function guardarRevisionActual() {
  const id = rev.id;
  try {
    await api.guardarRevision(id, planActual());
  } catch (err) {
    avisar(String(err));
  }
  const e = items.get(id);
  if (e) {
    e.fase = "espera";
    pintarItem(e);
  }
  seguirOCerrar();
}

/** Pide el fotograma actual (con un pequeño retraso si se está arrastrando). */
/** Guarda (con un poco de retraso) las decisiones a medias, por si se cierra Ombra. */
function cambioRevision() {
  if (!rev.id) return;
  clearTimeout(rev.esperaBorrador);
  const id = rev.id;
  const borrador = {
    visibles: [...rev.visibles],
    manuales: rev.manuales.map(({ siguiendo, ...z }) => z),
    pitar: [...rev.pitar],
    efecto: rev.efecto,
    grupos: rev.grupos ?? [],
    f: rev.f,
  };
  rev.esperaBorrador = setTimeout(() => api.borradorRevision(id, borrador).catch(() => {}), 600);
}

function pedirFotograma(ya = false) {
  clearTimeout(rev.espera);
  if (!rev.id) return;
  if (!ya) {
    rev.espera = setTimeout(() => pedirFotograma(true), 90);
    return;
  }
  const n = ++rev.peticion;
  const cargando = setTimeout(() => n === rev.peticion && ($("revCargando").hidden = false), 200);
  api
    .verFotograma(rev.id, rev.f, planActual())
    .then((v) => {
      if (n !== rev.peticion) return;
      $("revError").hidden = true;
      $("revOriginal").src = v.original;
      $("revTapada").src = v.tapada;
      rev.cajas = v.cajas;
      rev.enSeguidas = new Map(v.seguidas ?? []);
      pintarCapa();
    })
    .catch((err) => {
      if (n !== rev.peticion) return;
      $("revError").textContent = `${t("noMostrar")} ${err}`;
      $("revError").hidden = false;
    })
    .finally(() => {
      clearTimeout(cargando);
      if (n === rev.peticion) $("revCargando").hidden = true;
    });
}

function irA(f) {
  if (!rev.datos) return;
  rev.f = Math.min(ultimo(), Math.max(0, Math.round(f)));
  pintarTiempo();
  if (!rev.oido.sonando) pintarEscucha();
  cambioRevision();
  pedirFotograma();
}

/** Encaja el marco de la imagen en el espacio libre, sin deformarla. */
function encajar() {
  if (!rev.datos) return;
  const caja = $("revEscenario").getBoundingClientRect();
  const k = Math.min(caja.width / rev.datos.ancho, caja.height / rev.datos.alto);
  $("revMarco").style.width = `${Math.max(1, rev.datos.ancho * k)}px`;
  $("revMarco").style.height = `${Math.max(1, rev.datos.alto * k)}px`;
}

function pintarVista() {
  marcarRadio($("revVer"), rev.ver);
  const x = rev.ver === "original" ? 0 : rev.ver === "resultado" ? 100 : Number($("revComparar").value);
  $("revTapada").style.clipPath = `inset(0 ${100 - x}% 0 0)`;
  $("revDivisor").style.left = `${x}%`;
  $("revMarco").dataset.ver = rev.ver;
  $("revCompararFila").hidden = rev.ver !== "comparar";
}

function pintarTiempo() {
  if (!esVideo()) return;
  $("revFotograma").value = rev.f;
  $("revReloj").textContent = `${reloj(segundoDe(rev.f))} / ${reloj(segundoDe(ultimo() + 1))}`;
  document.querySelectorAll(".rev-cursor").forEach((c) => (c.style.left = `${(rev.f / Math.max(1, ultimo())) * 100}%`));
  marcarPalabraActual();
}

/** Porcentaje (0..100) de un valor en píxeles del original. */
const pctX = (x) => (x / rev.datos.ancho) * 100;
const pctY = (y) => (y / rev.datos.alto) * 100;

function situar(el, [x1, y1, x2, y2]) {
  el.style.left = `${pctX(x1)}%`;
  el.style.top = `${pctY(y1)}%`;
  el.style.width = `${pctX(x2 - x1)}%`;
  el.style.height = `${pctY(y2 - y1)}%`;
}

function alternarCara(id) {
  const visible = rev.visibles.has(id);
  for (const g of grupoDe(id)) visible ? rev.visibles.delete(g) : rev.visibles.add(g);
  pintarCaras();
  pintarResumenRevision();
  pedirFotograma(true);
}

/** Recuadros sobre la imagen: caras (se pulsan) y zonas añadidas (se quitan). */
function pintarCapa() {
  if (!rev.datos) return;
  const capa = $("revCapa");
  // la zona con el foco lo conserva aunque se rehaga la capa
  const enfocada = document.activeElement?.closest?.(".rev-caja.manual")?.dataset.zona;
  capa.querySelectorAll(".rev-caja").forEach((c) => c.remove());
  for (const c of rev.cajas) {
    const b = document.createElement("button");
    b.type = "button";
    const visible = rev.visibles.has(c.id);
    b.className =
      `rev-caja ${c.clase}` + (visible ? " visible" : "") + (rev.resaltada != null && grupoDe(rev.resaltada).includes(c.id) ? " resaltada" : "");
    const nombre = nombreDe(c.id);
    b.setAttribute("aria-label", t("revCaraAria", { nombre, estado: visible ? t("aLaVista") : t("tapada") }));
    b.title = nombre;
    b.innerHTML = `<span class="rev-caja-num">${etiquetaDe(c.id, c.clase)}</span>`;
    situar(b, c.caja);
    b.addEventListener("click", () => alternarCara(c.id));
    b.addEventListener("pointerdown", (e) => e.stopPropagation());
    capa.append(b);
  }
  rev.manuales.forEach((z, i) => {
    if (rev.f < z.desde || rev.f > z.hasta) return;
    // las que siguen el movimiento están donde diga el último fotograma pedido
    const caja = cajaDeZona(z);
    if (!caja) return;
    const d = document.createElement("div");
    d.className = "rev-caja manual" + (z.seguida ? " seguida" : "");
    d.dataset.zona = String(i);
    d.tabIndex = 0;
    d.setAttribute("role", "button");
    d.setAttribute("aria-roledescription", t("zonaRol"));
    d.setAttribute("aria-label", `${t("zonaN", { n: i + 1 })}: ${posicionZona(caja)}`);
    d.setAttribute("aria-describedby", "revAyudaZonas");
    situar(d, caja);
    d.addEventListener("keydown", (e) => teclaZona(e, i));
    d.addEventListener("pointerdown", (e) => arrastrarZona(e, i));
    const x = document.createElement("button");
    x.type = "button";
    x.className = "rev-quitar";
    x.title = t("quitarZona");
    x.setAttribute("aria-label", `${t("quitarZona")} ${i + 1}`);
    x.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7 7 17"/></svg>';
    x.addEventListener("pointerdown", (e) => e.stopPropagation());
    x.addEventListener("click", () => quitarZona(i));
    d.append(x);
    capa.append(d);
    if (enfocada === String(i)) d.focus();
  });
}

/** Dónde está la zona en el fotograma actual (las que siguen el movimiento se mueven). */
function cajaDeZona(z) {
  return z.seguida ? rev.enSeguidas?.get(z.seguida) : z.caja;
}

/** "a 25 % de la izquierda y 30 % de arriba, 20 % × 15 %" (para lectores de pantalla). */
function posicionZona([x1, y1, x2, y2]) {
  const pct = (v, total) => `${Math.round((v / total) * 100)} %`;
  return t("zonaPosicion", {
    x: pct(x1, rev.datos.ancho),
    y: pct(y1, rev.datos.alto),
    ancho: pct(x2 - x1, rev.datos.ancho),
    alto: pct(y2 - y1, rev.datos.alto),
  });
}

/** Tamaño mínimo de una zona (lo mismo que al dibujarla con el ratón). */
function minimoZona() {
  return Math.max(rev.datos.ancho, rev.datos.alto) * 0.012;
}

/** Pone la zona en una caja nueva, dentro de la imagen. Las que seguían el movimiento se quedan quietas. */
function moverZona(i, [x1, y1, x2, y2], pedir = true) {
  const z = rev.manuales[i];
  const { ancho, alto } = rev.datos;
  const w = Math.min(ancho, Math.max(minimoZona(), x2 - x1));
  const h = Math.min(alto, Math.max(minimoZona(), y2 - y1));
  x1 = Math.min(Math.max(0, x1), ancho - w);
  y1 = Math.min(Math.max(0, y1), alto - h);
  const dejaDeSeguir = !!z.seguida;
  z.caja = [x1, y1, x1 + w, y1 + h];
  z.seguida = null;
  const el = $("revCapa").querySelector(`.rev-caja.manual[data-zona="${i}"]`);
  if (el) {
    situar(el, z.caja);
    el.classList.remove("seguida");
    el.setAttribute("aria-label", `${t("zonaN", { n: i + 1 })}: ${posicionZona(z.caja)}`);
  }
  if (dejaDeSeguir) pintarZonas();
  pintarResumenRevision();
  if (pedir) pedirFotograma();
  return dejaDeSeguir;
}

/** Flechas: mover (con Mayús, más). Alt o Ctrl + flechas: tamaño. Supr: quitar. */
function teclaZona(e, i) {
  const z = rev.manuales[i];
  const caja = z && cajaDeZona(z);
  if (!caja) return;
  if (e.key === "Delete" || e.key === "Backspace") {
    e.preventDefault();
    quitarZona(i, true);
    return;
  }
  const flechas = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  const f = flechas[e.key];
  if (!f) return;
  e.preventDefault();
  e.stopPropagation();
  const paso = Math.max(rev.datos.ancho, rev.datos.alto) * (e.shiftKey ? 0.05 : 0.01);
  const [dx, dy] = [f[0] * paso, f[1] * paso];
  const [x1, y1, x2, y2] = caja;
  const tamano = e.altKey || e.ctrlKey || e.metaKey;
  const dejaDeSeguir = moverZona(i, tamano ? [x1, y1, x2 + dx, y2 + dy] : [x1 + dx, y1 + dy, x2 + dx, y2 + dy]);
  clearTimeout(teclaZona.espera);
  teclaZona.espera = setTimeout(() => {
    const ahora = rev.manuales[i]?.caja;
    if (ahora) anunciar((dejaDeSeguir ? `${t("yaNoSigue")} ` : "") + posicionZona(ahora));
  }, 250);
}

/** Arrastrar una zona ya dibujada la mueve. */
function arrastrarZona(e, i) {
  if (e.button !== 0 || e.target.closest(".rev-quitar")) return;
  e.stopPropagation();
  const caja = cajaDeZona(rev.manuales[i]);
  if (!caja) return;
  const el = e.currentTarget;
  const marco = $("revCapa").getBoundingClientRect();
  const [ox, oy] = [e.clientX, e.clientY];
  el.setPointerCapture(e.pointerId);
  el.classList.add("moviendo");
  const mover = (ev) => {
    const dx = ((ev.clientX - ox) / marco.width) * rev.datos.ancho;
    const dy = ((ev.clientY - oy) / marco.height) * rev.datos.alto;
    // el fotograma se pide al soltar: si llega antes, se rehace la capa y se pierde el arrastre
    moverZona(i, [caja[0] + dx, caja[1] + dy, caja[2] + dx, caja[3] + dy], false);
  };
  const soltar = () => {
    el.classList.remove("moviendo");
    pedirFotograma(true);
    el.removeEventListener("pointermove", mover);
    el.removeEventListener("pointerup", soltar);
    el.removeEventListener("pointercancel", soltar);
  };
  el.addEventListener("pointermove", mover);
  el.addEventListener("pointerup", soltar);
  el.addEventListener("pointercancel", soltar);
}

/** Zona nueva en el centro de la imagen, lista para moverla con el teclado. */
function nuevaZona() {
  if (!rev.datos) return;
  const { ancho, alto } = rev.datos;
  const lado = Math.min(ancho, alto) * 0.25;
  const [x1, y1] = [(ancho - lado) / 2, (alto - lado) / 2];
  rev.manuales.push({ caja: [x1, y1, x1 + lado, y1 + lado], desde: 0, hasta: ultimo(), marcada: rev.f });
  const i = rev.manuales.length - 1;
  pintarZonas();
  pintarResumenRevision();
  pedirFotograma(true);
  pintarCapa();
  $("revCapa").querySelector(`.rev-caja.manual[data-zona="${i}"]`)?.focus();
  anunciar(`${t("zonaAnadida", { n: i + 1 })} ${t("ayudaZonas")}`);
}

/** Quita una zona; con `teclado`, el foco pasa a la siguiente (o al botón de añadir). */
function quitarZona(i, teclado = false) {
  rev.manuales.splice(i, 1);
  pintarZonas();
  pintarResumenRevision();
  pedirFotograma(true);
  if (teclado) {
    pintarCapa();
    const capa = $("revCapa");
    const siguiente =
      capa.querySelector(`.rev-caja.manual[data-zona="${i}"]`) ?? capa.querySelector(`.rev-caja.manual[data-zona="${i - 1}"]`);
    (siguiente ?? $("revNuevaZona")).focus();
    anunciar(t("zonaQuitada"));
  }
}

/** Arrastrar sobre la imagen dibuja una zona nueva para tapar. */
function prepararDibujo() {
  const capa = $("revCapa");
  let inicio = null;
  let marco = null;
  let fantasma = null;
  const punto = (e) => ({
    x: Math.min(1, Math.max(0, (e.clientX - marco.left) / marco.width)) * rev.datos.ancho,
    y: Math.min(1, Math.max(0, (e.clientY - marco.top) / marco.height)) * rev.datos.alto,
  });
  const caja = (a, b) => [Math.min(a.x, b.x), Math.min(a.y, b.y), Math.max(a.x, b.x), Math.max(a.y, b.y)];
  capa.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || !rev.datos) return;
    marco = capa.getBoundingClientRect();
    inicio = punto(e);
    capa.setPointerCapture(e.pointerId);
    fantasma = document.createElement("div");
    fantasma.className = "rev-caja manual dibujando";
    capa.append(fantasma);
    situar(fantasma, caja(inicio, inicio));
  });
  capa.addEventListener("pointermove", (e) => {
    if (inicio) situar(fantasma, caja(inicio, punto(e)));
  });
  const terminar = (e) => {
    if (!inicio) return;
    const c = caja(inicio, punto(e));
    inicio = null;
    fantasma.remove();
    // un clic suelto no es una zona
    const minimo = Math.max(rev.datos.ancho, rev.datos.alto) * 0.012;
    if (c[2] - c[0] < minimo || c[3] - c[1] < minimo) return;
    rev.manuales.push({ caja: c, desde: 0, hasta: ultimo(), marcada: rev.f });
    pintarZonas();
    pintarResumenRevision();
    pedirFotograma(true);
  };
  capa.addEventListener("pointerup", terminar);
  capa.addEventListener("pointercancel", () => {
    inicio = null;
    fantasma?.remove();
  });
}

/** Marcas de una línea de tiempo: tramos [[desde, hasta]] en fotogramas. */
function lineaTiempo(tramos, clase) {
  const d = document.createElement("div");
  d.className = clase;
  const total = Math.max(1, ultimo());
  for (const [a, b] of tramos) {
    const s = document.createElement("span");
    s.style.left = `${(a / total) * 100}%`;
    s.style.width = `${Math.max(0.4, ((b - a + 1) / (total + 1)) * 100)}%`;
    d.append(s);
  }
  const cursor = document.createElement("i");
  cursor.className = "rev-cursor";
  d.append(cursor);
  return d;
}

function pintarCaras() {
  if (!rev.datos) return;
  pintarLista("cara", $("revListaCaras"), $("revTodas"), $("revSinCaras"));
  pintarLista("texto", $("revListaTextos"), $("revTodosTextos"), $("revSinTextos"));
  pintarMarcas();
  pintarTiempo();
}

/** Lista de caras o de textos, cada uno con su interruptor. */
function pintarLista(clase, lista, todas, vacio) {
  lista.replaceChildren();
  const hallados = deClase(clase);
  const grupos = representantes(clase);
  vacio.hidden = hallados.length > 0;
  todas.hidden = grupos.length < 2;
  todas.textContent = hallados.some((h) => rev.visibles.has(h.id)) ? t("taparTodas") : t("destaparTodas");
  const uniendo = rev.uniendo != null && hallazgo(rev.uniendo)?.clase === clase ? rev.uniendo : null;
  for (const c of grupos) {
    const miembros = grupoDe(c.id).map(hallazgo).filter(Boolean);
    const visible = rev.visibles.has(c.id);
    const li = document.createElement("li");
    const eligiendo = uniendo != null && !grupoDe(uniendo).includes(c.id);
    li.className =
      `rev-cara ${clase}` + (visible ? " visible" : "") + (eligiendo ? " eligiendo" : "") +
      (uniendo != null && !eligiendo ? " uniendo" : "");
    const ir = document.createElement("button");
    ir.type = "button";
    ir.className = "rev-mini";
    ir.title = esVideo() ? t("irACara") : nombreDe(c.id);
    ir.setAttribute("aria-label", ir.title);
    if (c.miniatura) {
      const img = document.createElement("img");
      img.src = c.miniatura;
      img.alt = "";
      ir.append(img);
    }
    if (miembros.length > 1) {
      const n = document.createElement("span");
      n.className = "rev-mini-n";
      n.textContent = `×${miembros.length}`;
      ir.append(n);
    }
    ir.addEventListener("click", () => esVideo() && irA(c.primera));
    const texto = document.createElement("div");
    texto.className = "rev-cara-texto";
    const nombre = document.createElement("div");
    nombre.className = "rev-cara-nombre";
    nombre.textContent = nombreDe(c.id);
    texto.append(nombre);
    if (esVideo()) {
      const cuando = document.createElement("div");
      cuando.className = "rev-cara-sub";
      cuando.textContent =
        t("apareceEn", { tiempo: reloj(segundoDe(c.primera)) }) +
        (miembros.length > 1 ? ` · ${t("unidasN", { n: miembros.length })}` : "");
      texto.append(cuando, lineaTiempo(miembros.flatMap((m) => m.tramos), "rev-pista-cara"));
    } else if (miembros.length > 1) {
      const sub = document.createElement("div");
      sub.className = "rev-cara-sub";
      sub.textContent = t("unidasN", { n: miembros.length });
      texto.append(sub);
    }
    // unir con otra (o separar las unidas)
    const acciones = document.createElement("div");
    acciones.className = "rev-cara-acciones";
    if (eligiendo) {
      acciones.append(boton(t("unirAqui"), "primario", () => unir(uniendo, c.id)));
    } else if (uniendo != null) {
      acciones.append(
        boton(t("cancelarUnir"), "fantasma", () => {
          rev.uniendo = null;
          pintarCaras();
        }),
      );
    } else {
      if (grupos.length > 1) {
        const u = boton(t("unir"), "fantasma", () => {
          rev.uniendo = c.id;
          pintarCaras();
          anunciar(t("unirPista"));
        });
        u.title = t("unirT");
        acciones.append(u);
      }
      if (miembros.length > 1) acciones.append(boton(t("separar"), "fantasma", () => separar(c.id)));
    }
    if (acciones.childElementCount) texto.append(acciones);
    const sw = document.createElement("button");
    sw.type = "button";
    sw.className = "rev-interruptor";
    sw.setAttribute("aria-pressed", String(!visible));
    sw.setAttribute(
      "aria-label",
      t("revCaraAria", { nombre: nombre.textContent, estado: visible ? t("aLaVista") : t("tapada") }),
    );
    sw.innerHTML = "<span></span>";
    sw.append(document.createTextNode(visible ? t("aLaVista") : t("tapada")));
    sw.addEventListener("click", () => alternarCara(c.id));
    li.append(ir, texto, sw);
    li.addEventListener("mouseenter", () => resaltar(c.id));
    li.addEventListener("mouseleave", () => resaltar(null));
    lista.append(li);
  }
}

/** Tapar todas las de una clase, o dejarlas todas a la vista. */
function alternarTodas(clase) {
  const hallados = deClase(clase);
  const alguna = hallados.some((h) => rev.visibles.has(h.id));
  for (const h of hallados) alguna ? rev.visibles.delete(h.id) : rev.visibles.add(h.id);
  pintarCaras();
  pintarResumenRevision();
  pedirFotograma(true);
}

/** Lo que se dice, palabra a palabra: cada una se puede tapar o no. */
function pintarTranscripcion() {
  const { palabras } = rev.datos;
  const bloque = $("revBloqueVoz");
  const sonido = !!rev.datos.sonido;
  bloque.hidden = !palabras.length && !esAudio() && !sonido;
  const pista = palabras.length ? t("revVozPista") : esAudio() ? t("revVozVacia") : "";
  $("revVozPista").textContent = pista;
  $("revVozPista").hidden = !pista;
  $("revEscuchar").hidden = !sonido;
  $("revOidoPista").hidden = !sonido;
  $("revOidoPista").textContent = palabras.length ? t("oidoPistaPalabras") : esVideo() ? t("oidoPistaVideo") : "";
  $("revOidoPista").hidden = !sonido || !$("revOidoPista").textContent;
  pintarEscucha();
  $("revSugeridas").hidden = !palabras.length;
  const caja = $("revTranscripcion");
  caja.replaceChildren();
  palabras.forEach((p, i) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "rev-palabra" + (rev.pitar.has(i) ? " pitada" : "");
    b.dataset.i = i;
    b.textContent = p.texto;
    b.title = reloj(p.desde);
    b.setAttribute("aria-pressed", String(rev.pitar.has(i)));
    b.setAttribute(
      "aria-label",
      t("palabraAria", { palabra: p.texto, estado: rev.pitar.has(i) ? t("pitada") : t("sinPitar") }),
    );
    caja.append(b, " ");
  });
  marcarPalabraActual();
}

// ------------------------------------------------------------------ escuchar
/** Segundos de cada trozo que se pide (se encadenan mientras suena). */
const TROZO_OIDO = 12;

/** Dónde empezar a escuchar: la última palabra tocada, el momento del vídeo o el principio. */
function inicioEscucha() {
  const p = rev.datos.palabras[rev.ultimaPalabra];
  if (p) return Math.max(0, p.desde - 0.8);
  if (esVideo()) return segundoDe(rev.f);
  return 0;
}

/** Pide un trozo de audio (data:) al motor. */
function pedirTrozo(desde) {
  return api.escuchar(rev.id, desde, TROZO_OIDO, rev.oido.modo === "queda", planActual());
}

async function empezarEscucha(desde) {
  const o = rev.oido;
  const pedido = ++o.pedido;
  o.sonando = true;
  o.desde = desde;
  o.siguiente = null;
  pintarEscucha();
  let url;
  try {
    url = await pedirTrozo(desde);
  } catch (err) {
    if (pedido === o.pedido) pararEscucha();
    avisar(t("oidoError") + " " + String(err));
    return;
  }
  if (pedido !== o.pedido || !o.sonando) return;
  const audio = $("revAudio");
  audio.src = url;
  try {
    await audio.play();
  } catch (err) {
    if (pedido === o.pedido) pararEscucha();
    avisar(t("oidoError"));
  }
}

function pararEscucha() {
  const o = rev.oido;
  o.pedido++;
  o.sonando = false;
  o.siguiente = null;
  const audio = $("revAudio");
  if (audio) {
    audio.pause();
    audio.removeAttribute("src");
    audio.load();
  }
  document.querySelectorAll(".rev-palabra.suena").forEach((b) => b.classList.remove("suena"));
  pintarEscucha();
}

/** Segundo del archivo que suena ahora. */
const segundoQueSuena = () => rev.oido.desde + ($("revAudio").currentTime || 0);

/** Vuelve a pedir desde donde suena (al cambiar qué se escucha o qué se pita). */
function reiniciarEscucha() {
  if (rev.oido.sonando) empezarEscucha(segundoQueSuena());
}

function pintarEscucha() {
  if (!rev.datos) return;
  const o = rev.oido;
  $("revPlay").classList.toggle("sonando", o.sonando);
  $("revPlay").setAttribute("aria-pressed", String(o.sonando));
  $("revPlayTexto").textContent = o.sonando ? t("parar") : t("escuchar");
  marcarRadio($("revOido"), o.modo);
  const total = rev.datos.duracion || 0;
  const ahora = o.sonando ? segundoQueSuena() : inicioEscucha();
  $("revOidoTiempo").textContent = total ? `${reloj(ahora)} / ${reloj(total)}` : "";
}

/** Mientras suena: resalta la palabra que se oye y encadena el trozo siguiente. */
function alAvanzarAudio() {
  const o = rev.oido;
  if (!o.sonando || !rev.datos) return;
  const s = segundoQueSuena();
  document.querySelectorAll(".rev-palabra").forEach((b) => {
    const p = rev.datos.palabras[b.dataset.i];
    b.classList.toggle("suena", p.desde <= s && s < p.hasta);
  });
  pintarEscucha();
  // el siguiente trozo se pide con antelación para que no haya corte
  const fin = o.desde + TROZO_OIDO;
  if (!o.siguiente && fin < (rev.datos.duracion || 0) && $("revAudio").currentTime > TROZO_OIDO - 4) {
    const pedido = o.pedido;
    o.siguiente = pedirTrozo(fin).then(
      (url) => (pedido === o.pedido ? { desde: fin, url } : null),
      () => null,
    );
  }
}

async function alTerminarTrozo() {
  const o = rev.oido;
  if (!o.sonando) return;
  const sig = o.siguiente && (await o.siguiente);
  if (!o.sonando) return;
  if (!sig) {
    const fin = o.desde + TROZO_OIDO;
    if (fin < (rev.datos?.duracion || 0) - 0.05) return empezarEscucha(fin);
    return pararEscucha();
  }
  o.desde = sig.desde;
  o.siguiente = null;
  const audio = $("revAudio");
  audio.src = sig.url;
  audio.play().catch(() => pararEscucha());
}

/** Resalta la palabra que se dice en el fotograma actual del vídeo. */
function marcarPalabraActual() {
  if (!esVideo()) return;
  const s = segundoDe(rev.f);
  document.querySelectorAll(".rev-palabra").forEach((b) => {
    const p = rev.datos.palabras[b.dataset.i];
    b.classList.toggle("actual", p.desde <= s && s < p.hasta);
  });
}

function resaltar(id) {
  rev.resaltada = id;
  pintarCapa();
}

/** Marcas de todas las caras sobre la barra del vídeo. */
function pintarMarcas() {
  if (!esVideo()) return;
  const marcas = $("revMarcas");
  marcas.replaceChildren();
  const tramos = rev.datos.hallazgos.flatMap((c) => (rev.visibles.has(c.id) ? [] : c.tramos));
  for (const z of rev.manuales) tramos.push([z.desde, z.hasta]);
  marcas.append(...lineaTiempo(tramos, "x").childNodes);
  // las palabras tapadas, en otro color, en la parte de abajo
  const fps = rev.datos.fps || 1;
  const voz = [...rev.pitar].map((i) => rev.datos.palabras[i]).map((p) => [p.desde * fps, p.hasta * fps]);
  for (const s of lineaTiempo(voz, "x").querySelectorAll("span")) {
    s.className = "voz";
    marcas.append(s);
  }
}

function pintarZonas() {
  const lista = $("revListaZonas");
  lista.replaceChildren();
  $("revSinZonas").hidden = rev.manuales.length > 0;
  rev.manuales.forEach((z, i) => {
    const li = document.createElement("li");
    li.className = "rev-zona";
    const cab = document.createElement("div");
    cab.className = "rev-zona-cab";
    const nombre = document.createElement("span");
    nombre.className = "rev-cara-nombre";
    nombre.textContent = t("zonaN", { n: i + 1 });
    const quitar = boton(t("quitar"), "fantasma peligro", () => quitarZona(i));
    cab.append(nombre, quitar);
    li.append(cab);
    if (esVideo()) {
      const cuando = document.createElement("div");
      cuando.className = "rev-cara-sub";
      const tramo =
        z.desde === 0 && z.hasta === ultimo()
          ? t("todoElVideo")
          : t("desdeHasta", { desde: reloj(segundoDe(z.desde)), hasta: reloj(segundoDe(z.hasta + 1)) });
      cuando.textContent =
        z.siguiendo != null
          ? t("siguiendo", { pct: `${Math.round(z.siguiendo * 100)} %` })
          : z.seguida
            ? `${t("sigueMovimiento")} · ${tramo}`
            : tramo;
      const acciones = document.createElement("div");
      acciones.className = "rev-zona-acciones";
      // seguir el movimiento (o volver a dejarla quieta)
      const mover = document.createElement("div");
      mover.className = "rev-zona-acciones";
      if (z.siguiendo != null) {
        const b = boton(t("siguiendoCorto"), "", () => {});
        b.disabled = true;
        mover.append(b);
      } else if (z.seguida) {
        mover.append(
          boton(t("dejarQuieta"), "fantasma", () => {
            z.seguida = null;
            pintarZonas();
            pintarResumenRevision();
            pedirFotograma(true);
          }),
        );
      } else {
        const b = boton(t("seguirMovimiento"), "", () => seguirZona(z));
        b.title = t("seguirMovimientoT");
        mover.append(b);
      }

      const cambiar = (campo) => () => {
        z[campo] = rev.f;
        if (z.desde > z.hasta) [z.desde, z.hasta] = campo === "desde" ? [z.desde, ultimo()] : [0, z.hasta];
        pintarZonas();
        cambioRevision();
        pedirFotograma(true);
      };
      acciones.append(
        boton(t("empiezaAqui"), "", cambiar("desde")),
        boton(t("terminaAqui"), "", cambiar("hasta")),
      );
      li.append(cuando, lineaTiempo([[z.desde, z.hasta]], "rev-pista-cara manual"), acciones, mover);
    }
    lista.append(li);
  });
  pintarMarcas();
  pintarTiempo();
}

/** Sigue el movimiento de una zona dibujada (lo hace el motor; tarda un poco). */
async function seguirZona(z) {
  const id = rev.id;
  z.siguiendo = 0;
  pintarZonas();
  anunciar(t("siguiendo", { pct: "0 %" }));
  try {
    const r = await api.seguirZona(id, z.caja, z.marcada ?? rev.f);
    Object.assign(z, { seguida: r.seguida, desde: r.desde, hasta: r.hasta });
    anunciar(t("seguidaLista"));
  } catch (err) {
    avisar(String(err));
  }
  delete z.siguiendo;
  if (rev.id !== id) return;
  pintarZonas();
  pintarResumenRevision();
  pedirFotograma(true);
}

function pintarResumenRevision() {
  if (!rev.datos) return;
  const partes = [];
  let tapado = 0;
  for (const [clase, clave] of [["cara", "resumen"], ["texto", "resumenTextos"]]) {
    const hallados = representantes(clase);
    const n = hallados.filter((h) => !rev.visibles.has(h.id)).length;
    if (hallados.length) partes.push(t(clave, { n, total: hallados.length }));
    tapado += n;
  }
  const z = rev.manuales.length;
  if (z) partes.push(z === 1 ? t("resumenZona") : t("resumenZonas", { n: z }));
  const w = rev.pitar.size;
  const silencio = rev.datos.pitido === "silencio";
  if (w)
    partes.push(
      w === 1
        ? t(silencio ? "resumenSilencio1" : "resumenPalabra")
        : t(silencio ? "resumenSilencio" : "resumenPalabras", { n: w }),
    );
  const quitado = listaQuitado(rev.datos.quitado);
  $("revResumen").textContent =
    (tapado + z + w === 0 ? t("resumenNada") : partes.join(" · ")) +
    (quitado ? ` · ${t("seQuitaran", { lista: quitado })}` : "");
  const quedan = pendientesDeRevision().length;
  $("revGuardar").textContent = quedan ? t("guardarSeguir", { n: quedan }) : t("guardar");
  cambioRevision();
}

function pintarRevisionCompleta() {
  marcarRadio($("revEfecto"), rev.efecto);
  pintarVista();
  pintarCaras();
  pintarZonas();
  pintarTranscripcion();
  pintarCapa();
  pintarResumenRevision();
}

function prepararRevision() {
  grupoRadio($("revVer"), (b) => {
    rev.ver = b.dataset.valor;
    pintarVista();
    b.focus();
  });
  grupoRadio($("revEfecto"), (b) => {
    rev.efecto = b.dataset.valor;
    marcarRadio($("revEfecto"), rev.efecto);
    cambioRevision();
    pedirFotograma(true);
    b.focus();
  });
  $("revComparar").addEventListener("input", pintarVista);
  $("revFotograma").addEventListener("input", (e) => irA(Number(e.target.value)));
  $("revAtras").addEventListener("click", () => irA(rev.f - 1));
  $("revAdelante").addEventListener("click", () => irA(rev.f + 1));
  $("revCerrar").addEventListener("click", () => {
    rev.autoAbrir = false;
    cerrarRevision();
  });
  $("revDescartar").addEventListener("click", () => {
    const id = rev.id;
    seguirOCerrar();
    api.cancelar(id);
  });
  $("revGuardar").addEventListener("click", guardarRevisionActual);
  $("revTodas").addEventListener("click", () => alternarTodas("cara"));
  api.alSeguir((p) => {
    if (p.id !== rev.id) return;
    const z = rev.manuales.find((m) => m.siguiendo != null);
    if (!z) return;
    z.siguiendo = p.avance;
    pintarZonas();
  });
  $("revTodosTextos").addEventListener("click", () => alternarTodas("texto"));
  $("revTranscripcion").addEventListener("click", (e) => {
    const b = e.target.closest(".rev-palabra");
    if (!b) return;
    const i = Number(b.dataset.i);
    rev.ultimaPalabra = i;
    rev.pitar.has(i) ? rev.pitar.delete(i) : rev.pitar.add(i);
    b.classList.toggle("pitada", rev.pitar.has(i));
    b.setAttribute("aria-pressed", String(rev.pitar.has(i)));
    const p = rev.datos.palabras[i];
    b.setAttribute("aria-label", t("palabraAria", { palabra: p.texto, estado: rev.pitar.has(i) ? t("pitada") : t("sinPitar") }));
    pintarMarcas();
    pintarTiempo();
    pintarResumenRevision();
    // lo que suena "como quedará" tiene que reflejar el cambio
    if (rev.oido.sonando && rev.oido.modo === "queda") reiniciarEscucha();
    else pintarEscucha();
  });
  $("revSugeridas").addEventListener("click", () => {
    rev.pitar = new Set(rev.datos.palabras.flatMap((p, i) => (p.sugerida ? [i] : [])));
    pintarTranscripcion();
    pintarMarcas();
    pintarTiempo();
    pintarResumenRevision();
    if (rev.oido.modo === "queda") reiniciarEscucha();
  });
  $("revPlay").addEventListener("click", () => {
    if (rev.oido.sonando) pararEscucha();
    else empezarEscucha(inicioEscucha());
  });
  grupoRadio($("revOido"), (b) => {
    rev.oido.modo = b.dataset.valor;
    marcarRadio($("revOido"), rev.oido.modo);
    b.focus();
    reiniciarEscucha();
  });
  $("revAudio").addEventListener("timeupdate", alAvanzarAudio);
  $("revAudio").addEventListener("ended", alTerminarTrozo);
  // en las líneas de tiempo de cada cara, pulsar lleva a ese momento
  $("revListaCaras").addEventListener("click", (e) => {
    const linea = e.target.closest(".rev-pista-cara");
    if (!linea) return;
    const r = linea.getBoundingClientRect();
    irA(((e.clientX - r.left) / r.width) * ultimo());
  });
  document.addEventListener("keydown", (e) => {
    if (!rev.id) return;
    if (e.key === "Escape") {
      e.preventDefault();
      rev.autoAbrir = false;
      cerrarRevision();
      return;
    }
    const enCampo = e.target.matches("input, select, textarea, [role=radio], .rev-caja.manual");
    if (esVideo() && !enCampo && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      e.preventDefault();
      const paso = e.shiftKey ? Math.max(1, Math.round(rev.datos.fps)) : 1;
      irA(rev.f + (e.key === "ArrowRight" ? paso : -paso));
    }
    // el foco no sale de la ventana de revisión
    if (e.key === "Tab") {
      const enfocables = [...$("revision").querySelectorAll("button, input, [tabindex='0']")].filter(
        (el) => !el.hidden && el.offsetParent !== null && el.tabIndex >= 0,
      );
      const [primero, final] = [enfocables[0], enfocables[enfocables.length - 1]];
      if (e.shiftKey && document.activeElement === primero) {
        e.preventDefault();
        final.focus();
      } else if (!e.shiftKey && document.activeElement === final) {
        e.preventDefault();
        primero.focus();
      }
    }
  });
  new ResizeObserver(encajar).observe($("revEscenario"));
  prepararDibujo();
  $("revNuevaZona").addEventListener("click", nuevaZona);
}

// ------------------------------------------------------------------ inicio
async function iniciar() {
  ajustes = await api.leerAjustes();
  aplicarAspecto();
  if (!ajustes.idioma) {
    const elegido = await preguntarIdioma();
    ajustes = await api.guardarAjustes({ idioma: elegido });
  }
  aplicarIdioma(ajustes.idioma);
  prepararSelectorIdioma();
  prepararSegmentos();
  pintarAjustes();
  $("version").textContent = "v" + (await api.version());

  const zona = $("zona");
  zona.addEventListener("click", (e) => {
    if (!e.target.closest("button")) api.elegirArchivos();
  });
  zona.addEventListener("keydown", (e) => {
    if (e.target === zona && (e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      api.elegirArchivos();
    }
  });
  $("btnArchivos").addEventListener("click", () => api.elegirArchivos());
  $("btnCarpeta").addEventListener("click", () => api.elegirCarpetaEntrada());
  $("btnSalida").addEventListener("click", async () => {
    ajustes = await api.elegirCarpetaSalida();
    pintarAjustes();
  });
  $("btnSalidaOriginal").addEventListener("click", async () => {
    ajustes = await api.guardarAjustes({ carpetaSalida: null });
    pintarAjustes();
  });
  $("btnCancelarTodo").addEventListener("click", () => api.cancelar());
  $("btnGuardarTodo").addEventListener("click", () => {
    for (const e of items.values()) if (e.fase === "revision") guardarSinCambios(e);
  });
  prepararRevision();
  prepararAccesibilidad();
  prepararInforme();
  await api.alDescargar((p) => {
    modelo.avance = p.avance;
    if (modelo.estado === "descargando") pintarModelo();
  });
  comprobarModelo();
  pintarGpu();
  prepararActualizaciones();
  // "Más opciones" se queda abierto o cerrado como se dejó
  const mas = document.querySelector(".mas-ajustes");
  try {
    mas.open = localStorage.getItem("ombra.masOpciones") === "1";
  } catch {}
  mas.addEventListener("toggle", () => {
    try {
      localStorage.setItem("ombra.masOpciones", mas.open ? "1" : "0");
    } catch {}
  });
  $("btnLimpiar").addEventListener("click", () => {
    for (const [id, e] of items)
      if (TERMINADO.includes(e.fase)) {
        e.li.remove();
        items.delete(id);
      }
    pintarResumen();
  });

  // arrastrar y soltar: Tauri da las rutas reales de los archivos
  await api.alArrastrar(async (p) => {
    if (p.type === "enter" || p.type === "over") document.body.classList.add("arrastrando");
    else document.body.classList.remove("arrastrando");
    if (p.type === "drop" && p.paths?.length) {
      const n = await api.anadir(p.paths);
      if (n === 0) avisar(t("noCompatibles"));
    }
  });

  await api.alAnadir((lista) => {
    lista.forEach(crearItem);
    if (lista.length) rev.autoAbrir = true;
  });
  await api.alProgreso((p) => {
    const e = items.get(p.id);
    if (!e) return;
    const activa = (f) => ["analizando", "transcribiendo", "voz", "guardando"].includes(f);
    if (activa(p.fase) && !activa(e.fase)) {
      // empieza (o sigue tras la revisión): de aquí sale el tiempo restante
      e.inicio = performance.now();
      e.p0 = pesoFase({ ...e, fase: p.fase, avance: p.avance });
    }
    if (p.fase !== e.fase) {
      if (p.fase === "listo") anunciar(t("anListo", { nombre: e.datos.nombre }));
      else if (p.fase === "error") anunciar(t("anError", { nombre: e.datos.nombre }));
      else if (p.fase === "revision") anunciar(t("anRevision", { nombre: e.datos.nombre }));
    }
    e.fase = p.fase;
    e.avance = p.avance;
    if (p.caras != null) e.caras = p.caras;
    if (p.palabras != null) e.palabras = p.palabras;
    if (p.quitado) e.quitado = p.quitado;
    if (p.codificador) e.codificador = p.codificador;
    if (p.salida) e.salida = p.salida;
    if (p.mensaje) e.mensaje = p.mensaje;
    if (p.informe) e.informe = p.informe;
    pintarItem(e);
    if (p.fase === "revision" && rev.autoAbrir && !rev.id && !rev.abriendo) abrirRevision(p.id);
    if (rev.datos) pintarResumenRevision();
    if (p.fase === "cancelado" && rev.id === p.id) cerrarRevision();
  });
  pintarResumen();
  // lo que quedó pendiente la última vez
  const recuperados = await api.restaurar().catch(() => 0);
  if (recuperados) informar(recuperados === 1 ? t("recuperado1") : t("recuperadosN", { n: recuperados }));
  // archivos con los que se abrió el programa ("Abrir con…")
  await api.archivosIniciales();
}

iniciar().catch((e) => avisar(t("errorIniciar") + " " + e));
