#!/usr/bin/env node
// N7 y N8. Ejecutar después de cargo build -p ferimenty.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile, readdir, rm, stat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as delay } from 'node:timers/promises';
import { parseArgs } from 'node:util';

const { values: options } = parseArgs({
  options: {
    profile: { type: 'string', default: 'fake' },
    bin: { type: 'string', default: 'target/debug/ferimenty' },
    url: { type: 'string' },
    'token-file': { type: 'string' },
    legacy: { type: 'boolean', default: false },
    'comparison-only': { type: 'boolean', default: false },
    'check-scenes': { type: 'string' },
    'reopen-copy': { type: 'string' },
    'cinematic-only': { type: 'boolean' },
    'external-only': { type: 'boolean', default: false },
    'audit-leaks': { type: 'boolean', default: false },
    'ollama-tools': { type: 'boolean', default: false },
    'ollama-url': { type: 'string', default: 'http://127.0.0.1:11434' },
    'data-dir': { type: 'string' },
    prompt: { type: 'string' },
    seconds: { type: 'string', default: '60' },
    nodes: { type: 'string', default: '12' },
    'force-approve': { type: 'boolean', default: false },
    'scene-authoring': { type: 'string', default: 'single' },
  },
});
const protocol = options.legacy ? '2025-11-25' : '2026-07-28';
const info = { name: 'ferimenty-smoke', version: '1.0.0' };
const metadata = {
  'io.modelcontextprotocol/protocolVersion': protocol,
  'io.modelcontextprotocol/clientInfo': info,
  'io.modelcontextprotocol/clientCapabilities': {},
};

const expectedTools = [
  'approve_script', 'approve_visual_sample', 'assemble_video', 'cancel_job',
  'capture_scene_png', 'create_project', 'define_art_assets', 'define_beats',
  'delete_project', 'edit_scene_narration', 'edit_scene_prompt', 'export_project',
  'forget_voice', 'generate_art_asset', 'generate_voice', 'get_contact_sheet',
  'get_illustration_tasks', 'get_job', 'get_my_style_image', 'get_project_status',
  'get_scene_plans', 'get_scene_preview', 'get_scene_prompt', 'get_style_reference',
  'get_video_options', 'get_voice_engine', 'list_art_assets', 'list_my_styles',
  'list_projects', 'list_scene_templates', 'list_scenes', 'list_voices',
  'mark_scenes', 'plan_scene_motion', 'plan_scene_visuals', 'read_script',
  'redo_scene', 'regenerate_scene', 'reopen_from', 'revert_scene_image',
  'review_script', 'run_all', 'run_stage', 'set_scene_voice',
  'submit_scene_art', 'submit_scene_illustration', 'submit_scene_spec', 'submit_story_memory',
  'validate_scene', 'write_script',
];

async function stdio() {
  const provided = options['data-dir'];
  const directory = provided ? resolve(provided) : await mkdtemp(join(tmpdir(), 'ferimenty-mcp-'));
  const child = spawn(resolve(options.bin), [
    'mcp-stdio', '--profile', options.profile, '--data-dir', directory,
  ], { stdio: ['pipe', 'pipe', 'inherit'] });
  const closed = once(child, 'close');
  // Observa los errores del proceso incluso si llegan entre dos peticiones.
  closed.catch(() => {});
  const replies = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  return {
    async exchange(request) {
      child.stdin.write(`${JSON.stringify(request)}\n`);
      if (!Object.hasOwn(request, 'id')) return;
      const timeout = new AbortController();
      try {
        const line = await Promise.race([
          replies.next(),
          closed.then(([code]) => { throw new Error(`stdio terminó con ${code}`); }),
          delay(60_000, undefined, { signal: timeout.signal }).then(() => {
            throw new Error(`Tiempo agotado en ${request.method}`);
          }),
        ]);
        assert(!line.done, `Sin respuesta para ${request.method}`);
        return JSON.parse(line.value);
      } finally {
        timeout.abort();
      }
    },
    async close() {
      child.stdin.end();
      try {
        const [code] = await closed;
        assert.equal(code, 0);
      } finally {
        if (!provided) await rm(directory, { force: true, recursive: true });
      }
    },
  };
}

