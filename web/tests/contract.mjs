#!/usr/bin/env node
// Comprobador de contrato: web/public/js/api.js  <->  docs/contratos/cloud-api.openapi.yaml
//  A. cada ruta de api.js existe en el OpenAPI (operationId, metodo, ruta, seguridad, cuerpo, query)
//  B. solo api.js hace fetch y ningun otro canal de red ni almacenamiento de tokens
//  C. escenario real contra el mock: cada peticion se valida contra el esquema del OpenAPI y cada respuesta tambien
//  D. las rutas "propuestas" no existen en el contrato (se listan como divergencias)
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseYaml } from './lib/yaml.mjs';
import { validar } from './lib/schema.mjs';

const WEB = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const spec = parseYaml(readFileSync(join(WEB, '../docs/contratos/cloud-api.openapi.yaml'), 'utf8'));
const { ROUTES, api, configure, ApiError } = await import(pathToFileURL(join(WEB, 'public/js/api.js')));
const { createMock } = await import(pathToFileURL(join(WEB, 'mocks/server.mjs')));

let fallos = 0; let ok = 0;
const check = (cond, msg) => { if (cond) ok++; else { fallos++; console.error('  FALLO:', msg); } };

// ---- indice del contrato
const ops = {};
for (const [path, item] of Object.entries(spec.paths)) for (const [metodo, op] of Object.entries(item)) if (op?.operationId) ops[op.operationId] = { path, metodo: metodo.toUpperCase(), ...op };
console.log(`OpenAPI: ${Object.keys(ops).length} operaciones, ${Object.keys(ROUTES).length} rutas en api.js`);

