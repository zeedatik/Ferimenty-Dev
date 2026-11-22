// Conversor Markdown -> HTML minimo y seguro (sin dependencias). Subconjunto: encabezados, parrafos,
// listas (anidadas por sangria), citas, tablas, bloques de codigo, reglas, enfasis, codigo en linea y enlaces.
// Todo el texto se escapa; los enlaces solo admiten http(s), mailto, rutas absolutas y anclas.

export const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

export function slugify(t) {
  return t.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 60) || 'seccion';
}

function seguroHref(h) {
  const u = h.trim();
  if (/^(https?:\/\/|mailto:|\/(?!\/)|#)/i.test(u)) return u;
  return null; // rutas relativas del repositorio (docs/...) no existen en el sitio: se muestran como texto
}

export function inline(src, opts = {}) {
  const codes = [];
  let s = src.replace(/`([^`]+)`/g, (_, c) => { codes.push(c); return `\u0000${codes.length - 1}\u0000`; });
  s = esc(s);
  s = s.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (m, txt, href) => {
    const raw = href.replace(/&amp;/g, '&');
    const ok = seguroHref(raw);
    if (!ok) return txt;
    const ext = /^https?:/i.test(ok) ? ' target="_blank" rel="noopener noreferrer"' : '';
    return `<a href="${esc(ok)}"${ext}>${txt}</a>`;
  });
  s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>').replace(/(^|[^*\w])\*([^*\n]+)\*(?!\w)/g, '$1<em>$2</em>');
  s = s.replace(/\[(POR (?:COMPLETAR|PUBLICAR)[^\]]*)\]/g, '<mark class="pending">[$1]</mark>');
  s = s.replace(/\u0000(\d+)\u0000/g, (_, i) => `<code>${esc(codes[+i])}</code>`);
  return s;
}

const reHead = /^(#{1,6})\s+(.*)$/;
const reUl = /^(\s*)[-*]\s+(.*)$/;
const reOl = /^(\s*)\d+\.\s+(.*)$/;
const reNumPara = /^\d+(\.\d+)+\.?\s/; // "3.1. texto": cada uno es su propio parrafo

function tabla(lines) {
  const cells = (l) => l.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim());
  const head = cells(lines[0]);
  const rows = lines.slice(2).map(cells);
  const th = head.map((c) => `<th scope="col">${inline(c)}</th>`).join('');
  const body = rows.map((r) => `<tr>${r.map((c) => `<td>${inline(c)}</td>`).join('')}</tr>`).join('');
  return `<div class="table-wrap"><table><thead><tr>${th}</tr></thead><tbody>${body}</tbody></table></div>`;
}

function lista(lines, i, base) {
  const first = lines[i];
  const ordered = reOl.test(first);
  const tag = ordered ? 'ol' : 'ul';
  let html = `<${tag}>`;
  while (i < lines.length) {
    const m = (ordered ? reOl : reUl).exec(lines[i]);
    if (!m || m[1].length < base) break;
    if (m[1].length > base) break;
    let item = inline(m[2]);
    i++;
    // continuacion y sublistas
    while (i < lines.length) {
      const l = lines[i];
      const sub = reUl.exec(l) || reOl.exec(l);
      if (sub && sub[1].length > base) { const r = lista(lines, i, sub[1].length); item += r.html; i = r.i; continue; }
      if (l.trim() && /^\s+\S/.test(l) && !sub) { item += ' ' + inline(l.trim()); i++; continue; }
      break;
    }
    html += `<li>${item}</li>`;
  }
  return { html: html + `</${tag}>`, i };
}

export function renderMarkdown(md) {
  const lines = md.replace(/\r\n?/g, '\n').split('\n');
  const out = []; const toc = [];
  let i = 0; let title = '';
  while (i < lines.length) {
    const l = lines[i];
    if (!l.trim()) { i++; continue; }
    if (/^```/.test(l)) {
      const buf = []; i++;
      while (i < lines.length && !/^```/.test(lines[i])) buf.push(lines[i++]);
      i++;
      out.push(`<pre><code>${esc(buf.join('\n'))}</code></pre>`); continue;
    }
    const hm = reHead.exec(l);
    if (hm) {
      const lvl = hm[1].length; const text = hm[2].replace(/\s+#+\s*$/, '');
      if (lvl === 1 && !title) { title = text.replace(/[`*]/g, ''); }
      const id = slugify(text);
      if (lvl === 2) toc.push({ id, text: text.replace(/[`*]/g, '') });
      out.push(`<h${lvl} id="${id}">${inline(text)}</h${lvl}>`); i++; continue;
    }
    if (/^(-{3,}|\*{3,})\s*$/.test(l)) { out.push('<hr>'); i++; continue; }
    if (/^>/.test(l)) {
      const buf = [];
      while (i < lines.length && /^>/.test(lines[i])) buf.push(lines[i++].replace(/^>\s?/, ''));
      out.push(`<blockquote>${renderMarkdown(buf.join('\n')).html}</blockquote>`); continue;
    }
    if (/^\|/.test(l) && /^\|?\s*:?-{3,}/.test(lines[i + 1] || '')) {
      const buf = [];
      while (i < lines.length && /^\|/.test(lines[i])) buf.push(lines[i++]);
      out.push(tabla(buf)); continue;
    }
    if (reUl.test(l) || reOl.test(l)) {
      const m = reUl.exec(l) || reOl.exec(l);
      const r = lista(lines, i, m[1].length); out.push(r.html); i = r.i; continue;
    }
    const buf = [l]; i++;
    while (i < lines.length && lines[i].trim() && !reHead.test(lines[i]) && !reUl.test(lines[i]) && !reOl.test(lines[i]) && !/^(```|>|\|)/.test(lines[i]) && !reNumPara.test(lines[i])) buf.push(lines[i++]);
    out.push(`<p>${inline(buf.join(' '))}</p>`);
  }
  return { html: out.join('\n'), title, toc };
}
