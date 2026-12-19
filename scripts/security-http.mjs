#!/usr/bin/env node
// ENT-1 y ENT-3 de caja negra: levanta el binario real (perfil fake, sin Ollama ni medios) y le
// manda cargas hostiles por HTTP y por MCP stdio. Cada una debe llegar inerte (texto guardado tal
// cual y devuelto como JSON) o rechazada con SCHEMA_INVALID/422 y un mensaje accionable.
//   node scripts/security-http.mjs [--bin target/debug/ferimenty]
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import https from 'node:https';
import { readFileSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { parseArgs } from 'node:util';
import { fileURLToPath } from 'node:url';

const { values: options } = parseArgs({
  options: { bin: { type: 'string', default: 'target/debug/ferimenty' } },
});
const bin = resolve(options.bin);
const root = fileURLToPath(new URL('..', import.meta.url));
// Este contrato comprueba los límites predeterminados en ambos procesos de prueba.
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith('FERIMENTY_LIMIT_')));
const dir = await mkdtemp(join(tmpdir(), 'ferimenty-sec-'));
let failures = 0;
const check = (condition, message) => {
  console.log(`${condition ? '  ok' : '  FALLO'}: ${message}`);
  if (!condition) failures += 1;
};

const server = spawn(bin, ['serve', '--profile', 'fake', '--data-dir', join(dir, 'data'),
  '--bind', '127.0.0.1:0', '--front-dir', join(root, 'front')], { env, stdio: ['ignore', 'pipe', 'pipe'] });
let log = '';
const base = await new Promise((done, fail) => {
  const watch = (stream) => createInterface({ input: stream }).on('line', (line) => {
    log += `${line}\n`;
    const m = /^Ferimenty disponible en (\S+)/.exec(line);
    if (m) done(m[1]);
  });
  watch(server.stdout);
  watch(server.stderr);
  server.on('exit', (code) => fail(new Error(`el servidor terminó con ${code}\n${log}`)));
  setTimeout(() => fail(new Error(`el servidor no arrancó\n${log}`)), 30_000);
});
const origin = new URL(base);
const ca = readFileSync(join(dir, 'data', 'ferimenty-local.crt'));

/** Petición con la ruta tal cual (sin que `fetch` normalice `..` ni `%2f`). */
function raw(method, path, body, headers = {}) {
  return new Promise((done, fail) => {
    const payload = body === undefined ? undefined : (typeof body === 'string' ? body : JSON.stringify(body));
    const req = https.request({
      host: origin.hostname, port: origin.port, method, path, ca,
      headers: { host: origin.host, ...(payload ? { 'content-type': 'application/json',
        'content-length': Buffer.byteLength(payload) } : {}), ...headers },
    }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => {
        const text = Buffer.concat(chunks).toString('utf8');
        let json;
        try { json = JSON.parse(text); } catch { /* no es JSON */ }
        done({ status: res.statusCode, headers: res.headers, text, json });
      });
    });
    req.on('error', fail);
    if (payload) req.write(payload);
    req.end();
  });
}

const valid = { nombre: 'Seguridad', prompt_inicial: 'Una idea', duracion_objetivo_seg: 60 };
const rejected = (r, code, path, label) => {
  const errors = r.json?.details?.errors ?? [];
  check(r.status === 422 && r.json?.code === 'SCHEMA_INVALID'
    && errors.some((e) => e.code === code && e.path === path && e.hint)
    && /application\/problem\+json/.test(r.headers['content-type']),
  `${label}: 422 SCHEMA_INVALID ${code} en ${path} con pista (${r.status})`);
};

