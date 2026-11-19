// editor.html: tira de miniaturas, edicion por escena/nodo, regeneracion de escena y de audio.
import * as api from "../nucleo/api.js";
import { seguir } from "../nucleo/sse.js";
import { $, h, icono, reemplazar, aviso, boton, confirmar, dialogo, anunciar, parametro, cambiarTitulo } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { segundos, ETAPA_NOMBRE, ESTADOS_PARA_ETAPA, TIPO_BEAT } from "../nucleo/formato.js";
import { renderSpec } from "./escena-json.js";

import { FORMATOS } from "../nucleo/formatos.js";

const id = parametro("id");
let proyecto = null;
let estado = null;
let actual = (location.hash || "").replace("#", "") || null;
let regenerando = null; // {beat, que}
let autoavance = true;
let seguimiento = null;
let temporizador = null;

const beats = () => proyecto.beats;
const indiceActual = () => Math.max(0, beats().findIndex((b) => b.id === actual));
const infoNodo = (bid) => estado.nodos.find((n) => n.id === bid);
const hayTrabajo = () => !!estado?.job_activo;
const thumbUrl = (b) => (b.escena?.png ? api.mediaUrl(id, "png", b.id + ".png", b.escena.png.sha256.slice(0, 10)) : null);

async function cargar({ inicial = false } = {}) {
  try {
    const [p, e] = await Promise.all([api.obtenerProyecto(id), api.estadoProyecto(id)]);
    proyecto = p; estado = e;
    if (!beats().find((b) => b.id === actual)) actual = beats()[0]?.id ?? null;
    if (regenerando && !e.job_activo) regenerando = null;
    cambiarTitulo("Editor · " + p.nombre);
    $("#titulo").textContent = "Editor de escenas";
    $("#subtitulo").textContent = p.nombre;
    $("#volver").setAttribute("href", `/proyecto.html?id=${encodeURIComponent(id)}`);
    reemplazar($("#avisos"));
    pintar();
    return true;
  } catch (e) {
    const cont = $("#nodo");
    const nodoAviso = aviso("error", e.status === 404 ? "No se encontró el proyecto." : mensajeError(e), boton("Reintentar", { clase: "button--quiet", onclick: () => cargar({ inicial }) }));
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
        url ? h("img", { src: url, alt: "", width: 54, height: 96, loading: "lazy" }) : h("span", { class: "thumb__empty" }, "Sin imagen"),
        h("span", { class: "thumb__label" }, h("span", { class: "mono" }, String(i + 1)), info?.obsoleto ? h("span", { class: "stale-tag" }, "Obsoleta") : null)));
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
  if (await accion(() => api.reordenarNodos(id, orden), { exito: `Escena movida a la posición ${j + 1} de ${orden.length}` })) { await cargar(); document.querySelector(`.thumb[data-id="${actual}"]`)?.focus(); }
}

async function borrarActual() {
  const b = beats().find((x) => x.id === actual);
  if (!(await confirmar({ titulo: "Borrar escena", texto: `Se borrará la escena ${indiceActual() + 1} («${b.concepto}») con su voz e imagen. El resto no cambia.`, aceptar: "Borrar" }))) return;
  const sig = beats()[indiceActual() + 1]?.id ?? beats()[indiceActual() - 1]?.id ?? null;
  if (await accion(() => api.borrarNodo(id, b.id), { exito: "Escena borrada" })) { actual = sig; await cargar(); }
}

function agregarDespues() {
  const form = h("form", { class: "form" },
    h("div", { id: "ag-errores" }),
    h("div", { class: "field" }, h("label", { for: "ag-texto" }, "Narración de la nueva escena"), h("textarea", { id: "ag-texto", rows: 4, required: true })),
    h("div", { class: "field" }, h("label", { for: "ag-concepto" }, "Concepto (opcional, hasta 8 palabras)"), h("input", { id: "ag-concepto", type: "text", maxlength: 80 })),
    h("div", { class: "row dialog__actions" }, h("button", { class: "button", type: "submit" }, "Agregar"), h("button", { class: "button button--quiet", type: "button", id: "ag-cancelar" }, "Cancelar")));
  const dlg = dialogo("Agregar escena después de esta", form);
  $("#ag-cancelar", dlg).addEventListener("click", () => dlg.close());
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const texto = $("#ag-texto", dlg).value.trim();
    if (!texto) return reemplazar($("#ag-errores", dlg), aviso("error", "Escribe la narración."));
    try {
      const r = await api.agregarNodo(id, { texto_narracion: texto, concepto: $("#ag-concepto", dlg).value.trim() || undefined, despues_de: actual });
      dlg.close(); actual = r.id; anunciar("Escena agregada"); await cargar();
    } catch (e) { reemplazar($("#ag-errores", dlg), aviso("error", mensajeError(e))); }
  });
}

