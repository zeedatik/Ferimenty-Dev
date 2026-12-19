// Utilidades de interfaz. Regla: jamas innerHTML ni insertAdjacentHTML; todo se construye con textContent.
import { api, ApiError } from './api.js';

export const $ = (sel, root = document) => root.querySelector(sel);
export const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];

export function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === false || v === null || v === undefined) continue;
    if (k === 'class') el.className = v;
    else if (k === 'text') el.textContent = v;
    else if (k.startsWith('on')) throw new Error('Sin manejadores en linea');
    else el.setAttribute(k, v === true ? '' : String(v));
  }
  for (const c of children.flat()) if (c !== null && c !== undefined && c !== false) el.append(c.nodeType ? c : document.createTextNode(String(c)));
  return el;
}
export function clear(el) { while (el.firstChild) el.firstChild.remove(); return el; }

export const LEGAL_SLUGS = {
  terminos: 'terminos', contrato_licencia: 'contrato', uso_aceptable: 'uso-aceptable', reembolsos_bajas: 'reembolsos',
  privacidad: 'privacidad', cookies: 'cookies', voz_clonada: 'voz-clonada', contenido_moderacion: 'contenido-moderacion',
};
export const LEGAL_LABELS = {
  mayoria_edad: 'Declaro que soy mayor de 18 años, o de la mayoría de edad de mi país si es mayor.',
  terminos: 'Términos y Condiciones', contrato_licencia: 'Contrato de usuario y licencia de uso',
  uso_aceptable: 'Política de uso aceptable', reembolsos_bajas: 'Política de reembolsos, cancelación y bajas',
  privacidad: 'Política de privacidad', cookies: 'Política de cookies', voz_clonada: 'Política de voz clonada y consentimiento',
  contenido_moderacion: 'Política de contenido y moderación', renovacion_automatica: 'Renovación automática',
  ejecucion_inmediata: 'Uso inmediato y renuncia al desistimiento donde la ley lo permita',
};

/** Mensaje en espanol para un error de la API. Nunca eco de datos del servidor salvo `detail` fijo. */
export function mensajeError(err, contexto = {}) {
  if (!(err instanceof ApiError)) return 'Ocurrió un error inesperado. Inténtalo de nuevo.';
  if (err.code === 'captcha_pendiente') return 'Completa la verificación antes de continuar.';
  if (err.status === 0) return 'No pudimos conectarnos. Revisa tu conexión e inténtalo de nuevo.';
  if (err.status === 429) return `Demasiados intentos desde esta red. Espera ${err.retryAfter ? err.retryAfter + ' segundos' : 'un momento'} e inténtalo de nuevo.`;
  if (err.status >= 500) return 'El servicio no está disponible en este momento. Inténtalo más tarde.';
  if (contexto[err.code]) return contexto[err.code];
  if (contexto[err.status]) return contexto[err.status];
  if (err.status === 401) return 'Tu sesión terminó. Inicia sesión de nuevo.';
  if (err.status === 422 && err.code === 'aceptaciones_faltantes') return 'Falta marcar alguna aceptación obligatoria.';
  if (err.status === 400) return 'Revisa los datos: algo no cumple el formato esperado.';
  return 'No pudimos completar la acción. Inténtalo de nuevo.';
}

/** Muestra un aviso en un contenedor `.notice` existente (role=alert para errores, status para el resto). */
export function aviso(el, tipo, titulo, texto) {
  clear(el);
  el.className = 'notice' + (tipo === 'error' ? ' notice--error' : '');
  el.setAttribute('role', tipo === 'error' ? 'alert' : 'status');
  el.hidden = false;
  if (titulo) el.append(h('strong', { text: titulo }));
  if (texto) el.append(h('p', { text: texto }));
  return el;
}
export function ocultar(el) { el.hidden = true; clear(el); }

export function ocupado(btn, on, textoOcupado = 'Un momento…') {
  if (on) { btn.dataset.label = btn.textContent; btn.textContent = textoOcupado; btn.setAttribute('aria-disabled', 'true'); btn.disabled = true; }
  else { btn.textContent = btn.dataset.label || btn.textContent; btn.removeAttribute('aria-disabled'); btn.disabled = false; }
}

