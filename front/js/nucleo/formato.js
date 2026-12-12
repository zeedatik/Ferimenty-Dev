// Formato de fechas, duraciones, estados y etiquetas legibles.

export const ESTADOS = {
  BORRADOR: { texto: "Borrador", glifo: "pendiente" },
  GUION_GENERADO: { texto: "Guion por revisar", glifo: "en_curso" },
  GUION_APROBADO: { texto: "Guion aprobado", glifo: "hecha" },
  SEGMENTADO: { texto: "Momentos clave listos", glifo: "hecha" },
  AUDIO_LISTO: { texto: "Voz lista", glifo: "hecha" },
  IMAGENES_LISTAS: { texto: "Escenas listas", glifo: "hecha" },
  ENSAMBLADO: { texto: "Video listo", glifo: "hecha" },
  EDITADO: { texto: "Editado, falta renderizar", glifo: "en_curso" },
};

export const infoEstado = (estado) => ESTADOS[estado] || { texto: String(estado), glifo: "pendiente" };

export const ETAPA_NOMBRE = {
  script: "Guion",
  segment: "Segmentación",
  voice: "Voz",
  scenes: "Escenas",
  assemble: "Ensamblado",
};
// Etapa del servidor -> alias de ruta POST /etapas/{...}
export const ETAPA_RUTA = { script: "guion", segment: "segmentar", voice: "audio", scenes: "imagenes", assemble: "ensamblar" };
export const ETAPA_DESDE_RUTA = Object.fromEntries(Object.entries(ETAPA_RUTA).map(([k, v]) => [v, k]));

export const ETAPA_AYUDA = {
  script: "Escribe el guion y lo evalúa un critico hasta superar el umbral.",
  segment: "Divide el guion aprobado en momentos clave.",
  voice: "Sintetiza la voz de cada momento clave y calcula los tiempos.",
  scenes: "Diseña y captura una imagen PNG por momento clave.",
  assemble: "Une voz, imágenes y subtítulos en un MP4.",
};
export const ETAPA_VERBO = {
  script: "Generar guion",
  segment: "Segmentar",
  voice: "Generar voz",
  scenes: "Generar escenas",
  assemble: "Renderizar video",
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
  pendiente: { texto: "Pendiente", glifo: "pendiente" },
  en_curso: { texto: "En curso", glifo: "en_curso" },
  hecha: { texto: "Hecha", glifo: "hecha" },
  fallida: { texto: "Con error", glifo: "error" },
  cancelada: { texto: "Cancelada", glifo: "cancelada" },
  bloqueada: { texto: "Esperando la etapa anterior", glifo: "bloqueada" },
};

export const TIPO_BEAT = {
  title: "Título", solo: "Un personaje", duo: "Dos personajes", prop: "Objeto", compare: "Comparación",
  thought: "Pensamiento", alert: "Alerta", stat: "Dato", quote: "Cita", list: "Lista", cta: "Cierre",
};
export const EMOCION = { neutral: "neutral", tension: "tensión", humor: "humor", revelation: "revelación", calm: "calma" };
export const FASE = { gancho: "gancho", concepto: "concepto", mecanismo: "mecanismo", ejemplo: "ejemplo", peligro: "peligro", cierre: "cierre" };
export const ESTADO_ESCENA = {
  pendiente: "Pendiente", valida: "Válida", capturada: "Capturada", con_advertencias: "Con advertencias",
  fallida: "Fallida", respaldo: "Plantilla de respaldo",
};

export function fechaRelativa(iso) {
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return "";
  const s = Math.max(0, Math.round((Date.now() - t) / 1000));
  if (s < 60) return "hace unos segundos";
  const m = Math.round(s / 60);
  if (m < 60) return `hace ${m} min`;
  const hh = Math.round(m / 60);
  if (hh < 24) return `hace ${hh} h`;
  const d = Math.round(hh / 24);
  if (d < 30) return d === 1 ? "ayer" : `hace ${d} días`;
  return new Date(t).toLocaleDateString("es");
}

export function segundos(n) {
  if (n == null || Number.isNaN(Number(n))) return "–";
  return `${Number(n).toFixed(1).replace(".", ",")} s`;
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
