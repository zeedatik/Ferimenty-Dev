#!/usr/bin/env node
// Traspaso app -> web -> app (contrato fijo con la app):
//   la app abre https://ferimenty.com/activar/?codigo=ABCD-EFGH y, tras vincular, la web abre ferimenty://cuenta-vinculada.
// Comprueba las funciones puras, el HTML generado y que los textos públicos no nombren motores internos ni topes de IA.
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const WEB = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PUB = join(WEB, 'public');
const { codigoDeParametro, textoSegundos, ESQUEMA_APP, SEGUNDOS_ESPERA } = await import(pathToFileURL(join(PUB, 'js/codigo.js')));
let fallos = 0, n = 0;
const ok = (c, m) => { n++; if (!c) { fallos++; console.error('  FALLO:', m); } };
const leer = (p) => readFileSync(join(PUB, p), 'utf8');

// Formato del código
ok(codigoDeParametro('ABCD-EFGH') === 'ABCD-EFGH', 'código con guion');
ok(codigoDeParametro('abcdefgh') === 'ABCD-EFGH', 'código en minúsculas y sin guion');
ok(codigoDeParametro(' wdjb-mjht ') === 'WDJB-MJHT', 'código con espacios');
for (const malo of [null, undefined, '', 'ABC-EFGH', 'ABCD-EFGHI', 'ABCD_EFGH', '<script>', 'ABCD-EFG!', 'https://x.test', 'ABCD-EFGH-1234']) ok(codigoDeParametro(malo) === null, `código inválido aceptado: ${malo}`);
ok(ESQUEMA_APP === 'ferimenty://cuenta-vinculada', 'esquema de la app');
ok(SEGUNDOS_ESPERA === 5, 'espera de 5 segundos');
ok(textoSegundos(1) === '1 segundo' && textoSegundos(5) === '5 segundos', 'plural de segundos');

// Página de activar: campo, aviso y script; sin referencias a terceros
for (const ruta of ['activar/index.html', 'vincular/index.html']) {
  const h = leer(ruta);
  ok(/id="user_code"/.test(h) && /id="desde-app"/.test(h), `${ruta}: campo del código y aviso de «viene de la app»`);
  ok(/src="\/js\/pages\/link\.js"/.test(h), `${ruta}: link.js`);
  ok(/<meta name="referrer" content="no-referrer">/.test(h), `${ruta}: sin referrer`);
}
const link = leer('js/pages/link.js');
ok(/get\('codigo'\)/.test(link) && /replaceState/.test(link), 'link.js lee ?codigo= y lo quita de la barra de direcciones');
ok(/activar\/listo\/\?ok=1/.test(link), 'link.js lleva a /activar/listo/?ok=1 tras aprobar');
ok(!/https?:\/\//.test(link.replace(/\/\/.*$/gm, '')), 'link.js no menciona URLs externas');

// Página de éxito
const listo = leer('activar/listo/index.html');
ok(/Tu app quedó vinculada/.test(listo), 'activar/listo: «Tu app quedó vinculada»');
ok(/<a id="abrir-app" class="button" href="ferimenty:\/\/cuenta-vinculada">Abrir Ferimenty<\/a>/.test(listo), 'activar/listo: botón «Abrir Ferimenty»');
ok(/Si no se abre, abre Ferimenty desde Aplicaciones; ya quedó vinculada/.test(listo), 'activar/listo: línea de ayuda');
ok(/id="cuenta-regresiva"/.test(listo) && /id="cancelar-auto"/.test(listo), 'activar/listo: cuenta regresiva y forma de cancelarla');
ok(/src="\/js\/pages\/linked\.js"/.test(listo), 'activar/listo: linked.js');
const linked = leer('js/pages/linked.js');
ok(/ESQUEMA_APP/.test(linked) && /setInterval/.test(linked) && /try \{ location\.href/.test(linked), 'linked.js redirige con cuenta regresiva y try/catch');
ok(/get\('ok'\) === '1'/.test(linked), 'linked.js solo promete tras vincular (?ok=1)');

// Textos públicos: sin motores internos ni topes de IA (excluye el código y las cabeceras técnicas)
function* walk(d) { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isDirectory()) yield* walk(p); else yield p; } }
const prohibidas = /\b(ffmpeg|ffprobe|chromium|ollama|qwen|mlx|whisper|libass|gemma|llama)\b|\btokens?\b(?! (anti-CSRF|de acceso))/i;
for (const f of [...walk(PUB)].filter((x) => x.endsWith('.html'))) {
  const texto = readFileSync(f, 'utf8').replace(/<script[\s\S]*?<\/script>/g, '').replace(/<(code|pre)[\s\S]*?<\/\1>/g, '');
  const m = prohibidas.exec(texto.replace(/<[^>]+>/g, ' '));
  ok(!m, `${f.slice(PUB.length)}: texto público nombra «${m && m[0]}»`);
}

// Precios: solo los de site.config.json
const cfg = JSON.parse(readFileSync(join(WEB, 'site.config.json'), 'utf8'));
const permitidos = new Set([`USD ${cfg.precios.USD.mensual}`, `USD ${cfg.precios.USD.anual}`, `MXN ${cfg.precios.MXN.mensual}`, `MXN ${cfg.precios.MXN.anual}`, 'USD 0']);
for (const f of ['index.html', 'planes/index.html']) {
  for (const m of leer(f).replace(/<[^>]+>/g, ' ').matchAll(/\b(USD|MXN) ?[\d.]+/g)) ok(permitidos.has(m[0].replace(/\s+/, ' ')), `${f}: precio no previsto ${m[0]}`);
}
console.log(fallos ? `TRASPASO: ${fallos} fallo(s) de ${n}` : `TRASPASO OK: ${n} comprobaciones, 0 fallos`);
process.exit(fallos ? 1 : 0);
