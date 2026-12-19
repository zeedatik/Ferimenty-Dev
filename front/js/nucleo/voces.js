import { lengua, t } from "./idioma.js";
// Rótulos de voz compartidos por el selector de proyecto nuevo y el editor de escenas.
// La calidad y el origen se dicen con palabras, no solo con un color.

/** «Lucía (es-MX) · calidad alta» / «Monica (es-ES) · calidad básica» / «Mi voz · propia». */
export function etiquetaVoz(v) {
  const partes = [`${v.nombre} (${v.idioma})`];
  if (v.tipo === "sample") partes.push(t("tu voz"));
  else if (v.genero === "f") partes.push(t("femenina"));
  else if (v.genero === "m") partes.push(t("masculina"));
  if (v.calidad === "baja") partes.push(t("calidad básica"));
  else if (v.calidad === "alta") partes.push(t("calidad alta"));
  if (v.requiere_modelo) partes.push(t("requiere descargar el modelo"));
  return partes.join(" · ");
}

/** Primero el idioma del proyecto, luego la calidad. */
export function ordenarVoces(voces, idioma = "es") {
  const rango = (v) => (v.calidad === "alta" && v.tipo !== "sample" ? 0 : v.tipo === "sample" ? 1 : 2);
  return [...voces].sort((a, b) => Number(lengua(b.idioma) === idioma) - Number(lengua(a.idioma) === idioma) || rango(a) - rango(b));
}

export function formatoBytes(n) {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1).replace(".", ",")} GB`;
  return `${Math.round(n / 1e6)} MB`;
}
