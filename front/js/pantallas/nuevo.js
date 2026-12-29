import { MOTOR_3D, ajustesMotor, aplicar3d } from "../nucleo/animacion.js";
import { idiomaApp, t, frase } from "../nucleo/idioma.js";
// Dialogo "Nuevo proyecto": carga los catalogos y envia TODOS los campos al crear.
import * as api from "../nucleo/api.js";
import { $, h, reemplazar, aviso, boton, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { FORMATOS, resolucionValida } from "../nucleo/formatos.js";
import { resumenDensidad, densidadApi, nodosPredeterminados, MIN_DURACION, MAX_DURACION, VELOCIDADES, etiquetaVelocidad } from "../nucleo/densidad.js";
import { iniciarPanelVoz, detenerAudioPanel, refrescarSelectorVoz } from "./voz-panel.js";

const dlg = $("#dlg-nuevo");
const form = $("#form-nuevo");
let catalogosCargados = false;
let estilosGuardados = [];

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

async function cargarEstilosGuardados() {
  const select = $("#f-estilo-guardado");
  const anterior = select.value;
  const { estilos } = await api.estilos();
  estilosGuardados = estilos;
  reemplazar(select, h("option", { value: "" }, t("Sin estilo guardado")),
    ...estilos.map((estilo) => h("option", { value: estilo.id }, estilo.nombre)));
  select.value = estilos.some((estilo) => estilo.id === anterior) ? anterior : "";
  $("#f-estilo-biblioteca").hidden = !estilos.length;
  aplicarEstiloGuardado();
}

const estiloGuardado = () => estilosGuardados.find((estilo) => estilo.id === $("#f-estilo-guardado").value);

function aplicarEstiloGuardado() {
  $("#f-estilo-personalizado").hidden = Boolean(estiloGuardado());
}

// ---- selector de voz: muestra y réplica con consentimiento ----
let audioMuestra = null;
let etiquetarMuestra = () => {};
const detenerMuestra = () => { detenerAudioPanel(); if (audioMuestra) { audioMuestra.pause(); audioMuestra = null; } };

function prepararMuestra() {
  const select = $("#f-voz");
  const play = boton(t("Escuchar"), { clase: "button--quiet" });
  const etiquetar = (activo) => {
    play.querySelector("span").textContent = activo ? t("Detener") : t("Escuchar");
    play.setAttribute("aria-label", `${activo ? t("Detener") : t("Escuchar")} la muestra de la voz ${select.selectedOptions[0]?.textContent || ""}`);
  };
  etiquetarMuestra = etiquetar;
  etiquetar(false);
  play.addEventListener("click", () => {
    if (audioMuestra) { detenerMuestra(); etiquetar(false); return; }
    const audio = new Audio(api.vozPreviewUrl(select.value));
    audioMuestra = audio;
    play.disabled = true;
    play.querySelector("span").textContent = t("Preparando...");
    const fin = () => { if (audioMuestra === audio) audioMuestra = null; play.disabled = false; etiquetar(false); };
    audio.addEventListener("playing", () => { play.disabled = false; etiquetar(true); });
    audio.addEventListener("ended", fin);
    audio.addEventListener("error", () => { fin(); anunciar(t("No se pudo reproducir la muestra de esta voz.")); reemplazar($("#nuevo-errores"), aviso("error", t("No se pudo generar la muestra de esta voz. Elige otra o inténtalo de nuevo."))); });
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
    opcion.dataset.motivo = libre ? "" : t("Requiere un modelo de razonamiento en este equipo");
    opcion.textContent = opcion.textContent.replace(/ \(no disponible[^)]*\)$/, "") + (libre ? "" : " (no disponible: requiere un modelo de razonamiento)");
  }
  if (!disponibles.includes($("#f-esfuerzo").value)) { $("#f-esfuerzo").value = "low"; aplicarEsfuerzo(); }
}

/** Habilita las casillas locales solo si el equipo las tiene y explica el motivo si no. */
async function cargarCapacidadesLocales() {
  let salud = {};
  try { salud = await api.salud(); } catch (e) { /* sin salud, se ofrecen apagadas */ }
  const casillas = [
    ["#f-vision-local", salud.vision_local_disponible, t("No disponible: requiere Ollama con un modelo de visión en este equipo.")],
    ["#f-difusion-local", salud.difusion_local_disponible, t("No disponible: requiere un Mac con Apple Silicon y el entorno de difusión preparado (tools/difusion-local/preparar.sh).")],
  ];
  for (const [sel, libre, motivo] of casillas) {
    const casilla = $(sel);
    casilla.disabled = !libre;
    if (!libre) casilla.checked = false;
    const ayuda = $(`${sel}-ayuda`);
    ayuda.dataset.base ??= ayuda.textContent;
    ayuda.textContent = libre ? ayuda.dataset.base : `${ayuda.dataset.base} ${motivo}`;
  }
}

/** El otro idioma disponible: con español, inglés; con inglés, español. */
const otroIdioma = () => ($("#f-idioma").value === "es" ? "en" : "es");
function pintarOtroIdioma() {
  $("#f-tambien-texto").textContent = otroIdioma() === "en" ? t("También en inglés") : t("También en español");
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
  if (!$("#f-nombre").value.trim()) errs.push({ campo: "#f-nombre", mensaje: t("Escribe un nombre para el proyecto.") });
  const idea = $("#f-prompt").value.trim();
  if (!idea) errs.push({ campo: "#f-prompt", mensaje: t("Cuenta de qué trata el video.") });
  const dur = num("#f-min") * 60 + num("#f-seg");
  if (!(dur >= MIN_DURACION && dur <= MAX_DURACION)) errs.push({ campo: "#f-min", mensaje: t("La duración debe estar entre 5 s y 10 min.") });
  const modo = modoDensidad();
  const n = num("#f-nodos"); if (modo === "cantidad" && !(Number.isInteger(n) && n >= 3 && n <= 200)) errs.push({ campo: "#f-nodos", mensaje: t("Las imágenes exactas van de 3 a 200.") });
  const r = segundosRitmo(); if (modo === "ritmo" && !(r >= 1.5 && r <= 30)) errs.push({ campo: "#f-ritmo-otro", mensaje: t("El ritmo va de 1,5 a 30 segundos por imagen.") });
  const u = num("#f-umbral"); if (!(u >= 5 && u <= 10)) errs.push({ campo: "#f-umbral", mensaje: t("El umbral va de 5 a 10.") });
  const it = num("#f-iter"); if (!(it >= 1 && it <= 15)) errs.push({ campo: "#f-iter", mensaje: t("Las reescrituras van de 1 a 15.") });
  const pt = num("#f-partes"); if (!(pt >= 1 && pt <= 10)) errs.push({ campo: "#f-partes", mensaje: t("Las partes van de 1 a 10.") });
  if (formatoExacto() && !resolucionValida($("#f-aspecto").value, num("#f-ancho"), num("#f-alto"))) {
    errs.push({ campo: "#f-ancho", mensaje: t("Usa dimensiones pares de 256 a 3840 px y mantén la proporción elegida.") });
  }
  return errs;
}

function pintarErrores(errs) {
  const cont = $("#nuevo-errores");
  form.querySelectorAll("[aria-invalid]").forEach((e) => e.removeAttribute("aria-invalid"));
  if (!errs.length) return reemplazar(cont);
  errs.forEach((e) => $(e.campo)?.setAttribute("aria-invalid", "true"));
  reemplazar(cont, h("div", { class: "notice notice--error", role: "alert" },
    h("div", null, h("p", { class: "notice__title" }, t("Revisa estos campos")),
      h("ul", null, errs.map((e) => h("li", null, h("a", { href: e.campo, onclick: (ev) => { ev.preventDefault(); $(e.campo).focus(); } }, e.mensaje)))))));
  cont.focus();
}

const AYUDA_MOTOR = {
  static_png: t("Imagen estática: cada escena es una imagen y el video aplica zoom y desplazamiento suaves. Es el modo más rápido."),
  animated_html: t("El modo Animado añade movimiento de cámara y entradas. En Simple y eficaz y Cómic cálido sincroniza la boca con la voz y anima expresiones, recorridos, abrazos y acciones como abrir una puerta o recoger un objeto. Puedes narrar «camina de perfil bajo la lluvia» o «da media vuelta». En las reacciones individuales, la cámara se acerca con la tensión y se aleja con la calma. La luz sigue al personaje y los planos compatibles pueden continuar una acción. Tarda cerca del doble en generar el video, usa algunas decenas de MB de disco temporal por escena y requiere Chromium (o Chrome, Edge o Brave) y FFmpeg, igual que el modo estático. Las escenas con segundo plano y las de más de 30 s usan la imagen estática."),
};

/** Cupo y motor 3D según el servidor; null hasta que responde. */
let disponibilidad3d = null;

async function cargarAnimacion3d() {
  disponibilidad3d = await api.animacion3d().catch(() => null);
  aplicarMotor();
}

function aplicarMotor() {
  aplicar3d($("#f-motor"), $("#f-motor-3d"), disponibilidad3d, modoIa() === "hibrido");
  const motor = $("#f-motor").value;
  // Con 3D elegido solo vale su propia ayuda.
  $("#f-motor-ayuda").hidden = motor === MOTOR_3D;
  const notas = [AYUDA_MOTOR[motor]];
  if (motor === "animated_html" && modoIa() !== "hibrido") notas.push(t("Tu IA de pago puede planear y animar por separado a los personajes, los objetos y la cámara."));
  $("#f-motor-ayuda").textContent = notas.join(" ");
}

const modoDensidad = () => form.querySelector("input[name=densidad]:checked").value;
const segundosRitmo = () => ($("#f-ritmo").value === "otro" ? num("#f-ritmo-otro") : num("#f-ritmo"));
const duracionForm = () => num("#f-min") * 60 + num("#f-seg");

/** Muestra el campo del modo elegido y el resultado esperado («≈ 12 imágenes, 1 cada 5 s») con sus avisos. */
function aplicarDensidad() {
  // Sin elección de la persona: en un video breve las tomas salen de las frases (automático).
  if (!form.dataset.densidadElegida && !$("#f-nodos").dataset.manual) {
    const d = duracionForm();
    form.querySelector(`input[name=densidad][value=${d >= MIN_DURACION && d < 30 ? "automatico" : "cantidad"}]`).checked = true;
  }
  const modo = modoDensidad();
  // Mientras la persona no escriba una cantidad, se ajusta a la duración.
  const nodos = $("#f-nodos");
  if (!nodos.dataset.manual) nodos.value = String(nodosPredeterminados(duracionForm(), Number(nodos.defaultValue)));
  $("#f-dens-cantidad").hidden = modo !== "cantidad";
  $("#f-dens-ritmo").hidden = modo !== "ritmo";
  $("#f-dens-auto").hidden = modo !== "automatico";
  $("#f-ritmo-otro").hidden = $("#f-ritmo").value !== "otro";
  const r = resumenDensidad({ modo, nodos: num("#f-nodos"), segundos: segundosRitmo(), velocidad: num("#f-velocidad") }, duracionForm());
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
      boton(t("Quitar"), { clase: "button--quiet", onclick: () => { referencias.splice(i, 1); pintarReferencias(); } }));
  }));
}