async function http() {
  assert(options['token-file'], 'Usa --token-file con --url');
  const token = (await readFile(options['token-file'], 'utf8')).trim();
  const url = new URL(options.url);
  assert(['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname), 'Usa un servidor loopback');
  const accept = 'application/json, text/event-stream';
  const headers = { 'content-type': 'application/json', accept };
  const post = (request, extra) => fetch(url, {
    method: 'POST', headers: { ...headers, ...extra }, body: JSON.stringify(request),
    signal: AbortSignal.timeout(60_000),
  });
  const probe = { jsonrpc: '2.0', id: 0, method: 'tools/list' };
  const auth = { authorization: `Bearer ${token}` };
  for (const [extra, status] of [
    [{}, 401], [{ authorization: 'Bearer bad' }, 401],
    [{ ...auth, origin: 'https://example.invalid' }, 403],
  ]) {
    const response = await post(probe, extra);
    assert.equal(response.status, status, await response.text());
  }
  return {
    async exchange(request) {
      const extra = { ...auth, 'mcp-protocol-version': protocol, 'mcp-method': request.method };
      if (request.params?.name && ['tools/call', 'prompts/get'].includes(request.method)) {
        extra['mcp-name'] = request.params.name;
      } else if (request.method === 'resources/read') {
        extra['mcp-name'] = request.params.uri;
      }
      const reply = await post(request, extra);
      const body = await reply.text();
      assert(reply.ok, `HTTP ${reply.status} ${request.method}: ${body}`);
      assert.equal(reply.headers.get('mcp-session-id'), null);
      if (!Object.hasOwn(request, 'id')) return;
      const payload = reply.headers.get('content-type')?.startsWith('text/event-stream')
        ? body.split('\n').find((line) => line.startsWith('data: '))?.slice(6)
        : body;
      return JSON.parse(payload);
    },
    async close() {},
  };
}

const transport = await (options.url ? http() : stdio());
let requestId = 0;
async function rpc(method, params = {}) {
  const id = ++requestId;
  const response = await transport.exchange({
    jsonrpc: '2.0', id, method, params: options.legacy ? params : { ...params, _meta: metadata },
  });
  assert.equal(response.id, id);
  assert(!response.error, `${method}: ${JSON.stringify(response.error)}`);
  return response.result;
}

async function tool(name, args = {}, expectError = false) {
  const result = await rpc('tools/call', { name, arguments: args });
  assert.equal(result.isError, expectError, `${name}: ${JSON.stringify(result.structuredContent)}`);
  assert(result.structuredContent && result.content[0]?.type === 'text');
  return result;
}

const call = async (...args) => (await tool(...args)).structuredContent;
const listScenes = async (project_id) => {
  const result = await call('list_scenes', { project_id });
  return result.scenes ?? result;
};
async function resource(path) {
  const uri = `ferimenty://${path}`;
  const { contents } = await rpc('resources/read', { uri });
  assert.equal(contents[0]?.uri, uri);
  return contents[0];
}

async function wait(job_id, timeoutMs = 45_000, pollMs = 50) {
  const deadline = performance.now() + timeoutMs;
  let lastProgress;
  while (performance.now() < deadline) {
    const job = await call('get_job', { job_id });
    if (options['ollama-tools']) {
      const progress = JSON.stringify({ kind: 'mcp_pipeline_progress', job_id,
        status: job.status, progress: job.progress });
      if (progress !== lastProgress) console.error(progress);
      lastProgress = progress;
    }
    if (job.status === 'succeeded') return job.result;
    assert(['queued', 'running'].includes(job.status), JSON.stringify(job));
    await delay(pollMs);
  }
  if (options['ollama-tools']) await call('cancel_job', { job_id });
  throw new Error(`Tiempo agotado en trabajo ${job_id}`);
}

const common = {
  title: 'Historia de prueba E2E',
  topic: 'Una exploradora encuentra una brújula que señala recuerdos perdidos.',
  target_seconds: 60,
  aspect: '9:16',
  decisions: 'delegated_by_user',
};
const sentences = [
  'Una exploradora encontró una brújula bajo el puente.',
  'La aguja apuntaba lejos del norte cada noche.',
  'Cerca del puerto señalaba la casa de su abuela.',
  'La puerta guardaba una marca tallada en madera.',
  'Al tocar la marca escuchó la risa de su abuela.',
  'Siguió la aguja por un sendero de piedras.',
  'El sendero terminaba junto a una plaza vacía.',
  'Allí recordó una canción que cantaba de niña.',
  'En el siguiente cruce la aguja empezó a temblar.',
  'Sobre la arena encontró una pequeña caja azul.',
  'La caja contenía unas fotografías sin una fecha.',
  'En una imagen reconoció el rostro de su hermano.',
  'La imagen le recordó un viaje antiguo en tren.',
  'Quiso guardar aquel recuerdo y se sentó a escribir.',
  'La aguja volvió a apuntar hacia la vieja estación.',
  'Encontró allí un banco con sus iniciales grabadas.',
  'Recordó entonces por qué había elegido ser exploradora.',
  'Luego devolvió la brújula al lugar donde la encontró.',
  'Otra persona pudo encontrarla al salir el sol.',
  'La exploradora regresó con los recuerdos que había perdido.',
];

async function manual() {
  const args = { ...common, client_request_id: `mcp-smoke-${Date.now()}` };
  const { project_id, state_version, next_steps } = await call('create_project', args);
  assert(next_steps.length);
  assert.equal((await call('create_project', args)).project_id, project_id);
  const phase = (i) => i === 0 ? 'gancho' : i === sentences.length - 1 ? 'cierre' : 'concepto';
  const paragraphs = sentences.map((text, i) => ({ text, emotion: 'neutral', phase: phase(i) }));
  const written = await call('write_script', { project_id, paragraphs, expected_version: state_version });
  assert(written.ok && written.report.words > 100);
  await call('review_script', {
    project_id,
    criteria: { gancho: 2, protagonista: 2, conflicto_apuestas: 1, arco: 2, cierre: 2, desarrollo: 1, ritmo_claridad: 2 },
    weaknesses: ['La brújula aparece sin explicar su origen.', 'El regreso de la exploradora podría mostrar más detalle.'],
  });
  const approved = await call('approve_script', { project_id, script_version: written.script_version });
  assert.equal(approved.state, 'GUION_APROBADO');
  const beats = sentences.map((narration, i) => ({
    narration, concept: 'La brújula y los recuerdos', type: 'title', emotion: 'neutral', phase: phase(i),
  }));
  assert((await call('define_beats', { project_id, beats })).ok);
  const scenes = await listScenes(project_id);
  assert.equal(scenes.length, sentences.length);
  const example = JSON.parse((await resource('examples/scene/title')).text);
  for (const [i, { scene_id, beat_id }] of scenes.entries()) {
    const spec = { ...example, scene_id, beat_id, phase: phase(i),
      title: { text: 'LA BRÚJULA DE LOS RECUERDOS', accent_word: 'BRÚJULA' } };
    if (i === 0) {
      const bad = await call('submit_scene_spec', {
        project_id, scene_id, level: 'full', spec: { ...spec, template: 'inexistente' },
      }, true);
      assert.equal(bad.validation.stage, 'schema');
      assert(bad.validation.errors.some((e) => e.path === '/template'
        && typeof e.code === 'string' && typeof e.hint === 'string' && Object.hasOwn(e, 'fix')));
    }
    const corrected = await call('submit_scene_spec', { project_id, scene_id, level: 'full', spec });
    assert(corrected.ok && corrected.png_resource);
  }
  const preview = await tool('get_scene_preview', { project_id, scene_id: 's01', max_px: 512 });
  assert(preview.content.some((item) => item.type === 'image' && item.mimeType === 'image/png'));
  assert.equal(Math.max(preview.structuredContent.width, preview.structuredContent.height), 512);
  await wait((await call('generate_voice', { project_id })).job_id);
  assert.equal((await call('get_project_status', { project_id })).estado, 'IMAGENES_LISTAS');
  const masterJob = await call('assemble_video', { project_id, formats: [{ aspect: common.aspect }] });
  assert.equal(masterJob.output_kind, 'master');
  await wait(masterJob.job_id);
  assert.equal((await call('get_project_status', { project_id })).estado, 'ENSAMBLADO');
  const exported = await call('export_project', { project_id, include: 'all' });
  assert((await stat(join(exported.path, 'video_v1.mp4'))).size > 0);
  const derived = await wait((await call('assemble_video', {
    project_id, subtitles: 'none', formats: [
      { aspect: '1:1', resolution: { width: 320, height: 320 } },
      { aspect: '4:5' },
    ],
  })).job_id);
  assert.equal(derived.incluir_subtitulos, false);
  assert.deepEqual(derived.exportaciones.map((file) => file.aspecto), ['1:1', '4:5']);
  assert.equal((await call('get_project_status', { project_id })).estado, 'ENSAMBLADO');
  const master = JSON.parse((await resource(`projects/${project_id}/video`)).text);
  assert(master.path.endsWith('/video_v1.mp4'));

  return project_id;
}


// Contrato para clientes externos sin generar guion, voz ni video.
async function cinematic(tools) {
 const opts=await call('get_video_options',{idea:'Cuento de 90 segundos en 16:9'});
 assert.equal(opts.proposal.target_seconds,90);
 assert.equal(opts.proposal.aspect,'16:9');
 assert(tools.find(t=>t.name==='get_scene_preview').inputSchema.properties.actors);
 for(const visual_tier of ['standard','cinematic']){
  const {project_id,settings}=await call('create_project',{...common,ai_mode:'detallado',visual_tier,render_engine:'animated_html'});
  assert.equal(settings.render_engine,'animated_html');
  assert.equal(typeof settings.brand_watermark,'boolean');
  assert.equal(settings.editorial_titles,'scene_dependent');
  assert.equal(settings.visual_tier,visual_tier);
  const args={project_id,scene_id:'s01',dry_run:true,svg:'<svg viewBox="0 0 900 1600"><g id="arm">'+ '<circle r="10" fill="#ffffff"/>'.repeat(35)+'</g></svg>'};
  const assisted_background={place:'bosque',contacts:[{x:50,y:80,width:18}]};
  await call('submit_scene_art',{...args,assisted_background});
  await call('submit_scene_art',{...args,assisted_background:{...assisted_background,place:'bajo-agua'}},true);
  const out=await call('submit_scene_art',args);
  assert.equal(out.limits.tracks, visual_tier==='standard'?40:120);
  assert.equal(out.usage.expanded_nodes,36);

  const png='<image width="200" height="200" href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAEElEQVR4AQEFAPr/AP8AAIAEgQGAGS+FsAAAAABJRU5ErkJggg=="/>';
  const r=await call('submit_scene_art',{...args,svg:args.svg.replace('</g>',png+'</g>')},visual_tier==='standard');
  if(visual_tier==='cinematic')assert.equal(r.usage.png_layers,1);
  const audit=await call('list_scenes',{project_id,audit:true});
  assert.equal(audit.visual_review_complete,false);
  assert.deepEqual(audit.scenes,[]);
  const rig={arms:[{upper:'upper',lower:'lower',hand:'hand',goal:'goal',goal_xy:[0,0],shoulder:[85,290],lengths:[95,80],bend:1}]};
  const motion={tracks:[{target:'goal',ease:'linear',keys:[{t:0},{t:0.5,x:50,y:15},{t:1,x:240}]}],rig};
  const svg=args.svg.replace('</svg>','<g id="body">'+['upper','lower','hand','goal'].map(id=>'<g id="'+id+'"><circle r="10" fill="#ffffff"/></g>').join('')+'</g></svg>');
  await call('submit_scene_art',{...args,svg,motion});
  rig.arms[0].goal='hand';
  await call('submit_scene_art',{...args,svg,motion},true);
  const conflict=await call('get_scene_preview',{project_id,scene_id:'s01',revision:1,times:[0,1]},true);
  assert(JSON.stringify(conflict).includes('preview_conflict'));
 }
}

// Solo para el simulador local. Prueba la biblioteca sin invocar modelos.
async function materials() {
  const { project_id } = await call('create_project', {
    ...common, ai_mode: 'optimizado', visual_tier: 'cinematic', render_engine: 'animated_html',
  });
  await wait((await call('run_all', { project_id, force_approve: true })).job_id);
  await call('submit_story_memory', {
    project_id, research: { real_subject: false },
    protagonist: { name: 'Ana', appearance: 'Pelo negro corto y abrigo rojo' },
  });
  for (const kind of ['brushed_bronze', 'grain']) {
    const args = { project_id, kind, asset_id: kind, seed: 7 };
    const sample = await tool('generate_art_asset', { ...args, preview_only: true });
    assert.equal(sample.structuredContent.saved, false);
    assert(sample.content.some(c => c.type === 'image' && c.mimeType === 'image/png'));
    const { asset, href, saved } = await call('generate_art_asset', args);
    assert.equal(saved, true);
    assert.equal(asset.sha256, sample.structuredContent.asset.sha256);
    assert.equal(href, '#' + kind);
    assert.equal(asset.sha256.length, 64);
    const duplicate = await call('generate_art_asset', args, true);
    assert(JSON.stringify(duplicate).includes('asset_exists'));
    const replaced = await call('generate_art_asset', { ...args, replace: true });
    assert.equal(replaced.asset.sha256, asset.sha256);
  }
  const next = await call('create_project', {
    ...common, ai_mode: 'optimizado', visual_tier: 'cinematic', render_engine: 'animated_html',
    cast_from_project: project_id,
  });
  const sequel = { project_id: next.project_id };
  await wait((await call('run_all', { ...sequel, force_approve: true })).job_id);
  await call('submit_story_memory', {
    ...sequel, research: { real_subject: false },
    protagonist: { name: 'Ana', appearance: 'Pelo negro corto y abrigo rojo' },
  });
  const tasks = await call('get_illustration_tasks', sequel);
  assert(tasks.visual_cast.some(person => person.name === 'Ana' && person.look.garment === 'coat'));
  assert.deepEqual(tasks.cast_assets, ['brushed_bronze', 'grain']);
  const copied = await call('define_art_assets', { ...sequel, from_cast: ['grain'] });
  assert.deepEqual(copied.asset_ids, ['grain']);
  assert.deepEqual((await call('list_art_assets', sequel)).asset_ids, ['grain']);
}

// Una IA externa ilustra el proyecto por MCP: pide las tareas (modo optimizado, con estilo propio), prueba un dibujo
// malo, entrega uno bueno por escena, comprueba que se vea y deja marcadas las escenas que la persona elige.
async function externalIllustration() {
  const { project_id } = await call('create_project', {
    ...common, decisions: 'delegated_by_user', ai_mode: 'optimizado', voice_mode: 'narrador',
    style_description: 'acuarela suave, trazos finos', client_request_id: `mcp-ext-${Date.now()}`,
  });
  const settings = JSON.parse((await resource(`projects/${project_id}`)).text).settings;
  assert.equal(settings.ia.mode, 'optimizado');
  assert.equal(settings.modo_voz, 'narrador');
  assert(settings.ia.style.description.includes('acuarela'));
  await wait((await call('run_all', { project_id, force_approve: true })).job_id, 240_000);
  const tasks = await call('get_illustration_tasks', { project_id });
  assert.equal(tasks.mode, 'optimizado');
  assert(tasks.background_guide.places.includes('bosque'));
  assert(tasks.interaction_guide.spec.includes('handoff'));
  assert(tasks.interaction_guide.motion.includes('animated_html'));
  assert(tasks.interaction_guide.perspective.includes('turn-away'));
  assert(tasks.interaction_guide.environment.includes('pick-up'));
  assert.equal(tasks.style.description, 'acuarela suave, trazos finos');
  assert(tasks.tasks.length >= 3 && tasks.tasks.every((t) => t.ready && t.narration && t.scene_id));
  assert(tasks.rules.allowed_elements.includes('path') && !tasks.rules.allowed_elements.includes('script'));
  assert(tasks.rules.palette.length > 0 && tasks.rules.viewbox === '0 0 100 100');
  const [first] = tasks.tasks;
  const hostile = await call('submit_scene_illustration', { project_id, scene_id: first.scene_id, svg: '<g><script>alert(1)</script></g>' }, true);
  assert(hostile.errors.length > 0 && hostile.ok === false);
  const color = tasks.rules.palette[0];
  for (const [i, task] of tasks.tasks.entries()) {
    const svg = `<g><ellipse cx="50" cy="${50 + (i % 3)}" rx="30" ry="22" fill="var(--tok-${color})"/><circle cx="42" cy="46" r="4" fill="var(--tok-${color})"/></g>`;
    const delivered = await call('submit_scene_illustration', { project_id, scene_id: task.scene_id, svg });
    assert(delivered.ok && delivered.png_resource, JSON.stringify(delivered));
  }
  const preview = await tool('get_scene_preview', { project_id, scene_id: first.scene_id, max_px: 256 });
  assert(preview.content.some((item) => item.type === 'image' && item.mimeType === 'image/png'));
  const prompt = await call('get_scene_prompt', { project_id, scene_id: first.scene_id });
  assert(prompt.spec.fragment, 'la escena quedó con el dibujo de la IA externa');
  const marked = await call('mark_scenes', { project_id, scene_ids: ['s01', 's03'] });
  assert.deepEqual(marked.marks.map((m) => [m.beat_id, m.reason, m.auto]), [['b01', 'manual', false], ['b03', 'manual', false]]);
  const missing = await tool('get_style_reference', { project_id, reference_id: '0123456789abcdef0123456789abcdef' }, true);
  assert.equal(missing.structuredContent.errors[0].code, 'NOT_FOUND');
  const refused = await tool('mark_scenes', { project_id, scene_ids: ['s99'] }, true);
  assert.equal(refused.structuredContent.errors[0].code, 'NOT_FOUND');
  await wait((await call('assemble_video', { project_id })).job_id, 240_000);
  // Reensamblar tras editar deja el proyecto en EDITADO (ya hay un MP4 de antes); lo que cuenta es el video nuevo.
  assert(['ENSAMBLADO', 'EDITADO'].includes((await call('get_project_status', { project_id })).estado));
  const video = JSON.parse((await resource(`projects/${project_id}/video`)).text);
  assert(/video_v[2-9]\.mp4$/.test(video.path), `video nuevo con las ilustraciones: ${video.path}`);
  return project_id;
}


// Auditoría de «ingeniería inversa» por MCP: recorre TODO lo que un LLM conectado puede leer (herramientas, recursos,
// plantillas con datos reales, prompts y errores) y comprueba que no salgan los prompts de sistema internos, ni
// secretos, ni rutas del código. Falla si encuentra algo.
async function leakAudit() {
  const seen = [];
  const add = (source, value) => seen.push([source, typeof value === 'string' ? value : JSON.stringify(value)]);
  const { tools } = await rpc('tools/list');
  add('tools/list', tools);
  const { resources } = await rpc('resources/list');
  for (const { uri } of resources) add(uri, (await rpc('resources/read', { uri })).contents.map((c) => c.text ?? '').join('\n'));
  const { resourceTemplates } = await rpc('resources/templates/list');
  const { prompts } = await rpc('prompts/list');
  for (const { name, arguments: argList = [] } of prompts) {
    const args = Object.fromEntries(argList.filter((a) => a.required).map((a) => [a.name, a.name === 'scene_id' ? 's01' : 'x']));
    const got = await rpc('prompts/get', { name, arguments: args }).catch((error) => ({ error: String(error) }));
    add(`prompts/get ${name}`, got);
  }
  const { project_id } = await call('create_project', { ...common, decisions: 'delegated_by_user', client_request_id: `mcp-audit-${Date.now()}` });
  await wait((await call('run_all', { project_id, force_approve: true })).job_id, 240_000);
  for (const { uriTemplate } of resourceTemplates) {
    const uri = uriTemplate.replace('{project_id}', project_id).replace('{scene_id}', 's01');
    if (uri.endsWith('/png') || uri.endsWith('/png/2') || uri.endsWith('after-png')) continue;
    const read = await rpc('resources/read', { uri }).catch((error) => ({ contents: [{ text: String(error) }] }));
    add(uri, read.contents.map((c) => c.text ?? '').join('\n'));
  }
  for (const [name, args] of [
    ['get_scene_prompt', { project_id, scene_id: 's01' }], ['list_scenes', { project_id }], ['read_script', { project_id }],
    ['get_project_status', { project_id }], ['validate_scene', { project_id, scene_id: 's01', level: 'full' }],
    ['get_illustration_tasks', { project_id }], ['list_scene_templates', {}], ['list_voices', {}], ['get_voice_engine', {}],
    ['list_projects', {}], ['get_job', { job_id: '00000000-0000-4000-8000-000000000000' }],
  ]) {
    const r = await rpc('tools/call', { name, arguments: args });
    add(`tool ${name}`, [r.structuredContent, r.content.map((c) => c.text ?? '')]);
  }
  const scenePrompt = seen.find(([source]) => source === 'tool get_scene_prompt');
  assert(scenePrompt && !/"director_prompt"|"author_prompt"/.test(scenePrompt[1]), 'get_scene_prompt entrega prompts renderizados del LLM interno');
  // Errores: lo que devuelven no debe revelar rutas del código ni del equipo más allá de lo necesario.
  for (const [name, args] of [
    ['get_scene_prompt', { project_id, scene_id: 's99' }], ['read_script', { project_id: '../../etc/passwd' }],
    ['submit_scene_spec', { project_id, scene_id: 's01', spec: { x: 1 }, level: 'full' }],
    ['submit_scene_illustration', { project_id, scene_id: 's01', svg: '<g><script>x</script></g>' }],
    ['edit_scene_prompt', { project_id, scene_id: 's99', direction: {} }],
  ]) {
    const r = await rpc('tools/call', { name, arguments: args }).catch((error) => ({ structuredContent: String(error), content: [] }));
    add(`error ${name}`, [r.structuredContent, r.content?.map((c) => c.text ?? '')]);
  }
  // Frases de los prompts de sistema internos: ventanas de 7 palabras que no pueden aparecer en nada de lo anterior.
  const norm = (text) => text.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9ñ]+/g, ' ').trim().split(' ').filter(Boolean);
  const WINDOW = 7;
  // Solo cuenta la prosa: una ventana de listas de valores o de JSON («title solo duo prop…») no es una instrucción.
  const FUNCTION_WORDS = new Set(['de', 'la', 'el', 'que', 'y', 'en', 'un', 'una', 'para', 'con', 'se', 'por', 'no', 'los', 'las', 'del', 'al', 'es', 'si', 'lo', 'su', 'como', 'mas', 'a', 'o']);
  const isProse = (window) => window.filter((word) => FUNCTION_WORDS.has(word)).length >= 3;
  const forbidden = new Map();
  const dir = 'crates/ferimenty-playbook/assets/prompts';
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.endsWith('.md')) continue;
    const words = norm(await readFile(join(dir, entry.name), 'utf8'));
    for (let i = 0; i + WINDOW <= words.length; i += 1) { const w = words.slice(i, i + WINDOW); if (isProse(w)) forbidden.set(w.join(' '), entry.name); }
  }
  const copied = (text) => {
    const words = norm(text);
    for (let i = 0; i + WINDOW <= words.length; i += 1) {
      const file = forbidden.get(words.slice(i, i + WINDOW).join(' '));
      if (file) return `copia de ${file}: «${words.slice(i, i + WINDOW + 3).join(' ')}»`;
    }
    return null;
  };
  // Control negativo: si se pegara una frase real de un prompt interno, el detector TIENE que saltar.
  const [sample] = forbidden.keys();
  assert(sample && copied(`texto cualquiera ${sample} más texto`), 'el detector no reconoce una frase real de un prompt interno');
  assert(!copied('una frase cualquiera que no sale de ningún prompt interno de la aplicación'), 'el detector da falsos positivos');
  const findings = [];
  for (const [source, text] of seen) {
    const leak = copied(text);
    if (leak) findings.push(`${source}: ${leak}`);
    for (const [label, pattern] of [
      ['clave o secreto', /(sk-[A-Za-z0-9]{16,}|whsec_[A-Za-z0-9]+|BEGIN [A-Z ]*PRIVATE KEY|api[_-]?key["':= ]+[A-Za-z0-9]{12,})/],
      ['variable de entorno interna', /FERIMENTY_[A-Z_]{4,}/],
      ['ruta del código', /(crates\/ferimenty|\.rs:\d+|src\/stages|\/assets\/prompts)/],
      ['traza', /(stack backtrace|panicked at|RUST_BACKTRACE)/],
    ]) {
      const m = text.match(pattern);
      if (m) findings.push(`${source}: ${label}: ${m[0].slice(0, 80)}`);
    }
  }
  console.log(JSON.stringify({ revisados: seen.length, ventanas_de_prompts: forbidden.size, hallazgos: findings }, null, 1));
  return findings;
}

async function comparison() {
  const scene_authoring = options['scene-authoring'];
  assert(['single', 'two_stage'].includes(scene_authoring));
  const { project_id } = await call('create_project', { ...common, scene_authoring, effort: 'medium' });
  const settings = JSON.parse((await resource(`projects/${project_id}`)).text).settings;
  assert.equal(settings.esfuerzo, 'medium');
  assert.equal(settings.modo_guion, 'thinking');
  const job = await wait((await call('run_all', { project_id, force_approve: true })).job_id);
  // Contrato v8: la memoria enriquecida se relee con read_script y se vuelve a extraer sin tocar el texto.
  const first = await call('read_script', { project_id });
  assert.equal(first.memory.memory_schema, 2);
  assert.equal(first.memory_stale, false);
  assert(first.memory.protagonist.name);
  await wait((await call('run_stage', { project_id, stage: 'script', memory_only: true })).job_id);
  const again = await call('read_script', { project_id });
  assert.equal(again.memory.memory_schema, 2);
  assert.deepEqual(again.paragraphs, first.paragraphs);
  return completedProject(project_id, job);
}

// Contrato v7: el brief (contexto + dirección vigente) se lee como recurso de solo lectura.
async function checkBrief(project_id, scene_id) {
  const { resourceTemplates } = await rpc('resources/templates/list');
  assert(resourceTemplates.some(({ uriTemplate }) => uriTemplate.endsWith('/scenes/{scene_id}/brief')));
  const view = JSON.parse((await resource(`projects/${project_id}/scenes/${scene_id}/brief`)).text);
  assert.equal(view.scene_authoring, options['scene-authoring']);
  assert.equal(view.brief.beat.id, 'b01');
  assert.equal(view.brief.hash.length, 64);
  assert(view.brief.cast.every((member) => member.symbol_id));
  if (view.scene_authoring === 'two_stage') {
    assert(view.direction.title && view.direction.brief_hash === view.brief.hash);
    assert.equal(view.direction_stale, false);
  }
  const missing = await rpc('resources/read', { uri: `ferimenty://projects/${project_id}/scenes/s99/brief` })
    .then(() => null, (error) => error);
  assert(missing, 'un beat inexistente debe fallar');
}

async function completedProject(project_id, job) {
  const status = await call('get_project_status', { project_id });
  const script = await call('read_script', { project_id });
  const scenes = await listScenes(project_id);
  const video = JSON.parse((await resource(`projects/${project_id}/video`)).text);
  assert.equal(status.estado, 'ENSAMBLADO');
  assert(scenes.length && scenes.every((scene) => scene.png_hash && !scene.stale));
  if (options['scene-authoring'] && !options['ollama-tools']) await checkBrief(project_id, scenes[0].scene_id);
  const bytes = (await stat(video.path)).size;
  assert(bytes > 0);
  return {
    project_id,
    state: status.estado,
    beat_count: scenes.length,
    script: script.paragraphs.map(({ text }) => text).join('\n\n'),
    video: job.video,
    video_bytes: bytes,
    duration_s: job.duration_s,
  };
}

async function ollamaPipeline(tools) {
  assert(options.prompt?.trim(), 'Usa --prompt para la prueba de Ollama');
  assert(options['data-dir'] || options.url, 'Indica --data-dir para conservar los medios del smoke');
  const ollama = new URL(options['ollama-url']);
  assert(['http:', 'https:'].includes(ollama.protocol)
    && ['127.0.0.1', 'localhost', '[::1]'].includes(ollama.hostname), 'Ollama debe escuchar en loopback');
  const model = 'qwen3:4b-instruct-2507-q4_K_M';
  const seconds = Number(options.seconds);
  const nodes = Number(options.nodes);
  assert(Number.isInteger(seconds) && seconds >= 5 && seconds <= 600, 'Duración fuera de 5–600 s');
  assert(Number.isInteger(nodes) && nodes >= 3 && nodes <= 60, 'Nodos fuera de 3–60');

  async function ollamaJson(path, payload) {
    const response = await fetch(new URL(path, ollama), {
      ...(payload ? {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(payload),
      } : {}),
      redirect: 'error',
      signal: AbortSignal.timeout(payload ? 120_000 : 5_000),
    });
    assert(response.ok, 'Ollama ' + path + ' devolvió HTTP ' + response.status);
    return response.json();
  }

  async function requestTool(name, expected) {
    const tool = tools.find((item) => item.name === name);
    assert(tool, 'Herramienta MCP ausente: ' + name);
    const reply = await ollamaJson('/api/chat', {
      model,
      messages: [{
        role: 'user',
        content: 'Llama una sola vez a la función ' + name
          + ' con exactamente estos argumentos JSON: ' + JSON.stringify(expected),
      }],
      tools: [{ type: 'function', function: {
        name,
        description: tool.description,
        parameters: tool.inputSchema,
      } }],
      stream: false,
      think: false,
      keep_alive: 0,
      options: { temperature: 0, num_predict: 768 },
    });
    const calls = reply.message?.tool_calls;
    assert.equal(calls?.length, 1, 'Ollama no emitió una única tool_call para ' + name);
    const chosen = calls[0].function;
    assert.equal(chosen.name, name);
    const args = typeof chosen.arguments === 'string' ? JSON.parse(chosen.arguments) : chosen.arguments;
    assert.deepEqual(args, expected, 'Ollama cambió los argumentos de ' + name);
    console.error(JSON.stringify({ kind: 'ollama_tool_call', model, name, arguments: args }));
    return args;
  }

  async function waitForUnload() {
    const timeout = performance.now() + 20_000;
    while (performance.now() < timeout) {
      const { models } = await ollamaJson('/api/ps');
      assert(Array.isArray(models), 'Respuesta inválida de /api/ps');
      if (!models.some((loaded) => loaded.name === model || loaded.model === model)) return;
      await delay(250);
    }
    throw new Error('Ollama sigue teniendo cargado el modelo cliente; el pipeline no se inicia');
  }

  const create = await requestTool('create_project', {
    title: 'Historia N10 por MCP',
    topic: options.prompt,
    target_seconds: seconds,
    decisions: 'delegated_by_user',
    target_beats: nodes,
    aspect: '9:16',
  });
  const { project_id, state } = await call('create_project', create);
  assert.equal(state, 'BORRADOR');
  const run = await requestTool('run_all', { project_id, force_approve: options['force-approve'] });
  await waitForUnload();
  const { job_id } = await call('run_all', run);
  console.error(JSON.stringify({ kind: 'mcp_pipeline_started', project_id, job_id, client_model_unloaded: true }));
  const job = await wait(job_id, 60 * 60 * 1000, 1000);
  return { ollama_client_model: model, job_id, ...await completedProject(project_id, job) };
}

// Contrato v9: editar el prompt, la narración y la voz de UNA escena, rehacerla y volver atrás.
async function sceneEdits(project_id) {
  const before = await listScenes(project_id);
  const scene_id = 's03';
  const prompt = await call('get_scene_prompt', { project_id, scene_id });
  assert(prompt.brief_resource && prompt.png_sha256 && prompt.revisions.length === 0);
  assert(!('director_prompt' in prompt) && !('author_prompt' in prompt), 'el MCP no entrega los prompts renderizados del LLM interno');
  const direction = { action: 'Se ve el giro', focal_point: 'La figura principal', composition: 'Centrada',
    title: 'Título editado por MCP', user_note: 'Que mire a la derecha' };
  const dry = await call('edit_scene_prompt', { project_id, scene_id, direction, dry_run: true });
  assert(dry.direction.title === 'TÍTULO EDITADO POR MCP' && !('author_prompt' in dry), 'el dry_run no entrega el prompt del autor');
  await wait((await call('edit_scene_prompt', { project_id, scene_id, direction })).job_id);
  const after = await listScenes(project_id);
  for (const [i, scene] of after.entries()) {
    const same = scene.png_hash === before[i].png_hash && scene.spec_hash === before[i].spec_hash;
    assert.equal(same, scene.scene_id !== scene_id, `${scene.scene_id}: solo ${scene_id} debía cambiar`);
  }
  const edited = await call('get_scene_prompt', { project_id, scene_id });
  assert.equal(edited.revisions.length, 1);
  assert.equal(edited.direction.user_note, 'Que mire a la derecha');
  const old = await tool('get_scene_preview', { project_id, scene_id, max_px: 64, revision: edited.revisions[0].revision });
  assert(old.content.some((item) => item.type === 'image'));
  const narration = await call('edit_scene_narration', {
    project_id, scene_id, text: 'La brújula giró despacio y mostró un camino nuevo.', regenerate_voice: false });
  assert(narration.stale.includes('audio') && narration.job_id === null && narration.reassemble_needed);
  const voices = await call('list_voices');
  const voice_id = (voices.voices ?? voices).at(-1).voice_id;
  await wait((await call('set_scene_voice', { project_id, scene_id, voice_id })).job_id);
  const redo = await call('redo_scene', { project_id, scene_id, voice: false });
  await wait(redo.job_id);
  assert.equal((await call('get_scene_prompt', { project_id, scene_id })).revisions.length, 2);
  const reverted = await call('revert_scene_image', { project_id, scene_id, revision: 1 });
  assert.equal(reverted.status, 'done');
  const refused = await tool('revert_scene_image', { project_id, scene_id, revision: 99 }, true);
  assert.equal(refused.structuredContent.errors[0].code, 'NOT_FOUND');
  const reassembled = await wait((await call('assemble_video', { project_id })).job_id);
  const { clips_total, clips_reused } = reassembled.report;
  assert(clips_reused >= clips_total - 3 && clips_reused > 0, `reutiliza clips: ${clips_reused}/${clips_total}`);
}

async function remaining(project_id) {
  const voices = await call('list_voices');
  assert((voices.voices ?? voices).length > 0);
  const templates = await call('list_scene_templates', {});
  assert(templates.templates.length >= 10);
  const schemaLevel = await call('validate_scene', { project_id, scene_id: 's01', level: 'schema' });
  assert.equal(schemaLevel.ok, true);
  const captured = await call('capture_scene_png', { project_id, scene_id: 's01' });
  assert(captured.ok && captured.sha256);
  const regen = await call('regenerate_scene', { project_id, scene_id: 's02', mode: 'template' });
  await wait(regen.job_id);
  await sceneEdits(project_id);
  const stage = await call('run_stage', { project_id, stage: 'assemble' });
  assert(stage.job_id);
  await wait(stage.job_id);
  const cancel = await call('cancel_job', { job_id: stage.job_id });
  assert.equal(typeof cancel.ok, 'boolean');
  const reopened = await call('reopen_from', { project_id, stage: 'scenes' });
  assert(Array.isArray(reopened.invalidated));
  const refused = await tool('delete_project', { project_id, confirm: false }, true);
  assert.equal(refused.structuredContent.errors[0].code, 'schema');
  assert((await call('delete_project', { project_id, confirm: true })).ok);
  const gone = await tool('get_project_status', { project_id }, true);
  assert.equal(gone.structuredContent.errors[0].code, 'NOT_FOUND');
}

try {
  if (options.legacy) {
    const initialized = await rpc('initialize', { protocolVersion: protocol, clientInfo: info, capabilities: {} });
    assert.equal(initialized.protocolVersion, protocol);
    await transport.exchange({ jsonrpc: '2.0', method: 'notifications/initialized' });
  } else {
    const discovered = await rpc('server/discover');
    assert(discovered.supportedVersions.includes(protocol));
  }
  const { tools } = await rpc('tools/list');
  assert.deepEqual(tools.map(({ name }) => name), expectedTools);
  for (const { inputSchema, annotations } of tools) {
    assert.equal(inputSchema.$schema, 'https://json-schema.org/draft/2020-12/schema');
    assert.equal(inputSchema.additionalProperties, false);
    for (const hint of ['readOnlyHint', 'destructiveHint', 'idempotentHint']) {
      assert.equal(typeof annotations[hint], 'boolean');
    }
  }
  const schemaError = await call('list_projects', { extra: true }, true);
  assert.equal(schemaError.errors[0].code, 'schema');
  const { prompts } = await rpc('prompts/list');
  assert.equal(prompts.length, 8);
  const mentor = await rpc('prompts/get', { name: 'small_model_mode' });
  assert(mentor.messages.some(({ content }) => content.type === 'resource'));
  const { resources } = await rpc('resources/list');
  assert(resources.some(({ uri }) => uri === 'ferimenty://schemas/scene'));
  if (options['audit-leaks']) {
    const findings = await leakAudit();
    await transport.close();
    process.exit(findings.length ? 1 : 0);
  }
  if (options['check-scenes']) {
    assert(!options.url && !options['data-dir'] && options.profile === 'fake', 'Usa el simulador temporal');
    const archive = JSON.parse(await readFile(options['check-scenes'], 'utf8'));
    const { project_id } = await call('create_project', {
      ...common, aspect: '16:9', ai_mode: 'detallado', visual_tier: 'cinematic', render_engine: 'animated_html',
    });
    let prev = 0;
    const results = [];
    for (const scene of archive.scenes) {
      const { scene_id, svg, defs, motion, start, end } = scene;
      assert.equal(start, prev);
      assert(end > start);
      prev = end;
      const result = await tool('submit_scene_art', {
        project_id, scene_id, dry_run: true, motion,
        svg: svg.replace(/<svg[^>]*>/, match => match + defs),
      });
      results.push({ scene_id, ...result.structuredContent.usage });
    }
    assert(results.length > 0);
    const audit = await call('list_scenes', { project_id, audit: true });
    assert.deepEqual(audit.scenes, []);
    console.log(JSON.stringify({ count: results.length, frames: prev, results }));
    await transport.close();
    process.exit(0);
  }
  if (options['reopen-copy']) {
    assert(!options.url && options['data-dir'] && options.profile === 'fake');
    const root = resolve(options['data-dir']);
    const copy = JSON.parse(await readFile(join(root, 'copy-manifest.json'), 'utf8'));
    const project_id = options['reopen-copy'];
    assert.equal(copy.project_id, project_id);
    const report = await call('list_scenes', { project_id, audit: true });
    assert.equal(report.project_revision, copy.revision);
    assert.equal(report.scenes.length, copy.scenes);
    const out = await call('export_project', { project_id, include: 'all' });
    const saved = JSON.parse(await readFile(join(out.path, 'manifest.json'), 'utf8'));
    assert.deepEqual(saved.scenes, report.scenes);
    const files = await readdir(out.path);
    assert(files.some(f => f.endsWith('.mp4')));
    assert(files.filter(f => f.endsWith('.png')).length >= copy.scenes);
    console.log(JSON.stringify({project_id, revision:copy.revision, scenes:copy.scenes, files:files.length}));
    await transport.close();
    process.exit(0);
  }
  if (options['cinematic-only']) {
    if (!options.url && options.profile === 'fake') await materials();
    await cinematic(tools);
    console.log(JSON.stringify({ protocol, tool_count: tools.length, cinematic: true }));
    await transport.close();
    process.exit(0);
  }
  if (options['external-only']) {
    const external_project_id = await externalIllustration();
    console.log(JSON.stringify({ protocol, tool_count: tools.length, external_project_id }));
    await transport.close();
    process.exit(0);
  }
  const manual_project_id = options['comparison-only'] || options['ollama-tools'] ? null : await manual();
  if (manual_project_id) await remaining(manual_project_id);
  const external_project_id = options['comparison-only'] || options['ollama-tools'] ? null : await externalIllustration();
  const output = options['ollama-tools'] ? await ollamaPipeline(tools) : await comparison();
  console.log(JSON.stringify({ protocol, tool_count: tools.length, manual_project_id, external_project_id, ...output }));
} finally {
  await transport.close();
}
