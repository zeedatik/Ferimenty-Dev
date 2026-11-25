#!/usr/bin/env node
// Contrato v9 sobre el servidor real (perfil fake): editar el prompt, la narración y la voz de UNA
// escena, rehacerla, volver a una versión anterior y reensamblar sin recalcular las demás.
// Uso: node scripts/e2e-escenas.mjs BASE PROJECT_ID  (el proyecto ya está ensamblado, ver e2e.sh)
import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";

const [base, id] = process.argv.slice(2);
assert.ok(base && id, "Uso: node scripts/e2e-escenas.mjs BASE ID");
const project = `/api/proyectos/${id}`;

async function call(path, { method = "GET", body, status } = {}) {
  const response = await fetch(base + path, {
    method,
    headers: body === undefined ? {} : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
    signal: AbortSignal.timeout(10_000),
  });
  if (status) assert.equal(response.status, status, `${method} ${path}`);
  return response;
}
const json = async (path, opts) => (await call(path, opts)).json();

async function done(job) {
  for (let i = 0; i < Number(process.env.E2E_ESCENAS_POLLS ?? 200); i++) {
    const j = await json(`/api/trabajos/${job}`);
    if (j.status === "succeeded") return j;
    assert.ok(["queued", "running"].includes(j.status), JSON.stringify(j));
    await delay(50);
  }
  assert.fail("trabajo sin terminar");
}

/** Lo que identifica por hash a cada escena: spec, PNG y audio. */
const fingerprint = (beat) => JSON.stringify({
  id: beat.id,
  text: beat.texto_narracion,
  spec: beat.escena?.spec_hash,
  png: beat.escena?.png?.sha256,
  wav: beat.audio?.sha256,
  voz: beat.voz ?? null,
});
const snapshot = async () => Object.fromEntries((await json(project)).beats.map((b) => [b.id, fingerprint(b)]));
function onlyChanged(before, after, expected) {
  const changed = Object.keys(before).filter((k) => before[k] !== after[k]).sort();
  assert.deepEqual(changed, [...expected].sort(), `solo debían cambiar ${expected}`);
}

const first = await snapshot();
const ids = Object.keys(first);
assert.ok(ids.length >= 8);
const [, , target, other] = ids; // b03 y b04
const scene = `${project}/escenas/${target}`;
const n = ids.length;

// 1. Prompt de la imagen: ver, validar sin guardar y regenerar SOLO esa escena.
const view = await json(`${scene}/prompt`);
assert.ok(view.director_prompt.includes("CATÁLOGO"));
// En `two_stage` la escena guarda la dirección que recibió el autor. En `single` no hay director:
// la vista no trae dirección ni prompt del autor (se ve la spec), y quien edita escribe una
// dirección desde cero; se regenera con el autor de dos etapas (contrato v9).
const single = view.scene_authoring === "single";
if (single) {
  assert.equal(view.direction, null);
  assert.equal(view.author_prompt, null);
  assert.ok(view.spec?.title && view.png);
} else {
  assert.ok(view.author_prompt && view.direction.title && view.png);
}
assert.deepEqual(view.revisions, []);
const direction = single
  ? { action: "Un explorador observa una brújula", focal_point: "la brújula", composition: "plano medio centrado", title: "titulo editado e2e", user_note: "Que el personaje mire a la derecha" }
  : { ...view.direction, title: "titulo editado e2e", user_note: "Que el personaje mire a la derecha" };
delete direction.brief_hash;
const checked = await json(`${scene}/prompt/validar`, { method: "POST", body: { direction }, status: 200 });
assert.equal(checked.direction.title, "TITULO EDITADO E2E");
assert.ok(checked.author_prompt.includes("INDICACIÓN DEL USUARIO"));
assert.deepEqual(await snapshot(), first, "validar no guarda nada");

const edited = await json(`${scene}/prompt`, { method: "PUT", body: { direction }, status: 202 });
assert.ok(edited.job_id && edited.reensamblar);
await done(edited.job_id);
const afterPrompt = await snapshot();
onlyChanged(first, afterPrompt, [target]);
const withHistory = (await json(project)).beats.find((b) => b.id === target);
assert.equal(withHistory.escena.spec.title.text, "TITULO EDITADO E2E");
assert.equal(withHistory.escena.historial.length, 1);
const old = withHistory.escena.historial[0];
assert.equal(old.motivo, "prompt_editado");
assert.notEqual(old.png.sha256, withHistory.escena.png.sha256);
const oldPng = await call(`/media/proyectos/${id}/png/${old.png.ruta.replace("png/", "")}`, { status: 200 });
assert.equal(oldPng.headers.get("content-type"), "image/png", "la versión anterior se puede ver");
// Progreso por escena y eventos SSE/sondeo del trabajo.
const events = (await json(`${project}/progreso?despues=0`)).eventos;
assert.ok(events.some((e) => e.type === "progress" && e.beat_id === target && e.job_id === edited.job_id));
assert.ok(events.some((e) => e.type === "scene_ready" && e.beat_id === target));
const status = await json(`${project}/estado`);
assert.equal(status.etapas.find((e) => e.etapa === "assemble").obsoleta, true, "el video quedó atrás");

