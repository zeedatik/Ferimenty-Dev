// proyecto.html: cabecera, estado del pipeline en tiempo real (SSE + respaldo), momentos clave y resultado.
import * as api from "../nucleo/api.js";
import { seguir } from "../nucleo/sse.js";
import { $, h, icono, reemplazar, vaciar, aviso, boton, confirmar, dialogo, anunciar, parametro, cambiarTitulo } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import {
  infoEstado, ESTADO_ETAPA, ETAPA_NOMBRE, ETAPA_RUTA, ETAPA_AYUDA, ETAPA_VERBO, ESTADOS_PARA_ETAPA,
  TIPO_BEAT, EMOCION, FASE, segundos, duracionLarga, bytes, hora, nombreVoz,
} from "../nucleo/formato.js";
import { etiquetaDensidad } from "../nucleo/densidad.js";
import { renderGuion } from "./guion.js";

import { FORMATOS } from "../nucleo/formatos.js";
import { controlesExportacion } from "./exportaciones.js";

const id = parametro("id");
const ETIQUETA_ESFUERZO = { low: "rápido", medium: "equilibrado", high: "a fondo" };
const ETIQUETA_PROFUNDIDAD = { low: "Breve", medium: "Equilibrada", high: "A fondo" };
/** Esfuerzo efectivo: el explícito o, en proyectos anteriores a v8, el derivado de modo_guion. */
const esfuerzoDe = (a) => a.esfuerzo || (a.modo_guion === "thinking" ? "medium" : "low");
const ETAPAS = ["script", "segment", "voice", "scenes", "assemble"];
const CONEXION = {
  conectando: ["en_curso", "Conectando..."],
  en_vivo: ["hecha", "En vivo: conectada"],
  reconectando: ["en_curso", "Reconectando..."],
  sondeo: ["aviso", "Sin conexión en vivo: consultando cada pocos segundos"],
  pausado: ["pendiente", "En pausa mientras la pestaña está oculta"],
};

let proyecto = null;
let estado = null;
let renders = [];
let versionVideo = null;
let ultimoFallo = null; // {stage, code}
let seguimiento = null;
let temporizador = null;
let lineasLog = 0;

// ------------------------------------------------------------------ carga
async function cargar({ inicial = false } = {}) {
  try {
    const [p, e, r] = await Promise.all([api.obtenerProyecto(id), api.estadoProyecto(id), api.renders(id)]);
    proyecto = p; estado = e; renders = r;
    cambiarTitulo(p.nombre);
    pintar();
    reemplazar($("#avisos"));
    return true;
  } catch (err) {
    if (inicial) {
      reemplazar($("#cabecera"), h("div", { class: "empty" },
        h("h1", { class: "page-title" }, err.status === 404 ? "Proyecto no encontrado" : "No se pudo abrir el proyecto"),
        h("p", { class: "text-soft" }, mensajeError(err)),
        h("div", { class: "row" },
          boton("Reintentar", { onclick: () => cargar({ inicial: true }) }),
          h("a", { class: "button button--quiet", href: "/" }, "Volver a proyectos"))));
      $("#cabecera").setAttribute("aria-busy", "false");
    } else {
      reemplazar($("#avisos"), aviso("error", mensajeError(err), boton("Reintentar", { clase: "button--quiet", onclick: () => cargar() })));
    }
    return false;
  }
}

function recargarPronto() {
  clearTimeout(temporizador);
  temporizador = setTimeout(() => cargar(), 350);
}

