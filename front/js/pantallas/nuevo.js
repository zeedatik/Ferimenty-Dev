// Dialogo "Nuevo proyecto": carga los catalogos y envia TODOS los campos al crear.
import * as api from "../nucleo/api.js";
import { $, h, reemplazar, aviso, boton, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { FORMATOS, resolucionValida } from "../nucleo/formatos.js";
import { resumenDensidad, densidadApi } from "../nucleo/densidad.js";
import { iniciarPanelVoz, detenerAudioPanel } from "./voz-panel.js";

const dlg = $("#dlg-nuevo");
const form = $("#form-nuevo");
let catalogosCargados = false;

function casilla(nombre, valor, texto, descripcion) {
  return h("label", { class: "choice" },
    h("input", { type: "checkbox", name: nombre, value: valor }),
    h("span", null, h("span", { class: "choice__label" }, texto), descripcion ? h("span", { class: "choice__help" }, descripcion) : null));
}
const legible = (slug) => slug.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());

async function cargarCatalogos() {
  if (catalogosCargados) return;
  const [estilos, tonos, restr] = await Promise.all([api.presetsEstilo(), api.tonosGuion(), api.restriccionesGuion()]);
  reemplazar($("#f-estilo"), ...estilos.presets.map((p) => h("option", { value: p.id }, p.nombre)));
  prepararMuestra();
  // El panel pinta el selector (con la calidad de cada voz), la descarga del modelo y la réplica.
  await iniciarPanelVoz(() => { detenerMuestra(); etiquetarMuestra(false); });
  reemplazar($("#f-tonos"), ...Object.entries(tonos.tonos).map(([k, d]) => casilla("tono", k, legible(k), d)));
  reemplazar($("#f-restricciones"), ...Object.entries(restr.restricciones).map(([k, d]) => casilla("restriccion", k, legible(k), d)));
  catalogosCargados = true;
}

// ---- selector de voz: muestra y réplica con consentimiento ----
let audioMuestra = null;
let etiquetarMuestra = () => {};
const detenerMuestra = () => { detenerAudioPanel(); if (audioMuestra) { audioMuestra.pause(); audioMuestra = null; } };

function prepararMuestra() {
  const select = $("#f-voz");
  const play = boton("Escuchar", { clase: "button--quiet" });
  const etiquetar = (activo) => {
    play.querySelector("span").textContent = activo ? "Detener" : "Escuchar";
    play.setAttribute("aria-label", `${activo ? "Detener" : "Escuchar"} la muestra de la voz ${select.selectedOptions[0]?.textContent || ""}`);
  };
  etiquetarMuestra = etiquetar;
  etiquetar(false);
  play.addEventListener("click", () => {
    if (audioMuestra) { detenerMuestra(); etiquetar(false); return; }
    const audio = new Audio(api.vozPreviewUrl(select.value));
    audioMuestra = audio;
    play.disabled = true;
    play.querySelector("span").textContent = "Preparando...";
    const fin = () => { if (audioMuestra === audio) audioMuestra = null; play.disabled = false; etiquetar(false); };
    audio.addEventListener("playing", () => { play.disabled = false; etiquetar(true); });
    audio.addEventListener("ended", fin);
    audio.addEventListener("error", () => { fin(); anunciar("No se pudo reproducir la muestra de esta voz."); reemplazar($("#nuevo-errores"), aviso("error", "No se pudo generar la muestra de esta voz. Elige otra o inténtalo de nuevo.")); });
    audio.play().catch(() => {});
  });
  select.addEventListener("change", () => { detenerMuestra(); etiquetar(false); });
  reemplazar($("#f-voz-play-slot"), play);
}

// Política del esfuerzo (espejo de EffortPolicy): rondas y umbral que se ofrecen al elegirlo.
const POLITICA = { low: { rondas: 2, umbral: 7 }, medium: { rondas: 3, umbral: 7.5 }, high: { rondas: 4, umbral: 8 } };
const DISPONIBLE_SIEMPRE = ["low"];

function aplicarEsfuerzo() {
  const politica = POLITICA[$("#f-esfuerzo").value] || POLITICA.low;
  $("#f-iter").value = politica.rondas;
  $("#f-umbral").value = politica.umbral;
}