function elegirReferencias(archivos) {
  const rechazados = [];
  for (const archivo of archivos) {
    if (referencias.length >= LIMITE_REFERENCIAS) { rechazados.push(frase`${archivo.name}: ya hay ${LIMITE_REFERENCIAS} imágenes`); continue; }
    if (!TIPOS_REFERENCIA.includes(archivo.type)) { rechazados.push(frase`${archivo.name}: usa PNG, JPEG o WebP`); continue; }
    if (archivo.size > LIMITE_BYTES) { rechazados.push(frase`${archivo.name}: pesa más de 5 MB`); continue; }
    if (referencias.some((r) => r.name === archivo.name && r.size === archivo.size)) continue;
    referencias.push(archivo);
  }
  pintarReferencias();
  if (rechazados.length) anunciar("No se añadieron: " + rechazados.join("; "));
  return rechazados;
}

/** El bloque de estilo propio solo existe cuando una IA de pago ilustra (modos optimizado y detallado). */
function aplicarModoIa() {
  const local = modoIa() === "hibrido";
  $("#f-estilo-propio").hidden = local;
  $("#f-estilo-pago").hidden = local;
  aplicarMotor();
}

const rutaIa = () => form.querySelector("input[name=ia-ruta]:checked").value;
const proveedorIa = () => ($("#f-ia-proveedor").value === "otra" ? $("#f-ia-otra").value.trim() : $("#f-ia-proveedor").value);