// ------------------------------------------------------------------ cabecera
function pintarCabecera() {
  const a = proyecto.ajustes;
  const activo = !!estado.job_activo;
  const meta = [
    duracionLarga(proyecto.duracion_objetivo_seg),
    a.estilo.preset + " · " + a.estilo.aspecto,
    etiquetaDensidad(a, proyecto.duracion_objetivo_seg),
    "voz " + nombreVoz(a.voz),
    "guion " + ETIQUETA_ESFUERZO[esfuerzoDe(a)],
    ...(a.profundidad_historia ? ["historia " + ETIQUETA_PROFUNDIDAD[a.profundidad_historia].toLowerCase()] : []),
    "umbral " + String(a.umbral_aprobacion_guion).replace(".", ","),
  ];
  const info = infoEstado(proyecto.estado);
  const acciones = h("div", { class: "row head-actions" },
    puedeAutomatico() ? boton("Correr todo automático", { disabled: activo, onclick: correrAutomatico }) : null,
    proyecto.beats.length ? h("a", { class: "button button--quiet", href: `/editor.html?id=${encodeURIComponent(id)}` }, "Editor de escenas") : null,
    boton("Editar detalles", { clase: "button--quiet", disabled: activo, onclick: editarDetalles }),
    boton("Borrar", { clase: "button--quiet", ic: "borrar", disabled: activo, onclick: borrar }));
  reemplazar($("#cabecera"),
    h("div", { class: "project-head" },
      h("div", { class: "project-head__main" },
        h("h1", { class: "page-title" }, proyecto.nombre),
        h("p", { class: "lead lead--clamp" }, proyecto.prompt_inicial),
        h("p", { class: "text-small text-soft" }, meta.join(" · "))),
      h("span", { class: "badge badge--" + proyecto.estado.toLowerCase() }, icono(info.glifo), h("span", null, info.texto))),
    acciones);
  $("#cabecera").setAttribute("aria-busy", "false");
}

const puedeAutomatico = () => ["BORRADOR", "GUION_GENERADO", "GUION_APROBADO", "SEGMENTADO", "AUDIO_LISTO", "IMAGENES_LISTAS"].includes(proyecto.estado);

async function correrAutomatico() {
  try {
    await api.correrAutomatico(id, false);
    anunciar("Pipeline automático lanzado");
    await cargar();
  } catch (e) { mostrarError(e); }
}

async function borrar() {
  const si = await confirmar({ titulo: "Borrar proyecto", texto: `Se borrará «${proyecto.nombre}» con todo su contenido. No se puede deshacer.`, aceptar: "Borrar" });
  if (!si) return;
  try { await api.borrarProyecto(id); location.href = "/"; }
  catch (e) { mostrarError(e, e.status === 409 ? "Cancela primero la ejecución en curso." : null); }
}

function editarDetalles() {
  const a = proyecto.ajustes;
  const campo = (idc, etiqueta, valor, extra = {}) => h("div", { class: "field" }, h("label", { for: idc }, etiqueta), h("input", { id: idc, value: valor, ...extra }));
  const form = h("form", { class: "form" },
    h("div", { id: "ed-errores" }),
    campo("e-nombre", "Nombre", proyecto.nombre, { type: "text", maxlength: 120, required: true }),
    h("div", { class: "field" }, h("label", { for: "e-prompt" }, "Tu idea"), h("textarea", { id: "e-prompt", rows: 3, maxlength: 2000 }, proyecto.prompt_inicial)),
    h("div", { class: "field" },
      h("label", { for: "e-profundidad" }, "Profundidad de la historia"),
      h("select", { id: "e-profundidad", "aria-describedby": "e-profundidad-ayuda" },
        a.profundidad_historia ? null : h("option", { value: "", hidden: true, selected: true }, "Ajuste anterior"),
        ...Object.entries(ETIQUETA_PROFUNDIDAD).map(([value, label]) =>
          h("option", { value, selected: a.profundidad_historia === value }, label))),
      h("p", { id: "e-profundidad-ayuda", class: "field__help" }, "Se aplica la próxima vez que generes el guion.")),
    campo("e-umbral", "Umbral de aprobación del crítico (5 a 10)", a.umbral_aprobacion_guion, { type: "number", min: 5, max: 10, step: 0.1 }),
    campo("e-partes", "Partes del video (1 a 10)", a.partes_video, { type: "number", min: 1, max: 10 }),
    h("label", { class: "choice" }, h("input", { type: "checkbox", id: "e-subs", checked: a.incluir_subtitulos }), h("span", null, "Quemar subtítulos en el video")),
    h("div", { class: "row dialog__actions" },
      h("button", { class: "button", type: "submit" }, "Guardar"),
      h("button", { class: "button button--quiet", type: "button", id: "e-cancelar" }, "Cancelar")));
  const dlg = dialogo("Editar detalles", form);
  $("#e-cancelar", dlg).addEventListener("click", () => dlg.close());
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const nombre = $("#e-nombre", dlg).value.trim();
    const umbral = Number($("#e-umbral", dlg).value);
    const partes = Number($("#e-partes", dlg).value);
    if (!nombre || !(umbral >= 5 && umbral <= 10) || !(partes >= 1 && partes <= 10)) {
      return reemplazar($("#ed-errores", dlg), aviso("error", "Revisa el nombre, el umbral (5 a 10) y las partes (1 a 10)."));
    }
    try {
      await api.actualizarProyecto(id, {
        nombre, prompt_inicial: $("#e-prompt", dlg).value.trim(),
        ajustes: { ...a, profundidad_historia: $("#e-profundidad", dlg).value || null,
          umbral_aprobacion_guion: umbral, partes_video: partes, incluir_subtitulos: $("#e-subs", dlg).checked },
      }, proyecto.version);
      dlg.close();
      anunciar("Detalles guardados");
      await cargar();
    } catch (e) { reemplazar($("#ed-errores", dlg), aviso("error", mensajeError(e))); }
  });
}

