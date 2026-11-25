// Dialogo "Nuevo proyecto": carga los catalogos y envia TODOS los campos al crear.
import * as api from "../nucleo/api.js";
import { $, h, reemplazar, aviso, boton, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { FORMATOS, resolucionValida } from "../nucleo/formatos.js";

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
  const [estilos, tonos, restr, voces] = await Promise.all([api.presetsEstilo(), api.tonosGuion(), api.restriccionesGuion(), api.voces()]);
  reemplazar($("#f-estilo"), ...estilos.presets.map((p) => h("option", { value: p.id }, p.nombre)));
  const ordenadas = [...voces.voces].sort((a, b) => Number(b.idioma.startsWith("es")) - Number(a.idioma.startsWith("es")));
  reemplazar($("#f-voz"), ...ordenadas.map((v) => h("option", { value: v.id }, `${v.nombre} (${v.idioma})`)));
  prepararMuestra();
  pintarClonacion();
  reemplazar($("#f-tonos"), ...Object.entries(tonos.tonos).map(([k, d]) => casilla("tono", k, legible(k), d)));
  reemplazar($("#f-restricciones"), ...Object.entries(restr.restricciones).map(([k, d]) => casilla("restriccion", k, legible(k), d)));
  catalogosCargados = true;
}

// ---- selector de voz: muestra y réplica con consentimiento ----
let audioMuestra = null;
const detenerMuestra = () => { if (audioMuestra) { audioMuestra.pause(); audioMuestra = null; } };

function prepararMuestra() {
  const select = $("#f-voz");
  const play = boton("Escuchar", { clase: "button--quiet" });
  const etiquetar = (activo) => {
    play.querySelector("span").textContent = activo ? "Detener" : "Escuchar";
    play.setAttribute("aria-label", `${activo ? "Detener" : "Escuchar"} la muestra de la voz ${select.selectedOptions[0]?.textContent || ""}`);
  };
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

// Texto de atestación de docs/legal/politica-de-voz-clonada-y-consentimiento.md §3 (versión
// voz-atestacion-2026-11-r1, pendiente de revisión legal). Solo se muestra: sin motor no se envía nada.
const ATESTACION = [
  "La voz de esta grabación es mía, o su titular, mayor de edad, me ha dado autorización expresa, específica y vigente para clonarla y usarla en mis videos en Ferimenty, y puedo demostrarlo si se me pide.",
  "No es la voz de un menor, ni de una persona fallecida sin autorización de quien legalmente corresponda, ni de una figura pública ni de ninguna otra persona sin su permiso.",
  "Usaré esta voz solo en mis propios videos. No la usaré para imitar a otra persona, hacerme pasar por ella, engañar, estafar ni difamar, y no quitaré el aviso de contenido generado por IA.",
  "Entiendo que Ferimenty bloqueará la voz de inmediato si recibe una denuncia y podrá borrarla y retirar los videos asociados si la denuncia procede, que puedo presentar una contranotificación, que puedo borrarla cuando quiera, y que soy responsable ante el titular de la voz y ante terceros por el uso que haga de ella.",
];

function pintarClonacion() {
  // Aunque el servidor declare un motor, el flujo sigue cerrado en el front hasta que exista el
  // endpoint con consentimiento (docs/voz-clonacion-diseno.md).
  reemplazar($("#f-voz-clonar"),
    h("details", { class: "voice-clone" },
      h("summary", null, "Subir un fragmento para replicar la voz"),
      h("p", { class: "notice__title", role: "status" }, "Próximamente"),
      h("p", { class: "field__help" }, "Todavía no hay un motor de réplica de voz en esta versión, así que no se puede subir ninguna muestra. Cuando exista, pedirá en cada subida que confirmes lo siguiente, sin casillas premarcadas."),
      h("blockquote", null,
        h("p", null, h("strong", null, "Declaro, bajo mi responsabilidad, que:")),
        h("ol", null, ATESTACION.map((t) => h("li", null, t)))),
      h("p", { class: "field__help" }, "También se te preguntará si eres mayor de edad. Se guardan la versión del texto, la fecha, tus declaraciones y la huella (SHA-256) de la muestra. No se guarda tu IP."),
      h("button", { type: "button", class: "button button--quiet", disabled: true, "aria-disabled": "true" }, h("span", null, "Subir un fragmento (próximamente)"))));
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
  const n = num("#f-nodos"); if (!(n >= 8 && n <= 60)) errs.push({ campo: "#f-nodos", mensaje: "El máximo de imágenes debe estar entre 8 y 60." });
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
      nodos_objetivo: num("#f-nodos"),
      umbral_aprobacion_guion: num("#f-umbral"),
      max_iteraciones_guion: num("#f-iter"),
      esfuerzo: $("#f-esfuerzo").value,
      modo_guion: $("#f-esfuerzo").value === "low" ? "fast" : "thinking",
      scene_authoring: $("#f-autoria-escenas").value,
      render_engine: $("#f-motor").value,
      tonos_guion: marcados("tono"),
      restricciones_guion_catalogo: marcados("restriccion"),
      restricciones_guion: $("#f-restr-libre").value.trim(),
      incluir_subtitulos: $("#f-subs").checked,
      partes_video: num("#f-partes"),
      voz: { builtin: $("#f-voz").value },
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
  $("#f-motor").addEventListener("change", aplicarMotor);
  aplicarMotor();
  form.querySelectorAll('input[name=modo-formato]').forEach((input) => input.addEventListener("change", () => {
    $("#f-formato-exacto").hidden = !formatoExacto();
    $("#f-varios-ayuda").hidden = formatoExacto();
  }));
  $("#btn-nuevo").addEventListener("click", async () => {
    reemplazar($("#nuevo-errores"));
    dlg.showModal();
    try { await Promise.all([cargarCatalogos(), cargarEsfuerzos()]); }
    catch (e) { reemplazar($("#nuevo-errores"), aviso("error", mensajeError(e))); }
  });
  $("#btn-cancelar-nuevo").addEventListener("click", () => dlg.close());
  $("#f-prompt").addEventListener("input", (e) => { $("#f-prompt-cuenta").textContent = String(e.target.value.length); });
  dlg.addEventListener("close", () => $("#btn-nuevo").focus());
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const errs = validar();
    pintarErrores(errs);
    if (errs.length) return;
    const btn = $("#btn-crear");
    btn.disabled = true; btn.textContent = "Creando...";
    try {
      const r = await api.crearProyecto(cuerpo());
      location.href = `/proyecto.html?id=${encodeURIComponent(r.id)}`;
    } catch (e) {
      const detalle = e.status === 400 || e.status === 422 ? "El servidor rechazó algún dato. Revísalos e inténtalo de nuevo." : mensajeError(e);
      reemplazar($("#nuevo-errores"), aviso("error", detalle));
      btn.disabled = false; btn.textContent = "Crear y abrir";
    }
  });
}
