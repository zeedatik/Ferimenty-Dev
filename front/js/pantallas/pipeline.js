import { t, frase } from "../nucleo/idioma.js";
// proyecto.html: cabecera, estado del pipeline en tiempo real (SSE + respaldo), momentos clave y resultado.
import { pintarMejorar } from "./mejorar.js";
import * as api from "../nucleo/api.js";
import { seguir } from "../nucleo/sse.js";
import { $, h, icono, reemplazar, vaciar, aviso, boton, confirmar, dialogo, anunciar, parametro, cambiarTitulo } from "../nucleo/dom.js";
import { mensajeError, esCuotaAgotada } from "../nucleo/errores.js";
import { botonVerPlanes } from "../nucleo/cuenta.js";
import {
  infoEstado, ESTADO_ETAPA, ETAPA_NOMBRE, ETAPA_RUTA, ETAPA_AYUDA, ETAPA_VERBO, ESTADOS_PARA_ETAPA,
  TIPO_BEAT, EMOCION, FASE, segundos, duracionLarga, bytes, hora, nombreVoz,
} from "../nucleo/formato.js";
import { etiquetaDensidad, densidadApi, MIN_DURACION, MAX_DURACION, VELOCIDADES, etiquetaVelocidad, ritmoReal } from "../nucleo/densidad.js";
import { MOTOR_3D, valorMotor, ajustesMotor, aplicar3d, cuandoSeRenueva } from "../nucleo/animacion.js";
import { renderGuion } from "./guion.js";

import { FORMATOS, resolucionValida } from "../nucleo/formatos.js";
import { configurar as configurarExportacion, controlesExportacion } from "./exportaciones.js";
import { panelPublicacion } from "./publicacion.js";
import { barraIdiomas, crearVersion, recordarVersion, versionElegida } from "./idiomas.js";
import { miniaturaAmpliable } from "../nucleo/ampliar.js";
import { nombreArchivo } from "../nucleo/formato.js";

// La versión abierta: cambia al elegir otro idioma, sin salir de la página.
const pedido = parametro("id");
let id = pedido && versionElegida(pedido);
const ETIQUETA_ESFUERZO = { low: t("rápido"), medium: "equilibrado", high: "a fondo" };
const ETIQUETA_PROFUNDIDAD = { low: t("Breve"), medium: t("Equilibrada"), high: "A fondo" };
/** Esfuerzo efectivo: el explícito o, en proyectos anteriores a v8, el derivado de modo_guion. */
const esfuerzoDe = (a) => a.esfuerzo || (a.modo_guion === "thinking" ? "medium" : "low");
const ETAPAS = ["script", "segment", "voice", "scenes", "assemble"];
const CONEXION = {
  conectando: ["en_curso", t("Conectando...")],
  en_vivo: ["hecha", t("En vivo: conectada")],
  reconectando: ["en_curso", t("Reconectando...")],
  sondeo: ["aviso", t("Sin conexión en vivo: consultando cada pocos segundos")],
  pausado: ["pendiente", t("En pausa mientras la pestaña está oculta")],
};

let animacion3d = null;
let proyecto = null;
let estado = null;
// Segundos que le quedan a la marca de control de la IA de pago sobre este proyecto (0 = nadie la controla).
let iaControla = 0;
let renders = [];
let versionVideo = null;
let labiosNuevos = false; // sincronizar los labios al crear otro idioma (3D)
let formatoVideo = null; // proporción que se ve en el reproductor; null = la del proyecto
let salidas = null; // video, idiomas y publicación, también lo que hizo otro proceso
let errorIdioma = "";
let creandoIdioma = false;
let ultimoFallo = null; // {stage, code}
let seguimiento = null;
let temporizador = null;
let voces = [];
let estilos = [];

// ------------------------------------------------------------------ carga
let solicitud = 0;
async function cargar({ inicial = false, reintento = false } = {}) {
  const turno = ++solicitud;
  try {
    const [p, e, r, s] = await Promise.all([api.obtenerProyecto(id), api.estadoProyecto(id), api.renders(id), api.salidas(id).catch(() => null)]);
    const d3 = p.ajustes.animacion === "3d" ? await api.animacion3dProyecto(p.id).catch(() => null) : null;
    if (turno !== solicitud) return false;
    proyecto = p; estado = e; renders = r; animacion3d = d3; salidas = s;
    cambiarTitulo(p.nombre);
    pintar();
    reemplazar($("#avisos"));
    return true;
  } catch (err) {
    if (turno !== solicitud) return false;
    if (inicial && err.status === 404 && id !== pedido) {
      // La versión elegida se borró: se vuelve al original.
      recordarVersion(pedido, pedido);
      id = pedido;
      return cargar({ inicial });
    }
    if (inicial && !reintento && (err.status === 0 || err.status >= 500 || err.name === "TimeoutError")) {
      return cargar({ inicial, reintento: true });
    }
    if (inicial) {
      reemplazar($("#cabecera"), h("div", { class: "empty" },
        h("h1", { class: "page-title" }, err.status === 404 ? t("Proyecto no encontrado") : t("No se pudo abrir el proyecto")),
        h("p", { class: "text-soft" }, mensajeError(err)),
        h("div", { class: "row" },
          boton(t("Reintentar"), { onclick: () => location.reload() }),
          h("a", { class: "button button--quiet", href: "/" }, t("Volver a proyectos")))));
      $("#cabecera").setAttribute("aria-busy", "false");
    } else {
      reemplazar($("#avisos"), aviso("error", mensajeError(err), boton(t("Reintentar"), { clase: "button--quiet", onclick: () => cargar() })));
    }
    return false;
  }
}

function recargarPronto() {
  clearTimeout(temporizador);
  temporizador = setTimeout(() => cargar(), 350);
}

// ------------------------------------------------------------------ cabecera
const ETIQUETA_MOTOR = { static_png: t("Imagen estática"), animated_html: t("Animado"), [MOTOR_3D]: t("Animado 3D") };
/** Qué le falta a un proyecto 3D para ensamblarse, y la salida a 2D. */
function aviso3d(activo) {
  const d = animacion3d;
  if (proyecto.ajustes.animacion !== "3d" || !d) return null;
  let texto = "";
  if (d.reason === "sin_motor") texto = t("Este proyecto está en Animado 3D y este equipo no tiene el motor 3D. No se ensamblará hasta que lo cambies a 2D.");
  else if (d.reason === "sin_cuota_configurada") texto = t("Este proyecto está en Animado 3D y esta instalación no tiene el cupo 3D configurado. No se ensamblará hasta que lo cambies a 2D.");
  else if (!d.ready) texto = t("Este proyecto está en Animado 3D y todavía no tiene escenas 3D. Antes de ensamblar, pídelas a tu IA de pago conectada por MCP o cambia a 2D.");
  if (d.reason === "cupo_agotado") texto = [texto, frase`El video 3D gratis de hoy ya se usó; se renueva el ${cuandoSeRenueva(d.resets_at)}.`].filter(Boolean).join(" ");
  if (!texto) return null;
  return aviso("info", texto, boton(t("Cambiar a 2D"), { clase: "button--quiet", disabled: activo, onclick: cambiarA2d }));
}

