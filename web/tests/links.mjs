#!/usr/bin/env node
// Enlaces internos: cada href/src de web/public existe (archivo o carpeta con index.html), las anclas existen
// en la pagina destino, no hay href="#", y los enlaces construidos por JS apuntan a paginas reales.
import { readFileSync, readdirSync, existsSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const PUB = resolve(dirname(fileURLToPath(import.meta.url)), '../public');
let fallos = 0, n = 0;
const bad = (m) => { fallos++; console.error('  FALLO:', m); };
function* walk(d) { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isDirectory()) yield* walk(p); else yield p; } }
const files = [...walk(PUB)];
const htmls = files.filter((f) => f.endsWith('.html'));
const idsDe = new Map();
const destino = (path) => {
  const p = join(PUB, decodeURIComponent(path));
  if (existsSync(p) && statSync(p).isFile()) return p;
  if (existsSync(join(p, 'index.html'))) return join(p, 'index.html');
  return null;
};
for (const f of htmls) idsDe.set(f, new Set([...readFileSync(f, 'utf8').matchAll(/\sid="([^"]+)"/g)].map((m) => m[1])));
for (const f of htmls) {
  const html = readFileSync(f, 'utf8'); const rel = f.slice(PUB.length);
  for (const m of html.matchAll(/<(a|link|script|img)\b[^>]*?\s(href|src)="([^"]*)"[^>]*>/g)) {
    const [tag, , , url] = m; n++;
    if (url === '#' || url === '') { bad(`${rel}: ${m[1]} con ${m[2]}="${url}"`); continue; }
    if (/^(mailto:|tel:)/.test(url)) continue;
    if (url === 'ferimenty://cuenta-vinculada') continue; // traspaso a la app (contrato con la app)
    if (/^https?:\/\//.test(url)) { if (m[1] === 'a' && /target="_blank"/.test(tag) && !/rel="[^"]*noopener/.test(tag)) bad(`${rel}: enlace externo sin noopener ${url}`); continue; }
    if (!url.startsWith('/') && !url.startsWith('#')) { bad(`${rel}: ruta relativa ambigua ${url}`); continue; }
    const [pathAndQuery, hash] = url.split('#'); const path = pathAndQuery.split('?')[0];
    const dest = path ? destino(path) : f;
    if (!dest) { bad(`${rel}: ${url} no existe`); continue; }
    if (hash && dest.endsWith('.html') && !idsDe.get(dest)?.has(hash)) bad(`${rel}: ancla #${hash} no existe en ${dest.slice(PUB.length)}`);
  }
}
// Enlaces construidos por JS
const slugs = [...readFileSync(join(PUB, 'js/ui.js'), 'utf8').matchAll(/(?:LEGAL_SLUGS[^}]*)/g)][0][0].matchAll(/:\s*'([a-z-]+)'/g);
for (const s of slugs) { n++; if (!destino(`/legal/${s[1]}/`)) bad(`js: /legal/${s[1]}/ no existe`); }
for (const f of files.filter((x) => x.includes('/js/') && x.endsWith('.js'))) {
  for (const m of readFileSync(f, 'utf8').matchAll(/['"`](\/[a-z][a-z0-9-]*(?:\/[a-z0-9-]+)*\/?)(?:[?#][^'"`]*)?['"`]/g)) {
    const p = m[1]; if (p.startsWith('/v1/') || p.startsWith('/callback') || p.startsWith('/js/')) continue;
    n++; if (!destino(p)) bad(`${f.slice(PUB.length)}: ruta ${p} no existe`);
  }
}
// Cada pagina HTML tiene h1 unico, title y description
for (const f of htmls) {
  const t = readFileSync(f, 'utf8'); const rel = f.slice(PUB.length);
  const h1 = (t.match(/<h1[\s>]/g) || []).length; n++;
  if (h1 !== 1) bad(`${rel}: ${h1} h1`);
  if (!/<title>[^<]+<\/title>/.test(t) || !/<meta name="description" content="[^"]{20,}"/.test(t)) bad(`${rel}: falta title/description`);
  if (!/<html lang="es">/.test(t)) bad(`${rel}: lang`);
}
console.log(fallos ? `ENLACES: ${fallos} fallo(s) de ${n} comprobaciones en ${htmls.length} paginas` : `ENLACES OK: ${n} comprobaciones en ${htmls.length} paginas, 0 fallos`);
process.exit(fallos ? 1 : 0);
