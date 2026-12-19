import { api, ApiError } from '../api.js';
import { socialPromos } from './social-promos.js';
import { $, h, clear, aviso, ocultar, ocupado, mensajeError, exigirSesion, almacen, fecha, fechaHora, pintarAceptaciones, LEGAL_SLUGS, LEGAL_LABELS } from '../ui.js';

const mem = almacen();
const PLAN = { mensual: 'Premium mensual', anual: 'Premium anual' };

function seccionError(cont, e) { clear(cont); cont.append(h('p', { class: 'hint', text: mensajeError(e) })); }

async function estado(sesion) {
  const cont = $('#estado');
  clear(cont).append(h('dl', { class: 'kv' }, h('dt', { text: 'Usuario' }), h('dd', { text: sesion.usuario || '—' }),
    h('dt', { text: 'Sesión válida hasta' }), h('dd', { text: sesion.expira_en ? fechaHora(sesion.expira_en) : '—' })));
}

async function suscripcion() {
  const cont = $('#suscripcion');
  let s = null;
  try { s = await api.suscripcion(); }
  catch (e) { if (!(e instanceof ApiError && e.status === 404)) { seccionError(cont, e); return; } }
  clear(cont);
  const premium = s?.derechos?.plan_efectivo === 'premium';
  const permanent = s?.derechos?.premium_permanente === true;
  cont.append(h('p', {}, h('span', { class: 'badge' + (premium ? ' badge--solid' : ''), text: permanent ? 'Premium permanente' : premium ? 'Premium' : 'Gratis' })));
  if (s) {
    cont.append(h('dl', { class: 'kv' },
      h('dt', { text: 'Estado del cobro' }), h('dd', { text: s.estado_proveedor }),
      s.proveedor ? [h('dt', { text: 'Método de pago' }), h('dd', { text: s.proveedor === 'paypal' ? 'PayPal' : 'Tarjeta (Stripe)' })] : null,
      s.plan ? [h('dt', { text: 'Plan' }), h('dd', { text: `${PLAN[s.plan] || s.plan} (${s.moneda})` })] : null,
      s.periodo_actual_fin ? [h('dt', { text: s.cancel_at_period_end ? 'Premium hasta' : 'Próxima renovación' }), h('dd', { text: fecha(s.periodo_actual_fin) })] : null));
    if (s.cancel_at_period_end) cont.append(h('p', { class: 'hint', text: 'Tu suscripción no se renovará. Conservas Premium hasta esa fecha.' }));
  } else cont.append(h('p', { text: 'Usas el plan gratis: 4 videos al día (día UTC) con cuenta registrada.' }));
  if (premium && s?.derechos?.premium_hasta_nominal) {
    cont.append(h('p', { text: `Premium hasta el ${fechaHora(s.derechos.premium_hasta_nominal)}.` }));
  }
  const acciones = h('div', { class: 'actions' });
  if (!permanent && (!premium || !s?.derechos?.puede_invitar_premium)) acciones.append(h('a', { class: 'button', href: '/cuenta/suscripcion/', text: 'Suscribirme a Premium' }));
  const intento = mem.get('intento');
  if (/^[0-9a-f]{32}$/.test(intento ?? '')) acciones.append(h('a', {
    class: 'button button--outline', href: '/cuenta/suscripcion/estado/?intento=' + intento, text: 'Comprobar un pago en curso',
  }));
  if (s?.proveedor === 'stripe') {
    const b = h('button', { type: 'button', class: 'button button--outline', text: 'Administrar suscripción y facturas' });
    b.addEventListener('click', async () => {
      ocupado(b, true);
      try {
        const r = await api.portal();
        const u = new URL(r.portal_url);
        const mock = u.origin === location.origin && location.hostname === '127.0.0.1' && u.pathname === '/cuenta/';
        if (!mock && (u.protocol !== 'https:' || u.hostname !== 'billing.stripe.com' || u.username || u.password || u.port)) throw new Error('url');
        location.assign(u.href);
      } catch (e) {
        aviso($('#msg-suscripcion'), 'error', 'No pudimos abrir el portal', e instanceof ApiError ? mensajeError(e) : 'Respuesta no válida.');
        ocupado(b, false);
      }
    });
    acciones.append(b);
  } else if (s?.proveedor === 'paypal' && !s.cancel_at_period_end) {
    const b = h('button', { type: 'button', class: 'button button--outline', text: 'Cancelar renovación de PayPal' });
    b.addEventListener('click', async () => {
      const fin = s.periodo_actual_fin ? ` hasta el ${fecha(s.periodo_actual_fin)}` : ' hasta el final del período pagado';
      if (!confirm(`¿Cancelar la renovación de PayPal? Conservas Premium${fin}.`)) return;
      ocupado(b, true);
      try {
        await api.cancelarSuscripcion();
        await suscripcion();
        aviso($('#msg-suscripcion'), 'ok', 'Solicitud de cancelación recibida', 'El estado se actualizará cuando el servidor la confirme.');
      } catch (e) {
        aviso($('#msg-suscripcion'), 'error', 'No pudimos solicitar la cancelación', mensajeError(e));
        ocupado(b, false);
      }
    });
    acciones.append(b);
  }
  if (s?.reembolso_elegible?.includes('garantia_7d')) {
    const b = h('button', { type: 'button', class: 'button button--outline', text: 'Solicitar devolución del primer cobro' });
    b.addEventListener('click', async () => {
      ocupado(b, true);
      try {
        await api.reembolso({ ruta: 'garantia_7d', motivo_codigo: 'garantia_sin_motivo' });
        aviso($('#msg-suscripcion'), 'ok', 'Solicitud recibida', 'Te informaremos cuando se resuelva.');
      } catch (e) {
        aviso($('#msg-suscripcion'), 'error', 'No pudimos solicitar el reembolso', mensajeError(e));
        ocupado(b, false);
      }
    });
    acciones.append(b);
  }
  cont.append(acciones);
}