function mostrarError(e, texto) {
  reemplazar($("#avisos"), aviso("error", texto || mensajeError(e),
    boton("Actualizar estado", { clase: "button--quiet", onclick: () => cargar() })));
}

// ------------------------------------------------------------------ pila de etapas
async function lanzar(etapa) {
  try {
    await api.lanzarEtapa(id, ETAPA_RUTA[etapa]);
    anunciar(`${ETAPA_NOMBRE[etapa]}: lanzada`);
    reemplazar($("#avisos"));
    await cargar();
  } catch (e) {
    mostrarError(e, e.status === 409 && e.code === "STAGE_RUNNING" ? "Ya hay un trabajo en curso. Mira el registro o cancélalo." : null);
    await cargar();
  }
}

async function reabrir(etapa) {
  const si = await confirmar({ titulo: `Reabrir desde ${ETAPA_NOMBRE[etapa].toLowerCase()}`, texto: "Lo que depende de esta etapa quedará marcado como obsoleto (no se borra) y tendrás que volver a generarlo.", aceptar: "Reabrir" });
  if (!si) return;
  try { await api.reabrir(id, etapa); anunciar("Etapa reabierta"); await cargar(); } catch (e) { mostrarError(e); }
}

function tarjeta(et, i) {
  const activo = !!estado.job_activo;
  const e = ESTADO_ETAPA[et.estado] || ESTADO_ETAPA.pendiente;
  const puede = !activo && ESTADOS_PARA_ETAPA[et.etapa].includes(proyecto.estado);
  const hecha = et.estado === "hecha";
  let verbo = ETAPA_VERBO[et.etapa];
  if (et.etapa === "script" && proyecto.guion.versiones.length) verbo = "Pedir otra reescritura";
  else if (et.etapa === "assemble" && hecha) verbo = "Renderizar de nuevo";
  else if (et.estado === "fallida") verbo = "Reintentar";
  else if (hecha && et.etapa !== "script") verbo = "Regenerar";
  const progreso = et.progreso;
  return h("li", { class: `stage stage--${et.estado}${et.obsoleta ? " stage--stale" : ""}`, "data-etapa": et.etapa, "aria-current": et.estado === "en_curso" ? "step" : null },
    h("div", { class: "stage__glyph" }, icono(e.glifo)),
    h("div", { class: "stage__body" },
      h("h3", { class: "stage__name" }, h("span", { class: "stage__num" }, `${i + 1} `), ETAPA_NOMBRE[et.etapa]),
      h("p", { class: "stage__state" }, h("span", { class: "stage__status" }, e.texto), et.detalle && et.estado !== "fallida" ? h("span", { class: "text-soft" }, " · " + et.detalle) : null,
        et.obsoleta ? h("span", { class: "stale-tag" }, "Obsoleta") : null),
      et.estado === "en_curso" ? h("div", { class: "stage__progress" },
        h("progress", { class: "bar bar--light", max: progreso?.total || 100, value: progreso ? progreso.paso : 0, "aria-label": `Progreso de ${ETAPA_NOMBRE[et.etapa]}` }),
        h("span", { class: "text-small" }, progreso ? `paso ${progreso.paso} de ${progreso.total}` : "Preparando...")) : null,
      et.estado === "fallida" ? h("p", { class: "stage__error" }, ultimoFallo && ultimoFallo.stage === et.etapa ? mensajeError({ code: ultimoFallo.code }) : "Esta etapa falló. Revisa el registro y vuelve a intentarlo.") : null,
      !hecha && et.estado !== "fallida" ? h("p", { class: "text-small text-soft" }, ETAPA_AYUDA[et.etapa]) : null),
    h("div", { class: "stage__actions" },
      boton(et.estado === "en_curso" ? "En curso..." : verbo, { clase: hecha && !et.obsoleta ? "button--quiet" : "", disabled: !puede, onclick: () => lanzar(et.etapa) }),
      hecha && !activo && et.etapa !== "assemble" ? boton("Reabrir desde aquí", { clase: "button--text", onclick: () => reabrir(et.etapa) }) : null));
}

