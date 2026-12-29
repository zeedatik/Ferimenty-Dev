// Servidor de mocks de Ferimenty: sirve front/ y simula la API de docs/14 §3.8 (incluido SSE).
// Sin dependencias. Uso: node front/mocks/server.mjs [--port 8787] [--vacio] [--rapido] [--primer-arranque]
//   --primer-arranque: arranca sin aceptar documentos, sin voz y sin modelo (por defecto el arranque ya está completo).
//   GET /__mock/arranque?modo=primer|completo&espacio_gib=N&ollama=no_instalado|instalado reconfigura el arranque en caliente.
//   MOCK_SPEED=0.2 acelera los pasos; --vacio arranca sin proyectos.
//   Cuenta (docs/18 DD-1, DD-13): --cuenta-sin-conexion (la nube no responde: GET /api/cuenta da conexion "sin_conexion" y vincular falla con 503),
//   --cuenta-expira (el código de vinculación vence sin completarse), --cuenta-cuota (cada ensamblado gasta un video del día).
//   GET /__mock/cuenta?estado=sin_decidir|invitado|vinculada&plan=gratis|premium&usados=N&sin_conexion=0|1&expira=0|1&vinculo_ms=N&navegador=0|1 reconfigura la cuenta en caliente.
//   GET /__mock/sse?off=1 hace que /eventos falle (prueba del respaldo por polling); off=0 lo restaura.
import { createServer } from "node:http";
import { readFileSync, existsSync, statSync, readdirSync, createReadStream } from "node:fs";
import { createHash, randomUUID } from "node:crypto";
import { deflateSync } from "node:zlib";
import { dirname, join, extname, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";

const AQUI = dirname(fileURLToPath(import.meta.url));
const FRONT = join(AQUI, "..");
const DATA = join(AQUI, "data");
const arg = (n) => { const i = process.argv.indexOf(n); return i < 0 ? null : process.argv[i + 1] ?? true; };
const PORT = Number(arg("--port") || process.env.PORT || 8787);
const VACIO = process.argv.includes("--vacio");
const SPEED = Number(process.env.MOCK_SPEED || (process.argv.includes("--rapido") ? 0.15 : 1));
const paso = (ms) => new Promise((r) => setTimeout(r, ms * SPEED));
const json = (f) => JSON.parse(readFileSync(join(DATA, f), "utf8"));
const ahora = () => new Date().toISOString();
const sha = (s) => createHash("sha256").update(s).digest("hex");

const ORDEN = ["BORRADOR", "GUION_GENERADO", "GUION_APROBADO", "SEGMENTADO", "AUDIO_LISTO", "IMAGENES_LISTAS", "ENSAMBLADO", "EDITADO"];
const REQ = { script: ["BORRADOR", "GUION_GENERADO"], segment: ["GUION_APROBADO"], voice: ["SEGMENTADO"], scenes: ["AUDIO_LISTO"], assemble: ["IMAGENES_LISTAS", "ENSAMBLADO", "EDITADO"] };
const RUTA = { guion: "script", segmentar: "segment", audio: "voice", imagenes: "scenes", ensamblar: "assemble" };
const ETAPAS = ["script", "segment", "voice", "scenes", "assemble"];
const TEMPLATES = ["title-infographic", "solo-reaction", "duo-dialogue", "prop-focus", "scale-compare", "thought-memory", "alert-scene", "quote-card", "cta-end", "scene-vector"];

// ---------------- estado en memoria ----------------
const proyectos = new Map();
const trabajos = new Map();
let sseApagado = false;

function cargarSemillas() {
  if (VACIO) return;
  for (const f of readdirSync(DATA).filter((n) => n.startsWith("proyecto-"))) {
    const p = json(f);
    const min = p._minutos_atras ?? 60;
    p.actualizado_en = new Date(Date.now() - min * 60000).toISOString();
    p._ev = []; p._seq = 0; p._stale = { audio: new Set(), escena: new Set() }; p._activo = null; p._cancelar = false; p._subs = new Set();
    p._renders = (p._renders || []).map((n, i) => ({ nombre: n, bytes: 180000 + i * 40000, creado_en: new Date(Date.now() - (min - i) * 60000).toISOString() }));
    proyectos.set(p.id, p);
  }
}
cargarSemillas();

class HttpError extends Error { constructor(status, code, message, details) { super(message); this.status = status; this.code = code; this.details = details; } }
const problema = (res, e) => {
  const status = e.status || 500;
  const cuerpo = { code: e.code || "INTERNAL", message: e.message, details: e.details ?? null };
  res.writeHead(status, { "Content-Type": "application/problem+json" });
  res.end(JSON.stringify(cuerpo));
};
/** Mock de la acción visual (contrato v10): línea «Sujeto: verbo. Como: x. Mostrar: a, b.» y viceversa. */
function promptImagen(va) {
  let t = va.subject && va.verb ? `${va.subject}: ${va.verb}.` : `${va.verb || va.subject || ""}.`;
  if (va.metaphor) t += ` Como: ${va.metaphor}.`;
  if (va.must_show?.length) t += ` Mostrar: ${va.must_show.join(", ")}.`;
  return t.trim();
}
function accionDePrompt(texto) {
  const m = /^(?:([^:.]+):)?\s*([^.]*)\.?\s*(?:Como:\s*([^.]*)\.)?\s*(?:Mostrar:\s*(.*?)\.?)?$/i.exec(String(texto).trim()) || [];
  const must = (m[4] || "").split(",").map((x) => x.trim()).filter(Boolean);
  const lista = must.length ? must : [String(texto).trim()];
  return { subject: (m[1] || "").trim(), verb: (m[2] || "").trim(), metaphor: m[3]?.trim() || null, must_show: lista, source: "user",
    resolved: lista.map((x) => (/casco|gorro/i.test(x) ? { text: x, kind: "outfit", id: "casco-militar" } : /guardia|formaci/i.test(x) ? { text: x, kind: "pose", id: "guardia" } : { text: x })) };
}

const ok = (res, datos, status = 200) => { res.writeHead(status, { "Content-Type": "application/json", "Cache-Control": "no-store" }); res.end(JSON.stringify(datos)); };
const publico = (p) => { const { _ev, _seq, _stale, _activo, _cancelar, _subs, _renders, _fallo, _minutos_atras, ...r } = p; return r; };
const get = (id) => { const p = proyectos.get(id); if (!p) throw new HttpError(404, "NOT_FOUND", "proyecto no encontrado"); return p; };
const beat = (p, id) => { const b = p.beats.find((x) => x.id === id); if (!b) throw new HttpError(404, "NOT_FOUND", "nodo no encontrado"); return b; };
const tocar = (p) => { p.version += 1; p.actualizado_en = ahora(); };

function emitir(p, tipo, datos = {}) {
  const ev = { seq: ++p._seq, project_id: p.id, ts: ahora(), job_id: p._activo?.id ?? null, type: tipo, ...datos };
  p._ev.push(ev);
  for (const s of p._subs) escribirEvento(s, ev);
  return ev;
}
const escribirEvento = (res, ev) => res.write(`id: ${ev.seq}\nevent: ${ev.type}\ndata: ${JSON.stringify(ev)}\n\n`);

function cambiarEstado(p, a) { const de = p.estado; p.estado = a; emitir(p, "state_changed", { from: de, to: a }); tocar(p); }

// ---------------- pipeline simulado ----------------
const BEATS_PLANTILLA = () => json("proyecto-video.json").beats;

function lanzar(p, stage, fn, { esperaEstado = true } = {}) {
  if (p._activo) throw new HttpError(409, "STAGE_RUNNING", "etapa en curso en el proyecto");
  if (esperaEstado && stage && !REQ[stage].includes(p.estado)) throw new HttpError(409, "INVALID_TRANSITION", `transición no permitida desde ${p.estado}`);
  const job = { id: randomUUID(), project_id: p.id, stage, status: "queued", percent: 0, message: "", result: null, error: null, creado_en: ahora(), iniciado_en: null, terminado_en: null };
  trabajos.set(job.id, job);
  p._activo = job; p._cancelar = false; p._fallo = null;
  setTimeout(async () => {
    job.status = "running"; job.iniciado_en = ahora();
    try { await fn(job); if (job.status === "running") job.status = "succeeded"; }
    catch (e) {
      if (e === "CANCELADO") { job.status = "canceled"; emitir(p, "stage_canceled", { stage: job.stage ?? "script" }); }
      else { job.status = "failed"; job.error = { code: e.code || "INTERNAL", message: e.message || String(e) }; p._fallo = { etapa: job.stage, ...job.error }; emitir(p, "stage_failed", { stage: job.stage ?? "script", code: job.error.code, message: job.error.message }); }
    }
    job.terminado_en = ahora(); p._activo = null; tocar(p);
  }, 20);
  emitir(p, "stage_queued", { stage: stage ?? "script" });
  return job;
}

async function ciclo(p, job, stage, total, mensaje, trabajo, ms = 650) {
  emitir(p, "stage_started", { stage });
  for (let i = 1; i <= total; i++) {
    if (p._cancelar) throw "CANCELADO";
    if (/falla/i.test(p.nombre) && i === 2 && stage === "voice") throw Object.assign(new Error("ffmpeg no encontrado"), { code: "TOOL_MISSING" });
    const bid = p.beats[i - 1]?.id ?? null;
    const percent = (100 * (i - 1)) / total;
    job.percent = percent; job.message = mensaje(i);
    emitir(p, "progress", { stage, step: i, total, percent, message: mensaje(i), beat_id: stage === "script" || stage === "segment" || stage === "assemble" ? null : bid, tok_s: stage === "script" ? 18.5 : null });
    await paso(ms);
    trabajo?.(i);
  }
  job.percent = 100;
}

const ETAPA_IMPL = {
  async script(p, job) {
    const n = p.guion.versiones.length + 1;
    await ciclo(p, job, "script", 3, (i) => ["escribiendo el guion", "evaluando con el crítico", "reescribiendo según los comentarios"][i - 1], null, 800);
    const textos = json("proyecto-guion.json").guion.versiones.map((v) => v.texto);
    const score = [6.3, 7.5, 8.4][Math.min(n - 1, 2)];
    const texto = textos[Math.min(n - 1, 1)] || textos[0];
    p.guion.versiones.push({ version: n, texto, continuity: continuidadMock(texto), feedback: { score, comentarios: score >= p.ajustes.umbral_aprobacion_guion ? "Buen ritmo y cierre claro." : "Falta un ejemplo cotidiano y el cierre es abrupto.", aprobado: score >= p.ajustes.umbral_aprobacion_guion }, creado_en: ahora() });
    emitir(p, "script_version", { version: n, score });
    if (p.estado !== "GUION_GENERADO") cambiarEstado(p, "GUION_GENERADO");
    emitir(p, "stage_completed", { stage: "script" });
  },
  async segment(p, job) {
    const plantilla = BEATS_PLANTILLA().slice(0, Math.max(3, Math.min(8, p.ajustes.nodos_objetivo)));
    await ciclo(p, job, "segment", 3, (i) => ["leyendo el guion", "proponiendo momentos clave", "validando cobertura"][i - 1], null, 600);
    p.beats = plantilla.map((b) => ({ ...b, audio: null, escena: null }));
    p.personajes = json("proyecto-video.json").personajes;
    p.siguiente_beat = p.beats.length + 1;
    cambiarEstado(p, "SEGMENTADO");
    emitir(p, "stage_completed", { stage: "segment" });
  },
  async voice(p, job) {
    const dur = (b, i) => +(b.duracion_estimada_seg + ((i * 3) % 4) / 10).toFixed(1);
    await ciclo(p, job, "voice", p.beats.length, (i) => `voz del momento ${p.beats[i - 1].id}`, (i) => {
      const b = p.beats[i - 1]; const d = dur(b, i);
      b.audio = { ruta: `audio/${b.id}.wav`, duracion_real_seg: d, sha256: sha("a" + b.id + Date.now()), input_hash: sha(b.texto_narracion).slice(0, 16), palabras: [] };
      p._stale.audio.delete(b.id);
      if (i === 3) emitir(p, "warning", { stage: "voice", code: "duration_drift", message: `${b.id}: la voz dura ${d} s y se esperaban ${b.duracion_estimada_seg} s` });
    }, 500);
    cambiarEstado(p, "AUDIO_LISTO");
    emitir(p, "stage_completed", { stage: "voice" });
  },
  async scenes(p, job) {
    await ciclo(p, job, "scenes", p.beats.length, (i) => `escena ${p.beats[i - 1].id}: capturando PNG`, (i) => {
      const b = p.beats[i - 1]; const plantilla = BEATS_PLANTILLA()[(i - 1) % 8];
      b.escena = { ...plantilla.escena, spec: { ...plantilla.escena.spec, scene_id: "s" + b.id.slice(1), beat_id: b.id }, spec_hash: sha(b.id + b.texto_narracion).slice(0, 16), png: { ...plantilla.escena.png, ruta: `png/${b.id}.png`, sha256: sha("p" + b.id + Date.now()) } };
      p._stale.escena.delete(b.id);
      emitir(p, b.escena.estado === "respaldo" ? "scene_fallback" : "scene_ready", b.escena.estado === "respaldo" ? { beat_id: b.id, reason: "3 intentos sin pasar la validación" } : { beat_id: b.id, spec_hash: b.escena.spec_hash, origin: b.escena.origen, attempts: b.escena.intentos });
    }, 450);
    cambiarEstado(p, "IMAGENES_LISTAS");
    emitir(p, "stage_completed", { stage: "scenes" });
  },
  async assemble(p, job) {
    await ciclo(p, job, "assemble", 4, (i) => ["preparando clips", "uniendo voz y escenas", "quemando subtítulos", "codificando MP4"][i - 1], null, 700);
    const n = p._renders.filter((r) => r.nombre.startsWith("video_v")).length + 1;
    p._renders.push({ nombre: `video_v${n}.mp4`, bytes: 200000 + n * 30000, creado_en: ahora() });
    p._stale.audio.clear(); p._stale.escena.clear();
    cambiarEstado(p, "ENSAMBLADO");
    emitir(p, "stage_completed", { stage: "assemble" });
  },
};

/** Memoria enriquecida de ejemplo (contrato v8) para la vista de solo lectura. */
function continuidadMock(texto) {
  return {
    protagonist: { name: "Lía", role: "Guardiana del faro", appearance: "Chaqueta amarilla y gorra verde", personality: "Tenaz y callada", goal: "Encender el faro antes de la tormenta", flaw: "No pide ayuda", distinguishing_features: ["gorra verde"], inferred: true },
    characters: [{ name: "Tomás", role: "Pescador", appearance: "Barba gris y gorro de lana", personality: "Bromista", relation: "Vecino de Lía", distinguishing_features: [], inferred: true }],
    locations: [{ id: "l1", name: "Faro", kind: "principal", description: "Torre blanca con linterna de cobre", light: "Luz grisácea de tormenta", time_of_day: "Atardecer", weather: "Viento fuerte", colors: ["blanco", "cobre"], objects: ["escalera de caracol"], inferred: true }],
    recurring_props: [{ name: "Linterna", description: "Linterna de latón", owner: "Lía", accessory_id: "" }],
    tone: "Tenso y esperanzador", motifs: ["luz frente a la oscuridad"],
    meta: { text_sha256: sha(texto), depth: "estandar", extractor: "mock", architecture: "B", created_at: ahora() },
  };
}

async function correrTodo(p, job, forzar) {
  if (p.estado === "BORRADOR") await ETAPA_IMPL.script(p, job);
  if (p.estado === "GUION_GENERADO") {
    const v = p.guion.versiones.at(-1);
    if (v.feedback.score < p.ajustes.umbral_aprobacion_guion && !forzar) { return; }
    aprobar(p, v.version);
  }
  for (const [e, desde] of [["segment", "GUION_APROBADO"], ["voice", "SEGMENTADO"], ["scenes", "AUDIO_LISTO"], ["assemble", "IMAGENES_LISTAS"]]) {
    if (p.estado === desde) await ETAPA_IMPL[e](p, job);
  }
}

function aprobar(p, version) {
  if (p.estado !== "GUION_GENERADO") throw new HttpError(409, "INVALID_TRANSITION", "transición no permitida");
  if (!p.guion.versiones.some((v) => v.version === version)) throw new HttpError(400, "SCHEMA_INVALID", "versión inexistente");
  p.guion.aprobado_por_usuario = true; p.guion.version_aprobada = version;
  cambiarEstado(p, "GUION_APROBADO");
}

/** Guarda la escena vigente en `historial` (contrato v9). La PNG archivada conserva su imagen. */
function archivar(b, motivo) {
  const e = b.escena; if (!e) return;
  e.historial ??= [];
  const n = Math.max(0, ...e.historial.map((r) => r.n)) + 1;
  const png = e.png ? { ...e.png, ruta: `png/${b.id}-r${n}.png` } : null;
  e.historial.push({ n, motivo, archivada_en: ahora(), spec: e.spec, direction: e.direction ?? null, spec_hash: e.spec_hash, origen: e.origen ?? "llm", intentos: e.intentos ?? 0, estado: e.estado, informe: e.informe ?? null, png });
}

function regenerarNodo(p, b, que, retoque) {
  const job = lanzar(p, null, async (j) => {
    emitir(p, "stage_started", { stage: que === "audio" ? "voice" : "scenes" });
    for (let i = 1; i <= 2; i++) {
      if (p._cancelar) throw "CANCELADO";
      emitir(p, "progress", { stage: que === "audio" ? "voice" : "scenes", step: i, total: 2, percent: (100 * (i - 1)) / 2, message: `${que === "audio" ? "voz" : "escena"} ${b.id}: ${i === 1 ? "generando" : "capturando"}`, beat_id: b.id, tok_s: null });
      await paso(700);
    }
    if (que === "audio") { b.audio = { ...(b.audio || {}), ruta: `audio/${b.id}.wav`, duracion_real_seg: b.duracion_estimada_seg, sha256: sha(b.id + Date.now()), input_hash: sha(b.texto_narracion).slice(0, 16), palabras: [] }; p._stale.audio.delete(b.id); }
    else {
      const base = b.escena || BEATS_PLANTILLA()[0].escena;
      b.escena = { ...base, spec_hash: sha(b.id + Date.now()).slice(0, 16), intentos: (base.intentos || 0) + 1, estado: "capturada", png: { ...base.png, ruta: `png/${b.id}.png`, sha256: sha("p" + b.id + Date.now()) } };
      retoque?.(b.escena);
      p._stale.escena.delete(b.id);
      emitir(p, "scene_ready", { beat_id: b.id, spec_hash: b.escena.spec_hash, origin: "llm", attempts: b.escena.intentos });
    }
    emitir(p, "stage_completed", { stage: que === "audio" ? "voice" : "scenes" });
  }, { esperaEstado: false });
  return job;
}

// ---------------- vistas derivadas ----------------
function estadoPipeline(p) {
  const idx = ORDEN.indexOf(p.estado);
  const hecha = { script: idx >= 2, segment: idx >= 3, voice: idx >= 4, scenes: idx >= 5, assemble: idx >= 6 };
  const act = p._activo;
  let primeraPendiente = true;
  const etapas = ETAPAS.map((e) => {
    const obsoleta = (e === "voice" && p._stale.audio.size > 0) || (e === "scenes" && p._stale.escena.size > 0) || (e === "assemble" && p.estado === "EDITADO");
    let estado;
    if (act && act.stage === e) estado = "en_curso";
    else if (p._fallo && p._fallo.etapa === e) estado = "fallida";
    else if (hecha[e] || (e === "script" && idx >= 1)) estado = "hecha";
    else { estado = primeraPendiente ? "pendiente" : "bloqueada"; }
    if (estado !== "hecha" && !(act && act.stage === e)) primeraPendiente = false;
    const r = { etapa: e, estado, obsoleta };
    if (e === "segment" && p.beats.length) r.detalle = `${p.beats.length} nodos`;
    if (e === "script" && p.guion.versiones.length) { const v = p.guion.versiones.at(-1); r.detalle = `v${v.version} · score ${v.feedback.score}`; }
    if (estado === "en_curso") { const u = [...p._ev].reverse().find((x) => x.type === "progress"); if (u) r.progreso = { paso: u.step, total: u.total }; }
    if (estado === "fallida") r.detalle = p._fallo.message;
    return r;
  });
  const sig = [];
  if (act) sig.push("Espera a que termine el trabajo en curso");
  else if (p.estado === "BORRADOR") sig.push("Genera el guion");
  else if (p.estado === "GUION_GENERADO") sig.push("Revisa el guion y apruébalo");
  else if (p.estado === "GUION_APROBADO") sig.push("Segmenta el guion en momentos clave");
  else if (p.estado === "SEGMENTADO") sig.push("Genera la voz");
  else if (p.estado === "AUDIO_LISTO") sig.push("Genera las escenas");
  else if (p.estado === "IMAGENES_LISTAS") sig.push("Renderiza el video");
  return {
    estado: p.estado, version: p.version, etapas,
    nodos: p.beats.map((b) => ({ id: b.id, audio: !b.audio ? "pendiente" : p._stale.audio.has(b.id) ? "obsoleta" : "lista", escena: b.escena ? b.escena.estado : "pendiente", obsoleto: p._stale.audio.has(b.id) || p._stale.escena.has(b.id), errores: b.escena?.informe?.errors?.length ?? 0 })),
    job_activo: act ? { id: act.id, etapa: act.stage ?? "script", iniciado_en: act.iniciado_en ?? act.creado_en } : null,
    siguientes_pasos: sig,
  };
}

function validarSpec(spec, completo) {
  const errors = []; const warnings = []; const fixes = [];
  if (!spec || typeof spec !== "object" || Array.isArray(spec)) errors.push({ code: "schema", path: "", message: "la spec debe ser un objeto JSON", hint: "envía un objeto con template y title", fix: null });
  else {
    if (!TEMPLATES.includes(spec.template)) errors.push({ code: "schema", path: "/template", message: `plantilla desconocida: ${spec.template}`, hint: `usa una de: ${TEMPLATES.join(", ")}`, fix: { path: "/template", value: "title-infographic" } });
    const t = spec.title?.text;
    if (typeof t !== "string" || !t) errors.push({ code: "schema", path: "/title/text", message: "falta el título", hint: "title.text es obligatorio", fix: null });
    else {
      const w = t.trim().split(/\s+/).length;
      if (t.length > 64 || w > 7) { const corto = t.trim().split(/\s+/).slice(0, 5).join(" "); errors.push({ code: "text_overflow", path: "/title/text", message: `título de ${w} palabras (máx. 7)`, hint: "title.text a <= 5 palabras", fix: { path: "/title/text", value: corto } }); }
      else if (w > 5) warnings.push({ code: "unreadable_at_576", path: "/title/text", message: "un título de más de 5 palabras se lee mal en miniatura", hint: "acórtalo", fix: null });
    }
    if (Array.isArray(spec.cast) && spec.cast.length > 2) errors.push({ code: "too_many_cast", path: "/cast", message: "máximo 2 personajes", hint: "cast <= 2", fix: null });
  }
  return { ok: errors.length === 0, errors, warnings, metrics: completo ? { captured: errors.length === 0 } : {}, auto_fixes: fixes };
}

// ---------------- PNG / WAV generados ----------------
const crcTabla = (() => { const t = new Uint32Array(256); for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; t[n] = c >>> 0; } return t; })();
const crc32 = (buf) => { let c = 0xffffffff; for (const b of buf) c = crcTabla[(c ^ b) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
function chunk(tipo, datos) { const l = Buffer.alloc(4); l.writeUInt32BE(datos.length); const td = Buffer.concat([Buffer.from(tipo), datos]); const c = Buffer.alloc(4); c.writeUInt32BE(crc32(td)); return Buffer.concat([l, td, c]); }
function png(w, h, pintar) {
  const raw = Buffer.alloc((w * 3 + 1) * h);
  const px = (x, y, c) => { if (x < 0 || y < 0 || x >= w || y >= h) return; const o = y * (w * 3 + 1) + 1 + x * 3; raw[o] = c[0]; raw[o + 1] = c[1]; raw[o + 2] = c[2]; };
  pintar({ px, w, h, rect(x0, y0, x1, y1, c) { for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) px(x, y, c); }, disco(cx, cy, r, c) { for (let y = cy - r; y <= cy + r; y++) for (let x = cx - r; x <= cx + r; x++) if ((x - cx) ** 2 + (y - cy) ** 2 <= r * r) px(x, y, c); } });
  const ihdr = Buffer.alloc(13); ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 2;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}
const cachePng = new Map();
function pngEscena(idNodo, hash) {
  const clave = idNodo + hash; if (cachePng.has(clave)) return cachePng.get(clave);
  const n = parseInt(idNodo.replace(/\D/g, ""), 10) || 1;
  const fondo = n % 2 ? [74, 28, 40] : [30, 32, 38];
  const buf = png(270, 480, ({ w, h, rect, disco }) => {
    rect(0, 0, w, h, fondo);
    rect(24, 40, w - 24, 52, [248, 246, 239]); rect(24, 64, w - 24 - (n * 17) % 90, 74, [248, 246, 239]);
    disco(90, 250, 26, [248, 246, 239]); rect(86, 276, 94, 360, [248, 246, 239]); rect(54, 300, 126, 306, [248, 246, 239]);
    rect(86, 360, 70, 360 + 2, [248, 246, 239]);
    if (n % 3 !== 0) { disco(190, 290, 16, [201, 204, 212]); rect(187, 306, 194, 360, [201, 204, 212]); }
    rect(24, 420, 24 + 20 * (1 + (n % 5)), 428, [201, 204, 212]);
  });
  cachePng.set(clave, buf); return buf;
}
function wav(seg) {
  const sr = 8000, n = Math.round(sr * seg), b = Buffer.alloc(44 + n);
  b.write("RIFF", 0); b.writeUInt32LE(36 + n, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22);
  b.writeUInt32LE(sr, 24); b.writeUInt32LE(sr, 28); b.writeUInt16LE(1, 32); b.writeUInt16LE(8, 34); b.write("data", 36); b.writeUInt32LE(n, 40); b.fill(128, 44);
  return b;
}
let muestraMp4 = null;
function mp4() {
  if (muestraMp4 !== null) return muestraMp4;
  const out = join(tmpdir(), "ferimenty-mock-muestra.mp4");
  if (!existsSync(out)) spawnSync("ffmpeg", ["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x1e2026:s=270x480:d=3:r=15", "-f", "lavfi", "-i", "anullsrc=r=22050:cl=mono", "-t", "3", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", out]);
  muestraMp4 = existsSync(out) ? out : "";
  return muestraMp4;
}

// ---------------- HTTP ----------------
const MIME = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".mjs": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".png": "image/png", ".woff2": "font/woff2", ".json": "application/json", ".txt": "text/plain; charset=utf-8", ".ico": "image/x-icon" };
const CSP = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' blob: data:; media-src 'self'; font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'";

function estatico(req, res, ruta) {
  if (ruta === "/") ruta = "/index.html";
  if (ruta === "/legal" || ruta === "/legal/") ruta = "/legal/index.html";
  const rel = normalize(decodeURIComponent(ruta)).replace(/^([/\\])+/, "");
  const permitido = /^(index\.html|proyecto\.html|editor\.html|arranque\.html|configuracion\.html|legal\/|css\/|js\/|assets\/)/.test(rel.split(sep).join("/"));
  const f = join(FRONT, rel);
  if (!permitido || !f.startsWith(FRONT) || !existsSync(f) || !statSync(f).isFile()) { res.writeHead(404, { "Content-Type": "text/plain" }); return res.end("No encontrado"); }
  res.writeHead(200, { "Content-Type": MIME[extname(f)] || "application/octet-stream", "Cache-Control": "no-store", "Content-Security-Policy": CSP, "X-Content-Type-Options": "nosniff" });
  createReadStream(f).pipe(res);
}

function enviarRango(req, res, buf, tipo, nombre) {
  const total = buf.length; const m = /bytes=(\d*)-(\d*)/.exec(req.headers.range || "");
  const cab = { "Content-Type": tipo, "Accept-Ranges": "bytes", "Cache-Control": "no-store", ...(nombre ? { "Content-Disposition": `attachment; filename="${nombre}"` } : {}) };
  if (m && (m[1] || m[2])) { const ini = m[1] ? +m[1] : total - +m[2]; const fin = m[1] && m[2] ? Math.min(+m[2], total - 1) : total - 1; res.writeHead(206, { ...cab, "Content-Range": `bytes ${ini}-${fin}/${total}`, "Content-Length": fin - ini + 1 }); return res.end(buf.subarray(ini, fin + 1)); }
  res.writeHead(200, { ...cab, "Content-Length": total }); res.end(buf);
}

function media(req, res, partes, query) {
  const [, , id, tipo, archivo] = partes; // ["", "media"?...]
  const p = get(id); const nombre = decodeURIComponent(archivo || "");
  if (tipo === "png" && /^b\d+-r\d+\.png$/.test(nombre)) {
    const [bid, n] = nombre.slice(0, -4).split("-r"); const r = p.beats.find((x) => x.id === bid)?.escena?.historial?.find((x) => x.n === +n);
    if (!r?.png) throw new HttpError(404, "NOT_FOUND", "sin imagen"); return enviarRango(req, res, pngEscena(bid, r.png.sha256), "image/png", null);
  }
  if (tipo === "png") { const b = p.beats.find((x) => nombre === x.id + ".png"); if (!b?.escena) throw new HttpError(404, "NOT_FOUND", "sin imagen"); return enviarRango(req, res, pngEscena(b.id, b.escena.png.sha256), "image/png", query.get("descargar") ? nombre : null); }
  if (tipo === "audio") { const b = p.beats.find((x) => nombre === x.id + ".wav"); if (!b?.audio) throw new HttpError(404, "NOT_FOUND", "sin audio"); return enviarRango(req, res, wav(Math.max(1, b.audio.duracion_real_seg)), "audio/wav"); }
  if (tipo === "renders") { if (!p._renders.some((r) => r.nombre === nombre)) throw new HttpError(404, "NOT_FOUND", "sin render"); const f = mp4(); if (!f) throw new HttpError(404, "NOT_FOUND", "sin ffmpeg para generar la muestra"); return enviarRango(req, res, readFileSync(f), "video/mp4", query.get("descargar") ? nombre : null); }
  throw new HttpError(404, "NOT_FOUND", "tipo de medio desconocido");
}

// ---------------- voz: motor, atestación y réplica (contrato v14) ----------------
const ATEST_TITULO = "Declaro, bajo mi responsabilidad, que:";
const ATEST_ITEMS = [
  "La voz de esta grabación es mía, o su titular, mayor de edad, me ha dado autorización expresa, específica y vigente para clonarla y usarla en mis videos en Ferimenty, y puedo demostrarlo si se me pide.",
  "No es la voz de un menor, ni de una persona fallecida sin autorización de quien legalmente corresponda, ni de una figura pública ni de ninguna otra persona sin su permiso.",
  "Usaré esta voz solo en mis propios videos. No la usaré para imitar a otra persona, hacerme pasar por ella, engañar, estafar ni difamar, y no quitaré el aviso de contenido generado por IA.",
  "Entiendo que Ferimenty bloqueará la voz de inmediato si recibe una denuncia y podrá borrarla y retirar los videos asociados si la denuncia procede, que puedo presentar una contranotificación, que puedo borrarla cuando quiera, y que soy responsable ante el titular de la voz y ante terceros por el uso que haga de ella.",
];
const ATEST_TEXTO = [ATEST_TITULO, ...ATEST_ITEMS.map((t, i) => `${i + 1}. ${t}`)].join("\n");
const ATEST_VERSION = "voz-atestacion-2026-11-r1";
const ATEST_SHA = sha(ATEST_TEXTO);
const TOTAL_MODELO = 1_309_000_000;
let motor = { estado: "no_instalado", motor: "Qwen3-TTS (local, MLX)", modelo: "Qwen3-TTS-12Hz-0.6B-Base-8bit", bytes_hechos: 0, bytes_total: TOTAL_MODELO, clonacion: true };
let temporizador = null;
const vocesPropias = [];
const bibliotecaEstilos = new Map();
const marcasManuales = new Map();
async function crudo(req) { const trozos = []; let n = 0; for await (const t of req) { n += t.length; if (n > 6 * 1024 * 1024) throw new HttpError(413, "PAYLOAD_TOO_LARGE", "imagen demasiado grande"); trozos.push(t); } return Buffer.concat(trozos); }

// ---------------- primer arranque (docs/contratos/PRIMER-ARRANQUE.md) ----------------
const GIB = 1024 ** 3;
const VERSION_DOCS = "2026-12-10";
const MODELO_LOCAL = { nombre: "qwen3:4b", total: 2_500_000_000 };
let arr = {};
let temporizadorModelo = null;
let temporizadorVision = null;
let temporizadorDifusion = null;
const DIFUSION_TOTAL = 3.7 * 1024 ** 3;
function reiniciarArranque({ primer = false, espacioGib = 180, ollama = "no_instalado" } = {}) {
  clearInterval(temporizador); clearInterval(temporizadorModelo); clearInterval(temporizadorVision); clearInterval(temporizadorDifusion); arr.vision = null; arr.difusion = null;
  motor = { estado: "no_instalado", motor: "Qwen3-TTS (local, MLX)", modelo: "Qwen3-TTS-12Hz-0.6B-Base-8bit", bytes_hechos: 0, bytes_total: TOTAL_MODELO, clonacion: true };
  arr = {
    // Sin `primer`, las demás pantallas parten de un arranque ya hecho (completo fijo) y el motor de voz sigue en su estado propio.
    legado: !primer, fallarVozUnaVez: primer, vozFallo: false,
    terminos: primer ? { aceptados: false, version: null, aceptados_en: null } : { aceptados: true, version: VERSION_DOCS, aceptados_en: ahora() },
    modelo: { estado: primer ? "pendiente" : "omitido", modelo: null, bytes_hechos: 0, bytes_total: 0, ollama, mensaje: "" },
    espacio: Math.round(espacioGib * GIB),
  };
}
function estadoArranque() {
  const completo = arr.legado || (arr.terminos.aceptados && motor.estado === "listo" && ["listo", "omitido"].includes(arr.modelo.estado));
  return { version_documentos: VERSION_DOCS, terminos: arr.terminos, voz: motor, modelo_local: arr.modelo, vision_local: arr.vision || { estado: "pendiente", modelo: "qwen3-vl:2b", bytes_hechos: 0, bytes_total: 2 * 1024 ** 3, mensaje: "" }, difusion_local: arr.difusion || { disponible: true, estado: "pendiente", bytes_hechos: 0, bytes_total: DIFUSION_TOTAL, mensaje: "" }, espacio_libre_bytes: arr.espacio, completo, cuenta: { decidido: cta.estado !== "sin_decidir" } };
}

// ---------------- cuenta (docs/18 DD-1 y DD-13; contrato fijo con el backend) ----------------
const CORREO_MOCK = "persona@ejemplo.com";
const CODIGO_MOCK = "ABCD-EFGH";
let cta = {};
function reiniciarCuenta({ estado = "invitado", plan = "gratis", usados = 0, sinConexion = process.argv.includes("--cuenta-sin-conexion"), expira = process.argv.includes("--cuenta-expira"), vinculoMs = 5000, navegador = true } = {}) {
  cta = { estado, plan, usados, sinConexion, expira, vinculoMs, navegador, correo: estado === "vinculada" ? CORREO_MOCK : null, vinculo: null, cuotaReal: process.argv.includes("--cuenta-cuota") };
}
const limiteCuenta = () => (cta.plan === "premium" ? null : cta.estado === "vinculada" ? 4 : 1);
function medianocheUtc() { const d = new Date(); d.setUTCHours(24, 0, 0, 0); return d.toISOString(); }
function avanzarVinculo() {
  const v = cta.vinculo;
  if (!v || v.estado !== "pendiente") return;
  if (Date.now() >= Date.parse(v.expira_en)) v.estado = "expirada";
  else if (!cta.expira && Date.now() >= v.listoEn) { v.estado = "vinculada"; cta.estado = "vinculada"; cta.correo = CORREO_MOCK; }
}
function estadoCuenta() {
  avanzarVinculo();
  const limite = limiteCuenta();
  const v = cta.vinculo;
  return {
    estado: cta.estado, decidido: cta.estado !== "sin_decidir", plan: cta.plan, correo: cta.correo,
    cuota: { limite, usados: cta.usados, restan: limite === null ? null : Math.max(0, limite - cta.usados), reinicia_en: medianocheUtc() },
    origen: "ferimenty.com", conexion: cta.sinConexion ? "sin_conexion" : "ok",
    vinculo: v ? { estado: v.estado, codigo: v.codigo, expira_en: v.expira_en } : null,
  };
}
function exigirCuota() {
  const limite = limiteCuenta();
  if (limite !== null && cta.usados >= limite) throw new HttpError(429, "quota_exceeded", "se acabaron los videos de hoy");
  if (cta.cuotaReal) cta.usados += 1;
}
async function cuentaMock(req, res, m, s) {
  const sub = s[2];
  if (s.length === 2 && m === "GET") return ok(res, estadoCuenta());
  if (sub === "vincular" && m === "POST") {
    if (cta.sinConexion) throw new HttpError(503, "SIN_CONEXION", "no hay conexión con el servicio de cuentas");
    const dura = cta.expira ? 4000 : 10 * 60 * 1000;
    cta.vinculo = { estado: "pendiente", codigo: CODIGO_MOCK, expira_en: new Date(Date.now() + dura).toISOString(), listoEn: Date.now() + cta.vinculoMs };
    return ok(res, { codigo: CODIGO_MOCK, url: `https://ferimenty.com/activar/?codigo=${CODIGO_MOCK}`, expira_en: cta.vinculo.expira_en, navegador_abierto: cta.navegador }, 202);
  }
  if (sub === "vincular" && m === "GET") {
    avanzarVinculo();
    if (!cta.vinculo) throw new HttpError(404, "NOT_FOUND", "no hay un inicio de sesión en curso");
    const { estado, codigo, expira_en } = cta.vinculo;
    return ok(res, { estado, codigo, expira_en });
  }
  if (sub === "continuar-sin-cuenta" && m === "POST") { if (cta.estado !== "vinculada") cta.estado = "invitado"; return ok(res, estadoCuenta()); }
  if (sub === "cerrar-sesion" && m === "POST") { cta.estado = "invitado"; cta.correo = null; cta.plan = "gratis"; cta.vinculo = null; return ok(res, estadoCuenta()); }
  if (sub === "abrir-web" && m === "POST") {
    const c = await cuerpo(req);
    if (!["cuenta", "planes"].includes(c.destino)) throw new HttpError(422, "SCHEMA_INVALID", "destino desconocido");
    return ok(res, { url: `https://ferimenty.com/${c.destino === "cuenta" ? "cuenta" : "planes"}/`, navegador_abierto: cta.navegador });
  }
  throw new HttpError(404, "NOT_FOUND", "ruta desconocida");
}
async function arranqueMock(req, res, m, s) {
  if (s.length === 2 && m === "GET") return ok(res, estadoArranque());
  if (s[2] === "terminos" && m === "POST") {
    const c = await cuerpo(req);
    if (c.version !== VERSION_DOCS) throw new HttpError(422, "SCHEMA_INVALID", "versión de documentos no vigente");
    arr.terminos = { aceptados: true, version: c.version, aceptados_en: ahora() };
    return ok(res, estadoArranque());
  }
  if (s[2] === "modelo-local" && m === "POST") {
    if (s[3] === "omitir") { arr.modelo = { ...arr.modelo, estado: "omitido", mensaje: "" }; return ok(res, estadoArranque()); }
    if (s[3] === "cancelar") { clearInterval(temporizadorModelo); if (arr.modelo.estado === "instalando") arr.modelo = { ...arr.modelo, estado: "pendiente", bytes_hechos: 0, mensaje: "" }; return ok(res, { ok: true }); }
    if (s[3] === "instalar") {
      if (arr.modelo.ollama === "no_instalado") throw new HttpError(409, "TOOL_MISSING", "Ollama no está instalado");
      if (arr.modelo.estado !== "instalando") {
        arr.modelo = { ...arr.modelo, estado: "instalando", modelo: MODELO_LOCAL.nombre, bytes_hechos: 0, bytes_total: MODELO_LOCAL.total, ollama: "corriendo", mensaje: "Descargando el modelo" };
        temporizadorModelo = setInterval(() => {
          arr.modelo.bytes_hechos = Math.min(MODELO_LOCAL.total, arr.modelo.bytes_hechos + MODELO_LOCAL.total / 10);
          if (arr.modelo.bytes_hechos >= MODELO_LOCAL.total) { clearInterval(temporizadorModelo); arr.modelo = { ...arr.modelo, estado: "listo", mensaje: "" }; }
        }, 350 * SPEED);
      }
      return ok(res, estadoArranque(), 202);
    }
  }
  if (s[2] === "vision-local" && m === "POST") {
    arr.vision = arr.vision || { estado: "pendiente", modelo: "qwen3-vl:2b", bytes_hechos: 0, bytes_total: 2 * 1024 ** 3, mensaje: "" };
    if (s[3] === "omitir") { arr.vision = { ...arr.vision, estado: "omitido" }; return ok(res, estadoArranque()); }
    if (s[3] === "cancelar") { clearInterval(temporizadorVision); arr.vision = { ...arr.vision, estado: "pendiente", bytes_hechos: 0 }; return ok(res, estadoArranque()); }
    if (s[3] === "instalar") {
      arr.vision = { ...arr.vision, estado: "instalando", bytes_hechos: 0 };
      temporizadorVision = setInterval(() => {
        arr.vision.bytes_hechos = Math.min(arr.vision.bytes_total, arr.vision.bytes_hechos + arr.vision.bytes_total / 10);
        if (arr.vision.bytes_hechos >= arr.vision.bytes_total) { clearInterval(temporizadorVision); arr.vision = { ...arr.vision, estado: "listo" }; }
      }, 350 * SPEED);
      return ok(res, estadoArranque(), 202);
    }
  }
  if (s[2] === "difusion-local" && m === "POST") {
    arr.difusion = arr.difusion || { disponible: true, estado: "pendiente", bytes_hechos: 0, bytes_total: DIFUSION_TOTAL, mensaje: "" };
    if (s[3] === "omitir") { arr.difusion = { ...arr.difusion, estado: "omitido" }; return ok(res, estadoArranque()); }
    if (s[3] === "cancelar") { clearInterval(temporizadorDifusion); arr.difusion = { ...arr.difusion, estado: "pendiente", bytes_hechos: 0, mensaje: "Descarga cancelada; puedes reintentarla." }; return ok(res, estadoArranque()); }
    if (s[3] === "instalar") {
      arr.difusion = { ...arr.difusion, estado: "instalando", bytes_hechos: 0, mensaje: "Descargando Stable Diffusion 1.5" };
      temporizadorDifusion = setInterval(() => {
        arr.difusion.bytes_hechos = Math.min(arr.difusion.bytes_total, arr.difusion.bytes_hechos + arr.difusion.bytes_total / 10);
        if (arr.difusion.bytes_hechos >= arr.difusion.bytes_total) { clearInterval(temporizadorDifusion); arr.difusion = { ...arr.difusion, estado: "listo", mensaje: "" }; }
      }, 350 * SPEED);
      return ok(res, estadoArranque(), 202);
    }
  }
  if (s[2] === "conectar-ia" && m === "POST") {
    const c = await cuerpo(req);
    if (!["auto", "estado", "codex", "claude-code", "claude-desktop", "opencode", "openclaw"].includes(c.client)) throw new HttpError(422, "SCHEMA_INVALID", "cliente desconocido");
    if (c.client === "estado") return ok(res, { clientes: [
      { cliente: "Codex", estado: "distinto" }, { cliente: "Claude Code", estado: "conectado" }, { cliente: "Claude Desktop", estado: "sin_conectar" },
    ] });
    return ok(res, { resultados: [
      { cliente: "codex", resultado: c.replace ? "actualizado" : "distinto", mensaje: c.replace ? "Quedó actualizado." : "Ya hay un `ferimenty` distinto; no lo cambié." },
      { cliente: "claude-code", resultado: "ya_estaba", mensaje: "Ya estaba conectado." },
      { cliente: "claude-desktop", resultado: "error", mensaje: "No se pudo escribir la configuración." },
    ], reiniciar: ["codex"] });
  }
  throw new HttpError(404, "NOT_FOUND", "ruta desconocida");
}
let idiomaMock = "es";
reiniciarCuenta({ estado: process.argv.includes("--primer-arranque") ? "sin_decidir" : "invitado" });
reiniciarArranque({ primer: process.argv.includes("--primer-arranque") });

function vocesMock(req, res, m, s, q) {
  if (s[2] === "atestacion") return ok(res, { version: ATEST_VERSION, sha256: ATEST_SHA, titulo: ATEST_TITULO, declaraciones: ATEST_ITEMS, texto: ATEST_TEXTO, minimo_seg: 3, maximo_seg: 60, recomendado_seg: 30, tamano_maximo_bytes: 25 * 1024 * 1024, maximo_voces_propias: 3 });
  if (s[2] === "modelo") {
    if (s[3] === "descargar" && m === "POST") {
      if (motor.estado === "no_instalado" || motor.estado === "error") {
        motor = { ...motor, estado: "instalando", fase: "Descargando los pesos del modelo", archivo: "model.safetensors", mensaje: "" };
        temporizador = setInterval(() => {
          motor.bytes_hechos = Math.min(TOTAL_MODELO, motor.bytes_hechos + TOTAL_MODELO / 12);
          if (arr.fallarVozUnaVez && !arr.vozFallo && motor.bytes_hechos >= TOTAL_MODELO / 2) {
            clearInterval(temporizador); arr.vozFallo = true;
            motor = { ...motor, estado: "error", fase: "", archivo: "", mensaje: "Se cortó la conexión a mitad de la descarga." };
            return;
          }
          if (motor.bytes_hechos >= TOTAL_MODELO) {
            clearInterval(temporizador);
            // Precalentamiento: con los pesos completos, el motor aún no está listo.
            motor = { ...motor, estado: "instalando", fase: "Preparando la voz", archivo: "", mensaje: "" };
            setTimeout(() => { if (motor.estado === "instalando" && motor.bytes_hechos >= TOTAL_MODELO) motor = { ...motor, estado: "listo", fase: "", archivo: "" }; }, 900 * SPEED);
          }
        }, 400 * SPEED);
      }
      return ok(res, motor, 202);
    }
    if (s[3] === "cancelar" && m === "POST") { clearInterval(temporizador); if (motor.estado === "instalando") motor = { ...motor, estado: "no_instalado", fase: "", archivo: "" }; return ok(res, { ok: true }); }
    return ok(res, motor);
  }
  if (s[2] === "propias" && m === "POST") return clonarMock(req, res, q);
  if (s[2] && s.length === 3 && m === "DELETE") {
    const i = vocesPropias.findIndex((v) => v.id === decodeURIComponent(s[2]));
    if (i < 0) throw new HttpError(404, "NOT_FOUND", "voz propia no encontrada");
    vocesPropias.splice(i, 1);
    return ok(res, { ok: true });
  }
  const base = json("voces.json");
  const listo = motor.estado === "listo";
  const voces = [...base.voces.map((v) => (v.requiere_modelo ? { ...v, requiere_modelo: !listo } : v)), ...vocesPropias.map((v) => ({ ...v, requiere_modelo: !listo }))];
  return ok(res, { voces, clonacion: { disponible: listo, estado: listo ? "disponible" : "modelo_no_descargado" }, motor });
}

async function clonarMock(req, res, q) {
  const trozos = []; let n = 0;
  for await (const t of req) { n += t.length; if (n > 25 * 1024 * 1024) throw new HttpError(413, "PAYLOAD_TOO_LARGE", "muestra demasiado grande"); trozos.push(t); }
  const datos = Buffer.concat(trozos);
  const err = (code, message) => { throw new HttpError(422, "SCHEMA_INVALID", message, { ok: false, errors: [{ code, path: "/muestra", message }], warnings: [] }); };
  if (motor.estado !== "listo") err("voice_engine_not_ready", "el modelo de voz todavía no está descargado");
  if (q.get("atestacion_sha256") !== ATEST_SHA || q.get("atestacion_version") !== ATEST_VERSION) err("attestation_outdated", "el texto de la atestación no es el vigente");
  if ((q.get("declaraciones") || "") !== "1,2,3,4") err("consent_missing", "faltan declaraciones por marcar");
  if (q.get("mayor_de_edad") !== "true") err("adult_required", "hay que confirmar que eres mayor de edad");
  if (!datos.length) err("sample_empty", "la muestra está vacía");
  if (!(datos.subarray(0, 4).toString() === "RIFF" || datos.subarray(0, 3).toString() === "ID3" || datos.subarray(0, 4).toString() === "OggS")) err("sample_format", "el archivo no es un audio admitido");
  if (vocesPropias.length >= 3) err("voice_limit", "ya tienes 3 voces propias");
  const id = "clon-" + sha(datos).slice(0, 12);
  if (!vocesPropias.some((v) => v.id === id)) vocesPropias.push({ id, nombre: (q.get("nombre") || "Mi voz").slice(0, 60), idioma: q.get("idioma") || "es", tipo: "sample", calidad: "alta" });
  return ok(res, vocesPropias.find((v) => v.id === id), 201);
}

async function cuerpo(req) { const trozos = []; for await (const t of req) trozos.push(t); if (!trozos.length) return {}; try { return JSON.parse(Buffer.concat(trozos).toString("utf8")); } catch { throw new HttpError(400, "SCHEMA_INVALID", "JSON inválido"); } }

async function api(req, res, url) {
  const m = req.method; const s = url.pathname.split("/").filter(Boolean); // ["api","proyectos",id,...]
  const q = url.searchParams;
  if (s[1] === "proyectos" && s[3] === "marcas") {
    if (m === "PUT") {
      const datos = await cuerpo(req);
      marcasManuales.set(s[2], (datos.escenas || []).map(String));
    }
    const lista = (marcasManuales.get(s[2]) || []).map((beat_id) => ({ beat_id, reason: "manual", auto: false }));
    // Una escena de ejemplo con un defecto detectado por la app, para ver el aviso con su motivo.
    const demo = s[2].endsWith("2") ? [{ beat_id: "b02", reason: "subject_missing", auto: true }] : [];
    return ok(res, { marcas: [...demo.filter((d) => !lista.some((l) => l.beat_id === d.beat_id)), ...lista] });
  }
  if (s[1] === "proyectos" && s[3] === "ilustraciones" && m === "GET") return ok(res, { mode: "hibrido", style: null, width: 1080, height: 1920, rules: { viewbox: "0 0 100 100", max_bytes: 16384, max_nodes: 40, allowed_elements: ["path"], palette: ["ink"], notes: [] }, tasks: [] });
  if (s[1] === "proyectos" && s[3] === "estilo" && s[4] === "referencias") {
    const p = get(s[2]);
    const estilo = (p.ajustes.ia ??= {}).style ??= {};
    const referenciasEstilo = estilo.references ??= [];
    if (m === "POST") {
      const datos = await crudo(req);
      const png = datos.subarray(0, 8).toString("latin1") === "\x89PNG\r\n\x1a\n";
      if (!datos.length || datos.length > 5 * 1024 * 1024 || !(png || datos[0] === 0xff)) throw new HttpError(400, "SCHEMA_INVALID", "el archivo no es una imagen PNG, JPEG o WebP");
      if (referenciasEstilo.length >= 4) throw new HttpError(422, "VALIDATION_FAILED", "demasiadas referencias");
      const ref = { id: sha(datos).slice(0, 32), mime: png ? "image/png" : "image/jpeg", bytes: datos.length, sha256: sha(datos), name: (q.get("nombre") || "referencia").slice(0, 60) };
      if (!referenciasEstilo.some((r) => r.id === ref.id)) referenciasEstilo.push(ref);
      return ok(res, ref, 201);
    }
    if (m === "DELETE") {
      const i = referenciasEstilo.findIndex((r) => r.id === s[5]);
      if (i < 0) throw new HttpError(404, "NOT_FOUND", "referencia no encontrada");
      referenciasEstilo.splice(i, 1);
      return ok(res, { ok: true });
    }
  }
  if (s[1] === "arranque") return arranqueMock(req, res, m, s);
  if (s[1] === "cuenta") return cuentaMock(req, res, m, s);
  if (s[1] === "proyectos" && s[3] === "variantes") {
    if (m === "POST") return ok(res, { idioma: "en", estado: "traduciendo", ya_existia: false });
    return ok(res, { idioma: "es", versiones: [], origen: null, disponibles: ["en"] });
  }
  if (s[1] === "proyectos" && s[3] === "publicacion" && m === "GET") {
    const redes = [{ id: "tiktok", name: "TikTok", max_hashtags: 5 }, { id: "instagram", name: "Instagram", max_hashtags: 5 }, { id: "youtube", name: "YouTube y Shorts", max_hashtags: 15, max_title: 100 }];
    return ok(res, { proyecto: { nombre: "Demo", idioma: "es" }, limites: { hashtags_total: 4, hashtags_del_tema: 3, gancho: 1, tope_comun_de_las_redes: 5, titulo_max: 100, redes }, portada: { ancho: 1080, alto: 1920, viewbox: "0 0 1080 1920", existe: false, archivo: null }, guardada: null, entrega: "/Users/persona/Documents/Ferimenty" });
  }
  if (s[1] === "entrega" && s[2] === "abrir" && m === "POST") return ok(res, { ruta: "/Users/persona/Documents/Ferimenty", abierta: true });
  if (["salud", "sistema"].includes(s[1])) return ok(res, json("salud.json"));
  if (s[1] === "equipo" && m === "GET") return ok(res, { sistema: "macos", cpu: "Apple M2", nucleos: 8, ram_gib: 8, ram_libre_gib: 2.1, gpus: [{ nombre: "Apple M2", tipo: "metal", memoria_gib: 6 }], recomendacion: { modelo: "qwen3:4b", contexto: 4096, usa_gpu: true, aviso: null } });
  if (s[1] === "conexiones" && s[2] === "sondeo" && m === "GET") return ok(res, { servidores: [{ nombre: "Ollama", url: "http://127.0.0.1:11434", modelos: ["qwen3:4b-instruct-2507-q4_K_M", "llama3.2:3b"] }] });
  if (s[1] === "estilos") {
    if (m === "GET" && !s[2]) return ok(res, { estilos: [...bibliotecaEstilos.values()].map(({ estilo }) => estilo) });
    if (m === "POST" && !s[2]) {
      const { nombre, descripcion } = await cuerpo(req);
      const estilo = { id: randomUUID(), nombre, descripcion, imagenes: [] };
      bibliotecaEstilos.set(estilo.id, { estilo, archivos: new Map() });
      return ok(res, estilo, 201);
    }
    const guardado = bibliotecaEstilos.get(s[2]);
    if (!guardado) throw new HttpError(404, "NOT_FOUND", "estilo no encontrado");
    const { estilo, archivos } = guardado;
    if (m === "POST" && s[3] === "imagenes" && !s[4]) {
      const buf = await crudo(req);
      const id = sha(buf).slice(0, 32);
      if (!archivos.has(id)) {
        archivos.set(id, buf);
        estilo.imagenes.push({ id, mime: "image/png" });
      }
      return ok(res, estilo, 201);
    }
    if (m === "GET" && s[3] === "imagenes" && archivos.has(s[4])) return enviarRango(req, res, archivos.get(s[4]), "image/png");
    if (m === "DELETE" && s[3] === "imagenes" && archivos.delete(s[4])) {
      estilo.imagenes = estilo.imagenes.filter((imagen) => imagen.id !== s[4]);
      return ok(res, estilo);
    }
    if (m === "DELETE" && !s[3]) { bibliotecaEstilos.delete(s[2]); return ok(res, { ok: true }); }
    if (m === "PUT" && !s[3]) {
      const { nombre, descripcion } = await cuerpo(req);
      return ok(res, Object.assign(estilo, { nombre, descripcion }));
    }
  }
  if (s[1] === "configuracion" && s[2] === "idioma") {
    if (m === "GET") return ok(res, { idioma: idiomaMock });
    if (m === "PUT") {
      const body = await cuerpo(req);
      if (!["es", "en"].includes(body.idioma)) throw new HttpError(400, "SCHEMA_INVALID", "idioma inválido");
      idiomaMock = body.idioma;
      return ok(res, { idioma: idiomaMock });
    }
  }
  if (s[1] === "configuracion" && s[2] === "modelo-local") {
    if (m === "GET") return ok(res, { actual: null, servidores: [{ nombre: "Ollama", url: "http://127.0.0.1:11434", modelos: ["qwen3:4b-instruct-2507-q4_K_M"] }] });
    return ok(res, { ok: true });
  }
  if (s[1] === "presets-estilo") return ok(res, json("presets-estilo.json"));
  if (s[1] === "animacion-3d" || (s[1] === "proyectos" && s[3] === "animacion-3d")) {
    return ok(res, { available: true, reason: null, engine: true, limit: 1, unlimited: false, used_today: 0, resets_at: "2030-01-01T00:00:00Z", scenes: 0, ready: false });
  }
  if (s[1] === "tonos-guion") return ok(res, json("tonos-guion.json"));
  if (s[1] === "restricciones-guion") return ok(res, json("restricciones-guion.json"));
  if (s[1] === "voces" && s[3] === "preview" && m === "GET") {
    if (![...json("voces.json").voces, ...vocesPropias].some((v) => v.id === decodeURIComponent(s[2]))) throw new HttpError(404, "NOT_FOUND", "voz no encontrada");
    return enviarRango(req, res, wav(2), "audio/wav");
  }
  if (s[1] === "biblioteca" && s[3] === "svg" && m === "GET") {
    res.writeHead(200, { "Content-Type": "image/svg+xml" });
    return res.end('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200"><circle cx="100" cy="100" r="93" fill="#f5c84c" stroke="#231f2b" stroke-width="4"/></svg>');
  }
  if (s[1] === "biblioteca") return ok(res, { simbolos: [{ id: "ic-ball-football", label: "balón de fútbol", score: 100 }, { id: "ic-ball-basketball", label: "balón de baloncesto", score: 85 }] });
  if (s[1] === "voces") return vocesMock(req, res, m, s, q);
  if (s[1] === "trabajos" && m === "GET") { const j = trabajos.get(s[2]); if (!j) throw new HttpError(404, "NOT_FOUND", "trabajo no encontrado"); return ok(res, j); }
  if (s[1] !== "proyectos") throw new HttpError(404, "NOT_FOUND", "ruta desconocida");

  if (s.length === 2) {
    if (m === "GET") return ok(res, [...proyectos.values()].sort((a, b) => b.actualizado_en.localeCompare(a.actualizado_en)).map((p) => ({ id: p.id, nombre: p.nombre, estado: p.estado, actualizado_en: p.actualizado_en })));
    if (m === "POST") {
      const c = await cuerpo(req);
      if (!c.nombre || !String(c.nombre).trim()) throw new HttpError(400, "SCHEMA_INVALID", "falta el nombre", { campo: "nombre" });
      if (!c.prompt_inicial || Array.from(String(c.prompt_inicial)).length > 12000) throw new HttpError(400, "SCHEMA_INVALID", "idea ausente o demasiado larga", { campo: "prompt_inicial" });
      const d = Number(c.duracion_objetivo_seg); if (!(d >= 5 && d <= 600)) throw new HttpError(400, "SCHEMA_INVALID", "duración fuera de 5..600 s", { campo: "duracion_objetivo_seg" });
      const p = { id: randomUUID(), nombre: c.nombre.trim(), prompt_inicial: c.prompt_inicial, duracion_objetivo_seg: d, estado: "BORRADOR", version: 1, ajustes: { ...json("proyecto-borrador.json").ajustes, ...(c.ajustes || {}) }, guion: { versiones: [], aprobado_por_usuario: false, version_aprobada: null }, personajes: [], beats: [], siguiente_beat: 1, creado_en: ahora(), actualizado_en: ahora(), _ev: [], _seq: 0, _stale: { audio: new Set(), escena: new Set() }, _activo: null, _cancelar: false, _subs: new Set(), _renders: [] };
      proyectos.set(p.id, p); return ok(res, { id: p.id, estado: p.estado }, 201);
    }
  }
  const p = get(s[2]); const sub = s[3];
  if (!sub) {
    if (m === "GET") return ok(res, publico(p));
    if (m === "DELETE") { if (p._activo) throw new HttpError(409, "STAGE_RUNNING", "etapa en curso"); proyectos.delete(p.id); return ok(res, { ok: true }); }
    if (m === "PATCH") {
      const c = await cuerpo(req); const im = req.headers["if-match"];
      if (p._activo) throw new HttpError(409, "STAGE_RUNNING", "etapa en curso");
      if (im && Number(im) !== p.version) throw new HttpError(409, "CONFLICT", "versión desactualizada", { expected: Number(im), actual: p.version });
      for (const k of ["nombre", "prompt_inicial", "duracion_objetivo_seg"]) if (c[k] !== undefined) p[k] = c[k];
      if (c.ajustes) p.ajustes = { ...p.ajustes, ...c.ajustes };
      tocar(p); return ok(res, publico(p));
    }
  }
  if (sub === "estado" && m === "GET") return ok(res, estadoPipeline(p));
  if (sub === "eventos" && m === "GET") {
    if (sseApagado) throw new HttpError(503, "EXTERNAL", "SSE desactivado por el mock");
    res.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store", Connection: "keep-alive", "X-Accel-Buffering": "no" });
    const ult = Number(req.headers["last-event-id"] || 0);
    res.write(": conectado\n\n"); p._ev.filter((e) => e.seq > ult).forEach((e) => escribirEvento(res, e));
    p._subs.add(res); const hb = setInterval(() => res.write(": heartbeat\n\n"), 15000);
    req.on("close", () => { clearInterval(hb); p._subs.delete(res); });
    return;
  }
  if (sub === "progreso" && m === "GET") {
    const d = Number(q.get("despues") || 0); const ev = p._ev.filter((e) => e.seq > d);
    const ult = [...p._ev].reverse().find((e) => e.type === "progress");
    return ok(res, { corriendo: !!p._activo, eventos: ev, error: p._fallo?.message ?? null, porcentaje: p._activo ? ult?.percent ?? 0 : null });
  }
  if (sub === "renders" && m === "GET") return ok(res, [...p._renders].reverse().map((r) => ({ ...r, url: `/media/proyectos/${p.id}/renders/${r.nombre}` })));
  if (sub === "exportaciones" && m === "POST") {
    const opciones = await cuerpo(req);
    const sizes = { "9:16": [1080, 1920], "16:9": [1920, 1080], "1:1": [1080, 1080], "4:5": [1080, 1350] };
    const formatos = opciones.formatos;
    const incluir_subtitulos = opciones.incluir_subtitulos ?? p.ajustes.incluir_subtitulos;
    if (!Array.isArray(formatos) || !formatos.length || formatos.length > 4 || formatos.some((f) => !sizes[f.aspecto])) {
      throw new HttpError(422, "SCHEMA_INVALID", "Elige entre uno y cuatro formatos.");
    }
    const job = lanzar(p, "assemble", async (j) => {
      await ciclo(p, j, "assemble", formatos.length, () => "Generando un formato de salida", null, 250);
      for (const formato of formatos) {
        const [w, h] = formato.resolucion ? [formato.resolucion.ancho, formato.resolucion.alto] : sizes[formato.aspecto];
        p._renders.push({ nombre: `export_${w}x${h}_${j.id}.mp4`, bytes: 200000, creado_en: ahora(), incluir_subtitulos });
      }
      emitir(p, "stage_completed", { stage: "assemble" });
    });
    return ok(res, { lanzado: true, job_id: job.id }, 202);
  }
  if (sub === "etapas" && m === "POST") {
    const etapa = RUTA[s[4]]; if (!etapa) throw new HttpError(404, "NOT_FOUND", "etapa desconocida");
    if (etapa === "assemble") exigirCuota();
    const job = lanzar(p, etapa, (j) => ETAPA_IMPL[etapa](p, j));
    return ok(res, { lanzado: true, job_id: job.id }, 202);
  }
  if (sub === "control-ia" && (m === "GET" || m === "DELETE")) return ok(res, { activa: false, restan_s: 0 });
  if (sub === "correr-automatico" && m === "POST") {
    const c = await cuerpo(req);
    if (p.estado !== "BORRADOR" && p.estado !== "GUION_GENERADO" && ORDEN.indexOf(p.estado) >= 6) throw new HttpError(409, "INVALID_TRANSITION", "ya está listo");
    exigirCuota();
    const job = lanzar(p, null, (j) => correrTodo(p, j, !!c.force_approve), { esperaEstado: false });
    return ok(res, { lanzado: true, job_id: job.id }, 202);
  }
  if (sub === "cancelar" && m === "POST") { p._cancelar = true; return ok(res, { ok: true }); }
  if (sub === "guion" && s[4] === "memoria" && m === "GET") {
    const version = Number(new URL(req.url, "http://x").searchParams.get("version")) || p.guion.version_aprobada || p.guion.versiones.at(-1)?.version;
    const v = p.guion.versiones.find((x) => x.version === version);
    if (!v) throw new HttpError(404, "NOT_FOUND", "versión del guion");
    return ok(res, { version: v.version, memoria: v.continuity ? { ...v.continuity, memory_schema: 2 } : null, obsoleta: !v.continuity || v.continuity.meta.text_sha256 !== sha(v.texto) });
  }
  if (sub === "guion" && s[4] === "memoria" && m === "POST") {
    const c = await cuerpo(req);
    const version = c.version || p.guion.version_aprobada || p.guion.versiones.at(-1)?.version;
    const v = p.guion.versiones.find((x) => x.version === version);
    if (!v) throw new HttpError(404, "NOT_FOUND", "versión del guion");
    const job = lanzar(p, "script", async (j) => {
      await ciclo(p, j, "script", 1, () => "extrayendo la memoria del guion", null, 600);
      v.continuity = continuidadMock(v.texto);
    }, { esperaEstado: false });
    return ok(res, { lanzado: true, job_id: job.id }, 202);
  }
  if (sub === "guion" && s[4] === "aprobar" && m === "POST") { const c = await cuerpo(req); aprobar(p, c.version); return ok(res, { estado: p.estado }); }
  if (sub === "reabrir" && m === "POST") {
    const c = await cuerpo(req); const destino = { script: "GUION_GENERADO", segment: "GUION_APROBADO", voice: "SEGMENTADO", scenes: "AUDIO_LISTO" }[c.desde];
    if (!destino) throw new HttpError(400, "SCHEMA_INVALID", "etapa desconocida");
    if (p._activo) throw new HttpError(409, "STAGE_RUNNING", "etapa en curso");
    const obs = p.beats.map((b) => ({ stage: c.desde === "voice" ? "voice" : "scenes", beat_id: b.id, artifact: c.desde === "voice" ? "audio" : "png" }));
    if (ORDEN.indexOf(p.estado) > ORDEN.indexOf(destino)) cambiarEstado(p, destino);
    if (c.desde === "voice") p.beats.forEach((b) => p._stale.audio.add(b.id)); if (c.desde === "scenes") p.beats.forEach((b) => p._stale.escena.add(b.id));
    if (c.desde === "script") { p.guion.aprobado_por_usuario = false; p.guion.version_aprobada = null; }
    return ok(res, { obsoletos: obs });
  }
  if (sub === "nodos") {
    if (s.length === 4 && m === "POST") {
      const c = await cuerpo(req); if (!c.texto_narracion) throw new HttpError(400, "SCHEMA_INVALID", "falta texto_narracion");
      const id = "b" + String(p.siguiente_beat++).padStart(2, "0");
      const nb = { id, texto_narracion: c.texto_narracion, concepto: c.concepto || "Nuevo momento", tipo: "solo", emocion: "neutral", fase: "concepto", personajes_presentes: [], duracion_estimada_seg: +(c.texto_narracion.split(/\s+/).length / 2.7).toFixed(1), audio: null, escena: null };
      const i = c.despues_de ? p.beats.findIndex((b) => b.id === c.despues_de) : -1; p.beats.splice(i < 0 ? p.beats.length : i + 1, 0, nb); tocar(p); return ok(res, { id }, 201);
    }
    if (s[4] === "reordenar" && m === "POST") {
      const c = await cuerpo(req); const a = [...(c.orden || [])].sort().join(), b2 = p.beats.map((b) => b.id).sort().join();
      if (a !== b2) throw new HttpError(400, "SCHEMA_INVALID", "el orden no es una permutación exacta");
      p.beats = c.orden.map((id) => beat(p, id)); tocar(p); return ok(res, { ok: true });
    }
    const b = beat(p, s[4]);
    if (s.length === 5 && m === "PATCH") {
      const c = await cuerpo(req);
      if (c.texto_narracion !== undefined && c.texto_narracion !== b.texto_narracion) { b.texto_narracion = c.texto_narracion; b.duracion_estimada_seg = +(c.texto_narracion.split(/\s+/).length / 2.7).toFixed(1); if (b.audio) p._stale.audio.add(b.id); if (b.escena) p._stale.escena.add(b.id); emitir(p, "scene_stale", { beat_id: b.id }); }
      if (c.concepto !== undefined) b.concepto = c.concepto;
      tocar(p); return ok(res, { ok: true });
    }
    if (s.length === 5 && m === "DELETE") { p.beats = p.beats.filter((x) => x.id !== b.id); tocar(p); return ok(res, { ok: true }); }
    if (s[5] === "regenerar-imagen" && m === "POST") { await cuerpo(req); const j = regenerarNodo(p, b, "imagen"); return ok(res, { lanzado: true, job_id: j.id }, 202); }
    if (s[5] === "regenerar-audio" && m === "POST") { const j = regenerarNodo(p, b, "audio"); return ok(res, { lanzado: true, job_id: j.id }, 202); }
  }
  if (sub === "escenas") {
    if (s.length === 4 && m === "GET") return ok(res, p.beats.map((b) => ({ scene_id: "s" + b.id.slice(1), beat_id: b.id, estado: b.escena?.estado ?? null, obsoleta: p._stale.escena.has(b.id), spec_hash: b.escena?.spec_hash ?? null, png_hash: b.escena?.png?.sha256 ?? null })));
    const b = beat(p, s[4]);
    if (s.length === 5 && m === "GET") return ok(res, b);
    if (s[5] === "spec" && m === "PUT") {
      const spec = await cuerpo(req); const rep = validarSpec(spec, q.get("nivel") === "completo");
      if (!rep.ok) return ok(res, { ok: false, validation: rep, spec_hash: null, auto_fixes_applied: [], png: null });
      const h = sha(JSON.stringify(spec)).slice(0, 16); let pngArt = b.escena?.png ?? null;
      b.escena = { spec, spec_hash: h, origen: "manual", intentos: b.escena?.intentos ?? 0, estado: q.get("nivel") === "completo" ? "capturada" : "valida", informe: rep, png: pngArt };
      if (q.get("nivel") === "completo") { pngArt = { ruta: `png/${b.id}.png`, ancho: 1080, alto: 1920, sha256: sha("p" + h), input_hash: h }; b.escena.png = pngArt; p._stale.escena.delete(b.id); emitir(p, "scene_ready", { beat_id: b.id, spec_hash: h, origin: "manual", attempts: 0 }); }
      tocar(p); return ok(res, { ok: true, validation: rep, spec_hash: h, auto_fixes_applied: [], png: pngArt });
    }
    if (s[5] === "brief" && m === "GET") {
      const h = sha("brief" + b.id);
      return ok(res, {
        scene_authoring: p.ajustes.scene_authoring ?? "single", direction_stale: false,
        direction: b.escena ? { action: "Acción de ejemplo", focal_point: "Figura principal", composition: "Figura centrada", title: b.escena.spec?.title?.text ?? null, cast: [], props: [], brief_hash: h } : null,
        brief: { brief_version: 1, memory_source: "derived", hash: h, setting: null, cast: [], tone: [], findings: [],
          style: { preset: p.ajustes.estilo.preset, accent: null, palette: [], phase_background: null },
          canvas: { aspect: p.ajustes.estilo.aspecto, width: 1080, height: 1920, layout: "vertical" },
          beat: { id: b.id, shot: "single", narration: b.texto_narracion, concept: b.concepto } },
      });
    }
    // ---- contrato v9: edición por escena
    if (s[5] === "prompt" && s.length === 6 && m === "GET") {
      const h = sha("brief" + b.id); const e = b.escena;
      const dir = e?.direction ?? null;
      return ok(res, {
        scene_authoring: p.ajustes.scene_authoring ?? "single", direction: dir, direction_stale: false, spec: e?.spec ?? null,
        image_prompt: dir?.visual_action ? promptImagen(dir.visual_action) : null,
        director_prompt: `CATÁLOGO (mock) ${b.texto_narracion}`, author_prompt: dir ? `DIRECCIÓN ACEPTADA (mock) ${JSON.stringify(dir)}` : null,
        png: e?.png ?? null, warnings: e?.informe?.warnings ?? [],
        revisions: [...(e?.historial ?? [])].reverse().map((r) => ({ n: r.n, motivo: r.motivo, archivada_en: r.archivada_en, spec_hash: r.spec_hash, origen: r.origen, titulo: r.spec?.title?.text ?? "", png: r.png })),
        brief: { brief_version: 1, memory_source: "derived", hash: h, setting: null, cast: [], tone: [], findings: [], style: { preset: p.ajustes.estilo.preset, accent: null, palette: [], phase_background: null }, canvas: { aspect: p.ajustes.estilo.aspecto, width: 1080, height: 1920, layout: "vertical" }, beat: { id: b.id, shot: "single", narration: b.texto_narracion, concept: b.concepto } },
      });
    }
    if (s[5] === "prompt" && s[6] === "validar" && m === "POST") {
      const c = await cuerpo(req); const d = { ...c.direction, title: (c.direction?.title ?? "").toUpperCase() || undefined };
      const warnings = (d.action || "").length > 160 ? [{ code: "text_too_long", path: "/action", message: "La acción supera 160 caracteres.", hint: "Acórtala" }] : [];
      if (d.visual_action?.prompt) d.visual_action = accionDePrompt(d.visual_action.prompt);
      return ok(res, { direction: d, warnings, image_prompt: d.visual_action ? promptImagen(d.visual_action) : null, author_prompt: `DIRECCIÓN ACEPTADA (mock) ${JSON.stringify(d)}` });
    }
    if (s[5] === "prompt" && s.length === 6 && m === "PUT") {
      const c = await cuerpo(req); if (p._activo) throw new HttpError(409, "STAGE_RUNNING", "etapa en curso");
      const d = c.direction; archivar(b, "prompt_editado");
      const j = regenerarNodo(p, b, "imagen", (e) => { e.direction = { ...d, title: (d.title || "").toUpperCase() }; if (d.title) e.spec = { ...e.spec, title: { ...e.spec.title, text: d.title.toUpperCase() } }; });
      return ok(res, { lanzado: true, job_id: j.id, warnings: [], obsoletos: ["png"], reensamblar: p.estado === "ENSAMBLADO" || p.estado === "EDITADO", beat: b }, 202);
    }
    if (s[5] === "rehacer" && m === "POST") {
      const c = await cuerpo(req); if (p._activo) throw new HttpError(409, "STAGE_RUNNING", "etapa en curso");
      if (c.narracion === false && c.imagen === false && c.voz === false) throw new HttpError(422, "SCHEMA_INVALID", "nada que rehacer");
      if (c.narracion) { b.texto_narracion = "Dicho de otro modo, " + b.texto_narracion; }
      if (c.imagen !== false) archivar(b, "rehecha");
      const j = regenerarNodo(p, b, c.imagen !== false ? "imagen" : "audio");
      return ok(res, { lanzado: true, job_id: j.id, warnings: [], obsoletos: [], reensamblar: true, beat: b }, 202);
    }
    if (s[5] === "narracion" && m === "PUT") {
      const c = await cuerpo(req); if (p._activo) throw new HttpError(409, "STAGE_RUNNING", "etapa en curso");
      if (typeof c.texto !== "string") throw new HttpError(422, "SCHEMA_INVALID", "falta texto");
      b.texto_narracion = c.texto; b.duracion_estimada_seg = +(c.texto.split(/\s+/).length / 2.7).toFixed(1); if (b.audio) p._stale.audio.add(b.id);
      emitir(p, "scene_edited", { beat_id: b.id, action: "narracion" }); tocar(p);
      const job = c.regenerar_voz !== false || c.regenerar_imagen ? regenerarNodo(p, b, c.regenerar_imagen ? "imagen" : "audio") : null;
      return ok(res, { lanzado: !!job, job_id: job?.id ?? null, warnings: [], obsoletos: ["audio"], reensamblar: true, beat: b }, job ? 202 : 200);
    }
    if (s[5] === "voz" && m === "PUT") {
      const c = await cuerpo(req); if (p._activo) throw new HttpError(409, "STAGE_RUNNING", "etapa en curso");
      const catalogo = json("voces.json").voces.map((v) => v.id);
      if (c.voice_id !== null && !catalogo.includes(c.voice_id)) throw new HttpError(422, "SCHEMA_INVALID", "voz desconocida");
      if (c.voice_id === null) delete b.voz; else b.voz = { builtin: c.voice_id };
      emitir(p, "scene_edited", { beat_id: b.id, action: "voz" }); tocar(p);
      const job = c.regenerar !== false ? regenerarNodo(p, b, "audio") : null;
      return ok(res, { lanzado: !!job, job_id: job?.id ?? null, warnings: [], obsoletos: [], reensamblar: true, beat: b }, job ? 202 : 200);
    }
    if (s[5] === "imagen" && s[6] === "revertir" && m === "POST") {
      const c = await cuerpo(req); const e = b.escena; const r = e?.historial?.find((x) => x.n === c.revision);
      if (!r) throw new HttpError(404, "NOT_FOUND", "revisión inexistente");
      archivar(b, "restaurada"); e.historial = e.historial.filter((x) => x !== r);
      Object.assign(e, { spec: r.spec, direction: r.direction, spec_hash: r.spec_hash, png: r.png, estado: r.estado });
      emitir(p, "scene_edited", { beat_id: b.id, action: "revertir" }); tocar(p);
      return ok(res, { lanzado: false, job_id: null, warnings: [], obsoletos: [], reensamblar: true, beat: b });
    }
    if (s[5] === "movimiento" && s[6] === "vista-previa" && m === "POST") {
      const c = await cuerpo(req); const tiempos = c.tiempos || [0, 0.25, 0.5, 0.75, 1];
      const px = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
      return ok(res, { tiempos, fotogramas: tiempos.map(() => px), informe: {} });
    }
    if (s[5] === "validar" && m === "POST") { const c = await cuerpo(req); return ok(res, validarSpec(b.escena?.spec, c.nivel === "completo")); }
  }
  throw new HttpError(404, "NOT_FOUND", "ruta desconocida");
}

createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  try {
    if (url.pathname === "/__mock/sse") { sseApagado = url.searchParams.get("off") === "1"; return ok(res, { sseApagado }); }
    if (url.pathname === "/__mock/cuenta") {
      const q = url.searchParams;
      if (q.get("estado")) reiniciarCuenta({ estado: q.get("estado"), plan: q.get("plan") || "gratis", usados: Number(q.get("usados") || 0), sinConexion: q.get("sin_conexion") === "1", expira: q.get("expira") === "1", vinculoMs: Number(q.get("vinculo_ms") || 5000), navegador: q.get("navegador") !== "0" });
      else {
        if (q.get("usados")) cta.usados = Number(q.get("usados"));
        if (q.get("plan")) cta.plan = q.get("plan");
        if (q.get("sin_conexion")) cta.sinConexion = q.get("sin_conexion") === "1";
        if (q.get("expira")) cta.expira = q.get("expira") === "1";
        if (q.get("vinculo_ms")) cta.vinculoMs = Number(q.get("vinculo_ms"));
        if (q.get("navegador")) cta.navegador = q.get("navegador") !== "0";
      }
      return ok(res, estadoCuenta());
    }
    if (url.pathname === "/__mock/arranque") {
      const q = url.searchParams;
      if (q.get("modo")) reiniciarCuenta({ estado: q.get("modo") === "primer" ? "sin_decidir" : "invitado" });
      if (q.get("modo")) reiniciarArranque({ primer: q.get("modo") === "primer", espacioGib: Number(q.get("espacio_gib") || 180), ollama: q.get("ollama") || "no_instalado" });
      else { if (q.get("espacio_gib")) arr.espacio = Math.round(Number(q.get("espacio_gib")) * GIB); if (q.get("ollama")) arr.modelo.ollama = q.get("ollama"); }
      return ok(res, estadoArranque());
    }
    if (url.pathname.startsWith("/api/")) return await api(req, res, url);
    if (url.pathname.startsWith("/media/proyectos/")) return media(req, res, url.pathname.split("/").slice(1), url.searchParams);
    if (req.method !== "GET") throw new HttpError(405, "INTERNAL", "método no permitido");
    return estatico(req, res, url.pathname);
  } catch (e) { if (!res.headersSent) problema(res, e instanceof HttpError ? e : new HttpError(500, "INTERNAL", String(e.message))); else res.end(); }
}).listen(PORT, "127.0.0.1", () => console.log(`Mocks de Ferimenty en http://127.0.0.1:${PORT}  (velocidad x${SPEED}${VACIO ? ", sin proyectos" : ""})`));
