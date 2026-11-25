// Panel de voz del diálogo «Nuevo proyecto»: descarga del modelo de voz (con progreso), réplica de la
// voz propia con consentimiento, vista previa ANTES de usarla y «olvidar esta voz».
// El servidor valida todo otra vez; aquí solo se guía a la persona (docs/voz-clonacion-diseno.md).
import * as api from "../nucleo/api.js";
import { $, h, reemplazar, aviso, boton, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { etiquetaVoz, ordenarVoces, formatoBytes } from "../nucleo/voces.js";

const TEXTO_LECTURA =
  "Hoy quiero contarte algo sencillo: los hábitos pequeños, repetidos cada día, pesan más que los grandes planes. " +
  "Empieza con dos minutos, sin prisa y sin exigirte demasiado. Cuando lo hagas sin pensar, añade un paso más. " +
  "Con el tiempo, lo que antes costaba esfuerzo se vuelve parte de tu rutina, y entonces ya no depende de la motivación, sino de quien eres.";

const DECLARACIONES_CORTAS = [
  "La voz es mía, o su titular, mayor de edad, me ha autorizado por escrito y puedo demostrarlo.",
  "No es la voz de un menor, de una persona fallecida sin autorización, de una figura pública ni de nadie sin su permiso.",
  "La usaré solo en mis videos, sin suplantar a nadie, y sin quitar el aviso de contenido generado por IA.",
  "Entiendo que se bloqueará ante una denuncia, que puedo borrarla cuando quiera y que soy responsable de su uso.",
];

let estado = { voces: [], clonacion: { disponible: false, estado: "proximamente" }, motor: { estado: "no_aplica" } };
let atestacion = null;
let sondeo = null;
let audioActual = null;
let alCambiar = () => {};

const detener = () => { if (audioActual) { audioActual.pause(); audioActual = null; } };

/** Pinta el selector con las voces vigentes y conserva la elección si sigue existiendo. */
function pintarSelector(elegir) {
  const select = $("#f-voz");
  const previo = elegir || select.value;
  reemplazar(select, ...ordenarVoces(estado.voces).map((v) => h("option", { value: v.id, "data-calidad": v.calidad || "", "data-requiere-modelo": v.requiere_modelo ? "1" : "" }, etiquetaVoz(v))));
  const hay = [...select.options].some((o) => o.value === previo);
  if (hay) select.value = previo;
  else {
    // Por defecto, la primera voz de calidad que ya se pueda usar; si no, la primera.
    const lista = [...select.options].find((o) => o.dataset.calidad === "alta" && !o.dataset.requiereModelo) || select.options[0];
    if (lista) select.value = lista.value;
  }
  alCambiar();
}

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
  if (m.estado === "listo") return reemplazar(cont, h("p", { class: "field__help", role: "status" }, `Voces de calidad listas (${m.modelo}, en tu equipo).`));
  if (m.estado === "instalando") {
    const pct = m.bytes_total ? Math.round((100 * m.bytes_hechos) / m.bytes_total) : 0;
    return reemplazar(cont, h("div", { class: "notice notice--info", role: "status" },
      h("div", null,
        h("p", { class: "notice__title" }, `${m.fase || "Descargando el modelo de voz"}…`),
        h("progress", { class: "bar bar--light", max: String(m.bytes_total || 1), value: String(m.bytes_hechos), "aria-label": "Progreso de la descarga del modelo de voz" }),
        h("p", { class: "text-small" }, `${formatoBytes(m.bytes_hechos)} de ${formatoBytes(m.bytes_total)} (${pct} %)${m.archivo ? ` · ${m.archivo}` : ""}`),
        h("p", { class: "text-small" }, "Puedes seguir usando la voz básica mientras tanto. Si cancelas, lo descargado se conserva y se reanuda."),
        boton("Cancelar la descarga", { clase: "button--quiet", onclick: cancelar }))));
  }
  const falla = m.estado === "error";
  return reemplazar(cont, h("div", { class: `notice notice--${falla ? "error" : "info"}`, role: falla ? "alert" : "status" },
    h("div", null,
      h("p", { class: "notice__title" }, falla ? "No se pudo descargar el modelo de voz" : "Voces de calidad: falta descargar el modelo"),
      h("p", null, falla
        ? "Revisa tu conexión y vuelve a intentarlo; lo ya descargado se reutiliza."
        : `Las voces de calidad y la réplica de tu voz usan un modelo que se descarga una sola vez (${formatoBytes(m.bytes_total)}) y se guarda en tu equipo. Mientras tanto se usa la voz básica del sistema, de calidad baja.`),
      boton(falla ? "Reintentar la descarga" : `Descargar el modelo de voz (${formatoBytes(m.bytes_total)})`, { onclick: descargar }))));
}

