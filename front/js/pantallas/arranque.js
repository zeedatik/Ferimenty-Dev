import { t, frase } from "../nucleo/idioma.js";
// arranque.html: configuración inicial en siete pasos (docs/contratos/PRIMER-ARRANQUE.md).
// 1 Bienvenida y documentos · 2 Tu cuenta (opcional) · 3 Tu equipo · 4 Voz (obligatoria) · 5 Modelo local (opcional) · 6 Tu IA de pago · 7 Listo.
import { bloqueManual } from "../nucleo/conexion-ia.js";
import * as api from "../nucleo/api.js";
import { $, h, icono, reemplazar, aviso, boton, anunciar, parametro } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { flujoVinculo, MENSAJE_SIN_CONEXION } from "../nucleo/cuenta.js";

const GIB = 1024 ** 3;
// Lo que ocupan las descargas, en palabras de la persona (voz 2 GB + entorno 1 GB; modelo local aproximado).
const VOZ_NECESITA = 3 * GIB;
const MODELO_APROX = 3 * GIB;
const NOMBRES_PASOS = [t("Bienvenida"), t("Tu cuenta"), "Tu equipo", t("Voz"), t("Modelo local"), t("Tu IA de pago"), t("Listo")];
const TOTAL = NOMBRES_PASOS.length;
const DOCUMENTOS = [
  [t("Acuerdo de usuario"), "/legal/acuerdo-de-usuario.html"],
  [t("Términos y condiciones"), "/legal/terminos-y-condiciones.html"],
  [t("Aviso de privacidad"), "/legal/aviso-de-privacidad.html"],
];
const CLIENTES = { codex: "Codex", "claude-code": "Claude Code", "claude-desktop": "Claude Desktop", opencode: "OpenCode", openclaw: "OpenClaw" };
const RESULTADOS = {
  registrado: t("Quedó conectado."),
  actualizado: t("Actualizamos la conexión."),
  ya_estaba: t("Ya estaba conectado."),
  distinto: t("Ya tenías otra configuración con ese nombre y la dejamos como estaba para no pisarla."),
  error: t("No pudimos conectarlo."),
  manual: t("No lo cambiamos: agrégalo tú con el bloque de abajo."),
};

const zonaPaso = $("#paso");
const listaPasos = $("#pasos");
let est = null; // último GET /api/arranque
let paso = 1;
let vista = null; // {actualizar(est)} del paso en pantalla
let sondeo = null;
let equipoInfo = null;

// ---------------------------------------------------------------- utilidades
function tam(b) {
  const v = Number(b) || 0;
  if (v >= GIB) return `${(v / GIB).toFixed(1).replace(".", ",")} GB`;
  return `${(v / 1024 / 1024).toFixed(0)} MB`;
}
const gbRedondeado = (b) => `${Math.max(0.1, Math.ceil((b / GIB) * 10) / 10).toFixed(1).replace(".", ",")} GB`;
const pct = (hechos, total) => (total ? Math.min(100, Math.round((100 * hechos) / total)) : 0);
const modeloListoOSaltado = () => ["listo", "omitido"].includes(est.modelo_local.estado);
const vozPreparando = (v) => v.estado === "instalando" && ((v.bytes_total > 0 && v.bytes_hechos >= v.bytes_total) || /prepar/i.test(v.fase || ""));

function espacio() {
  const libre = est.espacio_libre_bytes;
  const vozFalta = est.voz.estado === "listo" ? 0 : Math.max(0, VOZ_NECESITA - libre);
  const vozYModelo = (est.voz.estado === "listo" ? 0 : VOZ_NECESITA) + (modeloListoOSaltado() ? 0 : MODELO_APROX);
  return { libre, vozFalta, modeloFalta: Math.max(0, MODELO_APROX - libre), alcanzaTodo: libre >= vozYModelo };
}

async function refrescar() {
  est = await api.arranque();
  if (vista) vista.actualizar(est);
  pintarPasos();
}