function pintarEtapas() {
  reemplazar($("#etapas"), estado.etapas.map(tarjeta));
}

// ------------------------------------------------------------------ panel de progreso y log
function lineaLog(ev) {
  const t = hora(ev.ts);
  const et = ETAPA_NOMBRE[ev.stage]?.toLowerCase() || "";
  switch (ev.type) {
    case "stage_queued": return `[${et}] en cola`;
    case "stage_started": return `[${et}] iniciada`;
    case "progress": return `[${et}] ${ev.message} [${ev.step}/${ev.total}]${ev.tok_s ? ` · ${ev.tok_s} tok/s` : ""}`;
    case "warning": return `[${et}] aviso: ${ev.message}`;
    case "scene_ready": return `[escenas] ${ev.beat_id} lista (${ev.origin}, ${ev.attempts} intento${ev.attempts === 1 ? "" : "s"})`;
    case "scene_fallback": return `[escenas] ${ev.beat_id} con plantilla de respaldo`;
    case "scene_stale": return `[escenas] ${ev.beat_id} obsoleta`;
    case "script_version": return `[guion] versión ${ev.version}${ev.score != null ? ` · score ${ev.score}` : ""}`;
    case "stage_completed": return `[${et}] completada`;
    case "stage_failed": return `[${et}] error: ${mensajeError({ code: ev.code })}`;
    case "stage_canceled": return `[${et}] cancelada`;
    case "state_changed": return `[estado] ${infoEstado(ev.from).texto} -> ${infoEstado(ev.to).texto}`;
    default: return `[${ev.type}]`;
  }
}

function anexarLog(ev) {
  const log = $("#log");
  const cerca = log.scrollHeight - log.scrollTop - log.clientHeight < 40;
  log.append(h("div", { class: "log__line" + (ev.type === "stage_failed" ? " log__line--error" : "") }, h("span", { class: "log__time" }, hora(ev.ts)), " ", lineaLog(ev)));
  if (++lineasLog > 300) { log.firstChild.remove(); lineasLog--; }
  if (cerca) log.scrollTop = log.scrollHeight;
  $("#panel").hidden = false;
}

function pintarPanel() {
  const activo = !!estado.job_activo;
  $("#btn-cancelar").hidden = !activo;
  const barra = $("#barra");
  barra.hidden = !activo;
  if (!activo) $("#panel-mensaje").textContent = "";
}

function alEvento(ev) {
  anexarLog(ev);
  switch (ev.type) {
    case "progress": {
      $("#barra").hidden = false; $("#btn-cancelar").hidden = false;
      $("#barra").value = ev.percent;
      $("#panel-mensaje").textContent = `${ETAPA_NOMBRE[ev.stage]}: ${ev.message} (${ev.step} de ${ev.total})`;
      const li = document.querySelector(`.stage[data-etapa="${ev.stage}"] progress`);
      if (li) { li.max = ev.total; li.value = ev.step; li.nextElementSibling.textContent = `paso ${ev.step} de ${ev.total}`; }
      break;
    }
    case "stage_started": anunciar(`${ETAPA_NOMBRE[ev.stage]} en curso`); recargarPronto(); break;
    case "stage_completed": anunciar(`${ETAPA_NOMBRE[ev.stage]} completada`); recargarPronto(); break;
    case "stage_failed": ultimoFallo = { stage: ev.stage, code: ev.code }; anunciar(`${ETAPA_NOMBRE[ev.stage]} falló`); recargarPronto(); break;
    case "stage_canceled": anunciar(`${ETAPA_NOMBRE[ev.stage]} cancelada`); recargarPronto(); break;
    case "warning": anunciar("Aviso: " + ev.message); break;
    case "stage_queued": case "state_changed": case "script_version": case "scene_ready": case "scene_fallback": case "scene_stale": recargarPronto(); break;
  }
}

