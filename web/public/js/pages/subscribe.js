import { api, ApiError } from '../api.js';
import { $, $$, h, clear, aviso, ocultar, ocupado, mensajeError, exigirSesion, pintarAceptaciones, aleatorioHex, almacen, dinero, fecha } from '../ui.js';

const pagina = document.body.dataset.page;
const mem = almacen();
const PRECIOS = JSON.parse($('#precios-json').textContent); // generado en build desde site.config.json

function irAHttps(url) {
  const u = new URL(url);
  if (u.protocol !== 'https:' && u.hostname !== location.hostname) throw new Error('destino no permitido');
  location.assign(u.href);
}

async function suscripcion() {
  const form = $('#form-pago'), out = $('#resultado'), cont = $('#aceptaciones'), botones = $$('button[type=submit]', form);
  await exigirSesion();
  // Una cuenta con suscripcion activa va al portal, no a un segundo Checkout (docs/18 §10.10 punto 7).
  try {
    const s = await api.suscripcion();
    if (s.derechos?.plan_efectivo === 'premium' && !s.cancel_at_period_end) {
      $('#cargando').hidden = true;
      aviso(out, 'ok', 'Ya tienes Premium', 'Para cambiar de plan, cancelar o ver tus facturas usa «Administrar suscripción» en Mi cuenta.');
      out.append(h('p', {}, h('a', { class: 'button', href: '/cuenta/', text: 'Ir a Mi cuenta' })));
      return;
    }
  } catch (e) { if (!(e instanceof ApiError && e.status === 404)) { aviso(out, 'error', 'No pudimos revisar tu suscripción', mensajeError(e)); return; } }
  let docs;
  try { docs = await api.legalVigentes('pago', 'es'); } catch (e) { $('#cargando').hidden = true; aviso(out, 'error', 'No pudimos cargar los documentos legales', mensajeError(e)); return; }
  if (!docs.some((d) => d.documento_codigo === 'renovacion_automatica')) { $('#cargando').hidden = true; aviso(out, 'error', 'Pago no disponible', 'Falta la autorización de renovación automática en el catálogo vigente. Inténtalo más tarde.'); return; }
  $('#cargando').hidden = true; form.hidden = false;

  const sel = () => ({ plan: $('input[name=plan]:checked', form).value, moneda: $('input[name=moneda]:checked', form).value });
  const textos = () => {
    const { plan, moneda } = sel();
    const p = PRECIOS[moneda]; const monto = plan === 'mensual' ? p.mensual : p.anual;
    const cada = plan === 'mensual' ? 'cada mes' : 'cada año', avisoDias = plan === 'mensual' ? 7 : 30;
    return {
      monto, moneda, plan,
      casilla: `Autorizo a Ferimenty a cobrar ${moneda} ${monto} ${cada} a mi método de pago, empezando hoy, y a renovar automáticamente cada ${plan === 'mensual' ? 'mes' : 'año'} al mismo precio hasta que yo cancele. Me avisarán por correo ${avisoDias} días antes de cada cobro. Puedo cancelar en un clic desde Mi cuenta; conservaré Premium hasta el final del período pagado.`,
      resumen: `Vas a pagar ${moneda} ${monto} hoy por Ferimenty Premium ${plan}. Se renueva automáticamente ${cada} por ${moneda} ${monto} hasta que canceles. Cancela cuando quieras en un clic. Garantía de 7 días en tu primer cobro (ver política de reembolsos).`,
      minor: plan === 'mensual' ? p.mensual_minor : p.anual_minor,
    };
  };
  const acept = pintarAceptaciones(cont, docs, { extra: { renovacion_automatica: textos().casilla } });
  const lblRen = () => $('label[for=acepta-renovacion_automatica]', cont);
  const refrescar = () => { const t = textos(); lblRen().textContent = t.casilla; $('#resumen-pago').textContent = t.resumen;  };
  $$('input[name=plan],input[name=moneda]', form).forEach((i) => i.addEventListener('change', refrescar));
  refrescar();

  form.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    if (!acept.completo()) { aviso(out, 'error', 'Faltan aceptaciones', 'Marca todas las casillas obligatorias, incluida la autorización de renovación automática.'); out.focus(); return; }
    ocultar(out);
    const t = textos(); const intento = aleatorioHex(16);
    ocupado(btn, true, 'Abriendo el pago seguro…');
    try {
      const r = await api.checkout({ intento_id: intento, plan: t.plan, moneda: t.moneda, oferta_id: `premium-${t.plan}-${t.moneda.toLowerCase()}`, idioma: 'es', aceptaciones: acept.envio(), importe_visible_minor: t.minor });
      mem.set('intento', r.intento_id || intento);
      irAHttps(r.checkout_url);
    } catch (e) {
      ocupado(btn, false); refrescar();
      aviso(out, 'error', 'No pudimos iniciar el pago', mensajeError(e, { 409: 'Ya tienes un pago en curso o una suscripción activa. Revisa Mi cuenta antes de intentarlo otra vez.', 422: 'Falta alguna aceptación vigente. Recarga la página y vuelve a marcar las casillas.' }));
      out.setAttribute('tabindex', '-1'); out.focus();
    }
  });
}

