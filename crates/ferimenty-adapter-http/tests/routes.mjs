// Prueba los handlers sobre la instancia HTTP real y el proyecto generado por e2e.sh.
import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";

const [base, id] = process.argv.slice(2);
const projectPath = `/api/proyectos/${id}`;
assert.ok(base && id, "Uso: node routes.mjs BASE ID");

async function request(path, status = 200, { method = "GET", body, headers } = {}) {
  const response = await fetch(base + path, {
    method,
    headers: { ...(body === undefined ? {} : { "Content-Type": "application/json" }), ...headers },
    body: body === undefined ? undefined : JSON.stringify(body),
    signal: AbortSignal.timeout(5000),
  });
  assert.equal(response.status, status, `${method} ${path}: ${response.status}`);
  if (status >= 400 && !path.startsWith("/media")) {
    assert.match(response.headers.get("content-type"), /^application\/problem\+json/);
  }
  return response;
}

async function json(path, status, opts) {
  return (await request(path, status, opts)).json();
}

async function jobDone(id) {
  for (let i = 0; i < 100; i++) {
    const job = await json(`/api/trabajos/${id}`);
    if (job.status === "succeeded") return job;
    assert.ok(["queued", "running"].includes(job.status), JSON.stringify(job));
    await delay(50);
  }
  assert.fail("Trabajo sin terminar");
}

for (const path of ["/", "/editor.html", "/proyecto.html", "/css/app.css", "/js/nucleo/api.js", "/assets/icons/sprite.svg"]) {
  const response = await request(path);
  assert.match(response.headers.get("content-security-policy"), /script-src 'self'/);
  assert.equal(response.headers.get("x-content-type-options"), "nosniff");
  await response.body.cancel();
}

for (const [path, field] of Object.entries({
  salud: "tools",
  sistema: "adapters",
  "presets-estilo": "presets",
  "tonos-guion": "tonos",
  "restricciones-guion": "restricciones",
  voces: "voces",
})) {
  assert.ok(field in await json(`/api/${path}`));
}

const health = await json("/api/salud");
assert.deepEqual(await json("/api/sistema"), health);
assert.match(health.adapters.llm, /^fake:/);
assert.deepEqual(health.tools, { chromium: false, ffmpeg: false, ollama: false });

assert.ok((await json("/api/proyectos")).some((p) => p.id === id));

// Densidad de escenas (contrato v15): el ritmo resuelve N, el rango se valida y los proyectos v14 no cambian.
{
  const base0 = await json(`/api/proyectos/${id}`);
  const crear = (ajustes, duracion = 60) => ({
    nombre: "Densidad", prompt_inicial: "Una idea", duracion_objetivo_seg: duracion, ajustes: { ...base0.ajustes, ...ajustes },
  });
  const creado = await json("/api/proyectos", 201, { method: "POST", body: crear({ densidad: { modo: "ritmo", segundos: 6 }, nodos_objetivo: 5 }) });
  const leido = await json(`/api/proyectos/${creado.id}`);
  assert.equal(leido.ajustes.nodos_objetivo, 10, "ritmo 6 s en 60 s = 10 imágenes");
  assert.deepEqual(leido.ajustes.densidad, { modo: "ritmo", segundos: 6 });
  await json("/api/proyectos", 422, { method: "POST", body: crear({ densidad: { modo: "ritmo", segundos: 1 } }) });
  await json("/api/proyectos", 422, { method: "POST", body: crear({ densidad: { modo: "cantidad" }, nodos_objetivo: 2 }) });
  await json("/api/proyectos", 422, { method: "POST", body: crear({ densidad: { modo: "cantidad" }, nodos_objetivo: 61 }) });
  const minimo = await json("/api/proyectos", 201, { method: "POST", body: crear({ densidad: { modo: "cantidad" }, nodos_objetivo: 3 }) });
  assert.equal((await json(`/api/proyectos/${minimo.id}`)).ajustes.nodos_objetivo, 3);
  const sinModo = await json("/api/proyectos", 201, { method: "POST", body: crear({ densidad: undefined, nodos_objetivo: 9 }) });
  assert.deepEqual((await json(`/api/proyectos/${sinModo.id}`)).ajustes.densidad, { modo: "cantidad" }, "un proyecto nuevo sin modo pide la cantidad exacta");
  for (const extra of [creado.id, minimo.id, sinModo.id]) await request(`/api/proyectos/${extra}`, 200, { method: "DELETE" });
}
const project = await json(projectPath);
assert.equal((await json(projectPath + "/estado")).estado, "ENSAMBLADO");
const events = (await json(projectPath + "/progreso?despues=0")).eventos;
assert.ok(events.length > 2);
assert.deepEqual(events.map((event) => event.seq), events.map((_, index) => index + 1));

const controller = new AbortController();
try {
  const after = events.at(-2).seq;
  const sse = await fetch(base + projectPath + "/eventos", {
    headers: { "Last-Event-ID": String(after) },
    signal: AbortSignal.any([controller.signal, AbortSignal.timeout(5000)]),
  });
  assert.equal(sse.status, 200);
  assert.match(sse.headers.get("content-type"), /^text\/event-stream/);
  const reader = sse.body.pipeThrough(new TextDecoderStream()).getReader();
  let text = "";
  while (!text.includes("\n\n")) {
    const next = await reader.read();
    assert.ok(!next.done);
    text += next.value;
  }
  assert.equal(text.match(/^id: (\d+)/m)?.[1], String(after + 1));
} finally {
  controller.abort();
}