async function cambiarA2d() {
  try {
    await api.actualizarProyecto(id, { ajustes: { ...proyecto.ajustes, animacion: "2d" } }, proyecto.version);
    anunciar(t("Detalles guardados"));
    await cargar();
  } catch (e) { mostrarError(e); }
}

const ETIQUETA_AUTORIA = { single: t("Una etapa"), two_stage: t("Dos etapas") };
const etiquetaId = (id) => id.replaceAll(/[-_]/g, " ").replace(/^./u, letra => letra.toUpperCase());
const listaAjustes = (values) => values.length ? values.map(etiquetaId).join(", ") : t("Sin selección");
const vozDelProyecto = (ref) => voces.find(voz => voz.id === nombreVoz(ref))?.nombre ?? nombreVoz(ref);
const estiloDelProyecto = (id) => estilos.find(estilo => estilo.id === id)?.nombre ?? etiquetaId(id);
function hechos(items) {
  return h("dl", { class: "facts" }, items.flatMap(([label, value]) => [h("dt", null, label), h("dd", null, value)]));
}
function ajustesFijos(a) {
  return [
    [t("Estilo visual"), estiloDelProyecto(a.estilo.preset)],
    ...(a.estilo.acento ? [[t("Acento visual"), etiquetaId(a.estilo.acento)]] : []),
    [t("Voz de narración"), vozDelProyecto(a.voz)],
    [t("Idioma del video"), ({ es: "Español", en: "English" })[a.idioma.split("-")[0]] ?? a.idioma],
    [t("Tono del guion"), listaAjustes(a.tonos_guion)],
  ];
}
function detalleAjustes(p) {
  const a = p.ajustes;
  const formato = FORMATOS[a.estilo.aspecto];
  const size = a.estilo.resolucion || formato;
  return h("details", { id: "detalle-ajustes", class: "advanced", open: $("#detalle-ajustes")?.open },
    h("summary", null, t("Ajustes del proyecto")),
    hechos([
      ...ajustesFijos(a),
      [t("Idea"), p.prompt_inicial],
      [t("Duración"), duracionLarga(p.duracion_objetivo_seg)],
      [t("Densidad"), etiquetaDensidad(a, p.duracion_objetivo_seg)],
      [t("Formato de las escenas"), a.estilo.resolucion ? formato.nombre : t("Generación para varios formatos")],
      [t("Lienzo"), `${size.ancho} × ${size.alto} px`],
      [t("Profundidad"), ETIQUETA_PROFUNDIDAD[a.profundidad_historia] || t("Ajuste anterior")],
      [t("Esfuerzo"), ETIQUETA_ESFUERZO[esfuerzoDe(a)]],
      [t("Motor de render"), ETIQUETA_MOTOR[valorMotor(a)]],
      [t("Autoría de escenas"), ETIQUETA_AUTORIA[a.scene_authoring || "single"]],
      [t("Restricciones"), listaAjustes(a.restricciones_guion_catalogo)],
      [t("Restricciones adicionales"), a.restricciones_guion || t("Sin restricciones adicionales")],
      [t("Umbral de aprobación"), a.umbral_aprobacion_guion],
      [t("Rondas máximas"), a.max_iteraciones_guion],
      [t("Partes"), a.partes_video],
      [t("Subtítulos"), a.incluir_subtitulos ? t("Sí") : "No"],
    ]));
}

function pintarCabecera() {
  const a = proyecto.ajustes;
  const activo = !!estado.job_activo || iaControla > 0;
  const meta = [
    duracionLarga(proyecto.duracion_objetivo_seg),
    estiloDelProyecto(a.estilo.preset) + " · " + a.estilo.aspecto,
    etiquetaDensidad(a, proyecto.duracion_objetivo_seg),
    "voz " + vozDelProyecto(a.voz),
    "guion " + ETIQUETA_ESFUERZO[esfuerzoDe(a)],
    ...(a.profundidad_historia ? ["historia " + ETIQUETA_PROFUNDIDAD[a.profundidad_historia].toLowerCase()] : []),
    "umbral " + String(a.umbral_aprobacion_guion).replace(".", ","),
  ];
  const info = infoEstado(proyecto.estado);
  const acciones = h("div", { class: "row head-actions" },
    puedeAutomatico() ? boton(t("Correr todo automático"), { disabled: activo, onclick: correrAutomatico }) : null,
    versionesVideo().length ? boton(t("Ver video final"), { clase: "button--quiet", ic: "descarga", onclick: irAlResultado }) : null,
    proyecto.beats.length ? h("a", { class: "button button--quiet", href: `/editor.html?id=${encodeURIComponent(id)}` }, t("Editor de escenas")) : null,
    boton(t("Editar detalles"), { clase: "button--quiet", disabled: activo, onclick: editarDetalles }),
    boton(t("Borrar"), { clase: "button--quiet", ic: "borrar", disabled: activo, onclick: borrar }));
  reemplazar($("#cabecera"),
    h("div", { class: "project-head" },
      h("div", { class: "project-head__main" },
        h("h1", { class: "page-title" }, proyecto.nombre),
        h("p", { class: "lead lead--clamp" }, proyecto.prompt_inicial),
        h("p", { class: "text-small text-soft" }, meta.join(" · "))),
      h("span", { class: "badge badge--" + proyecto.estado.toLowerCase() }, icono(info.glifo), h("span", null, info.texto))),
    iaControla > 0 ? aviso("info", t("Tu IA está trabajando en este proyecto. Mientras tanto no se puede correr todo ni lanzar etapas desde aquí, para que no se empalmen."),
      boton(t("Retomar el control"), { clase: "button--quiet", onclick: retomarControl })) : null,
    aviso3d(activo), acciones, detalleAjustes(proyecto));
  $("#cabecera").setAttribute("aria-busy", "false");
}

async function retomarControl() {
  try { await api.retomarControlIa(id); iaControla = 0; anunciar(t("Retomaste el control del proyecto")); pintar(); }
  catch (e) { anunciar(mensajeError(e)); }
}

/** Lo visible que obliga a releer el proyecto; el avance de un trabajo solo repinta la barra. */
const claveSalidas = (s) => JSON.stringify([s.version, s.estado, s.videos, s.publicacion]);

async function sondearSalidas() {
  const actual = id;
  try {
    const s = await api.salidas(actual);
    if (actual !== id || !proyecto || !estado || s.huella === salidas?.huella) return;
    const releer = !salidas || claveSalidas(s) !== claveSalidas(salidas);
    salidas = s;
    if (releer) recargarPronto();
    else pintarResultado();
  } catch { /* sin conexión un momento: se vuelve a intentar */ }
}

