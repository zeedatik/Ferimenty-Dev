import { t, frase } from "../nucleo/idioma.js";
// editor.html: tira de miniaturas, edicion por escena/nodo, regeneracion de escena y de audio.
import * as api from "../nucleo/api.js";
import { seguir } from "../nucleo/sse.js";
import { $, h, icono, reemplazar, aviso, boton, confirmar, dialogo, anunciar, parametro, cambiarTitulo } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { segundos, ETAPA_NOMBRE, ESTADOS_PARA_ETAPA, TIPO_BEAT } from "../nucleo/formato.js";
import { renderSpec } from "./escena-json.js";
import { seccionPrompt } from "./escena-prompt.js";
import { seccionVersiones } from "./escena-versiones.js";
import { seccionMovimiento } from "./escena-movimiento.js";

import { FORMATOS } from "../nucleo/formatos.js";
import { ritmoReal } from "../nucleo/densidad.js";
import { etiquetaVoz, ordenarVoces } from "../nucleo/voces.js";

const id = parametro("id");
let proyecto = null;
let estado = null;
let actual = (location.hash || "").replace("#", "") || null;
let regenerando = null; // {beat, que}
let autoavance = true;
let seguimiento = null;
let temporizador = null;
let voces = []; // catálogo vigente de voces (GET /api/voces)
const trabajando = {}; // beat -> último mensaje de progreso de su trabajo

const beats = () => proyecto.beats;
const indiceActual = () => Math.max(0, beats().findIndex((b) => b.id === actual));
const infoNodo = (bid) => estado.nodos.find((n) => n.id === bid);
const hayTrabajo = () => !!estado?.job_activo;
const thumbUrl = (b) => (b.escena?.png ? api.mediaUrl(id, "png", b.id + ".png", b.escena.png.sha256.slice(0, 10)) : null);

async function cargar({ inicial = false } = {}) {
  try {
    const [p, e] = await Promise.all([api.obtenerProyecto(id), api.estadoProyecto(id)]);
    proyecto = p; estado = e;
    if (!voces.length) api.voces().then((r) => { voces = r.voces || []; if (proyecto) pintarNodo(); }).catch(() => {});
    if (!e.job_activo) for (const k of Object.keys(trabajando)) delete trabajando[k];
    if (!beats().find((b) => b.id === actual)) actual = beats()[0]?.id ?? null;
    if (regenerando && !e.job_activo) regenerando = null;
    cambiarTitulo("Editor · " + p.nombre);
    $("#titulo").textContent = t("Editor de escenas");
    $("#subtitulo").textContent = p.nombre;
    $("#volver").setAttribute("href", `/proyecto.html?id=${encodeURIComponent(id)}`);
    reemplazar($("#avisos"));
    pintar();
    return true;
  } catch (e) {
    const cont = $("#nodo");
    const nodoAviso = aviso("error", e.status === 404 ? t("No se encontró el proyecto.") : mensajeError(e), boton(t("Reintentar"), { clase: "button--quiet", onclick: () => cargar({ inicial }) }));
    if (inicial) reemplazar(cont, nodoAviso); else reemplazar($("#avisos"), nodoAviso);
    $("#tira").setAttribute("aria-busy", "false");
    return false;
  }
}
const recargarPronto = () => { clearTimeout(temporizador); temporizador = setTimeout(() => cargar(), 300); };

// ---------------------------------------------------------------- tira
function pintarTira() {
  const tira = $("#tira");
  tira.setAttribute("aria-busy", "false");
  reemplazar(tira, beats().map((b, i) => {
    const info = infoNodo(b.id);
    const url = thumbUrl(b);
    const sel = b.id === actual;
    return h("li", { class: "strip__item" },
      h("button", { type: "button", class: "thumb", "data-id": b.id, "aria-current": sel ? "true" : null, "aria-label": `Escena ${i + 1}, ${b.concepto}${info?.obsoleto ? ", obsoleta" : ""}`, onclick: () => seleccionar(b.id, true) },
        url ? h("img", { src: url, alt: "", width: 54, height: 96, loading: "lazy" }) : h("span", { class: "thumb__empty" }, t("Sin imagen")),
        h("span", { class: "thumb__label" }, h("span", { class: "mono" }, String(i + 1)), info?.obsoleto ? h("span", { class: "stale-tag" }, t("Obsoleta")) : null,
          trabajando[b.id] ? h("span", { class: "stale-tag" }, t("Trabajando...")) : null),
        h("span", { class: "thumb__text" }, b.texto_narracion || t("(sin narración)"))));
  }));
}

