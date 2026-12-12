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
const { server } = createMock({ autologin: true, adminSession: process.argv[2] === 'admin', paypal: true, confirmMs: 1500 });
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}`;
const PAGES = [
  ['inicio', '/'], ['planes', '/planes/'], ['descarga', '/descarga/'], ['registro', '/registro/'], ['entrar', '/entrar/'],
  ['cuenta', '/cuenta/'], ['admin', '/cuenta/'], ['suscripcion', '/cuenta/suscripcion/'], ['exito', '/cuenta/suscripcion/estado/'],
  ['activar', '/activar/'], ['activar-codigo', '/activar/?codigo=WDJB-MJHT'], ['activar-listo', '/activar/listo/?ok=1'], ['app-acceso', '/app/acceso/'], ['lista', '/lista-de-espera/'],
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
  let estadoPago = '';
  const evaluar = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true }, sessionId)).result.value;
  async function esperarExpresion(expression, problema) {
    for (let intento = 0; intento < 40; intento++) {
      if (await evaluar(expression)) return;
      await dormir(200);
    }
    throw new Error(problema);
  }
  async function checkoutPayPal() {
    await send('Emulation.setDeviceMetricsOverride', { width: 390, height: 900, deviceScaleFactor: 1, mobile: true }, sessionId);
    await send('Page.navigate', { url: base + '/cuenta/suscripcion/' }, sessionId);
    await esperarExpresion("!document.querySelector('#form-pago')?.hidden && !document.querySelector('#opcion-paypal')?.hidden && !!document.querySelector('#acepta-renovacion_automatica')", 'PayPal no aparece con la capacidad habilitada');
    if (!await evaluar(`(() => {
      const renovacion = document.querySelector('#acepta-renovacion_automatica');
      renovacion.click();
      document.querySelector('#opcion-paypal input').click();
      return !renovacion.checked && document.querySelector('label[for=acepta-renovacion_automatica]').textContent.includes('PayPal');
    })()`)) throw new Error('Cambiar proveedor debe requerir reaceptar la renovación');
    await evaluar("document.querySelector('#pagar').click()");
    await esperarExpresion("document.querySelector('#resultado')?.textContent.includes('Faltan aceptaciones')", 'Checkout siguió sin aceptaciones');
    await evaluar("document.querySelectorAll('#aceptaciones input').forEach(e => { if (!e.checked) e.click(); }); document.querySelector('#pagar').click()");
    await esperarExpresion("location.pathname.startsWith('/__mock/pago/') && document.querySelector('h1')?.textContent === 'Pago simulado'", 'No se abrió la aprobación simulada');
    await evaluar("document.querySelector('form button').click()");
    await esperarExpresion("location.pathname === '/cuenta/suscripcion/estado/'", 'El proveedor no devolvió al estado');
    await esperarExpresion("document.querySelector('#resultado')?.textContent.includes('Pago confirmado') && [...document.querySelectorAll('#resultado button')].some(b => b.textContent.includes('Descargar confirmación'))", 'El sitio no mostró el comprobante tras la confirmación');
    estadoPago = await evaluar('location.pathname + location.search');
    console.log('Navegador: PayPal habilitado, aceptación por proveedor y confirmación de Cloud verificados con el mock');
  }
  for (const [nombre, ruta] of PAGES) {
    if ((filtro && !nombre.includes(filtro)) || (!filtro && nombre === 'admin')) continue;
    if (nombre === 'exito') await checkoutPayPal();
    for (const w of WIDTHS) {
      await send('Emulation.setDeviceMetricsOverride', { width: w, height: 900, deviceScaleFactor: 1, mobile: w < 600 }, sessionId);
      eventos.length = 0;
      await send('Page.navigate', { url: base + (nombre === 'exito' ? estadoPago : ruta) }, sessionId);
      await dormir(nombre === 'exito' ? 3500 : 1300);
      if (nombre === 'admin') {
        await esperarExpresion("document.querySelector('#gestionar-cuentas tbody')?.rows.length === 2 && document.querySelector('#gestionar-cuentas').offsetHeight > 0", 'El soporte no cargó las cuentas en /cuenta/');
      }
      if (nombre === 'activar-codigo') {
        // Traspaso desde la app: el código llega en ?codigo=, rellena el campo y desaparece de la barra de direcciones.
        await esperarExpresion("document.querySelector('#user_code')?.value === 'WDJB-MJHT' && !document.querySelector('#desde-app').hidden", 'El código de ?codigo= no rellenó el campo');
        if (await evaluar("location.search !== ''")) throw new Error('El código debe quitarse de la barra de direcciones');
        if (w === 1100) {
          await evaluar("document.querySelector('#form-codigo button[type=submit]').click()");
          await esperarExpresion("!document.querySelector('#consentimiento').hidden", 'No apareció la pantalla de consentimiento');
          await evaluar("document.querySelector('#acciones button').click()");
          await esperarExpresion("location.pathname === '/activar/listo/' && location.search === '?ok=1'", 'Tras aprobar no se llegó a /activar/listo/?ok=1');
          console.log('Navegador: ?codigo= rellena el campo, se confirma el equipo y se llega a la página de éxito');
        }
      }
      if (nombre === 'activar-listo') {
        await esperarExpresion("!document.querySelector('#cuenta-regresiva').hidden && /segundo/.test(document.querySelector('#segundos').textContent)", 'No hay cuenta regresiva visible');
        if (w === 390) {
          await dormir(5200);
          if (!await evaluar("document.querySelector('#cuenta-regresiva').textContent.includes('Si Ferimenty no se abrió') && document.querySelector('#abrir-app').href === 'ferimenty://cuenta-vinculada'")) throw new Error('La cuenta regresiva no terminó con elegancia');
          console.log('Navegador: cuenta regresiva de 5 s termina, intenta abrir la app y el botón sigue disponible');
        }
      }
      if (nombre === 'cuenta') {
        await esperarExpresion("document.querySelectorAll('.promo-option').length === 2 && document.querySelector('#promos').offsetHeight > 0", 'No apareció el catálogo de redes');
        if (!await evaluar(`(() => {
          const [a, b] = document.querySelectorAll('.promo-option');
          a.click(); b.click();
          return a.getAttribute('aria-pressed') === 'true' && b.getAttribute('aria-pressed') === 'true'
            && getComputedStyle(a).outlineStyle === 'solid'
            && !document.querySelector('#social-red-a').disabled
            && !document.querySelector('#social-red-b').disabled;
        })()`)) throw new Error('La selección múltiple debe mostrar dos contornos y dos campos activos');
      }
      const { result } = await send('Runtime.evaluate', { returnByValue: true, expression: `(() => { const de = document.documentElement; const anchos = [...document.querySelectorAll('body *')].filter(e => e.getBoundingClientRect().right > innerWidth + 1 && !e.closest('.table-wrap,pre')).slice(0,3).map(e => e.tagName + '.' + e.className); return { sw: de.scrollWidth, iw: innerWidth, h: de.scrollHeight, anchos, pequeno: [...document.querySelectorAll('body *')].filter(e => e.childNodes.length && [...e.childNodes].some(n => n.nodeType === 3 && n.textContent.trim()) && parseFloat(getComputedStyle(e).fontSize) < 14.9).slice(0,3).map(e => e.tagName + ':' + getComputedStyle(e).fontSize) }; })()` }, sessionId);
      const v = result.value; const errs = eventos.filter((e) => (e.method === 'Runtime.exceptionThrown') || (e.method === 'Log.entryAdded' && e.params.entry.level === 'error' && !/status of 40[149]|status of 429|Failed to launch .ferimenty:./.test(e.params.entry.text)));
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
