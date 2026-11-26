// Ejecuta el cliente real de la prueba con un /api/chat y /api/ps simulados y un núcleo fake.
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm, stat } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { promisify } from 'node:util';

test('despacha las tool_calls de Ollama y espera la descarga antes de lanzar Ferimenty', async (t) => {
  const data = await mkdtemp(join(tmpdir(), 'ferimenty-ollama-client-test-'));
  t.after(() => rm(data, { recursive: true, force: true }));
  const calls = [];
  const model = 'qwen3:4b-instruct-2507-q4_K_M';
  let residencyRequests = 0;
  const ollama = createServer(async (request, response) => {
    response.setHeader('content-type', 'application/json');
    try {
      if (request.url === '/api/ps') {
        calls.push('ps');
        const models = residencyRequests++ === 0 ? [{ name: model, model }] : [];
        response.end(JSON.stringify({ models }));
        return;
      }
      assert.equal(request.url, '/api/chat');
      assert.equal(request.method, 'POST');
      let body = '';
      for await (const chunk of request) body += chunk;
      const args = JSON.parse(body);
      assert.equal(args.model, model);
      assert.equal(args.keep_alive, 0);
      assert.equal(args.think, false);
      assert.equal(args.tools.length, 1);
      const fn = args.tools[0].function;
      assert.equal(fn.parameters.additionalProperties, false);
      calls.push(fn.name);
      const prefix = 'argumentos JSON: ';
      const argumentsJson = JSON.parse(args.messages[0].content.split(prefix)[1]);
      if (fn.name === 'create_project') {
        assert.equal(fn.parameters.properties.target_beats.minimum, 3);
        assert.equal(argumentsJson.target_beats, 8);
        assert.equal(argumentsJson.target_seconds, 30);
      } else {
        assert.equal(fn.name, 'run_all');
        assert(argumentsJson.project_id);
        assert.equal(argumentsJson.force_approve, true);
      }
      response.end(JSON.stringify({
        message: { tool_calls: [{ function: { name: fn.name, arguments: argumentsJson } }] },
      }));
    } catch (error) {
      response.statusCode = 400;
      response.end(JSON.stringify({ error: error.message }));
    }
  });
  ollama.listen(0, '127.0.0.1');
  await once(ollama, 'listening');
  t.after(() => new Promise((resolve) => ollama.close(resolve)));
  const port = ollama.address().port;
  const bin = process.env.FERIMENTY_BIN ?? 'target/debug/ferimenty';
  const { stdout, stderr } = await promisify(execFile)(process.execPath, [
    'scripts/mcp-smoke.mjs', '--profile', 'fake', '--bin', bin, '--data-dir', data,
    '--ollama-tools', '--ollama-url', 'http://127.0.0.1:' + port,
    '--prompt', 'Una brújula señala recuerdos perdidos', '--seconds', '30', '--nodes', '8',
    '--force-approve',
  ], { timeout: 60_000 });
  assert.deepEqual(calls, ['create_project', 'run_all', 'ps', 'ps']);
  const status = JSON.parse(stdout);
  assert.equal(status.state, 'ENSAMBLADO');
  assert.equal(status.beat_count, 8);
  assert.equal(status.ollama_client_model, model);
  const records = stderr.trim().split('\n').map((line) => JSON.parse(line));
  const audit = records.filter((record) => record.kind !== 'mcp_pipeline_progress');
  assert(records.some((record) => record.kind === 'mcp_pipeline_progress' && record.status === 'succeeded'));
  assert.deepEqual(audit.map((record) => record.kind), [
    'ollama_tool_call', 'ollama_tool_call', 'mcp_pipeline_started',
  ]);
  assert.equal(audit[2].client_model_unloaded, true);
  assert.equal(audit[2].job_id, status.job_id);
  const output = await stat(join(data, 'proyectos', status.project_id, status.video));
  assert.equal(output.size, status.video_bytes);
});
