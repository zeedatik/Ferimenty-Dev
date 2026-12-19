import { challenge } from '../turnstile.js';
import { api, ApiError } from '../api.js';
import { $, aviso, ocultar, ocupado, errorCampo, mensajeError, pintarAceptaciones, nextSeguro, almacen, h, clear } from '../ui.js';

const pagina = document.body.dataset.page;
const mem = almacen();

// Si la persona llegó desde la app (activar con código), `next` viaja entre entrar, registro y verificación
// para volver a /activar/ al terminar. Solo se aceptan rutas internas conocidas (nextSeguro).
function nextDeLaUrl() { return nextSeguro(new URLSearchParams(location.search).get('next')); }
function conservarNext(selector, ruta) {
  const next = nextDeLaUrl();
  if (!next) return;
  for (const a of document.querySelectorAll(selector)) a.setAttribute('href', ruta + '?next=' + encodeURIComponent(next));
  const nota = document.getElementById('nota-desde-app');
  if (nota) nota.hidden = !/^\/(activar|vincular|app\/acceso)\//.test(next);
}

function resumen(form, mensajes) {
  const el = $('[data-resumen]', form);
  if (!mensajes.length) { ocultar(el); return; }
  aviso(el, 'error', 'Revisa el formulario', mensajes.join(' '));
  el.setAttribute('tabindex', '-1'); el.focus();
}

async function registro() {
  conservarNext('[data-a-entrar]', '/entrar/');
  const form = $('#form-registro');
  const captcha = challenge(form);
  const cont = $('#aceptaciones');
  const btn = $('button[type=submit]', form);
  let acept = null;
  try {
    const docs = await api.legalVigentes('registro', 'es');
    acept = pintarAceptaciones(cont, docs);
  } catch (e) {
    aviso($('[data-resumen]', form), 'error', 'No pudimos cargar los documentos legales', mensajeError(e));
    btn.disabled = true; return;
  }
  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const correo = $('#correo'), usuario = $('#usuario'), pass = $('#contrasena');
    const errs = [];
    errorCampo(correo, ''); errorCampo(usuario, ''); errorCampo(pass, '');
    if (!correo.validity.valid || !correo.value) { errorCampo(correo, 'Escribe un correo válido.'); errs.push('Correo no válido.'); }
    if (usuario.value.length < 3 || usuario.value.length > 32) { errorCampo(usuario, 'Entre 3 y 32 caracteres.'); errs.push('Usuario: entre 3 y 32 caracteres.'); }
    if (pass.value.length < 12) { errorCampo(pass, 'Mínimo 12 caracteres.'); errs.push('La contraseña necesita al menos 12 caracteres.'); }
    if (!acept.completo()) errs.push('Marca la mayoría de edad y las aceptaciones obligatorias.');
    resumen(form, errs);
    if (errs.length) return;
    ocupado(btn, true, 'Creando cuenta…');
    try {
      await api.registro({ correo: correo.value.trim(), usuario: usuario.value.trim(), contrasena: pass.value, aceptaciones: acept.envio(), captcha_token: await captcha.token() });
      form.hidden = true;
      aviso($('#resultado'), 'ok', 'Continúa al inicio de sesión',
        'Inicia sesión con tu correo y contraseña. Te enviaremos un código para confirmar tu correo y entrar.');
      const sig = nextDeLaUrl();
      $('#resultado').append(h('p', {}, h('a', { class: 'button', href: '/entrar/' + (sig ? '?next=' + encodeURIComponent(sig) : ''), text: 'Ir a iniciar sesión' })));
      if (sig) $('#resultado').append(h('p', { class: 'hint', text: 'Después de iniciar sesión te llevaremos de vuelta a vincular tu app. Si el código de la app venció (dura 10 minutos), genera uno nuevo en Ferimenty.' }));
      $('#resultado').setAttribute('tabindex', '-1'); $('#resultado').focus();
    } catch (e) {
      resumen(form, [mensajeError(e, { 422: 'Falta alguna aceptación obligatoria o el formato no es válido.' })]);
    } finally { await captcha.reset(); ocupado(btn, false); pass.value = ''; }
  });
}

function entrar() {
  conservarNext('[data-a-registro]', '/registro/');
  const form = $('#form-entrar');
  const captcha = challenge(form);
  const btn = $('button[type=submit]', form);
  const next = nextSeguro(new URLSearchParams(location.search).get('next'));
  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const correo = $('#correo'), pass = $('#contrasena');
    if (!correo.value || !pass.value) { resumen(form, ['Escribe tu correo y tu contraseña.']); return; }
    resumen(form, []);
    ocupado(btn, true, 'Enviando…');
    try {
      const r = await api.loginPaso1({ correo: correo.value.trim(), contrasena: pass.value, captcha_token: await captcha.token() });
      mem.set('desafio', r.desafio_id);
      if (next) mem.set('next', next); else mem.del('next');
      location.assign('/verificar/');
    } catch (e) {
      resumen(form, [mensajeError(e)]);
    } finally { await captcha.reset(); ocupado(btn, false); pass.value = ''; }
  });
}