async function sondearControl() {
  const actualId = id;
  sondearSalidas();
  try {
    const r = await api.controlIa(id);
    if (actualId !== id) return;
    const nuevo = r.activa ? r.restan_s : 0;
    const cambio = (nuevo > 0) !== (iaControla > 0);
    iaControla = nuevo;
    if (!proyecto || !estado) return;
    if (cambio) recargarPronto();
    else if (iaControla || proyecto.estado === "IMAGENES_LISTAS") {
      // El MCP puede escribir desde otro proceso sin emitir en nuestro canal SSE.
      const actual = await api.estadoProyecto(id);
      if (actualId !== id) return;
      if (actual.version !== proyecto.version || actual.estado !== proyecto.estado ||
          actual.job_activo?.id !== estado.job_activo?.id) recargarPronto();
    }
  } catch { /* sin conexión un momento: se vuelve a intentar */ }
}

const puedeAutomatico = () => ["BORRADOR", "GUION_GENERADO", "GUION_APROBADO", "SEGMENTADO", "AUDIO_LISTO", "IMAGENES_LISTAS"].includes(proyecto.estado);

async function correrAutomatico() {
  try {
    await api.correrAutomatico(id, false);
    anunciar(t("Pipeline automático lanzado"));
    await cargar();
  } catch (e) { mostrarError(e); }
}

async function borrar() {
  const si = await confirmar({ titulo: t("Borrar proyecto"), texto: frase`Se borrará «${proyecto.nombre}» con todo su contenido. No se puede deshacer.`, aceptar: t("Borrar") });
  if (!si) return;
  try { await api.borrarProyecto(id); location.href = "/"; }
  catch (e) { mostrarError(e, e.status === 409 ? t("Cancela primero la ejecución en curso.") : null); }
}

async function editarDetalles() {
  const p = proyecto;
  const a = p.ajustes;
  const campo = (idc, etiqueta, valor, extra = {}) => h("div", { class: "field" }, h("label", { for: idc }, etiqueta), h("input", { id: idc, value: valor, ...extra }));
  const numero = (idc, etiqueta, valor, min, max, step = 1) =>
    campo(idc, etiqueta, valor, { type: "number", min, max, step, required: true });
  const seleccion = (idc, etiqueta, valor, opciones) => h("div", { class: "field" },
    h("label", { for: idc }, etiqueta), h("select", { id: idc },
      ...Object.entries(opciones).map(([value, label]) => h("option", { value, selected: value === valor }, label))));
  const caja = (idc, etiqueta, valor) => h("label", { class: "choice" },
    h("input", { type: "checkbox", id: idc, checked: valor }), h("span", null, etiqueta));
  const restricciones = await api.restriccionesGuion().then(r => Object.keys(r.restricciones)).catch(() => []);
  const opciones = [...new Set([...restricciones, ...a.restricciones_guion_catalogo])];
  const form = h("form", { class: "form" },
    h("div", { id: "ed-errores", class: "form-errors", role: "alert" }),
    hechos(ajustesFijos(a)),
    campo("e-nombre", t("Nombre"), p.nombre, { type: "text", maxlength: 120, required: true, autofocus: true }),
    h("div", { class: "field" }, h("label", { for: "e-prompt" }, t("Tu idea")),
      h("textarea", { id: "e-prompt", rows: 3, maxlength: 2000, required: true }, p.prompt_inicial)),
    numero("e-duracion", t("Duración objetivo (segundos)"), p.duracion_objetivo_seg, MIN_DURACION, MAX_DURACION, "any"),
    seleccion("e-densidad", t("Cantidad de imágenes"), a.densidad?.modo || "", {
      ...(a.densidad ? {} : { "": t("Tope heredado") }), cantidad: t("Cantidad exacta"), ritmo: t("Por ritmo"), automatico: t("Automático"),
    }),
    numero("e-nodos", t("Cantidad o tope de imágenes"), a.nodos_objetivo, 3, 60),
    numero("e-ritmo", t("Segundos por imagen"), a.densidad?.segundos ?? 3, 1.5, 30, "any"),
    seleccion("e-aspecto", t("Proporción del lienzo"), a.estilo.aspecto, Object.fromEntries(Object.entries(FORMATOS).map(([key, value]) => [key, value.nombre]))),
    caja("e-exacto", t("Fijar resolución de las escenas"), !!a.estilo.resolucion),
    numero("e-ancho", t("Ancho (px)"), a.estilo.resolucion?.ancho ?? FORMATOS[a.estilo.aspecto].ancho, 256, 3840, 2),
    numero("e-alto", t("Alto (px)"), a.estilo.resolucion?.alto ?? FORMATOS[a.estilo.aspecto].alto, 256, 3840, 2),
    seleccion("e-profundidad", t("Profundidad de la historia"), a.profundidad_historia || "", {
      ...(a.profundidad_historia ? {} : { "": t("Ajuste anterior") }), ...ETIQUETA_PROFUNDIDAD,
    }),
    seleccion("e-esfuerzo", t("Esfuerzo del guion"), esfuerzoDe(a), ETIQUETA_ESFUERZO),
    seleccion("e-velocidad", t("Velocidad del video"), String(a.ritmo_video ?? ""), Object.fromEntries([
      ...(a.ritmo_video ? [] : [["", t("Ritmo original")]]),
      ...[...new Set([...VELOCIDADES, ...(a.ritmo_video ? [a.ritmo_video] : [])])].sort().map((v) => [String(v), etiquetaVelocidad(v)]),
    ])),
    seleccion("e-motor", t("Motor de render"), valorMotor(a), ETIQUETA_MOTOR),
    h("p", { class: "field__help", id: "e-motor-3d" }),
    seleccion("e-autoria", t("Autoría de escenas"), a.scene_authoring || "single", ETIQUETA_AUTORIA),
    h("fieldset", { id: "e-restricciones", class: "choices choices--stack" }, h("legend", null, t("Restricciones del guion")),
      ...opciones.map(key => caja(`e-restr-${key}`, etiquetaId(key), a.restricciones_guion_catalogo.includes(key)))),
    h("div", { class: "field" }, h("label", { for: "e-restr-libre" }, t("Restricciones adicionales")),
      h("textarea", { id: "e-restr-libre", rows: 2, maxlength: 500 }, a.restricciones_guion)),
    numero("e-umbral", t("Umbral de aprobación del crítico (0 a 10)"), a.umbral_aprobacion_guion, 0, 10, "any"),
    numero("e-rondas", t("Rondas máximas del crítico (1 a 15)"), a.max_iteraciones_guion, 1, 15),
    numero("e-partes", t("Partes del video"), a.partes_video, 1, Math.max(10, a.partes_video)),
    caja("e-subs", t("Quemar subtítulos en el video"), a.incluir_subtitulos),
    h("p", { class: "field__help" }, t("Si ya generaste un video, los cambios se reflejan al rehacer las etapas correspondientes.")),
    h("div", { class: "row dialog__actions" },
      h("button", { class: "button", type: "submit" }, t("Guardar")),
      h("button", { class: "button button--quiet", type: "button", id: "e-cancelar" }, t("Cancelar"))));
  const dlg = dialogo(t("Editar detalles"), form, { ancho: true });
  const input = (key) => $(`#e-${key}`, dlg);
  const valor = (key) => input(key).value;
  const num = (key) => Number(valor(key));
  const verCampo = (key, visible) => {
    input(key).disabled = !visible;
    input(key).parentElement.hidden = !visible;
  };
  function actualizarCampos() {
    verCampo("nodos", !valor("densidad") || valor("densidad") === "cantidad");
    verCampo("ritmo", valor("densidad") === "ritmo");
    verCampo("ancho", input("exacto").checked);
    verCampo("alto", input("exacto").checked);
  }
  input("densidad").addEventListener("change", actualizarCampos);
  input("exacto").addEventListener("change", actualizarCampos);
  input("aspecto").addEventListener("change", () => {
    const tamaño = FORMATOS[valor("aspecto")];
    input("ancho").value = tamaño.ancho;
    input("alto").value = tamaño.alto;
  });
  actualizarCampos();
  const disponibilidad = await api.animacion3dProyecto(id).catch(() => null);
  const ayuda3d = () => aplicar3d(input("motor"), input("motor-3d"), disponibilidad, (a.ia?.mode || "hibrido") === "hibrido", valorMotor(a) === MOTOR_3D);
  input("motor").addEventListener("change", ayuda3d);
  ayuda3d();
  input("cancelar").addEventListener("click", () => dlg.close());
  form.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const mostrar = (message) => reemplazar(input("errores"), aviso("error", message));
    const duracion = num("duracion");
    const aspecto = valor("aspecto");
    const resolucion = input("exacto").checked ? { ancho: num("ancho"), alto: num("alto") } : null;
    if (resolucion && !resolucionValida(aspecto, resolucion.ancho, resolucion.alto)) {
      return mostrar(t("La resolución debe usar dimensiones pares y mantener la proporción elegida."));
    }
    const modo = valor("densidad");
    const densidad = modo ? densidadApi({ modo, nodos: num("nodos"), segundos: num("ritmo") }, duracion) : { nodos_objetivo: num("nodos") };
    try {
      await api.actualizarProyecto(id, {
        nombre: valor("nombre").trim(), prompt_inicial: valor("prompt").trim(), duracion_objetivo_seg: duracion,
        ajustes: { ...a, ...densidad, estilo: { ...a.estilo, aspecto, resolucion },
          profundidad_historia: valor("profundidad") || null, esfuerzo: valor("esfuerzo"),
          ...ajustesMotor(valor("motor"), a), scene_authoring: valor("autoria"),
          restricciones_guion_catalogo: opciones.filter(key => input(`restr-${key}`).checked),
          restricciones_guion: valor("restr-libre").trim(),
          umbral_aprobacion_guion: num("umbral"), max_iteraciones_guion: num("rondas"),
          partes_video: num("partes"), incluir_subtitulos: input("subs").checked,
          ...(valor("velocidad") ? { ritmo_video: num("velocidad") } : {}) },
      }, p.version);
      dlg.close();
      anunciar(t("Detalles guardados"));
      await cargar();
    } catch (e) { mostrar(mensajeError(e)); }
  });
}

