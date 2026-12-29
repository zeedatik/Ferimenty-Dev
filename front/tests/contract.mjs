// Contrato front <-> API: cada llamada del front debe coincidir con una ruta de docs/14 §3.8.
//  1. Extrae la tabla de §3.8 de docs/14-plan-construccion-nucleo.md (metodo + ruta).
//  2. Extrae de front/js/nucleo/api.js cada req("METODO", `ruta`) y la compara (ignora la query).
//  3. Comprueba que ningun otro modulo llama a fetch/EventSource/XMLHttpRequest con rutas propias.
//  4. Comprueba que los enums de etapas de api.js coinciden con los de la tabla.
//  5. Comprueba la higiene CSP/XSS: sin innerHTML, eval, on* ni style en linea, ni scripts en linea.
//  6. Comprueba que los mocks implementan todas las rutas de la tabla que el front usa.
import { readFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const AQUI = dirname(fileURLToPath(import.meta.url));
const FRONT = join(AQUI, "..");
const RAIZ = join(FRONT, "..");
const DOC = join(RAIZ, "docs", "14-plan-construccion-nucleo.md");
let fallos = 0;
const ok = (c, m) => { console.log((c ? "  ok: " : "  FALLO: ") + m); if (!c) fallos++; };

// ---------- 1. tabla 3.8 ----------
const doc = readFileSync(DOC, "utf8");
const ini = doc.indexOf("### 3.8 API HTTP");
const fin = doc.indexOf("`PipelineStatus` (usado por", ini);
if (ini < 0 || fin < 0) { console.error("No se encontro la seccion 3.8 en docs/14"); process.exit(2); }
const seccion = doc.slice(ini, fin);

const normaliza = (ruta) => ruta.replace(/\$\{[^}]*\}/g, "{}").split("?")[0].replace(/\{[A-Za-z_]+\}/g, "{}");
const contrato = new Map(); // "METODO ruta" -> {enums}
const enumsDoc = {};
let previa = "";
for (const linea of seccion.split("\n")) {
  if (!linea.startsWith("|") || /^\|[\s-|]+\|$/.test(linea) || linea.includes("Método y ruta")) continue;
  const mc = /^\|\s*((?:`[^`]*`(?:,\s*)?)+)\s*\|/.exec(linea);
  if (!mc) continue;
  const celda = mc[1].trim().replace(/`/g, "");
  // celdas con varias rutas separadas por ", " y metodos agrupados con "/"
  const partes = celda.split(/,\s+(?=(?:(?:GET|POST|PUT|PATCH|DELETE)\s+)?\.{0,3}\/)/);
  for (let parte of partes) {
    let metodos = ["GET"], ruta = parte.trim();
    const m = /^((?:GET|POST|PUT|PATCH|DELETE)(?:\/(?:GET|POST|PUT|PATCH|DELETE))*)\s+(.*)$/.exec(ruta);
    if (m) { metodos = m[1].split("/"); ruta = m[2]; }
    if (ruta.startsWith("...")) { const resto = ruta.slice(3); const seg = resto.split("/")[1]; ruta = previa.slice(0, previa.indexOf("/" + seg)) + resto; }
    if (!m && !parte.trim().startsWith("...")) metodos = ["GET"];
    previa = ruta;
    // alternativas {a,b,c} o {a|b|c} -> enum
    const alt = /\{([A-Za-z_]+(?:[,|][A-Za-z_.]+)+)(?:,\.\.\.)?\}/.exec(ruta);
    let patron = ruta;
    if (alt) { const nombres = alt[1].split(/[,|]/); enumsDoc[ruta.slice(0, ruta.indexOf(alt[0]))] = nombres; patron = ruta.replace(alt[0], "{}"); }
    for (const metodo of metodos) contrato.set(`${metodo} ${normaliza(patron)}`, ruta);
  }
}
ok(contrato.size >= 25, `tabla 3.8 leida: ${contrato.size} rutas`);