function necesitaVigilar() {
  if (!est) return false;
  if (est.voz.estado === "instalando" || est.modelo_local.estado === "instalando" || est.vision_local?.estado === "instalando" || est.difusion_local?.estado === "instalando") return true;
  return paso === 5 && est.modelo_local.ollama === "no_instalado" && est.modelo_local.estado === "pendiente";
}
function vigilar() {
  if (sondeo) return;
  sondeo = setInterval(async () => {
    if (document.hidden) return;
    if (!necesitaVigilar()) { clearInterval(sondeo); sondeo = null; return; }
    try { await refrescar(); } catch { /* sin conexión un momento: se vuelve a intentar */ }
  }, 1000);
}

function pintarPasos() {
  reemplazar(listaPasos, ...NOMBRES_PASOS.map((nombre, i) => {
    const n = i + 1;
    const hecho = n < paso;
    return h("li", { class: "steps__item" + (hecho ? " steps__item--hecho" : ""), "aria-current": n === paso ? "step" : null },
      hecho ? icono("hecha") : null,
      h("span", null, `${n}. ${nombre}`),
      hecho ? h("span", { class: "sr-only" }, " (hecho)") : null);
  }));
}

// Un panel de progreso que solo se vuelve a construir cuando cambia de situación (conserva el foco en los botones).
function zona() {
  const cont = h("div", { class: "arranque__progreso", tabindex: "-1" });
  let clave = null;
  let refs = {};
  return {
    nodo: cont,
    pintar(k, construir, actualizar) {
      if (k !== clave) {
        clave = k;
        const tenia = cont.contains(document.activeElement);
        refs = {};
        reemplazar(cont, ...construir(refs));
        if (tenia && (!document.activeElement || document.activeElement === document.body || !cont.contains(document.activeElement))) cont.focus();
      }
      if (actualizar) actualizar(refs);
    },
  };
}

function barra(etiqueta, hechos, total) {
  return h("progress", { class: "bar bar--light", "aria-label": etiqueta, max: total ? String(total) : null, value: total ? String(hechos) : null });
}

// Anuncia el avance cada 25 % para no saturar al lector de pantalla.
function anunciaAvance(nombre, hechos, total, previo) {
  const p = Math.floor(pct(hechos, total) / 25);
  if (p !== previo.v) { previo.v = p; if (p > 0) anunciar(`${nombre}: ${pct(hechos, total)} %`); }
}

function ir(n, { foco = true } = {}) {
  if (vista && vista.destruir) vista.destruir();
  paso = n;
  vista = RENDER[n]();
  zonaPaso.setAttribute("aria-busy", "false");
  reemplazar(zonaPaso, h("h2", { id: "paso-titulo", class: "arranque__titulo", tabindex: "-1" }, `Paso ${n} de ${TOTAL}: ${TITULOS[n]}`), ...vista.nodos);
  pintarPasos();
  document.title = frase`${TITULOS[n]} · Primer arranque · Ferimenty`;
  if (foco) { $("#paso-titulo").focus(); anunciar(`Paso ${n} de ${TOTAL}: ${TITULOS[n]}`); }
  vista.actualizar(est);
  vigilar();
}
const TITULOS = { 1: t("Bienvenida y documentos"), 2: t("Tu cuenta (opcional)"), 3: "Tu equipo", 4: t("La voz de calidad"), 5: t("Modelo local (opcional)"), 6: t("Tu IA de pago (opcional)"), 7: t("Todo listo") };

function errorEn(err, e) {
  reemplazar(cont, aviso("error", mensajeError(e)));
}
const atras = (n) => boton(t("Atrás"), { clase: "button--quiet", onclick: () => ir(n) });

