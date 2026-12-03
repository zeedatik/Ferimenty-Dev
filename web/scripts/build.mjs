#!/usr/bin/env node
// Pre-renderiza el sitio: src/pages/*.html (con cabecera YAML minima) + parciales -> public/**/index.html,
// paginas legales desde docs/legal/*.md y la guia de instalacion desde docs/guia-instalacion-sin-firma.md.
// Sin dependencias. Uso: node web/scripts/build.mjs   (idempotente)
import { readFileSync, writeFileSync, mkdirSync, readdirSync, existsSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderMarkdown, esc } from './md.mjs';

const WEB = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const REPO = resolve(WEB, '..');
const PUB = join(WEB, 'public');
const cfg = JSON.parse(readFileSync(join(WEB, 'site.config.json'), 'utf8'));
const release = JSON.parse(readFileSync(join(WEB, 'src/release.json'), 'utf8'));
const base = (cfg.canonical_base || '').replace(/\/$/, '');

export const LEGAL = [
  { slug: 'terminos', file: 'terminos-y-condiciones.md', nombre: 'Términos y Condiciones' },
  { slug: 'contrato', file: 'contrato-de-usuario-licencia-de-uso.md', nombre: 'Contrato de usuario y licencia de uso' },
  { slug: 'uso-aceptable', file: 'politica-de-uso-aceptable.md', nombre: 'Política de uso aceptable' },
  { slug: 'privacidad', file: 'politica-de-privacidad.md', nombre: 'Política de privacidad' },
  { slug: 'cookies', file: 'politica-de-cookies.md', nombre: 'Política de cookies' },
  { slug: 'voz-clonada', file: 'politica-de-voz-clonada-y-consentimiento.md', nombre: 'Política de voz clonada y consentimiento' },
  { slug: 'contenido-moderacion', file: 'politica-de-contenido-y-moderacion.md', nombre: 'Política de contenido y moderación' },
  { slug: 'reembolsos', file: 'politica-de-reembolsos-y-bajas.md', nombre: 'Política de reembolsos, cancelación y bajas' },
];

const NAV = [
  { id: 'planes', href: '/planes/', txt: 'Planes' },
  { id: 'descarga', href: '/descarga/', txt: 'Descargar' },
  { id: 'cuenta', href: '/cuenta/', txt: 'Mi cuenta' },
  { id: 'registro', href: '/registro/', txt: 'Crear cuenta', button: true },
];

const sha = (s) => createHash('sha256').update(s).digest('hex');
const generated = [];
function write(rel, content) {
  const p = join(PUB, rel);
  mkdirSync(dirname(p), { recursive: true });
  writeFileSync(p, content);
  generated.push(rel);
}

function parsePage(src) {
  const m = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(src);
  if (!m) throw new Error('Falta la cabecera --- en una pagina');
  const meta = {};
  for (const l of m[1].split('\n')) { const k = /^(\w+):\s*(.*)$/.exec(l); if (k) meta[k[1]] = k[2].trim(); }
  return { meta, body: m[2] };
}

function header(nav) {
  const items = NAV.map((n) => `<a href="${n.href}"${n.button ? ' class="button"' : ''}${n.id === nav ? ' aria-current="page"' : ''}>${n.txt}</a>`).join('\n      ');
  return `<header class="site-header">
  <div class="container">
    <a class="lockup" href="/" aria-label="Ferimenty by Zeedatik, inicio">Ferimenty <span class="lockup__credit">by Zeedatik</span></a>
    <nav class="nav" aria-label="Principal">
      ${items}
    </nav>
  </div>
</header>`;
}

function footer() {
  const contacto = cfg.contacto_correo ? `<a href="mailto:${esc(cfg.contacto_correo)}">${esc(cfg.contacto_correo)}</a>` : '<span class="pending">[POR PUBLICAR]</span>';
  const legal = LEGAL.map((l) => `<li><a href="/legal/${l.slug}/">${esc(l.nombre)}</a></li>`).join('\n          ');
  return `<footer class="site-footer">
  <div class="container">
    <div>
      <h2>Ferimenty</h2>
      <ul>
        <li><a href="/planes/">Planes y precios</a></li>
        <li><a href="/descarga/">Descargar</a></li>
        <li><a href="/instalacion/">Instalar sin firma de código</a></li>
        <li><a href="/lista-de-espera/">Lista de espera de la versión web</a></li>
      </ul>
    </div>
    <div>
      <h2>Cuenta</h2>
      <ul>
        <li><a href="/registro/">Crear cuenta</a></li>
        <li><a href="/entrar/">Iniciar sesión</a></li>
        <li><a href="/activar/">Vincular la app con un código</a></li>
        <li><a href="/cuenta/">Mi cuenta</a></li>
      </ul>
    </div>
    <div>
      <h2>Legal</h2>
      <ul>
          ${legal}
      </ul>
    </div>
    <div>
      <h2>Contacto</h2>
      <p>${contacto}</p>
      <p>Un producto de Zeedatik.</p>
      <img class="zeedatik-logo" src="/assets/brand/Zeedatik-logo-claro.svg" width="144" height="50" alt="Zeedatik" loading="lazy" decoding="async">
    </div>
    <p class="footer-note">© 2026 Zeedatik. Todos los derechos reservados. Los documentos legales son borradores pendientes de revisión por un abogado. Solo para mayores de 18 años.</p>
  </div>
</footer>`;
}