function mostrarError(e, texto) {
  reemplazar($("#avisos"), aviso("error", texto || mensajeError(e),
    esCuotaAgotada(e) ? botonVerPlanes() : null,
    boton(t("Actualizar estado"), { clase: "button--quiet", onclick: () => cargar() })));
}

// ------------------------------------------------------------------ pila de etapas
async function lanzar(etapa) {
  try {
    await api.lanzarEtapa(id, ETAPA_RUTA[etapa]);
    anunciar(`${ETAPA_NOMBRE[etapa]}: lanzada`);
    reemplazar($("#avisos"));
    await cargar();
  } catch (e) {
    await cargar(); // cargar() limpia los avisos: el error se muestra después para que no desaparezca
    mostrarError(e, e.status === 409 && e.code === "STAGE_RUNNING" ? t("Ya hay un trabajo en curso. Mira el registro o cancélalo.") : null);
  }
}

async function reabrir(etapa) {
  const si = await confirmar({ titulo: frase`Reabrir desde ${ETAPA_NOMBRE[etapa].toLowerCase()}`, texto: t("Lo que depende de esta etapa quedará marcado como obsoleto (no se borra) y tendrás que volver a generarlo."), aceptar: t("Reabrir") });
  if (!si) return;
  try { await api.reabrir(id, etapa); anunciar(t("Etapa reabierta")); await cargar(); } catch (e) { mostrarError(e); }
}

function tarjeta(et, i) {
  const activo = !!estado.job_activo || iaControla > 0;
  const e = ESTADO_ETAPA[et.estado] || ESTADO_ETAPA.pendiente;
  const puede = !activo && ESTADOS_PARA_ETAPA[et.etapa].includes(proyecto.estado);
  const hecha = et.estado === "hecha";
  let verbo = ETAPA_VERBO[et.etapa];
  if (et.etapa === "script" && proyecto.guion.versiones.length) verbo = t("Pedir otra reescritura");
  else if (et.etapa === "assemble" && hecha) verbo = t("Renderizar de nuevo");
  else if (et.estado === "fallida") verbo = t("Reintentar");
  else if (hecha && et.etapa !== "script") verbo = t("Regenerar");
  const progreso = et.progreso;
  return h("li", { class: `stage stage--${et.estado}${et.obsoleta ? " stage--stale" : ""}`, "data-etapa": et.etapa, "aria-current": et.estado === "en_curso" ? "step" : null },
    h("div", { class: "stage__glyph" }, icono(e.glifo)),
    h("div", { class: "stage__body" },
      h("h3", { class: "stage__name" }, h("span", { class: "stage__num" }, `${i + 1} `), ETAPA_NOMBRE[et.etapa]),
      h("p", { class: "stage__state" }, h("span", { class: "stage__status" }, e.texto), et.detalle && et.estado !== "fallida" ? h("span", { class: "text-soft" }, " · " + et.detalle) : null,
        et.obsoleta ? h("span", { class: "stale-tag" }, t("Obsoleta")) : null),
      et.estado === "en_curso" ? h("div", { class: "stage__progress" },
        h("progress", { class: "bar bar--light", max: progreso?.total || 100, value: progreso ? progreso.paso : 0, "aria-label": frase`Progreso de ${ETAPA_NOMBRE[et.etapa]}` }),
        h("span", { class: "text-small" }, progreso ? `paso ${progreso.paso} de ${progreso.total}` : t("Preparando..."))) : null,
      et.estado === "fallida" ? h("p", { class: "stage__error" }, ultimoFallo && ultimoFallo.stage === et.etapa ? mensajeError({ code: ultimoFallo.code }) : t("Esta etapa falló. Revisa el registro y vuelve a intentarlo.")) : null,
      et.estado === "fallida" && ultimoFallo && ultimoFallo.stage === et.etapa && esCuotaAgotada(ultimoFallo) ? botonVerPlanes() : null,
      !hecha && et.estado !== "fallida" ? h("p", { class: "text-small text-soft" }, ETAPA_AYUDA[et.etapa]) : null),
    h("div", { class: "stage__actions" },
      boton(et.estado === "en_curso" ? t("En curso...") : verbo, { clase: hecha && !et.obsoleta ? "button--quiet" : "", disabled: !puede, onclick: () => lanzar(et.etapa) }),
      hecha && !activo && et.etapa !== "assemble" ? boton(t("Reabrir desde aquí"), { clase: "button--text", onclick: () => reabrir(et.etapa) }) : null));
}