function verificar() {
  const desafio = mem.get('desafio');
  if (!desafio) { location.replace('/entrar/'); return; }
  const form = $('#form-verificar');
  const btn = $('button[type=submit]', form);
  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const codigo = $('#codigo').value.replace(/\s/g, '');
    if (!/^[0-9]{8}$/.test(codigo)) { errorCampo($('#codigo'), 'Son 8 dígitos.'); resumen(form, ['El código tiene 8 dígitos.']); return; }
    errorCampo($('#codigo'), ''); resumen(form, []);
    ocupado(btn, true, 'Verificando…');
    try {
      await api.loginPaso2({ desafio_id: desafio, codigo });
      const next = nextSeguro(mem.get('next'));
      mem.del('desafio'); mem.del('next');
      location.assign(next || '/cuenta/');
    } catch (e) {
      resumen(form, [e instanceof ApiError && (e.status === 401 || e.status === 400)
        ? 'El código no es correcto o ya venció. Si no lo recibiste, vuelve a iniciar sesión para pedir uno nuevo.'
        : mensajeError(e)]);
      ocupado(btn, false);
    }
  });
}

async function verificarCorreo() {
  const token = new URLSearchParams(location.search).get('token');
  const out = $('#resultado');
  if (!token) { aviso(out, 'error', 'Enlace incompleto', 'Abre el enlace del correo que te enviamos.'); return; }
  aviso(out, 'ok', 'Verificando tu correo…');
  try {
    await api.verificarCorreo({ token });
    aviso(out, 'ok', 'Correo verificado', 'Ya puedes iniciar sesión.');
    out.append(h('p', {}, h('a', { class: 'button', href: '/entrar/', text: 'Iniciar sesión' })));
    out.append(h('p', { class: 'hint', text: 'Si vienes de la app de Ferimenty: inicia sesión y vuelve a iniciar la vinculación desde la app para generar un código nuevo.' }));
  } catch (e) {
    aviso(out, 'error', 'No pudimos verificar el correo', e instanceof ApiError && e.status === 410
      ? 'El enlace venció o ya se usó. Si tu cuenta no está verificada, crea la cuenta de nuevo o inicia sesión.' : mensajeError(e));
  }
}

function recuperar() {
  const token = new URLSearchParams(location.search).get('token');
  const pedir = $('#form-pedir'), nueva = $('#form-nueva'), out = $('#resultado');
  if (token) {
    pedir.hidden = true; nueva.hidden = false;
    const btn = $('button[type=submit]', nueva);
    nueva.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const p = $('#contrasena_nueva');
      if (p.value.length < 12) { resumen(nueva, ['La contraseña necesita al menos 12 caracteres.']); return; }
      resumen(nueva, []); ocupado(btn, true);
      try {
        await api.recuperarConfirmar({ token, contrasena_nueva: p.value });
        nueva.hidden = true;
        aviso(out, 'ok', 'Contraseña actualizada', 'Cerramos todas tus sesiones y desvinculamos tus equipos por seguridad. Inicia sesión de nuevo y vuelve a vincular la app.');
        out.append(h('p', {}, h('a', { class: 'button', href: '/entrar/', text: 'Iniciar sesión' })));
      } catch (e) {
        resumen(nueva, [e instanceof ApiError && e.status === 410 ? 'El enlace venció o ya se usó. Pide uno nuevo.' : mensajeError(e)]);
      } finally { ocupado(btn, false); p.value = ''; }
    });
    return;
  }
  const btn = $('button[type=submit]', pedir);
  const captcha = challenge(pedir);
  pedir.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const c = $('#correo');
    if (!c.value || !c.validity.valid) { resumen(pedir, ['Escribe un correo válido.']); return; }
    resumen(pedir, []); ocupado(btn, true);
    try {
      await api.recuperar({ correo: c.value.trim(), captcha_token: await captcha.token() });
      pedir.hidden = true;
      aviso(out, 'ok', 'Revisa tu correo', 'Si existe una cuenta con ese correo, te enviamos un enlace para elegir una contraseña nueva.');
    } catch (e) { resumen(pedir, [mensajeError(e)]); }
    finally { await captcha.reset(); ocupado(btn, false); }
  });
}

({ registro, entrar, verificar, 'verificar-correo': verificarCorreo, recuperar })[pagina]?.();
