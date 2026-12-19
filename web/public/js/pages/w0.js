import { challenge } from '../turnstile.js';
import { api, ApiError } from '../api.js';
import { $, aviso, ocultar, ocupado, mensajeError, sha256hex, errorCampo } from '../ui.js';

const pagina = document.body.dataset.page;
const CONSENT_VERSION = 'w0-2026-11-borrador';

async function apuntar() {
  const form = $('#form-w0'), out = $('#resultado'), btn = $('button[type=submit]', form);
  const captcha = challenge(form);
  const textoConsent = $('#texto-consentimiento').textContent.trim();
  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const c = $('#correo');
    if (!c.value || !c.validity.valid) { errorCampo(c, 'Escribe un correo válido.'); return; }
    errorCampo(c, '');
    if (!$('#consent').checked) { aviso(out, 'error', 'Falta tu consentimiento', 'Marca la casilla para que podamos escribirte.'); return; }
    ocultar(out); ocupado(btn, true, 'Enviando…');
    try {
      await api.w0Apuntar({
        correo: c.value.trim(),
        consentimiento: { texto_version: CONSENT_VERSION, sha256: await sha256hex(textoConsent) },
        captcha_token: await captcha.token(''),
      });
      form.hidden = true;
      aviso(out, 'ok', 'Revisa tu correo', 'Si el correo es válido y aún hay cupo, te enviamos un mensaje para confirmar. Sin confirmar en 48 horas, la solicitud caduca. La respuesta es la misma aunque ya estuvieras en la lista.');
    } catch (e) {
      aviso(out, 'error', 'No pudimos apuntarte', mensajeError(e, { 422: 'Revisa el correo y el consentimiento.' }));
    } finally { await captcha.reset(); ocupado(btn, false); }
  });
}

function accionToken(fn, okTitulo, okTexto, errores) {
  const out = $('#resultado'), btn = $('#accion');
  const token = new URLSearchParams(location.search).get('token');
  if (!token) { btn.hidden = true; aviso(out, 'error', 'Enlace incompleto', 'Abre el enlace del correo que te enviamos.'); return; }
  btn.addEventListener('click', async () => {
    ocupado(btn, true);
    try { await fn(token); btn.hidden = true; aviso(out, 'ok', okTitulo, okTexto); }
    catch (e) { ocupado(btn, false); aviso(out, 'error', 'No se pudo completar', e instanceof ApiError && errores[e.status] ? errores[e.status] : mensajeError(e)); }
  });
}

({
  w0: apuntar,
  'w0-confirmar': () => accionToken(api.w0Confirmar, 'Correo confirmado', 'Estás en la lista de registro. Te escribiremos solo cuando la versión web esté disponible.',
    { 409: 'El cupo de 50 personas ya está lleno.', 410: 'El enlace venció (48 horas). Vuelve a apuntarte.', 400: 'El enlace no es válido.' }),
  'w0-baja': () => accionToken(api.w0Baja, 'Listo, te dimos de baja', 'Ya no recibirás mensajes de esta lista.', { 400: 'El enlace no es válido.' }),
}[pagina])?.();
