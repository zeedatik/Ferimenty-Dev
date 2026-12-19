import { t } from "../nucleo/idioma.js";
// Panel de solo lectura: contexto (brief) y dirección vigente de una escena (contrato v7).
import * as api from "../nucleo/api.js";
import { h, reemplazar, aviso } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";

const AUTORIA = { single: "una llamada por escena", two_stage: "dos etapas: dirección y spec" };
const TAMANO = { small: "pequeño", medium: "mediano", large: "grande" };

const fila = (nombre, valor) => (valor ? h("div", { class: "kv" }, h("dt", null, nombre), h("dd", null, valor)) : null);

function pintar(cont, vista) {
  const { brief, direction: d } = vista;
  const memoria = { approved: "memoria aprobada del guion", derived: "derivada de los personajes del proyecto", none: "sin memoria" }[brief.memory_source];
  reemplazar(cont,
    h("p", { class: "text-small text-soft" },
      `Autoría: ${AUTORIA[vista.scene_authoring] || vista.scene_authoring} · contexto ${brief.hash.slice(0, 8)} · ${memoria}`),
    vista.direction_stale ? aviso("info", t("La dirección se escribió con otro contexto (memoria, tono, estilo o narración cambiaron). Regenera la escena para actualizarla.")) : null,
    h("h4", { class: "subhead" }, t("Dirección de la escena")),
    d ? h("dl", { class: "kvlist" },
      fila(t("Título"), d.title),
      fila(t("Acción"), d.action),
      fila(t("Punto focal"), d.focal_point),
      fila(t("Composición"), d.composition),
      fila(t("Personajes"), (d.cast || []).map((c) => `${c.who}: ${c.intent} (${TAMANO[c.size] || c.size})`).join(" · ")),
      fila(t("Props"), (d.props || []).join(", ")),
      fila(t("Jerarquía"), d.emphasis),
      fila(t("Dato destacado"), d.data_point),
      fila(t("Tono y estilo"), d.mood))
      : h("p", { class: "text-soft" }, t("Esta escena no tiene dirección guardada. En el modo de dos etapas se escribe al generarla.")),
    h("h4", { class: "subhead" }, t("Contexto que recibe el modelo")),
    h("dl", { class: "kvlist" },
      fila(t("Lugar"), brief.setting ? `${brief.setting.place} · ${brief.setting.era} · ${brief.setting.backdrop}` : "sin memoria de la historia"),
      fila(t("Reparto del beat"), brief.cast.map((c) => `${c.name} (${c.symbol_id}): ${c.anchor}`).join(" · ") || "ninguno declarado"),
      fila(t("Tono"), brief.tone.map((t) => `${t.id}: ${t.directive}`).join(" · ") || "sin tono elegido"),
      fila(t("Estilo"), `${brief.style.preset} · paleta ${brief.style.palette.join(", ")}`),
      fila(t("Lienzo"), `${brief.canvas.aspect} · ${brief.canvas.width}×${brief.canvas.height} px`),
      fila(t("Hallazgos previos"), brief.findings?.map((f) => f.code).join(", "))));
}

/** Sección plegable que carga el brief al abrirse. */
export function seccionBrief({ id, beat }) {
  const cont = h("div", { class: "brief__body" });
  const det = h("details", { class: "brief" }, h("summary", null, t("Dirección y contexto (solo lectura)")), cont);
  let cargado = false;
  det.addEventListener("toggle", async () => {
    if (!det.open || cargado) return;
    cargado = true;
    reemplazar(cont, h("p", { class: "text-soft", role: "status" }, t("Cargando...")));
    try { pintar(cont, await api.obtenerBrief(id, beat.id)); }
    catch (e) { cargado = false; reemplazar(cont, aviso("error", mensajeError(e))); }
  });
  return det;
}
