#!/usr/bin/env node
// Capturas con Brave headless por CDP (un solo navegador, siempre se cierra) a 390, 1100 y 1280 px.
// Comprueba ademas desbordamiento horizontal y errores de consola. Uso: node web/tests/shots.mjs [filtro]
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const WEB = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(WEB, 'tests/shots'); mkdirSync(OUT, { recursive: true });
const BRAVE = process.env.BRAVE || '/Applications/Brave Browser.app/Contents/MacOS/Brave Browser';
const { createMock } = await import(pathToFileURL(join(WEB, 'mocks/server.mjs')));
const { server } = createMock({ autologin: true, confirmMs: 1500, decision: '303' });
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}`;
// intento de pago previo para la pagina de exito
const co = await (await fetch(base + '/v1/suscripciones/checkout', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': 'csrf-autologin' }, body: JSON.stringify({ plan: 'anual', moneda: 'USD', oferta_id: 'x', idioma: 'es', importe_visible_minor: 1499, aceptaciones: [1, 2, 3, 4].map(() => ({ documento_codigo: 'renovacion_automatica' })) }) })).json();

const PAGES = [
  ['inicio', '/'], ['planes', '/planes/'], ['descarga', '/descarga/'], ['registro', '/registro/'], ['entrar', '/entrar/'],
  ['cuenta', '/cuenta/'], ['suscripcion', '/cuenta/suscripcion/'], ['exito', `/cuenta/suscripcion/exito/?intento=${co.intento_id}`],
  ['activar', '/activar/'], ['app-acceso', '/app/acceso/?req=demo-req-0001'], ['lista', '/lista-de-espera/'],
  ['legal-terminos', '/legal/terminos/'], ['instalacion', '/instalacion/'], ['404', '/nada/'],
];
const WIDTHS = [390, 1100, 1280];
const filtro = process.argv[2];

const port = 9400 + Math.floor(Math.random() * 400);
const dir = mkdtempSync(join(tmpdir(), 'brave-shots-'));
const br = spawn(BRAVE, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${dir}`, '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--hide-scrollbars', '--force-device-scale-factor=1', 'about:blank'], { stdio: 'ignore', detached: true });
const cerrar = () => { try { process.kill(-br.pid, 'SIGKILL'); } catch { /* ya cerrado */ } try { rmSync(dir, { recursive: true, force: true }); } catch { /* ok */ } server.close(); };
process.on('exit', cerrar); process.on('SIGINT', () => { cerrar(); process.exit(1); });

async function ws() {
  for (let i = 0; i < 80; i++) {
    try { const j = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json(); return j.webSocketDebuggerUrl; } catch { await new Promise((r) => setTimeout(r, 250)); }
  }
  throw new Error('Brave no abrio el puerto CDP');
}
const sock = new WebSocket(await ws());
await new Promise((r) => sock.addEventListener('open', r));
let id = 0; const pend = new Map(); const eventos = [];
sock.addEventListener('message', (m) => { const d = JSON.parse(m.data); if (d.id && pend.has(d.id)) { pend.get(d.id)(d); pend.delete(d.id); } else eventos.push(d); });
const send = (method, params = {}, sessionId) => new Promise((res, rej) => { const i = ++id; pend.set(i, (d) => (d.error ? rej(new Error(method + ': ' + d.error.message)) : res(d.result))); sock.send(JSON.stringify({ id: i, method, params, sessionId })); });
const dormir = (ms) => new Promise((r) => setTimeout(r, ms));
let fallos = 0;
try {
  const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
  await send('Page.enable', {}, sessionId); await send('Runtime.enable', {}, sessionId); await send('Log.enable', {}, sessionId);
  for (const [nombre, ruta] of PAGES) {
    if (filtro && !nombre.includes(filtro)) continue;
    for (const w of WIDTHS) {
      await send('Emulation.setDeviceMetricsOverride', { width: w, height: 900, deviceScaleFactor: 1, mobile: w < 600 }, sessionId);
      eventos.length = 0;
      await send('Page.navigate', { url: base + ruta }, sessionId);
      await dormir(nombre === 'exito' ? 3500 : 1300);
      const { result } = await send('Runtime.evaluate', { returnByValue: true, expression: `(() => { const de = document.documentElement; const anchos = [...document.querySelectorAll('body *')].filter(e => e.getBoundingClientRect().right > innerWidth + 1 && !e.closest('.table-wrap,pre')).slice(0,3).map(e => e.tagName + '.' + e.className); return { sw: de.scrollWidth, iw: innerWidth, h: de.scrollHeight, anchos, pequeno: [...document.querySelectorAll('body *')].filter(e => e.childNodes.length && [...e.childNodes].some(n => n.nodeType === 3 && n.textContent.trim()) && parseFloat(getComputedStyle(e).fontSize) < 14.9).slice(0,3).map(e => e.tagName + ':' + getComputedStyle(e).fontSize) }; })()` }, sessionId);
      const v = result.value; const errs = eventos.filter((e) => (e.method === 'Runtime.exceptionThrown') || (e.method === 'Log.entryAdded' && e.params.entry.level === 'error' && !/status of 40[149]|status of 429/.test(e.params.entry.text)));
      const desborda = v.sw > v.iw;
      if (desborda || v.pequeno.length || errs.length) { fallos++; console.error(`  FALLO ${nombre}@${w}: sw=${v.sw} iw=${v.iw} anchos=${JSON.stringify(v.anchos)} pequeno=${JSON.stringify(v.pequeno)} errs=${JSON.stringify(errs.map((e) => e.params.exceptionDetails?.text || e.params.entry?.text))}`); }
      const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width: w, height: Math.min(v.h, 4000), scale: 1 } }, sessionId);
      writeFileSync(join(OUT, `${nombre}-${w}.png`), Buffer.from(shot.data, 'base64'));
      console.log(`${nombre}@${w}: alto ${v.h}px, desborde ${desborda ? 'SI' : 'no'}`);
    }
  }
} catch (e) { fallos++; console.error(e); }
cerrar();
console.log(fallos ? `CAPTURAS: ${fallos} problema(s)` : 'CAPTURAS OK: sin desborde horizontal, sin texto < 15px, sin errores de consola');
process.exit(fallos ? 1 : 0);