function seleccionar(bid, enfocar = false) {
  actual = bid;
  history.replaceState(null, "", "#" + bid);
  pintar();
  const btn = document.querySelector(`.thumb[data-id="${bid}"]`);
  if (btn) { btn.scrollIntoView({ inline: "center", block: "nearest" }); if (enfocar) btn.focus(); }
}

function teclasTira(ev) {
  const items = [...document.querySelectorAll(".thumb")];
  const i = items.indexOf(document.activeElement);
  if (i < 0) return;
  let j = i;
  if (ev.key === "ArrowRight") j = Math.min(items.length - 1, i + 1);
  else if (ev.key === "ArrowLeft") j = Math.max(0, i - 1);
  else if (ev.key === "Home") j = 0;
  else if (ev.key === "End") j = items.length - 1;
  else return;
  ev.preventDefault();
  seleccionar(items[j].dataset.id, true);
}

// ---------------------------------------------------------------- nodo
async function accion(fn, { exito, error } = {}) {
  try { const r = await fn(); if (exito) anunciar(exito); return r ?? true; }
  catch (e) { reemplazar($("#avisos"), aviso("error", error || mensajeError(e))); await cargar(); return false; }
}

async function mover(delta) {
  const orden = beats().map((b) => b.id);
  const i = orden.indexOf(actual), j = i + delta;
  if (j < 0 || j >= orden.length) return;
  [orden[i], orden[j]] = [orden[j], orden[i]];
  if (await accion(() => api.reordenarNodos(id, orden), { exito: frase`Escena movida a la posición ${j + 1} de ${orden.length}` })) { await cargar(); document.querySelector(`.thumb[data-id="${actual}"]`)?.focus(); }
}

async function borrarActual() {
  const b = beats().find((x) => x.id === actual);
  if (!(await confirmar({ titulo: t("Borrar escena"), texto: frase`Se borrará la escena ${indiceActual() + 1} («${b.concepto}») con su voz e imagen. El resto no cambia.`, aceptar: t("Borrar") }))) return;
  const sig = beats()[indiceActual() + 1]?.id ?? beats()[indiceActual() - 1]?.id ?? null;
  if (await accion(() => api.borrarNodo(id, b.id), { exito: t("Escena borrada") })) { actual = sig; await cargar(); }
}

function agregarDespues() {
  const form = h("form", { class: "form" },
    h("div", { id: "ag-errores" }),
    h("div", { class: "field" }, h("label", { for: "ag-texto" }, t("Narración de la nueva escena")), h("textarea", { id: "ag-texto", rows: 4, required: true })),
    h("div", { class: "field" }, h("label", { for: "ag-concepto" }, t("Concepto (opcional, hasta 8 palabras)")), h("input", { id: "ag-concepto", type: "text", maxlength: 80 })),
    h("div", { class: "row dialog__actions" }, h("button", { class: "button", type: "submit" }, t("Agregar")), h("button", { class: "button button--quiet", type: "button", id: "ag-cancelar" }, t("Cancelar"))));
  const dlg = dialogo(t("Agregar escena después de esta"), form);
  $("#ag-cancelar", dlg).addEventListener("click", () => dlg.close());
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const texto = $("#ag-texto", dlg).value.trim();
    if (!texto) return reemplazar($("#ag-errores", dlg), aviso("error", t("Escribe la narración.")));
    try {
      const r = await api.agregarNodo(id, { texto_narracion: texto, concepto: $("#ag-concepto", dlg).value.trim() || undefined, despues_de: actual });
      dlg.close(); actual = r.id; anunciar(t("Escena agregada")); await cargar();
    } catch (e) { reemplazar($("#ag-errores", dlg), aviso("error", mensajeError(e))); }
  });
}

function lanzado(que, b, r) {
  if (r?.job_id) { regenerando = { beat: b.id, que }; trabajando[b.id] = "en cola"; }
}