// ---------- 2. llamadas req(...) de api.js ----------
const apiSrc = readFileSync(join(FRONT, "js/nucleo/api.js"), "utf8");
const llamadas = [...apiSrc.matchAll(/req\(\s*"(GET|POST|PUT|PATCH|DELETE)"\s*,\s*(`[^`]*`|"[^"]*")/g)].map((m) => ({ metodo: m[1], ruta: m[2].slice(1, -1) }));
ok(llamadas.length >= 25, `api.js: ${llamadas.length} llamadas a req()`);
const usadas = new Set();
for (const { metodo, ruta } of llamadas) {
  const clave = `${metodo} ${normaliza(ruta)}`;
  usadas.add(clave);
  ok(contrato.has(clave), `${metodo} ${ruta.split("?")[0]} esta en docs/14 §3.8`);
}
// rutas fuera de req(): SSE y medios
for (const [nombre, patron] of [["eventosUrl", /eventosUrl\s*=\s*\(id\)\s*=>\s*`([^`]*)`/], ["mediaUrl", /return\s+`(\/media\/[^`]*)`/]]) {
  const m = patron.exec(apiSrc);
  const ruta = m ? m[1].replace(/\$\{q\}/, "") : "";
  ok(!!m && contrato.has(`GET ${normaliza(ruta)}`), `${nombre}: GET ${ruta.split("?")[0]} esta en docs/14 §3.8`);
  if (m) usadas.add(`GET ${normaliza(ruta)}`);
}
// el prefijo estatico: hrefs a paginas de front (/, /proyecto.html, /editor.html) son los estaticos de la tabla

// ---------- 3. nadie mas habla con la red ----------
const archivos = [];
(function recorre(d) { for (const n of readdirSync(d)) { const p = join(d, n); if (statSync(p).isDirectory()) { if (["node_modules", "out"].includes(n)) continue; recorre(p); } else archivos.push(p); } })(join(FRONT, "js"));
let fuera = 0;
for (const f of archivos) {
  const s = readFileSync(f, "utf8"); const rel = relative(FRONT, f);
  const fetches = (s.match(/\bfetch\s*\(/g) || []).length;
  if (rel === "js/nucleo/api.js") ok(fetches === 1, "api.js tiene un unico fetch (dentro de req)");
  else if (fetches) { fuera++; ok(false, `${rel} llama a fetch fuera de api.js`); }
  if (rel !== "js/nucleo/sse.js" && /new EventSource/.test(s)) { fuera++; ok(false, `${rel} abre EventSource fuera de sse.js`); }
  if (/XMLHttpRequest|navigator\.sendBeacon|new WebSocket/.test(s)) { fuera++; ok(false, `${rel} usa otro transporte de red`); }
  const rutasLiterales = s.match(/["'`]\/api\/[^"'`]*["'`]/g) || [];
  if (rel !== "js/nucleo/api.js" && rutasLiterales.length) { fuera++; ok(false, `${rel} contiene rutas /api literales: ${rutasLiterales[0]}`); }
}
if (!fuera) ok(true, "ningun modulo fuera de api.js llama a la red ni escribe rutas /api");
const sse = readFileSync(join(FRONT, "js/nucleo/sse.js"), "utf8");
ok(/eventosUrl\(id\)/.test(sse) && /progreso\(id,/.test(sse), "sse.js usa eventosUrl() y progreso() de api.js");

// ---------- 4. enums ----------
const api = await import(join(FRONT, "js/nucleo/api.js"));
const dEtapas = enumsDoc["/api/proyectos/{id}/etapas/"] || [];
ok(JSON.stringify(api.ETAPAS) === JSON.stringify(dEtapas.filter((x) => x !== "...")), `ETAPAS de api.js = etapas de la tabla (${api.ETAPAS.join(", ")})`);
const doc2 = /\{desde:"([^}]*)"\}/.exec(seccion);
ok(!!doc2 && JSON.stringify(api.REABRIR_DESDE) === JSON.stringify(doc2[1].split(/"\|"/)), `REABRIR_DESDE = desde de /reabrir (${api.REABRIR_DESDE.join(", ")})`);
const dMedia = enumsDoc["/media/proyectos/{id}/"] || [];
ok(JSON.stringify(api.TIPOS_MEDIA) === JSON.stringify(dMedia), "TIPOS_MEDIA coincide con la ruta de medios");
ok(api.mediaUrl("p", "publicacion", "portada.png", "1") === "/media/proyectos/p/publicacion/portada.png?t=1", "URL de la portada del kit de publicación");
let tipoRechazado = false;
try { api.mediaUrl("p", "desconocido", "portada.png"); } catch (error) { tipoRechazado = /tipo de medio desconocido/.test(error.message); }
ok(tipoRechazado, "mediaUrl rechaza tipos de medio desconocidos");

// ---------- 5. higiene CSP / XSS ----------
const htmls = readdirSync(FRONT).filter((n) => n.endsWith(".html")).map((n) => join(FRONT, n));
const prohibidos = [[/\.innerHTML|\.outerHTML|insertAdjacentHTML|document\.write|\beval\s*\(|new Function\s*\(/, "innerHTML/eval/document.write"], [/setAttribute\(\s*["']style["']/, "atributo style desde JS"]];
for (const f of archivos) { const s = readFileSync(f, "utf8"); for (const [re, nombre] of prohibidos) if (re.test(s)) ok(false, `${relative(FRONT, f)} usa ${nombre}`); }
ok(!archivos.some((f) => prohibidos.some(([re]) => re.test(readFileSync(f, "utf8")))), "JS sin innerHTML, insertAdjacentHTML, document.write, eval ni new Function");
for (const f of htmls) {
  const s = readFileSync(f, "utf8"); const n = relative(FRONT, f);
  ok(!/<script(?![^>]*\bsrc=)[^>]*>/i.test(s), `${n}: sin scripts en linea`);
  ok(!/\son[a-z]+\s*=\s*["']/i.test(s) && !/\sstyle\s*=/i.test(s), `${n}: sin manejadores on* ni style en linea`);
  ok(!/https?:\/\/(?!www\.w3\.org)/.test(s.replace(/<meta[^>]*Content-Security-Policy[^>]*>/i, "")), `${n}: sin recursos de terceros`);
}
const css = readFileSync(join(FRONT, "css/app.css"), "utf8");
ok(!/box-shadow\s*:[^;]*(?<!inset )\d+px/.test(css) && !/gradient\(/.test(css), "app.css sin sombras ni degradados");
ok(!/#[0-9a-fA-F]{3,8}\b/.test(css.replace(/\/\*[\s\S]*?\*\//g, "")), "app.css no define colores propios (solo tokens)");
ok(/prefers-reduced-motion:\s*reduce/.test(css), "app.css respeta prefers-reduced-motion");

// ---------- 6. los mocks cubren lo que el front usa ----------
const mock = readFileSync(join(FRONT, "mocks/server.mjs"), "utf8");
const claves = ["salud", "sistema", "presets-estilo", "tonos-guion", "restricciones-guion", "voces", "trabajos", "estado", "eventos", "progreso", "renders", "exportaciones", "etapas", "correr-automatico", "cancelar", "aprobar", "reabrir", "reordenar", "regenerar-imagen", "regenerar-audio", "escenas", "validar", "spec", "memoria", "prompt", "rehacer", "narracion", "voz", "revertir"];
ok(claves.every((c) => mock.includes(`"${c}"`)), "mocks/server.mjs implementa todas las rutas que usa el front");

// ---------- 7. densidad de escenas (contrato v15): el espejo JS coincide con ferimenty_domain::logic::density ----------
const dens = await import(join(FRONT, "js/nucleo/densidad.js"));
ok(dens.nodosPorRitmo(60, 3) === 20 && dens.nodosPorRitmo(30, 4) === 8 && dens.nodosPorRitmo(30, 30) === 3 && dens.nodosPorRitmo(600, 1.5) === 200, "densidad: ritmo = round(duración / segundos) entre 3 y 200");
ok(JSON.stringify(dens.rangoAutomatico(60)) === "[8,24]" && JSON.stringify(dens.rangoAutomatico(30)) === "[4,12]", "densidad: rango automático coincide con el dominio");
ok(dens.resumenDensidad({ modo: "cantidad", nodos: 12 }, 60).texto === "≈ 12 imágenes, 1 cada 5 s.", "densidad: resultado esperado «≈ 12 imágenes, 1 cada 5 s»");
ok(dens.resumenDensidad({ modo: "cantidad", nodos: 60 }, 30).avisos.length === 1, "densidad: avisa si el ritmo no cabe en la voz");
ok(dens.resumenDensidad({ modo: "ritmo", segundos: 30 }, 40).avisos.length >= 1, "densidad: avisa si el ritmo da menos de 3 imágenes");
ok(JSON.stringify([5, 10].map(dens.rangoAutomatico)) === "[[1,2],[1,3]]", "densidad: un video breve va de 1 a 3 tomas");
const api1 = dens.densidadApi({ modo: "ritmo", segundos: 6 }, 60);
ok(api1.nodos_objetivo === 10 && api1.densidad.modo === "ritmo" && api1.densidad.segundos === 6, "densidad: el cuerpo de la API lleva modo y nodos resueltos");
ok(dens.etiquetaDensidad({ nodos_objetivo: 20 }, 60) === "20 PNG como máximo", "densidad: un proyecto v14 sin modo conserva su etiqueta");
const html = readFileSync(join(FRONT, "index.html"), "utf8");
ok(/id="f-nodos"[^>]*min="3"[^>]*max="200"/.test(html) && /name="densidad" value="ritmo"/.test(html) && /name="densidad" value="automatico"/.test(html), "index.html ofrece los tres modos y el rango 3 a 200");
const pipelineSrc = readFileSync(join(FRONT, "js/pantallas/pipeline.js"), "utf8");
ok(/data-clave/.test(pipelineSrc) && /mantener/.test(pipelineSrc) && /currentTime/.test(pipelineSrc), "resultado: el reproductor no se recrea al repintar (no se corta al volver a la app)");

console.log(fallos ? `\n${fallos} fallo(s)` : "\nContrato correcto");
process.exit(fallos ? 1 : 0);
