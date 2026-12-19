import { idiomaApp, t, frase } from "./idioma.js";
// Formato de fechas, duraciones, estados y etiquetas legibles.

export const ESTADOS = {
  BORRADOR: { texto: t("Borrador"), glifo: "pendiente" },
  GUION_GENERADO: { texto: t("Guion por revisar"), glifo: "en_curso" },
  GUION_APROBADO: { texto: t("Guion aprobado"), glifo: "hecha" },
  SEGMENTADO: { texto: t("Momentos clave listos"), glifo: "hecha" },
  AUDIO_LISTO: { texto: t("Voz lista"), glifo: "hecha" },
  IMAGENES_LISTAS: { texto: t("Escenas listas"), glifo: "hecha" },
  ENSAMBLADO: { texto: t("Video listo"), glifo: "hecha" },
  EDITADO: { texto: "Editado, falta renderizar", glifo: "en_curso" },
};

export const infoEstado = (estado) => ESTADOS[estado] || { texto: String(estado), glifo: "pendiente" };

export const ETAPA_NOMBRE = {
  script: t("Guion"),
  segment: t("Segmentación"),
  voice: t("Voz"),
  scenes: t("Escenas"),
  assemble: t("Ensamblado"),
};
// Etapa del servidor -> alias de ruta POST /etapas/{...}
export const ETAPA_RUTA = { script: "guion", segment: "segmentar", voice: "audio", scenes: "imagenes", assemble: "ensamblar" };
export const ETAPA_DESDE_RUTA = Object.fromEntries(Object.entries(ETAPA_RUTA).map(([k, v]) => [v, k]));

export const ETAPA_AYUDA = {
  script: t("Escribe el guion y lo evalúa un critico hasta superar el umbral."),
  segment: t("Divide el guion aprobado en momentos clave."),
  voice: t("Sintetiza la voz de cada momento clave y calcula los tiempos."),
  scenes: t("Diseña y captura una imagen PNG por momento clave."),
  assemble: t("Une voz, imágenes y subtítulos en un MP4."),
};
export const ETAPA_VERBO = {
  script: t("Generar guion"),
  segment: t("Segmentar"),
  voice: t("Generar voz"),
  scenes: t("Generar escenas"),
  assemble: t("Renderizar video"),
};

// Estados del proyecto en los que cada etapa puede lanzarse (docs/14 §3.2, required_state_for).
// Es una ayuda de interfaz: el servidor manda y responde 409 INVALID_TRANSITION si no.
export const ESTADOS_PARA_ETAPA = {
  script: ["BORRADOR", "GUION_GENERADO"],
  segment: ["GUION_APROBADO"],
  voice: ["SEGMENTADO"],
  scenes: ["AUDIO_LISTO"],
  assemble: ["IMAGENES_LISTAS", "ENSAMBLADO", "EDITADO"],
};

export const ESTADO_ETAPA = {
  pendiente: { texto: t("Pendiente"), glifo: "pendiente" },
  en_curso: { texto: t("En curso"), glifo: "en_curso" },
  hecha: { texto: t("Hecha"), glifo: "hecha" },
  fallida: { texto: t("Con error"), glifo: "error" },
  cancelada: { texto: t("Cancelada"), glifo: "cancelada" },
  bloqueada: { texto: t("Esperando la etapa anterior"), glifo: "bloqueada" },
};

export const TIPO_BEAT = {
  title: t("Título"), solo: t("Un personaje"), duo: t("Dos personajes"), prop: t("Objeto"), compare: t("Comparación"),
  thought: t("Pensamiento"), alert: t("Alerta"), stat: t("Dato"), quote: t("Cita"), list: t("Lista"), cta: t("Cierre"),
};
export const EMOCION = { neutral: "neutral", tension: t("tensión"), humor: "humor", revelation: t("revelación"), calm: "calma" };
export const FASE = { gancho: "gancho", concepto: "concepto", mecanismo: "mecanismo", ejemplo: "ejemplo", peligro: "peligro", cierre: "cierre" };
export const ESTADO_ESCENA = {
  pendiente: t("Pendiente"), valida: t("Válida"), capturada: t("Capturada"), con_advertencias: t("Con advertencias"),
  fallida: t("Fallida"), respaldo: t("Plantilla de respaldo"),
};

export function fechaRelativa(iso) {
  const fecha = Date.parse(iso);
  if (Number.isNaN(fecha)) return "";
  const s = Math.max(0, Math.round((Date.now() - fecha) / 1000));
  if (s < 60) return t("hace unos segundos", "a few seconds ago");
  const m = Math.round(s / 60);
  if (m < 60) return t(`hace ${m} min`, `${m} min ago`);
  const hh = Math.round(m / 60);
  if (hh < 24) return t(`hace ${hh} h`, `${hh} h ago`);
  const d = Math.round(hh / 24);
  if (d < 30) return d === 1 ? t("ayer", "yesterday") : frase`hace ${d} días`;
  return new Date(fecha).toLocaleDateString(idiomaApp());
}

export function segundos(n) {
  if (n == null || Number.isNaN(Number(n))) return "–";
  return `${Number(n).toLocaleString(idiomaApp(), { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false })} s`;
}

export function duracionLarga(seg) {
  const s = Math.round(Number(seg) || 0);
  const m = Math.floor(s / 60);
  const r = s % 60;
  return m ? `${m} min${r ? ` ${r} s` : ""}` : `${r} s`;
}

export function bytes(n) {
  const v = Number(n) || 0;
  if (v < 1024) return `${v} B`;
  if (v < 1024 * 1024) return `${(v / 1024).toFixed(0)} KB`;
  return `${(v / 1024 / 1024).toFixed(1).replace(".", ",")} MB`;
}

export const hora = (iso) => {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "" : d.toLocaleTimeString("es", { hour12: false });
};

/** Nombre de voz de VoiceRef ({builtin:"Monica"} | {sample:"ruta"}). */
export function nombreVoz(voz) {
  if (!voz) return "predeterminada";
  if (typeof voz === "string") return voz;
  return voz.builtin || voz.sample || "predeterminada";
}

/**
 * Nombre con el que se sugiere guardar un archivo: el del proyecto, sin los caracteres que un sistema de archivos
 * no admite, con un sufijo opcional («v2», «parte 2», «1080x1920»). Siempre termina en `.extension`.
 */
export function nombreArchivo(nombreProyecto, extension, ...sufijos) {
  const base = String(nombreProyecto ?? "")
    .replace(/[\u0000-\u001f\u007f\\/:*?"<>|]+/g, "-")
    .replace(/\s+/g, " ")
    .replace(/^[.\s-]+|[.\s-]+$/g, "")
    .slice(0, 80)
    .trim() || "video";
  const extra = sufijos.filter(Boolean).join(" ");
  return `${base}${extra ? " " + extra : ""}.${extension}`;
}