async function dispositivos() {
  const cont = $('#dispositivos');
  let lista;
  try { lista = await api.dispositivos(); } catch (e) { seccionError(cont, e); return; }
  clear(cont);
  if (!lista.length) { cont.append(h('p', { text: 'No hay equipos vinculados. Vincula la app desde su botón «Iniciar sesión».' })); return; }
  const ul = h('ul', { class: 'list-plain' });
  for (const d of lista) {
    const b = h('button', { type: 'button', class: 'button button--outline', text: 'Revocar' });
    let armado = false;
    b.addEventListener('click', async () => {
      if (!armado) { armado = true; b.textContent = 'Confirmar: revocar este equipo'; $('#msg-dispositivos').textContent = 'Pulsa de nuevo para confirmar la revocación.'; return; }
      ocupado(b, true);
      try { await api.revocarDispositivo(d.vinculo_id); await dispositivos(); $('#msg-dispositivos').textContent = 'Equipo revocado.'; }
      catch (e) { ocupado(b, false); armado = false; b.textContent = 'Revocar'; aviso($('#aviso-dispositivos'), 'error', 'No se pudo revocar', mensajeError(e)); }
    });
    ul.append(h('li', { class: 'row' }, h('div', {}, h('strong', { text: d.equipo }), h('br'),
      h('span', { class: 'hint', text: `Vinculado ${fecha(d.creado_en)}${d.ultimo_uso_dia ? ' · último uso ' + fecha(d.ultimo_uso_dia) : ''}` })), b));
  }
  cont.append(ul, h('p', { class: 'hint', text: 'Máximo 3 equipos. Cerrar sesión aquí no desvincula la app; revocar sí.' }));
}

