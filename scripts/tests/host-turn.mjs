#!/usr/bin/env node
// Concurrencia entre los procesos reales serve y mcp-stdio con Ollama simulado.
// Prueba local: el servidor propio usa certificado autofirmado en loopback.
process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as delay } from 'node:timers/promises';

const bin = resolve(process.argv[2] ?? 'target/debug/ferimenty');
const work = await mkdtemp(join(tmpdir(), 'ferimenty-turno-'));
const profile = join(work, 'profile.toml');
const lock = join(work, 'heavy.lock');
const subprocesses = [];
let calls = 0;
let resident = [];
let firstRequest;
const firstChat = new Promise((resolve) => { firstRequest = resolve; });
const draft = {
  text: 'Una brújula guarda los recuerdos de una viajera. Al seguir su aguja encuentra una foto que creía perdida y puede regresar a casa.',
  story_memory: {
    setting: { place: 'Camino del pueblo', era: 'Actual', backdrop: 'Sendero y casa' },
    cast: [{ name: 'Viajera', symbol_id: 'cuerpo', anchor: 'Sostiene la brújula', accessories: [] }],
    style: { preset: 'simple-eficaz', palette: ['blanco', 'marino'] },
  },
};
const mock = createServer((request, response) => {
  request.resume();
  if (request.url === '/api/ps') {
    response.setHeader('content-type', 'application/json');
    response.end(JSON.stringify({ models: resident.map((model) => ({ model })) }));
  } else if (request.url === '/api/generate') {
    response.end(JSON.stringify({ done: true }));
  } else if (request.url === '/api/chat') {
    calls += 1;
    if (calls === 1) {
      // Retiene el turno del HTTP en una generación pendiente.
      firstRequest();
      return;
    }
    const content = JSON.stringify(calls === 2 ? draft : { score: 9, comentarios: 'Claro.' });
    response.end(JSON.stringify({
      message: { content }, done: true, done_reason: 'stop', eval_count: 20,
    }) + '\n');
  } else {
    response.writeHead(404).end();
  }
});

function bounded(promise, operation) {
  let timer;
  const timeout = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`Tiempo agotado en ${operation}`)), 10_000);
  });
  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}

function launch(args) {
  const child = spawn(bin, args, { stdio: ['pipe', 'pipe', 'pipe'] });
  const exited = once(child, 'exit');
  exited.catch(() => {});
  subprocesses.push({ child, exited });
  return { child, exited };
}

try {
  mock.listen(0, '127.0.0.1');
  await once(mock, 'listening');
  const mockUrl = `http://127.0.0.1:${mock.address().port}`;
  const template = await readFile('deploy/profiles/fake.toml', 'utf8');
  const text = template
    .replace('[llm]\nadapter = "fake"', `[llm]\nadapter = "ollama"\nbase_url = "${mockUrl}"`)
    .replace('[resources]\n', `[resources]\nhost_lock = ${JSON.stringify(lock)}\n`);
  // Algunos perfiles mínimos dejan [resources] a los valores predeterminados.
  await writeFile(profile, text.includes('host_lock') ? text :
    `${text}\n[resources]\nheavy_slots = 1\nhost_lock = ${JSON.stringify(lock)}\n`);
  const http = launch(['serve', '--profile', profile, '--data-dir', join(work, 'http'),
    '--bind', '127.0.0.1:0']);
  const httpLines = createInterface({ input: http.child.stderr });
  const base = await bounded((async () => {
    for await (const line of httpLines) {
      const address = line.match(/^Ferimenty disponible en (https:\/\/\S+)$/);
      if (address) return address[1];
    }
    throw new Error('HTTP terminó sin anunciar su dirección');
  })(), 'arranque HTTP');
  const post = async (path, body) => {
    const response = await fetch(base + path, {
      method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body),
      signal: AbortSignal.timeout(5000),
    });
    assert(response.ok, await response.clone().text());
    return response.json();
  };
  const project = await post('/api/proyectos', {
    nombre: 'HTTP', prompt_inicial: 'Recuerdos de una viajera', duracion_objetivo_seg: 30,
  });
  await post(`/api/proyectos/${project.id}/correr-automatico`, { force_approve: true });
  await bounded(firstChat, 'primera generación HTTP');
  const activeLock = await stat(lock);
  if (process.platform !== 'win32') assert.equal(activeLock.mode & 0o077, 0);

  const mcp = launch(['mcp-stdio', '--profile', profile, '--data-dir', join(work, 'mcp')]);
  mcp.child.stderr.resume();
  const replies = createInterface({ input: mcp.child.stdout })[Symbol.asyncIterator]();
  let requestId = 0;
  async function tool(name, args) {
    const id = ++requestId;
    mcp.child.stdin.write(JSON.stringify({
      jsonrpc: '2.0', method: 'tools/call', id,
      params: {
        name, arguments: args, _meta: {
          'io.modelcontextprotocol/protocolVersion': '2026-07-28',
          'io.modelcontextprotocol/clientInfo': { name: 'host-turn', version: '1.0.0' },
          'io.modelcontextprotocol/clientCapabilities': {},
        },
      },
    }) + '\n');
    const line = await bounded(replies.next(), name);
    assert(!line.done);
    const reply = JSON.parse(line.value);
    assert.equal(reply.id, id);
    assert(!reply.error && !reply.result?.isError, JSON.stringify(reply));
    return reply.result.structuredContent;
  }
  const other = await tool('create_project', {
    title: 'MCP', topic: 'Recuerdos de una viajera', target_seconds: 30, aspect: '9:16', decisions: 'delegated_by_user',
  });
  async function scriptJob() {
    const job = await tool('run_stage', { project_id: other.project_id, stage: 'script' });
    for (let tries = 0; tries < 100; tries += 1) {
      const status = await tool('get_job', { job_id: job.job_id });
      if (!['queued', 'running'].includes(status.status)) return status;
      await delay(50);
    }
    throw new Error('El guion MCP no terminó');
  }
  const occupied = await scriptJob();
  assert.equal(occupied.status, 'failed');
  assert.equal(occupied.error.code, 'RESOURCE_BUSY');
  assert.match(occupied.error.message, /otro proceso/);
  assert.equal(calls, 1);

  http.child.kill('SIGKILL');
  await bounded(http.exited, 'caída HTTP');
  resident = ['modelo-ajeno:latest'];
  const unchecked = await scriptJob();
  assert.equal(unchecked.status, 'failed');
  assert.equal(unchecked.error.code, 'RESOURCE_BUSY');
  assert.match(unchecked.error.message, /residentes/);
  assert.equal(calls, 1);

  resident = [];
  const resumed = await scriptJob();
  assert.equal(resumed.status, 'succeeded', JSON.stringify(resumed));
  assert.equal(calls, 3);
  assert.equal((await stat(lock)).ino, activeLock.ino);
  console.log('HTTP y MCP stdio comparten el turno. Tras la caída se comprueba residencia y el guion reanuda.');
} finally {
  for (const { child, exited } of subprocesses) {
    if (child.exitCode === null && child.signalCode === null) child.kill();
    await bounded(exited, 'fin de subprocesso').catch(() => {});
  }
  mock.closeAllConnections();
  await new Promise((resolve) => mock.close(resolve));
  await rm(work, { recursive: true });
}