try {
  // ---- cargas que deben llegar inertes, tal cual, como datos JSON ----
  const inertes = [
    '<script>alert(1)</script>', '"><img src=x onerror=alert(1)>', '</svg><script>alert(1)</script>',
    "'; DROP TABLE projects;--", '../../etc/passwd', '%2e%2e%2f', '{\\an8\\fs500}',
    '$(touch /tmp/x)', '; rm -rf /', 'file:///etc/passwd', 'javascript:alert(1)',
  ];
  for (const carga of inertes) {
    const r = await raw('POST', '/api/proyectos', { ...valid, nombre: carga, prompt_inicial: carga });
    check(r.status === 201, `crea con carga ${JSON.stringify(carga.slice(0, 24))}`);
    const g = await raw('GET', `/api/proyectos/${r.json.id}`);
    check(g.json?.nombre === carga && g.json?.prompt_inicial === carga, '  vuelve idéntica');
    check(/^application\/json/.test(g.headers['content-type']) && g.headers['x-content-type-options'] === 'nosniff',
      '  como JSON con nosniff (el navegador no la interpreta como HTML)');
  }
  const lista = await raw('GET', '/api/proyectos');
  check(lista.json.length === inertes.length, `la tabla de proyectos sigue entera (${lista.json.length})`);

  // ---- rechazos con SCHEMA_INVALID/422 y mensaje accionable ----
  rejected(await raw('POST', '/api/proyectos', { ...valid, nombre: 'a\u0000b' }), 'control_char', '/nombre', 'NUL en el nombre');
  rejected(await raw('POST', '/api/proyectos', { ...valid, prompt_inicial: 'x\u001b[31m' }), 'control_char', '/prompt_inicial', 'ESC en la idea');
  rejected(await raw('POST', '/api/proyectos', { ...valid, nombre: 'n'.repeat(121) }), 'too_long', '/nombre', 'nombre de 121 caracteres');
  const idea = 'á'.repeat(12_000);
  const atLimit = await raw('POST', '/api/proyectos', { ...valid, prompt_inicial: idea });
  check(atLimit.status === 201, 'idea de 12 000 caracteres Unicode aceptada');
  rejected(await raw('POST', '/api/proyectos', { ...valid, prompt_inicial: idea + 'a' }), 'too_long', '/prompt_inicial', 'idea de 12 001 caracteres');
  rejected(await raw('POST', '/api/proyectos', { ...valid, nombre: '   ' }), 'empty', '/nombre', 'nombre vacío');
  const ajustes = await raw('GET', '/api/proyectos/' + lista.json[0].id);
  rejected(await raw('POST', '/api/proyectos', { ...valid, ajustes: { ...ajustes.json.ajustes, restricciones_guion: 'r'.repeat(1501) } }),
    'too_long', '/ajustes/restricciones_guion', 'indicación de 1501 caracteres');
  rejected(await raw('POST', '/api/proyectos', { ...valid, ajustes: { ...ajustes.json.ajustes, voz: { sample: '../../etc/passwd' } } }),
    'bad_path', '/ajustes/voz', 'muestra de voz con ..');
  rejected(await raw('POST', '/api/proyectos', { ...valid, ajustes: { ...ajustes.json.ajustes, idioma: 'es‮' } }),
    'bad_id', '/ajustes/idioma', 'idioma con RLO');
  // Bidi en el nombre: se elimina en vez de rechazar.
  const bidi = await raw('POST', '/api/proyectos', { ...valid, nombre: 'ab‮cd​' });
  check((await raw('GET', `/api/proyectos/${bidi.json.id}`)).json.nombre === 'abcd', 'RLO y ancho cero se eliminan del nombre');

  // ---- forma del cuerpo ----
  check((await raw('POST', '/api/proyectos', '{')).status === 400, 'JSON roto: 400');
  check((await raw('POST', '/api/proyectos', { nombre: 3 })).status === 422, 'tipo equivocado: 422');
  const grande = await raw('POST', '/api/proyectos', { ...valid, nombre: 'a'.repeat(200_000) });
  check(grande.status === 413, 'cuerpo de 200 KB: 413');
  const extra = await raw('POST', '/api/proyectos', { ...valid, id: 'robado', estado: 'ENSAMBLADO', version: 99,
    beats: [{ id: 'b99' }], $where: '1==1', __proto__: { x: 1 } });
  const e = (await raw('GET', `/api/proyectos/${extra.json.id}`)).json;
  check(extra.status === 201 && e.id !== 'robado' && e.estado === 'BORRADOR' && e.version === 1 && e.beats.length === 0,
    'campos desconocidos: ignorados y nunca asignados');

  // ---- ids y rutas hostiles ----
  const ids = ['..%2f..%2fetc%2fpasswd', '%2e%2e%2f', '%00', '%E2%80%AE', 'a%2fb', '..', '..%5c..', "x'%20OR%201=1",
    'a'.repeat(200)];
  for (const id of ids) {
    for (const [method, path] of [['GET', `/api/proyectos/${id}`], ['DELETE', `/api/proyectos/${id}`],
      ['GET', `/api/proyectos/${id}/estado`], ['GET', `/api/proyectos/${id}/guion/memoria`]]) {
      const r = await raw(method, path);
      check([404, 422, 400].includes(r.status) && !/root:|\/bin\//.test(r.text), `${method} ${path.slice(0, 48)}: ${r.status}`);
    }
  }
  for (const path of ['/media/../../../etc/passwd', '/media/%2e%2e/%2e%2e/etc/passwd', '/media/proyectos/..%2f..%2f/png/x',
    '/media/proyectos/x/png/..%2f..%2f..%2fetc%2fpasswd', '/media/proyectos/%2e%2e/png/a.png', '/../../etc/passwd',
    '/%2e%2e/%2e%2e/etc/passwd', '/front/../../../etc/passwd']) {
    const r = await raw('GET', path);
    check(![200, 206].includes(r.status) || !/root:/.test(r.text), `GET ${path}: ${r.status}, sin contenido local`);
    check(!/root:|nobody:/.test(r.text), '  el cuerpo no contiene /etc/passwd');
  }

  // ---- MCP por stdio: los mismos servicios, los mismos rechazos ----
  const mcp = spawn(bin, ['mcp-stdio', '--profile', 'fake', '--data-dir', join(dir, 'mcp')], { env, stdio: ['pipe', 'pipe', 'inherit'] });
  const replies = createInterface({ input: mcp.stdout })[Symbol.asyncIterator]();
  const meta = { 'io.modelcontextprotocol/protocolVersion': '2026-07-28',
    'io.modelcontextprotocol/clientInfo': { name: 'seguridad', version: '1' }, 'io.modelcontextprotocol/clientCapabilities': {} };
  let id = 0;
  const tool = async (name, args) => {
    id += 1;
    mcp.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method: 'tools/call',
      params: { name, arguments: args, _meta: meta } })}\n`);
    const line = await replies.next();
    const reply = JSON.parse(line.value);
    assert.equal(reply.id, id);
    return reply.result ?? { transportError: reply.error };
  };
  const create = { title: 'MCP', topic: 'tema', target_seconds: 60, aspect: '9:16', decisions: 'delegated_by_user' };
  for (const carga of inertes) {
    const r = await tool('create_project', { ...create, title: carga, topic: carga });
    check(!r.isError && r.structuredContent?.project_id, `MCP crea con ${JSON.stringify(carga.slice(0, 24))}`);
  }
  // El inputSchema de MCP rechaza primero lo que puede (código `schema`); lo demás lo rechaza el
  // dominio con su propio código. Ambas respuestas son `isError` con una pista accionable.
  const mcpRejected = (r, code, label) => {
    const body = JSON.stringify(r.structuredContent ?? r.transportError);
    check(r.isError === true && (body.includes(`"code":"${code}"`) || body.includes('"code":"schema"'))
      && body.includes('"hint"'), `MCP ${label}: rechazado (${code} o schema)`);
  };
  const made = await tool('create_project', create);
  const pid = made.structuredContent.project_id;
  const para = (text) => ({ text, emotion: 'neutral', phase: 'concepto' });
  mcpRejected(await tool('write_script', { project_id: pid, paragraphs: [para('a\u0000b')] }), 'control_char', 'NUL en el guion');
  mcpRejected(await tool('write_script', { project_id: pid, paragraphs: Array.from({ length: 201 }, () => para('hola')) }), 'too_many', '201 párrafos');
  const paragraph = 'ñ'.repeat(6_000);
  const written = await tool('write_script', { project_id: pid, paragraphs: [para(paragraph)] });
  check(!written.isError && written.structuredContent, 'MCP acepta un párrafo de 6000 caracteres Unicode');
  mcpRejected(await tool('write_script', { project_id: pid, paragraphs: [para(paragraph + 'p')] }), 'too_long', 'párrafo de 6001');
  mcpRejected(await tool('get_project_status', { project_id: '../../etc/passwd' }), 'bad_id', 'id con ..');
  mcpRejected(await tool('get_project_status', { project_id: '%2e%2e%2f' }), 'bad_id', 'id con %2e');
  mcp.stdin.end();
} finally {
  server.kill();
  await rm(dir, { recursive: true, force: true });
}
console.log(failures ? `\n${failures} fallo(s)` : '\nSeguridad HTTP y MCP correcta');
process.exit(failures ? 1 : 0);