// ---------------------------------------------------------------- pasos
function paso1() {
  const err = h("div", { "aria-live": "polite" });
  const caja = h("input", { type: "checkbox", id: "acepto", "aria-describedby": "acepto-ayuda" });
  const siguiente = boton(t("Aceptar y continuar"), { id: "btn-aceptar", disabled: true });
  const sinAceptar = h("p", { id: "acepto-ayuda", class: "field__help" }, t("Marca la casilla para continuar."));
  const fecha = h("p", { class: "text-soft" });
  const sync = () => {
    siguiente.disabled = !caja.checked;
    sinAceptar.hidden = caja.checked;
  };
  caja.addEventListener("change", sync);
  siguiente.addEventListener("click", async () => {
    siguiente.disabled = true;
    try {
      if (!est.terminos.aceptados || est.terminos.version !== est.version_documentos) est = await api.arranqueAceptarTerminos(est.version_documentos);
      ir(2);
    } catch (e) {
      errorEn(err, e);
      sync();
    }
  });
  return {
    nodos: [
      h("p", null, t("Ferimenty convierte tu idea en un guion, una voz, escenas y un video, todo en tu propio equipo. Antes de empezar, lee estos tres documentos. Se abren en otra pestaña, así no pierdes tu lugar aquí.")),
      h("ul", { class: "arranque__docs" }, DOCUMENTOS.map(([nombre, url]) =>
        h("li", null, h("a", { href: url, target: "_blank", rel: "noopener noreferrer" }, nombre, h("span", { class: "sr-only" }, " (se abre en otra pestaña)"))))),
      h("p", { class: "text-small text-soft" }, "Also in English: ", h("a", { href: "/legal/en/", hreflang: "en", lang: "en" }, "Legal documents (English, courtesy translation)")),
      fecha,
      h("label", { class: "choice", for: "acepto" }, caja, h("span", { class: "choice__label" }, t("He leído y acepto el Acuerdo de usuario, los Términos y condiciones y el Aviso de privacidad."))),
      sinAceptar,
      err,
      h("div", { class: "arranque__acciones" }, siguiente),
    ],
    actualizar(e) {
      const ya = e.terminos.aceptados && e.terminos.version === e.version_documentos;
      if (ya && !caja.checked) caja.checked = true;
      if (ya) fecha.textContent = frase`Ya aceptaste estos documentos${e.terminos.aceptados_en ? " el " + new Date(e.terminos.aceptados_en).toLocaleDateString("es-MX") : ""}.`;
      siguiente.firstChild.textContent = ya ? t("Continuar") : t("Aceptar y continuar");
      sync();
    },
  };
}

function pasoCuenta() {
  const err = h("div", { "aria-live": "polite" });
  const intro = h("div", { class: "stack" });
  const acciones = h("div", { class: "arranque__acciones" });
  let vinculada = false;
  const flujo = flujoVinculo({
    alVincular: () => { vinculada = true; pintarAcciones(); reemplazar(err); refrescar().catch(() => {}); },
  });
  const sinCuenta = async () => {
    // Nunca bloquea: si el servidor no responde, se sigue igual y la cuenta se puede vincular después en Configuración.
    try { await api.cuentaContinuarSinCuenta(); } catch { /* sin conexión: seguimos */ }
    ir(3);
  };
  function pintarAcciones() {
    reemplazar(acciones,
      atras(1),
      vinculada
        ? boton(t("Continuar"), { id: "btn-cuenta-sig", onclick: () => ir(3) })
        : boton(t("Continuar sin cuenta"), { id: "btn-sin-cuenta", clase: "button--quiet", onclick: sinCuenta }));
  }
  pintarAcciones();
  reemplazar(intro,
    h("p", null, t("Una cuenta de Ferimenty es opcional. Sin cuenta puedes crear 1 video al día; con una cuenta, 4 al día, y con un plan de pago, sin tope.")),
    h("p", { class: "text-soft" }, t("Al iniciar sesión abrimos tu navegador: ahí escribes tus datos, nunca en esta ventana. Si prefieres no hacerlo ahora, puedes vincular tu cuenta después en Configuración.")));
  // Estado actual (por si la ventana se recargó con un inicio de sesión en marcha, o la cuenta ya estaba vinculada).
  api.cuenta().then((c) => {
    if (c.estado === "vinculada") { vinculada = true; flujo.mostrarVinculada(c); pintarAcciones(); return; }
    if (!flujo.retomar(c) && c.estado === "invitado") reemplazar(err, aviso("info", t("Elegiste continuar sin cuenta. Si cambias de opinión, puedes iniciar sesión ahora.")));
    if (c.conexion === "sin_conexion") reemplazar(err, aviso("warn", MENSAJE_SIN_CONEXION));
  }).catch(() => reemplazar(err, aviso("warn", MENSAJE_SIN_CONEXION)));
  return {
    nodos: [intro, flujo.nodo, err, acciones],
    destruir() { flujo.destruir(); },
    actualizar() {},
  };
}