function pintarEtapas() {
  reemplazar($("#etapas"), estado.etapas.map(tarjeta));
}

// ------------------------------------------------------------------ panel de progreso y log
function lineaLog(ev) {
  const t = hora(ev.ts);
  const et = ETAPA_NOMBRE[ev.stage]?.toLowerCase() || "";
  switch (ev.type) {
    case "stage_queued": return frase`[${et}] en cola`;
    case "stage_started": return `[${et}] iniciada`;
    case "progress": return `[${et}] ${ev.message} [${ev.step}/${ev.total}]${ev.tok_s ? ` · ${ev.tok_s} tok/s` : ""}`;
    case "warning": return `[${et}] aviso: ${ev.message}`;
    case "scene_ready": return `[escenas] ${ev.beat_id} lista (${ev.origin}, ${ev.attempts} intento${ev.attempts === 1 ? "" : "s"})`;
    case "scene_fallback": return frase`[escenas] ${ev.beat_id} con plantilla de respaldo`;
    case "scene_stale": return `[escenas] ${ev.beat_id} obsoleta`;
    case "script_version": return frase`[guion] versión ${ev.version}${ev.score != null ? ` · score ${ev.score}` : ""}`;
    case "stage_completed": return `[${et}] completada`;
    case "stage_failed": return `[${et}] error: ${mensajeError({ code: ev.code })}`;
    case "stage_canceled": return `[${et}] cancelada`;
    case "state_changed": return `[estado] ${infoEstado(ev.from).texto} -> ${infoEstado(ev.to).texto}`;
    default: return `[${ev.type}]`;
  }
}

// Panel de trabajo: solo la fase en curso y su barra con el porcentaje. El detalle de lo que ocurre lo conoce la IA
// conectada (MCP); aquí la persona ve en qué fase va y cuánto lleva.
function posicionFase(etapa) {
  const lista = estado?.etapas || [];
  const i = lista.findIndex((e) => e.etapa === etapa);
  return i < 0 ? "" : `Fase ${i + 1} de ${lista.length} · `;
}

function mostrarFase(etapa, porcentaje, mensaje) {
  $("#panel").hidden = false;
  $("#panel-fase").textContent = `${posicionFase(etapa)}${ETAPA_NOMBRE[etapa] || etapa}`;
  const p = Math.max(0, Math.min(100, Math.round(Number(porcentaje) || 0)));
  const barra = $("#barra");
  barra.hidden = false; barra.max = 100; barra.value = p;
  $("#barra-pct").textContent = `${p} %`;
  $("#panel-mensaje").textContent = mensaje || "";
}

function pintarPanel() {
  const activo = !!estado.job_activo;
  $("#btn-cancelar").hidden = !activo;
  if (!activo) {
    // Sin trabajo en curso no hay panel, salvo que la última etapa haya fallado.
    const fallida = estado.etapas.find((e) => e.estado === "fallida");
    if (fallida && ultimoFallo && ultimoFallo.stage === fallida.etapa) {
      mostrarFase(fallida.etapa, 0, `Error: ${mensajeError({ code: ultimoFallo.code })}`);
      $("#barra-pct").textContent = "";
      $("#barra").hidden = true;
    } else {
      $("#panel").hidden = true;
    }
    return;
  }
  const curso = estado.etapas.find((e) => e.estado === "en_curso");
  if (curso && $("#panel-fase").dataset.etapa !== curso.etapa) {
    // Cambió de fase (o se recargó la página): se muestra la actual con lo que reporte el servidor.
    const pr = curso.progreso;
    mostrarFase(curso.etapa, pr && pr.total ? (pr.paso / pr.total) * 100 : 0, pr ? `paso ${pr.paso} de ${pr.total}` : t("Preparando..."));
    $("#panel-fase").dataset.etapa = curso.etapa;
  }
}