const original = project.beats[0];
const beat = original.id;
assert.equal((await json(projectPath + "/escenas")).length, project.beats.length);
assert.equal((await json(projectPath + "/escenas/" + beat)).id, beat);
assert.ok((await json(projectPath + "/escenas/" + beat + "/validar", 200, {
  method: "POST", body: { nivel: "esquema" },
})).ok);
const rejected = await json(projectPath + "/escenas/" + beat + "/spec", 200, {
  method: "PUT", body: { beat_id: beat },
});
assert.equal(rejected.ok, false);
assert.ok(rejected.validation.errors.length > 0);
const updated = await json(projectPath + "/escenas/" + beat + "/spec?nivel=completo", 200, {
  method: "PUT", body: original.escena.spec,
});
assert.ok(updated.ok);
assert.match(updated.png.ruta, /\.png$/);

for (const [path, type] of [[`png/${beat}.png`, "image/png"], [`audio/${beat}.wav`, "audio/wav"]]) {
  const res = await request(`/media/proyectos/${id}/${path}`, 206, { headers: { Range: "bytes=0-7" } });
  assert.equal(res.headers.get("content-type"), type);
  assert.equal((await res.arrayBuffer()).byteLength, 8);
}
await request(`/media/proyectos/${id}/png/ausente.png`, 404);
await request(`/media/proyectos/${id}/png/..%2Fsecreto.png`, 403);
const filename = (await json(projectPath + "/renders")).find((render) => render.nombre === "video_v1.mp4").url;
const head = await request(filename + "?descargar=1", 200, { method: "HEAD" });
assert.match(head.headers.get("content-disposition"), /attachment; filename="video_v1\.mp4"/);
const outOfRange = await request(filename, 416, { headers: { Range: "bytes=999999999-" } });
assert.match(outOfRange.headers.get("content-range"), /^bytes \*\//);

const reorder = projectPath + "/nodos/reordenar";
assert.equal((await json(reorder, 400, { method: "POST", body: { orden: [] } })).code, "SCHEMA_INVALID");
const additionalBeat = { method: "POST", body: { texto_narracion: "Hay otra pista.", despues_de: beat } };
const overBudget = await json(projectPath + "/nodos", 422, additionalBeat);
assert.ok(overBudget.details.errors.some((error) => error.code === "image_budget"));
assert.equal((await json(projectPath)).beats.length, project.beats.length);
await json(projectPath, 200, {
  method: "PATCH", body: { ajustes: { ...project.ajustes, nodos_objetivo: project.ajustes.nodos_objetivo + 1 } },
});
const added = await json(projectPath + "/nodos", 201, additionalBeat);
const addedPath = projectPath + "/nodos/" + added.id;
assert.equal((await json(addedPath, 200, { method: "PATCH", body: { concepto: "Otra pista" } })).concepto, "Otra pista");
assert.ok((await json(addedPath, 200, { method: "DELETE" })).ok);
assert.ok((await json(reorder, 200, { method: "POST", body: { orden: project.beats.map((b) => b.id) } })).ok);
for (const action of ["regenerar-imagen", "regenerar-audio"]) {
  const launched = await json(`${projectPath}/nodos/${beat}/${action}`, 202, {
    method: "POST", body: action === "regenerar-imagen" ? { modo: "plantilla" } : {},
  });
  await jobDone(launched.job_id);
}
assert.ok(Array.isArray((await json(projectPath + "/reabrir", 200, {
  method: "POST", body: { desde: "scenes" },
})).obsoletos));

const second = await json("/api/proyectos", 201, {
  method: "POST", body: { nombre: "Pruebas del contrato HTTP", prompt_inicial: project.prompt_inicial, duracion_objetivo_seg: 60 },
});
const secondPath = "/api/proyectos/" + second.id;
const missing = await json("/api/proyectos/no-existe", 404);
assert.equal(missing.code, "NOT_FOUND");
const invalid = await json("/api/proyectos", 422, {
  method: "POST", body: { nombre: "x", prompt_inicial: "x", duracion_objetivo_seg: 0 },
});
assert.equal(invalid.code, "SCHEMA_INVALID");
const stale = await json(secondPath, 412, { method: "PATCH", headers: { "If-Match": "999" }, body: { nombre: "Nombre incorrecto" } });
assert.equal(stale.details.actual, 1);
const saved = await json(secondPath, 200, { method: "PATCH", headers: { "If-Match": '"1"' }, body: { nombre: "Nombre correcto" } });
assert.equal(saved.version, 2);
assert.equal(saved.nombre, "Nombre correcto");
const conflict = await json(secondPath + "/etapas/ensamblar", 409, { method: "POST" });
assert.equal(conflict.code, "INVALID_TRANSITION");
const start = await json(secondPath + "/etapas/guion", 202, { method: "POST" });
await jobDone(start.job_id);
const script = (await json(secondPath)).guion.versiones.at(-1);
assert.equal((await json(secondPath + "/guion/aprobar", 200, { method: "POST", body: { version: script.version } })).estado, "GUION_APROBADO");
assert.ok((await json(secondPath + "/cancelar", 200, { method: "POST" })).ok);
assert.equal((await json(secondPath, 403, {
  method: "DELETE", headers: { Origin: "https://example.invalid" },
})).code, "PATH_DENIED");
assert.ok((await json(secondPath, 200, { method: "DELETE" })).ok);
await json(secondPath, 404);
console.log("Contrato HTTP de rutas, errores, reanudación SSE y rangos: correcto");
