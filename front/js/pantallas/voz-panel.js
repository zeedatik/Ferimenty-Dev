// Panel de voz del diálogo «Nuevo proyecto»: descarga del modelo de voz (con progreso), réplica de la
// voz propia con consentimiento, vista previa ANTES de usarla y «olvidar esta voz».
// El servidor valida todo otra vez; aquí solo se guía a la persona (docs/voz-clonacion-diseno.md).
import * as api from "../nucleo/api.js";
import { $, h, reemplazar, aviso, boton, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { idiomaApp, lengua, t, frase } from "../nucleo/idioma.js";
import { etiquetaVoz, ordenarVoces, formatoBytes } from "../nucleo/voces.js";

const TEXTO_LECTURA =
  "Hoy quiero contarte algo sencillo: los hábitos pequeños, repetidos cada día, pesan más que los grandes planes. " +
  "Empieza con dos minutos, sin prisa y sin exigirte demasiado. Cuando lo hagas sin pensar, añade un paso más. " +
  "Con el tiempo, lo que antes costaba esfuerzo se vuelve parte de tu rutina, y entonces ya no depende de la motivación, sino de quien eres.";

const TEXTO_LECTURA_EN = "Today I'd like to share a simple idea: small habits, repeated every day, matter more than big plans. Start with two minutes. When it feels natural, take one more step. Over time, what once felt hard becomes part of your routine.";

const DECLARACIONES_CORTAS = [
  t("La voz es mía, o su titular, mayor de edad, me ha autorizado por escrito y puedo demostrarlo."),
  t("No es la voz de un menor, de una persona fallecida sin autorización, de una figura pública ni de nadie sin su permiso."),
  t("La usaré solo en mis videos, sin suplantar a nadie, y sin quitar el aviso de contenido generado por IA."),
  t("Entiendo que se bloqueará ante una denuncia, que puedo borrarla cuando quiera y que soy responsable de su uso."),
];

let estado = { voces: [], clonacion: { disponible: false, estado: "proximamente" }, motor: { estado: "no_aplica" } };
let atestacion = null;
let sondeo = null;
let audioActual = null;
let alCambiar = () => {};

const detener = () => { if (audioActual) { audioActual.pause(); audioActual = null; } };

/** Pinta el selector con las voces vigentes y conserva la elección si sigue existiendo. */
function pintarSelector(elegir, conservar = true) {
  const select = $("#f-voz");
  const previo = elegir || (conservar ? select.value : "");
  const idioma = $("#f-idioma")?.value || idiomaApp();
  const coincidentes = estado.voces.filter((v) => lengua(v.idioma) === idioma || v.tipo === "sample");
  const opciones = coincidentes.length ? coincidentes : estado.voces;
  reemplazar(select, ...ordenarVoces(opciones, idioma).map((v) => h("option", { value: v.id, "data-calidad": v.calidad || "", "data-idioma": lengua(v.idioma), "data-requiere-modelo": v.requiere_modelo ? "1" : "" }, etiquetaVoz(v))));
  const hay = [...select.options].some((o) => o.value === previo);
  if (hay) select.value = previo;
  else {
    // Por defecto, la primera voz de calidad que ya se pueda usar; si no, la primera.
    const mismoIdioma = [...select.options].filter((o) => o.dataset.idioma === idioma);
    const disponibles = mismoIdioma.filter((o) => !o.dataset.requiereModelo);
    const lista = disponibles.find((o) => o.dataset.calidad === "alta") || disponibles[0] || mismoIdioma[0] || select.options[0];
    if (lista) select.value = lista.value;
  }
  alCambiar();
}

export const refrescarSelectorVoz = () => pintarSelector(undefined, false);

export async function recargarVoces(elegir) {
  const r = await api.voces();
  estado = { voces: r.voces || [], clonacion: r.clonacion || estado.clonacion, motor: r.motor || estado.motor };
  pintarSelector(elegir);
  pintarModelo();
  pintarClonacion();
}

// ---- descarga del modelo ----
function pintarModelo() {
  const m = estado.motor;
  const cont = $("#f-voz-modelo");
  if (!m || m.estado === "no_aplica") return reemplazar(cont);
  if (m.estado === "listo") return reemplazar(cont, h("p", { class: "field__help", role: "status" }, t("Voces de calidad listas, en tu equipo.")));
  if (m.estado === "instalando") {
    const pct = m.bytes_total ? Math.round((100 * m.bytes_hechos) / m.bytes_total) : 0;
    return reemplazar(cont, h("div", { class: "notice notice--info", role: "status" },
      h("div", null,
        h("p", { class: "notice__title" }, `${m.fase || t("Descargando el modelo de voz")}…`),
        h("progress", { class: "bar bar--light", max: String(m.bytes_total || 1), value: String(m.bytes_hechos), "aria-label": t("Progreso de la descarga del modelo de voz") }),
        h("p", { class: "text-small" }, `${formatoBytes(m.bytes_hechos)} de ${formatoBytes(m.bytes_total)} (${pct} %)${m.archivo ? ` · ${m.archivo}` : ""}`),
        h("p", { class: "text-small" }, t("Puedes seguir usando la voz básica mientras tanto. Si cancelas, lo descargado se conserva y se reanuda.")),
        boton(t("Cancelar la descarga"), { clase: "button--quiet", onclick: cancelar }))));
  }
  const falla = m.estado === "error";
  return reemplazar(cont, h("div", { class: `notice notice--${falla ? "error" : "info"}`, role: falla ? "alert" : "status" },
    h("div", null,
      h("p", { class: "notice__title" }, falla ? t("No se pudo descargar el modelo de voz") : t("Voces de calidad: falta descargar el modelo")),
      h("p", null, falla
        ? t("Revisa tu conexión y vuelve a intentarlo; lo ya descargado se reutiliza.")
        : frase`Las voces de calidad y la réplica de tu voz usan un modelo que se descarga una sola vez (${formatoBytes(m.bytes_total)}) y se guarda en tu equipo. Mientras tanto se usa la voz básica del sistema, de calidad baja.`),
      boton(falla ? t("Reintentar la descarga") : frase`Descargar el modelo de voz (${formatoBytes(m.bytes_total)})`, { onclick: descargar }))));
}

async function descargar() {
  try {
    await api.vozModeloDescargar();
    anunciar(t("Descargando el modelo de voz"));
    sondear();
  } catch (e) { reemplazar($("#f-voz-modelo"), aviso("error", mensajeError(e))); }
}

async function cancelar() {
  try { await api.vozModeloCancelar(); } catch (e) { /* el sondeo muestra el estado real */ }
  sondear();
}

/** Consulta el estado cada segundo mientras se descarga y recarga las voces al terminar. */
function sondear() {
  clearTimeout(sondeo);
  const vuelta = async () => {
    try {
      const m = await api.vozModelo();
      const previo = estado.motor.estado;
      estado.motor = m;
      if (m.estado === "instalando") { pintarModelo(); sondeo = setTimeout(vuelta, 1000); return; }
      if (previo === "instalando" || m.estado === "listo") { await recargarVoces(); if (m.estado === "listo") anunciar(t("Modelo de voz listo")); return; }
      pintarModelo();
    } catch (e) { sondeo = setTimeout(vuelta, 3000); }
  };
  vuelta();
}

// ---- réplica de voz ----
function tarjetaPropia(v) {
  return h("li", { class: "voice-own" },
    h("span", null, frase`${v.nombre} · tu voz`),
    boton(t("Escuchar"), { clase: "button--quiet", onclick: (ev) => escuchar(v.id, ev.currentTarget) }),
    // En Configuración la voz solo se guarda: se elige al crear cada proyecto.
    document.body.dataset.pagina === "configuracion" ? null : boton(t("Usar en este proyecto"), { clase: "button--quiet", onclick: () => { $("#f-voz").value = v.id; alCambiar(); anunciar(`Voz ${v.nombre} elegida`); } }),
    boton(t("Olvidar esta voz"), { clase: "button--quiet", onclick: () => olvidar(v) }));
}

function escuchar(id, btn) {
  detener();
  const span = btn.querySelector("span");
  const audio = new Audio(api.vozPreviewUrl(id));
  audioActual = audio;
  btn.disabled = true;
  span.textContent = t("Preparando…");
  const fin = () => { if (audioActual === audio) audioActual = null; btn.disabled = false; span.textContent = t("Escuchar"); };
  audio.addEventListener("playing", () => { btn.disabled = false; span.textContent = t("Escuchando…"); });
  audio.addEventListener("ended", fin);
  audio.addEventListener("error", () => { fin(); reemplazar($("#f-voz-clon-estado"), aviso("error", t("No se pudo generar la muestra de esta voz. Inténtalo de nuevo."))); });
  audio.play().catch(() => {});
}

async function olvidar(v) {
  try {
    await api.olvidarVoz(v.id);
    anunciar(frase`La voz ${v.nombre} se borró de este equipo`);
    await recargarVoces();
  } catch (e) { reemplazar($("#f-voz-clon-estado"), aviso("error", mensajeError(e))); }
}

function pintarClonacion() {
  const cont = $("#f-voz-clonar");
  const propias = estado.voces.filter((v) => v.tipo === "sample");
  const abierto = cont.querySelector("details")?.open;
  const disponible = estado.clonacion.disponible;
  const limite = atestacion?.maximo_voces_propias ?? 3;
  const form = disponible && atestacion ? formularioClonacion(propias.length >= limite) : h("p", { class: "field__help" },
    estado.clonacion.estado === "modelo_no_descargado"
      ? t("La réplica de voz se activa cuando termina la descarga del modelo de voz.")
      : t("Esta instalación no incluye un motor de réplica de voz."));
  reemplazar(cont, h("details", { class: "voice-clone", open: abierto || null },
    h("summary", null, t("Replicar mi voz desde una muestra")),
    propias.length ? h("div", null, h("h4", { class: "subhead" }, t("Mis voces")), h("ul", { class: "voice-own-list" }, propias.map(tarjetaPropia))) : null,
    form,
    h("div", { id: "f-voz-clon-estado", "aria-live": "polite" })));
}

function formularioClonacion(lleno) {
  const nombre = h("input", { id: "vc-nombre", type: "text", maxlength: "60", autocomplete: "off", placeholder: t("Mi voz") });
  const idioma = h("select", { id: "vc-idioma" },
    h("option", { value: "es" }, "Español"), h("option", { value: "en" }, "English"));
  idioma.value = $("#f-idioma")?.value || idiomaApp();
  const lectura = h("p", null, idioma.value === "en" ? TEXTO_LECTURA_EN : TEXTO_LECTURA);
  idioma.addEventListener("change", () => { lectura.textContent = idioma.value === "en" ? TEXTO_LECTURA_EN : TEXTO_LECTURA; });
  const archivo = h("input", { id: "vc-archivo", type: "file", accept: "audio/*,.wav,.mp3,.m4a,.ogg,.flac,.webm" });
  const declaraciones = DECLARACIONES_CORTAS.map((t, i) => h("input", { type: "checkbox", id: `vc-decl-${i + 1}`, "data-n": String(i + 1) }));
  const adulto = h("input", { type: "checkbox", id: "vc-adulto" });
  const enviar = boton(t("Crear mi voz"), { id: "vc-enviar", disabled: true });
  const marcadas = () => declaraciones.filter((c) => c.checked).map((c) => Number(c.dataset.n));
  const listo = () => !lleno && archivo.files?.length && nombre.value.trim() && marcadas().length === declaraciones.length && adulto.checked;
  const refrescar = () => { enviar.disabled = !listo(); };
  [nombre, archivo, adulto, ...declaraciones].forEach((el) => el.addEventListener("change", refrescar));
  nombre.addEventListener("input", refrescar);
  enviar.addEventListener("click", async () => {
    if (!listo()) return;
    enviar.disabled = true;
    reemplazar($("#f-voz-clon-estado"), h("p", { role: "status" }, t("Procesando la muestra y creando la voz… puede tardar unos segundos.")));
    try {
      const v = await api.clonarVoz(archivo.files[0], {
        nombre: nombre.value.trim(),
        idioma: idioma.value,
        atestacion_version: atestacion.version,
        atestacion_sha256: atestacion.sha256,
        declaraciones: marcadas(),
        mayor_de_edad: adulto.checked,
      });
      // La voz queda lista, pero NO se elige: primero se escucha.
      await recargarVoces();
      $("#f-voz-clonar details").open = true;
      reemplazar($("#f-voz-clon-estado"), aviso("ok", frase`Voz «${v.nombre}» creada. Escúchala y, si te gusta, elige «Usar en este proyecto».`));
      anunciar(t("Voz creada"));
    } catch (e) {
      reemplazar($("#f-voz-clon-estado"), aviso("error", mensajeError(e)));
      refrescar();
    }
  });
  return h("div", { class: "voice-clone__form" },
    lleno ? aviso("aviso", frase`Ya tienes ${atestacion.maximo_voces_propias} voces propias. Olvida una para crear otra.`) : null,
    h("h4", { class: "subhead" }, t("1. Graba o elige una muestra")),
    h("p", { class: "field__help" }, frase`Una sola voz, sin música ni ruido, de ${atestacion.minimo_seg} a ${atestacion.maximo_seg} segundos (lo ideal: unos ${atestacion.recomendado_seg}). Formatos WAV, MP3, OGG, FLAC, M4A o WebM, hasta ${Math.round(atestacion.tamano_maximo_bytes / 1048576)} MB. Se mira el contenido del archivo, no su extensión.`),
    h("details", null, h("summary", null, t("Texto sugerido para leer en voz alta")), lectura),
    h("div", { class: "field" }, h("label", { for: "vc-idioma" }, t("Idioma de la muestra")), idioma),
    h("div", { class: "field" }, h("label", { for: "vc-archivo" }, t("Archivo de audio")), archivo),
    h("div", { class: "field" }, h("label", { for: "vc-nombre" }, t("Nombre de la voz")), nombre),
    h("h4", { class: "subhead" }, t("2. Consentimiento")),
    h("blockquote", { id: "vc-atestacion" },
      h("p", null, h("strong", null, atestacion.titulo)),
      h("ol", null, atestacion.declaraciones.map((t) => h("li", null, t)))),
    h("p", { class: "field__help" }, frase`Versión del texto: ${atestacion.version}. Se guardan la versión del texto, la fecha, tus declaraciones y la huella (SHA-256) de la muestra. No se guarda tu IP. La muestra se queda solo en este equipo y no se envía a nadie. Puedes borrarla cuando quieras con «Olvidar esta voz».`),
    h("fieldset", { class: "field" },
      h("legend", null, t("Marca cada declaración (ninguna viene marcada)")),
      declaraciones.map((c, i) => h("label", { class: "choice choice--inline", for: c.id }, c, h("span", null, DECLARACIONES_CORTAS[i]))),
      h("label", { class: "choice choice--inline", for: "vc-adulto" }, adulto, h("span", null, t("Soy mayor de edad.")))),
    enviar);
}

/** Inicializa el panel: `onCambio` se llama cuando cambia el selector o su contenido. */
export async function iniciarPanelVoz(onCambio) {
  alCambiar = onCambio || (() => {});
  try { atestacion = await api.vozAtestacion(); } catch (e) { atestacion = null; }
  await recargarVoces();
  if (estado.motor.estado === "instalando") sondear();
}

export const detenerAudioPanel = detener;
