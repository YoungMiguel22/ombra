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
  mostrar: (ruta) => invoke("mostrar", { ruta }),
  abrir: (ruta) => invoke("abrir", { ruta }),
  version: () => invoke("version"),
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

/** id -> { datos, fase, avance, caras, salida, mensaje, voz, li } */
const items = new Map();
let ajustes;

// ------------------------------------------------------------------ ajustes
function pintarAjustes() {
  document.querySelectorAll(".segmentos").forEach((grupo) => {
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

function prepararSegmentos() {
  document.querySelectorAll(".segmentos").forEach((grupo) => {
    const clave = grupo.dataset.clave;
    const botones = [...grupo.querySelectorAll("button")];
    const elegir = async (b) => {
      ajustes = await api.guardarAjustes({ [clave]: b.dataset.valor });
      pintarAjustes();
      b.focus();
    };
    botones.forEach((b, i) => {
      b.addEventListener("click", () => elegir(b));
      // flechas para moverse dentro del grupo (como un grupo de radio)
      b.addEventListener("keydown", (e) => {
        const d = ["ArrowRight", "ArrowDown"].includes(e.key) ? 1 : ["ArrowLeft", "ArrowUp"].includes(e.key) ? -1 : 0;
        if (!d) return;
        e.preventDefault();
        elegir(botones[(i + d + botones.length) % botones.length]);
      });
    });
  });
}

// ------------------------------------------------------------------ lista
function textoEstado(e) {
  const pct = `${Math.round(e.avance * 100)} %`;
  const caras = e.caras != null ? ` · ${e.caras} ${e.caras === 1 ? t("cara") : t("caras_n")}` : "";
  switch (e.fase) {
    case "espera":
      return t("enCola");
    case "analizando":
      return t(e.datos.tipo === "video" ? "buscandoSeguir" : "buscando", { pct }) + caras;
    case "voz":
      return t("cambiandoVoz", { pct });
    case "guardando":
      return (e.datos.tipo === "video" ? t("tapandoGuardando", { pct }) : t("guardando")) + caras;
    case "listo": {
      const partes = [];
      if (e.datos.tipo !== "audio")
        partes.push(e.caras ? `${e.caras} ${e.caras === 1 ? t("caraTapada") : t("carasTapadas")}` : t("sinCaras"));
      if (e.datos.tipo !== "imagen" && e.voz !== "ninguna") partes.push(t("vozCambiada"));
      return [t("listo"), ...partes].join(" · ");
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

/** Avance total del archivo (en un vídeo las fases pesan distinto). */
function pesoFase(e) {
  if (e.fase === "listo") return 1;
  if (e.datos.tipo === "video") {
    const [a, v] = e.voz !== "ninguna" ? [0.55, 0.1] : [0.6, 0];
    if (e.fase === "analizando") return e.avance * a;
    if (e.fase === "voz") return a + e.avance * v;
    if (e.fase === "guardando") return a + v + e.avance * (1 - a - v);
  }
  return e.avance;
}

function pintarItem(e) {
  e.li.className = "item " + e.fase;
  e.li.querySelector(".item-estado").textContent = textoEstado(e);
  e.li.querySelector(".barra > div").style.width = `${pesoFase(e) * 100}%`;
  const acc = e.li.querySelector(".item-acciones");
  acc.replaceChildren();
  if (e.fase === "listo" && e.salida) {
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
  $("vacio").hidden = todos.length > 0;
  $("zona").classList.toggle("compacta", todos.length > 0);
  $("contador").textContent = todos.length ? t("listos", { hechos, total: todos.length }) : "";
  $("btnCancelarTodo").hidden = activos === 0;
  $("btnLimpiar").hidden = todos.length === activos;
  document.title = activos ? `Ombra · ${t("enProceso", { n: activos })}` : "Ombra";
}

function avisar(t) {
  const li = document.createElement("li");
  li.className = "item error";
  li.innerHTML = '<div class="item-icono"></div><div class="item-texto"><div class="item-estado"></div></div><div></div>';
  li.querySelector(".item-estado").textContent = t;
  $("lista").prepend(li);
  setTimeout(() => li.remove(), 5000);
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
}

// ------------------------------------------------------------------ inicio
async function iniciar() {
  ajustes = await api.leerAjustes();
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

  await api.alAnadir((lista) => lista.forEach(crearItem));
  await api.alProgreso((p) => {
    const e = items.get(p.id);
    if (!e) return;
    e.fase = p.fase;
    e.avance = p.avance;
    if (p.caras != null) e.caras = p.caras;
    if (p.salida) e.salida = p.salida;
    if (p.mensaje) e.mensaje = p.mensaje;
    pintarItem(e);
  });
  pintarResumen();
  // archivos con los que se abrió el programa ("Abrir con…")
  await api.archivosIniciales();
}

iniciar().catch((e) => avisar(t("errorIniciar") + " " + e));