function layout(meta, body) {
  const url = base ? base + meta.path : '';
  const robots = meta.noindex === 'true' ? '\n  <meta name="robots" content="noindex, nofollow">' : '';
  const canon = url && meta.noindex !== 'true' ? `\n  <link rel="canonical" href="${esc(url)}">` : '';
  const og = base ? `\n  <meta property="og:url" content="${esc(url)}">\n  <meta property="og:image" content="${esc(base)}/assets/brand/og-image.png">\n  <meta name="twitter:card" content="summary_large_image">` : '';
  const scripts = (meta.scripts || '').split(/\s+/).filter(Boolean).map((s) => `<script type="module" src="/js/${s}"></script>`).join('\n  ');
  const t = esc(meta.title === 'Ferimenty' ? 'Ferimenty' : `${meta.title} · Ferimenty`);
  return `<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${t}</title>
  <meta name="description" content="${esc(meta.description)}">${robots}${canon}
  <meta name="ferimenty-api-base" content="">
  <meta name="referrer" content="no-referrer">
  <meta name="theme-color" content="#f8f6ef">
  <meta property="og:type" content="website">
  <meta property="og:site_name" content="Ferimenty">
  <meta property="og:title" content="${t}">
  <meta property="og:description" content="${esc(meta.description)}">
  <meta property="og:locale" content="es_MX">${og}
  <link rel="icon" href="/assets/brand/favicon.svg" type="image/svg+xml">
  <link rel="icon" href="/assets/brand/favicon-32.png" sizes="32x32" type="image/png">
  <link rel="apple-touch-icon" href="/assets/brand/apple-touch-icon.png">
  <link rel="preload" href="/assets/fonts/inter-variable-latin.woff2" as="font" type="font/woff2" crossorigin>
  <link rel="stylesheet" href="/css/tokens.css">
  <link rel="stylesheet" href="/css/base.css">
  <link rel="stylesheet" href="/css/app.css">
</head>
<body data-page="${esc(meta.page || '')}">
  <a class="skip-link" href="#contenido">Saltar al contenido</a>
  ${header(meta.nav)}
  <main id="contenido">
${body}
  </main>
  ${footer()}
  ${scripts}
</body>
</html>
`;
}

function vars(s) {
  const P = cfg.precios;
  const rel = release.archivos || [];
  const filas = rel.length
    ? rel.map((a) => `<tr><th scope="row">${esc(a.nombre)}</th><td>${esc(a.sistema)}</td><td class="hash">${esc(a.sha256)}</td><td><a class="button button--outline" href="${esc(a.url)}">Descargar</a></td></tr>`).join('')
    : '<tr><th scope="row"><span class="pending">[POR PUBLICAR]</span></th><td>macOS (Apple Silicon)</td><td class="hash"><span class="pending">[POR PUBLICAR]</span></td><td>Aún no hay versión publicada</td></tr><tr><th scope="row"><span class="pending">[POR PUBLICAR]</span></th><td>Windows (sin probar)</td><td class="hash"><span class="pending">[POR PUBLICAR]</span></td><td>Aún no hay versión publicada</td></tr>';
  const clave = release.clave_minisign ? `<code class="hash">${esc(release.clave_minisign)}</code>` : '<span class="pending">[POR PUBLICAR]</span>';
  return s
    .replaceAll('{{DOMINIO}}', esc(cfg.dominio_objetivo))
    .replaceAll('{{USD_M}}', P.USD.mensual).replaceAll('{{USD_A}}', P.USD.anual)
    .replaceAll('{{MXN_M}}', P.MXN.mensual).replaceAll('{{MXN_A}}', P.MXN.anual)
    .replaceAll('{{PRECIOS_JSON}}', JSON.stringify(P))
    .replaceAll('{{VERSION}}', release.version ? esc(release.version) : '<span class="pending">[POR PUBLICAR]</span>')
    .replaceAll('{{RELEASE_ROWS}}', filas)
    .replaceAll('{{CLAVE_MINISIGN}}', clave);
}

