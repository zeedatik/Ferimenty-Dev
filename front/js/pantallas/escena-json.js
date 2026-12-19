import { t } from "../nucleo/idioma.js";
// Panel de la spec JSON de una escena: ver, editar, validar, aplicar y capturar.
import * as api from "../nucleo/api.js";
import { h, icono, reemplazar, boton, aviso, anunciar } from "../nucleo/dom.js";
import { mensajeError } from "../nucleo/errores.js";
import { ESTADO_ESCENA } from "../nucleo/formato.js";
import { seccionBrief } from "./escena-brief.js";

const ORIGEN = { llm: "modelo de lenguaje", plantilla: "plantilla de respaldo", manual: "edición manual", cliente_mcp: "cliente MCP" };

/** Aplica {path, value} (puntero JSON simple) sobre una copia del objeto. */
function aplicarFix(obj, fix) {
  const partes = fix.path.split("/").slice(1).map((p) => p.replace(/~1/g, "/").replace(/~0/g, "~"));
  if (!partes.length) return fix.value;
  let cur = obj;
  for (const p of partes.slice(0, -1)) {
    if (cur[p] === null || typeof cur[p] !== "object") cur[p] = {};
    cur = cur[p];
  }
  cur[partes.at(-1)] = fix.value;
  return obj;
}

function pintarIncidencias(cont, rep, alAplicarFix) {
  if (!rep) return reemplazar(cont);
  const lista = (items, tipo) => items.map((i) => h("li", { class: "issue issue--" + tipo },
    icono(tipo === "error" ? "error" : "aviso"),
    h("div", null,
      h("p", null, h("strong", null, i.code), h("span", { class: "mono" }, i.path ? " " + i.path : ""), " · ", i.message),
      i.hint ? h("p", { class: "text-small text-soft" }, "Sugerencia: " + i.hint) : null,
      i.fix && alAplicarFix ? boton(t("Aplicar la corrección"), { clase: "button--quiet", onclick: () => alAplicarFix(i.fix) }) : null)));
  const errs = rep.errors || [], avs = rep.warnings || [];
  const vision = rep.metrics?.vision;
  const observado = vision?.observations;
  const rasgos = [
    ["glasses", t("gafas", "glasses")],
    ["raised_hand", t("mano levantada", "raised hand")],
    ["cut_off_head", t("cabeza recortada", "cropped head")],
    ["floating", t("figura sin apoyo", "floating figure")],
  ];
  reemplazar(cont,
    vision?.status === "reviewed" && observado ? h("details", null,
      h("summary", null, t("Revisión visual local", "Local visual review") + " · " + vision.model),
      h("ul", null, rasgos.map(([k, nombre]) => h("li", null, nombre + " · " +
        (observado[k] === "yes" ? t("sí", "yes") : observado[k] === "no" ? "no" : t("sin confirmar", "uncertain")))))) : null,
    errs.length ? h("div", { role: "alert" }, h("h4", { class: "subhead" }, `${errs.length} error${errs.length === 1 ? "" : "es"}`), h("ul", { role: "list", class: "issues" }, lista(errs, "error"))) : null,
    avs.length ? h("div", { role: "status" }, h("h4", { class: "subhead" }, `${avs.length} advertencia${avs.length === 1 ? "" : "s"}`), h("ul", { role: "list", class: "issues" }, lista(avs, "warn"))) : null,
    !errs.length && !avs.length ? h("p", { class: "status-line", role: "status" }, icono("hecha"), h("span", null, t("La spec es válida y no tiene advertencias."))) : null);
}

/**
 * renderSpec(cont, { id, beat, bloqueado, alCambiar(), alRegenerar(modo) })
 */