// ---- A. rutas
const resolverSchema = (s) => (s?.$ref ? s.$ref.replace(/^#\//, '').split('/').reduce((o, k) => o[k], spec) : s);
const usadas = [];
for (const [id, r] of Object.entries(ROUTES)) {
  if (r.proposed) continue;
  usadas.push(id);
  const op = ops[id];
  if (!check(!!op, `${id}: no existe en el OpenAPI`)) continue;
  check(op.metodo === r.method, `${id}: metodo ${r.method} != ${op.metodo}`);
  check(op.path === r.path, `${id}: ruta ${r.path} != ${op.path}`);
  const exigeSesion = (op.security || []).some((s) => 'sesionWeb' in s);
  const sinAuth = (op.security || []).length === 0;
  check(r.auth === 'sesionWeb' ? exigeSesion : sinAuth, `${id}: auth ${r.auth} no coincide con security del contrato ${JSON.stringify(op.security)}`);
  check(!(op.security || []).some((s) => 'firmaDispositivo' in s || 'tokenAcceso' in s), `${id}: el sitio no puede llamar operaciones de la app (firmaDispositivo/tokenAcceso)`);
  const schema = resolverSchema(op.requestBody?.content?.['application/json']?.schema);
  if (r.body) {
    check(!!schema, `${id}: api.js envia cuerpo y el contrato no define requestBody`);
    for (const k of r.body) check(!!schema?.properties?.[k], `${id}: campo de cuerpo '${k}' no existe en el esquema`);
    for (const k of schema?.required || []) check(r.body.includes(k), `${id}: api.js no declara el campo requerido '${k}'`);
  } else if (op.requestBody) check(r.method === 'GET' || !op.requestBody.required, `${id}: el contrato exige cuerpo y api.js no lo declara`);
  const qs = (op.parameters || []).filter((p) => p.in === 'query');
  for (const q of r.query || []) check(qs.some((p) => p.name === q), `${id}: query '${q}' no existe en el contrato`);
  for (const p of qs.filter((x) => x.required)) check((r.query || []).includes(p.name), `${id}: falta query requerido '${p.name}'`);
  for (const m of r.path.matchAll(/\{(\w+)\}/g)) check((op.parameters || []).some((p) => p.in === 'path' && p.name === m[1]), `${id}: parametro de ruta ${m[1]} no declarado`);
}
console.log(`A. rutas verificadas: ${usadas.length}`);

// ---- B. estatica del codigo del sitio
function* archivos(d) { for (const e of readdirSync(d, { withFileTypes: true })) { const p = join(d, e.name); if (e.isDirectory()) yield* archivos(p); else if (p.endsWith('.js')) yield p; } }
let fetches = 0; const claves = new Set(Object.keys(api));
for (const f of archivos(join(WEB, 'public/js'))) {
  const src = readFileSync(f, 'utf8'); const rel = f.slice(WEB.length + 1);
  const n = (src.match(/\bfetch\s*\(|doFetch\s*\(/g) || []).length;
  if (rel.endsWith('js/api.js')) fetches += (src.match(/\bawait doFetch\(/g) || []).length; else check(n === 0, `${rel}: hace fetch fuera de api.js`);
  check(!/XMLHttpRequest|sendBeacon|WebSocket|EventSource|localStorage|document\.cookie|innerHTML|insertAdjacentHTML|eval\(|document\.write/.test(src.replace(/\/\/.*$/gm, '')), `${rel}: usa un canal o API prohibido`);
  for (const m of src.matchAll(/\bapi\.([A-Za-z0-9_]+)\(/g)) if (!rel.endsWith('js/api.js')) check(claves.has(m[1]), `${rel}: api.${m[1]} no existe`);
}
check(fetches === 1, `api.js debe tener exactamente un fetch (hay ${fetches})`);
console.log('B. un unico fetch (api.js); sin localStorage, cookies por JS ni innerHTML');

// ---- C. escenario contra el mock, validando contra el esquema
const { server, outbox } = createMock({ confirmMs: 300, paypal: true, transfer: true });
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}`;
const jar = new Map(); const vistos = new Set(); let negativo = false;
const propuestas = Object.values(ROUTES).filter((r) => r.proposed);
const plantillas = Object.entries(spec.paths).map(([p, item]) => ({ p, re: new RegExp('^' + p.replace(/\{\w+\}/g, '[^/]+') + '$'), item }));
async function fetchValidado(url, init) {
  const u = new URL(url); const metodo = init.method || 'GET';
  const t = plantillas.find((x) => x.re.test(u.pathname));
  const op = t?.item[metodo.toLowerCase()];
  const etiqueta = `${metodo} ${u.pathname}`;
  const esPropuesta = propuestas.some((r) => r.method === metodo && new RegExp('^' + r.path.replace(/\{\w+\}/g, '[^/]+') + '$').test(u.pathname));
  if (!esPropuesta) check(!!op, `${etiqueta}: la peticion no existe en el contrato`);
  if (op) {
    vistos.add(op.operationId);
    const sch = op.requestBody?.content?.['application/json']?.schema;
    if (sch && init.body && !negativo) for (const e of validar(JSON.parse(init.body), sch, spec)) check(false, `${etiqueta} peticion: ${e}`);
    check((op.security || []).every((s) => !('firmaDispositivo' in s)), `${etiqueta}: requiere firma de dispositivo`);
    if ((op.security || []).some((s) => 'sesionWeb' in s) && metodo !== 'GET' && !init.headers['X-CSRF-Token'] && op.operationId !== 'webLogout') check(false, `${etiqueta}: falta X-CSRF-Token`);
  }
  const headers = { ...init.headers }; if (jar.size) headers.Cookie = [...jar].map(([k, v]) => `${k}=${v}`).join('; ');
  const res = await fetch(url, { ...init, headers, redirect: 'manual' });
  for (const c of res.headers.getSetCookie?.() || []) { const [kv] = c.split(';'); const [k, v] = kv.split('='); if (/Max-Age=0/i.test(c)) jar.delete(k); else jar.set(k, v); }
  if (op) {
    const def = op.responses?.[String(res.status)];
    check(!!def, `${etiqueta}: estado ${res.status} no documentado en el contrato`);
    const copia = res.clone(); const txt = await copia.text();
    const sch = resolverSchema(def?.$ref ? resolverSchema(def)?.content?.['application/problem+json']?.schema : def?.content?.['application/json']?.schema);
    const probSchema = def?.$ref ? resolverSchema(def)?.content?.['application/problem+json']?.schema : null;
    if (txt && (sch || probSchema)) for (const e of validar(JSON.parse(txt), sch || probSchema, spec)) check(false, `${etiqueta} respuesta ${res.status}: ${e}`);
  }
  return res;
}
configure({ fetch: fetchValidado, base });
const esperar = async (fn, status) => { try { await fn(); check(false, `se esperaba error ${status}`); } catch (e) { check(e instanceof ApiError && e.status === status, `se esperaba ${status}, llego ${e.status ?? e.message}`); } };
const aceptar = (docs) => docs.filter((d) => d.modo !== 'informativo').map((d) => ({ documento_codigo: d.documento_codigo, version: d.version, idioma: d.idioma, sha256: d.sha256 }));
const cookie = () => [...jar].map(([k, v]) => `${k}=${v}`).join('; ');
const checkoutBody = (proveedor, intento_id, docs) => ({
  proveedor, intento_id, plan: 'mensual', moneda: 'USD', oferta_id: 'premium-mensual-usd',
  idioma: 'es', aceptaciones: aceptar(docs), importe_visible_minor: 199,
});
async function simularAprobacion(checkout) {
  const aprobacion = await fetch(checkout.checkout_url + '/aprobar', { method: 'POST', redirect: 'manual', headers: { Cookie: cookie() } });
  check(aprobacion.status === 303, 'el proveedor simulado devuelve 303 tras aprobar');
  return aprobacion;
}
async function consultarRetorno(ruta, id) {
  const resp = await fetch(`${base}/v1/suscripciones/paypal/${ruta}?intento=${id}`, { redirect: 'manual' });
  check(resp.status === 303, `PayPal ${ruta}: debe devolver 303`);
  check(new URL(resp.headers.get('location')).pathname === '/cuenta/suscripcion/estado', `PayPal ${ruta}: redirige solo al estado`);
  check(resp.headers.get('referrer-policy') === 'no-referrer', `PayPal ${ruta}: protege el identificador del intento`);
}


try {
  const reg = await api.legalVigentes('registro', 'es');
  await api.registro({ correo: 'nueva@example.test', usuario: 'nueva', contrasena: 'una-contrasena-larga-1', aceptaciones: aceptar(reg) });
  await api.registro({ correo: 'nueva@example.test', usuario: 'nueva', contrasena: 'una-contrasena-larga-1', aceptaciones: aceptar(reg) }); // uniforme
  await api.verificarCorreo({ token: 'ok-token' });
  await esperar(() => api.sesion(), 401);
  const d = await api.loginPaso1({ correo: 'demo@example.test', contrasena: 'contrasena-de-demo-1' });
  const d2 = await api.loginPaso1({ correo: 'no-existe@example.test', contrasena: 'x' });
  check(Object.keys(d).join() === Object.keys(d2).join() && d.mensaje === d2.mensaje, 'login paso1: respuesta no uniforme');
  await esperar(() => api.loginPaso2({ desafio_id: d2.desafio_id, codigo: '12345678' }), 401);
  const s = await api.loginPaso2({ desafio_id: d.desafio_id, codigo: '12345678' });
  check(!!s.csrf_token, 'login paso2 debe devolver csrf_token');
  await api.sesion();
  await api.dispositivos(); await api.referidos();
  await esperar(() => api.adminUsers({ buscar: 'demo' }), 403);
  await esperar(() => api.adminMetrics(), 403);
  await esperar(() => api.adminUpdate('a'.repeat(24), { estado: 'suspendida', version: 0 }), 403);
  await esperar(() => api.adminRecover('a'.repeat(24)), 403);
  const wallet = await api.promoSocial();
  check(wallet.redes.length === 2 && wallet.cupones.length === 0, 'catálogo inicial de la campaña');
  const requested = await api.enviarPromoSocial(wallet.redes.map((red, i) => ({ red: red.id, usuario: `seguidor-${i}` })));
  check(requested.cupones.length === 2 && requested.cupones.every((c) => c.estado === 'pendiente'), 'solicitar dos redes');
  await esperar(() => api.canjearPromoSocial(requested.cupones.map((c) => c.id)), 409);
  await esperar(() => api.revisionPromoSocial(), 403);
  await esperar(() => api.decidirPromoSocial(requested.cupones[0].id, 0, true), 403);
  const sub0 = await api.suscripcion(); check(sub0.derechos.plan_efectivo === 'gratis', 'cuenta nueva deberia ser gratis');
  const pago = await api.legalVigentes('pago', 'es');
  check(pago.some((x) => x.documento_codigo === 'renovacion_automatica'), 'el catalogo de pago debe incluir renovacion_automatica');
  check(sub0.proveedores_habilitados.includes('transferencia'), 'la transferencia se anuncia solo si se habilita');
  const tr = await api.transferencia({ plan: 'mensual', moneda: 'USD', oferta_id: 'premium-mensual-usd', idioma: 'es', aceptaciones: aceptar(pago), importe_visible_minor: 199 });
  check(/^FER-[0-9A-F]{6}$/.test(tr.codigo) && tr.concepto.startsWith(tr.codigo), 'la transferencia devuelve código y concepto');
  await esperar(() => api.transferencia({ plan: 'mensual', moneda: 'USD', oferta_id: 'premium-mensual-usd', idioma: 'es', aceptaciones: aceptar(pago), importe_visible_minor: 199 }), 409);
  await esperar(() => api.adminTransferConfirm(tr.codigo, 199), 403);
  await esperar(() => api.adminTransferReject(tr.codigo), 403);
  check((await api.suscripcion()).derechos.plan_efectivo === 'gratis', 'una transferencia sin confirmar no concede Premium');
  const intento = 'a'.repeat(32);
  negativo = true;
  await esperar(() => api.checkout({ plan: 'mensual', moneda: 'USD', oferta_id: 'o', idioma: 'es', aceptaciones: aceptar(pago).slice(0, 2), importe_visible_minor: 199 }), 422);
  negativo = false;
  check(sub0.proveedores_habilitados.includes('paypal'), 'PayPal se anuncia solo si se habilita en el mock');
  const co = await api.checkout(checkoutBody('stripe', intento, pago));
  check(co.proveedor === 'stripe', 'checkout devuelve el proveedor solicitado');
  check((await api.estadoPago(co.intento_id)).estado === 'en_navegador', 'checkout abierto no concede acceso');
  await esperar(() => api.confirmacion(co.intento_id), 409);
  await esperar(() => api.checkout(checkoutBody('paypal', 'b'.repeat(32), pago)), 409);
  await simularAprobacion(co);
  check((await api.estadoPago(co.intento_id)).estado === 'pagado_pendiente_webhook', 'aprobación espera confirmación');
  await new Promise((r) => setTimeout(r, 400));
  check((await api.estadoPago(co.intento_id)).estado === 'confirmado', 'el estado refleja la confirmación del proveedor simulado');
  const conf = await api.confirmacion(co.intento_id); check(conf.importe_final_minor === 199, 'confirmacion con importe final');
  check((await api.suscripcion()).derechos.plan_efectivo === 'premium', 'tras confirmar debe ser premium');
  await api.portal(); await api.reembolso({ ruta: 'garantia_7d', motivo_codigo: 'prueba' });
  await api.reaceptar(aceptar(await api.legalVigentes('reaceptacion', 'es')));
  await api.legalVigentes('instalacion', 'es');
  await api.vincularCodigo('WDJB-MJHT');
  await api.vincularDecision('aprobar', 'WDJB-MJHT');
  await esperar(() => api.vincularCodigo('ZZZZ-ZZZZ'), 404);
  await api.revocarDispositivo('v1');
  await api.w0Apuntar({ correo: 'w0@example.test', consentimiento: { texto_version: 'w0-1', sha256: 'b'.repeat(64) }, captcha_token: '' });
  const tok = outbox.find((m) => m.tipo === 'w0').token;
  await api.w0Confirmar(tok); await api.w0Baja(tok);
  await esperar(() => api.w0Confirmar('inexistente'), 410);
  await api.recuperar({ correo: 'demo@example.test' });
  await esperar(() => api.recuperarConfirmar({ token: 'malo', contrasena_nueva: 'otra-contrasena-larga-2' }), 410);
  // CSRF: una peticion mutante sin token debe rechazarse (doble envio)
  const crudo = await fetch(base + '/v1/web/vincular/codigo/decision', { method: 'POST', headers: { 'Content-Type': 'application/json', Cookie: [...jar].map(([k, v]) => `${k}=${v}`).join('; ') }, body: '{"decision":"aprobar","user_code":"WDJB-MJHT"}' });
  check(crudo.status === 403, `sin X-CSRF-Token debe dar 403 (dio ${crudo.status})`);
  await esperar(() => api.borrarCuenta(), 409); // propuesta: con suscripcion activa
  await api.logout();
  await esperar(() => api.sesion(), 401);
  await esperar(() => api.estadoPago(intento), 401);
  const desafio = await api.loginPaso1({ correo: 'nueva@example.test', contrasena: 'una-contrasena-larga-1' });
  await api.loginPaso2({ desafio_id: desafio.desafio_id, codigo: '12345678' });
  check((await api.suscripcion()).derechos.plan_efectivo === 'gratis', 'el pago de otra cuenta no concede acceso');
  for (const id of [intento, 'f'.repeat(32)]) {
    await esperar(() => api.estadoPago(id), 404);
    await esperar(() => api.confirmacion(id), 404);
  }
  const respuestaEstado = await fetch(base + '/v1/suscripciones/estado/' + intento, { headers: { Cookie: cookie() } });
  check(respuestaEstado.headers.get('cache-control') === 'no-store', 'estado: cache desactivada también en 404');
  const cancelado = await api.checkout(checkoutBody('paypal', 'b'.repeat(32), pago));
  await consultarRetorno('retorno', cancelado.intento_id);
  check((await api.estadoPago(cancelado.intento_id)).estado === 'en_navegador', 'retorno de PayPal por sí solo no mueve derechos');
  await consultarRetorno('cancelacion', cancelado.intento_id);
  check((await api.estadoPago(cancelado.intento_id)).estado === 'cancelado', 'cancelación inicial se refleja en estado');
  check((await api.suscripcion()).derechos.plan_efectivo === 'gratis', 'cancelar intento no concede derechos');
  const pp = await api.checkout(checkoutBody('paypal', 'c'.repeat(32), pago));
  check(pp.proveedor === 'paypal' && new URL(pp.checkout_url).origin === base, 'PayPal usa el proveedor solicitado y un destino local de prueba');
  const rr = await simularAprobacion(pp);
  check(new URL(rr.headers.get('location')).pathname === '/v1/suscripciones/paypal/retorno', 'el mock vuelve por la URL pactada');
  await consultarRetorno('retorno', pp.intento_id);
  await esperar(() => api.confirmacion(pp.intento_id), 409);
  await new Promise((r) => setTimeout(r, 400));
  check((await api.estadoPago(pp.intento_id)).estado === 'confirmado', 'PayPal confirmado tras el evento simulado');
  await consultarRetorno('cancelacion', pp.intento_id);
  check((await api.estadoPago(pp.intento_id)).estado === 'confirmado', 'cancelación tardía no retrocede el pago confirmado');
  check((await api.confirmacion(pp.intento_id)).intento_id === pp.intento_id, 'confirmación conservable de PayPal');
  check((await api.suscripcion()).proveedor === 'paypal', 'la cuenta informa el proveedor de su suscripción');
  await esperar(() => api.portal(), 409);
  await api.reembolso({ ruta: 'garantia_7d', motivo_codigo: 'garantia_sin_motivo' });
  await api.cancelarSuscripcion();
  const sinRenovacion = await api.suscripcion();
  check(sinRenovacion.cancel_at_period_end && sinRenovacion.derechos.plan_efectivo === 'premium', 'cancelar PayPal preserva el período pagado');
  await esperar(() => api.checkout(checkoutBody('stripe', 'd'.repeat(32), pago)), 409);
} catch (e) { check(false, 'escenario interrumpido: ' + (e.stack || e)); }
server.close();
for (const id of usadas) check(vistos.has(id), `${id}: el escenario no ejercito esta operacion`);
console.log(`C. escenario validado contra esquemas; operaciones ejercitadas: ${[...vistos].filter((v) => usadas.includes(v)).length}/${usadas.length}`);

// ---- D. divergencias propuestas
const prop = Object.entries(ROUTES).filter(([, r]) => r.proposed);
for (const [id, r] of prop) check(!ops[id] && !Object.values(ops).some((o) => o.path === r.path && o.metodo === r.method), `${id}: ya existe en el contrato; quitar 'proposed'`);
console.log(`D. rutas PROPUESTAS (no existen en el OpenAPI): ${prop.map(([id, r]) => `${r.method} ${r.path}`).join(', ')}`);

console.log(fallos ? `\nCONTRATO: ${fallos} fallo(s), ${ok} comprobaciones ok` : `\nCONTRATO OK: ${ok} comprobaciones, 0 fallos`);
process.exit(fallos ? 1 : 0);