function pasoEquipo() {
  const cuerpo = h("div", { class: "stack" });
  const avisos = h("div", { class: "stack" });
  const medir = boton(t("Volver a medir el espacio"), { clase: "button--quiet", onclick: async () => { try { await refrescar(); anunciar(t("Espacio medido de nuevo")); } catch (e) { errorEn(avisos, e); } } });
  let cargado = false;
  const pintarEquipo = () => {
    const r = equipoInfo;
    const rec = r.recomendacion;
    reemplazar(cuerpo,
      h("dl", { class: "facts" },
        h("dt", null, t("Memoria")), h("dd", null, frase`${r.ram_gib} GB (${r.ram_libre_gib} GB libres ahora)`),
        h("dt", null, t("Espacio libre en disco")), h("dd", { id: "espacio-libre" }, tam(est.espacio_libre_bytes))),
      h("p", { id: "recomendacion" }, rec
        ? frase`Tu equipo puede con un modelo local pequeño y rápido (${rec.modelo}). ${rec.aviso ? rec.aviso : t("Te recomendamos instalarlo si quieres trabajar sin conexión.")}`
        : t("Tu equipo tiene poca memoria para un modelo local. Te conviene usar solo tu IA de pago; la voz sí funcionará bien.")),
      h("p", null, t("Qué se descarga: la voz de calidad ocupa unos 3 GB (2 GB de la voz y 1 GB de lo que necesita para funcionar). El modelo local es opcional y ocupa unos 3 GB más.")));
  };
  api.equipo().then((r) => { equipoInfo = r; cargado = true; pintarEquipo(); }).catch((e) => errorEn(cuerpo, e));
  return {
    nodos: [cuerpo, avisos, h("div", { class: "arranque__acciones" }, atras(2), medir, boton(t("Continuar"), { id: "btn-equipo-sig", onclick: () => ir(4) }))],
    actualizar() {
      if (cargado) { const el = $("#espacio-libre"); if (el) el.textContent = tam(est.espacio_libre_bytes); }
      const sp = espacio();
      const nodos = [];
      if (sp.vozFalta > 0) nodos.push(aviso("error", frase`No hay espacio suficiente para la voz: te faltan ${gbRedondeado(sp.vozFalta)}. Libera espacio en tu disco y vuelve a medir. Sin la voz no se puede continuar.`));
      else if (!sp.alcanzaTodo) nodos.push(aviso("warn", t("Hay espacio para la voz, pero no para el modelo local. Puedes saltar ese paso y usar solo tu IA de pago.")));
      reemplazar(avisos, ...nodos);
    },
  };
}

function pasoVoz() {
  const z = zona();
  const err = h("div");
  const previo = { v: 0 };
  const sig = boton(t("Continuar"), { id: "btn-voz-sig", disabled: true, onclick: () => ir(5) });
  const descargar = async () => {
    try { est.voz = await api.vozModeloDescargar(); anunciar(t("Empezó la descarga de la voz")); vigilar(); vista.actualizar(est); }
    catch (e) { errorEn(err, e); }
  };
  return {
    nodos: [
      h("p", null, t("Ferimenty narra tus videos con una voz de calidad que se descarga una sola vez y vive en tu equipo. Sin esto no se puede continuar.")),
      z.nodo,
      err,
      h("div", { class: "arranque__acciones" }, atras(3), sig),
    ],
    actualizar(e) {
      const v = e.voz;
      const sp = espacio();
      sig.disabled = v.estado !== "listo";
      if (v.estado === "listo") {
        z.pintar("listo", () => [aviso("info", t("La voz está lista."))]);
      } else if (vozPreparando(v)) {
        z.pintar("prep", () => [h("p", { role: "status" }, t("Preparando la voz…")), barra(t("Preparando la voz"), 0, 0)]);
      } else if (v.estado === "instalando") {
        z.pintar("desc", (r) => {
          r.texto = h("p", { id: "voz-texto" });
          r.barra = barra(t("Progreso de la descarga de la voz"), 0, 1);
          return [h("p", { role: "status" }, t("Descargando la voz…")), r.barra, r.texto,
            boton(t("Cancelar la descarga"), { clase: "button--quiet", id: "btn-voz-cancelar", onclick: async () => { try { await api.vozModeloCancelar(); await refrescar(); anunciar(t("Descarga cancelada")); } catch (x) { errorEn(err, x); } } })];
        }, (r) => {
          r.barra.max = v.bytes_total || 1; r.barra.value = v.bytes_hechos;
          r.texto.textContent = `${tam(v.bytes_hechos)} de ${tam(v.bytes_total)} (${pct(v.bytes_hechos, v.bytes_total)} %)`;
          anunciaAvance(t("Descargando la voz"), v.bytes_hechos, v.bytes_total, previo);
        });
      } else if (v.estado === "no_aplica") {
        z.pintar("noaplica", () => [aviso("error", t("Este equipo no puede usar la voz de calidad, así que no es posible continuar."))]);
      } else {
        const falla = v.estado === "error";
        const falta = sp.vozFalta > 0;
        z.pintar((falla ? "error" : "pend") + (falta ? "-sinsitio" : ""), (r) => {
          const nodos = [];
          if (falla) nodos.push(aviso("error", t("No se pudo terminar la descarga de la voz. Revisa tu conexión y vuelve a intentarlo: continúa donde se quedó.")));
          if (falta) nodos.push(aviso("error", frase`No hay espacio suficiente: te faltan ${gbRedondeado(sp.vozFalta)}. Libera espacio y mide de nuevo.`),
            boton(t("Volver a medir el espacio"), { clase: "button--quiet", onclick: async () => { try { await refrescar(); } catch (x) { errorEn(err, x); } } }));
          else nodos.push(boton(falla ? t("Reintentar la descarga") : t("Descargar la voz"), { id: "btn-voz-descargar", onclick: descargar }));
          return nodos;
        });
      }
    },
  };
}

