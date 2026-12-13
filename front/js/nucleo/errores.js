// Traduce los codigos del servidor (docs/14 §3.3) a mensajes propios.
// Nunca se pintan mensajes crudos del servidor ni trazas.

const MENSAJES = {
  RED: "No hay conexión con el servidor de Ferimenty. Comprueba que está en marcha.",
  NOT_FOUND: "No se encontró lo que buscas.",
  INVALID_TRANSITION: "Esa acción no esta disponible en el estado actual del proyecto.",
  IA_CONTROLA: "Tu IA está trabajando en este proyecto. Espera a que termine o retoma el control desde el aviso del proyecto.",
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
  // Cuenta y límite diario de videos (docs/18 DD-1). Código estable del servidor, en minúsculas.
  quota_exceeded: "Ya usaste los videos de hoy. Con una cuenta o un plan con más videos puedes seguir creando; también puedes volver mañana.",
  SIN_CONEXION: "No pudimos conectar con Ferimenty ahora. Puedes continuar sin cuenta y vincularla después.",
};

// Rechazos de la réplica de voz (contrato v14): vienen en details.errors[].code con SCHEMA_INVALID.
const MENSAJES_VOZ = {
  sample_empty: "La muestra está vacía. Elige un audio con tu voz.",
  sample_too_large: "La muestra pesa demasiado (máximo 25 MB). Usa un audio de unos 30 segundos.",
  sample_format: "El archivo no es un audio admitido. Usa WAV, MP3, OGG, FLAC, M4A o WebM.",
  sample_malformed: "No se pudo leer el audio. Exporta la grabación de nuevo como WAV o MP3.",
  sample_no_audio: "El archivo no contiene una pista de audio.",
  sample_not_audio_only: "El archivo trae video u otras pistas. Sube solo el audio.",
  sample_too_short: "La muestra es demasiado corta. Graba entre 20 y 30 segundos (mínimo 3).",
  sample_too_long: "La muestra es demasiado larga (máximo 60 segundos). Recórtala a unos 30.",
  sample_silent: "La muestra casi no tiene sonido. Graba más cerca del micrófono.",
  consent_missing: "Marca las cuatro declaraciones para continuar.",
  adult_required: "Hay que confirmar que eres mayor de edad.",
  attestation_outdated: "El texto de la atestación cambió. Recarga la página y léelo de nuevo.",
  voice_limit: "Ya tienes el máximo de voces propias (3). Olvida una antes de añadir otra.",
  voice_engine_not_ready: "Descarga primero el modelo de voz.",
};

export function mensajeError(e) {
  if (!e) return "Ocurrió un error inesperado.";
  const detalle = e.details?.errors?.[0]?.code;
  if (detalle && MENSAJES_VOZ[detalle]) return MENSAJES_VOZ[detalle];
  const codigo = e.code || "";
  if (MENSAJES[codigo]) return MENSAJES[codigo];
  if (e.status === 404) return MENSAJES.NOT_FOUND;
  if (e.status === 409 && e.code === "IA_CONTROLA") return MENSAJES.IA_CONTROLA;
  if (e.status === 409) return MENSAJES.STAGE_RUNNING;
  if (e.status >= 500) return MENSAJES.INTERNAL;
  return "No se pudo completar la acción.";
}

/** `true` si el servidor rechazó la acción porque se acabó la cuota diaria de videos. */
export const esCuotaAgotada = (e) => !!e && e.code === "quota_exceeded";

/** `true` si la cuenta no se pudo consultar por falta de conexión con el servicio (red caída o servicio no disponible). */
export const esSinConexion = (e) => !!e && (e.code === "RED" || e.code === "SIN_CONEXION" || e.status === 0 || e.status === 502 || e.status === 503 || e.status === 504);

export const esConflictoEtapa = (e) => !!e && e.status === 409 && (e.code === "STAGE_RUNNING" || !e.code);