function alConexion(modo) {
  const [glifo, texto] = CONEXION[modo] || CONEXION.conectando;
  reemplazar($("#conexion"), icono(glifo), h("span", null, texto));
  if (modo === "reconectando" || modo === "sondeo") anunciar(texto);
  if (modo === "en_vivo") recargarPronto(); // reconciliar: la API es la fuente de verdad
}

// ------------------------------------------------------------------ momentos clave
function pintarMomentos() {
  const sec = $("#seccion-momentos");
  sec.hidden = !proyecto.beats.length;
  if (!proyecto.beats.length) return;
  $("#enlace-editor").setAttribute("href", `/editor.html?id=${encodeURIComponent(id)}`);
  const real = proyecto.beats.every((b) => b.audio);
  const total = proyecto.beats.reduce((s, b) => s + (real ? b.audio.duracion_real_seg : b.duracion_estimada_seg), 0);
  $("#momentos-resumen").textContent = `${proyecto.beats.length} momentos clave · duración ${real ? "real" : "estimada"} ${segundos(total)}`;
  reemplazar($("#personajes"), proyecto.personajes.length ? h("div", { class: "cast" },
    h("h3", { class: "subhead" }, "Personajes"),
    h("ul", { class: "cast__list", role: "list" }, proyecto.personajes.map((c) => h("li", null, h("strong", null, c.nombre), h("span", { class: "text-soft" }, " · " + c.descripcion))))) : null);
  reemplazar($("#momentos"), proyecto.beats.map((b) => {
    const e = estado.nodos.find((n) => n.id === b.id);
    return h("li", { class: "moment" },
      h("div", { class: "moment__head" }, h("span", { class: "mono" }, b.id), h("strong", null, b.concepto),
        e?.obsoleto ? h("span", { class: "stale-tag" }, "Obsoleto") : null),
      h("p", { class: "moment__text" }, b.texto_narracion),
      h("p", { class: "text-small text-soft" }, [TIPO_BEAT[b.tipo] || b.tipo, EMOCION[b.emocion] || b.emocion, FASE[b.fase] || b.fase, b.audio ? segundos(b.audio.duracion_real_seg) : "~" + segundos(b.duracion_estimada_seg)].join(" · ")));
  }));
}

// ------------------------------------------------------------------ resultado
function versionesVideo() {
  const mapa = new Map();
  for (const r of renders) {
    const m = /^video_v(\d+)(?:_p(\d+))?\.mp4$/.exec(r.nombre);
    if (!m) continue;
    const v = Number(m[1]);
    (mapa.get(v) || mapa.set(v, []).get(v)).push({ ...r, parte: m[2] ? Number(m[2]) : 1 });
  }
  return [...mapa.entries()].sort((a, b) => a[0] - b[0]).map(([v, partes]) => ({ v, partes: partes.sort((a, b) => a.parte - b.parte) }));
}