// ---- Paginas escritas a mano ----
const dir = join(WEB, 'src/pages');
const sitemap = [];
for (const f of readdirSync(dir).filter((x) => x.endsWith('.html')).sort()) {
  const { meta, body } = parsePage(readFileSync(join(dir, f), 'utf8'));
  const html = layout(meta, vars(body));
  const rel = meta.path === '/404.html' ? '404.html' : meta.path === '/error.html' ? 'error.html' : join(meta.path.replace(/^\//, ''), 'index.html');
  write(rel, html);
  if (meta.sitemap === 'true') sitemap.push(meta.path);
}

// ---- Markdown -> paginas legales ----
const legalDir = join(REPO, 'docs/legal');
const indice = [];
for (const l of LEGAL) {
  const raw = readFileSync(join(legalDir, l.file), 'utf8');
  const hash = sha(raw);
  const { html, title } = renderMarkdown(raw);
  const ver = /\*\*Versión:\*\*\s*([^·\n]+)/.exec(raw)?.[1].trim() || '';
  const verHtml = ver.startsWith('[POR') ? 'borrador (versión por asignar)' : esc(ver);
  const body = `<article class="section legal"><div class="container prose">
<p class="meta"><a href="/legal/">Documentos legales</a></p>
${html}
<hr>
<p class="meta">Versión vigente: ${verHtml}. Huella SHA-256 del texto fuente: <span class="hash">${hash}</span></p>
</div></article>`;
  const meta = { title: l.nombre, description: `${l.nombre} de Ferimenty (borrador pendiente de revisión legal).`, path: `/legal/${l.slug}/`, nav: '', page: 'legal', noindex: cfg.legal_indexable ? 'false' : 'true' };
  write(`legal/${l.slug}/index.html`, layout(meta, body));
  indice.push({ ...l, hash, title });
}
{
  const items = indice.map((l) => `<li><a href="/legal/${l.slug}/">${esc(l.nombre)}</a><br><span class="hint hash">SHA-256 ${l.hash.slice(0, 16)}…</span></li>`).join('\n');
  const body = `<section class="section"><div class="container prose">
<h1>Documentos legales</h1>
<p class="lead">Los textos que aceptas al crear tu cuenta o suscribirte. Son borradores: un abogado debe revisarlos antes de la publicación definitiva.</p>
<ul class="list-plain">${items}</ul>
</div></section>`;
  write('legal/index.html', layout({ title: 'Documentos legales', description: 'Términos, contrato, uso aceptable, privacidad, cookies, voz clonada, moderación y reembolsos de Ferimenty.', path: '/legal/', nav: '', page: 'legal', noindex: cfg.legal_indexable ? 'false' : 'true' }, body));
}
// ---- Guia de instalacion sin firma ----
{
  const raw = readFileSync(join(REPO, 'docs/guia-instalacion-sin-firma.md'), 'utf8');
  const { html } = renderMarkdown(raw.replaceAll('ferimenty.<dominio>', cfg.dominio_objetivo));
  const body = `<article class="section legal"><div class="container prose">
<p class="meta"><a href="/descarga/">Descargar</a></p>
${html}
</div></article>`;
  write('instalacion/index.html', layout({ title: 'Instalar sin firma de código', description: 'Cómo verificar la descarga de Ferimenty (SHA-256 y minisign) e instalarla en macOS y Windows sin firma oficial.', path: '/instalacion/', nav: 'descarga', page: 'instalacion', sitemap: 'true' }, body));
  sitemap.push('/instalacion/');
}
sitemap.push(...LEGAL.filter(() => cfg.legal_indexable).map((l) => `/legal/${l.slug}/`));

// ---- sitemap, robots y _headers ----
const robots = ['User-agent: *', 'Disallow: /cuenta/', 'Disallow: /app/', 'Disallow: /activar/', 'Disallow: /vincular/', 'Disallow: /entrar/', 'Disallow: /verificar/', 'Disallow: /registro/', ...(base ? [`Sitemap: ${base}/sitemap.xml`] : [])].join('\n') + '\n';
write('robots.txt', robots);
if (base) {
  const today = new Date().toISOString().slice(0, 10);
  write('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${[...new Set(sitemap)].sort().map((p) => `  <url><loc>${esc(base + p)}</loc><lastmod>${today}</lastmod></url>`).join('\n')}\n</urlset>\n`);
}
export const CSP = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; upgrade-insecure-requests";
write('_headers', `# Referencia para hosting estatico; en produccion las cabeceras las pone el Cloud/proxy (ver web/README.md)
/*
  Content-Security-Policy: ${CSP}
  X-Content-Type-Options: nosniff
  X-Frame-Options: DENY
  Referrer-Policy: no-referrer
  Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=()
  Strict-Transport-Security: max-age=31536000; includeSubDomains
/assets/fonts/*
  Cache-Control: public, max-age=31536000, immutable
/css/*
  Cache-Control: public, max-age=3600
/js/*
  Cache-Control: public, max-age=3600
`);
console.log(`OK: ${generated.length} archivos generados en web/public`);