/** `voz`: regenera el audio; `imagen`: rehace la dirección y la imagen con la narración nueva. */
async function guardarNarracion(b, area, btn, { voz, imagen }) {
  const texto = area.value.trim();
  if (!texto) return reemplazar($("#narr-error"), aviso("error", t("La narración no puede estar vacía.")));
  reemplazar($("#narr-error"));
  if (texto === b.texto_narracion && !voz && !imagen) return anunciar(t("Sin cambios"));
  btn.disabled = true; btn.querySelector("span").textContent = t("Guardando...");
  const r = await accion(() => api.editarNarracion(id, b.id, { texto, regenerar_voz: voz, regenerar_imagen: imagen }), {
    exito: voz || imagen ? t("Narración guardada. Se regenera lo que pediste; el resto de las escenas no cambia.") : t("Narración guardada. La voz quedó marcada como obsoleta; la imagen se conserva."),
  });
  if (r && r !== true) {
    lanzado(imagen ? "imagen" : "audio", b, r);
    if (r.warnings?.length) reemplazar($("#avisos"), r.warnings.map((w) => aviso("info", w.message)));
  }
  if (r) {
    const sig = beats()[indiceActual() + 1]?.id;
    if (autoavance && sig && !voz && !imagen) actual = sig;
    await cargar();
    if (autoavance && sig && !voz && !imagen) document.querySelector(`.thumb[data-id="${actual}"]`)?.scrollIntoView({ inline: "center", block: "nearest" });
  }
}

async function cambiarVoz(b, valor) {
  const r = await accion(() => api.cambiarVozEscena(id, b.id, valor || null, true), { exito: t("Cambiando la voz de esta escena. Las demás no cambian.") });
  if (r && r !== true) lanzado("audio", b, r);
  await cargar();
}

async function rehacer(b, que) {
  if (!que.narracion && !que.imagen && !que.voz) return reemplazar($("#avisos"), aviso("error", t("Elige al menos una parte para rehacer.")));
  const r = await accion(() => api.rehacerEscena(id, b.id, que), { exito: t("Rehaciendo la escena. Las demás no cambian.") });
  if (r && r !== true) lanzado(que.imagen || que.narracion ? "imagen" : "audio", b, r);
  await cargar();
}

async function regenerar(b, que, modo) {
  const fn = que === "imagen" ? () => api.regenerarImagen(id, b.id, modo) : () => api.regenerarAudio(id, b.id);
  regenerando = { beat: b.id, que };
  pintar();
  const ok = await accion(fn, { exito: `Regenerando ${que === "imagen" ? "la escena" : "la voz"} de ${b.id}` });
  if (!ok) regenerando = null;
  await cargar();
}

