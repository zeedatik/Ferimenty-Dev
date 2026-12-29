// Teclas del reproductor (flechas y < >) en la página del proyecto, con Brave headless (CDP) y los mocks.
// Uso: node scripts/check-player-keys.mjs   (necesita ffmpeg; BROWSER cambia el navegador)
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, existsSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const RAIZ = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const PUERTO = 8793;
const BASE = `http://127.0.0.1:${PUERTO}`;
const BRAVE = process.env.BROWSER || "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser";
const dir = mkdtempSync(join(tmpdir(), "fer-teclas-"));
const dormir = (ms) => new Promise((r) => setTimeout(r, ms));
let fallos = 0;
const ok = (cond, msg) => { if (!cond) fallos++; console.log(cond ? "  ok:" : "  FALLO:", msg); };

// El mock reutiliza esta muestra de su carpeta temporal: 40 s para poder saltar.
spawnSync("ffmpeg", ["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x1e2026:s=270x480:d=40:r=15", "-f", "lavfi", "-i", "anullsrc=r=22050:cl=mono", "-t", "40", "-c:v", "libx264", "-g", "15", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", join(dir, "ferimenty-mock-muestra.mp4")]);
const mock = spawn("node", [join(RAIZ, "front/mocks/server.mjs"), "--port", String(PUERTO)], { env: { ...process.env, TMPDIR: dir }, stdio: "ignore" });
const nav = spawn(BRAVE, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${join(dir, "perfil")}`, "--no-first-run", "--disable-gpu", "--no-default-browser-check", "about:blank"], { stdio: "ignore" });

try {
  const f = join(dir, "perfil", "DevToolsActivePort");
  for (let i = 0; i < 100 && !existsSync(f); i++) await dormir(100);
  const [puerto] = readFileSync(f, "utf8").split("\n");
  const v = await (await fetch(`http://127.0.0.1:${puerto}/json/version`)).json();
  const ws = new WebSocket(v.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  let n = 0; const pend = new Map();
  ws.onmessage = (m) => { const d = JSON.parse(m.data); const p = pend.get(d.id); if (p) { pend.delete(d.id); d.error ? p.j(new Error(d.error.message)) : p.r(d.result); } };
  const send = (method, params = {}, sessionId) => new Promise((r, j) => { pend.set(++n, { r, j }); ws.send(JSON.stringify({ id: n, method, params, sessionId })); });
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  const s = (m, p) => send(m, p, sessionId);
  const js = async (expression) => { const r = await s("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value; };
  const esperar = async (expr) => { for (let i = 0; i < 80; i++) { try { if (await js(expr)) return; } catch { /* cargando */ } await dormir(100); } throw new Error("tiempo agotado: " + expr); };
  await s("Page.enable");
  await s("Emulation.setDeviceMetricsOverride", { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });

  let id;
  for (let i = 0; i < 50 && !id; i++) {
    try {
      const lista = await (await fetch(BASE + "/api/proyectos")).json();
      for (const p of lista.proyectos ?? lista.items ?? lista) {
        const r = await (await fetch(`${BASE}/api/proyectos/${p.id}/renders`)).json();
        if ((r.renders ?? r.items ?? r).some((x) => /^video_v\d+\.mp4$/.test(x.nombre))) { id = p.id; break; }
      }
    } catch { await dormir(100); }
  }
  if (!id) throw new Error("el mock no tiene un proyecto con video");
  await s("Page.navigate", { url: `${BASE}/proyecto.html?id=${id}` });
  const VIDEO = `document.querySelector("#resultado video")`;
  await esperar(`${VIDEO}?.readyState >= 1`);
  await dormir(800);

  const VK = { ArrowLeft: 37, ArrowRight: 39 };
  const tecla = async (key, modifiers = 0) => {
    const base = { key, modifiers, windowsVirtualKeyCode: VK[key] ?? (key === "<" ? 188 : 190), code: VK[key] ? key : key === "<" ? "Comma" : "Period" };
    await s("Input.dispatchKeyEvent", { type: VK[key] ? "rawKeyDown" : "keyDown", ...base, ...(VK[key] ? {} : { text: key }) });
    await s("Input.dispatchKeyEvent", { type: "keyUp", ...base });
    await dormir(250);
  };
  const tiempo = () => js(`${VIDEO}.currentTime`);
  const poner = async (t) => { await js(`new Promise((r) => { const v = ${VIDEO}; v.pause(); v.addEventListener("seeked", r, { once: true }); v.currentTime = ${t}; setTimeout(r, 1000); })`); };
  const caso = async (nombre, key, esperado, { desde = 15, modifiers = 0, mover = true } = {}) => {
    await poner(desde);
    // Las miniaturas cargan tarde y desplazan la página: se vuelve a poner el reproductor a la vista.
    if (mover && !(await js(`!!document.fullscreenElement`))) await enVista();
    await tecla(key, modifiers);
    const t = await tiempo();
    ok(Math.abs(t - esperado) < 0.05, `${nombre}: ${key} desde ${desde} -> ${t.toFixed(2)} (esperado ${esperado})`);
  };
  const enVista = () => js(`${VIDEO}.scrollIntoView({ block: "center", behavior: "instant" })`);
  const cuerpo = () => js(`document.activeElement?.blur(); true`);

  await enVista(); await cuerpo();
  ok(await js(`document.getElementById("atajos-video")?.textContent.includes("5 s") && ${VIDEO}.getAttribute("aria-describedby") === "atajos-video"`), "indicación accesible de las teclas");
  await caso("cuerpo de la página", "ArrowRight", 20);
  await caso("cuerpo de la página", "ArrowLeft", 10);
  await caso("cuerpo de la página", ">", 20, { modifiers: 8 });
  await caso("cuerpo de la página", "<", 10, { modifiers: 8 });
  await caso("no baja de 0", "ArrowLeft", 0, { desde: 2 });
  const fin = await js(`${VIDEO}.duration`);
  await caso("no pasa del final", "ArrowRight", fin, { desde: fin - 2 });
  for (const [nombre, m] of [["Alt", 1], ["Ctrl", 2], ["Meta", 4]]) await caso(`con ${nombre} no intercepta`, "ArrowRight", 15, { modifiers: m });

  await js(`${VIDEO}.focus(); true`);
  await caso("foco en el video (sin salto doble)", "ArrowRight", 20);
  await caso("foco en el video (sin salto doble)", "ArrowLeft", 10);
  // Controles nativos (árbol sombra del <video>), con clics reales de ratón.
  const raton = (type, x, y) => s("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  await cuerpo(); await enVista();
  const r = await js(`(() => { const r = ${VIDEO}.getBoundingClientRect(); return { l: r.left, t: r.top, w: r.width, h: r.height }; })()`);
  for (const [nombre, x, y] of [["la barra", r.l + r.w * 0.4, r.t + r.h - 22], ["reproducir", r.l + 30, r.t + r.h - 55], ["la imagen", r.l + r.w / 2, r.t + r.h / 3]]) {
    await cuerpo(); await poner(15);
    await raton("mouseMoved", x, y); await dormir(300);
    await raton("mousePressed", x, y); await raton("mouseReleased", x, y); await dormir(500);
    ok(await js(`document.activeElement === ${VIDEO}`), `tras clic en ${nombre} el foco queda en el video`);
    await caso(`tras clic en ${nombre} (sin salto doble)`, "ArrowRight", 20);
  }
  // Arrastrar la barra sigue funcionando aunque el foco vuelva al video en cada salto.
  await poner(2); await raton("mouseMoved", r.l + r.w * 0.2, r.t + r.h - 22); await dormir(300);
  await raton("mousePressed", r.l + r.w * 0.2, r.t + r.h - 22);
  for (let k = 3; k <= 8; k++) { await s("Input.dispatchMouseEvent", { type: "mouseMoved", x: r.l + r.w * k / 10, y: r.t + r.h - 22, button: "left", buttons: 1 }); await dormir(100); }
  await raton("mouseReleased", r.l + r.w * 0.8, r.t + r.h - 22); await dormir(400);
  ok(await tiempo() > 28, `arrastrar la barra llega al punto soltado (${(await tiempo()).toFixed(1)} s)`);

  await js(`document.body.append(Object.assign(document.createElement("input"), { id: "campo-prueba", value: "hola" })); document.getElementById("campo-prueba").focus({ preventScroll: true }); true`);
  await caso("escribiendo en un campo", "ArrowRight", 15);
  await caso("escribiendo en un campo", "<", 15, { modifiers: 8 });
  await js(`document.getElementById("campo-prueba").remove(); const x = document.createElement("select"); x.id = "sel-prueba"; x.append(new Option("a"), new Option("b")); document.body.append(x); x.focus({ preventScroll: true }); true`);
  await caso("en un selector", "ArrowRight", 15);
  await js(`document.getElementById("sel-prueba").remove(); const d = document.createElement("dialog"); d.id = "dlg-prueba"; document.body.append(d); d.showModal(); true`);
  await caso("con un diálogo abierto", "ArrowRight", 15);
  await js(`document.getElementById("dlg-prueba").remove(); true`);
  const hayMiniaturas = await js(`!!document.querySelector("#resultado .ampliable")`);
  if (hayMiniaturas) {
    await js(`document.querySelector("#resultado .ampliable").click(); true`);
    await caso("galería ampliada", "ArrowRight", 15);
    await js(`document.querySelector("dialog.visor-full").close(); true`);
  }

  await js(`document.body.append(Object.assign(document.createElement("div"), { id: "relleno", textContent: " " })); document.getElementById("relleno").style.height = "3000px"; scrollTo({ top: document.documentElement.scrollHeight, behavior: "instant" }); true`);
  await cuerpo();
  if (await js(`(() => { const r = ${VIDEO}.getBoundingClientRect(); return r.bottom <= 0 || r.top >= innerHeight; })()`)) await caso("reproductor fuera de la vista", "ArrowRight", 15, { mover: false });
  else ok(false, "no se pudo sacar el reproductor de la vista");
  await js(`document.getElementById("relleno").remove(); true`);

  await enVista(); await cuerpo();
  await js(`${VIDEO}.requestFullscreen()`);
  await esperar(`document.fullscreenElement === ${VIDEO}`);
  await caso("pantalla completa", "ArrowRight", 20);
  await js(`${VIDEO}.focus(); true`);
  await caso("pantalla completa con foco en el video", "ArrowLeft", 10);
  await js(`document.exitFullscreen()`);

  await js(`window.__previo = ${VIDEO}; [...document.querySelectorAll("#resultado .result-tools button")].find((b) => b.getAttribute("aria-pressed") === "false").click(); true`);
  await esperar(`${VIDEO} !== window.__previo && ${VIDEO}.readyState >= 1`);
  await enVista(); await cuerpo();
  await caso("video reconstruido", "ArrowRight", 20);
  ws.close();
} finally {
  nav.kill(); mock.kill();
  await dormir(500);
  rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
}
console.log(fallos ? `${fallos} fallos` : "todo bien");
process.exit(fallos ? 1 : 0);