/** Qué falta para que la IA de pago pueda empezar; vacío si todo está elegido y autorizado. */
export function faltaIa({ modo, proveedor, ruta, consentimiento, terminos }) {
  if (modo === "hibrido") return "";
  if (!proveedor) return t("Elige qué IA de pago usarás.");
  if (!consentimiento) return t("Autoriza que esa IA reciba el texto del proyecto, o cambia al modo híbrido.");
  if (ruta === "cli" && !terminos) return t("Confirma que los términos de tu suscripción permiten la línea de comandos.");
  return "";
}

function faltaIaForm() {
  return faltaIa({ modo: modoIa(), proveedor: proveedorIa(), ruta: rutaIa(),
    consentimiento: $("#f-ia-consentimiento").checked, terminos: $("#f-ia-terminos").checked });
}

function ajustesIa(guardado) {
  const modo = modoIa();
  const origen = $("#f-reparto").value;
  const reparto = origen ? { cast_from_project: origen } : {};
  if (modo === "hibrido") return origen ? { ia: reparto } : {};
  const descripcion = (guardado ? guardado.descripcion : $("#f-estilo-texto").value).trim();
  const ruta = rutaIa();
  return { calidad_visual: $("#f-calidad-visual").value, detalle_obra: $("#f-detalle-obra").value || null, ia: {
    ...reparto, mode: modo, route: ruta, provider: proveedorIa(),
    third_party_consent: $("#f-ia-consentimiento").checked,
    ...(ruta === "cli" ? { cli_terms_acknowledged: $("#f-ia-terminos").checked } : {}),
    ...(descripcion ? { style: { description: descripcion } } : {}),
  } };
}

