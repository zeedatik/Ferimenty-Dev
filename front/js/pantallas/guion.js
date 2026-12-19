import { t, frase } from "../nucleo/idioma.js";
// Carrusel de versiones del guion con puntuacion del critico y aprobacion.
import { h, icono, reemplazar, boton, confirmar } from "../nucleo/dom.js";
import * as api from "../nucleo/api.js";
import { mensajeError } from "../nucleo/errores.js";

let indice = null;
let cantidadPrevia = 0;

const num = (n) => String(n).replace(".", ",");

const NIVEL_MEMORIA = { basica: "básica", estandar: "estándar", profunda: "profunda" };

function dato(etiqueta, valor) {
  return valor ? h("p", { class: "text-small" }, h("strong", null, etiqueta + ": "), valor) : null;
}
const inferido = (x) => (x.inferred ? h("span", { class: "text-soft" }, " (inferido)") : null);

/** Vista de solo lectura de la memoria extraída (se pide al abrirla). */
function pintarMemoria(cuerpo, datos) {
  const m = datos.memoria;
  if (!m) {
    return reemplazar(cuerpo, h("p", { class: "text-soft" }, "Esta versión aún no tiene memoria extraída. Usa «Volver a extraer»."));
  }
  const p = m.protagonist || {};
  reemplazar(cuerpo,
    datos.obsoleta ? h("div", { class: "notice notice--warn", role: "status" }, icono("aviso"), h("p", null, "El texto cambió después de extraer esta memoria. Vuelve a extraerla.")) : null,
    h("h4", { class: "subhead" }, "Protagonista"),
    h("p", null, h("strong", null, p.name || "—"), p.role ? ` · ${p.role}` : "", inferido(p)),
    dato("Aspecto", p.appearance), dato("Carácter", p.personality), dato("Quiere", p.goal), dato("Defecto", p.flaw),
    (m.characters || []).length ? h("h4", { class: "subhead" }, t("Personajes")) : null,
    ...(m.characters || []).map((c) => h("div", null, h("p", null, h("strong", null, c.name), c.role ? ` · ${c.role}` : "", inferido(c)), dato("Aspecto", c.appearance), dato("Relación", c.relation))),
    (m.locations || []).length ? h("h4", { class: "subhead" }, "Lugares") : null,
    ...(m.locations || []).map((l) => h("div", null, h("p", null, h("strong", null, l.name), ` · ${l.kind === "principal" ? "principal" : "secundario"}`, inferido(l)), dato("Descripción", l.description), dato("Luz", l.light), dato("Hora", l.time_of_day), dato("Clima", l.weather), dato("Colores", (l.colors || []).join(", ")), dato("Objetos", (l.objects || []).join(", ")))),
    (m.recurring_props || []).length ? h("h4", { class: "subhead" }, "Objetos que se repiten") : null,
    ...(m.recurring_props || []).map((o) => h("p", { class: "text-small" }, h("strong", null, o.name), o.description ? ` · ${o.description}` : "")),
    m.tone || (m.motifs || []).length ? h("h4", { class: "subhead" }, "Tono y motivos") : null,
    dato(t("Tono"), m.tone), dato("Motivos", (m.motifs || []).join(", ")),
    m.meta ? h("p", { class: "text-small text-soft" }, `Profundidad ${NIVEL_MEMORIA[m.meta.depth] || m.meta.depth}. Las escenas usan esta memoria solo a través del reparto, el lugar y el estilo.`) : null);
}

function panelMemoria(v, activo, acciones) {
  const cuerpo = h("div", { class: "memory__body" }, h("p", { class: "text-soft" }, t("Cargando...")));
  let cargado = false;
  const detalle = h("details", { class: "memory" },
    h("summary", null, v.continuity ? `Memoria extraída del guion (profundidad ${NIVEL_MEMORIA[v.continuity.meta.depth] || v.continuity.meta.depth})` : t("Memoria del guion: aún no extraída")),
    cuerpo,
    boton(t("Volver a extraer"), { clase: "button--quiet", disabled: activo, onclick: () => acciones.reextraer && acciones.reextraer(v.version) }));
  detalle.addEventListener("toggle", async () => {
    if (!detalle.open || cargado) return;
    cargado = true;
    try { pintarMemoria(cuerpo, await api.memoriaGuion(proyectoId, v.version)); }
    catch (e) { cargado = false; reemplazar(cuerpo, h("div", { class: "notice notice--error", role: "alert" }, h("p", null, mensajeError(e)))); }
  });
  return detalle;
}

