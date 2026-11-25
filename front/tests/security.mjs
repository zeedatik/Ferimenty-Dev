// ENT-3 (destino: front). Con un DOM mínimo que registra lo que se le asigna se demuestra que el
// texto de usuario o del LLM entra solo como nodo de texto/`textContent`, que `on*` solo acepta
// funciones y que ninguna URL ejecutable llega a href/src. `node front/tests/security.mjs`.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const FRONT = join(dirname(fileURLToPath(import.meta.url)), "..");
let fallos = 0;
const ok = (c, m) => { console.log((c ? "  ok: " : "  FALLO: ") + m); if (!c) fallos++; };

// ---- DOM mínimo: cada asignación queda registrada; nada se interpreta como HTML ----
class Nodo { constructor() { this.hijos = []; this.attrs = {}; this.eventos = []; this.dataset = {}; this.className = ""; } }
class Texto extends Nodo { constructor(t) { super(); this.texto = String(t); } }
class Elemento extends Nodo {
  constructor(tag) { super(); this.tag = tag; this._text = null; this.htmlAsignado = false; }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  addEventListener(t, f) { this.eventos.push([t, f]); }
  append(...n) { this.hijos.push(...n); }
  set textContent(v) { this._text = String(v); this.hijos = []; }
  get textContent() { return this._text; }
  set innerHTML(_) { this.htmlAsignado = true; }
  get firstChild() { return this.hijos[0]; }
  removeChild(n) { this.hijos = this.hijos.filter((x) => x !== n); }
}
globalThis.Node = Nodo;
globalThis.document = {
  readyState: "complete", documentElement: { dataset: {} }, querySelector: () => null,
  createElement: (t) => new Elemento(t), createElementNS: (_, t) => new Elemento(t),
  createTextNode: (t) => new Texto(t),
};
const { h, anexar, aviso, urlSegura } = await import(join(FRONT, "js/nucleo/dom.js"));

const CARGAS = [
  "<script>alert(1)</script>",
  "\"><img src=x onerror=alert(1)>",
  "</svg><script>alert(1)</script>",
  "'; DROP TABLE projects;--",
  "../../etc/passwd",
  "%2e%2e%2f",
  "{\\an8\\fs500}",
  "$(touch /tmp/x); rm -rf /",
  "file:///etc/passwd",
  "javascript:alert(1)",
  "‮txet‬",
  "a\0b",
  "x".repeat(100_000),
];

for (const carga of CARGAS) {
  const el = h("p", { class: "x" }, carga, h("span", { text: carga }), [carga, null, false]);
  const nodos = el.hijos.filter((n) => n instanceof Texto);
  ok(nodos.length === 2 && nodos.every((n) => n.texto === carga), `texto como nodo de texto, no marcado: ${JSON.stringify(carga.slice(0, 30))}`);
  ok(el.hijos.find((n) => n.tag === "span")?._text === carga && !el.htmlAsignado, "props.text usa textContent");
  ok(!JSON.stringify(Object.keys(el.attrs)).includes("on"), "sin atributos on*");
}

// on* solo como función; como texto se descarta
const ev = h("button", { onclick: "alert(1)", onmouseover: "alert(1)", onerror: "x" });
ok(Object.keys(ev.attrs).length === 0 && ev.eventos.length === 0, "on* con texto se descarta");
const fn = h("button", { onclick: () => 1 });
ok(fn.eventos.length === 1 && fn.eventos[0][0] === "click" && !("onclick" in fn.attrs), "on* con función registra un listener");

// URLs: se aceptan las propias; las ejecutables o externas raras se descartan
const MALAS = ["javascript:alert(1)", " JaVaScRiPt:alert(1)", "java\tscript:alert(1)", "data:text/html,<script>1</script>", "file:///etc/passwd", "vbscript:x", "//evil.example/x", "\u0001javascript:1"];
const BUENAS = ["/media/proyectos/p1/png/s01.png", "/proyecto.html?id=abc", "#nombre", "https://ferimenty.com/x", "./a.png", "archivo.png", "?q=1"];
for (const url of MALAS) {
  for (const attr of ["href", "src", "formaction", "xlink:href"]) {
    ok(!(attr in h("a", { [attr]: url }).attrs), `${attr}=${JSON.stringify(url.slice(0, 24))} descartado`);
  }
}
for (const url of BUENAS) ok(h("a", { href: url }).attrs.href === url, `href=${url} se conserva`);
ok(urlSegura("/ok") && !urlSegura("javascript:1"), "urlSegura");

// avisos (mensajes de error del servidor) también por texto
const a = aviso("error", "<img src=x onerror=alert(1)>");
const p = a.hijos.find((n) => n.tag === "p");
ok(p.hijos[0] instanceof Texto && p.hijos[0].texto.startsWith("<img"), "los mensajes de error del servidor se muestran como texto");
ok(anexar(new Elemento("div"), ["<b>x</b>"]).hijos[0] instanceof Texto, "anexar usa nodos de texto");

// ---- ningún módulo asigna HTML ni compone URLs con datos sin codificar ----
const archivos = [];
(function recorre(d) { for (const n of readdirSync(d)) { const p = join(d, n); statSync(p).isDirectory() ? recorre(p) : archivos.push(p); } })(join(FRONT, "js"));
for (const f of archivos) {
  const s = readFileSync(f, "utf8"); const rel = relative(FRONT, f);
  ok(!/\.(inner|outer)HTML|insertAdjacentHTML|document\.write|\.srcdoc\s*=|\beval\s*\(|new Function\s*\(/.test(s), `${rel}: sin API que interprete HTML o código`);
  // Todo ${...} dentro de una URL del front con datos del proyecto va por encodeURIComponent.
  for (const m of s.matchAll(/`[^`]*(?:proyecto\.html|editor\.html)\?id=\$\{([^}]*)\}[^`]*`/g)) {
    ok(/encodeURIComponent\(/.test(m[1]), `${rel}: id codificado en la URL`);
  }
}
console.log(fallos ? `\n${fallos} fallo(s)` : "\nSeguridad del front correcta");
process.exit(fallos ? 1 : 0);
