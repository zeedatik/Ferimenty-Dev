// Genera los JSON de ejemplo de mocks/data/ con la forma del contrato docs/14 §3.1/§3.8.
// Uso: node front/mocks/gen-datos.mjs   (los JSON generados se versionan)
import { writeFileSync, mkdirSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const DIR = join(dirname(fileURLToPath(import.meta.url)), "data");
mkdirSync(DIR, { recursive: true });
const guardar = (nombre, datos) => writeFileSync(join(DIR, nombre), JSON.stringify(datos, null, 2) + "\n");
const sha = (s) => createHash("sha256").update(s).digest("hex");

// ---- catalogos ----
guardar("salud.json", {
  status: "ok",
  version: "0.1.0-mock",
  adapters: { llm: "ollama:qwen3:4b-instruct-2507-q4_K_M", tts: "say", align: "proportional", capture: "chromium", assembler: "ffmpeg" },
  tools: { ffmpeg: true, chromium: true, ollama: false },
  esfuerzos_disponibles: ["low", "medium", "high"],
  carpeta_entrega: "/Users/persona/Documents/Ferimenty",
  vision_local_disponible: false,
  difusion_local_disponible: false,
});
guardar("presets-estilo.json", {
  presets: [
    { id: "simple-eficaz", nombre: "Simple y eficaz", aspectos: ["9:16", "16:9"], plantillas: ["title-infographic", "solo-reaction", "duo-dialogue", "prop-focus", "scale-compare", "thought-memory", "alert-scene", "quote-card", "cta-end", "scene-vector"] },
    { id: "hud-dark", nombre: "Panel oscuro", aspectos: ["9:16", "16:9"], plantillas: ["title-infographic", "prop-focus"] },
    { id: "flat-night", nombre: "Plano nocturno", aspectos: ["9:16"], plantillas: ["title-infographic", "solo-reaction"] },
    { id: "trazo-stickman", nombre: "Stickman · historias con personas", aspectos: ["9:16", "16:9"], plantillas: ["solo-reaction", "duo-dialogue", "prop-focus"] },
    { id: "comic-warm", nombre: "Cómic cálido", aspectos: ["9:16", "16:9"], plantillas: ["solo-reaction", "duo-dialogue"] },
    { id: "pixel-retro", nombre: "Pixel retro", aspectos: ["9:16", "16:9", "1:1", "4:5"], plantillas: ["solo-reaction", "duo-dialogue", "prop-focus"] },
  ],
});
guardar("tonos-guion.json", {
  tonos: {
    humor: "Ligero y con chistes breves, sin burlarse de nadie.",
    epico: "Grandilocuente, con ritmo de tráiler.",
    didactico: "Claro y paso a paso, como una buena clase.",
    misterio: "Plantea preguntas y revela poco a poco.",
    calido: "Cercano y amable, como hablar con un amigo.",
  },
});
guardar("restricciones-guion.json", {
  restricciones: {
    sin_jerga: "Evitar tecnicismos sin explicarlos.",
    frases_cortas: "Frases de 15 palabras o menos.",
    sin_cifras: "No citar cifras ni porcentajes.",
    pregunta_inicial: "Empezar con una pregunta al espectador.",
    cierre_con_accion: "Terminar con una invitación a actuar.",
  },
});
guardar("voces.json", {
  voces: [
    { id: "default", nombre: "Predeterminada", idioma: "es", tipo: "builtin", calidad: "baja" },
    { id: "qwen-es-f", nombre: "Lucía", idioma: "es-MX", tipo: "builtin", genero: "f", calidad: "alta", requiere_modelo: true },
    { id: "qwen-es-m", nombre: "Mateo", idioma: "es-MX", tipo: "builtin", genero: "m", calidad: "alta", requiere_modelo: true },
    { id: "qwen-en-ryan", nombre: "Ryan", idioma: "en-US", tipo: "builtin", genero: "m", calidad: "alta", requiere_modelo: true },
    { id: "qwen-en-aiden", nombre: "Aiden", idioma: "en-US", tipo: "builtin", genero: "m", calidad: "alta", requiere_modelo: true },
    { id: "qwen-en-serena", nombre: "Serena", idioma: "en", tipo: "builtin", genero: "f", calidad: "alta", requiere_modelo: true },
    { id: "Samantha", nombre: "Samantha", idioma: "en-US", tipo: "builtin", calidad: "baja" },
    { id: "Monica", nombre: "Mónica", idioma: "es-ES", tipo: "builtin", calidad: "baja" },
    { id: "Paulina", nombre: "Paulina", idioma: "es-MX", tipo: "builtin", calidad: "baja" },
  ],
  clonacion: { disponible: false, estado: "modelo_no_descargado" },
});

// ---- proyecto base ----
const AJUSTES = {
  estilo: { preset: "simple-eficaz", aspecto: "9:16", acento: null },
  nodos_objetivo: 8, umbral_aprobacion_guion: 8.0, max_iteraciones_guion: 5,
  tonos_guion: ["didactico", "calido"], restricciones_guion_catalogo: ["frases_cortas"], restricciones_guion: "",
  incluir_subtitulos: true, partes_video: 1, voz: { builtin: "Monica" }, idioma: "es", modo_imagen: "spec",
};

const BEATS = [
  ["b01", "¿Sabías que tu cuerpo se defiende solo todos los días?", "Tu cuerpo se defiende solo", "title", "revelation", "gancho", []],
  ["b02", "Cada día entran en tu cuerpo microbios que no ves.", "Microbios invisibles", "solo", "tension", "concepto", ["cuerpo"]],
  ["b03", "La primera barrera es la piel, que impide el paso a casi todo.", "La piel como barrera", "prop", "calm", "mecanismo", ["cuerpo"]],
  ["b04", "Si algo logra entrar, las células de guardia dan la alarma.", "Células de guardia", "duo", "tension", "mecanismo", ["cuerpo", "defensa"]],
  ["b05", "Los glóbulos blancos rodean al intruso y lo neutralizan.", "Glóbulos blancos en acción", "compare", "revelation", "mecanismo", ["defensa"]],
  ["b06", "Después guardan un recuerdo para reconocerlo la próxima vez.", "La memoria inmune", "thought", "calm", "ejemplo", ["cuerpo"]],
  ["b07", "Por eso las vacunas funcionan: ensayan la defensa sin riesgo.", "Cómo ayudan las vacunas", "alert", "revelation", "peligro", ["cuerpo", "defensa"]],
  ["b08", "Cuida tu descanso y tu comida, y tu defensa te lo agradecerá.", "Cuida tu defensa", "cta", "calm", "cierre", ["cuerpo"]],
];
const TEMPLATE = { title: "title-infographic", solo: "solo-reaction", duo: "duo-dialogue", prop: "prop-focus", compare: "scale-compare", thought: "thought-memory", alert: "alert-scene", quote: "quote-card", list: "title-infographic", cta: "cta-end", stat: "title-infographic" };
const TITULOS = ["TU CUERPO SE DEFIENDE SOLO", "MICROBIOS QUE NO VES", "LA PIEL, PRIMERA BARRERA", "LA ALARMA DE LAS CÉLULAS", "GLÓBULOS BLANCOS AL ATAQUE", "EL CUERPO RECUERDA", "VACUNAS: ENSAYO SEGURO", "CUIDA TU DEFENSA"];

function spec(b, i) {
  const [id, , , tipo, , fase, cast] = b;
  return {
    schema_version: 1, scene_id: "s" + id.slice(1), beat_id: id, est_duration: 4.0, duration: null, aspect: "9:16",
    template: TEMPLATE[tipo], style_ref: "simple-eficaz", phase: fase,
    bg: { token: i % 2 ? "granate" : "noche", vignette: 1 },
    title: { text: TITULOS[i], accent_word: null }, chip: null,
    cast: cast.map((c, k) => ({ id: c, pose: k ? "peek" : "front", expression: tipo === "alert" ? "worried" : "neutral", slot: k ? "right" : "left", scale: k ? 0.6 : 1.0 })),
    props: [], marks: [], hero: cast.length ? "cast.0" : null,
    framing: { focus: { x: 0.5, y: 0.55 }, safe_profile: "tiktok-9x16" },
    camera: { move: "push-in", amount: 1, anchor: "focus" }, transition_in: { kind: "cut" }, fragment: null, seed: i + 1,
  };
}

function palabras(texto, dur) {
  const ws = texto.split(/\s+/);
  const total = ws.reduce((a, w) => a + w.length + 1, 0);
  let t = 0;
  return ws.map((w) => { const d = (dur * (w.length + 1)) / total; const r = { texto: w, inicio_seg: +t.toFixed(2), fin_seg: +(t + d).toFixed(2) }; t += d; return r; });
}

function crearBeats({ audio, escena }) {
  return BEATS.map((b, i) => {
    const [id, texto, concepto, tipo, emocion, fase, cast] = b;
    const dur = +(texto.split(/\s+/).length / 2.7).toFixed(1);
    const real = +(dur + ((i * 7) % 5) / 10).toFixed(1);
    const s = spec(b, i);
    const specHash = sha(JSON.stringify(s)).slice(0, 16);
    return {
      id, texto_narracion: texto, concepto, tipo, emocion, fase, personajes_presentes: cast, duracion_estimada_seg: dur,
      audio: audio ? { ruta: `audio/${id}.wav`, duracion_real_seg: real, sha256: sha("a" + id), input_hash: sha("ai" + id).slice(0, 16), palabras: palabras(texto, real) } : null,
      escena: escena ? {
        spec: s, spec_hash: specHash, origen: i === 4 ? "plantilla" : "llm", intentos: i === 4 ? 3 : 1,
        estado: i === 4 ? "respaldo" : i === 6 ? "con_advertencias" : "capturada",
        informe: i === 6 ? { ok: true, errors: [], warnings: [{ code: "low_contrast", path: "/bg", message: "contraste del título bajo en el borde inferior", hint: "usa un fondo más oscuro", fix: null }], metrics: {}, auto_fixes: [] } : { ok: true, errors: [], warnings: [], metrics: {}, auto_fixes: [] },
        png: { ruta: `png/${id}.png`, ancho: 1080, alto: 1920, sha256: sha("p" + id + specHash), input_hash: sha("pi" + id).slice(0, 16) },
      } : null,
    };
  });
}

const TEXTO_V = [
  "Tu cuerpo es una fortaleza que nunca descansa. Cada día, millones de microbios intentan entrar y casi nunca lo notas. Tu piel frena a la mayoría; si alguno pasa, las células de guardia dan la alarma y los glóbulos blancos lo rodean. Después guardan su recuerdo. Así funcionan también las vacunas.",
  "¿Sabías que tu cuerpo se defiende solo todos los días? Cada día entran microbios que no ves. La piel es la primera barrera; si algo entra, las células de guardia dan la alarma y los glóbulos blancos lo neutralizan. Después guardan un recuerdo para la próxima vez. Por eso las vacunas funcionan.",
  "¿Sabías que tu cuerpo se defiende solo todos los días? Cada día entran en tu cuerpo microbios que no ves. La primera barrera es la piel. Si algo logra entrar, las células de guardia dan la alarma. Los glóbulos blancos rodean al intruso y lo neutralizan. Después guardan un recuerdo para reconocerlo la próxima vez. Por eso las vacunas funcionan: ensayan la defensa sin riesgo. Cuida tu descanso y tu comida, y tu defensa te lo agradecerá.",
];
const FEED = [
  { score: 6.1, comentarios: "El inicio es plano y no engancha. Faltan ejemplos concretos. El ritmo es demasiado corrido en la mitad.", aprobado: false },
  { score: 7.4, comentarios: "Mejor gancho. El final es abrupto y no invita a nada. Hay una frase larga en el centro.", aprobado: false },
  { score: 8.6, comentarios: "Buen ritmo y cierre con acción. Podría haber un ejemplo cotidiano más. Frases cortas y claras.", aprobado: true },
];
const versiones = (n) => TEXTO_V.slice(0, n).map((t, i) => ({ version: i + 1, texto: t, feedback: FEED[i], creado_en: `2026-11-1${5 + i}T10:0${i}:00Z` }));

const PERSONAJES = [
  { nombre: "cuerpo", descripcion: "El cuerpo humano como personaje, expresivo y amable.", symbol_id: "cuerpo" },
  { nombre: "defensa", descripcion: "Una célula de guardia pequeña y alerta.", symbol_id: "defensa" },
];

const base = (id, nombre, estado, extra) => ({
  id, nombre, prompt_inicial: "Explica cómo funciona el sistema inmune en un video corto para curiosos.",
  duracion_objetivo_seg: 60, estado, version: 3, ajustes: AJUSTES,
  guion: { versiones: [], aprobado_por_usuario: false, version_aprobada: null },
  personajes: [], beats: [], siguiente_beat: 1, creado_en: "2026-11-15T09:00:00Z", actualizado_en: "2026-11-17T09:00:00Z", ...extra,
});

guardar("proyecto-borrador.json", base("11111111-0000-4000-8000-000000000001", "Cuento del zorro", "BORRADOR", { _minutos_atras: 5, prompt_inicial: "Un cuento corto sobre un zorro que aprende a compartir." }));
guardar("proyecto-guion.json", base("11111111-0000-4000-8000-000000000002", "El sistema inmune", "GUION_GENERADO", {
  _minutos_atras: 45, guion: { versiones: versiones(2), aprobado_por_usuario: false, version_aprobada: null },
}));
guardar("proyecto-video.json", base("11111111-0000-4000-8000-000000000003", "La casa del lago", "ENSAMBLADO", {
  _minutos_atras: 180, prompt_inicial: "Cómo defiende tu cuerpo la casa del lago: una guía para curiosos sobre el sistema inmune.",
  guion: { versiones: versiones(3), aprobado_por_usuario: true, version_aprobada: 3 },
  personajes: PERSONAJES, beats: crearBeats({ audio: true, escena: true }), siguiente_beat: 9,
  _renders: ["video_v1.mp4", "video_v2.mp4"],
}));
guardar("proyecto-error.json", base("11111111-0000-4000-8000-000000000004", "Receta de pan (falla la voz)", "SEGMENTADO", {
  _minutos_atras: 1500, guion: { versiones: versiones(3), aprobado_por_usuario: true, version_aprobada: 3 },
  personajes: PERSONAJES, beats: crearBeats({ audio: false, escena: false }), siguiente_beat: 9, _fallo: { etapa: "voice", code: "TOOL_MISSING", message: "ffmpeg no encontrado" },
}));
console.log("datos generados en", DIR);