async function exito() {
  const out = $('#resultado'), btn = $('#comprobar');
  await exigirSesion();
  const intento = new URLSearchParams(location.search).get('intento') || mem.get('intento') || '';
  if (!/^[0-9a-f]{32}$/.test(intento)) {
    aviso(out, 'ok', 'Revisa tu cuenta', 'No encontramos un pago en curso en este navegador. Revisa el estado en Mi cuenta.');
    btn.hidden = true; return;
  }
  const retardos = [2, 4, 8, 16, 30]; let n = 0; let hecho = false; const inicio = Date.now(); let timer = null;
  const espera = () => aviso(out, 'ok', 'Esperando la confirmación del pago', 'Recibimos tu regreso del pago, pero esta página no activa nada por sí sola: esperamos la confirmación de Stripe. Puede tardar unos minutos. No pagues otra vez.');
  async function consultar() {
    clearTimeout(timer);
    try {
      const c = await api.confirmacion(intento);
      hecho = true; btn.hidden = true; mem.del('intento');
      aviso(out, 'ok', 'Pago confirmado', 'Ferimenty Premium está activo. Vuelve a la app: la detecta sola.');
      out.append(h('dl', { class: 'kv' },
        h('dt', { text: 'Plan' }), h('dd', { text: c.plan }),
        h('dt', { text: 'Importe cobrado' }), h('dd', { text: dinero(c.importe_final_minor, c.moneda) }),
        h('dt', { text: 'Primer cobro' }), h('dd', { text: fecha(c.fecha_primer_cobro) }),
        h('dt', { text: 'Próxima renovación' }), h('dd', { text: fecha(c.fecha_renovacion) }),
        h('dt', { text: 'Aparece como' }), h('dd', { text: c.descriptor })),
        h('p', {}, h('a', { class: 'button', href: '/cuenta/', text: 'Ir a Mi cuenta' })));
      return;
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) espera();
      else if (e instanceof ApiError && e.status === 404) { aviso(out, 'error', 'No encontramos ese pago', 'Revisa Mi cuenta. Si ya se te cobró, escríbenos.'); return; }
      else aviso(out, 'error', 'No pudimos comprobar el pago', mensajeError(e) + ' Seguiremos intentando.');
    }
    if (hecho) return;
    if (Date.now() - inicio > 15 * 60 * 1000) { aviso(out, 'error', 'Aún no vemos tu pago', 'Si ya pagaste, pulsa «Comprobar ahora». Si no, vuelve a la página de suscripción.'); btn.hidden = false; return; }
    const d = retardos[Math.min(n++, retardos.length - 1)] * 1000 * (0.85 + Math.random() * 0.3);
    timer = setTimeout(consultar, d);
  }
  btn.addEventListener('click', () => { n = 0; consultar(); });
  espera(); consultar();
}

({ suscripcion, 'suscripcion-exito': exito })[pagina]?.();