async function referidos() {
  const cont = $('#referidos');
  let r;
  try { r = await api.referidos(); }
  catch (e) { clear(cont); cont.append(h('p', { class: 'hint', text: e instanceof ApiError && (e.status === 404 || e.status === 401) ? 'Tu código de referido aún no está disponible en la web.' : mensajeError(e) })); return; }
  clear(cont);
  cont.append(h('p', {}, 'Tu código: ', h('strong', { class: 'hash', text: r.codigo })),
    h('dl', { class: 'kv' },
      h('dt', { text: 'Tipo de tu código' }), h('dd', { text: r.tipo_actual === 'P' ? 'Premium (tus invitados reciben 3 días de Premium)' : 'Gratis (tus invitados reciben 2 videos extra)' }),
      h('dt', { text: 'Canjes que cuentan' }), h('dd', { text: String(r.canjes_contados) }),
      r.ciclo_actual ? [h('dt', { text: 'Ciclo actual' }), h('dd', { text: `${r.ciclo_actual.n} de ${r.ciclo_actual.de}` })] : null,
      r.pases ? [h('dt', { text: 'Pases de día' }), h('dd', { text: `${r.pases.inventario} en inventario · ${r.pases.ganados_este_mes} ganados este mes` })] : null));
  if (Number.isInteger(r.dias_credito) && r.dias_credito > 0) cont.append(h('p', { text: `Crédito de referidos: ${r.dias_credito} días de Premium.` }));
  for (const a of r.avisos || []) {
    const t = { hash_compartido_no_cuenta: 'Un canje no cuenta porque comparte equipo con tu cuenta.', pendiente_24h: 'Un canje cuenta tras 24 horas de antigüedad.', pendiente_video: 'Un canje cuenta cuando tu invitado complete un video.' }[a];
    if (t) cont.append(h('p', { class: 'hint', text: t }));
  }
}

async function aceptaciones() {
  const cont = $('#aceptaciones'), btn = $('#reaceptar');
  let docs;
  try { docs = await api.legalVigentes('reaceptacion', 'es'); } catch (e) { seccionError(cont, e); return; }
  const ul = h('ul', { class: 'list-plain' });
  for (const d of docs) {
    const slug = LEGAL_SLUGS[d.documento_codigo];
    ul.append(h('li', {}, slug ? h('a', { href: `/legal/${slug}/`, text: LEGAL_LABELS[d.documento_codigo] || d.documento_codigo }) : (LEGAL_LABELS[d.documento_codigo] || d.documento_codigo),
      h('br'), h('span', { class: 'hint hash', text: `versión ${d.version} · sha256 ${d.sha256.slice(0, 16)}…` })));
  }
  clear(cont).append(ul);
  btn.hidden = false;
  btn.addEventListener('click', async () => {
    ocupado(btn, true);
    try { await api.reaceptar(docs.filter((d) => d.modo !== 'informativo').map((d) => ({ documento_codigo: d.documento_codigo, version: d.version, idioma: d.idioma, sha256: d.sha256 })));
      aviso($('#msg-aceptaciones'), 'ok', 'Registrado', 'Quedó guardada tu aceptación de las versiones vigentes.'); }
    catch (e) { aviso($('#msg-aceptaciones'), 'error', 'No se pudo registrar', mensajeError(e)); }
    finally { ocupado(btn, false); }
  });
}

function borrar() {
  const form = $('#form-borrar'), input = $('#confirmar-borrado'), btn = $('button[type=submit]', form);
  input.addEventListener('input', () => { btn.disabled = input.value.trim() !== 'BORRAR'; });
  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    if (input.value.trim() !== 'BORRAR') return;
    ocupado(btn, true, 'Borrando…');
    try { await api.borrarCuenta(); location.assign('/?cuenta=eliminada'); }
    catch (e) { ocupado(btn, false); aviso($('#msg-borrar'), 'error', 'No se pudo borrar la cuenta', e instanceof ApiError && e.status === 404 ? 'Esta acción aún no está disponible. Escríbenos y la procesamos a mano.' : mensajeError(e, { 409: 'Primero cancela tu suscripción activa desde «Administrar suscripción».' })); }
  });
}

const sesion = await exigirSesion();
$('#cargando').hidden = true; $('#cuenta-contenido').hidden = false;
await estado(sesion);
$('#salir').addEventListener('click', async () => { try { await api.logout(); } catch { /* sesión ya cerrada */ } location.assign('/'); });
borrar();
const admin = sesion.rol === 'admin'
  ? import('./admin-account.js').then(({ adminAccount }) => adminAccount())
  : null;
await Promise.allSettled([admin, suscripcion(), dispositivos(), referidos(), aceptaciones(), socialPromos(sesion, suscripcion)]);
