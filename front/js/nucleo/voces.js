// Rótulos de voz compartidos por el selector de proyecto nuevo y el editor de escenas.
// La calidad y el origen se dicen con palabras, no solo con un color.

/** «Lucía (es-MX) · calidad alta» / «Monica (es-ES) · calidad básica» / «Mi voz · propia». */
export function etiquetaVoz(v) {
  const partes = [`${v.nombre} (${v.idioma})`];
  if (v.tipo === "sample") partes.push("tu voz");
  else if (v.genero === "f") partes.push("femenina");
  else if (v.genero === "m") partes.push("masculina");
  if (v.calidad === "baja") partes.push("calidad básica");
  else if (v.calidad === "alta") partes.push("calidad alta");
  if (v.requiere_modelo) partes.push("requiere descargar el modelo");
  return partes.join(" · ");
}

/** Orden del selector: voces de calidad primero, luego propias, luego las básicas; español antes. */
export function ordenarVoces(voces) {
  const rango = (v) => (v.calidad === "alta" && v.tipo !== "sample" ? 0 : v.tipo === "sample" ? 1 : 2);
  return [...voces].sort((a, b) => rango(a) - rango(b) || Number(b.idioma.startsWith("es")) - Number(a.idioma.startsWith("es")));
}

export function formatoBytes(n) {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1).replace(".", ",")} GB`;
  return `${Math.round(n / 1e6)} MB`;
}