function pintarNodo() {
  const cont = $("#nodo");
  if (!beats().length) {
    return reemplazar(cont, h("div", { class: "empty" }, h("p", { class: "empty__text" }, t("Este proyecto todavía no tiene momentos clave.")),
      h("a", { class: "button", href: `/proyecto.html?id=${encodeURIComponent(id)}` }, t("Volver al proyecto"))));
  }
  const b = beats().find((x) => x.id === actual);
  const i = indiceActual();
  const info = infoNodo(b.id) || {};
  const ocupado = hayTrabajo();
  const reg = regenerando && regenerando.beat === b.id ? regenerando : null;
  const bloq = ocupado || !!regenerando; // un trabajo en curso (o recien lanzado) bloquea las acciones que lanzan otro
  const url = thumbUrl(b);
  const ritmo = ritmoReal(proyecto.ajustes);
  const dur = b.audio ? segundos(b.audio.duracion_real_seg / ritmo) : "~" + segundos(b.duracion_estimada_seg / ritmo);
  const audioStale = info.audio === "obsoleta" || (info.obsoleto && b.audio);
  const escStale = info.obsoleto && b.escena;
  const vozActual = b.voz?.builtin ?? "";
  const clase = FORMATOS[proyecto.ajustes.estilo.aspecto].vista;

  const area = h("textarea", { id: "narracion", rows: 5, maxlength: 600, "aria-describedby": "narr-ayuda", onkeydown: (ev) => { if ((ev.ctrlKey || ev.metaKey) && ev.key === "Enter") { ev.preventDefault(); bGuardar.click(); } } });
  area.value = b.texto_narracion;
  const conImagen = h("input", { type: "checkbox", id: "narr-imagen", disabled: bloq });
  const bGuardar = boton(t("Guardar y regenerar la voz"), { disabled: ocupado, onclick: () => guardarNarracion(b, area, bGuardar, { voz: true, imagen: conImagen.checked }) });
  const bSolo = boton(t("Guardar sin regenerar"), { clase: "button--quiet", disabled: ocupado, id: "btn-narr-solo", onclick: () => guardarNarracion(b, area, bSolo, { voz: false, imagen: conImagen.checked }) });
  const modo = h("select", { id: "modo-regen", "aria-label": t("Cómo regenerar la escena"), disabled: bloq }, h("option", { value: "llm" }, t("Con el modelo de lenguaje")), h("option", { value: "plantilla" }, t("Con la plantilla de respaldo")));
  const selVoz = h("select", { id: "voz-escena", "aria-label": t("Voz de esta escena"), disabled: bloq },
    h("option", { value: "", selected: !vozActual }, t("Voz del proyecto")),
    ordenarVoces(voces).map((v) => h("option", { value: v.id, selected: v.id === vozActual, disabled: v.requiere_modelo || null }, etiquetaVoz(v))));
  const quiere = { narracion: h("input", { type: "checkbox", id: "rh-narracion", disabled: bloq }), imagen: h("input", { type: "checkbox", id: "rh-imagen", checked: true, disabled: bloq }), voz: h("input", { type: "checkbox", id: "rh-voz", checked: true, disabled: bloq }) };
  const progreso = trabajando[b.id] ? h("p", { class: "text-small", role: "status" }, `Trabajando en esta escena: ${trabajando[b.id]}. El resto sigue editable.`) : null;
  const versiones = h("div", { id: "versiones" });

  reemplazar(cont, h("article", { class: "scene-card", "aria-labelledby": "escena-titulo" },
    h("div", { class: "scene-card__head" },
      h("div", null,
        h("h3", { id: "escena-titulo", class: "scene-card__title" }, `Escena ${i + 1} de ${beats().length}`),
        h("p", { class: "text-small text-soft" }, `${b.id} · ${b.concepto} · ${TIPO_BEAT[b.tipo] || b.tipo} · ${dur}`)),
      h("div", { class: "row" },
        boton(t("Mover"), { clase: "button--quiet", ic: "izquierda", disabled: i === 0 || bloq, "aria-label": t("Mover la escena a la izquierda"), onclick: () => mover(-1) }),
        boton(t("Mover"), { clase: "button--quiet", ic: "derecha", disabled: i === beats().length - 1 || bloq, "aria-label": t("Mover la escena a la derecha"), onclick: () => mover(1) }),
        boton(t("Borrar"), { clase: "button--quiet", ic: "borrar", disabled: bloq, onclick: borrarActual }))),
    progreso,
    h("div", { class: "scene-card__grid" },
      h("div", { class: "scene-card__visual" },
        h("figure", { class: "viewer" },
          url ? h("img", { src: url, alt: frase`Imagen de la escena ${i + 1}: ${b.texto_narracion.slice(0, 120)}`, width: b.escena.png.ancho, height: b.escena.png.alto, class: clase })
              : h("p", { class: "viewer__empty" }, t("Sin imagen todavía")),
          escStale ? h("figcaption", { class: "viewer__cap" }, icono("aviso"), t("Imagen obsoleta: cambió su spec o el estilo")) : null),
        h("div", { class: "stack" },
          h("label", { class: "text-small", for: "modo-regen" }, t("Cómo regenerar")), modo,
          boton(reg?.que === "imagen" ? t("Regenerando escena...") : t("Regenerar escena"), { ic: "refrescar", disabled: bloq, onclick: () => regenerar(b, "imagen", modo.value) }),
          reg?.que === "imagen" ? h("p", { class: "text-small", role: "status" }, t("Trabajando en esta escena. El resto sigue editable.")) : null)),
      h("div", { class: "scene-card__text" },
        h("label", { for: "narracion" }, t("Narración")),
        area,
        h("p", { id: "narr-ayuda", class: "field__help" }, t("Al guardar, solo cambia el audio de esta escena (queda obsoleto o se regenera). La imagen se conserva salvo que marques rehacerla.")),
        h("div", { id: "narr-error" }),
        h("label", { class: "choice choice--inline", for: "narr-imagen" }, conImagen, h("span", null, t("Rehacer también la imagen con la narración nueva"))),
        h("div", { class: "row" }, bGuardar, bSolo,
          h("label", { class: "choice choice--inline" }, h("input", { type: "checkbox", checked: autoavance, onchange: (e) => { autoavance = e.target.checked; } }), h("span", null, t("Pasar a la siguiente al guardar sin regenerar")))),
        h("div", { class: "voice" },
          h("h4", { class: "subhead" }, t("Voz")),
          b.audio ? h("audio", { controls: true, preload: "none", src: api.mediaUrl(id, "audio", b.id + ".wav", b.audio.sha256.slice(0, 10)), "aria-label": frase`Voz de la escena ${i + 1}` }) : h("p", { class: "text-soft" }, t("Sin voz todavía.")),
          audioStale ? h("p", { class: "text-small" }, h("span", { class: "stale-tag" }, t("Obsoleta")), " La narración o la voz cambiaron desde que se generó.") : null,
          h("div", { class: "field" }, h("label", { for: "voz-escena" }, t("Voz de esta escena")), selVoz,
            h("p", { class: "field__help" }, t("Solo cambia esta escena. «Voz del proyecto» la devuelve a la voz general."))),
          h("div", { class: "row" },
            boton(t("Cambiar voz y regenerar"), { clase: "button--quiet", ic: "refrescar", disabled: bloq, onclick: () => cambiarVoz(b, selVoz.value) }),
            boton(reg?.que === "audio" ? t("Regenerando voz...") : t("Regenerar audio"), { clase: "button--quiet", ic: "refrescar", disabled: bloq, onclick: () => regenerar(b, "audio") })),
          reg?.que === "audio" ? h("p", { class: "text-small", role: "status" }, t("Generando la voz de esta escena.")) : null),
        boton(t("Agregar escena después de esta"), { clase: "button--quiet", ic: "mas", disabled: bloq, onclick: agregarDespues }))),
    b.escena ? seccionPrompt({ id, beat: b, bloqueado: bloq, alRegenerar: () => { regenerando = { beat: b.id, que: "imagen" }; trabajando[b.id] = "en cola"; cargar(); },
      alVista: (vista) => { reemplazar(versiones, seccionVersiones({ id, beat: b, vista, bloqueado: bloq, clase, alRevertir: () => cargar() })); } }) : null,
    versiones,
    b.escena && b.audio && proyecto.ajustes.render_engine === "animated_html" ? seccionMovimiento({ id, beat: b, bloqueado: bloq }) : null,
    h("details", { class: "redo" }, h("summary", null, t("Rehacer la escena completa")),
      h("div", { class: "redo__body" },
        h("p", { class: "field__help" }, "Rehace solo esta escena, en este orden: narración, dirección e imagen, voz. Las demás no se tocan y puedes volver a la imagen anterior desde «Versiones»."),
        h("label", { class: "choice choice--inline", for: "rh-narracion" }, quiere.narracion, h("span", null, t("Reescribir la narración con el modelo de lenguaje"))),
        h("label", { class: "choice choice--inline", for: "rh-imagen" }, quiere.imagen, h("span", null, t("Rehacer la dirección y la imagen"))),
        h("label", { class: "choice choice--inline", for: "rh-voz" }, quiere.voz, h("span", null, t("Regenerar la voz"))),
        boton(t("Rehacer la escena"), { id: "btn-rehacer", ic: "refrescar", disabled: bloq, onclick: () => rehacer(b, { narracion: quiere.narracion.checked, imagen: quiere.imagen.checked, voz: quiere.voz.checked }) }))),
    h("div", { class: "spec", id: "spec" })));
  renderSpec($("#spec"), { id, beat: b, bloqueado: bloq, alCambiar: () => cargar(), alRegenerarPlantilla: () => regenerar(b, "imagen", "plantilla") });
}