function aplicarIaPago() {
  $("#f-ia-otra").hidden = $("#f-ia-proveedor").value !== "otra";
  const ruta = rutaIa();
  $("#f-ia-terminos-fila").hidden = ruta !== "cli";
  $("#f-ia-mcp-ayuda").hidden = ruta !== "mcp";
  const aviso = $("#f-ia-error");
  aviso.hidden = true;
  aviso.textContent = "";
}

function cuerpo(guardado) {
  const tono = $("#f-tono-libre").value.trim();
  const restricciones = [$("#f-restr-libre").value.trim(), tono && frase`Tono: ${tono}.`].filter(Boolean).join("\n");
  return {
    nombre: $("#f-nombre").value.trim(),
    prompt_inicial: $("#f-prompt").value.trim(),
    duracion_objetivo_seg: num("#f-min") * 60 + num("#f-seg"),
    ajustes: {
      estilo: {
        preset: $("#f-estilo").value,
        aspecto: $("#f-aspecto").value,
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
      ...ajustesMotor($("#f-motor").value, null),
      tonos_guion: marcados("tono"),
      restricciones_guion_catalogo: marcados("restriccion"),
      restricciones_guion: restricciones,
      incluir_subtitulos: $("#f-subs").checked,
      partes_video: num("#f-partes"),
      ritmo_video: num("#f-velocidad"),
      voz: { builtin: $("#f-voz").value },
      modo_voz: form.querySelector("input[name=modo-voz]:checked").value,
      ...ajustesIa(guardado),
      idioma: $("#f-idioma").value,
      idiomas_extra: $("#f-tambien").checked ? [otroIdioma()] : [],
      modo_imagen: "spec",
      vision_local: $("#f-vision-local").checked,
      difusion_local: $("#f-difusion-local").checked,
    },
  };
}

export function iniciarNuevo() {
  const idioma = $("#f-idioma");
  idioma.value = idiomaApp();
  idioma.addEventListener("change", () => { refrescarSelectorVoz(); pintarOtroIdioma(); });
  pintarOtroIdioma();

  reemplazar($("#f-aspecto"), ...Object.entries(FORMATOS).map(([aspecto, formato]) => h("option", { value: aspecto }, formato.nombre)));
  predeterminarResolucion();
  reemplazar($("#f-velocidad"), ...VELOCIDADES.map((v) => h("option", { value: String(v) }, etiquetaVelocidad(v))));
  $("#f-velocidad").addEventListener("change", aplicarDensidad);
  $("#f-aspecto").addEventListener("change", predeterminarResolucion);
  $("#f-esfuerzo").addEventListener("change", aplicarEsfuerzo);
  aplicarEsfuerzo();
  form.querySelectorAll("input[name=densidad]").forEach((i) => i.addEventListener("change", () => { form.dataset.densidadElegida = "1"; aplicarDensidad(); }));
  $("#f-nodos").addEventListener("input", () => { $("#f-nodos").dataset.manual = "1"; });
  form.addEventListener("reset", () => { delete $("#f-nodos").dataset.manual; delete form.dataset.densidadElegida; });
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
  $("#f-estilo-guardado").addEventListener("change", aplicarEstiloGuardado);
  $("#f-estilo-archivos").addEventListener("change", (e) => { elegirReferencias(Array.from(e.target.files)); e.target.value = ""; });
  $("#f-motor").addEventListener("change", aplicarMotor);
  aplicarMotor();
  form.querySelectorAll('input[name=modo-formato]').forEach((input) => input.addEventListener("change", () => {
    $("#f-formato-exacto").hidden = !formatoExacto();
    $("#f-varios-ayuda").hidden = formatoExacto();
  }));
  $("#btn-nuevo").addEventListener("click", async () => {
    pintarErrores([]);
    $("#btn-crear").disabled = false;
    $("#btn-crear").textContent = t("Crear y abrir");
    reemplazar($("#f-reparto"), h("option", { value: "" }, t("Reparto nuevo")));
    $("#f-reparto-fila").hidden = true;
    dlg.showModal();
    api.listarProyectos().then((proyectos) => {
      const disponibles = proyectos.filter((p) => p.estado !== "BORRADOR");
      $("#f-reparto").append(...disponibles.map((p) => h("option", { value: p.id }, p.nombre)));
      $("#f-reparto-fila").hidden = !disponibles.length;
    }).catch(() => { $("#f-reparto-fila").hidden = true; });
    try { await Promise.all([cargarCatalogos(), cargarEsfuerzos(), cargarEstilosGuardados(), cargarCapacidadesLocales(), cargarAnimacion3d()]); }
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
    btn.disabled = true; btn.textContent = t("Creando...");
    try {
      const usaIaDePago = modoIa() !== "hibrido";
      const guardado = usaIaDePago ? estiloGuardado() : null;
      const solicitud = cuerpo(guardado);
      // Lee todas las imágenes guardadas antes de crear para detectar una referencia eliminada.
      const archivos = guardado
        ? await Promise.all(guardado.imagenes.map(async (imagen) => {
          const blob = await api.descargarImagenEstilo(guardado.id, imagen.id);
          return new File([blob], guardado.nombre, { type: blob.type });
        }))
        : usaIaDePago ? [...referencias] : [];
      const r = await api.crearProyecto(solicitud);
      // Las imágenes de referencia se suben al proyecto ya creado, una a una; si alguna falla se avisa sin perder el proyecto.
      const fallidas = [];
      for (const archivo of archivos) {
        try { await api.subirReferenciaEstilo(r.id, archivo); } catch (e) { fallidas.push(archivo.name); }
      }
      if (fallidas.length) {
        reemplazar($("#nuevo-errores"), aviso("error", frase`El proyecto se creó, pero no se pudieron subir: ${fallidas.join(", ")}.`,
          h("a", { class: "button", href: `/proyecto.html?id=${encodeURIComponent(r.id)}` }, t("Abrir el proyecto"))));
        $("#nuevo-errores").focus();
        return;
      }
      location.href = `/proyecto.html?id=${encodeURIComponent(r.id)}`;
    } catch (e) {
      const detalle = e.details?.errors?.[0]?.code === "empty_cast"
        ? t("El proyecto elegido aún no tiene personajes con nombre. Elige otro o selecciona Reparto nuevo.")
        : e.status === 400 || e.status === 422 ? t("El servidor rechazó algún dato. Revísalos e inténtalo de nuevo.") : mensajeError(e);
      reemplazar($("#nuevo-errores"), aviso("error", detalle));
      btn.disabled = false; btn.textContent = t("Crear y abrir");
    }
  });
}
