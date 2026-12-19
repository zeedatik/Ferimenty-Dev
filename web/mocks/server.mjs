#!/usr/bin/env node
// Servidor de mocks sin dependencias: sirve web/public y simula el contrato del Cloud (docs/contratos/cloud-api.openapi.yaml)
// en el MISMO origen, como lo hara el servicio real. Datos en memoria; los "correos" quedan en /__mock/outbox.
//   node web/mocks/server.mjs            (puerto 8788; PORT=..., MOCK_AUTOLOGIN=1, MOCK_CONFIRM_MS=6000,
//                                          MOCK_DECISION=303|json, MOCK_W0_CAP=50)
// Cuenta de demostracion: demo@example.test / contrasena-de-demo-1 ; codigo de acceso: 12345678
import { createServer } from 'node:http';
import { readFileSync, existsSync, statSync } from 'node:fs';
import { createHash, randomBytes } from 'node:crypto';
import { dirname, extname, join, resolve, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const PUB = resolve(HERE, '../public');
const LEGAL_DIR = resolve(HERE, '../../docs/legal');
export const CSP = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; upgrade-insecure-requests";
const TYPES = { '.html': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8', '.xml': 'application/xml', '.ico': 'image/x-icon' };
const sha = (s) => createHash('sha256').update(s).digest('hex');
const rid = (n = 16) => randomBytes(n).toString('hex');

const MANIFEST = { terminos: 'terminos-y-condiciones.md', contrato_licencia: 'contrato-de-usuario-licencia-de-uso.md', uso_aceptable: 'politica-de-uso-aceptable.md', reembolsos_bajas: 'politica-de-reembolsos-y-bajas.md', privacidad: 'politica-de-privacidad.md', cookies: 'politica-de-cookies.md', voz_clonada: 'politica-de-voz-clonada-y-consentimiento.md' };
const SINTETICOS = { mayoria_edad: 'Declaro que soy mayor de 18 años, o de la mayoría de edad de mi país si es mayor.', renovacion_automatica: 'Autorización de cobro recurrente con precio y periodicidad.' };
const VERSION = 'borrador-2026-11';
function doc(codigo, modo = 'aceptacion') {
  const texto = SINTETICOS[codigo] ?? readFileSync(join(LEGAL_DIR, MANIFEST[codigo]), 'utf8');
  return { documento_codigo: codigo, version: VERSION, idioma: 'es', sha256: sha(texto), modo };
}
const MOMENTOS = {
  registro: () => [doc('mayoria_edad'), doc('terminos'), doc('contrato_licencia'), doc('uso_aceptable'), doc('privacidad', 'informativo'), doc('cookies', 'informativo')],
  instalacion: () => MOMENTOS.registro(),
  pago: () => [doc('terminos'), doc('contrato_licencia'), doc('uso_aceptable'), doc('reembolsos_bajas'), doc('privacidad', 'informativo'), doc('renovacion_automatica')],
  reaceptacion: () => [doc('terminos'), doc('contrato_licencia'), doc('uso_aceptable'), doc('reembolsos_bajas'), doc('privacidad', 'informativo'), doc('voz_clonada')],
};

export function createMock({ autologin = false, confirmMs = 6000, w0Cap = 50, paypal = false, adminSession = false, transfer = false } = {}) {
  const users = new Map([['demo@example.test', { usuario: 'demo', pass: 'contrasena-de-demo-1' }]]);
  const desafios = new Map(); const sessions = new Map(); const outbox = [];
  const w0 = { pend: new Map(), conf: new Set(), baja: new Set() };
  const intentos = new Map(); const suscripciones = new Map(); const userCodes = new Map([['WDJB-MJHT', false]]);
  const demo = { dispositivos: [{ vinculo_id: 'v1', equipo: 'Equipo …a1b2c3 · 2026-11-18 09:14', creado_en: '2026-11-18T15:14:00Z', ultimo_uso_dia: '2026-11-20' }, { vinculo_id: 'v2', equipo: 'Equipo …d4e5f6 · 2026-11-10 20:02', creado_en: '2026-11-11T02:02:00Z' }], cuentaBorrada: false };
  const socialNetworks = [
    { id: 'red-a', nombre: 'Red de ejemplo A', url: 'https://example.test/zeedatik-a' },
    { id: 'red-b', nombre: 'Red de ejemplo B', url: 'https://example.test/zeedatik-b' },
  ];
  const socialClaims = new Map();
  let autoSession = null;

  const json = (res, status, body, extra = {}) => { res.writeHead(status, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store', ...extra }); res.end(JSON.stringify(body)); };
  const problem = (res, status, code, detail = 'Error simulado.', extra = {}) => json(res, status, { type: `https://ferimenty.com/errores/${code}`, title: detail, status, code, detail, request_id: 'req_' + rid(4), ...extra }, { 'Content-Type': 'application/problem+json', 'Cache-Control': 'no-store', ...(extra.retry_after_s ? { 'Retry-After': String(extra.retry_after_s) } : {}) });
  const readBody = (req) => new Promise((ok) => { let b = ''; req.on('data', (c) => { b += c; if (b.length > 1e6) req.destroy(); }); req.on('end', () => { try { ok(b ? JSON.parse(b) : {}); } catch { ok(null); } }); });
  const cookie = (req) => Object.fromEntries((req.headers.cookie || '').split(/;\s*/).filter(Boolean).map((c) => c.split('=').map(decodeURIComponent).slice(0, 2)));
  function session(req) {
    const sid = cookie(req)['__Host-fsid'] || cookie(req).fsid;
    if (sid && sessions.has(sid)) return sessions.get(sid);
    if (autologin) { autoSession ||= { id: 'auto', cuenta: 'demo@example.test', usuario: 'demo', csrf: 'csrf-autologin', expira: Date.now() + 864e5 }; return autoSession; }
    return null;
  }
  const sesionBody = (s) => ({ autenticado: true, usuario: s.usuario, rol: adminSession && s.id === 'auto' ? 'admin' : 'usuario', expira_en: new Date(s.expira).toISOString(), csrf_token: s.csrf });
  const mail = (tipo, to, dato) => { outbox.push({ tipo, to, ...dato }); };

  const proveedores = [...(paypal ? ['stripe', 'paypal'] : ['stripe']), ...(transfer ? ['transferencia'] : [])];
  const transferencias = new Map();
  const estadoWeb = (id) => '/cuenta/suscripcion/estado?intento=' + id;
  const redirigir = (res, req, ruta) => {
    res.writeHead(303, { Location: new URL(ruta, `http://${req.headers.host}`).href, 'Cache-Control': 'no-store', 'Referrer-Policy': 'no-referrer' });
    res.end();
  };
  const terminal = (intento) => ['cancelado', 'expirado', 'fallido', 'confirmado'].includes(intento.estado);
  function vencer(intento) {
    if (!terminal(intento) && Date.now() >= intento.expira) intento.estado = 'expirado';
  }
  function simularPago(intento) {
    vencer(intento);
    if (intento.estado !== 'en_navegador') return;
    intento.estado = 'pagado_pendiente_webhook';
    setTimeout(() => {
      if (intento.estado !== 'pagado_pendiente_webhook') return;
      const cobrado = new Date();
      const fin = new Date(cobrado.getTime() + (intento.plan === 'anual' ? 365 : 30) * 864e5).toISOString();
      Object.assign(intento, { estado: 'confirmado', cobrado: cobrado.toISOString(), fin });
      suscripciones.set(intento.cuenta, { proveedor: intento.proveedor, plan: intento.plan, moneda: intento.moneda, fin, cancelada: false });
    }, confirmMs).unref();
  }
  async function api(req, res, url) {
    const m = req.method; const p = url.pathname;
    const body = ['POST', 'PUT', 'PATCH', 'DELETE'].includes(m) ? await readBody(req) : {};
    if (body === null) return problem(res, 400, 'validacion', 'JSON inválido.');
    const need = (...ks) => ks.every((k) => body[k] !== undefined && body[k] !== null);
    const auth = () => {
      const s = session(req);
      if (!s) { problem(res, 401, 'no_autenticado', 'Autenticación requerida.'); return null; }
      if (m !== 'GET' && req.headers['x-csrf-token'] !== s.csrf) { problem(res, 403, 'csrf_invalido', 'Falta o no coincide el token CSRF.'); return null; }
      return s;
    };
    let mt;
    if (m === 'GET' && p === '/v1/legal/documentos/vigentes') {
      const f = MOMENTOS[url.searchParams.get('momento')];
      return f ? json(res, 200, f()) : problem(res, 400, 'validacion', 'Momento no válido.');
    }
    if (m === 'POST' && p === '/v1/web/registro') {
      if (!need('correo', 'usuario', 'contrasena', 'aceptaciones') || body.contrasena.length < 12 || !/@/.test(body.correo)) return problem(res, 400, 'validacion', 'La solicitud no cumple el esquema.');
      if (!body.aceptaciones.some((a) => a.documento_codigo === 'mayoria_edad')) return problem(res, 422, 'aceptaciones_faltantes', 'Faltan aceptaciones obligatorias vigentes.');
      if (!users.has(body.correo)) { users.set(body.correo, { usuario: body.usuario, pass: body.contrasena }); mail('verificacion', body.correo, { token: 'ok-token' }); }
      return json(res, 202, { ok: true });
    }
    if (m === 'POST' && p === '/v1/web/verificar-correo') return body.token === 'ok-token' ? (res.writeHead(204), res.end()) : problem(res, 410, 'ticket_expirado', 'El enlace venció.');
    if (m === 'POST' && p === '/v1/web/login/paso1') {
      if (!need('correo', 'contrasena')) return problem(res, 400, 'validacion');
      const u = users.get(body.correo); const ok = !!u && u.pass === body.contrasena; const id = rid();
      desafios.set(id, { correo: ok ? body.correo : null, intentos: 0 });
      if (ok) mail('codigo', body.correo, { codigo: '12345678' });
      return json(res, 200, { desafio_id: id, mensaje: 'Si los datos son correctos, recibirás un código por correo.' });
    }
    if (m === 'POST' && p === '/v1/web/login/paso2') {
      const d = desafios.get(body.desafio_id);
      if (!need('desafio_id', 'codigo') || !/^[0-9]{8}$/.test(body.codigo)) return problem(res, 400, 'validacion');
      if (!d || d.intentos >= 5 || !d.correo || body.codigo !== '12345678') { if (d) d.intentos++; return problem(res, 401, 'no_autenticado', 'Código incorrecto o vencido.'); }
      desafios.delete(body.desafio_id);
      const s = { id: rid(), cuenta: d.correo, usuario: users.get(d.correo).usuario, csrf: rid(), expira: Date.now() + 864e5 }; sessions.set(s.id, s);
      return json(res, 200, sesionBody(s), { 'Set-Cookie': `__Host-fsid=${s.id}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=86400` });
    }
    if (m === 'GET' && p === '/v1/web/sesion') { const s = session(req); return s ? json(res, 200, sesionBody(s)) : problem(res, 401, 'no_autenticado', 'Autenticación requerida.'); }
    if (m === 'POST' && p === '/v1/web/logout') { const s = auth(); if (!s) return; sessions.delete(s.id); res.writeHead(204, { 'Set-Cookie': '__Host-fsid=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0' }); return res.end(); }
    if (m === 'POST' && p === '/v1/web/recuperar') { if (!need('correo')) return problem(res, 400, 'validacion'); mail('recuperacion', body.correo, { token: 'rec-token' }); return json(res, 202, { ok: true }); }
    if (m === 'POST' && p === '/v1/web/recuperar/confirmar') {
      if (!need('token', 'contrasena_nueva') || body.contrasena_nueva.length < 12) return problem(res, 400, 'validacion');
      if (body.token !== 'rec-token') return problem(res, 410, 'ticket_expirado', 'El enlace venció.');
      sessions.clear(); res.writeHead(204); return res.end();
    }
    if (m === 'POST' && p === '/v1/web/vincular/codigo') {
      const s = auth(); if (!s) return;
      if (!need('user_code') || !userCodes.has(String(body.user_code).toUpperCase())) return problem(res, 404, 'no_encontrado', 'Código no válido.');
      return json(res, 200, { equipo: 'Equipo …9f8e7d · hoy', solicitado_en: new Date().toISOString(), dispositivos_activos: demo.dispositivos.length, dispositivos_max: 3 });
    }
    if (m === 'POST' && p === '/v1/web/vincular/codigo/decision') { const s = auth(); if (!s) return; if (!need('user_code') || !['aprobar', 'rechazar'].includes(body.decision)) return problem(res, 400, 'validacion'); if (!userCodes.has(body.user_code)) return problem(res, 404, 'no_encontrado'); return json(res, 200, { ok: true }); }
    if (m === 'GET' && p === '/v1/web/dispositivos') { const s = auth(); if (!s) return; return json(res, 200, demo.dispositivos); }
    if ((mt = /^\/v1\/web\/dispositivos\/([^/]+)$/.exec(p)) && m === 'DELETE') { const s = auth(); if (!s) return; const i = demo.dispositivos.findIndex((d) => d.vinculo_id === mt[1]); if (i < 0) return problem(res, 404, 'no_encontrado'); demo.dispositivos.splice(i, 1); res.writeHead(204); return res.end(); }
    if (p.startsWith('/v1/web/soporte/')) {
      const s = auth(); if (!s) return;
      if (!adminSession || s.id !== 'auto') return problem(res, 403, 'prohibido');
      if ((mt = /^\/v1\/web\/soporte\/transferencias\/(FER-[0-9A-F]{6})\/(confirmar|rechazar)$/.exec(p)) && m === 'POST') {
        const t = transferencias.get(mt[1]);
        if (!t) return problem(res, 404, 'no_encontrado');
        if (mt[2] === 'rechazar') { t.estado = 'cancelado'; res.writeHead(204); return res.end(); }
        if (!need('importe_recibido_minor') || body.importe_recibido_minor !== t.minor) return problem(res, 422, 'validacion');
        if (t.estado !== 'confirmado') {
          t.estado = 'confirmado';
          suscripciones.set(t.cuenta, { proveedor: 'transferencia', plan: t.plan, moneda: t.moneda, fin: new Date(Date.now() + (t.plan === 'mensual' ? 30 : 365) * 864e5).toISOString(), cancelada: true });
        }
        res.writeHead(204); return res.end();
      }
      if (p.endsWith('/metricas')) return json(res, 200, {
        registrados: 3, activos: 2, pendientes: 0, suspendidos: 1, cerrados: 0, premium_pagado: 1, premium_promocional: 0, premium_dominio: 0,
      });
      if (p.endsWith('/usuarios')) return json(res, 200, {
        usuarios: [
          { id: 'a'.repeat(24), usuario: 'marina', correo: 'marina@example.test', estado: 'activa', creado_en: '2026-11-21T12:00:00Z', correo_verificado: true, es_admin: false, acceso: 'pago', version: 1 },
          { id: 'b'.repeat(24), usuario: 'daniel', correo: 'daniel@example.test', estado: 'suspendida', creado_en: '2026-11-23T12:00:00Z', correo_verificado: true, es_admin: false, acceso: 'gratis', version: 2 },
        ], siguiente: null,
      });
    }
    if (p === '/v1/web/promos/social' || p.startsWith('/v1/web/promos/social/')) {
      const s = auth(); if (!s) return;
      if (p.startsWith('/v1/web/promos/social/revision')) {
        if (adminSession && s.id === 'auto' && m === 'GET') return json(res, 200, []);
        return problem(res, 403, 'prohibido');
      }
      if (p.endsWith('/canje')) return problem(res, 409, 'operacion_distinta');
      const list = socialClaims.get(s.cuenta) || [];
      if (m === 'POST') {
        if (!Array.isArray(body.solicitudes) || !body.solicitudes.length ||
          body.solicitudes.some((item) => !socialNetworks.some((net) => net.id === item.red) || !item.usuario)) {
          return problem(res, 400, 'validacion');
        }
        for (const { red, usuario } of body.solicitudes) {
          if (list.some((claim) => claim.red === red)) continue;
          list.push({ id: rid(16), red, usuario, nombre: socialNetworks.find((net) => net.id === red).nombre, estado: 'pendiente', dias: 1 });
        }
        socialClaims.set(s.cuenta, list);
      }
      return json(res, 200, { redes: socialNetworks, cupones: list, premium_desde: null, premium_hasta: null });
    }
    if (m === 'GET' && p === '/v1/web/referidos') { const s = auth(); if (!s) return; return json(res, 200, { codigo: 'K7M2QX9R4T', tipo_actual: suscripciones.get(s.cuenta) ? 'P' : 'F', dueno_tipo: 'cuenta', canjes_contados: 2, ciclo_actual: { n: 2, de: 5 }, pases: { inventario: 1, ganados_este_mes: 1 }, avisos: ['pendiente_24h'] }); }
    if (m === 'DELETE' && p === '/v1/web/cuenta') { const s = auth(); if (!s) return; if (suscripciones.get(s.cuenta)) return problem(res, 409, 'conflicto', 'Cancela tu suscripción antes.'); sessions.delete(s.id); res.writeHead(204); return res.end(); }
    if (m === 'GET' && p === '/v1/suscripciones/mia') {
      const s = auth(); if (!s) return;
      const sub = suscripciones.get(s.cuenta);
      if (!sub) return json(res, 200, { proveedores_habilitados: proveedores, estado_proveedor: 'sin_suscripcion', derechos: { version: 1, plan_efectivo: 'gratis', esfuerzo_max: 'medium', bloqueos: [], videos_extra: 0, puede_invitar_premium: false }, reembolso_elegible: [] });
      return json(res, 200, { proveedores_habilitados: proveedores, proveedor: sub.proveedor, estado_proveedor: sub.cancelada ? 'canceled' : 'active', plan: sub.plan, moneda: sub.moneda, periodo_actual_fin: sub.fin, cancel_at_period_end: sub.cancelada, derechos: { version: 2, plan_efectivo: 'premium', esfuerzo_max: 'high', premium_hasta_nominal: sub.fin, bloqueos: [], videos_extra: 0, puede_invitar_premium: true }, proximo_aviso: null, reembolso_elegible: ['garantia_7d'] });
    }
    if (m === 'POST' && p === '/v1/suscripciones/checkout') {
      const s = auth(); if (!s) return;
      const proveedor = body.proveedor ?? 'stripe';
      if (!proveedores.includes(proveedor)) return problem(res, 409, 'proveedor_no_disponible');
      const legales = MOMENTOS.pago().filter((d) => d.modo === 'aceptacion');
      if (!need('plan', 'moneda', 'oferta_id', 'idioma', 'aceptaciones', 'importe_visible_minor')
          || !Array.isArray(body.aceptaciones)
          || !legales.every((doc) => body.aceptaciones.some((a) => a.documento_codigo === doc.documento_codigo
            && a.version === doc.version && a.idioma === doc.idioma && a.sha256 === doc.sha256))) {
        return problem(res, 422, 'aceptaciones_faltantes', 'Faltan aceptaciones obligatorias vigentes.');
      }
      const id = body.intento_id || rid();
      const previo = intentos.get(id);
      if (previo) vencer(previo);
      const datos = JSON.stringify({ ...body, proveedor });
      if (previo && (previo.cuenta !== s.cuenta || previo.datos !== datos || terminal(previo))) {
        return problem(res, 409, 'intento_no_pagable');
      }
      const sub = suscripciones.get(s.cuenta);
      if (!previo && sub && (!sub.cancelada || Date.parse(sub.fin) > Date.now())) return problem(res, 409, 'suscripcion_activa');
      if (!previo && [...intentos.values()].some((it) => { vencer(it); return it.cuenta === s.cuenta && !terminal(it); })) {
        return problem(res, 409, 'checkout_en_curso');
      }
      const it = previo ?? { cuenta: s.cuenta, proveedor, datos, plan: body.plan, moneda: body.moneda, minor: body.importe_visible_minor, estado: 'en_navegador', expira: Date.now() + 18e5 };
      intentos.set(id, it);
      return json(res, 201, { intento_id: id, proveedor, checkout_url: `http://${req.headers.host}/__mock/pago/${id}`, expira_en: new Date(it.expira).toISOString() });
    }
    if (m === 'POST' && p === '/v1/suscripciones/transferencia') {
      const s = auth(); if (!s) return;
      if (!proveedores.includes('transferencia')) return problem(res, 404, 'no_encontrado');
      const legales = MOMENTOS.pago().filter((d) => d.modo === 'aceptacion');
      if (!need('plan', 'moneda', 'oferta_id', 'idioma', 'aceptaciones', 'importe_visible_minor')
          || !legales.every((doc) => (body.aceptaciones || []).some((a) => a.documento_codigo === doc.documento_codigo
            && a.version === doc.version && a.idioma === doc.idioma && a.sha256 === doc.sha256))) {
        return problem(res, 422, 'aceptaciones_faltantes', 'Faltan aceptaciones obligatorias vigentes.');
      }
      const sub = suscripciones.get(s.cuenta);
      if (sub && (!sub.cancelada || Date.parse(sub.fin) > Date.now())) return problem(res, 409, 'suscripcion_activa');
      if ([...transferencias.values()].some((t) => t.cuenta === s.cuenta && t.estado === 'creado' && t.expira > Date.now())) return problem(res, 409, 'intento_en_curso');
      const codigo = 'FER-' + rid(3).toUpperCase();
      const expira = Date.now() + 7 * 864e5;
      transferencias.set(codigo, { cuenta: s.cuenta, plan: body.plan, moneda: body.moneda, minor: body.importe_visible_minor, estado: 'creado', expira });
      return json(res, 201, { intento_id: body.intento_id || rid(), codigo, concepto: `${codigo} ${s.correo ?? 'cuenta@example.test'}`, importe_visible_minor: body.importe_visible_minor, moneda: body.moneda, expira_en: new Date(expira).toISOString() });
    }
    if ((mt = /^\/v1\/suscripciones\/(estado|confirmacion)\/([0-9a-f]{32})$/.exec(p)) && m === 'GET') {
      const s = auth(); if (!s) return;
      const [ , accion, id] = mt;
      const it = intentos.get(id);
      if (!it || it.cuenta !== s.cuenta) return problem(res, 404, 'no_encontrado');
      vencer(it);
      if (accion === 'estado') return json(res, 200, { intento_id: id, estado: it.estado });
      if (it.estado !== 'confirmado') return problem(res, 409, 'conflicto', 'Pago aún sin confirmar.');
      return json(res, 200, { intento_id: id, plan: it.plan, moneda: it.moneda, importe_final_minor: it.minor, impuesto_minor: 0, descuento_minor: 0, fecha_primer_cobro: it.cobrado, fecha_renovacion: it.fin, descriptor: 'FERIMENTY (demo)', firma: 'ZmlybWFkZW1v', kid: 'demo-1' });
    }
    if ((mt = /^\/v1\/suscripciones\/paypal\/(retorno|cancelacion)$/.exec(p)) && m === 'GET') {
      const id = url.searchParams.get('intento');
      const it = intentos.get(id);
      if (!it || it.proveedor !== 'paypal') return problem(res, 404, 'no_encontrado');
      vencer(it);
      if (mt[1] === 'cancelacion' && it.estado === 'en_navegador') it.estado = 'cancelado';
      return redirigir(res, req, estadoWeb(id));
    }
    if (m === 'POST' && p === '/v1/suscripciones/cancelar') {
      const s = auth(); if (!s) return;
      if (!suscripciones.get(s.cuenta)) return problem(res, 404, 'no_encontrado');
      suscripciones.get(s.cuenta).cancelada = true;
      return json(res, 202, { ok: true });
    }
    if (m === 'POST' && p === '/v1/suscripciones/portal') {
      const s = auth(); if (!s) return;
      if (!suscripciones.get(s.cuenta)) return problem(res, 404, 'no_encontrado');
      if (suscripciones.get(s.cuenta).proveedor === 'paypal') return problem(res, 409, 'portal_no_disponible_proveedor');
      return json(res, 201, { portal_url: `http://${req.headers.host}/cuenta/` });
    }
    if (m === 'POST' && p === '/v1/suscripciones/reembolso') { const s = auth(); if (!s) return; if (!need('ruta', 'motivo_codigo')) return problem(res, 400, 'validacion'); return json(res, 202, { reembolso_id: 'rf_' + rid(4), estado: 'solicitado' }); }
    if (m === 'POST' && p === '/v1/aceptaciones') { const s = auth(); if (!s) return; if (!need('aceptaciones') || !body.aceptaciones.length) return problem(res, 422, 'aceptaciones_faltantes'); return json(res, 201, { ok: true }); }
    if (m === 'POST' && p === '/v1/registro-anticipado') {
      if (!need('correo', 'consentimiento', 'captcha_token') || !/@/.test(body.correo) || !body.consentimiento.sha256) return problem(res, 400, 'validacion');
      if (!w0.conf.has(body.correo) && !w0.baja.has(body.correo)) { const t = rid(8); w0.pend.set(t, { correo: body.correo, hasta: Date.now() + 48 * 36e5 }); mail('w0', body.correo, { token: t }); }
      return json(res, 202, { ok: true });
    }
    if (m === 'POST' && p === '/v1/registro-anticipado/confirmar') {
      const t = url.searchParams.get('token'); const e = w0.pend.get(t);
      if (!t) return problem(res, 400, 'validacion'); if (!e || e.hasta < Date.now()) return problem(res, 410, 'ticket_expirado');
      if (w0.conf.size >= w0Cap) return problem(res, 409, 'cupo_lleno', 'El cupo está lleno.');
      w0.conf.add(e.correo); w0.pend.delete(t); return json(res, 200, { ok: true });
    }
    if (m === 'POST' && p === '/v1/registro-anticipado/baja') { const t = url.searchParams.get('token'); if (!t) return problem(res, 400, 'validacion'); return json(res, 200, { ok: true }); }
    return problem(res, 404, 'no_encontrado', 'Operación no simulada.');
  }

  function estatico(req, res, url) {
    let rel = normalize(decodeURIComponent(url.pathname)).replace(/^(\.\.[/\\])+/, '');
    let file = join(PUB, rel);
    if (!file.startsWith(PUB)) { res.writeHead(403); return res.end(); }
    if (existsSync(file) && statSync(file).isDirectory()) { if (!url.pathname.endsWith('/')) { res.writeHead(301, { Location: url.pathname + '/' + url.search }); return res.end(); } file = join(file, 'index.html'); }
    let status = 200;
    if (!existsSync(file)) { file = join(PUB, '404.html'); status = 404; }
    const ext = extname(file);
    const headers = { 'Content-Type': TYPES[ext] || 'application/octet-stream', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', 'Referrer-Policy': 'no-referrer', 'X-Frame-Options': 'DENY', 'Permissions-Policy': 'camera=(), microphone=(), geolocation=(), payment=()' };
    if (ext === '.html') headers['Content-Security-Policy'] = CSP;
    res.writeHead(status, headers); res.end(readFileSync(file));
  }

  const server = createServer(async (req, res) => {
    try {
      const url = new URL(req.url, `http://${req.headers.host || 'localhost'}`);
      const pago = /^\/__mock\/pago\/([0-9a-f]{32})(?:\/(aprobar|cancelar))?$/.exec(url.pathname);
      if (pago) {
        const [, id, accion] = pago;
        const it = intentos.get(id);
        if (!it || it.cuenta !== session(req)?.cuenta) return problem(res, 404, 'no_encontrado');
        if (req.method === 'POST' && accion) {
          if (accion === 'aprobar') simularPago(it);
          if (it.proveedor === 'paypal') return redirigir(res, req, `/v1/suscripciones/paypal/${accion === 'aprobar' ? 'retorno' : 'cancelacion'}?intento=${id}`);
          if (accion === 'cancelar' && it.estado === 'en_navegador') it.estado = 'cancelado';
          return redirigir(res, req, estadoWeb(id));
        }
        if (req.method !== 'GET' || accion) return problem(res, 404, 'no_encontrado');
        res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Content-Security-Policy': CSP, 'Cache-Control': 'no-store', 'Referrer-Policy': 'no-referrer' });
        return res.end(`<!doctype html><html lang="es"><meta charset="utf-8"><title>Pago simulado</title><main><h1>Pago simulado</h1><p>Esta pantalla no realiza cobros ni se conecta a una pasarela.</p><form method="post" action="/__mock/pago/${id}/aprobar"><button>Aprobar pago de prueba</button></form><form method="post" action="/__mock/pago/${id}/cancelar"><button>Cancelar prueba</button></form></main></html>`);
      }
      if (url.pathname === '/__mock/outbox') return json(res, 200, outbox);
      if (url.pathname.startsWith('/v1/')) return await api(req, res, url);
      return estatico(req, res, url);
    } catch (e) { console.error(e); if (!res.headersSent) res.writeHead(500); res.end(); }
  });
  return { server, outbox, state: { users, sessions, demo, w0 } };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const port = Number(process.env.PORT || 8788);
  const { server } = createMock({ autologin: process.env.MOCK_AUTOLOGIN === '1', confirmMs: Number(process.env.MOCK_CONFIRM_MS || 6000), w0Cap: Number(process.env.MOCK_W0_CAP || 50), paypal: process.env.MOCK_PAYPAL === '1', transfer: process.env.MOCK_TRANSFER === '1' });
  server.listen(port, '127.0.0.1', () => console.log(`Mock del Cloud + sitio en http://127.0.0.1:${port}  (demo@example.test / contrasena-de-demo-1, codigo 12345678)`));
}