function pintarAvisoVideo() {
  const cont = $("#aviso-video");
  const etapa = estado?.etapas?.find((e) => e.etapa === "assemble");
  const hace = etapa?.obsoleta && !hayTrabajo();
  if (!hace) return reemplazar(cont);
  reemplazar(cont, aviso("warn", "El video ya no refleja tus cambios. Al reensamblar solo se recalculan las escenas que cambiaron; las demás se reutilizan.",
    boton(t("Reensamblar el video"), { id: "btn-reensamblar", onclick: renderizar }),
    h("a", { class: "button button--quiet", href: `/proyecto.html?id=${encodeURIComponent(id)}` }, "Re-exportar variantes")));
}

function pintarRender() {
  const puede = !hayTrabajo() && ESTADOS_PARA_ETAPA.assemble.includes(proyecto.estado);
  const b = $("#btn-renderizar");
  b.disabled = !puede;
  b.textContent = hayTrabajo() && estado.job_activo.etapa === "assemble" ? t("Renderizando...") : t("Renderizar de nuevo");
  if (!puede && !hayTrabajo() && !$("#estado-render").textContent) $("#estado-render").textContent = t("Disponible cuando las escenas estén listas.");
}

function pintar() {
  pintarTira();
  pintarNodo();
  pintarRender();
  pintarAvisoVideo();
}