export function renderSpec(cont, { id, beat, bloqueado, alCambiar, alRegenerarPlantilla }) {
  const esc = beat.escena;
  const area = h("textarea", { class: "code", rows: 18, spellcheck: "false", autocomplete: "off", "aria-label": t("Spec de la escena en JSON"), id: "spec-json", disabled: bloqueado });
  area.value = esc ? JSON.stringify(esc.spec, null, 2) : "";
  const resultado = h("div", { class: "spec__result" });
  const errorLocal = h("div", { role: "alert" });

  const leer = () => {
    reemplazar(errorLocal);
    if (!area.value.trim()) { reemplazar(errorLocal, aviso("error", t("Escribe o pega una spec en JSON."))); return null; }
    try { return JSON.parse(area.value); }
    catch (e) { reemplazar(errorLocal, aviso("error", "El JSON no es válido: " + e.message)); area.focus(); return null; }
  };
  const alFix = (fix) => {
    const spec = leer(); if (!spec) return;
    area.value = JSON.stringify(aplicarFix(spec, fix), null, 2);
    anunciar(t("Corrección aplicada. Vuelve a validar."));
    reemplazar(resultado, aviso("info", t("Corrección aplicada en el texto. Valida de nuevo para comprobarla.")));
  };
  const ocupar = async (btn, texto, fn) => {
    const orig = btn.querySelector("span").textContent;
    btn.disabled = true; btn.querySelector("span").textContent = texto;
    try { await fn(); } finally { btn.disabled = bloqueado; btn.querySelector("span").textContent = orig; }
  };

  const original = area.value;
  const bValidar = boton(t("Validar"), { clase: "button--quiet", disabled: bloqueado, onclick: () => ocupar(bValidar, t("Validando..."), async () => {
    const spec = leer(); if (!spec) return;
    try {
      if (area.value !== original) {
        // Texto editado: el servidor valida al recibirlo (PUT sin captura) y solo lo guarda si es valido.
        const r = await api.guardarSpec(id, beat.id, spec, false);
        pintarIncidencias(resultado, r.validation, alFix);
        if (r.ok) await alCambiar();
      } else {
        pintarIncidencias(resultado, await api.validarEscena(id, beat.id, "esquema"), alFix);
      }
    } catch (e) { reemplazar(resultado, aviso("error", mensajeError(e))); }
  }) });
  const bAplicar = boton(t("Aplicar y capturar"), { disabled: bloqueado, onclick: () => ocupar(bAplicar, t("Capturando..."), async () => {
    const spec = leer(); if (!spec) return;
    try {
      const r = await api.guardarSpec(id, beat.id, spec, true);
      pintarIncidencias(resultado, r.validation, alFix);
      if (r.ok) { anunciar(t("Spec aplicada y escena capturada")); await alCambiar(); }
    } catch (e) { reemplazar(resultado, aviso("error", mensajeError(e))); }
  }) });
    const bPlantilla = boton(t("Usar plantilla de respaldo"), { clase: "button--quiet", disabled: bloqueado, onclick: () => alRegenerarPlantilla() });

  reemplazar(cont,
    h("h3", { class: "subhead" }, t("Spec de la escena")),
    h("p", { class: "field__help" }, t("Validar comprueba el esquema y guarda la spec si es válida; Aplicar y capturar además genera el PNG.")),
    esc ? h("p", { class: "text-small text-soft" },
      `Estado: ${ESTADO_ESCENA[esc.estado] || esc.estado} · origen: ${ORIGEN[esc.origen] || esc.origen} · intentos: ${esc.intentos} · hash ${esc.spec_hash.slice(0, 8)}`)
      : h("p", { class: "text-soft" }, t("Esta escena aún no tiene spec. Genera la escena o pega una spec en JSON.")),
    h("label", { class: "sr-only", for: "spec-json" }, t("Spec de la escena en JSON")),
    area, errorLocal,
    h("div", { class: "row" }, bValidar, bAplicar, bPlantilla),
    resultado,
    esc ? seccionBrief({ id, beat }) : null);
  if (esc && esc.informe) pintarIncidencias(resultado, esc.informe, alFix);
}