// 2. Narración: solo el audio queda obsoleto; la imagen se conserva.
const narration = await json(`${project}/escenas/${other}/narracion`, {
  method: "PUT", body: { texto: "La brújula giró despacio y mostró un camino nuevo.", regenerar_voz: false }, status: 200,
});
assert.equal(narration.job_id, null);
assert.deepEqual(narration.obsoletos, ["audio"]);
assert.ok(narration.warnings.some((w) => w.code === "image_not_regenerated"));
onlyChanged(afterPrompt, await snapshot(), [other]);
assert.equal((await json(`${project}/estado`)).nodos.find((x) => x.id === other).audio, "obsoleta");

// 3. Voz de esa escena con una voz del catálogo vigente; una desconocida se rechaza.
const voices = (await json("/api/voces")).voces;
assert.ok(voices.length >= 2, "el perfil fake ofrece dos voces");
const unknown = await json(`${project}/escenas/${other}/voz`, { method: "PUT", body: { voice_id: "no-existe" }, status: 422 });
assert.equal(unknown.code, "SCHEMA_INVALID");
const chosen = voices.at(-1).id;
const voice = await json(`${project}/escenas/${other}/voz`, { method: "PUT", body: { voice_id: chosen }, status: 202 });
await done(voice.job_id);
const afterVoice = await snapshot();
onlyChanged(afterPrompt, afterVoice, [other]);
assert.deepEqual((await json(project)).beats.find((b) => b.id === other).voz, { builtin: chosen });
assert.equal((await json(`${project}/estado`)).nodos.find((x) => x.id === other).audio, "lista");

// 4. Rehacer una tercera escena completa (narración, imagen y voz) sin tocar el resto.
const third = ids[4];
const redo = await json(`${project}/escenas/${third}/rehacer`, {
  method: "POST", body: { narracion: true, imagen: true, voz: true }, status: 202,
});
await done(redo.job_id);
const afterRedo = await snapshot();
onlyChanged(afterVoice, afterRedo, [third]);
assert.ok((await json(project)).beats.find((b) => b.id === third).texto_narracion.startsWith("Dicho de otro modo"));
await json(`${project}/escenas/${third}/rehacer`, { method: "POST", body: { narracion: false, imagen: false, voz: false }, status: 422 });

// 5. Volver a la versión anterior de la imagen: restaura el mismo PNG, sin recapturar.
const reverted = await json(`${scene}/imagen/revertir`, { method: "POST", body: { revision: old.n }, status: 200 });
assert.equal(reverted.job_id, null);
const back = (await json(project)).beats.find((b) => b.id === target);
assert.equal(back.escena.png.sha256, old.png.sha256);
assert.equal(back.escena.spec_hash, old.spec_hash);
assert.equal(back.escena.historial.at(-1).motivo, "restaurada");
await json(`${scene}/imagen/revertir`, { method: "POST", body: { revision: 999 }, status: 404 });
onlyChanged(afterRedo, await snapshot(), [target]);

// 6. Reensamblar el MP4 y una variante. Cambiar la duración de un audio (narración, voz) desplaza el
// redondeo acumulado a frames de las escenas que le siguen y esas pueden recalcularse; las anteriores
// y las que no cambian de duración se reutilizan.
const assemble = async () => (await done((await json(`${project}/etapas/ensamblar`, { method: "POST", body: {}, status: 202 })).job_id)).result;
const masterA = await assemble();
assert.equal(masterA.report.clips_total, n);
assert.ok(masterA.report.clips_reused >= 3, `maestro: ${masterA.report.clips_reused}/${n} clips reutilizados`);
const square = { formatos: [{ aspecto: "1:1" }] };
const variantJob = async () => (await done((await json(`${project}/exportaciones`, { method: "POST", body: square, status: 202 })).job_id)).result.exportaciones[0];
const exportA = await variantJob();
assert.equal(exportA.clips_total, n);
// Un cambio que no altera duraciones (la imagen de una sola escena): solo esa escena se recalcula.
const edit = ids[5];
const view2 = await json(`${project}/escenas/${edit}/prompt`);
const d2 = { ...(view2.direction ?? direction), title: "otro titulo e2e" };
delete d2.brief_hash;
await done((await json(`${project}/escenas/${edit}/prompt`, { method: "PUT", body: { direction: d2 }, status: 202 })).job_id);
const masterB = await assemble();
assert.equal(masterB.report.clips_total - masterB.report.clips_reused, 1, "el maestro recalcula solo la escena editada");
const exportB = await variantJob();
assert.equal(exportB.clips_total - exportB.clips_reused, 1, "la variante recalcula solo la escena editada");
assert.equal((await json(project)).estado, "EDITADO");
// Sin más cambios, otro ensamblado vuelve a ENSAMBLADO y reutiliza todos los clips.
const masterC = await assemble();
assert.equal(masterC.report.clips_reused, n);
assert.equal((await json(project)).estado, "ENSAMBLADO");

console.log(`Edición por escena: solo cambió lo editado; el MP4 reutilizó ${masterB.report.clips_reused}/${n} clips y la variante ${exportB.clips_reused}/${exportB.clips_total}`);