function pasoModelo() {
  const z = zona();
  const err = h("div");
  const previo = { v: 0 };
  const sig = boton(t("Continuar"), { id: "btn-modelo-sig", disabled: true, onclick: () => ir(6) });
  const saltar = async () => {
    try { est = await api.arranqueOmitirModelo(); ir(6); } catch (e) { errorEn(err, e); }
  };
  const instalar = async () => {
    try { est.modelo_local = (await api.arranqueInstalarModelo()).modelo_local || est.modelo_local; anunciar(t("Empezó la descarga del modelo")); await refrescar(); vigilar(); }
    catch (e) { errorEn(err, e); }
  };
  const btnSaltar = () => boton(t("Saltar: usaré solo mi IA de pago"), { clase: "button--quiet", id: "btn-modelo-saltar", onclick: saltar });
  // Revisión visual local (opcional): un modelo pequeño de Ollama que mira las imágenes y avisa de fallos.
  const vis = h("div", { class: "stack", id: "vision-local", "aria-live": "polite" });
  const previoVis = { v: 0 };
  const accionVis = (nombre, llamada) => async () => {
    try { await llamada(); await refrescar(); vigilar(); if (nombre) anunciar(nombre); } catch (e) { errorEn(err, e); }
  };
  const pintarVision = (e) => {
    const v = e.vision_local;
    if (!v) { reemplazar(vis); return; }
    const titulo = h("h3", { class: "subhead" }, t("Revisión visual (opcional)"));
    const ayuda = h("p", { class: "text-soft" }, t("Un modelo pequeño mira cada imagen automática y avisa si hay una cabeza cortada o una figura flotando. Ocupa unos 2 GB y se instala con Ollama. Puedes activarla o no en cada proyecto."));
    if (v.estado === "listo") return reemplazar(vis, titulo, aviso("info", t("La revisión visual está lista.")));
    if (v.estado === "instalando") {
      const b = barra(t("Progreso de la descarga del modelo de visión"), v.bytes_total || 1, v.bytes_hechos);
      b.max = v.bytes_total || 1; b.value = v.bytes_hechos;
      anunciaAvance(t("Descargando el modelo de visión"), v.bytes_hechos, v.bytes_total, previoVis);
      return reemplazar(vis, titulo, h("p", { role: "status" }, `${t("Descargando el modelo de visión…")} ${tam(v.bytes_hechos)} / ${tam(v.bytes_total)} (${pct(v.bytes_hechos, v.bytes_total)} %)`), b,
        boton(t("Cancelar la descarga"), { clase: "button--quiet", id: "btn-vision-cancelar", onclick: accionVis(t("Descarga cancelada"), api.arranqueCancelarVision) }));
    }
    const sinOllama = e.modelo_local.ollama === "no_instalado";
    const sitio = e.espacio_libre_bytes == null || e.espacio_libre_bytes >= 2.4 * 1024 ** 3;
    reemplazar(vis, titulo, ayuda,
      v.estado === "error" ? aviso("error", t("No se pudo descargar el modelo de visión. Puedes reintentar o dejarlo para después.")) : null,
      v.estado === "omitido" ? aviso("info", t("Dejaste la revisión visual para después.")) : null,
      !sitio ? aviso("warn", t("No hay espacio suficiente para el modelo de visión.")) : null,
      sinOllama ? h("p", { class: "text-soft" }, t("Necesita Ollama; instálalo con el botón de arriba y esta opción se habilita sola.")) : null,
      h("div", { class: "row" },
        boton(t("Descargar la revisión visual"), { id: "btn-vision-descargar", disabled: sinOllama || !sitio, onclick: accionVis(t("Empezó la descarga del modelo de visión"), api.arranqueInstalarVision) }),
        v.estado === "omitido" ? null : boton(t("Ahora no"), { clase: "button--quiet", id: "btn-vision-omitir", onclick: accionVis("", api.arranqueOmitirVision) })));
  };
  // Fondos con difusión local (opcional, solo Mac con Apple Silicon): Stable Diffusion 1.5 en un entorno aislado.
  const dif = h("div", { class: "stack", id: "difusion-local", "aria-live": "polite" });
  const previoDif = { v: 0 };
  const accionDif = (nombre, llamada) => async () => {
    try { await llamada(); await refrescar(); vigilar(); if (nombre) anunciar(nombre); } catch (e) { errorEn(err, e); }
  };
  const pintarDifusion = (e) => {
    const d = e.difusion_local;
    if (!d || !d.disponible) { reemplazar(dif); return; }
    const titulo = h("h3", { class: "subhead" }, t("Fondos con difusión local (opcional)"));
    if (d.estado === "listo") return reemplazar(dif, titulo, aviso("info", t("Los fondos con difusión local están listos.")));
    if (d.estado === "instalando") {
      const b = barra(t("Progreso de la instalación de la difusión local"), d.bytes_total || 1, d.bytes_hechos);
      b.max = d.bytes_total || 1; b.value = d.bytes_hechos;
      anunciaAvance(t("Instalando la difusión local"), d.bytes_hechos, d.bytes_total, previoDif);
      return reemplazar(dif, titulo, h("p", { role: "status" }, `${d.mensaje || t("Instalando…")} ${tam(d.bytes_hechos)} / ${tam(d.bytes_total)} (${pct(d.bytes_hechos, d.bytes_total)} %)`), b,
        boton(t("Cancelar la instalación"), { clase: "button--quiet", id: "btn-difusion-cancelar", onclick: accionDif(t("Instalación cancelada"), api.arranqueCancelarDifusion) }));
    }
    const sitio = e.espacio_libre_bytes == null || e.espacio_libre_bytes >= d.bytes_total * 1.15;
    reemplazar(dif, titulo,
      h("p", { class: "text-soft" }, frase`Una IA que corre en tu Mac pinta el paisaje de las escenas automáticas. Es lenta y ocupa memoria. Se descargan unos ${tam(d.bytes_total)}: Stable Diffusion 1.5 (licencia CreativeML OpenRAIL-M) y un entorno aislado; no instala nada fuera de Ferimenty. Puedes activarla o no en cada proyecto.`),
      d.estado === "error" ? aviso("error", frase`No se pudo instalar: ${d.mensaje || t("error desconocido")}. Puedes reintentar o dejarlo para después.`) : null,
      d.estado === "omitido" ? aviso("info", t("Dejaste los fondos con difusión local para después.")) : null,
      !sitio ? aviso("warn", t("No hay espacio suficiente para la difusión local.")) : null,
      h("div", { class: "row" },
        boton(t("Instalar los fondos con difusión local"), { id: "btn-difusion-instalar", disabled: !sitio, onclick: accionDif(t("Empezó la instalación de la difusión local"), api.arranqueInstalarDifusion) }),
        d.estado === "omitido" ? null : boton(t("Ahora no"), { clase: "button--quiet", id: "btn-difusion-omitir", onclick: accionDif("", api.arranqueOmitirDifusion) })));
  };
  return {
    nodos: [
      h("p", null, t("Un modelo local escribe guiones sin internet y sin costo por uso, pero ocupa espacio y memoria. Es opcional: si ya usas una IA de pago, puedes saltarlo y cambiarlo después en Conexiones.")),
      z.nodo,
      err,
      vis,
      dif,
      h("div", { class: "arranque__acciones" }, atras(4), sig),
    ],
    actualizar(e) {
      const m = e.modelo_local;
      const sp = espacio();
      pintarVision(e);
      pintarDifusion(e);
      sig.disabled = !modeloListoOSaltado();
      if (m.estado === "listo") {
        z.pintar("listo", () => [aviso("info", t("El modelo local está listo."))]);
      } else if (m.estado === "instalando") {
        z.pintar("inst", (r) => {
          r.texto = h("p", { id: "modelo-texto" });
          r.barra = barra(t("Progreso de la descarga del modelo"), 0, 1);
          return [h("p", { role: "status" }, t("Descargando el modelo…")), r.barra, r.texto,
            boton(t("Cancelar la descarga"), { clase: "button--quiet", id: "btn-modelo-cancelar", onclick: async () => { try { await api.arranqueCancelarModelo(); await refrescar(); anunciar(t("Descarga cancelada")); } catch (x) { errorEn(err, x); } } })];
        }, (r) => {
          r.barra.max = m.bytes_total || 1; r.barra.value = m.bytes_hechos;
          r.texto.textContent = `${tam(m.bytes_hechos)} de ${tam(m.bytes_total)} (${pct(m.bytes_hechos, m.bytes_total)} %)`;
          anunciaAvance(t("Descargando el modelo"), m.bytes_hechos, m.bytes_total, previo);
        });
      } else {
        const omitido = m.estado === "omitido";
        const sinOllama = m.ollama === "no_instalado";
        const falta = sp.modeloFalta > 0;
        const clave = [m.estado, sinOllama ? "sinollama" : "conollama", falta ? "sinsitio" : "sitio"].join("-");
        z.pintar(clave, () => {
          const nodos = [];
          if (omitido) nodos.push(aviso("info", t("Elegiste usar solo tu IA de pago. Si cambias de opinión, puedes descargar el modelo ahora.")));
          if (m.estado === "error") nodos.push(aviso("error", t("No se pudo descargar el modelo. Puedes reintentar o saltar este paso.")));
          if (falta) nodos.push(aviso("warn", frase`No hay espacio suficiente para el modelo: te faltan ${gbRedondeado(sp.modeloFalta)}. Puedes saltar este paso.`));
          else if (sinOllama) nodos.push(
            h("p", null, t("Para usar un modelo local necesitas Ollama, un programa gratuito que lo ejecuta. Instálalo desde su página oficial; cuando termines, vuelve aquí y esta pantalla lo detecta sola.")),
            h("a", { class: "button", id: "enlace-ollama", href: "https://ollama.com/download", target: "_blank", rel: "noopener noreferrer" }, t("Instalar Ollama (abre su página oficial)")),
            h("p", { class: "text-soft", role: "status" }, t("Buscando Ollama en tu equipo…")));
          else nodos.push(boton(t("Descargar el modelo recomendado"), { id: "btn-modelo-descargar", onclick: instalar }));
          nodos.push(omitido ? null : btnSaltar());
          return nodos;
        });
      }
    },
  };
}