/** Desactiva los esfuerzos que el perfil no puede ejecutar y explica el motivo. */
async function cargarEsfuerzos() {
  let disponibles = DISPONIBLE_SIEMPRE;
  try {
    const salud = await api.salud();
    if (Array.isArray(salud.esfuerzos_disponibles) && salud.esfuerzos_disponibles.length) disponibles = salud.esfuerzos_disponibles;
  } catch (e) { /* sin salud, solo se ofrece el rápido */ }
  for (const opcion of $("#f-esfuerzo").options) {
    const libre = disponibles.includes(opcion.value);
    opcion.disabled = !libre;
    opcion.dataset.motivo = libre ? "" : "Requiere un modelo de razonamiento en este equipo";
    opcion.textContent = opcion.textContent.replace(/ \(no disponible[^)]*\)$/, "") + (libre ? "" : " (no disponible: requiere un modelo de razonamiento)");
  }
  if (!disponibles.includes($("#f-esfuerzo").value)) { $("#f-esfuerzo").value = "low"; aplicarEsfuerzo(); }
}

const num = (sel) => Number($(sel).value);
const marcados = (nombre) => Array.from(form.querySelectorAll(`input[name=${nombre}]:checked`)).map((i) => i.value);

const formatoExacto = () => form.querySelector('input[name=modo-formato]:checked').value === "exacto";

function predeterminarResolucion() {
  const formato = FORMATOS[$("#f-aspecto").value];
  $("#f-ancho").value = formato.ancho;
  $("#f-alto").value = formato.alto;
}

/** Valida en cliente (ayuda); el servidor manda. Devuelve lista de {campo, mensaje}. */
function validar() {
  const errs = [];
  if (!$("#f-nombre").value.trim()) errs.push({ campo: "#f-nombre", mensaje: "Escribe un nombre para el proyecto." });
  const idea = $("#f-prompt").value.trim();
  if (!idea) errs.push({ campo: "#f-prompt", mensaje: "Cuenta de qué trata el video." });
  const dur = num("#f-min") * 60 + num("#f-seg");
  if (!(dur >= 30 && dur <= 600)) errs.push({ campo: "#f-min", mensaje: "La duración debe estar entre 30 s y 10 min." });
  const modo = modoDensidad();
  const n = num("#f-nodos"); if (modo === "cantidad" && !(Number.isInteger(n) && n >= 3 && n <= 200)) errs.push({ campo: "#f-nodos", mensaje: "Las imágenes exactas van de 3 a 200." });
  const r = segundosRitmo(); if (modo === "ritmo" && !(r >= 1.5 && r <= 30)) errs.push({ campo: "#f-ritmo-otro", mensaje: "El ritmo va de 1,5 a 30 segundos por imagen." });
  const u = num("#f-umbral"); if (!(u >= 5 && u <= 10)) errs.push({ campo: "#f-umbral", mensaje: "El umbral va de 5 a 10." });
  const it = num("#f-iter"); if (!(it >= 1 && it <= 15)) errs.push({ campo: "#f-iter", mensaje: "Las reescrituras van de 1 a 15." });
  const pt = num("#f-partes"); if (!(pt >= 1 && pt <= 10)) errs.push({ campo: "#f-partes", mensaje: "Las partes van de 1 a 10." });
  if (formatoExacto() && !resolucionValida($("#f-aspecto").value, num("#f-ancho"), num("#f-alto"))) {
    errs.push({ campo: "#f-ancho", mensaje: "Usa dimensiones pares de 256 a 3840 px y mantén la proporción elegida." });
  }
  return errs;
}

function pintarErrores(errs) {
  const cont = $("#nuevo-errores");
  form.querySelectorAll("[aria-invalid]").forEach((e) => e.removeAttribute("aria-invalid"));
  if (!errs.length) return reemplazar(cont);
  errs.forEach((e) => $(e.campo)?.setAttribute("aria-invalid", "true"));
  reemplazar(cont, h("div", { class: "notice notice--error", role: "alert" },
    h("div", null, h("p", { class: "notice__title" }, "Revisa estos campos"),
      h("ul", null, errs.map((e) => h("li", null, h("a", { href: e.campo, onclick: (ev) => { ev.preventDefault(); $(e.campo).focus(); } }, e.mensaje)))))));
  cont.focus();
}

