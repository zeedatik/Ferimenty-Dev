import { api, ApiError } from '../api.js';
import { codigoDeParametro } from '../codigo.js';
import { $, h, clear, aviso, ocultar, ocupado, mensajeError, exigirSesion, errorCampo } from '../ui.js';

const pagina = document.body.dataset.page;

function pintarConsentimiento(cont, c) {
  clear(cont);
  cont.append(
    h('dl', { class: 'kv' },
      h('dt', { text: 'Equipo' }), h('dd', { text: c.equipo }),
      h('dt', { text: 'Solicitado' }), h('dd', { text: new Date(c.solicitado_en).toLocaleString('es-MX') }),
      h('dt', { text: 'Equipos vinculados' }), h('dd', { text: `${c.dispositivos_activos} de ${c.dispositivos_max}` })),
  );
}

function errorDecision(e) {
  if (e instanceof ApiError) {
    if (e.status === 409) return 'Ya tienes 3 equipos vinculados. Revoca uno en Mi cuenta > Equipos vinculados y vuelve a intentarlo desde la app.';
    if (e.status === 410) return 'La solicitud venció. Vuelve a iniciar sesión desde la app para generar una nueva.';
    if (e.status === 404) return 'No encontramos esa solicitud. Vuelve a iniciarla desde la app.';
  }
  return mensajeError(e);
}

function botonesDecision(cont, aprobar, rechazar, out) {
  const ok = h('button', { type: 'button', class: 'button', text: 'Sí, vincular mi app' });
  const no = h('button', { type: 'button', class: 'button button--outline', text: 'No fui yo / Cancelar' });
  cont.append(h('div', { class: 'actions' }, ok, no));
  const correr = async (btn, fn) => {
    ocultar(out); ok.disabled = no.disabled = true;
    try { await fn(); } catch (e) { aviso(out, 'error', 'No se pudo completar', errorDecision(e)); ok.disabled = no.disabled = false; }
  };
  ok.addEventListener('click', () => correr(ok, aprobar));
  no.addEventListener('click', () => correr(no, rechazar));
}

async function activar() {
  const out = $('#resultado'), form = $('#form-codigo'), cons = $('#consentimiento');
  // La app abre /activar/?codigo=ABCD-EFGH. Se lee una vez y se valida el formato. El código no sale de esta
  // página: la política de referencia es no-referrer y no se envía a nadie hasta que la persona pulse «Continuar».
  const crudo = new URLSearchParams(location.search).get('codigo');
  const deApp = codigoDeParametro(crudo);
  await exigirSesion(); // sin sesión, lleva a /entrar/ conservando el código en `next` y vuelve aquí
  if (crudo !== null) {
    try { history.replaceState(null, '', location.pathname); } catch { /* sin historial */ }
    if (deApp) {
      $('#user_code').value = deApp;
      aviso($('#desde-app'), 'ok', 'Tu app te trajo hasta aquí',
        `Comprueba que el código ${deApp} sea el mismo que ves en Ferimenty y pulsa «Continuar». Si no lo reconoces, no sigas.`);
    } else {
      aviso($('#desde-app'), 'error', 'El código del enlace no es válido',
        'Escríbelo a mano como aparece en Ferimenty (8 caracteres, por ejemplo WDJB-MJHT) o genera uno nuevo en la app.');
    }
  }
  const btn = $('button[type=submit]', form);
  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const input = $('#user_code');
    const v = input.value.toUpperCase().replace(/[\s-]/g, '');
    if (!/^[A-Z0-9]{8}$/.test(v)) { errorCampo(input, 'Son 8 caracteres, como WDJB-MJHT.'); return; }
    errorCampo(input, ''); ocultar(out); ocupado(btn, true, 'Comprobando…');
    try {
      const code = v.slice(0, 4) + '-' + v.slice(4);
      const c = await api.vincularCodigo(code);
      form.hidden = true; cons.hidden = false; ocultar($('#desde-app'));
      pintarConsentimiento($('#datos'), c);
      clear($('#acciones'));
      botonesDecision($('#acciones'),
        async () => { await api.vincularDecision('aprobar', code); location.assign('/activar/listo/?ok=1'); },
        async () => { await api.vincularDecision('rechazar', code); cons.hidden = true; aviso(out, 'ok', 'Código rechazado', 'No se vinculó ningún equipo.'); },
        out);
    } catch (e) {
      aviso(out, 'error', 'Ese código no sirve', e instanceof ApiError && (e.status === 404 || e.status === 400)
        ? 'No existe, ya se usó o venció. Genera uno nuevo en la app (vale 10 minutos).' : errorDecision(e));
    } finally { ocupado(btn, false); }
  });
}

if (pagina === 'activar') activar();