async function descargar() {
  try {
    await api.vozModeloDescargar();
    anunciar("Descargando el modelo de voz");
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
      if (previo === "instalando" || m.estado === "listo") { await recargarVoces(); if (m.estado === "listo") anunciar("Modelo de voz listo"); return; }
      pintarModelo();
    } catch (e) { sondeo = setTimeout(vuelta, 3000); }
  };
  vuelta();
}

// ---- réplica de voz ----
function tarjetaPropia(v) {
  return h("li", { class: "voice-own" },
    h("span", null, `${v.nombre} · tu voz`),
    boton("Escuchar", { clase: "button--quiet", onclick: (ev) => escuchar(v.id, ev.currentTarget) }),
    boton("Usar en este proyecto", { clase: "button--quiet", onclick: () => { $("#f-voz").value = v.id; alCambiar(); anunciar(`Voz ${v.nombre} elegida`); } }),
    boton("Olvidar esta voz", { clase: "button--quiet", onclick: () => olvidar(v) }));
}

function escuchar(id, btn) {
  detener();
  const span = btn.querySelector("span");
  const audio = new Audio(api.vozPreviewUrl(id));
  audioActual = audio;
  btn.disabled = true;
  span.textContent = "Preparando…";
  const fin = () => { if (audioActual === audio) audioActual = null; btn.disabled = false; span.textContent = "Escuchar"; };
  audio.addEventListener("playing", () => { btn.disabled = false; span.textContent = "Escuchando…"; });
  audio.addEventListener("ended", fin);
  audio.addEventListener("error", () => { fin(); reemplazar($("#f-voz-clon-estado"), aviso("error", "No se pudo generar la muestra de esta voz. Inténtalo de nuevo.")); });
  audio.play().catch(() => {});
}

async function olvidar(v) {
  try {
    await api.olvidarVoz(v.id);
    anunciar(`La voz ${v.nombre} se borró de este equipo`);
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
      ? "La réplica de voz se activa cuando termina la descarga del modelo de voz."
      : "Esta instalación no incluye un motor de réplica de voz.");
  reemplazar(cont, h("details", { class: "voice-clone", open: abierto || null },
    h("summary", null, "Replicar mi voz desde una muestra"),
    propias.length ? h("div", null, h("h4", { class: "subhead" }, "Mis voces"), h("ul", { class: "voice-own-list" }, propias.map(tarjetaPropia))) : null,
    form,
    h("div", { id: "f-voz-clon-estado", "aria-live": "polite" })));
}