const AYUDA_MOTOR = {
  static_png: "Imagen estática: cada escena es una imagen y el video aplica zoom y desplazamiento suaves. Es el modo más rápido.",
  animated_html: "Animado: cada escena se anima con entrada de los elementos, énfasis del personaje principal y cámara, calculados de la misma escena. Tarda cerca del doble en generar el video, usa algunas decenas de MB de disco temporal por escena y requiere Chromium (o Chrome, Edge o Brave) y FFmpeg, igual que el modo estático. Las escenas con segundo plano y las de más de 30 s usan la imagen estática.",
};

function aplicarMotor() {
  $("#f-motor-ayuda").textContent = AYUDA_MOTOR[$("#f-motor").value] ?? "";
}

const modoDensidad = () => form.querySelector("input[name=densidad]:checked").value;
const segundosRitmo = () => ($("#f-ritmo").value === "otro" ? num("#f-ritmo-otro") : num("#f-ritmo"));
const duracionForm = () => num("#f-min") * 60 + num("#f-seg");

/** Muestra el campo del modo elegido y el resultado esperado («≈ 12 imágenes, 1 cada 5 s») con sus avisos. */
function aplicarDensidad() {
  const modo = modoDensidad();
  $("#f-dens-cantidad").hidden = modo !== "cantidad";
  $("#f-dens-ritmo").hidden = modo !== "ritmo";
  $("#f-dens-auto").hidden = modo !== "automatico";
  $("#f-ritmo-otro").hidden = $("#f-ritmo").value !== "otro";
  const r = resumenDensidad({ modo, nodos: num("#f-nodos"), segundos: segundosRitmo() }, duracionForm());
  reemplazar($("#f-dens-resultado"), r.texto, ...r.avisos.map((a) => h("span", { class: "field__warn", role: "status" }, " Aviso: " + a)));
}

const modoIa = () => form.querySelector("input[name=modo-ia]:checked").value;
const LIMITE_REFERENCIAS = 4;
const LIMITE_BYTES = 5 * 1024 * 1024;
const TIPOS_REFERENCIA = ["image/png", "image/jpeg", "image/webp"];
/** Archivos elegidos como referencia: se suben al crear el proyecto, cuando ya existe su carpeta. */
let referencias = [];

function pintarReferencias() {
  const lista = $("#f-estilo-lista");
  reemplazar(lista, ...referencias.map((archivo, i) => {
    const miniatura = h("img", { src: URL.createObjectURL(archivo), alt: "" });
    miniatura.addEventListener("load", () => URL.revokeObjectURL(miniatura.src), { once: true });
    return h("li", null, miniatura, h("span", null, `${archivo.name} · ${(archivo.size / 1048576).toFixed(1)} MB`),
      boton("Quitar", { clase: "button--quiet", onclick: () => { referencias.splice(i, 1); pintarReferencias(); } }));
  }));
}

function elegirReferencias(archivos) {
  const rechazados = [];
  for (const archivo of archivos) {
    if (referencias.length >= LIMITE_REFERENCIAS) { rechazados.push(`${archivo.name}: ya hay ${LIMITE_REFERENCIAS} imágenes`); continue; }
    if (!TIPOS_REFERENCIA.includes(archivo.type)) { rechazados.push(`${archivo.name}: usa PNG, JPEG o WebP`); continue; }
    if (archivo.size > LIMITE_BYTES) { rechazados.push(`${archivo.name}: pesa más de 5 MB`); continue; }
    if (referencias.some((r) => r.name === archivo.name && r.size === archivo.size)) continue;
    referencias.push(archivo);
  }
  pintarReferencias();
  if (rechazados.length) anunciar("No se añadieron: " + rechazados.join("; "));
  return rechazados;
}

