// Unico modulo que habla con el Cloud. Las rutas coinciden con docs/contratos/cloud-api.openapi.yaml
// (lo comprueba web/tests/contract.mjs). Sin dominio fijo: rutas relativas al origen que sirve el sitio.
// Sesion: cookie __Host-fsid (HttpOnly, la gestiona el servidor; el JS nunca la ve). CSRF: doble envio,
// el `csrf_token` que devuelve el servidor se guarda SOLO en memoria y viaja en `X-CSRF-Token`.

/** @typedef {{method:string, path:string, auth:'ninguna'|'sesionWeb', body?:string[], query?:string[], proposed?:boolean, redirect?:'manual'}} Route */

/** @type {Record<string, Route>} */
export const ROUTES = {
  webRegistro: { method: 'POST', path: '/v1/web/registro', auth: 'ninguna', body: ['correo', 'usuario', 'contrasena', 'aceptaciones'] },
  webLoginPaso1: { method: 'POST', path: '/v1/web/login/paso1', auth: 'ninguna', body: ['correo', 'contrasena'] },
  webLoginPaso2: { method: 'POST', path: '/v1/web/login/paso2', auth: 'ninguna', body: ['desafio_id', 'codigo'] },
  webLogout: { method: 'POST', path: '/v1/web/logout', auth: 'sesionWeb' },
  webSesion: { method: 'GET', path: '/v1/web/sesion', auth: 'sesionWeb' },
  webRecuperar: { method: 'POST', path: '/v1/web/recuperar', auth: 'ninguna', body: ['correo'] },
  webRecuperarConfirmar: { method: 'POST', path: '/v1/web/recuperar/confirmar', auth: 'ninguna', body: ['token', 'contrasena_nueva'] },
  webAppConsentimiento: { method: 'GET', path: '/v1/web/app/autorizaciones/{req_id}', auth: 'sesionWeb' },
  webAppDecision: { method: 'POST', path: '/v1/web/app/autorizaciones/{req_id}/decision', auth: 'sesionWeb', body: ['decision'], redirect: 'manual' },
  webVincularCodigo: { method: 'POST', path: '/v1/web/vincular/codigo', auth: 'sesionWeb', body: ['user_code'] },
  webVincularDecision: { method: 'POST', path: '/v1/web/vincular/codigo/decision', auth: 'sesionWeb', body: ['decision'] },
  webDispositivos: { method: 'GET', path: '/v1/web/dispositivos', auth: 'sesionWeb' },
  webDispositivoRevocar: { method: 'DELETE', path: '/v1/web/dispositivos/{vinculo_id}', auth: 'sesionWeb' },
  checkoutCrear: { method: 'POST', path: '/v1/suscripciones/checkout', auth: 'sesionWeb', body: ['proveedor', 'plan', 'moneda', 'oferta_id', 'idioma', 'aceptaciones', 'importe_visible_minor', 'intento_id'] },
  portalCrear: { method: 'POST', path: '/v1/suscripciones/portal', auth: 'sesionWeb' },
  suscripcionMia: { method: 'GET', path: '/v1/suscripciones/mia', auth: 'sesionWeb' },
  suscripcionEstadoWeb: { method: 'GET', path: '/v1/suscripciones/estado/{intento_id}', auth: 'sesionWeb' },
  suscripcionCancelar: { method: 'POST', path: '/v1/suscripciones/cancelar', auth: 'sesionWeb' },
  suscripcionConfirmacion: { method: 'GET', path: '/v1/suscripciones/confirmacion/{intento_id}', auth: 'sesionWeb' },
  reembolsoSolicitar: { method: 'POST', path: '/v1/suscripciones/reembolso', auth: 'sesionWeb', body: ['ruta', 'motivo_codigo', 'comentario'] },
  legalVigentes: { method: 'GET', path: '/v1/legal/documentos/vigentes', auth: 'ninguna', query: ['momento', 'idioma'] },
  aceptacionesReaceptar: { method: 'POST', path: '/v1/aceptaciones', auth: 'sesionWeb', body: ['aceptaciones'] },
  registroAnticipado: { method: 'POST', path: '/v1/registro-anticipado', auth: 'ninguna', body: ['correo', 'consentimiento', 'captcha_token'] },
  registroConfirmar: { method: 'POST', path: '/v1/registro-anticipado/confirmar', auth: 'ninguna', query: ['token'] },
  registroBaja: { method: 'POST', path: '/v1/registro-anticipado/baja', auth: 'ninguna', query: ['token'] },
  // ---- Propuestas: NO existen en el OpenAPI (ver web/README.md, "Divergencias") ----
  webReferidos: { method: 'GET', path: '/v1/web/referidos', auth: 'sesionWeb', proposed: true },
  webCuentaBorrar: { method: 'DELETE', path: '/v1/web/cuenta', auth: 'sesionWeb', proposed: true },
  webVerificarCorreo: { method: 'POST', path: '/v1/web/verificar-correo', auth: 'ninguna', body: ['token'], proposed: true },
};

export class ApiError extends Error {
  constructor(status, problem, retryAfter) {
    super(problem?.detail || problem?.title || `Error ${status}`);
    this.name = 'ApiError';
    this.status = status;
    this.code = problem?.code || (status === 0 ? 'red' : 'desconocido');
    this.retryAfter = retryAfter ?? problem?.retry_after_s ?? null;
    this.requestId = problem?.request_id || null;
  }
}