function alEvento(ev) {
  switch (ev.type) {
    case "progress": {
      $("#btn-cancelar").hidden = false;
      mostrarFase(ev.stage, ev.percent, `${ev.message} (${ev.step} de ${ev.total})`);
      $("#panel-fase").dataset.etapa = ev.stage;
      const li = document.querySelector(`.stage[data-etapa="${ev.stage}"] progress`);
      if (li) { li.max = ev.total; li.value = ev.step; li.nextElementSibling.textContent = `paso ${ev.step} de ${ev.total}`; }
      break;
    }
    case "stage_started":
      // La fase nueva empieza desde cero: la anterior se da por terminada.
      mostrarFase(ev.stage, 0, t("Iniciada"));
      $("#panel-fase").dataset.etapa = ev.stage;
      $("#btn-cancelar").hidden = false;
      anunciar(frase`${ETAPA_NOMBRE[ev.stage]} en curso`); recargarPronto(); break;
    case "stage_completed":
      mostrarFase(ev.stage, 100, t("Completada"));
      anunciar(`${ETAPA_NOMBRE[ev.stage]} completada`); recargarPronto(); break;
    case "stage_failed": ultimoFallo = { stage: ev.stage, code: ev.code }; anunciar(frase`${ETAPA_NOMBRE[ev.stage]} falló`); recargarPronto(); break;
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
  const ritmo = ritmoReal(proyecto.ajustes);
  const total = proyecto.beats.reduce((s, b) => s + (real ? b.audio.duracion_real_seg : b.duracion_estimada_seg), 0) / ritmo;
  $("#momentos-resumen").textContent = frase`${proyecto.beats.length} momentos clave · duración ${real ? "real" : "estimada"} ${segundos(total)}`;
  reemplazar($("#personajes"), proyecto.personajes.length ? h("div", { class: "cast" },
    h("h3", { class: "subhead" }, t("Personajes")),
    h("ul", { class: "cast__list", role: "list" }, proyecto.personajes.map((c) => h("li", null, h("strong", null, c.nombre), h("span", { class: "text-soft" }, " · " + c.descripcion))))) : null);
  reemplazar($("#momentos"), proyecto.beats.map((b) => {
    const e = estado.nodos.find((n) => n.id === b.id);
    return h("li", { class: "moment" },
      h("div", { class: "moment__head" }, h("span", { class: "mono" }, b.id), h("strong", null, b.concepto),
        e?.obsoleto ? h("span", { class: "stale-tag" }, t("Obsoleto")) : null),
      h("p", { class: "moment__text" }, b.texto_narracion),
      h("p", { class: "text-small text-soft" }, [TIPO_BEAT[b.tipo] || b.tipo, EMOCION[b.emocion] || b.emocion, FASE[b.fase] || b.fase, b.audio ? segundos(b.audio.duracion_real_seg / ritmo) : "~" + segundos(b.duracion_estimada_seg / ritmo)].join(" · ")));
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

// Tamaño del video en «Resultado»: normal, grande (más visible a la izquierda) o cine (todo el ancho, fondo oscuro).
const TAMANOS_VIDEO = [["normal", "Normal"], ["grande", t("Grande")], ["cine", t("Cine")]];
let tamanoVideo = (() => { try { const v = localStorage.getItem("fer-video-tamano"); return TAMANOS_VIDEO.some(([k]) => k === v) ? v : "grande"; } catch { return "grande"; } })();
function elegirTamanoVideo(k) {
  tamanoVideo = k;
  try { localStorage.setItem("fer-video-tamano", k); } catch { /* sin almacenamiento: vale solo en esta vista */ }
  pintarResultado();
}
function pantallaCompleta() {
  const v = document.querySelector("#resultado video");
  if (v?.requestFullscreen) v.requestFullscreen().catch(() => {});
  else if (v?.webkitEnterFullscreen) v.webkitEnterFullscreen();
}
// Flechas (o < y >): atrasan y adelantan 5 s el video del resultado, sin tener que hacer clic antes en él.
const SALTO_SEG = 5;
const TECLAS_SALTO = { ArrowLeft: -SALTO_SEG, "<": -SALTO_SEG, ArrowRight: SALTO_SEG, ">": SALTO_SEG };
function saltarVideo(ev) {
  const salto = TECLAS_SALTO[ev.key];
  if (!salto || ev.ctrlKey || ev.altKey || ev.metaKey || ev.defaultPrevented) return;
  const v = document.querySelector("#resultado video");
  if (!v || !Number.isFinite(v.duration) || document.querySelector("dialog[open]")) return;
  const foco = ev.target;
  if (foco !== v && foco?.closest?.("input, textarea, select, [contenteditable]:not([contenteditable=false]), [role=textbox], [role=slider], [role=listbox], [role=menu], [role=tablist], [role=radiogroup]")) return;
  if (document.fullscreenElement) {
    if (document.fullscreenElement !== v) return;
  } else if (foco !== v) {
    const r = v.getBoundingClientRect();
    if (!r.height || r.bottom <= 0 || r.top >= innerHeight) return; // fuera de la vista: la tecla sigue su curso
  }
  // En captura y cancelando: los controles nativos no vuelven a mover el tiempo (sin salto doble).
  ev.preventDefault();
  ev.stopPropagation();
  v.currentTime = Math.min(v.duration, Math.max(0, v.currentTime + salto));
}
addEventListener("keydown", saltarVideo, true);
// Chrome no entrega a la página las teclas mientras el foco está en un control nativo del <video> (y la barra
// saltaría con su propio paso): tras usar uno (pausa, barra, volumen, pantalla completa) el foco vuelve al video.
function soltarControlNativo({ target: v }) {
  setTimeout(() => { if (document.activeElement === v) { v.blur(); v.focus({ preventScroll: true }); } }, 0);
}

function irAlResultado() {
  const sec = $("#seccion-resultado");
  if (!sec || sec.hidden) return;
  sec.scrollIntoView({ behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth", block: "start" });
  sec.querySelector("h2")?.focus?.({ preventScroll: true });
}

/** Cambia el proyecto abierto por otra de sus versiones: video, portada, título, descripción y hashtags. */
async function cambiarVersion(nuevo) {
  if (nuevo === id) return;
  const original = salidas?.idiomas.find((v) => v.original)?.proyecto;
  if (original) recordarVersion(original, nuevo);
  seguimiento?.cerrar();
  clearTimeout(temporizador);
  document.querySelector("#resultado video")?.pause();
  id = nuevo;
  versionVideo = null; formatoVideo = null; ultimoFallo = null; errorIdioma = ""; iaControla = 0;
  history.replaceState(null, "", `/proyecto.html?id=${encodeURIComponent(id)}`);
  if (await cargar()) anunciar(frase`Versión abierta: ${proyecto.nombre}`);
  if (id === nuevo) await seguirProyecto();
}

async function crearIdioma(idioma) {
  const original = salidas?.idiomas.find((v) => v.original)?.proyecto || id;
  creandoIdioma = true; errorIdioma = "";
  pintarResultado();
  try { await crearVersion(original, idioma, labiosNuevos); anunciar(t("Creando la versión")); }
  catch (e) { errorIdioma = mensajeError(e); }
  creandoIdioma = false;
  await sondearSalidas();
  pintarResultado();
}

/** Último MP4 exportado en esa proporción, si es posterior al video que se ve. */
function exportadoEn(aspecto, principal) {
  const { ancho, alto } = FORMATOS[aspecto];
  return renders
    .filter((r) => {
      const m = /^export_(\d+)x(\d+)_/.exec(r.nombre);
      return m && Number(m[1]) * alto === Number(m[2]) * ancho && r.creado_en >= principal.creado_en;
    })
    .sort((a, b) => (a.creado_en < b.creado_en ? 1 : -1))[0] || null;
}

function barraResultado(principal, aspecto) {
  const propio = proyecto.ajustes.estilo.aspecto;
  const ocupado = !!estado.job_activo;
  const formatos = (principal ? [...new Set([propio, "9:16", "16:9", "1:1"])] : []).map((a) => {
    const listo = a === propio || exportadoEn(a, principal);
    return h("button", {
      type: "button", class: "button button--quiet" + (listo ? "" : " button--add"), id: "formato-" + a.replace(":", "x"),
      "aria-pressed": a === aspecto ? "true" : "false", disabled: !listo && ocupado,
      title: listo ? FORMATOS[a].nombre : frase`Crear el video en ${FORMATOS[a].nombre}`,
      onclick: () => { if (listo) { formatoVideo = a === propio ? null : a; pintarResultado(); } else configurarExportacion(proyecto, cargar, a); },
    }, listo ? a : "+ " + a);
  });
  const [idiomas, avance] = salidas ? barraIdiomas({
    versiones: salidas.idiomas, activo: id, ocupado: creandoIdioma, error: errorIdioma, alElegir: cambiarVersion, alCrear: crearIdioma,
      labios: proyecto.ajustes.animacion === "3d" ? { valor: labiosNuevos, alCambiar: (v) => { labiosNuevos = v; } } : null,
  }) : [null, null];
  return h("div", { class: "result-tools" },
    h("div", { class: "row" },
      principal ? h("div", { class: "result-tools__group row", role: "group", "aria-label": t("Formato del video") },
        h("span", { class: "text-small text-soft" }, t("Formato")), ...formatos) : null,
      idiomas),
    avance,
    principal && h("div", { class: "result-tools__group row", role: "group", "aria-label": t("Tamaño del video") },
      h("span", { class: "text-small text-soft" }, t("Tamaño")),
      ...TAMANOS_VIDEO.map(([k, nombre]) => h("button", { type: "button", id: "tamano-" + k, class: "button button--quiet", "aria-pressed": k === tamanoVideo ? "true" : "false", onclick: () => elegirTamanoVideo(k) }, nombre)),
      h("button", { type: "button", id: "tamano-completa", class: "button button--quiet", onclick: pantallaCompleta }, t("Pantalla completa"))));
}

function pintarResultado() {
  const enfocado = document.activeElement?.closest?.("#resultado .result-tools") ? document.activeElement.id : "";
  dibujarResultado();
  if (enfocado) document.getElementById(enfocado)?.focus({ preventScroll: true });
}

function dibujarResultado() {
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
  // Una versión sin video todavía conserva la barra: por ahí se ve su avance y se vuelve a la otra.
  const varias = (salidas?.idiomas.length || 0) > 1;
  sec.hidden = !vids.length && !conPng.length && !varias;
  if (sec.hidden) return;
  const cont = $("#resultado");
  const elegida = vids.find((x) => x.v === versionVideo) || vids.at(-1);
  const maestro = elegida?.partes[0];
  if (formatoVideo && !(maestro && exportadoEn(formatoVideo, maestro))) formatoVideo = null;
  const principal = formatoVideo ? exportadoEn(formatoVideo, maestro) : maestro;
  const aspectoVisto = formatoVideo || proyecto.ajustes.estilo.aspecto;
  const huellaPublicacion = JSON.stringify(salidas?.publicacion ?? null);
  const partes = [];
  // Lo que define el reproductor: si no cambia, el <video> no se toca (quitarlo del documento pausa y reinicia la
  // reproducción, p. ej. al volver a la app y llegar el estado por SSE).
  const claveVideo = elegida
    ? [id, tamanoVideo, aspectoVisto, principal.url, elegida.v, vids.map((x) => x.v + ":" + x.partes.map((p) => p.url + p.bytes).join(",")).join("/")].join("|")
    : "";
  const previo = cont.querySelector(".result-video");
  const mantener = !!elegida && previo?.getAttribute("data-clave") === claveVideo;
  // Si el reproductor tiene que rehacerse (otro tamaño o versión), se conserva el punto y si estaba sonando.
  const viejo = !mantener ? previo?.querySelector("video") : null;
  const retomar = viejo ? { src: viejo.getAttribute("src"), t: viejo.currentTime, sonaba: !viejo.paused && !viejo.ended } : null;
  if (!elegida && varias) {
    partes.push(barraResultado(null, null), aviso("info", t("Esta versión todavía no tiene video. Aparecerá aquí en cuanto termine.")));
  }
  if (elegida) {
    partes.push(barraResultado(maestro, aspectoVisto));
    partes.push(h("div", { class: "result-video result-video--" + tamanoVideo, "data-clave": claveVideo },
      h("div", { class: "viewer " + (tamanoVideo === "cine" ? "viewer--cine" : "viewer--light") }, h("video", { controls: true, preload: "metadata", src: principal.url, "aria-keyshortcuts": "ArrowLeft ArrowRight < >", "aria-describedby": "atajos-video", onplay: soltarControlNativo, onpause: soltarControlNativo, onseeked: soltarControlNativo, onvolumechange: soltarControlNativo, onfullscreenchange: soltarControlNativo, "aria-label": frase`Video ${proyecto.nombre}, versión ${elegida.v}`, class: FORMATOS[aspectoVisto].vista })),
      h("div", { class: "result-video__side" },
        h("p", null, h("span", { class: "ai-label" }, t("Generado con IA"))),
        h("p", { class: "text-small text-soft" }, t("Este video usa voz sintética. No lo presentes como una grabación real.")),
        h("p", { class: "text-small text-soft", id: "atajos-video" }, t("Teclas: ← o < atrasan 5 s; → o > adelantan 5 s.")),
        h("ul", { class: "downloads", role: "list" }, elegida.partes.map((p) => h("li", null,
          h("a", { class: "button", href: p.url, download: nombreArchivo(proyecto.nombre, "mp4", elegida.v > 1 ? "v" + elegida.v : "", elegida.partes.length > 1 ? "parte " + p.parte : "") }, icono("descarga"), h("span", null, frase`Descargar MP4 maestro${elegida.partes.length > 1 ? " parte " + p.parte : ""} · ${bytes(p.bytes)}`))))),
        vids.length > 1 ? h("div", { class: "versions" }, h("h3", { class: "subhead" }, t("Versiones")),
          h("div", { class: "row" }, vids.map((x) => h("button", { type: "button", class: "button button--quiet", "aria-pressed": x.v === elegida.v ? "true" : "false", onclick: () => { versionVideo = x.v; pintarResultado(); } }, "v" + x.v)))) : null,
        mantener ? null : panelPublicacion(proyecto, huellaPublicacion))));
    if (mantener) {
      const panel = previo.querySelector("#publicacion");
      if (panel && panel.dataset.huella !== huellaPublicacion) panel.replaceWith(panelPublicacion(proyecto, huellaPublicacion));
    }
  }
  const imagenesListas = estado.etapas.some((e) => e.etapa === "scenes" && e.estado === "hecha");
  const fuentesListas = proyecto.beats.length && proyecto.beats.every((b) =>
    b.audio && b.escena?.png && (!b.visual_split || b.visual_split.scene_after?.png || imagenesListas));
  if (vids.length || fuentesListas) {
    partes.push(controlesExportacion(proyecto, renders, !!estado.job_activo, cargar));
  }
  if (conPng.length) {
    const aspecto = FORMATOS[proyecto.ajustes.estilo.aspecto].vista;
    const listaVisor = conPng.map(({ png, file, text }) => ({
      url: api.mediaUrl(id, "png", file, png.sha256.slice(0, 10)),
      alt: text.length > 80 ? text.slice(0, 77) + "..." : text,
      archivo: file,
      bajar: api.mediaUrl(id, "png", file),
      guardarComo: nombreArchivo(proyecto.nombre, "png", file.replace(/\.png$/, "")),
    }));
    partes.push(h("div", { class: "pngs" },
      h("h3", { class: "subhead" }, frase`${conPng.length} PNG · ${proyecto.beats.length} momentos clave`),
      h("ul", { class: "png-grid", role: "list" }, conPng.map(({ png, file, text }, n) => {
        const url = api.mediaUrl(id, "png", file, png.sha256.slice(0, 10));
        const alt = text.length > 80 ? text.slice(0, 77) + "..." : text;
        return h("li", { class: "png" },
          miniaturaAmpliable(h("img", { src: url, alt, width: png.ancho, height: png.alto, loading: "lazy", class: aspecto }), listaVisor, n),
          h("a", { class: "text-link", href: api.mediaUrl(id, "png", file), download: nombreArchivo(proyecto.nombre, "png", file.replace(/\.png$/, "")) }, icono("descarga"), h("span", null, `Descargar ${file}`)));
      }))));
  }
  if (mantener && cont.children.length === partes.length) {
    // Se actualiza todo menos el bloque del reproductor, que sigue en su sitio sin interrumpirse.
    partes.forEach((nodo, i) => { const actual = cont.children[i]; if (actual !== previo) actual.replaceWith(nodo); });
    return;
  }
  reemplazar(cont, partes);
  const nuevo = cont.querySelector("video");
  if (retomar && nuevo && nuevo.getAttribute("src") === retomar.src && retomar.t > 0) {
    const volver = () => { try { nuevo.currentTime = retomar.t; } catch { /* aún sin metadatos */ } if (retomar.sonaba) nuevo.play().catch(() => {}); };
    if (nuevo.readyState >= 1) volver(); else nuevo.addEventListener("loadedmetadata", volver, { once: true });
  }
}

// ------------------------------------------------------------------ todo
// Orden de las secciones: lo más reciente arriba. A medida que avanza el trabajo, lo que ya pasó baja y lo nuevo
// aparece justo debajo del estado del pipeline, sin tener que ir hasta el final para ver el video o las imágenes.
const SECCIONES = ["seccion-resultado", "seccion-mejorar", "seccion-momentos", "seccion-guion"]; // del más reciente al más antiguo
const SECCION_DE_ETAPA = { script: "seccion-guion", segment: "seccion-momentos", voice: "seccion-momentos", scenes: "seccion-momentos", assemble: "seccion-resultado" };
function ordenarSecciones() {
  const cont = $("#secciones");
  if (!cont) return;
  const visibles = SECCIONES.map((k) => document.getElementById(k)).filter((el) => el && !el.hidden);
  // La que está trabajando ahora va primero; después, de la más reciente a la más antigua.
  const curso = estado.etapas.find((e) => e.estado === "en_curso");
  const foco = curso ? document.getElementById(SECCION_DE_ETAPA[curso.etapa]) : null;
  const orden = foco && !foco.hidden ? [foco, ...visibles.filter((el) => el !== foco)] : visibles;
  const actual = [...cont.children].filter((el) => orden.includes(el));
  if (orden.every((el, i) => actual[i] === el)) return; // ya está en orden: no se mueve nada (el video sigue sonando)
  const resultado = document.getElementById("seccion-resultado");
  if (orden[0] === resultado && actual[0] === resultado) {
    // El resultado ya es el primero (donde está el video): solo se reordena lo de debajo, sin tocarlo.
    let ref = resultado;
    for (const el of orden.slice(1)) { ref.after(el); ref = el; }
  } else {
    for (const el of orden) cont.append(el);
  }
}

function pintar() {
  pintarCabecera();
  pintarEtapas();
  pintarPanel();
  renderGuion($("#guion"), proyecto, estado, { aprobar: aprobarVersion, reescribir: () => lanzar("script"), generar: () => lanzar("script"), reextraer: reextraerMemoria });
  pintarMomentos();
  pintarMejorar(proyecto);
  pintarResultado();
  ordenarSecciones();
}

async function reextraerMemoria(version) {
  try { await api.refrescarMemoria(id, version); anunciar(t("Extrayendo la memoria del guion")); await cargar(); }
  catch (e) { mostrarError(e); }
}

async function aprobarVersion(version) {
  try { await api.aprobarGuion(id, version); anunciar(frase`Versión ${version} aprobada`); await cargar(); }
  catch (e) { mostrarError(e); await cargar(); }
}

/** Re-adjunta el seguimiento en vivo a la versión abierta, desde su último evento. */
async function seguirProyecto() {
  const actual = id;
  let desde = 0;
  try {
    const previo = await api.progreso(actual, 0);
    if (actual !== id) return;
    for (const ev of previo.eventos || []) {
      if (ev.type === "stage_failed") ultimoFallo = { stage: ev.stage, code: ev.code };
      desde = Math.max(desde, ev.seq);
    }
    const ult = [...(previo.eventos || [])].reverse().find((e) => e.type === "progress");
    if (estado.job_activo && ult) {
      mostrarFase(ult.stage, ult.percent, `${ult.message} (${ult.step} de ${ult.total})`);
      $("#panel-fase").dataset.etapa = ult.stage;
    }
    pintarEtapas();
    pintarPanel();
  } catch (e) { /* el seguimiento en vivo seguira intentandolo */ }
  if (actual === id) seguimiento = seguir(actual, { desde, onEvento: alEvento, onConexion: alConexion });
}

async function iniciar() {
  if (!id) {
    reemplazar($("#cabecera"), h("div", { class: "empty" }, h("h1", { class: "page-title" }, t("Falta el proyecto")), h("a", { class: "button", href: "/" }, t("Ir a la lista de proyectos"))));
    return;
  }
  reemplazar($("#conexion"), icono("en_curso"), h("span", null, t("Conectando...")));
  Promise.allSettled([api.voces(), api.presetsEstilo()]).then(([catalogoVoces, catalogoEstilos]) => {
    if (catalogoVoces.status === "fulfilled") voces = catalogoVoces.value.voces;
    if (catalogoEstilos.status === "fulfilled") estilos = catalogoEstilos.value.presets;
    if (proyecto) pintarCabecera();
  });
  if (!(await cargar({ inicial: true }))) return;
  if (id !== pedido) history.replaceState(null, "", `/proyecto.html?id=${encodeURIComponent(id)}`);
  else {
    // Abrir una versión directamente también es elegirla.
    const original = salidas?.idiomas.find((v) => v.original)?.proyecto;
    if (original && original !== id) recordarVersion(original, id);
  }
  $("#btn-cancelar").addEventListener("click", async () => { try { await api.cancelar(id); anunciar(t("Cancelando")); } catch (e) { mostrarError(e); } });
  await seguirProyecto();
  window.addEventListener("pagehide", (e) => { if (!e.persisted) seguimiento.cerrar(); });
  window.addEventListener("pageshow", (e) => { if (e.persisted) recargarPronto(); });
  document.addEventListener("visibilitychange", () => { if (!document.hidden) recargarPronto(); });
}

export const listo = iniciar().then(() => { sondearControl(); setInterval(() => { if (!document.hidden) sondearControl(); }, 5000); });