async function guardarNarracion(b, area, btn) {
  const texto = area.value.trim();
  if (!texto) return reemplazar($("#narr-error"), aviso("error", "La narración no puede estar vacía."));
  reemplazar($("#narr-error"));
  if (texto === b.texto_narracion) return anunciar("Sin cambios");
  btn.disabled = true; btn.querySelector("span").textContent = "Guardando...";
  const ok = await accion(() => api.editarNodo(id, b.id, { texto_narracion: texto }), { exito: "Narración guardada. La voz y la escena quedaron marcadas como obsoletas." });
  if (ok) {
    const sig = beats()[indiceActual() + 1]?.id;
    if (autoavance && sig) actual = sig;
    await cargar();
    if (autoavance && sig) document.querySelector(`.thumb[data-id="${actual}"]`)?.scrollIntoView({ inline: "center", block: "nearest" });
  }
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
    return reemplazar(cont, h("div", { class: "empty" }, h("p", { class: "empty__text" }, "Este proyecto todavía no tiene momentos clave."),
      h("a", { class: "button", href: `/proyecto.html?id=${encodeURIComponent(id)}` }, "Volver al proyecto")));
  }
  const b = beats().find((x) => x.id === actual);
  const i = indiceActual();
  const info = infoNodo(b.id) || {};
  const ocupado = hayTrabajo();
  const reg = regenerando && regenerando.beat === b.id ? regenerando : null;
  const bloq = ocupado || !!regenerando; // un trabajo en curso (o recien lanzado) bloquea las acciones que lanzan otro
  const url = thumbUrl(b);
  const dur = b.audio ? segundos(b.audio.duracion_real_seg) : "~" + segundos(b.duracion_estimada_seg);
  const audioStale = info.audio === "obsoleta" || (info.obsoleto && b.audio);
  const escStale = info.obsoleto && b.escena;

  const area = h("textarea", { id: "narracion", rows: 5, maxlength: 600, "aria-describedby": "narr-ayuda", onkeydown: (ev) => { if ((ev.ctrlKey || ev.metaKey) && ev.key === "Enter") { ev.preventDefault(); bGuardar.click(); } } });
  area.value = b.texto_narracion;
  const bGuardar = boton("Guardar narración", { disabled: ocupado, onclick: () => guardarNarracion(b, area, bGuardar) });
  const modo = h("select", { id: "modo-regen", "aria-label": "Cómo regenerar la escena", disabled: bloq }, h("option", { value: "llm" }, "Con el modelo de lenguaje"), h("option", { value: "plantilla" }, "Con la plantilla de respaldo"));

  reemplazar(cont, h("article", { class: "scene-card", "aria-labelledby": "escena-titulo" },
    h("div", { class: "scene-card__head" },
      h("div", null,
        h("h3", { id: "escena-titulo", class: "scene-card__title" }, `Escena ${i + 1} de ${beats().length}`),
        h("p", { class: "text-small text-soft" }, `${b.id} · ${b.concepto} · ${TIPO_BEAT[b.tipo] || b.tipo} · ${dur}`)),
      h("div", { class: "row" },
        boton("Mover", { clase: "button--quiet", ic: "izquierda", disabled: i === 0 || bloq, "aria-label": "Mover la escena a la izquierda", onclick: () => mover(-1) }),
        boton("Mover", { clase: "button--quiet", ic: "derecha", disabled: i === beats().length - 1 || bloq, "aria-label": "Mover la escena a la derecha", onclick: () => mover(1) }),
        boton("Borrar", { clase: "button--quiet", ic: "borrar", disabled: bloq, onclick: borrarActual }))),
    h("div", { class: "scene-card__grid" },
      h("div", { class: "scene-card__visual" },
        h("figure", { class: "viewer" },
          url ? h("img", { src: url, alt: `Imagen de la escena ${i + 1}: ${b.texto_narracion.slice(0, 120)}`, width: b.escena.png.ancho, height: b.escena.png.alto, class: FORMATOS[proyecto.ajustes.estilo.aspecto].vista })
              : h("p", { class: "viewer__empty" }, "Sin imagen todavía"),
          escStale ? h("figcaption", { class: "viewer__cap" }, icono("aviso"), "Imagen obsoleta: la narración cambió") : null),
        h("div", { class: "stack" },
          h("label", { class: "text-small", for: "modo-regen" }, "Cómo regenerar"), modo,
          boton(reg?.que === "imagen" ? "Regenerando escena..." : "Regenerar escena", { ic: "refrescar", disabled: bloq, onclick: () => regenerar(b, "imagen", modo.value) }),
          reg?.que === "imagen" ? h("p", { class: "text-small", role: "status" }, "Trabajando en esta escena. El resto sigue editable.") : null)),
      h("div", { class: "scene-card__text" },
        h("label", { for: "narracion" }, "Narración"),
        area,
        h("p", { id: "narr-ayuda", class: "field__help" }, "Al guardar, la voz y la imagen de esta escena quedan marcadas como obsoletas."),
        h("div", { id: "narr-error" }),
        h("div", { class: "row" }, bGuardar,
          h("label", { class: "choice choice--inline" }, h("input", { type: "checkbox", checked: autoavance, onchange: (e) => { autoavance = e.target.checked; } }), h("span", null, "Pasar a la siguiente al guardar"))),
        h("div", { class: "voice" },
          h("h4", { class: "subhead" }, "Voz"),
          b.audio ? h("audio", { controls: true, preload: "none", src: api.mediaUrl(id, "audio", b.id + ".wav", b.audio.sha256.slice(0, 10)), "aria-label": `Voz de la escena ${i + 1}` }) : h("p", { class: "text-soft" }, "Sin voz todavía."),
          audioStale ? h("p", { class: "text-small" }, h("span", { class: "stale-tag" }, "Obsoleta"), " La narración cambió desde que se generó.") : null,
          boton(reg?.que === "audio" ? "Regenerando voz..." : "Regenerar audio", { clase: "button--quiet", ic: "refrescar", disabled: bloq, onclick: () => regenerar(b, "audio") }),
          reg?.que === "audio" ? h("p", { class: "text-small", role: "status" }, "Generando la voz de esta escena.") : null),
        boton("Agregar escena después de esta", { clase: "button--quiet", ic: "mas", disabled: bloq, onclick: agregarDespues }))),
    h("div", { class: "spec", id: "spec" })));
  renderSpec($("#spec"), { id, beat: b, bloqueado: bloq, alCambiar: () => cargar(), alRegenerarPlantilla: () => regenerar(b, "imagen", "plantilla") });
}

