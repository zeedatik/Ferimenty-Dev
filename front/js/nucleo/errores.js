import { t } from "./idioma.js";
// Traduce los codigos del servidor (docs/14 §3.3) a mensajes propios.
// Nunca se pintan mensajes crudos del servidor ni trazas.

const MENSAJES = {
  RED: t("No hay conexión con el servidor de Ferimenty. Comprueba que está en marcha."),
  NOT_FOUND: t("No se encontró lo que buscas."),
  INVALID_TRANSITION: t("Esa acción no esta disponible en el estado actual del proyecto."),
  IA_CONTROLA: t("Tu IA está trabajando en este proyecto. Espera a que termine o retoma el control desde el aviso del proyecto."),
  STAGE_RUNNING: t("Ya hay un trabajo en curso en este proyecto."),
  CONFLICT: t("El proyecto cambió mientras lo editabas. Recarga e inténtalo de nuevo."),
  SCHEMA_INVALID: t("Los datos no son válidos. Revisa los campos marcados."),
  RESOURCE_BUSY: t("El equipo está ocupado con otro trabajo pesado. Inténtalo en un momento."),
  CANCELLED: t("La operación se canceló."),
  EXTERNAL: t("Un servicio externo (modelo, voz o video) falló. Inténtalo de nuevo."),
  LLM_OUTPUT: t("El modelo devolvió una respuesta que no se pudo usar. Inténtalo de nuevo."),
  TOOL_MISSING: t("Falta una herramienta en este equipo (ffmpeg, Chromium u Ollama). Mira Estado del sistema."),
  PATH_DENIED: t("Ruta no permitida."),
  INTERNAL: t("Error interno del servidor."),
  // Cuenta y límite diario de videos (docs/18 DD-1). Código estable del servidor, en minúsculas.
  quota_exceeded: t("Ya usaste los videos de hoy. Con una cuenta o un plan con más videos puedes seguir creando; también puedes volver mañana."),
  SIN_CONEXION: t("No pudimos conectar con Ferimenty ahora. Puedes continuar sin cuenta y vincularla después."),
};

// Rechazos de la réplica de voz (contrato v14): vienen en details.errors[].code con SCHEMA_INVALID.
const MENSAJES_VOZ = {
  sample_empty: t("La muestra está vacía. Elige un audio con tu voz."),
  sample_too_large: t("La muestra pesa demasiado (máximo 25 MB). Usa un audio de unos 30 segundos."),
  sample_format: t("El archivo no es un audio admitido. Usa WAV, MP3, OGG, FLAC, M4A o WebM."),
  sample_malformed: t("No se pudo leer el audio. Exporta la grabación de nuevo como WAV o MP3."),
  sample_no_audio: t("El archivo no contiene una pista de audio."),
  sample_not_audio_only: t("El archivo trae video u otras pistas. Sube solo el audio."),
  sample_too_short: t("La muestra es demasiado corta. Graba entre 20 y 30 segundos (mínimo 3)."),
  sample_too_long: t("La muestra es demasiado larga (máximo 60 segundos). Recórtala a unos 30."),
  sample_silent: t("La muestra casi no tiene sonido. Graba más cerca del micrófono."),
  consent_missing: t("Marca las cuatro declaraciones para continuar."),
  adult_required: t("Hay que confirmar que eres mayor de edad."),
  attestation_outdated: t("El texto de la atestación cambió. Recarga la página y léelo de nuevo."),
  voice_limit: t("Ya tienes el máximo de voces propias (3). Olvida una antes de añadir otra."),
  voice_engine_not_ready: t("Descarga primero el modelo de voz."),
};

// Animación 3D: también llegan en details.errors[].code.
const MENSAJES_3D = {
  "3d_scenes_missing": t("Este proyecto está en Animado 3D y todavía no tiene escenas 3D. Pídelas a tu IA de pago conectada por MCP o cambia a 2D en «Editar detalles»."),
  "3d_engine_missing": t("Este equipo no tiene el motor 3D. Cambia el proyecto a 2D en «Editar detalles»."),
  "3d_unavailable": t("El 3D no está disponible en esta instalación. Cambia el proyecto a 2D en «Editar detalles»."),
  "3d_needs_paid_ai": t("El 3D lo anima tu IA de pago: elige un modo con IA de pago o usa 2D."),
  "3d_needs_animated": t("El 3D necesita el motor animado."),
};

export function mensajeError(e) {
  if (!e) return t("Ocurrió un error inesperado.");
  const detalle = e.details?.errors?.[0]?.code;
  if (detalle && MENSAJES_VOZ[detalle]) return MENSAJES_VOZ[detalle];
  if (detalle && MENSAJES_3D[detalle]) return MENSAJES_3D[detalle];
  const codigo = e.code || "";
  if (MENSAJES[codigo]) return MENSAJES[codigo];
  if (e.status === 404) return MENSAJES.NOT_FOUND;
  if (e.status === 409 && e.code === "IA_CONTROLA") return MENSAJES.IA_CONTROLA;
  if (e.status === 409) return MENSAJES.STAGE_RUNNING;
  if (e.status >= 500) return MENSAJES.INTERNAL;
  return t("No se pudo completar la acción.");
}

/** `true` si el servidor rechazó la acción porque se acabó la cuota diaria de videos. */
export const esCuotaAgotada = (e) => !!e && e.code === "quota_exceeded";

/** `true` si la cuenta no se pudo consultar por falta de conexión con el servicio (red caída o servicio no disponible). */
export const esSinConexion = (e) => !!e && (e.code === "RED" || e.code === "SIN_CONEXION" || e.status === 0 || e.status === 502 || e.status === 503 || e.status === 504);

export const esConflictoEtapa = (e) => !!e && e.status === 409 && (e.code === "STAGE_RUNNING" || !e.code);