// ---------------------------------------------------------------- tiempo real
function alEvento(ev) {
  switch (ev.type) {
    case "progress":
      $("#estado-render").textContent = `${ETAPA_NOMBRE[ev.stage]}: ${ev.message} (${ev.step} de ${ev.total})`;
      if (ev.beat_id) { trabajando[ev.beat_id] = ev.message; pintarTira(); }
      break;
    case "stage_completed":
      $("#estado-render").textContent = "";
      if (ev.stage === "assemble") { reemplazar($("#estado-render"), h("a", { href: `/proyecto.html?id=${encodeURIComponent(id)}` }, t("Video listo: verlo en el proyecto"))); anunciar(t("Video renderizado")); }
      regenerando = null; recargarPronto(); break;
    case "stage_failed":
      reemplazar($("#avisos"), aviso("error", `${ETAPA_NOMBRE[ev.stage] || t("La etapa")} falló. ${mensajeError({ code: ev.code })}`));
      regenerando = null; recargarPronto(); break;
    case "stage_canceled": regenerando = null; recargarPronto(); break;
    case "scene_ready": case "scene_edited": case "scene_fallback": case "scene_stale": case "state_changed": case "stage_started": case "stage_queued": recargarPronto(); break;
  }
}

async function renderizar() {
  $("#estado-render").textContent = "";
  try { await api.lanzarEtapa(id, "ensamblar"); anunciar(t("Renderizado lanzado")); await cargar(); }
  catch (e) { reemplazar($("#avisos"), aviso("error", e.status === 409 ? t("Ya hay un trabajo en curso o el proyecto no está listo para ensamblar.") : mensajeError(e))); }
}

function atajos(ev) {
  if (ev.ctrlKey || ev.metaKey || ev.altKey) return;
  const t = ev.target;
  if (t.matches?.("input, textarea, select, [contenteditable]")) return;
  const i = indiceActual();
  if (ev.key === "[" && i > 0) seleccionar(beats()[i - 1].id, true);
  else if (ev.key === "]" && i < beats().length - 1) seleccionar(beats()[i + 1].id, true);
}

async function iniciar() {
  if (!id) return reemplazar($("#nodo"), h("div", { class: "empty" }, h("p", { class: "empty__text" }, t("Falta el proyecto.")), h("a", { class: "button", href: "/" }, t("Ir a la lista de proyectos"))));
  $("#btn-renderizar").addEventListener("click", renderizar);
  $("#tira").addEventListener("keydown", teclasTira);
  document.addEventListener("keydown", atajos);
  if (!(await cargar({ inicial: true }))) return;
  let desde = 0;
  try { const p = await api.progreso(id, 0); desde = (p.eventos || []).reduce((m, e) => Math.max(m, e.seq), 0); } catch (e) { /* sigue en vivo */ }
  seguimiento = seguir(id, { desde, onEvento: alEvento });
  window.addEventListener("pagehide", () => seguimiento.cerrar());
}

iniciar();
