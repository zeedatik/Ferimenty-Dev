import { api, ApiError } from '../api.js';
import { $, h, clear, aviso, ocultar, ocupado, mensajeError, exigirSesion, errorCampo } from '../ui.js';

const pagina = document.body.dataset.page;
const LOOPBACK = /^http:\/\/127\.0\.0\.1:\d{1,5}\/callback\?[A-Za-z0-9_=&%.\-]+$/;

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

async function appAcceso() {
  const req = new URLSearchParams(location.search).get('req') || '';
  const out = $('#resultado'), cont = $('#consentimiento');
  if (!/^[A-Za-z0-9_-]{6,128}$/.test(req)) { aviso(out, 'error', 'Enlace incompleto', 'Abre esta página desde el botón «Iniciar sesión» de la app de Ferimenty.'); return; }
  await exigirSesion();
  let c;
  try { c = await api.consentimientoApp(req); } catch (e) { aviso(out, 'error', 'No pudimos cargar la solicitud', errorDecision(e)); return; }
  $('#cargando').hidden = true; cont.hidden = false;
  pintarConsentimiento($('#datos'), c);
  const final = async (decision) => {
    const r = await api.decisionApp(req, decision);
    if (decision === 'rechazar') { cont.hidden = true; aviso(out, 'ok', 'Vinculación cancelada', 'No se vinculó ningún equipo. Puedes cerrar esta pestaña.'); return; }
    if (r?.redirect_uri && LOOPBACK.test(r.redirect_uri)) { aviso(out, 'ok', 'Listo', 'Volviendo a la app…'); location.assign(r.redirect_uri); return; }
    cont.hidden = true;
    aviso(out, 'ok', 'Vinculación aprobada', 'Vuelve a la app: se conecta sola en unos segundos. Si no ocurre, en la app elige «Usar un código» y escribe el código que verás en esa pantalla en esta página: /activar/.');
  };
  botonesDecision($('#acciones'), () => final('aprobar'), () => final('rechazar'), out);
}

async function activar() {
  const out = $('#resultado'), form = $('#form-codigo'), cons = $('#consentimiento');
  await exigirSesion();
  const btn = $('button[type=submit]', form);
  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    const input = $('#user_code');
    const v = input.value.toUpperCase().replace(/[\s-]/g, '');
    if (!/^[A-Z0-9]{8}$/.test(v)) { errorCampo(input, 'Son 8 caracteres, como WDJB-MJHT.'); return; }
    errorCampo(input, ''); ocultar(out); ocupado(btn, true, 'Comprobando…');
    try {
      const c = await api.vincularCodigo(v.slice(0, 4) + '-' + v.slice(4));
      form.hidden = true; cons.hidden = false;
      pintarConsentimiento($('#datos'), c);
      clear($('#acciones'));
      botonesDecision($('#acciones'),
        async () => { await api.vincularDecision('aprobar'); location.assign('/activar/listo/'); },
        async () => { await api.vincularDecision('rechazar'); cons.hidden = true; aviso(out, 'ok', 'Código rechazado', 'No se vinculó ningún equipo.'); },
        out);
    } catch (e) {
      aviso(out, 'error', 'Ese código no sirve', e instanceof ApiError && (e.status === 404 || e.status === 400)
        ? 'No existe, ya se usó o venció. Genera uno nuevo en la app (vale 10 minutos).' : errorDecision(e));
    } finally { ocupado(btn, false); }
  });
}

({ 'app-acceso': appAcceso, activar })[pagina]?.();