export function errorCampo(input, msg) {
  const id = input.id + '-error';
  let e = document.getElementById(id);
  if (!msg) { input.removeAttribute('aria-invalid'); e?.remove(); return; }
  input.setAttribute('aria-invalid', 'true');
  if (!e) { e = h('p', { id, class: 'hint' }); input.closest('.field')?.append(e); }
  e.textContent = msg;
  const d = (input.getAttribute('aria-describedby') || '').split(' ').filter(Boolean);
  if (!d.includes(id)) input.setAttribute('aria-describedby', [...d, id].join(' '));
}

/** `next` solo admite rutas internas conocidas (sin open redirect). */
export function nextSeguro(valor) {
  if (typeof valor !== 'string') return null;
  if (/^\/cuenta\/suscripcion(?:\/(?:estado|exito|cancelado))?\/?\?intento=[0-9a-f]{32}$/.test(valor)) return valor;
  return /^\/(cuenta|activar|vincular|app\/acceso)\/?(\?[A-Za-z0-9_=&.\-]*)?$|^\/cuenta\/[a-z\/-]*$/.test(valor) && !valor.startsWith('//') ? valor : null;
}
export function irAEntrar() {
  const next = nextSeguro(location.pathname + location.search);
  location.replace('/entrar/' + (next ? '?next=' + encodeURIComponent(next) : ''));
}

/** Exige sesion; si no hay, lleva a /entrar/. Devuelve la sesion. */
export async function exigirSesion() {
  try { return await api.sesion(); }
  catch (e) {
    if (e instanceof ApiError && e.status === 401) { irAEntrar(); return new Promise(() => {}); }
    throw e;
  }
}

export async function sha256hex(texto) {
  const buf = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(texto));
  return [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');
}
export function aleatorioHex(bytes = 16) {
  const a = new Uint8Array(bytes); crypto.getRandomValues(a);
  return [...a].map((b) => b.toString(16).padStart(2, '0')).join('');
}

export function dinero(minor, moneda) {
  return new Intl.NumberFormat('es-MX', { style: 'currency', currency: moneda, currencyDisplay: 'code' }).format(minor / 100);
}
export function fecha(iso) {
  if (!iso) return '—';
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? '—' : new Intl.DateTimeFormat('es-MX', { dateStyle: 'long' }).format(d);
}
export function fechaHora(iso) {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? '—' : new Intl.DateTimeFormat('es-MX', { dateStyle: 'medium', timeStyle: 'short' }).format(d);
}

export function almacen() { // sessionStorage con tolerancia a fallos; solo datos no secretos y efimeros
  return {
    get(k) { try { return sessionStorage.getItem(k); } catch { return null; } },
    set(k, v) { try { sessionStorage.setItem(k, v); } catch { /* sin almacenamiento */ } },
    del(k) { try { sessionStorage.removeItem(k); } catch { /* idem */ } },
  };
}

/**
 * Casillas de aceptacion a partir de `DocumentoVigente[]`. Ninguna premarcada; los documentos informativos
 * solo llevan enlace. Devuelve { docs, listo(), envio() }.
 */
export function pintarAceptaciones(cont, docs, { extra = {} } = {}) {
  clear(cont);
  const marcables = [];
  const fs = h('fieldset', { class: 'checks' }, h('legend', { text: 'Aceptaciones' }));
  for (const d of docs) {
    const slug = LEGAL_SLUGS[d.documento_codigo];
    const etiqueta = LEGAL_LABELS[d.documento_codigo] || d.documento_codigo;
    const enlace = slug ? h('a', { href: `/legal/${slug}/`, target: '_blank', rel: 'noopener noreferrer', text: etiqueta }) : null;
    if (d.modo === 'informativo') {
      fs.append(h('p', { class: 'hint' }, 'Para tu información: ', enlace || etiqueta, ` (versión ${d.version}).`));
      continue;
    }
    const id = 'acepta-' + d.documento_codigo;
    const texto = extra[d.documento_codigo] ? extra[d.documento_codigo]
      : d.documento_codigo === 'mayoria_edad' ? etiqueta
      : ['He leído y acepto: ', enlace || etiqueta, ` (versión ${d.version}).`];
    const input = h('input', { type: 'checkbox', id, name: id, required: true });
    fs.append(h('div', { class: 'check' }, input, h('label', { for: id }, texto)));
    marcables.push({ d, input });
  }
  cont.append(fs);
  return {
    marcables,
    completo: () => marcables.every((m) => m.input.checked),
    envio: () => docs.filter((d) => d.modo !== 'informativo').map((d) => ({ documento_codigo: d.documento_codigo, version: d.version, idioma: d.idioma, sha256: d.sha256 })),
  };
}
