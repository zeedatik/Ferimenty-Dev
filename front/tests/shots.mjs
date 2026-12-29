// Pruebas de interfaz con Brave headless (CDP, sin dependencias): capturas a 390, 1100 y 1280 px,
// comprobacion de desborde horizontal, errores de consola/CSP y flujos clave contra los mocks.
// Uso: BASE=http://127.0.0.1:8799 BASE_VACIO=http://127.0.0.1:8798 OUT=front/tests/out node front/tests/shots.mjs
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, existsSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const BASE = process.env.BASE || "http://127.0.0.1:8799";
const BASE_VACIO = process.env.BASE_VACIO || "";
const PROYECTO_REAL = process.env.FERIMENTY_UI_PROJECT;
const OUT = process.env.OUT || "front/tests/out";
const BRAVE = process.env.BROWSER || "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser";
const ANCHOS = [390, 1100, 1280];
mkdirSync(OUT, { recursive: true });

const dormir = (ms) => new Promise((r) => setTimeout(r, ms));
const fallos = [];
const ok = (cond, msg) => { if (!cond) { fallos.push(msg); console.log("  FALLO:", msg); } else console.log("  ok:", msg); };

// ---------------------------------------------------------------- CDP minimo
async function lanzar() {
  const dir = mkdtempSync(join(tmpdir(), "fer-brave-"));
  const proc = spawn(BRAVE, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${dir}`, "--no-first-run", "--disable-gpu", "--hide-scrollbars", "--no-default-browser-check", "about:blank"], { stdio: "ignore" });
  const f = join(dir, "DevToolsActivePort");
  for (let i = 0; i < 100 && !existsSync(f); i++) await dormir(100);
  if (!existsSync(f)) throw new Error("Brave no arranco");
  const [puerto] = readFileSync(f, "utf8").split("\n");
  const v = await (await fetch(`http://127.0.0.1:${puerto}/json/version`)).json();
  const ws = new WebSocket(v.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  let n = 0; const pend = new Map(); const oyentes = [];
  ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && pend.has(d.id)) { const { r, j } = pend.get(d.id); pend.delete(d.id); d.error ? j(new Error(d.error.message)) : r(d.result); } else oyentes.forEach((o) => o(d)); };
  const send = (method, params = {}, sessionId) => new Promise((r, j) => { const id = ++n; pend.set(id, { r, j }); ws.send(JSON.stringify({ id, method, params, sessionId })); });
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  const s = (m, p) => send(m, p, sessionId);
  const consola = [];
  oyentes.push((d) => {
    if (d.sessionId !== sessionId) return;
    if (d.method === "Runtime.exceptionThrown") consola.push("excepcion: " + (d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text));
    if (d.method === "Runtime.consoleAPICalled" && d.params.type === "error") consola.push("console.error: " + d.params.args.map((a) => a.value ?? a.description).join(" "));
    if (d.method === "Log.entryAdded" && d.params.entry.level === "error") consola.push("log: " + d.params.entry.text + " " + (d.params.entry.url || ""));
  });
  await s("Page.enable"); await s("Runtime.enable"); await s("Log.enable");
  const evaluar = async (expr) => { const r = await s("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value; };
  return {
    s, evaluar, consola,
    async ancho(w, h = 900) { await s("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: 1, mobile: w < 600 }); },
    async ir(url) { await s("Page.navigate", { url }); await dormir(300); await this.esperar("document.readyState === 'complete'"); },
    async esperar(expr, ms = 8000) { const t = Date.now(); while (Date.now() - t < ms) { try { if (await evaluar(expr)) return true; } catch { /* aun cargando */ } await dormir(100); } throw new Error("tiempo agotado esperando: " + expr); },
    async clic(sel) { await evaluar(`document.querySelector(${JSON.stringify(sel)}).click()`); },
    async foto(nombre) {
      const m = await s("Page.getLayoutMetrics");
      const alto = Math.ceil(m.cssContentSize.height), ancho = Math.ceil(m.cssContentSize.width);
      const { data } = await s("Page.captureScreenshot", { format: "png", captureBeyondViewport: true, clip: { x: 0, y: 0, width: ancho, height: Math.min(alto, 6000), scale: 1 } });
      writeFileSync(join(OUT, nombre + ".png"), Buffer.from(data, "base64"));
    },
    cerrar() { try { ws.close(); } catch {} proc.kill(); },
  };
}

// Desborde horizontal: ancho del documento y elementos cuyo borde derecho sale de la ventana
// (se ignoran los que viven dentro de un contenedor con scroll propio, p. ej. la tira del editor).
const JS_DESBORDE = `(() => {
  const W = document.documentElement.clientWidth;
  const doc = Math.max(document.documentElement.scrollWidth, document.body.scrollWidth);
  const malos = [];
  for (const el of document.querySelectorAll('body *')) {
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.right <= W + 1) continue;
    let p = el.parentElement, dentro = false;
    while (p && p !== document.body) { const o = getComputedStyle(p).overflowX; if (o === 'auto' || o === 'scroll' || o === 'hidden') { dentro = true; break; } p = p.parentElement; }
    if (!dentro) malos.push(el.tagName.toLowerCase() + (el.className && typeof el.className === 'string' ? '.' + el.className.split(' ')[0] : ''));
  }
  return { W, doc, malos: malos.slice(0, 5) };
})()`;

async function revisar(b, nombre) {
  const r = await b.evaluar(JS_DESBORDE);
  ok(r.doc <= r.W && r.malos.length === 0, `${nombre}: sin desborde horizontal (documento ${r.doc}px / ventana ${r.W}px${r.malos.length ? ", sospechosos: " + r.malos.join(" ") : ""})`);
  const peque = await b.evaluar(`(() => { let n = 0; for (const el of document.querySelectorAll('body *')) { if (!el.childNodes.length) continue; const t = [...el.childNodes].some(c => c.nodeType === 3 && c.textContent.trim()); if (t && parseFloat(getComputedStyle(el).fontSize) < 14.9) n++; } return n; })()`);
  ok(peque === 0, `${nombre}: ningun texto menor de 15 px (${peque})`);
}

async function enTodosLosAnchos(b, nombre, url, listo, antes) {
  for (const w of ANCHOS) {
    await b.ancho(w);
    await b.ir(url);
    await b.esperar(listo);
    if (antes) await antes();
    await dormir(250);
    await b.foto(`${nombre}-${w}`);
    await revisar(b, `${nombre} @${w}`);
  }
}

const idPorNombre = async (nombre, base = BASE) => (await (await fetch(base + "/api/proyectos")).json()).find((p) => p.nombre.includes(nombre))?.id;
async function verificarApertura(b) {
  const id = await idPorNombre("La casa del lago");
  const url = BASE + "/proyecto.html?id=" + id;
  const { identifier } = await b.s("Page.addScriptToEvaluateOnNewDocument", { source: `{
    const get = window.fetch;
    window.reintentos = 0;
    window.fetch = (ruta, init) => {
      if (ruta === "/api/configuracion/idioma") return new Promise((_,reject) => init.signal.addEventListener("abort", () => reject(init.signal.reason)));
      if (ruta.endsWith("/renders") && window.reintentos++ === 0) return Promise.resolve(new Response("", {status: 503}));
      return get(ruta,init);
    };
  }` });
  try {
    await b.ancho(1100);
    await b.ir(url);
    await b.esperar("document.querySelector('video') && window.reintentos >= 2", 12000);
    ok(await b.evaluar("document.querySelector('#actualizar-proyecto').href === location.href"), "Actualizar conserva el proyecto al fallar la red");
    await b.evaluar("[...document.querySelectorAll('button')].find(x => x.textContent.includes('Ver video final')).click()");
    ok(await b.evaluar("document.activeElement.id === 'h-resultado' && getComputedStyle(document.activeElement).outlineStyle === 'none'"), "El salto lleva el foco a Resultado sin recuadro");
    await dormir(600);
    await b.foto("resultado-sin-recuadro");
    await b.s("Page.removeScriptToEvaluateOnNewDocument", { identifier });
    await b.clic("#actualizar-proyecto");
    await b.esperar("!window.reintentos && document.querySelector('video')");
    ok(await b.evaluar("location.href === " + JSON.stringify(url)), "Actualizar recarga el video sin ensamblar");
  } finally {
    await b.s("Page.removeScriptToEvaluateOnNewDocument", { identifier }).catch(() => {});
  }
}


// ---------------------------------------------------------------- escenarios
async function verificarReal(b) {
  const proyecto = encodeURIComponent(PROYECTO_REAL);
  await enTodosLosAnchos(b, "01-proyectos", `${BASE}/`, "document.querySelector('.project') && !document.querySelector('.skeleton')");
  ok(await b.evaluar("document.querySelector('#salud .tools')?.textContent.includes('fuera de este perfil')"), "las herramientas simuladas figuran fuera del perfil");
  await enTodosLosAnchos(b, "02-nuevo", `${BASE}/`, "document.querySelector('#btn-nuevo')", async () => {
    await b.clic("#btn-nuevo");
    await b.esperar("document.querySelector('#f-tonos input') && document.querySelector('#f-voz option')");
    ok(await b.evaluar("document.querySelector('#f-esfuerzo').value === 'low'"), "el esfuerzo rápido es el predeterminado");
    ok(await b.evaluar("document.querySelector('#f-motor').value === 'static_png'"), "el motor de render predeterminado es imagen estática");
  });
  await enTodosLosAnchos(b, "03-proyecto-video", `${BASE}/proyecto.html?id=${proyecto}`, "document.querySelectorAll('.stage--hecha').length === 5 && document.querySelector('a[download]')");
  await b.esperar("document.querySelector('video')?.readyState >= 1");
  ok(true, "MP4 servido por Ferimenty");
  await enTodosLosAnchos(b, "04-editor", `${BASE}/editor.html?id=${proyecto}`, "document.querySelector('.thumb') && document.querySelector('.viewer img')?.naturalWidth > 0 && document.querySelector('#spec-json')");
  await b.ancho(1100);
  await b.ir(`${BASE}/proyecto.html?id=${proyecto}`);
  await b.esperar("document.querySelector('#btn-exportar-formatos')");
  ok(await b.evaluar(`(() => {
    const exportaciones = document.querySelector('#btn-exportar-formatos').closest('section');
    return exportaciones.previousElementSibling?.classList.contains('result-video') &&
      exportaciones.nextElementSibling?.classList.contains('pngs') &&
      exportaciones.previousElementSibling.querySelector('a[download]').textContent.includes('MP4 maestro');
  })()`), "las exportaciones están junto al reproductor y el maestro tiene su propia descarga");
  for (const subtitulos of [true, false]) {
    await b.esperar("document.querySelector('#btn-exportar-formatos')?.disabled === false");
    await b.clic("#btn-exportar-formatos");
    await b.esperar("document.querySelector('dialog[open] #titulo-exportacion')");
    ok(await b.evaluar("document.querySelector('#f-export-subs').checked"), "la exportación hereda los subtítulos del proyecto");
    await b.evaluar(`[...document.querySelectorAll("dialog[open] [data-aspecto]")].forEach((input) => {
      input.checked = input.dataset.aspecto === "1:1";
    })`);
    if (!subtitulos) await b.clic("#f-export-subs");
    await b.clic('dialog[open] button[type="submit"]');
    const etiqueta = subtitulos ? "Con subtítulos" : "Sin subtítulos";
    await b.esperar(`[...document.querySelectorAll('a[download^="export_1080x1080_"]')].some((a) =>
      a.textContent.includes(${JSON.stringify(etiqueta)}) && a.getAttribute("href").startsWith("/media/proyectos/"))`);
  }
  ok(await b.evaluar(`document.querySelectorAll('a[download^="export_1080x1080_"]').length === 2`),
    "la interfaz lista ambas descargas cuadradas y distingue sus subtítulos");
  await b.foto("05-exportaciones-1100");

  await b.ir(`${BASE}/`);
  await b.clic("#btn-nuevo");
  await b.esperar("document.querySelector('#f-estilo option')");
  await b.clic('input[name="modo-formato"][value="exacto"]');
  await b.evaluar(`(() => {
    document.querySelector("#f-nombre").value = "Lienzo exacto desde el navegador";
    document.querySelector("#f-prompt").value = "Una prueba de la resolución de las escenas.";
    const aspecto = document.querySelector("#f-aspecto");
    aspecto.value = "4:5";
    aspecto.dispatchEvent(new Event("change"));
    document.querySelector("#f-ancho").value = "320";
    document.querySelector("#f-alto").value = "400";
  })()`);
  await b.evaluar("document.querySelector('#f-formato-exacto').scrollIntoView({block: 'center'})");
  await b.foto("06-formato-exacto-1100");
  await b.clic("#btn-crear");
  await b.esperar("location.pathname === '/proyecto.html'");
  const exacto = new URL(await b.evaluar("location.href")).searchParams.get("id");
  const settings = (await (await fetch(`${BASE}/api/proyectos/${exacto}`)).json()).ajustes;
  ok(settings.estilo.aspecto === "4:5" && settings.estilo.resolucion.ancho === 320 && settings.estilo.resolucion.alto === 400,
    "el alta conserva el lienzo exacto de 320×400");
  ok(b.consola.length === 0, "sin errores de consola ni violaciones de CSP" + (b.consola.length ? ": " + b.consola.slice(0, 3).join(" | ") : ""));
}

// Recorrido del primer arranque (mocks con /__mock/arranque): una pasada por ancho; la primera descarga el modelo, las demás lo saltan.
const hookCuenta = (q) => fetch(`${BASE}/__mock/cuenta?${q}`).then((r) => r.json());
const hook = (q) => fetch(`${BASE}/__mock/arranque?${q}`).then((r) => r.json());
const botonTexto = (t) => `[...document.querySelectorAll('#paso button, #paso a')].find((x) => x.textContent.includes(${JSON.stringify(t)}))`;
const clicTexto = (b, t) => b.evaluar(`${botonTexto(t)}.click()`);
const hayTexto = (t) => `${botonTexto(t)} !== undefined`;
const tituloPaso = (n) => `document.querySelector('#paso-titulo')?.textContent.startsWith('Paso ${n} de 7')`;

async function recorrido(b, w, descargarModelo, tema, cuenta) {
  const n = `${w}px ${descargarModelo ? "con modelo" : "saltando el modelo"}`;
  console.log(`Primer arranque @${w} (${descargarModelo ? "descarga el modelo" : "salta el modelo"})`);
  await hook("modo=primer&espacio_gib=2&ollama=no_instalado");
  if (cuenta === "sin_conexion") await hookCuenta("estado=sin_decidir&sin_conexion=1");
  await b.ancho(w);
  await b.ir(`${BASE}/arranque.html`);
  await b.evaluar(`localStorage.setItem('ferimenty.tema', '${tema}')`);
  await b.ir(`${BASE}/arranque.html`);
  await b.esperar("document.querySelector('#acepto')");
  const f = (nombre) => b.foto(`11-arranque-${nombre}-${w}`);

  // 1: no deja avanzar sin aceptar
  ok(await b.evaluar("document.querySelector('#btn-aceptar').disabled"), `${n}: sin aceptar, el botón de continuar está desactivado`);
  await b.evaluar("document.querySelector('#btn-aceptar').click()");
  await dormir(200);
  ok(await b.evaluar(tituloPaso(1)), `${n}: sin aceptar no se pasa del paso 1`);
  ok(await b.evaluar("[...document.querySelectorAll('#paso a')].map((a) => a.getAttribute('href')).join() === '/legal/acuerdo-de-usuario.html,/legal/terminos-y-condiciones.html,/legal/aviso-de-privacidad.html,/legal/en/'"), `${n}: enlaces a los tres documentos legales (y a la traducción)`);
  await f("1-bienvenida"); await revisar(b, `arranque 1 @${w}`);
  await b.clic("#acepto");
  ok(!(await b.evaluar("document.querySelector('#btn-aceptar').disabled")), `${n}: con la casilla marcada se puede continuar`);
  await b.clic("#btn-aceptar");
  await b.esperar(tituloPaso(2));
  ok(await b.evaluar("document.activeElement.id === 'paso-titulo'"), `${n}: el foco pasa al título del nuevo paso`);
  ok(await b.evaluar("document.querySelector('.steps__item[aria-current=step]').textContent.includes('2.')"), `${n}: la barra de pasos marca el paso actual`);
  ok(await b.evaluar("document.querySelectorAll('.steps__item').length === 7 && document.querySelector('.steps__item[aria-current=step]').textContent.includes('Tu cuenta')"), `${n}: la barra tiene 7 pasos y el 2 es «Tu cuenta»`);

  // 2: tu cuenta (opcional, nunca bloquea)
  await b.esperar("document.querySelector('#btn-iniciar-sesion') && document.querySelector('#btn-sin-cuenta')");
  ok(await b.evaluar("!document.querySelector('#paso input[type=password], #paso input[type=email], #paso input[type=text], #paso input[type=number]')"), `${n}: el paso de cuenta no pide contraseña ni datos de pago`);
  if (cuenta === "sin_conexion") {
    await b.esperar("/No pudimos conectar con Ferimenty ahora/.test(document.querySelector('#paso').textContent)");
    await f("2-cuenta-sin-conexion"); await revisar(b, `arranque 2 sin conexión @${w}`);
    await b.clic("#btn-iniciar-sesion");
    await b.esperar("/Intentar de nuevo/.test(document.querySelector('#paso').textContent)");
    ok(await b.evaluar("/Puedes continuar sin cuenta y vincularla después/.test(document.querySelector('#paso').textContent) && !!document.querySelector('#btn-sin-cuenta')"), `${n}: sin conexión se explica con amabilidad y se puede continuar sin cuenta`);
    await f("2-cuenta-sin-conexion-error"); await revisar(b, `arranque 2 sin conexión error @${w}`);
  } else if (cuenta === "iniciar") {
    await f("2-cuenta"); await revisar(b, `arranque 2 cuenta @${w}`);
    await b.clic("#btn-iniciar-sesion");
    await b.esperar("document.querySelector('#vinculo-codigo')");
    ok(await b.evaluar("document.querySelector('#vinculo-codigo').textContent.includes('ABCD-EFGH') && /Abrimos tu navegador/.test(document.querySelector('#paso').textContent)"), `${n}: se muestra el código y qué hacer`);
    ok(await b.evaluar("(() => { const a = document.querySelector('#btn-abrir-de-nuevo'); return a && a.getAttribute('href') === 'https://ferimenty.com/activar/?codigo=ABCD-EFGH' && a.target === '_blank' && a.rel.includes('noopener'); })()"), `${n}: «Abrir de nuevo» es un enlace https que sale a otra pestaña`);
    ok(await b.evaluar("/\\d+:\\d\\d/.test(document.querySelector('#vinculo-resta').textContent)"), `${n}: hay cuenta regresiva`);
    ok(await b.evaluar("document.activeElement.id === 'vinculo-panel'"), `${n}: el foco pasa al código`);
    await f("2-cuenta-codigo"); await revisar(b, `arranque 2 código @${w}`);
    await b.esperar("/Cuenta vinculada: persona@ejemplo.com/.test(document.querySelector('#paso').textContent) && document.querySelector('#btn-cuenta-sig')", 15000);
    ok((await (await fetch(`${BASE}/api/cuenta`)).json()).estado === "vinculada", `${n}: al terminar en el navegador la cuenta queda vinculada y se muestra el correo`);
    await f("2-cuenta-vinculada"); await revisar(b, `arranque 2 vinculada @${w}`);
    await b.clic("#btn-cuenta-sig");
  } else {
    await f("2-cuenta"); await revisar(b, `arranque 2 cuenta @${w}`);
  }
  if (cuenta !== "iniciar") {
    await b.clic("#btn-sin-cuenta");
    await b.esperar(tituloPaso(3));
    const c = await (await fetch(`${BASE}/api/cuenta`)).json();
    ok(c.estado === "invitado" && c.decidido === true && c.cuota.limite === 1, `${n}: continuar sin cuenta lo deja invitado con 1 video al día (estado ${c.estado})`);
  }
  await b.esperar(tituloPaso(3));
  ok(await b.evaluar("document.querySelector('.steps__item[aria-current=step]').textContent.includes('3.')"), `${n}: tras la cuenta sigue «Tu equipo»`);

  // 2: equipo y espacio insuficiente
  await b.esperar("document.querySelector('#recomendacion')");
  ok(await b.evaluar("/te faltan/.test(document.querySelector('#paso').textContent)"), `${n}: avisa cuando el espacio no alcanza`);
  await f("2-equipo"); await revisar(b, `arranque 2 @${w}`);
  await b.clic("#btn-equipo-sig");
  await b.esperar(tituloPaso(4));

  // 3: voz obligatoria, sin saltar
  ok(await b.evaluar("!document.querySelector('#btn-voz-descargar')"), `${n}: con poco espacio no se ofrece descargar la voz`);
  ok(await b.evaluar("!/saltar|omitir|ahora no|después|despues/i.test([...document.querySelectorAll('#paso button, #paso a')].map((x) => x.textContent).join('|'))"), `${n}: la voz no tiene botón de saltar`);
  ok(await b.evaluar("/Sin esto no se puede continuar/.test(document.querySelector('#paso').textContent) && document.querySelector('#btn-voz-sig').disabled"), `${n}: la voz dice que es obligatoria y no deja continuar`);
  await f("3-voz-sin-espacio"); await revisar(b, `arranque 3 sin espacio @${w}`);
  await hook("espacio_gib=180");
  await clicTexto(b, "Volver a medir");
  await b.esperar("document.querySelector('#btn-voz-descargar')");
  await f("3-voz");
  await b.clic("#btn-voz-descargar");
  await b.esperar("document.querySelector('progress.bar')");
  ok(await b.evaluar("document.querySelector('#btn-voz-cancelar') !== null && !!document.querySelector('progress.bar').getAttribute('aria-label')"), `${n}: la descarga muestra progreso con nombre accesible y se puede cancelar`);
  // el mock corta la primera descarga a la mitad
  await b.esperar(hayTexto("Reintentar la descarga"), 20000);
  ok(await b.evaluar("document.querySelector('#paso [role=alert]') !== null"), `${n}: el error de descarga se anuncia`);
  await f("3-voz-error"); await revisar(b, `arranque 3 error @${w}`);
  await clicTexto(b, "Reintentar la descarga");
  await b.esperar("document.querySelector('progress.bar')");
  await b.esperar("!document.querySelector('#btn-voz-sig').disabled", 30000);
  ok(true, `${n}: tras reintentar la voz queda lista y se puede continuar`);
  await b.clic("#btn-voz-sig");
  await b.esperar(tituloPaso(5));

  // 4: modelo local opcional
  ok(await b.evaluar("document.querySelector('#btn-modelo-saltar') !== null"), `${n}: el modelo local se puede saltar`);
  await b.esperar("document.querySelector('#enlace-ollama')");
  ok(await b.evaluar("document.querySelector('#enlace-ollama').getAttribute('href') === 'https://ollama.com/download' && document.querySelector('#enlace-ollama').rel.includes('noopener') && !document.querySelector('#btn-modelo-descargar')"), `${n}: sin Ollama se ofrece su página oficial en lugar de descargar`);
  await f("4-modelo-sin-ollama"); await revisar(b, `arranque 4 sin Ollama @${w}`);
  await hook("ollama=instalado");
  await b.esperar("document.querySelector('#btn-modelo-descargar')", 10000);
  ok(true, `${n}: al instalarse Ollama la pantalla lo detecta sola`);
  await f("4-modelo"); await revisar(b, `arranque 4 @${w}`);
  if (descargarModelo) {
    await b.clic("#btn-modelo-descargar");
    await b.esperar("document.querySelector('#btn-modelo-cancelar')");
    await f("4-modelo-progreso"); await revisar(b, `arranque 4 progreso @${w}`);
    await b.esperar("!document.querySelector('#btn-modelo-sig').disabled", 30000);
    ok(true, `${n}: el modelo local se descarga con progreso y deja continuar`);
    await b.clic("#btn-modelo-sig");
  } else {
    await b.clic("#btn-modelo-saltar");
    await b.esperar(tituloPaso(6));
    const e = await (await fetch(`${BASE}/api/arranque`)).json();
    ok(e.modelo_local.estado === "omitido", `${n}: saltar llama a /omitir (estado ${e.modelo_local.estado})`);
  }
  await b.esperar(tituloPaso(6));

  // 5: IA de pago
  await b.clic("#btn-conectar");
  await b.esperar("document.querySelector('#btn-reemplazar')");
  ok(await b.evaluar("/otra configuración/.test(document.querySelector('#paso').textContent)"), `${n}: si ya había una conexión distinta se explica y se ofrece reemplazarla`);
  await b.clic("#btn-reemplazar");
  await b.esperar("document.querySelector('.arranque__lista') && /Reinicia Codex/.test(document.querySelector('#paso').textContent)");
  ok(await b.evaluar("/Reinicia Codex/.test(document.querySelector('#paso').textContent) && /Claude Code: Ya estaba conectado/.test(document.querySelector('#paso').textContent) && /Claude Desktop: No pudimos conectarlo/.test(document.querySelector('#paso').textContent)"), `${n}: lista por cliente lo que pasó y pide reiniciar`);
  await f("5-ia"); await revisar(b, `arranque 5 @${w}`);
  await b.clic("#btn-ia-sig");
  await b.esperar(tituloPaso(7));

  // 6: listo -> Proyectos
  await b.esperar("document.querySelector('#btn-a-proyectos')");
  ok((await (await fetch(`${BASE}/api/arranque`)).json()).completo === true, `${n}: el arranque queda completo`);
  await f("6-listo"); await revisar(b, `arranque 6 @${w}`);
  await b.clic("#btn-a-proyectos");
  await b.esperar("location.pathname === '/' && document.querySelectorAll('.project').length >= 1");
  await dormir(600);
  ok(await b.evaluar("location.pathname === '/'"), `${n}: el estado final lleva a Proyectos sin volver al arranque`);
}

async function verificarArranque(b) {
  console.log("Primer arranque");
  await hook("modo=primer");
  await b.ancho(1100);
  await b.ir(`${BASE}/`);
  await b.esperar("location.pathname === '/arranque.html'");
  ok(true, "con el arranque incompleto, la pantalla principal redirige a /arranque.html");
  await recorrido(b, 390, true, "light", "iniciar");
  await recorrido(b, 1100, false, "light", "sin_cuenta");
  await recorrido(b, 1280, false, "dark", "sin_conexion");
  await hook("modo=completo");
  await b.evaluar("localStorage.setItem('ferimenty.tema', 'light')");
  await b.ir(`${BASE}/`);
  await b.esperar("document.querySelector('#enlace-repetir')");
  await dormir(500);
  ok(await b.evaluar("location.pathname === '/'"), "con el arranque completo no hay redirección");
  ok(await b.evaluar("document.querySelector('#enlace-repetir').getAttribute('href') === '/arranque.html?repetir=1'"), "hay un enlace «Repetir configuración inicial»");
  await b.ir(`${BASE}/arranque.html?repetir=1`);
  await b.esperar(tituloPaso(1));
  ok(await b.evaluar("document.querySelector('#acepto').checked"), "repetir la configuración empieza en el paso 1");
}

// Cuenta fuera del asistente: Configuración, cuota junto a «Nuevo proyecto» y el aviso de cuota agotada.
async function verificarCuenta(b) {
  console.log("Cuenta y Configuración");
  const cfg = `${BASE}/configuracion.html`;
  await hook("modo=completo");
  await hookCuenta("estado=invitado&usados=0");
  await b.evaluar("localStorage.setItem('ferimenty.tema', 'light')");
  // Proyectos: cuota de hoy
  await enTodosLosAnchos(b, "13-proyectos-cuota", `${BASE}/`, "document.querySelector('.project') && /Hoy te queda 1 video/.test(document.querySelector('#cuota-hoy').textContent)");
  ok(await b.evaluar("!document.querySelector('#cuota-hoy').hidden"), "Proyectos muestra «Hoy te queda 1 video» junto a Nuevo proyecto");
  await hookCuenta("estado=vinculada&plan=premium");
  await b.ir(`${BASE}/`);
  await b.esperar("document.querySelector('.project')");
  await dormir(500);
  ok(await b.evaluar("document.querySelector('#cuota-hoy').hidden"), "sin tope (Premium) no se muestra la cuota junto a Nuevo proyecto");
  await hookCuenta("estado=invitado&usados=0");

  // Configuración: invitado, iniciar sesión, vinculada, cerrar sesión
  await enTodosLosAnchos(b, "14-configuracion-invitado", cfg, "document.querySelector('#btn-iniciar-sesion') && document.querySelector('#btn-planes')");
  ok(await b.evaluar("/Usas Ferimenty sin cuenta/.test(document.querySelector('#cuenta-zona').textContent) && /Te queda 1 video hoy/.test(document.querySelector('#cuenta-zona').textContent)"), "Configuración dice que no hay cuenta y cuántos videos quedan");
  ok(await b.evaluar("!document.querySelector('#cuenta-zona input, #cuenta-zona form') && !document.querySelector('#btn-cerrar-sesion')"), "Configuración sin cuenta no tiene formularios ni «Cerrar sesión»");
  await b.ancho(390); await b.ir(cfg);
  await b.esperar("document.querySelector('#btn-iniciar-sesion')");
  await b.clic("#btn-iniciar-sesion");
  await b.esperar("document.querySelector('#vinculo-codigo')");
  ok(await b.evaluar("document.querySelector('#vinculo-codigo').textContent.includes('ABCD-EFGH')"), "Configuración: el flujo de iniciar sesión muestra el código");
  await dormir(250); await b.foto("14-configuracion-codigo-390"); await revisar(b, "configuración con código @390");
  await b.esperar("/Sesión iniciada: persona@ejemplo.com/.test(document.querySelector('#cuenta-zona').textContent) && document.querySelector('#btn-cerrar-sesion')", 15000);
  ok(await b.evaluar("/Te quedan 4 videos hoy/.test(document.querySelector('#cuenta-zona').textContent) && /Gratis/.test(document.querySelector('#cuenta-zona').textContent) && !!document.querySelector('#btn-administrar') && !!document.querySelector('#btn-planes')"), "al vincular se ve el correo, el plan, la cuota y los botones de administrar y planes");
  await dormir(250); await b.foto("14-configuracion-vinculada-390"); await revisar(b, "configuración vinculada @390");
  await enTodosLosAnchos(b, "14-configuracion-vinculada", cfg, "document.querySelector('#btn-cerrar-sesion')");
  // Administrar / planes
  await b.clic("#btn-planes");
  await b.esperar("/Abrimos tu navegador para ver los planes/.test(document.querySelector('#cuenta-zona').textContent)");
  ok(true, "«Ver planes» abre la web en el navegador del sistema y lo dice");
  await hookCuenta("navegador=0");
  await b.clic("#btn-administrar");
  await b.esperar("document.querySelector('#cuenta-zona a[href^=\"https://ferimenty.com/cuenta/\"]')");
  ok(await b.evaluar("(() => { const a = document.querySelector('#cuenta-zona a[href^=\"https://ferimenty.com/cuenta/\"]'); return a.target === '_blank' && a.rel.includes('noopener'); })()"), "si no se pudo abrir el navegador queda un enlace https de respaldo");
  await hookCuenta("navegador=1");
  // Cerrar sesión con confirmación
  await b.clic("#btn-cerrar-sesion");
  await b.esperar("document.querySelector('dialog[open]')");
  await b.foto("14-configuracion-confirmar-390");
  await b.evaluar("document.querySelector('dialog button[value=no]').click()");
  await dormir(300);
  ok((await (await fetch(`${BASE}/api/cuenta`)).json()).estado === "vinculada", "cancelar la confirmación no cierra la sesión");
  await b.clic("#btn-cerrar-sesion");
  await b.esperar("document.querySelector('dialog[open]')");
  await b.evaluar("document.querySelector('dialog button[value=ok]').click()");
  await b.esperar("/Usas Ferimenty sin cuenta/.test(document.querySelector('#cuenta-zona').textContent)");
  ok((await (await fetch(`${BASE}/api/cuenta`)).json()).estado === "invitado", "cerrar sesión vuelve a invitado");

  // Código vencido
  await hookCuenta("estado=invitado&expira=1");
  await b.ir(cfg);
  await b.esperar("document.querySelector('#btn-iniciar-sesion')");
  await b.clic("#btn-iniciar-sesion");
  await b.esperar("/El código venció/.test(document.querySelector('#cuenta-zona').textContent)", 15000);
  ok(await b.evaluar("[...document.querySelectorAll('#cuenta-zona button')].some((x) => x.textContent.includes('Intentar de nuevo'))"), "código vencido: se puede intentar de nuevo");
  await b.foto("14-configuracion-vencido-390"); await revisar(b, "configuración código vencido");

  // Sin conexión: mensaje amable, nada se bloquea
  await hookCuenta("estado=invitado&sin_conexion=1");
  await enTodosLosAnchos(b, "14-configuracion-sin-conexion", cfg, "/No pudimos conectar con Ferimenty ahora/.test(document.querySelector('#cuenta-zona').textContent)");
  await b.clic("#btn-iniciar-sesion");
  await b.esperar("/Intentar de nuevo/.test(document.querySelector('#cuenta-zona').textContent)");
  ok(await b.evaluar("/Puedes continuar sin cuenta y vincularla después/.test(document.querySelector('#cuenta-zona').textContent)"), "sin conexión: Configuración explica con amabilidad");
  await hookCuenta("estado=invitado&sin_conexion=0");

  // Cuota agotada al ensamblar
  await hookCuenta("estado=invitado&usados=1");
  await b.ancho(1100);
  await b.ir(`${BASE}/`);
  await b.esperar("/Hoy ya no te quedan videos/.test(document.querySelector('#cuota-hoy').textContent) && document.querySelector('#cuota-hoy button')");
  ok(true, "con la cuota agotada Proyectos lo dice y ofrece «Ver planes»");
  const idVideo = await idPorNombre("La casa del lago");
  await b.ir(`${BASE}/proyecto.html?id=${idVideo}`);
  await b.esperar("document.querySelector('[data-etapa=assemble] button:not([disabled])')");
  await b.evaluar("document.querySelector('[data-etapa=assemble] button').click()");
  await b.esperar("document.querySelector('#avisos [role=alert]') && /Ya usaste los videos de hoy/.test(document.querySelector('#avisos').textContent)");
  ok(await b.evaluar("[...document.querySelectorAll('#avisos button')].some((x) => x.textContent.includes('Ver planes'))"), "quota_exceeded al ensamblar: aviso entendible con «Ver planes»");
  ok(await b.evaluar("!/quota_exceeded|token/i.test(document.body.textContent)"), "el aviso no muestra el código técnico");
  await b.foto("15-cuota-agotada-1100");
  await hookCuenta("estado=invitado&usados=0");
}

async function verificarMocks(b) {
  console.log("Lista de proyectos");
  await enTodosLosAnchos(b, "01-proyectos", `${BASE}/`, "document.querySelectorAll('.project').length >= 3 && !document.querySelector('.skeleton')");
  ok(await b.evaluar("document.querySelector('#salud .status-line') !== null"), "estado del sistema visible");

  await b.clic("#tema-oscuro");
  ok(await b.evaluar("document.documentElement.dataset.theme === 'dark' && getComputedStyle(document.documentElement).colorScheme === 'dark' && document.querySelector('#tema-oscuro').getAttribute('aria-pressed') === 'true'"), "el selector aplica el tema oscuro");
  await enTodosLosAnchos(b, "01b-proyectos-oscuro", `${BASE}/`, "document.documentElement.dataset.theme === 'dark' && document.querySelector('.project')");
  const darkProject = await idPorNombre("La casa del lago");
  await b.ir(`${BASE}/proyecto.html?id=${darkProject}`);
  ok(await b.evaluar("document.documentElement.dataset.theme === 'dark' && !!document.querySelector('#tema-oscuro')"), "Proyecto conserva el tema y permite cambiarlo");
  await b.clic("#detalle-ajustes summary");
  ok(await b.evaluar("['Estilo visual', 'Voz de narración', 'Tono del guion', 'Motor de render', 'Rondas máximas'].every(label => document.querySelector('#detalle-ajustes dl').textContent.includes(label))"), "el detalle muestra opciones fijas y editables");
  await b.evaluar("[...document.querySelectorAll('#cabecera button')].find(b => b.textContent.includes('Editar detalles')).click()");
  await b.esperar("document.querySelector('dialog[open] #e-duracion')");
  ok(await b.evaluar("document.querySelector('#e-motor') && document.querySelector('#e-densidad') && document.querySelector('#e-rondas') && !document.querySelector('#e-estilo, #e-voz, #e-tono')"), "la edición expone los parámetros editables y conserva voz, tono y estilo");
  await b.foto("01c-ajustes-proyecto");
  await b.clic("#e-cancelar");

  await b.ir(`${BASE}/editor.html?id=${darkProject}`);
  ok(await b.evaluar("document.documentElement.dataset.theme === 'dark' && !!document.querySelector('#tema-oscuro')"), "Editor conserva el tema y permite cambiarlo");
  await b.clic("#tema-oscuro");
  await b.ir(`${BASE}/`);
  ok(await b.evaluar("document.documentElement.dataset.theme === 'light' && document.querySelector('#tema-oscuro').getAttribute('aria-pressed') === 'false'"), "el tema claro se conserva al volver a Proyectos");

  console.log("Nuevo proyecto (dialogo)");
  await enTodosLosAnchos(b, "02-nuevo", `${BASE}/`, "document.querySelector('#btn-nuevo')", async () => {
    await b.clic("#btn-nuevo");
    await b.esperar("document.querySelectorAll('#f-tonos input').length > 0");
  });

  console.log("Modos de IA, formato de voz y estilo propio");
  await b.ancho(1100); await b.ir(`${BASE}/`);
  await b.clic("#btn-nuevo"); await b.esperar("document.querySelectorAll('#f-tonos input').length > 0");
  ok(await b.evaluar("document.querySelector('input[name=modo-ia]:checked').value === 'hibrido' && document.querySelector('#f-estilo-propio').hidden"), "el modo híbrido es el predeterminado y no muestra el estilo propio");
  ok(await b.evaluar("document.querySelector('input[name=modo-voz]:checked').value === 'narrador'"), "el formato de voz predeterminado es un narrador");
  await b.clic("[data-ayuda=ayuda-optimizado]");
  ok(await b.evaluar("!document.querySelector('#ayuda-optimizado').hidden && document.querySelector('[data-ayuda=ayuda-optimizado]').getAttribute('aria-expanded') === 'true' && document.querySelector('#ayuda-optimizado').textContent.includes('SVG')"), "el «?» del modo optimizado abre su explicación");
  await b.clic("[data-ayuda=ayuda-optimizado]");
  ok(await b.evaluar("document.querySelector('#ayuda-optimizado').hidden"), "el «?» se cierra al pulsarlo otra vez");
  await b.clic("input[name=modo-ia][value=optimizado]");
  ok(await b.evaluar("!document.querySelector('#f-estilo-propio').hidden"), "el modo optimizado muestra el estilo propio");
  await b.clic("input[name=modo-ia][value=detallado]");
  ok(await b.evaluar("!document.querySelector('#f-estilo-propio').hidden"), "el modo detallado también lo muestra");
  await b.clic("input[name=modo-ia][value=hibrido]");
  ok(await b.evaluar("document.querySelector('#f-estilo-propio').hidden"), "volver al híbrido lo oculta");
  await b.clic("input[name=modo-ia][value=optimizado]");
  // Una imagen de referencia válida y una que no lo es.
  const png = pngReferencia;
  const rutaPng = resolve(OUT, "referencia-prueba.png"); writeFileSync(rutaPng, png);
  const rutaTxt = resolve(OUT, "no-es-imagen.txt"); writeFileSync(rutaTxt, "hola");
  const doc = await b.s("DOM.getDocument", {});
  const nodo = await b.s("DOM.querySelector", { nodeId: doc.root.nodeId, selector: "#f-estilo-archivos" });
  await b.s("DOM.setFileInputFiles", { nodeId: nodo.nodeId, files: [rutaPng, rutaTxt] });
  await b.esperar("document.querySelectorAll('#f-estilo-lista li').length >= 1");
  ok(await b.evaluar("document.querySelectorAll('#f-estilo-lista li').length === 1 && document.querySelector('#f-estilo-lista').textContent.includes('referencia-prueba.png')"), "se lista la imagen válida y se descarta la que no es imagen");
  ok(await b.evaluar("document.querySelector('#f-estilo-lista img').getAttribute('alt') === ''"), "la miniatura es decorativa (alt vacío) y el nombre va en el texto");
  await b.evaluar("document.querySelector('#f-estilo-texto').value = 'acuarela suave, trazos finos'; document.querySelector('#f-estilo-texto').dispatchEvent(new Event('input'))");
  await b.evaluar("document.querySelector('#f-estilo-propio').scrollIntoView({ block: 'center' })");
  const estiloFoto = await b.s("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(OUT, "02c-estilo-propio.png"), Buffer.from(estiloFoto.data, "base64"));
  await b.evaluar(`(() => { document.querySelector('#f-nombre').value = 'Con estilo propio'; document.querySelector('#f-prompt').value = 'Una idea con estilo.'; document.querySelector('input[name=modo-voz][value=personajes]').click(); })()`);
  // Sin elegir IA ni autorizar no se crea: se explica qué falta y no se navega.
  await b.clic("#btn-crear");
  await b.esperar("!document.querySelector('#f-ia-error').hidden");
  ok(await b.evaluar("location.pathname !== '/proyecto.html' && document.querySelector('#f-ia-error').textContent.includes('Elige qué IA')"), "el modo de pago pide elegir la IA antes de crear");
  await b.evaluar("(() => { const p = document.querySelector('#f-ia-proveedor'); p.value = 'Codex'; p.dispatchEvent(new Event('input')); })()");
  await b.clic("#btn-crear");
  await b.esperar("document.querySelector('#f-ia-error').textContent.includes('Autoriza')");
  ok(await b.evaluar("location.pathname !== '/proyecto.html'"), "sin autorización tampoco se crea");
  await b.clic("input[name=ia-ruta][value=cli]");
  ok(await b.evaluar("!document.querySelector('#f-ia-terminos-fila').hidden"), "la vía de línea de comandos pide confirmar los términos");
  await b.clic("input[name=ia-ruta][value=mcp]");
  ok(await b.evaluar("document.querySelector('#f-ia-terminos-fila').hidden"), "por MCP no pide los términos de la línea de comandos");
  await b.clic("#f-ia-consentimiento");
  await b.clic("#btn-crear");
  await b.esperar("location.pathname === '/proyecto.html'");
  const estiloId = new URL(await b.evaluar("location.href")).searchParams.get("id");
  const conEstilo = await (await fetch(`${BASE}/api/proyectos/${estiloId}`)).json();
  ok(conEstilo.ajustes.ia?.mode === "optimizado" && conEstilo.ajustes.ia?.style?.description === "acuarela suave, trazos finos", "el alta envía el modo de IA y la descripción del estilo");
  ok(conEstilo.ajustes.ia?.provider === "Codex" && conEstilo.ajustes.ia?.route === "mcp" && conEstilo.ajustes.ia?.third_party_consent === true, "el alta envía la IA elegida, la vía y la autorización");
  ok(conEstilo.ajustes.modo_voz === "personajes", "el alta envía el formato de voz elegido");

  await verificarParidad(b, png);

  console.log("Validacion y alta");
  await b.ancho(1100); await b.ir(`${BASE}/`);
  await b.clic("#btn-nuevo"); await b.esperar("document.querySelectorAll('#f-tonos input').length > 0");
  await b.clic("#btn-crear");
  await b.esperar("document.querySelector('#nuevo-errores [role=alert]')");
  ok(true, "campos vacios muestran el resumen de errores");
  await b.evaluar(`(() => { document.querySelector('#f-nombre').value = 'Proyecto de prueba e2e'; document.querySelector('#f-prompt').value = 'Una idea de prueba.'; document.querySelector('input[name=tono][value=humor]').click(); document.querySelector('#f-esfuerzo').value = 'medium'; document.querySelector('#f-esfuerzo').dispatchEvent(new Event('change')); document.querySelector('#f-motor').value = 'animated_html'; document.querySelector('#f-motor').dispatchEvent(new Event('change')); })()`);
  ok(await b.evaluar("document.querySelector('#f-motor-ayuda').textContent.includes('cerca del doble') && document.querySelector('#f-motor-ayuda').textContent.includes('Chromium')"), "el motor animado explica el costo en tiempo y los requisitos");
  await b.evaluar("document.querySelector('#f-motor').scrollIntoView({ block: 'center' })");
  const motor = await b.s("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(OUT, "02b-motor-animado.png"), Buffer.from(motor.data, "base64"));
  await b.clic("#btn-crear");
  await b.esperar("location.pathname === '/proyecto.html'");
  ok(true, "crear proyecto redirige a la pantalla del proyecto");
  const nuevoId = new URL(await b.evaluar("location.href")).searchParams.get("id");
  const creado = await (await fetch(`${BASE}/api/proyectos/${nuevoId}`)).json();
  ok(creado.ajustes.incluir_subtitulos === true && creado.ajustes.partes_video === 1 && creado.ajustes.tonos_guion.includes("humor") && creado.ajustes.voz.builtin, "el alta envia subtitulos, partes, voz y tonos");

  ok(creado.ajustes.render_engine === "animated_html", "el alta conserva el motor de render animado");
  ok(creado.ajustes.esfuerzo === "medium" && creado.ajustes.modo_guion === "thinking", "el alta conserva el esfuerzo del guion");
  ok(creado.ajustes.max_iteraciones_guion === 3 && creado.ajustes.umbral_aprobacion_guion === 7.5, "el esfuerzo medio propone 3 rondas y umbral 7,5");
  await b.esperar("[...document.querySelectorAll('#cabecera button')].some(b => b.textContent.includes('Editar detalles'))");
  await b.evaluar("[...document.querySelectorAll('#cabecera button')].find(b => b.textContent.includes('Editar detalles')).click()");
  await b.esperar("document.querySelector('dialog[open] #e-partes')");
  await b.evaluar("document.querySelector('#e-partes').value = '2'; document.querySelector('#e-subs').checked = false; document.querySelector('dialog[open] button[type=submit]').click()");
  await b.esperar("!document.querySelector('dialog[open]')");
  const editado = (await (await fetch(`${BASE}/api/proyectos/${nuevoId}`)).json()).ajustes;
  ok(editado.partes_video === 2 && !editado.incluir_subtitulos && editado.tonos_guion.includes("humor") && editado.voz.builtin === creado.ajustes.voz.builtin && editado.estilo.preset === creado.ajustes.estilo.preset, "la edición guarda los campos permitidos y conserva el estilo, la voz y el tono elegidos");

  console.log("Proyecto con video (estado ENSAMBLADO)");
  const idVideo = await idPorNombre("La casa del lago");
  await enTodosLosAnchos(b, "03-proyecto-video", `${BASE}/proyecto.html?id=${idVideo}`, "document.querySelectorAll('.stage').length === 5 && document.querySelector('.png-grid img')");
  ok(await b.evaluar("document.querySelector('video') && document.querySelector('a[download]')"), "video y descargas MP4/PNG presentes");

  console.log("Escenas para mejorar con tu IA");
  await b.ancho(1100); await b.ir(`${BASE}/proyecto.html?id=${idVideo}`);
  await b.esperar("document.querySelector('#seccion-mejorar') && !document.querySelector('#seccion-mejorar').hidden && document.querySelectorAll('#mejorar input[name=mejorar]').length > 0");
  ok(await b.evaluar("document.querySelector('#mejorar').textContent.includes('Tu IA de pago mejorará solo las escenas marcadas') && document.querySelector('#mejorar').textContent.includes('Todavía no hay una IA de pago vinculada')"), "la sección explica el modo híbrido y que aún no hay IA vinculada");
  await b.evaluar("document.querySelector('#mejorar input[name=mejorar]:not(:disabled)').click()");
  const marcado = await b.evaluar("document.querySelector('#mejorar input[name=mejorar]:not(:disabled)').value");
  await b.clic("#mejorar .row button");
  await b.esperar(`document.querySelector('#mejorar input[value="${marcado}"]')?.checked && document.querySelector('#mejorar').textContent.includes('La marcaste tú')`);
  ok(true, "marcar una escena y guardar la deja marcada «La marcaste tú»");
  const guardadas = await (await fetch(`${BASE}/api/proyectos/${idVideo}/marcas`)).json();
  ok(guardadas.marcas.some((m) => m.beat_id === marcado && m.reason === "manual" && m.auto === false), "la marca llega al servidor como manual");
  const caja = await b.evaluar("(() => { const r = document.querySelector('#seccion-mejorar').getBoundingClientRect(); return { x: 0, y: r.top + window.scrollY, width: document.documentElement.clientWidth, height: Math.min(r.height + 40, 1200) }; })()");
  const marcasFoto = await b.s("Page.captureScreenshot", { format: "png", captureBeyondViewport: true, clip: { ...caja, scale: 1 } });
  writeFileSync(join(OUT, "03b-escenas-para-mejorar.png"), Buffer.from(marcasFoto.data, "base64"));

  console.log("Guion por aprobar");
  const idGuion = await idPorNombre("sistema inmune");
  await enTodosLosAnchos(b, "04-proyecto-guion", `${BASE}/proyecto.html?id=${idGuion}`, "document.querySelector('.carousel')");
  await b.ancho(1100); await b.ir(`${BASE}/proyecto.html?id=${idGuion}`); await b.esperar("document.querySelector('.carousel')");
  await b.clic("[data-prev]");
  await b.esperar("document.querySelector('.carousel__title').textContent.includes('Versión 1 de 2')");
  ok(await b.evaluar("document.querySelector('.notice--warn') !== null"), "version bajo el umbral muestra aviso");
  await b.clic("[data-next]");
  await b.clic(".carousel .row .button");
  await b.esperar("document.querySelector('dialog[open]')");
  ok(true, "aprobar por debajo del umbral pide confirmacion");
  await b.foto("04b-confirmar-aprobacion");
  await b.evaluar("document.querySelector('dialog button[value=ok]').click()");
  await b.esperar("document.querySelector('.stage[data-etapa=script] .stage__status').textContent === 'Hecha' && document.querySelector('.stage[data-etapa=segment] .stage__actions .button:not([disabled])')");
  ok(true, "aprobar el guion habilita la segmentacion");

  console.log("Pipeline en vivo por SSE (segmentar -> voz)");
  await b.ancho(1100);
  await b.clic(".stage[data-etapa=segment] .stage__actions .button");
  await b.esperar("!document.querySelector('#panel').hidden && document.querySelector('#panel-fase').textContent.length > 0");
  ok(await b.evaluar("document.querySelector('#conexion').textContent.includes('En vivo')"), "indicador de conexion en vivo (SSE)");
  await b.esperar("document.querySelector('.stage[data-etapa=segment] .stage__status').textContent === 'Hecha'", 15000);
  await b.clic(".stage[data-etapa=voice] .stage__actions .button");
  await b.esperar("document.querySelector('.stage[data-etapa=voice] progress')");
  await dormir(500);
  await b.foto("05-pipeline-en-curso-1100");
  await b.ancho(390); await dormir(300); await b.foto("05-pipeline-en-curso-390"); await revisar(b, "pipeline en curso @390");
  await b.ancho(1100);
  await b.esperar("document.querySelector('.stage[data-etapa=voice] .stage__status').textContent === 'Hecha'", 20000);

  console.log("Re-adjuntar al recargar con trabajo en curso");
  await b.clic(".stage[data-etapa=scenes] .stage__actions .button");
  await b.esperar("document.querySelector('.stage[data-etapa=scenes] progress')");
  await b.ir(`${BASE}/proyecto.html?id=${idGuion}`);
  await b.esperar("document.querySelector('.stage[data-etapa=scenes] progress') && document.querySelector('#panel-fase').textContent.length > 0");
  ok(true, "tras recargar se re-adjunta (fase y barra restauradas)");
  await b.esperar("document.querySelector('.stage[data-etapa=scenes] .stage__status').textContent === 'Hecha'", 20000);

  console.log("Error de etapa");
  const idErr = await idPorNombre("falla la voz");
  await b.ancho(1100); await b.ir(`${BASE}/proyecto.html?id=${idErr}`); await b.esperar("document.querySelectorAll('.stage').length === 5");
  await b.clic(".stage[data-etapa=voice] .stage__actions .button");
  await b.esperar("document.querySelector('.stage--fallida')", 15000);
  ok(await b.evaluar("document.querySelector('.stage--fallida .stage__error').textContent.length > 10"), "la etapa fallida muestra el motivo y Reintentar");
  await dormir(300); await b.foto("06-etapa-con-error-1100");
  await b.ancho(390); await dormir(300); await b.foto("06-etapa-con-error-390"); await revisar(b, "etapa con error @390");

  ok(b.consola.length === 0, "sin errores de consola ni violaciones de CSP hasta aqui" + (b.consola.length ? ": " + b.consola.slice(0, 3).join(" | ") : ""));
  b.consola.length = 0;
  console.log("Respaldo por polling (SSE caido)");
  await fetch(`${BASE}/__mock/sse?off=1`);
  const idPoll = await idPorNombre("Cuento del zorro");
  await b.ancho(1100); await b.ir(`${BASE}/proyecto.html?id=${idPoll}`); await b.esperar("document.querySelectorAll('.stage').length === 5");
  await b.clic(".stage[data-etapa=script] .stage__actions .button");
  await b.esperar("document.querySelector('#conexion').textContent.includes('consultando')", 20000);
  ok(true, "tras 3 fallos de SSE pasa a sondeo");
  await b.esperar("document.querySelector('.stage[data-etapa=script] .stage__status').textContent === 'Hecha'", 20000);
  ok(true, "el sondeo lleva el progreso hasta el final");
  await b.foto("07-sondeo-1100");
  await fetch(`${BASE}/__mock/sse?off=0`);
  b.consola.length = 0; // los 503 del SSE apagado son esperados

  console.log("Editor de escenas");
  await enTodosLosAnchos(b, "08-editor", `${BASE}/editor.html?id=${idVideo}#b03`, "document.querySelectorAll('.thumb').length === 8 && document.querySelector('.viewer img') && document.querySelector('#spec-json')");
  await b.ancho(1100); await b.ir(`${BASE}/editor.html?id=${idVideo}#b03`); await b.esperar("document.querySelector('.viewer img')");
  await b.evaluar("document.querySelector('#narracion').value = 'La piel es una barrera muy eficaz contra los microbios.'");
  await b.clic("#btn-narr-solo");
  await b.esperar("document.querySelector('.stale-tag')");
  ok(true, "editar la narracion marca voz/escena como obsoletas");
  await b.esperar("document.querySelector('.thumb[aria-current=true]').dataset.id === 'b04'");
  ok(true, "autoavance a la siguiente escena");
  await b.ir(`${BASE}/editor.html?id=${idVideo}#b03`); await b.esperar("document.querySelector('#spec-json')");
  await b.evaluar("(() => { const a = document.querySelector('#spec-json'); const o = JSON.parse(a.value); o.title.text = 'UN TITULO MUY LARGO QUE SUPERA EL LIMITE DE PALABRAS PERMITIDO'; a.value = JSON.stringify(o); })()");
  await b.clic("#spec .row .button:nth-child(1)");
  await b.esperar("document.querySelector('.issue--error')");
  ok(true, "validar muestra errores con sugerencia (hint) y correccion");
  await b.foto("09-editor-validacion-1100");
  await b.clic(".issue--error .button");
  await b.clic("#spec .row .button:nth-child(2)");
  await b.esperar("document.querySelector('#spec .status-line')");
  ok(true, "aplicar la correccion y capturar funciona");
  const deshab = await b.evaluar("(() => { document.querySelector('.scene-card__visual .button').click(); return [...document.querySelectorAll('.scene-card .button')].filter((x) => x.disabled).length; })()");
  ok(deshab >= 4, `regenerar escena deshabilita los controles mientras corre (${deshab} botones)`);
  await b.esperar("!document.querySelector('.scene-card__visual [role=status]')", 15000);
  ok(true, "la regeneracion termina y se actualiza la escena");

  console.log("Edicion por escena (contrato v9)");
  await enTodosLosAnchos(b, "08b-editor-prompt", `${BASE}/editor.html?id=${idVideo}#b05`, "document.querySelector('#pr-titulo') && document.querySelector('.thumb__text')");
  ok(await b.evaluar("document.querySelectorAll('.thumb__text').length === 8 && [...document.querySelectorAll('.thumb__text')].every((t) => t.textContent.length > 3)"), "cada escena de la linea de tiempo muestra lo que narra");
  await b.ancho(1100); await b.ir(`${BASE}/editor.html?id=${idVideo}#b05`); await b.esperar("document.querySelector('#pr-titulo') && document.querySelector('#voz-escena option:nth-child(2)')");
  await b.evaluar("(() => { document.querySelector('#pr-titulo').value = 'prompt editado'; document.querySelector('#pr-accion').value = 'x'.repeat(200); document.querySelector('#pr-nota').value = 'Que mire a la derecha'; })()");
  await b.clic("#btn-pr-validar");
  await b.esperar("document.querySelector('.prompt .issue--warn')");
  ok(true, "validar el prompt devuelve avisos que no bloquean");
  await b.clic("#btn-pr-regenerar");
  await b.esperar("document.querySelector('.compare img')", 15000);
  await b.esperar("document.querySelectorAll('.version').length === 1");
  ok(true, "tras regenerar con el prompt editado se compara antes y despues");
  await b.foto("08c-editor-versiones-1100");
  await b.esperar("document.querySelector('.button--volver:not([disabled])')", 15000);
  await b.clic(".button--volver");
  await b.esperar("document.querySelector('dialog[open]')");
  await b.evaluar("document.querySelector('dialog button[value=ok]').click()");
  await b.esperar("document.querySelectorAll('.version').length === 1 && !document.querySelector('dialog[open]')");
  ok(true, "volver a la version anterior archiva la actual");
  await b.evaluar("(() => { const s = document.querySelector('#voz-escena'); s.value = s.options[1].value; })()");
  await b.clic("#voz-escena ~ .row .button, .voice .row .button");
  await b.esperar("document.querySelector('.thumb[data-id=b05]')");
  await b.esperar("!document.querySelector('.scene-card > p[role=status]')", 15000);
  ok(true, "cambiar la voz de una escena lanza solo su audio");

  console.log("Teclado y foco");
  await b.ir(`${BASE}/`);
  await b.esperar("document.querySelector('.project')");
  await b.s("Input.dispatchKeyEvent", { type: "keyDown", key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
  await b.s("Input.dispatchKeyEvent", { type: "keyUp", key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
  ok(await b.evaluar("document.activeElement.classList.contains('skip-link')"), "el primer Tab lleva al enlace 'Saltar al contenido'");

  await verificarArranque(b);
  await verificarCuenta(b);

  if (BASE_VACIO) {
    console.log("Estados vacio");
    await enTodosLosAnchos(b, "10-vacio", `${BASE_VACIO}/`, "document.querySelector('.empty')");
  }
  // El 503 de /api/cuenta/vincular es el caso «sin conexión» que se provoca a propósito.
  // El 429 de ensamblar es el caso «cuota agotada» que la prueba provoca a propósito.
  const inesperados = b.consola.filter((x) => !/status of 503.*\/api\/cuenta\/vincular/.test(x) && !/status of 429.*\/etapas\/ensamblar/.test(x));
  ok(inesperados.length === 0, "sin errores de consola ni violaciones de CSP" + (inesperados.length ? ": " + inesperados.slice(0, 3).join(" | ") : ""));
}

async function verificarIdioma(b) {
  await b.ancho(1100);
  await b.ir(`${BASE}/configuracion.html`);
  await b.esperar("document.querySelector('#idioma-app').value === 'es'");
  await b.evaluar("const idioma = document.querySelector('#idioma-app'); idioma.value = 'en'; idioma.dispatchEvent(new Event('change'))");
  await b.esperar("document.documentElement.lang === 'en' && document.querySelector('h1').textContent === 'Settings'");
  await b.foto("settings-en");
  await b.ir(`${BASE}/`);
  await b.esperar("document.documentElement.lang === 'en' && document.querySelector('.project')");
  await b.clic("#tema-oscuro");
  ok(await b.evaluar(`(() => {
    const refresh = document.querySelector('#btn-refrescar').getBoundingClientRect();
    const create = document.querySelector('#btn-nuevo').getBoundingClientRect();
    return refresh.top === create.top && refresh.height === create.height && refresh.width === create.width &&
      document.querySelector('#btn-nuevo').textContent.includes('New project');
  })()`), "English project buttons share the same top edge and size");
  await b.foto("projects-en");
  await b.clic("#btn-nuevo");
  await b.esperar("document.querySelector('#f-voz option[value=qwen-en-ryan]')");
  ok(await b.evaluar("document.querySelector('#f-idioma').value === 'en' && !document.querySelector('#f-voz option[value=qwen-es-f]')"),
    "new projects default to English and offer English voices");
  await b.foto("new-project-en");
  await b.evaluar("const video = document.querySelector('#f-idioma'); video.value = 'es'; video.dispatchEvent(new Event('change'))");
  await b.esperar("document.querySelector('#f-voz option[value=qwen-es-f]') && !document.querySelector('#f-voz option[value=qwen-en-ryan]')");
  ok(await b.evaluar("document.documentElement.lang === 'en'"), "Spanish video language does not change the English app interface");
  await b.ir(`${BASE}/configuracion.html`);
  await b.evaluar("const idioma = document.querySelector('#idioma-app'); idioma.value = 'es'; idioma.dispatchEvent(new Event('change'))");
  await b.esperar("document.documentElement.lang === 'es' && document.querySelector('h1').textContent === 'Configuración'");
  await b.ir(`${BASE}/`);
  await b.esperar("document.querySelector('#btn-nuevo').textContent.includes('Nuevo proyecto')");
  await b.foto("projects-es");
  await b.ancho(390);
  await revisar(b, "bilingual project actions at 390 px");
  ok(b.consola.length === 0, "language flow without console errors");
}

const pngReferencia = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/ZioAAAAASUVORK5CYII=", "base64");

async function verificarParidad(b, png = pngReferencia) {
  console.log("Paridad con las opciones de alta MCP");
  const biblioteca = await (await fetch(`${BASE}/api/estilos`, {
    method: "POST", headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ nombre: "Acuarela guardada", descripcion: "Pincel y papel" }),
  })).json();
  await fetch(`${BASE}/api/estilos/${biblioteca.id}/imagenes`, { method: "POST", body: png });
  await b.ir(`${BASE}/`);
  await b.clic("#btn-nuevo");
  await b.esperar("document.querySelector('#f-estilo-guardado').options.length > 1");
  await b.clic("input[name=modo-ia][value=detallado]");
  await b.evaluar(`(() => {
    const valor = (id, value) => { const campo = document.getElementById(id); campo.value = value; campo.dispatchEvent(new Event("change", { bubbles: true })); };
    valor("f-nombre", "Paridad con MCP");
    valor("f-prompt", "Un resumen con contexto y desenlace. ".repeat(75));
    valor("f-ia-proveedor", "Claude");
    valor("f-estilo-guardado", ${JSON.stringify(biblioteca.id)});
    valor("f-calidad-visual", "cinematic");
    valor("f-detalle-obra", "medium");
    valor("f-aspecto", "16:9");
    valor("f-tono-libre", "amistoso y curioso");
    document.querySelector("#f-ia-consentimiento").click();
    document.querySelector("#f-subs").click();
  })()`);
  ok(await b.evaluar("document.querySelector('#f-estilo-personalizado').hidden"), "elegir un estilo guardado oculta la entrada de estilo libre");
  await b.clic("#btn-crear");
  await b.esperar("location.pathname === '/proyecto.html'");
  const paridad = new URL(await b.evaluar("location.href")).searchParams.get("id");
  const proyectoMcp = await (await fetch(`${BASE}/api/proyectos/${paridad}`)).json();
  const a = proyectoMcp.ajustes;
  ok(a.calidad_visual === "cinematic" && a.detalle_obra === "medium" &&
    a.ia.style.description === "Pincel y papel" && a.ia.style.references.length === 1,
  "el alta manual guarda detalle de obra, calidad y referencias de la biblioteca");
  ok(a.estilo.aspecto === "16:9" && !a.estilo.resolucion && !a.incluir_subtitulos &&
    a.render_engine === "animated_html" && a.restricciones_guion.includes("amistoso y curioso") &&
    proyectoMcp.prompt_inicial.length > 2000,
  "el alta manual conserva proporción, tono libre, animación, subtítulos e idea extensa");

}

async function verificarAlineacion(b) {
  for (const [usados, nombre] of [[0, "disponible"], [1, "agotada"]]) {
    await hookCuenta(`estado=invitado&usados=${usados}`);
    for (const w of [390, 1100]) {
      await b.ancho(w);
      await b.ir(`${BASE}/`);
      await b.esperar("!document.querySelector('#cuota-hoy').hidden");
      if (await b.evaluar("document.documentElement.dataset.theme !== 'dark'")) await b.clic("#tema-oscuro");
      ok(await b.evaluar(`(() => {
        const rect = (id) => document.getElementById(id).getBoundingClientRect();
        const refresh = rect("btn-refrescar"), create = rect("btn-nuevo"), quota = rect("cuota-hoy");
        return (${w} === 390 ? refresh.bottom <= create.top : refresh.top === create.top && refresh.height === create.height) &&
          quota.top >= create.bottom && !!document.querySelector("#btn-ver-planes") === ${usados === 1};
      })()`), `cuota ${nombre} debajo de los botones a ${w} px`);
      await b.foto(`cuota-${nombre}-${w}`);
      await b.clic("#btn-nuevo");
      await b.esperar("document.querySelector('#f-estilo option')");
      ok(await b.evaluar(`(() => {
        const filas = [...document.querySelectorAll(".choice-help")];
        const botones = filas.map(fila => fila.querySelector("button").getBoundingClientRect());
        return botones.every((r, i) => r.left === botones[0].left &&
          Math.abs(r.top + r.height / 2 - (filas[i].querySelector("input").getBoundingClientRect().top + 12)) < 1);
      })()`), `ayudas y radios alineados a ${w} px`);
      await b.evaluar("document.querySelector('#f-modo-ia').scrollIntoView({block:'center'})");
      await b.foto(`ayudas-${nombre}-${w}`);
    }
  }
  await b.ir(`${BASE}/`);
  await b.clic("#tema-oscuro");
  await hookCuenta("estado=invitado&usados=0");
}

const b = await lanzar();
try {
  if (process.env.FERIMENTY_UI_PARIDAD === "1") { await verificarAlineacion(b); await verificarParidad(b); }
  else if (process.env.FERIMENTY_UI_IDIOMA === "1") await verificarIdioma(b);
  else if (process.env.FERIMENTY_UI_APERTURA) await verificarApertura(b);
  else if (PROYECTO_REAL) await verificarReal(b);
  else await verificarMocks(b);
} catch (e) {
  fallos.push("excepcion: " + e.message);
  console.log("EXCEPCION:", e.message, "\nconsola:", b.consola.slice(0, 5));
  try { await b.foto("zz-fallo"); } catch {}
} finally {
  b.cerrar();
}
console.log(fallos.length ? `\n${fallos.length} fallo(s)` : "\nTodo correcto");
process.exit(fallos.length ? 1 : 0);
