// Traduce los codigos del servidor (docs/14 §3.3) a mensajes propios.
// Nunca se pintan mensajes crudos del servidor ni trazas.

const MENSAJES = {
  RED: "No hay conexión con el servidor de Ferimenty. Comprueba que está en marcha.",
  NOT_FOUND: "No se encontró lo que buscas.",
  INVALID_TRANSITION: "Esa acción no esta disponible en el estado actual del proyecto.",
  STAGE_RUNNING: "Ya hay un trabajo en curso en este proyecto.",
  CONFLICT: "El proyecto cambió mientras lo editabas. Recarga e inténtalo de nuevo.",
  SCHEMA_INVALID: "Los datos no son válidos. Revisa los campos marcados.",
  RESOURCE_BUSY: "El equipo está ocupado con otro trabajo pesado. Inténtalo en un momento.",
  CANCELLED: "La operación se canceló.",
  EXTERNAL: "Un servicio externo (modelo, voz o video) falló. Inténtalo de nuevo.",
  LLM_OUTPUT: "El modelo devolvió una respuesta que no se pudo usar. Inténtalo de nuevo.",
  TOOL_MISSING: "Falta una herramienta en este equipo (ffmpeg, Chromium u Ollama). Mira Estado del sistema.",
  PATH_DENIED: "Ruta no permitida.",
  INTERNAL: "Error interno del servidor.",
};

export function mensajeError(e) {
  if (!e) return "Ocurrió un error inesperado.";
  const codigo = e.code || "";
  if (MENSAJES[codigo]) return MENSAJES[codigo];
  if (e.status === 404) return MENSAJES.NOT_FOUND;
  if (e.status === 409) return MENSAJES.STAGE_RUNNING;
  if (e.status >= 500) return MENSAJES.INTERNAL;
  return "No se pudo completar la acción.";
}

export const esConflictoEtapa = (e) => !!e && e.status === 409 && (e.code === "STAGE_RUNNING" || !e.code);
