#!/usr/bin/env node
// Smoke de medios y MCP para Windows, Linux y macOS. Requiere el binario ya compilado.
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const { values } = parseArgs({
  options: {
    bin: { type: 'string' },
    out: { type: 'string' },
    python: { type: 'string' },
    help: { type: 'boolean' },
  },
});
if (values.help) {
  console.log('node scripts/smoke-x6.mjs [--bin FERIMENTY] [--out DIRECTORIO] [--python PYTHON]');
  console.log('Ejecuta el perfil media de ocho escenas, verifica el MP4 y prueba MCP stdio en fake.');
  process.exit(0);
}

const repo = fileURLToPath(new URL('../', import.meta.url));
const windows = process.platform === 'win32';
const target = process.env.CARGO_TARGET_DIR ? resolve(process.env.CARGO_TARGET_DIR) : join(repo, 'target');
const bin = values.bin ? resolve(values.bin) : join(target, 'debug', windows ? 'ferimenty.exe' : 'ferimenty');
const parent = resolve(values.out ?? tmpdir());
const python = values.python ?? (windows ? 'py' : 'python3');
const pythonOptions = windows && !values.python ? ['-3'] : [];

function run(executable, args, report) {
  const result = spawnSync(executable, args, {
    cwd: repo,
    encoding: 'utf8',
    stdio: ['ignore', report ? 'pipe' : 'inherit', 'inherit'],
  });
  if (report && result.stdout) {
    writeFileSync(report, result.stdout);
    console.log(result.stdout.trim());
  }
  if (result.error) throw new Error(`${executable}: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`${executable}: terminó con ${result.signal ?? result.status}`);
  return result.stdout;
}

try {
  mkdirSync(parent, { recursive: true });
  const data = mkdtempSync(join(parent, 'Ferimenty X6 sesión-'));
  console.log(`Evidencia (${process.platform}/${process.arch}, Node ${process.version}): ${data}`);
  console.log(`Binario: ${bin}`);
  run(bin, [
    'run', '--profile', 'media', '--data-dir', data, '--prompt', 'Una historia corta sobre hábitos',
    '--seconds', '30', '--nodes', '8', '--force-approve',
  ]);
  const output = run(
    python,
    [...pythonOptions, '-X', 'utf8', 'scripts/verify-render.py', data, '--min-scenes', '8'],
    join(data, 'verify-render.json'),
  );
  if (JSON.parse(output).scenes !== 8) throw new Error('Se esperaban exactamente ocho escenas');
  run(process.execPath, [
    'scripts/mcp-smoke.mjs', '--profile', 'fake', '--bin', bin, '--data-dir', join(data, 'mcp'),
  ]);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