const state = { csrf: null, fetchImpl: null, base: null };

export function configure({ fetch: f, base } = {}) {
  if (f) state.fetchImpl = f;
  if (base !== undefined) state.base = base;
}
export function setCsrf(token) { state.csrf = token || null; }
export function getCsrf() { return state.csrf; }

function apiBase() {
  if (state.base !== null) return state.base;
  const meta = globalThis.document?.querySelector('meta[name="ferimenty-api-base"]');
  const v = (meta?.getAttribute('content') || '').trim();
  // Solo se admite vacio (mismo origen) o un origen https/http explicito de configuracion de despliegue.
  state.base = /^https?:\/\/[^\s/]+$/.test(v) ? v : '';
  return state.base;
}

function buildUrl(route, params = {}, query = {}) {
  let path = route.path.replace(/\{(\w+)\}/g, (_, k) => {
    if (params[k] === undefined) throw new Error(`Falta el parametro de ruta ${k}`);
    return encodeURIComponent(params[k]);
  });
  const qs = new URLSearchParams();
  for (const k of route.query || []) if (query[k] !== undefined && query[k] !== null) qs.set(k, String(query[k]));
  const s = qs.toString();
  return apiBase() + path + (s ? '?' + s : '');
}

async function request(opId, { params, query, body } = {}) {
  const route = ROUTES[opId];
  if (!route) throw new Error(`Operacion desconocida: ${opId}`);
  const headers = { Accept: 'application/json, application/problem+json' };
  const init = { method: route.method, headers, credentials: 'same-origin', redirect: route.redirect || 'error', cache: 'no-store' };
  if (route.auth === 'sesionWeb' && route.method !== 'GET') {
    if (!state.csrf) await api.sesion().catch(() => {});
    if (state.csrf) headers['X-CSRF-Token'] = state.csrf;
  }
  if (body !== undefined) {
    headers['Content-Type'] = 'application/json';
    init.body = JSON.stringify(body);
  }
  const doFetch = state.fetchImpl || globalThis.fetch.bind(globalThis);
  let res;
  try {
    res = await doFetch(buildUrl(route, params, query), init);
  } catch {
    throw new ApiError(0, null);
  }
  if (res.type === 'opaqueredirect' || res.status === 303) return { redirigido: true }; // 303 del contrato: el navegador oculta Location
  if (res.status === 204) return null;
  let data = null;
  const text = await res.text();
  if (text) { try { data = JSON.parse(text); } catch { data = null; } }
  if (!res.ok) {
    const ra = Number.parseInt(res.headers.get('Retry-After') || '', 10);
    throw new ApiError(res.status, data, Number.isFinite(ra) ? ra : null);
  }
  return data;
}

export const api = {
  // Cuenta y sesion
  registro: (b) => request('webRegistro', { body: b }),
  loginPaso1: (b) => request('webLoginPaso1', { body: b }),
  async loginPaso2(b) { const s = await request('webLoginPaso2', { body: b }); setCsrf(s?.csrf_token); return s; },
  async sesion() { const s = await request('webSesion'); setCsrf(s?.csrf_token); return s; },
  async logout() { await request('webLogout'); setCsrf(null); },
  recuperar: (b) => request('webRecuperar', { body: b }),
  recuperarConfirmar: (b) => request('webRecuperarConfirmar', { body: b }),
  verificarCorreo: (b) => request('webVerificarCorreo', { body: b }), // propuesta
  borrarCuenta: () => request('webCuentaBorrar'), // propuesta
  referidos: () => request('webReferidos'), // propuesta
  // Vinculacion de la app
  consentimientoApp: (reqId) => request('webAppConsentimiento', { params: { req_id: reqId } }),
  decisionApp: (reqId, decision) => request('webAppDecision', { params: { req_id: reqId }, body: { decision } }),
  vincularCodigo: (userCode) => request('webVincularCodigo', { body: { user_code: userCode } }),
  vincularDecision: (decision) => request('webVincularDecision', { body: { decision } }),
  dispositivos: () => request('webDispositivos'),
  revocarDispositivo: (id) => request('webDispositivoRevocar', { params: { vinculo_id: id } }),
  // Suscripcion
  checkout: (b) => request('checkoutCrear', { body: b }),
  portal: () => request('portalCrear'),
  suscripcion: () => request('suscripcionMia'),
  estadoPago: (intentoId) => request('suscripcionEstadoWeb', { params: { intento_id: intentoId } }),
  cancelarSuscripcion: () => request('suscripcionCancelar'),
  confirmacion: (intentoId) => request('suscripcionConfirmacion', { params: { intento_id: intentoId } }),
  reembolso: (b) => request('reembolsoSolicitar', { body: b }),
  // Legal
  legalVigentes: (momento, idioma = 'es') => request('legalVigentes', { query: { momento, idioma } }),
  reaceptar: (aceptaciones) => request('aceptacionesReaceptar', { body: { aceptaciones } }),
  // Lista W0
  w0Apuntar: (b) => request('registroAnticipado', { body: b }),
  w0Confirmar: (token) => request('registroConfirmar', { query: { token } }),
  w0Baja: (token) => request('registroBaja', { query: { token } }),
};
