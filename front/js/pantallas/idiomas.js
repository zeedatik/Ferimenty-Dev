import { t, frase } from "../nucleo/idioma.js";
// Versiones del video por idioma: barra sobre el reproductor para cambiar de una a otra o crear la que falta.
import * as api from "../nucleo/api.js";
import { h } from "../nucleo/dom.js";

const IDIOMAS = { es: ["🇲🇽", t("Español")], en: ["🇺🇸", t("Inglés")] };
const nombre = (l) => (IDIOMAS[l] || ["", l.toUpperCase()])[1];

const clave = (id) => "fer-idioma:" + id;
/** La versión que la persona dejó elegida al abrir el proyecto original. */
export function versionElegida(id) {
  try { return localStorage.getItem(clave(id)) || id; } catch { return id; }
}
export function recordarVersion(original, elegida) {
  try {
    if (original === elegida) localStorage.removeItem(clave(original));
    else localStorage.setItem(clave(original), elegida);
  } catch { /* sin almacenamiento: la elección vale solo en esta vista */ }
}

function avance(v) {
  if (v.estado === "traduciendo") return t("traduciendo…");
  if (v.trabajo) return `${Math.round(v.trabajo.porcentaje)} %`;
  if (v.estado === "error") return t("no se pudo crear");
  return v.video ? "" : t("sin video todavía");
}

/** Línea de estado bajo la barra: qué está pasando con las versiones que no están listas. */
function detalle(versiones, activo, error) {
  const lineas = versiones.flatMap((v) => {
    if (v.estado === "traduciendo") return [frase`${nombre(v.idioma)}: traduciendo el guion.`];
    if (v.trabajo) return [frase`${nombre(v.idioma)}: ${v.trabajo.mensaje || t("en proceso")} (${Math.round(v.trabajo.porcentaje)} %).`];
    if (v.estado === "error") return [frase`${nombre(v.idioma)}: ${v.mensaje || t("no se pudo crear")}`];
    if (v.fallo && !v.video) return [frase`${nombre(v.idioma)}: ${v.fallo}`];
    return [];
  });
  if (error) lineas.push(error);
  return lineas.length ? h("p", { class: "text-small text-soft result-langs__status", role: "status" }, lineas.join(" ")) : null;
}

/**
 * Botones de idioma. `versiones` es `salidas.idiomas` (el original primero). `alElegir(proyecto)` cambia de versión y
 * `alCrear(idioma)` pide la que falta. `labios` ({ valor, alCambiar }) ofrece la
 * sincronía opcional en 3D; sin ella se conserva el movimiento del original.
 */
export function barraIdiomas({ versiones, activo, ocupado, error, alElegir, alCrear, labios }) {
  const hechos = versiones.filter((v) => v.proyecto && v.estado !== "error");
  const pendientes = versiones.filter((v) => !v.proyecto && v.estado === "traduciendo");
  const faltan = Object.keys(IDIOMAS).filter((l) => ![...hechos, ...pendientes].some((v) => v.idioma === l));
  const conVideo = versiones.some((v) => v.original && v.video);
  const contenido = (l, extra) => [
    h("span", { "aria-hidden": "true" }, (IDIOMAS[l] || [""])[0]),
    h("span", null, nombre(l)),
    extra ? h("span", { class: "text-small text-soft" }, "· " + extra) : null,
  ];
  const botones = [
    ...hechos.map((v) => h("button", {
      type: "button", class: "button button--quiet", id: "idioma-" + v.idioma, lang: v.idioma,
      "aria-pressed": v.proyecto === activo ? "true" : "false",
      onclick: () => { if (v.proyecto !== activo) alElegir(v.proyecto); },
    }, ...contenido(v.idioma, avance(v)))),
    ...pendientes.map((v) => h("button", { type: "button", class: "button button--quiet", id: "idioma-" + v.idioma, disabled: true }, ...contenido(v.idioma, avance(v)))),
    ...(conVideo ? faltan : []).map((l) => h("button", {
      type: "button", class: "button button--quiet button--add", id: "btn-variante-" + l, disabled: ocupado,
      onclick: () => alCrear(l),
    }, h("span", { "aria-hidden": "true" }, "+"), h("span", null, frase`Crear en ${nombre(l)}`))),
  ];
  const opcion = labios && conVideo && faltan.length ? h("label", { class: "result-langs__lips text-small text-soft", title: t("Sin marcar, los personajes mueven la boca igual que en el original.") },
    h("input", { type: "checkbox", id: "variante-labios", checked: labios.valor, disabled: ocupado, onchange: (e) => labios.alCambiar(e.target.checked) }),
    t("Ajustar labios")) : null;
  return [
    h("div", { class: "result-tools__group row", role: "group", "aria-label": t("Idioma del video") },
      h("span", { class: "text-small text-soft" }, t("Idioma")), ...botones, opcion),
    detalle(versiones, activo, error),
  ];
}

export const crearVersion = (original, idioma, labios) => api.crearVariante(original, { language: idioma, start: true, lip_sync: labios });