function formularioClonacion(lleno) {
  const nombre = h("input", { id: "vc-nombre", type: "text", maxlength: "60", autocomplete: "off", placeholder: "Mi voz" });
  const archivo = h("input", { id: "vc-archivo", type: "file", accept: "audio/*,.wav,.mp3,.m4a,.ogg,.flac,.webm" });
  const texto = h("textarea", { id: "vc-texto", rows: "3", maxlength: "600", "aria-describedby": "vc-texto-ayuda" });
  const declaraciones = DECLARACIONES_CORTAS.map((t, i) => h("input", { type: "checkbox", id: `vc-decl-${i + 1}`, "data-n": String(i + 1) }));
  const adulto = h("input", { type: "checkbox", id: "vc-adulto" });
  const enviar = boton("Crear mi voz", { id: "vc-enviar", disabled: true });
  const marcadas = () => declaraciones.filter((c) => c.checked).map((c) => Number(c.dataset.n));
  const listo = () => !lleno && archivo.files?.length && nombre.value.trim() && marcadas().length === declaraciones.length && adulto.checked;
  const refrescar = () => { enviar.disabled = !listo(); };
  [nombre, archivo, adulto, ...declaraciones].forEach((el) => el.addEventListener("change", refrescar));
  nombre.addEventListener("input", refrescar);
  enviar.addEventListener("click", async () => {
    if (!listo()) return;
    enviar.disabled = true;
    reemplazar($("#f-voz-clon-estado"), h("p", { role: "status" }, "Procesando la muestra y creando la voz… puede tardar unos segundos."));
    try {
      const v = await api.clonarVoz(archivo.files[0], {
        nombre: nombre.value.trim(),
        atestacion_version: atestacion.version,
        atestacion_sha256: atestacion.sha256,
        declaraciones: marcadas(),
        mayor_de_edad: adulto.checked,
        texto_muestra: texto.value.trim() || undefined,
      });
      // La voz queda lista, pero NO se elige: primero se escucha.
      await recargarVoces();
      $("#f-voz-clonar details").open = true;
      reemplazar($("#f-voz-clon-estado"), aviso("ok", `Voz «${v.nombre}» creada. Escúchala y, si te gusta, elige «Usar en este proyecto».`));
      anunciar("Voz creada");
    } catch (e) {
      reemplazar($("#f-voz-clon-estado"), aviso("error", mensajeError(e)));
      refrescar();
    }
  });
  return h("div", { class: "voice-clone__form" },
    lleno ? aviso("aviso", `Ya tienes ${atestacion.maximo_voces_propias} voces propias. Olvida una para crear otra.`) : null,
    h("h4", { class: "subhead" }, "1. Graba o elige una muestra"),
    h("p", { class: "field__help" }, `Una sola voz, sin música ni ruido, de ${atestacion.minimo_seg} a ${atestacion.maximo_seg} segundos (lo ideal: unos ${atestacion.recomendado_seg}). Formatos WAV, MP3, OGG, FLAC, M4A o WebM, hasta ${Math.round(atestacion.tamano_maximo_bytes / 1048576)} MB. Se mira el contenido del archivo, no su extensión.`),
    h("details", null, h("summary", null, "Texto sugerido para leer en voz alta"), h("p", null, TEXTO_LECTURA)),
    h("div", { class: "field" }, h("label", { for: "vc-archivo" }, "Archivo de audio"), archivo),
    h("div", { class: "field" }, h("label", { for: "vc-nombre" }, "Nombre de la voz"), nombre),
    h("div", { class: "field" }, h("label", { for: "vc-texto" }, "Lo que dice la muestra (opcional)"), texto,
      h("p", { id: "vc-texto-ayuda", class: "field__help" }, "Si leíste el texto sugerido, pégalo aquí: el parecido mejora bastante. ",
        boton("Usar el texto sugerido", { clase: "button--quiet", onclick: () => { texto.value = TEXTO_LECTURA; } }))),
    h("h4", { class: "subhead" }, "2. Consentimiento"),
    h("blockquote", { id: "vc-atestacion" },
      h("p", null, h("strong", null, atestacion.titulo)),
      h("ol", null, atestacion.declaraciones.map((t) => h("li", null, t)))),
    h("p", { class: "field__help" }, `Versión del texto: ${atestacion.version}. Se guardan la versión del texto, la fecha, tus declaraciones y la huella (SHA-256) de la muestra. No se guarda tu IP. La muestra se queda solo en este equipo y no se envía a nadie. Puedes borrarla cuando quieras con «Olvidar esta voz».`),
    h("fieldset", { class: "field" },
      h("legend", null, "Marca cada declaración (ninguna viene marcada)"),
      declaraciones.map((c, i) => h("label", { class: "choice choice--inline", for: c.id }, c, h("span", null, DECLARACIONES_CORTAS[i]))),
      h("label", { class: "choice choice--inline", for: "vc-adulto" }, adulto, h("span", null, "Soy mayor de edad."))),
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