function pasoIa() {
  const salida = h("div", { class: "stack", "aria-live": "polite" });
  const intentar = async (reemplazo) => {
    conectar.disabled = true;
    reemplazar(salida, h("p", { role: "status" }, t("Buscando tus aplicaciones…")));
    try {
      const r = await api.arranqueConectarIa("auto", reemplazo);
      const filas = (r.resultados || []).map((x) => h("li", null, h("strong", null, CLIENTES[x.cliente] || x.cliente), ": ", RESULTADOS[x.resultado] || t("Sin cambios.")));
      const reiniciar = (r.reiniciar || []).map((c) => CLIENTES[c] || c);
      const hayDistinto = (r.resultados || []).some((x) => x.resultado === "distinto");
      reemplazar(salida,
        filas.length ? h("ul", { class: "arranque__lista" }, ...filas) : aviso("warn", t("No encontramos Codex, Claude Code, Claude Desktop, OpenCode ni OpenClaw en este equipo. Puedes conectar tu IA más tarde.")),
        ...(r.resultados || []).filter((x) => x.bloque).map(bloqueManual),
        reiniciar.length ? aviso("info", frase`Reinicia ${reiniciar.join(" y ")} para que reconozca la conexión.`) : null,
        hayDistinto ? h("div", { class: "stack" },
          h("p", null, t("Ya tenías una conexión anterior con ese nombre. Si quieres que Ferimenty la deje apuntando a esta app, reemplázala.")),
          boton(t("Reemplazar la conexión anterior"), { id: "btn-reemplazar", onclick: () => intentar(true) })) : null);
      conectar.lastChild.textContent = t("Volver a intentar");
      sig.lastChild.textContent = t("Continuar");
      anunciar(t("Conexión terminada"));
    } catch (e) { errorEn(salida, e); }
    conectar.disabled = false;
  };
  const conectar = boton(t("Conectar mi IA"), { id: "btn-conectar", onclick: () => intentar(false) });
  const sig = boton(t("Ahora no"), { clase: "button--quiet", id: "btn-ia-sig", onclick: () => ir(7) });
  return {
    nodos: [
      h("p", null, t("Si usas Codex, Claude Code, Claude Desktop, OpenCode u OpenClaw, Ferimenty puede conectarse con ellos con un solo botón para que escriban tus guiones. En Codex y Claude Code deja además instaladas sus skills para que sepan hacer videos con movimiento. Es opcional.")),
      h("div", { class: "arranque__acciones" }, atras(5), conectar, sig),
      salida,
    ],
    actualizar() {},
  };
}