let proyectoId = null;

/**
 * renderGuion(contenedor, proyecto, estado, { aprobar(version), reescribir(), generar() })
 * El texto del guion y los comentarios se insertan SIEMPRE como texto (textContent).
 */
export function renderGuion(cont, proyecto, estado, acciones) {
  const versiones = proyecto.guion.versiones;
  proyectoId = proyecto.id;
  const activo = !!estado.job_activo;

  if (!versiones.length) {
    indice = null; cantidadPrevia = 0;
    reemplazar(cont, h("div", { class: "empty" },
      h("p", { class: "empty__text" }, t("Aún no hay guion.")),
      proyecto.estado === "BORRADOR" ? boton(t("Generar guion"), { disabled: activo, onclick: acciones.generar }) : null));
    return;
  }
  if (indice === null || versiones.length !== cantidadPrevia) {
    indice = versiones.length - 1; cantidadPrevia = versiones.length;
  }
  indice = Math.min(Math.max(indice, 0), versiones.length - 1);
  const v = versiones[indice];
  const umbral = proyecto.ajustes.umbral_aprobacion_guion;
  const puntuadas = versiones.filter((x) => x.feedback);
  const mejor = puntuadas.length > 1 ? Math.max(...puntuadas.map((x) => x.feedback.score)) : null;
  const esMejor = mejor !== null && v.feedback && v.feedback.score === mejor;
  const aprobada = proyecto.guion.version_aprobada === v.version;
  const bajoUmbral = v.feedback && v.feedback.score < umbral;
  const puedeAprobar = proyecto.estado === "GUION_GENERADO" && !activo;

  const ir = (d) => { indice += d; renderGuion(cont, proyecto, estado, acciones); cont.querySelector(d < 0 ? "[data-prev]" : "[data-next]")?.focus(); };

  reemplazar(cont, h("div", { class: "carousel", role: "group", "aria-roledescription": "carrusel", "aria-label": t("Versiones del guion") },
    h("div", { class: "carousel__bar" },
      h("button", { type: "button", class: "button button--quiet button--icon", "data-prev": true, "aria-label": t("Versión anterior"), disabled: indice === 0, onclick: () => ir(-1) }, icono("izquierda")),
      h("p", { class: "carousel__title" }, frase`Versión ${v.version} de ${versiones.length}`),
      h("button", { type: "button", class: "button button--quiet button--icon", "data-next": true, "aria-label": t("Versión siguiente"), disabled: indice === versiones.length - 1, onclick: () => ir(1) }, icono("derecha")),
      h("div", { class: "carousel__tags" },
        v.feedback ? h("span", { class: "score" }, h("strong", null, num(v.feedback.score)), " / 10") : h("span", { class: "text-soft" }, t("Sin evaluar")),
        esMejor ? h("span", { class: "tag" }, icono("hecha"), t("Mejor puntuación")) : null,
        aprobada ? h("span", { class: "tag tag--solid" }, icono("hecha"), t("Aprobada")) : null)),
    h("div", { class: "script-text", tabindex: "0", "aria-label": `Texto de la versión ${v.version}` }, v.texto),
    v.feedback ? h("div", { class: "critic" }, h("h3", { class: "subhead" }, t("Comentarios del crítico")), h("p", null, v.feedback.comentarios)) : null,
    panelMemoria(v, activo, acciones),
    bajoUmbral ? h("div", { class: "notice notice--warn", role: "status" }, icono("aviso"), h("p", null, frase`Esta versión está por debajo del umbral (${num(umbral)}).`)) : null,
    puedeAprobar ? h("div", { class: "row" },
      boton(t("Aprobar esta versión"), { onclick: async () => {
        if (bajoUmbral) {
          const si = await confirmar({ titulo: t("Aprobar por debajo del umbral"), texto: frase`La puntuación es ${num(v.feedback.score)} y el umbral es ${num(umbral)}. ¿Aprobar de todos modos?`, aceptar: t("Aprobar") });
          if (!si) return;
        }
        acciones.aprobar(v.version);
      } }),
      boton(t("Pedir otra reescritura"), { clase: "button--quiet", onclick: acciones.reescribir })) : null));
}