function pintarResultado() {
  const sec = $("#seccion-resultado");
  const vids = versionesVideo();
  const conPng = proyecto.beats.flatMap((b) => {
    const primary = b.escena?.png;
    const after = b.visual_split?.scene_after?.png;
    return [
      ...(primary ? [{ png: primary, file: b.id + ".png", text: b.visual_split?.before || b.texto_narracion }] : []),
      ...(after ? [{ png: after, file: after.ruta.slice(after.ruta.lastIndexOf("/") + 1), text: b.visual_split.after }] : []),
    ];
  });
  sec.hidden = !vids.length && !conPng.length;
  if (sec.hidden) return;
  const cont = $("#resultado");
  const elegida = vids.find((x) => x.v === versionVideo) || vids.at(-1);
  const partes = [];
  if (elegida) {
    const principal = elegida.partes[0];
    partes.push(h("div", { class: "result-video" },
      h("div", { class: "viewer viewer--light" }, h("video", { controls: true, preload: "metadata", src: principal.url, "aria-label": `Video ${proyecto.nombre}, versión ${elegida.v}`, class: FORMATOS[proyecto.ajustes.estilo.aspecto].vista })),
      h("div", { class: "result-video__side" },
        h("p", null, h("span", { class: "ai-label" }, "Generado con IA")),
        h("p", { class: "text-small text-soft" }, "Este video usa voz sintética. No lo presentes como una grabación real."),
        h("ul", { class: "downloads", role: "list" }, elegida.partes.map((p) => h("li", null,
          h("a", { class: "button", href: p.url, download: p.nombre }, icono("descarga"), h("span", null, `Descargar MP4 maestro${elegida.partes.length > 1 ? " parte " + p.parte : ""} · ${bytes(p.bytes)}`))))),
        vids.length > 1 ? h("div", { class: "versions" }, h("h3", { class: "subhead" }, "Versiones"),
          h("div", { class: "row" }, vids.map((x) => h("button", { type: "button", class: "button button--quiet", "aria-pressed": x.v === elegida.v ? "true" : "false", onclick: () => { versionVideo = x.v; pintarResultado(); } }, "v" + x.v)))) : null)));
  }
  const imagenesListas = estado.etapas.some((e) => e.etapa === "scenes" && e.estado === "hecha");
  const fuentesListas = proyecto.beats.length && proyecto.beats.every((b) =>
    b.audio && b.escena?.png && (!b.visual_split || b.visual_split.scene_after?.png || imagenesListas));
  if (vids.length || fuentesListas) {
    partes.push(controlesExportacion(proyecto, renders, !!estado.job_activo, cargar));
  }
  if (conPng.length) {
    const aspecto = FORMATOS[proyecto.ajustes.estilo.aspecto].vista;
    partes.push(h("div", { class: "pngs" },
      h("h3", { class: "subhead" }, `${conPng.length} PNG · ${proyecto.beats.length} momentos clave`),
      h("ul", { class: "png-grid", role: "list" }, conPng.map(({ png, file, text }) => {
        const url = api.mediaUrl(id, "png", file, png.sha256.slice(0, 10));
        return h("li", { class: "png" },
          h("img", { src: url, alt: text.length > 80 ? text.slice(0, 77) + "..." : text, width: png.ancho, height: png.alto, loading: "lazy", class: aspecto }),
          h("a", { class: "text-link", href: api.mediaUrl(id, "png", file), download: file }, icono("descarga"), h("span", null, `Descargar ${file}`)));
      }))));
  }
  reemplazar(cont, partes);
}

// ------------------------------------------------------------------ todo
function pintar() {
  pintarCabecera();
  pintarEtapas();
  pintarPanel();
  renderGuion($("#guion"), proyecto, estado, { aprobar: aprobarVersion, reescribir: () => lanzar("script"), generar: () => lanzar("script"), reextraer: reextraerMemoria });
  pintarMomentos();
  pintarResultado();
}

async function reextraerMemoria(version) {
  try { await api.refrescarMemoria(id, version); anunciar("Extrayendo la memoria del guion"); await cargar(); }
  catch (e) { mostrarError(e); }
}

async function aprobarVersion(version) {
  try { await api.aprobarGuion(id, version); anunciar(`Versión ${version} aprobada`); await cargar(); }
  catch (e) { mostrarError(e); await cargar(); }
}

async function iniciar() {
  if (!id) {
    reemplazar($("#cabecera"), h("div", { class: "empty" }, h("h1", { class: "page-title" }, "Falta el proyecto"), h("a", { class: "button", href: "/" }, "Ir a la lista de proyectos")));
    return;
  }
  reemplazar($("#conexion"), icono("en_curso"), h("span", null, "Conectando..."));
  if (!(await cargar({ inicial: true }))) return;
  $("#btn-cancelar").addEventListener("click", async () => { try { await api.cancelar(id); anunciar("Cancelando"); } catch (e) { mostrarError(e); } });
  // Re-adjuntar al recargar: rellena el registro con lo ya ocurrido y sigue desde ahi.
  let desde = 0;
  try {
    const previo = await api.progreso(id, 0);
    for (const ev of previo.eventos || []) {
      if (ev.type === "stage_failed") ultimoFallo = { stage: ev.stage, code: ev.code };
      anexarLog(ev); desde = Math.max(desde, ev.seq);
    }
    const ult = [...(previo.eventos || [])].reverse().find((e) => e.type === "progress");
    if (estado.job_activo && ult) {
      $("#barra").hidden = false; $("#barra").value = ult.percent;
      $("#panel-mensaje").textContent = `${ETAPA_NOMBRE[ult.stage]}: ${ult.message} (${ult.step} de ${ult.total})`;
    }
    $("#log").scrollTop = $("#log").scrollHeight;
    pintarEtapas();
  } catch (e) { /* el seguimiento en vivo seguira intentandolo */ }
  seguimiento = seguir(id, { desde, onEvento: alEvento, onConexion: alConexion });
  window.addEventListener("pagehide", () => seguimiento.cerrar());
}

iniciar();
