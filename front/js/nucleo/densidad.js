import { frase } from "./idioma.js";
// Densidad de escenas (contrato v15): espejo de `ferimenty_domain::logic::density`. El servidor manda;
// esto solo calcula el resultado esperado que se muestra al elegir el modo.
export const MIN_NODOS = 3;
export const MAX_NODOS = 200;
export const MIN_RITMO = 1.5;
export const MIN_PLANO_SEG = 1.5;
// Espejo de `MIN_DURATION_SEG`, `MAX_DURATION_SEG` y `BRIEF_BELOW_SEG` del dominio.
export const MIN_DURACION = 5;
export const MAX_DURACION = 600;
export const BREVE_BAJO = 30;
// Espejo de `BASE_VIDEO_PACE` (una prueba del dominio comprueba que coincidan).
export const RITMO_BASE = 1.15;
// Multiplicadores sobre el ritmo base; 1,3 es `MAX_USER_SPEED` (~1,5 real).
export const VELOCIDADES = [1, 1.1, 1.2, 1.3];
/** Aceleración real del video: sin `ritmo_video` (proyecto anterior) no se acelera. */
export const ritmoReal = (ajustes) => (ajustes?.ritmo_video ? RITMO_BASE * Math.min(ajustes.ritmo_video, VELOCIDADES.at(-1)) : 1);
/** Las opciones muestran la aceleración real, no el multiplicador guardado. */
export const etiquetaVelocidad = (v) => {
  const real = `${Math.round(RITMO_BASE * Math.min(v, VELOCIDADES.at(-1)) * 100 + 1e-6) / 100}x`;
  return v === 1 ? `Normal (${real})` : real;
};
const PALABRAS_POR_SEG = 2.7;
const limita = (n, a, b) => Math.min(b, Math.max(a, n));
const coma = (n) => String(Math.round(n * 10) / 10).replace(".", ",");

export const nodosPorRitmo = (duracion, segundos) => (segundos > 0 ? limita(Math.round(duracion / segundos), MIN_NODOS, MAX_NODOS) : MIN_NODOS);

/** Imágenes exactas propuestas: las de siempre, o una cada ~3 s en un video breve. */
export const nodosPredeterminados = (duracion, general = 12) =>
  (duracion >= MIN_DURACION && duracion < BREVE_BAJO ? nodosPorRitmo(duracion, 3) : general);

const esBreve = (duracion) => duracion >= MIN_DURACION && duracion < BREVE_BAJO;

export function rangoAutomatico(duracion) {
  // Video breve: una toma por frase, y ninguna de menos de 2 s.
  if (esBreve(duracion)) return [1, Math.max(1, Math.min(Math.floor(duracion / 2), nodosPorRitmo(duracion, 3)))];
  const max = limita(Math.round(duracion / 2.5), MIN_NODOS, MAX_NODOS);
  return [limita(Math.round(duracion / 8), MIN_NODOS, max), max];
}

/** Fragmento `ajustes` para la API: `nodos_objetivo` y `densidad`. */
export function densidadApi({ modo, nodos, segundos }, duracion) {
  if (modo === "ritmo") return { nodos_objetivo: nodosPorRitmo(duracion, segundos), densidad: { modo: "ritmo", segundos } };
  // En un breve `nodos_objetivo` es solo el tope guardado (el servidor exige 3 como mínimo).
  if (modo === "automatico") return { nodos_objetivo: esBreve(duracion) ? nodosPorRitmo(duracion, 3) : rangoAutomatico(duracion)[1], densidad: { modo: "automatico" } };
  return { nodos_objetivo: nodos, densidad: { modo: "cantidad" } };
}

/** Texto del resultado esperado y avisos de compatibilidad con la voz. */
export function resumenDensidad({ modo, nodos, segundos, velocidad = 1 }, duracion) {
  const palabrasPorSeg = PALABRAS_POR_SEG * RITMO_BASE * velocidad;
  const avisos = [];
  let texto;
  let ideal;
  if (modo === "automatico") {
    const [min, max] = rangoAutomatico(duracion);
    ideal = (min + max) / 2;
    texto = frase`Entre ${min} y ${max} imágenes, según la historia (de 1 cada ${coma(duracion / max)} s a 1 cada ${coma(duracion / min)} s).`;
  } else {
    ideal = modo === "ritmo" ? nodosPorRitmo(duracion, segundos) : nodos;
    texto = Number.isFinite(ideal) && ideal > 0 ? frase`≈ ${ideal} imágenes, 1 cada ${coma(duracion / ideal)} s.` : "";
    if (modo === "ritmo" && duracion / segundos < MIN_NODOS) avisos.push(frase`con ese ritmo salen menos de ${MIN_NODOS} imágenes; se usarán ${MIN_NODOS}.`);
  }
  const cada = duracion / ideal;
  if (cada < MIN_PLANO_SEG) avisos.push(frase`una imagen cada ${coma(cada)} s es más rápido que el mínimo legible de ${MIN_PLANO_SEG} s.`);
  else if (cada * palabrasPorSeg < 4) avisos.push(frase`la voz diría unas ${Math.round(cada * palabrasPorSeg)} palabras por imagen: muy poco para narrar.`);
  if (cada > 15) avisos.push(frase`una imagen cada ${Math.round(cada)} s se queda mucho tiempo en pantalla; sube la cantidad.`);
  return { texto, avisos, ideal };
}

/** Etiqueta de la cabecera del proyecto según el modo guardado (los proyectos v4 a v14 no lo tienen). */
export function etiquetaDensidad(ajustes, duracion) {
  const d = ajustes.densidad;
  if (!d) return frase`${ajustes.nodos_objetivo} PNG como máximo`;
  if (d.modo === "automatico") return frase`automático, hasta ${ajustes.nodos_objetivo} imágenes`;
  const cada = coma(duracion / ajustes.nodos_objetivo);
  return d.modo === "ritmo"
    ? frase`${ajustes.nodos_objetivo} imágenes (1 cada ${coma(d.segundos)} s)`
    : frase`${ajustes.nodos_objetivo} imágenes exactas (1 cada ${cada} s)`;
}