/** El bloque de estilo propio solo existe cuando una IA de pago ilustra (modos optimizado y detallado). */
function aplicarModoIa() {
  $("#f-estilo-propio").hidden = modoIa() === "hibrido";
}

const rutaIa = () => form.querySelector("input[name=ia-ruta]:checked").value;
const proveedorIa = () => ($("#f-ia-proveedor").value === "otra" ? $("#f-ia-otra").value.trim() : $("#f-ia-proveedor").value);

/** Qué falta para que la IA de pago pueda empezar; vacío si todo está elegido y autorizado. */
export function faltaIa({ modo, proveedor, ruta, consentimiento, terminos }) {
  if (modo === "hibrido") return "";
  if (!proveedor) return "Elige qué IA de pago usarás.";
  if (!consentimiento) return "Autoriza que esa IA reciba el texto del proyecto, o cambia al modo híbrido.";
  if (ruta === "cli" && !terminos) return "Confirma que los términos de tu suscripción permiten la línea de comandos.";
  return "";
}

function faltaIaForm() {
  return faltaIa({ modo: modoIa(), proveedor: proveedorIa(), ruta: rutaIa(),
    consentimiento: $("#f-ia-consentimiento").checked, terminos: $("#f-ia-terminos").checked });
}

function ajustesIa() {
  const modo = modoIa();
  if (modo === "hibrido") return {};
  const descripcion = $("#f-estilo-texto").value.trim();
  const ruta = rutaIa();
  return { ia: {
    mode: modo, route: ruta, provider: proveedorIa(),
    third_party_consent: $("#f-ia-consentimiento").checked,
    ...(ruta === "cli" ? { cli_terms_acknowledged: $("#f-ia-terminos").checked } : {}),
    ...(descripcion ? { style: { description: descripcion } } : {}),
  } };
}

function aplicarIaPago() {
  $("#f-ia-otra").hidden = $("#f-ia-proveedor").value !== "otra";
  $("#f-ia-terminos-fila").hidden = rutaIa() !== "cli";
  const aviso = $("#f-ia-error");
  aviso.hidden = true;
  aviso.textContent = "";
}

function cuerpo() {
  return {
    nombre: $("#f-nombre").value.trim(),
    prompt_inicial: $("#f-prompt").value.trim(),
    duracion_objetivo_seg: num("#f-min") * 60 + num("#f-seg"),
    ajustes: {
      estilo: {
        preset: $("#f-estilo").value,
        aspecto: formatoExacto() ? $("#f-aspecto").value : "9:16",
        acento: null,
        ...(formatoExacto() ? { resolucion: { ancho: num("#f-ancho"), alto: num("#f-alto") } } : {}),
      },
      ...densidadApi({ modo: modoDensidad(), nodos: num("#f-nodos"), segundos: segundosRitmo() }, duracionForm()),
      umbral_aprobacion_guion: num("#f-umbral"),
      max_iteraciones_guion: num("#f-iter"),
      esfuerzo: $("#f-esfuerzo").value,
      profundidad_historia: $("#f-profundidad").value,
      modo_guion: $("#f-esfuerzo").value === "low" ? "fast" : "thinking",
      scene_authoring: $("#f-autoria-escenas").value,
      render_engine: $("#f-motor").value,
      tonos_guion: marcados("tono"),
      restricciones_guion_catalogo: marcados("restriccion"),
      restricciones_guion: $("#f-restr-libre").value.trim(),
      incluir_subtitulos: $("#f-subs").checked,
      partes_video: num("#f-partes"),
      voz: { builtin: $("#f-voz").value },
      modo_voz: form.querySelector("input[name=modo-voz]:checked").value,
      ...ajustesIa(),
      idioma: "es",
      modo_imagen: "spec",
    },
  };
}

