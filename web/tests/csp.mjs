#!/usr/bin/env node
// CSP y ausencia de codigo/estilo en linea: HTML (sin <script> inline salvo datos JSON, sin <style>, sin style=, sin on*=),
// sin recursos de terceros, CSS sin @import ni url() externas ni texto < 15 px, y cabeceras reales del servidor.
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const WEB = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PUB = join(WEB, 'public');
const baseCanonica = new URL(JSON.parse(readFileSync(join(WEB, 'site.config.json'), 'utf8')).canonical_base);
const { createMock, CSP } = await import(pathToFileURL(join(WEB, 'mocks/server.mjs')));
let fallos = 0, n = 0;
const bad = (m) => { fallos++; console.error('  FALLO:', m); };
const ok = (c, m) => { n++; if (!c) bad(m); };
function* walk(d) { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isDirectory()) yield* walk(p); else yield p; } }
const files = [...walk(PUB)];
for (const f of files.filter((x) => x.endsWith('.html'))) {
  const t = readFileSync(f, 'utf8'); const rel = f.slice(PUB.length);
  for (const m of t.matchAll(/<script\b([^>]*)>/g)) { const a = m[1]; ok(/\ssrc="\/js\/[^"]+"/.test(a) || /type="application\/(ld\+)?json"/.test(a), `${rel}: script en linea o externo (${a.trim()})`); }
  ok(!/<style\b/i.test(t), `${rel}: etiqueta <style>`);
  ok(!/\sstyle\s*=/i.test(t), `${rel}: atributo style`);
  ok(!/\son[a-z]+\s*=/i.test(t.replace(/<script[\s\S]*?<\/script>/g, '')), `${rel}: manejador on*=`);
  ok(!/javascript:/i.test(t), `${rel}: URL javascript:`);
  for (const m of t.matchAll(/<(link|script|img|iframe|source|video|audio)\b[^>]*?\s(?:href|src)="((?:https?:)?\/\/[^"]*)"/g)) {
    const mismaCanonica = m[1] === 'link' && /\srel="canonical"(?:\s|$)/.test(m[0]) && new URL(m[2], baseCanonica).origin === baseCanonica.origin;
    ok(mismaCanonica, `${rel}: recurso externo o canónica no válida ${m[0].slice(0, 80)}`);
  }
  ok(!/<(iframe|object|embed|form[^>]*\saction=)/i.test(t), `${rel}: iframe/object/embed/form action`);
}
for (const f of files.filter((x) => x.endsWith('.css'))) {
  const t = readFileSync(f, 'utf8'); const rel = f.slice(PUB.length);
  ok(!/@import/.test(t), `${rel}: @import`);
  for (const m of t.matchAll(/url\(\s*["']?([^"')]+)/g)) ok(m[1].startsWith('/assets/') || m[1].startsWith('data:'), `${rel}: url externa ${m[1]}`);
  if (rel.endsWith('app.css')) for (const m of t.matchAll(/font-size:\s*([\d.]+)(rem|px)/g)) ok(m[2] === 'rem' ? +m[1] >= 0.9375 : +m[1] >= 15, `${rel}: font-size ${m[1]}${m[2]} < 15px`);
}
for (const f of files.filter((x) => x.endsWith('.js'))) ok(!/\bimport\(\s*['"]https?:|from\s+['"]https?:/.test(readFileSync(f, 'utf8')), `${f.slice(PUB.length)}: import remoto`);
// Cabeceras reales
const { server } = createMock({});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}`;
for (const p of ['/', '/planes/', '/registro/', '/cuenta/', '/cuenta/suscripcion/estado/', '/legal/terminos/', '/pagina-que-no-existe/']) {
  const r = await fetch(base + p);
  ok(r.headers.get('content-security-policy') === CSP, `${p}: CSP ausente o distinta`);
  ok(r.headers.get('x-content-type-options') === 'nosniff' && r.headers.get('x-frame-options') === 'DENY', `${p}: cabeceras de seguridad`);
  ok(r.headers.get('referrer-policy') === 'no-referrer', `${p}: la política de referencia debe ocultar el intento`);
  if (p.includes('que-no')) ok(r.status === 404, `${p}: debe dar 404`);
}
server.close();
const h = readFileSync(join(PUB, '_headers'), 'utf8');
ok(h.includes(CSP), '_headers no coincide con la CSP del servidor');
ok(!/unsafe-inline|unsafe-eval|\*|https?:/.test(CSP.replace(/'self'/g, '')), 'CSP con comodines o terceros');
console.log(fallos ? `CSP: ${fallos} fallo(s) de ${n}` : `CSP OK: ${n} comprobaciones, 0 fallos (sin inline, sin terceros, CSP en respuesta real)`);
process.exit(fallos ? 1 : 0);