function pintarRender() {
  const puede = !hayTrabajo() && ESTADOS_PARA_ETAPA.assemble.includes(proyecto.estado);
  const b = $("#btn-renderizar");
  b.disabled = !puede;
  b.textContent = hayTrabajo() && estado.job_activo.etapa === "assemble" ? "Renderizando..." : "Renderizar de nuevo";
  if (!puede && !hayTrabajo() && !$("#estado-render").textContent) $("#estado-render").textContent = "Disponible cuando las escenas estén listas.";
}

function pintar() {
  pintarTira();
  pintarNodo();
  pintarRender();
}

// ---------------------------------------------------------------- tiempo real
function alEvento(ev) {
  switch (ev.type) {
    case "progress":
      $("#estado-render").textContent = `${ETAPA_NOMBRE[ev.stage]}: ${ev.message} (${ev.step} de ${ev.total})`;
      break;
    case "stage_completed":
      $("#estado-render").textContent = "";
      if (ev.stage === "assemble") { reemplazar($("#estado-render"), h("a", { href: `/proyecto.html?id=${encodeURIComponent(id)}` }, "Video listo: verlo en el proyecto")); anunciar("Video renderizado"); }
      regenerando = null; recargarPronto(); break;
    case "stage_failed":
      reemplazar($("#avisos"), aviso("error", `${ETAPA_NOMBRE[ev.stage] || "La etapa"} falló. ${mensajeError({ code: ev.code })}`));
      regenerando = null; recargarPronto(); break;
    case "stage_canceled": regenerando = null; recargarPronto(); break;
    case "scene_ready": case "scene_fallback": case "scene_stale": case "state_changed": case "stage_started": case "stage_queued": recargarPronto(); break;
  }
}

async function renderizar() {
  $("#estado-render").textContent = "";
  try { await api.lanzarEtapa(id, "ensamblar"); anunciar("Renderizado lanzado"); await cargar(); }
  catch (e) { reemplazar($("#avisos"), aviso("error", e.status === 409 ? "Ya hay un trabajo en curso o el proyecto no está listo para ensamblar." : mensajeError(e))); }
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
  if (!id) return reemplazar($("#nodo"), h("div", { class: "empty" }, h("p", { class: "empty__text" }, "Falta el proyecto."), h("a", { class: "button", href: "/" }, "Ir a la lista de proyectos")));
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