export function iniciarNuevo() {
  reemplazar($("#f-aspecto"), ...Object.entries(FORMATOS).map(([aspecto, formato]) => h("option", { value: aspecto }, formato.nombre)));
  predeterminarResolucion();
  $("#f-aspecto").addEventListener("change", predeterminarResolucion);
  $("#f-esfuerzo").addEventListener("change", aplicarEsfuerzo);
  aplicarEsfuerzo();
  form.querySelectorAll("input[name=densidad]").forEach((i) => i.addEventListener("change", aplicarDensidad));
  ["#f-nodos", "#f-ritmo", "#f-ritmo-otro", "#f-min", "#f-seg"].forEach((sel) => $(sel).addEventListener("input", aplicarDensidad));
  aplicarDensidad();
  form.querySelectorAll("input[name=modo-ia]").forEach((i) => i.addEventListener("change", aplicarModoIa));
  aplicarModoIa();
  ["#f-ia-proveedor", "#f-ia-otra", "#f-ia-consentimiento", "#f-ia-terminos"].forEach((sel) => $(sel).addEventListener("input", aplicarIaPago));
  form.querySelectorAll("input[name=ia-ruta]").forEach((i) => i.addEventListener("change", aplicarIaPago));
  aplicarIaPago();
  form.querySelectorAll(".help-button").forEach((b) => b.addEventListener("click", () => {
    const panel = document.getElementById(b.dataset.ayuda);
    const abierto = b.getAttribute("aria-expanded") === "true";
    b.setAttribute("aria-expanded", String(!abierto));
    panel.hidden = abierto;
  }));
  $("#f-estilo-texto").addEventListener("input", (e) => { $("#f-estilo-cuenta").textContent = String(e.target.value.length); });
  $("#f-estilo-archivos").addEventListener("change", (e) => { elegirReferencias(Array.from(e.target.files)); e.target.value = ""; });
  $("#f-motor").addEventListener("change", aplicarMotor);
  aplicarMotor();
  form.querySelectorAll('input[name=modo-formato]').forEach((input) => input.addEventListener("change", () => {
    $("#f-formato-exacto").hidden = !formatoExacto();
    $("#f-varios-ayuda").hidden = formatoExacto();
  }));
  $("#btn-nuevo").addEventListener("click", async () => {
    pintarErrores([]);
    dlg.showModal();
    try { await Promise.all([cargarCatalogos(), cargarEsfuerzos()]); }
    catch (e) { reemplazar($("#nuevo-errores"), aviso("error", mensajeError(e))); }
  });
  $("#btn-cancelar-nuevo").addEventListener("click", () => dlg.close());
  $("#f-prompt").addEventListener("input", (e) => { $("#f-prompt-cuenta").textContent = String(e.target.value.length); });
  dlg.addEventListener("close", () => { referencias = []; pintarReferencias(); $("#btn-nuevo").focus(); });
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const errs = validar();
    pintarErrores(errs);
    if (errs.length) return;
    const falta = faltaIaForm();
    if (falta) {
      const aviso = $("#f-ia-error");
      aviso.textContent = falta; aviso.hidden = false;
      aviso.scrollIntoView({ block: "center" });
      return;
    }
    const btn = $("#btn-crear");
    btn.disabled = true; btn.textContent = "Creando...";
    try {
      const r = await api.crearProyecto(cuerpo());
      // Las imágenes de referencia se suben al proyecto ya creado, una a una; si alguna falla se avisa sin perder el proyecto.
      const fallidas = [];
      if (modoIa() !== "hibrido") {
        for (const archivo of referencias) {
          try { await api.subirReferenciaEstilo(r.id, archivo); } catch (e) { fallidas.push(archivo.name); }
        }
      }
      if (fallidas.length) {
        reemplazar($("#nuevo-errores"), aviso("error", `El proyecto se creó, pero no se pudieron subir: ${fallidas.join(", ")}.`,
          h("a", { class: "button", href: `/proyecto.html?id=${encodeURIComponent(r.id)}` }, "Abrir el proyecto")));
        btn.disabled = false; btn.textContent = "Crear y abrir";
        return;
      }
      location.href = `/proyecto.html?id=${encodeURIComponent(r.id)}`;
    } catch (e) {
      const detalle = e.status === 400 || e.status === 422 ? "El servidor rechazó algún dato. Revísalos e inténtalo de nuevo." : mensajeError(e);
      reemplazar($("#nuevo-errores"), aviso("error", detalle));
      btn.disabled = false; btn.textContent = "Crear y abrir";
    }
  });
}