function pasoListo() {
  const listo = h("div", { class: "stack" });
  return {
    nodos: [listo],
    actualizar(e) {
      if (!e.completo) {
        reemplazar(listo, aviso("warn", t("Todavía falta algo obligatorio: aceptar los documentos y descargar la voz.")), boton(t("Volver a lo que falta"), { onclick: () => ir(!e.terminos.aceptados ? 1 : 4) }));
        return;
      }
      reemplazar(listo,
        h("p", null, t("Tu voz está lista y Ferimenty ya puede trabajar en tu equipo.")),
        h("ul", { class: "arranque__lista" },
          h("li", null, t("Documentos aceptados.")),
          h("li", null, t("Voz de calidad lista.")),
          h("li", null, e.modelo_local.estado === "listo" ? t("Modelo local listo.") : t("Usarás tu IA de pago (puedes añadir un modelo local después, en Conexiones).")),
          h("li", null, t("Tu cuenta es opcional: puedes iniciar sesión o cerrarla cuando quieras en "), h("a", { href: "/configuracion.html" }, t("Configuración")), ".")),
        h("div", { class: "arranque__acciones" }, h("a", { class: "button", id: "btn-a-proyectos", href: "/" }, t("Ir a mis proyectos"))));
    },
  };
}
const RENDER = { 1: paso1, 2: pasoCuenta, 3: pasoEquipo, 4: pasoVoz, 5: pasoModelo, 6: pasoIa, 7: pasoListo };

// ---------------------------------------------------------------- arranque
function pasoInicial() {
  if (parametro("repetir")) return 1;
  if (!est.terminos.aceptados) return 1;
  if (est.cuenta && !est.cuenta.decidido) return 2;
  if (est.voz.estado !== "listo") return 3;
  if (!modeloListoOSaltado()) return 5;
  return 6;
}

async function iniciar() {
  try {
    est = await api.arranque();
    ir(pasoInicial(), { foco: false });
  } catch (e) {
    zonaPaso.setAttribute("aria-busy", "false");
    reemplazar(zonaPaso, h("h2", { id: "paso-titulo", class: "arranque__titulo" }, t("No pudimos leer el estado")), aviso("error", mensajeError(e)), boton(t("Reintentar"), { onclick: () => location.reload() }));
  }
}
iniciar();
