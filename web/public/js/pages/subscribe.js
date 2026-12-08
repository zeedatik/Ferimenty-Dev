import { api, ApiError } from '../api.js';
import { $, $$, h, aviso, ocultar, ocupado, mensajeError, exigirSesion, pintarAceptaciones, aleatorioHex, almacen, dinero, fecha } from '../ui.js';

const mem = almacen();
const idValido = (id) => /^[0-9a-f]{32}$/.test(id ?? '');
const nombres = { stripe: 'Stripe', paypal: 'PayPal', transferencia: 'transferencia bancaria' };
const hosts = {
  stripe: ['checkout.stripe.com'],
  paypal: ['www.paypal.com', 'www.sandbox.paypal.com'],
};
const estadoUrl = (id) => '/cuenta/suscripcion/estado/?intento=' + id;

function destinoCheckout(response, proveedor, intento) {
  if (response.proveedor !== proveedor || response.intento_id !== intento) throw new Error('checkout distinto');
  const url = new URL(response.checkout_url);
  const demo = url.origin === location.origin && ['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)
    && url.pathname === '/__mock/pago/' + intento;
  if (!demo && (url.protocol !== 'https:' || url.port || url.username || url.password || !hosts[proveedor].includes(url.hostname))) {
    throw new Error('destino no permitido');
  }
  return url.href;
}

function mostrarTransferencia(out, form, r) {
  form.hidden = true;
  aviso(out, 'ok', 'Datos para tu transferencia', 'Tu Premium se activa cuando el equipo confirme el ingreso, normalmente entre 6 y 48 horas.');
  out.append(h('dl', { class: 'kv' },
    h('dt', { text: 'Importe' }), h('dd', { text: dinero(r.importe_visible_minor, r.moneda) }),
    h('dt', { text: 'Concepto (cópialo tal cual)' }), h('dd', {}, h('code', { text: r.concepto })),
    h('dt', { text: 'Vence' }), h('dd', { text: fecha(r.expira_en) })),
  h('p', { class: 'hint', text: 'Los datos de la cuenta a la que se transfiere los publica el equipo de Ferimenty. Si tu banco corta el concepto, lo importante es el código ' + r.codigo + '. No hay renovación automática: te avisaremos antes de que venza.' }),
  h('p', {}, h('a', { href: '/cuenta/', text: 'Ir a Mi cuenta' })));
  out.focus();
}

async function suscripcion() {
  const form = $('#form-pago'), out = $('#resultado'), cont = $('#aceptaciones'), btn = $('#pagar');
  const precios = JSON.parse($('#precios-json').textContent);
  const appId = new URLSearchParams(location.search).get('intento');
  const intento = idValido(appId) ? appId : aleatorioHex(16);
  await exigirSesion();
  let docs, cuentas;
  try {
    cuentas = await api.suscripcion();
    if (cuentas.proveedor && (!cuentas.cancel_at_period_end || Date.parse(cuentas.periodo_actual_fin) > Date.now())) {
      aviso(out, 'ok', 'Ya tienes una suscripción', 'Puedes administrar tu suscripción desde Mi cuenta. Si desactivaste la renovación, puedes suscribirte de nuevo al terminar el período pagado.');
      out.append(h('p', {}, h('a', { class: 'button', href: '/cuenta/', text: 'Ir a Mi cuenta' })));
      return;
    }
    docs = await api.legalVigentes('pago', document.documentElement.lang);
  } catch (e) {
    aviso(out, 'error', 'Pago no disponible', mensajeError(e));
    return;
  } finally {
    $('#cargando').hidden = true;
  }
  const proveedores = cuentas.proveedores_habilitados ?? ['stripe'];
  const habilitados = Object.keys(nombres).filter((p) => proveedores.includes(p));
  if (!habilitados.length || !docs.some((d) => d.documento_codigo === 'renovacion_automatica' && d.modo === 'aceptacion')) {
    aviso(out, 'error', 'Pago no disponible', 'Vuelve a intentarlo más tarde.');
    return;
  }
  for (const p of Object.keys(nombres)) {
    const opcion = $('#opcion-' + p);
    opcion.hidden = !habilitados.includes(p);
    $('input', opcion).disabled = opcion.hidden;
  }
  $('input[value=' + habilitados[0] + ']', $('#proveedores')).checked = true;
  const seleccionado = (nombre) => $('input[name=' + nombre + ']:checked', form).value;
  function textos() {
    const plan = seleccionado('plan'), moneda = seleccionado('moneda'), proveedor = seleccionado('proveedor');
    const p = precios[moneda], monto = p[plan];
    const periodo = plan === 'mensual' ? 'mes' : 'año', avisoDias = plan === 'mensual' ? 7 : 30;
    if (proveedor === 'transferencia') {
      return {
        plan, moneda, proveedor, minor: p[plan + '_minor'],
        casilla: `Entiendo que pago una sola vez ${moneda} ${monto} por un ${plan === 'mensual' ? 'mes' : 'año'} de Premium, que no hay renovación automática y que mi acceso se activa cuando el equipo confirme la transferencia, normalmente entre 6 y 48 horas.`,
        resumen: `Ferimenty Premium ${plan}. ${moneda} ${monto} en un solo pago por transferencia, sin renovación automática.`,
      };
    }
    return {
      plan, moneda, proveedor, minor: p[plan + '_minor'],
      casilla: `Autorizo el cobro por ${nombres[proveedor]} de ${moneda} ${monto} al aprobar el pago y cada ${periodo} hasta cancelar. Recibiré un aviso ${avisoDias} días antes de renovar. Puedo cancelar desde Mi cuenta y conservar Premium hasta el final del período pagado.`,
      resumen: `Ferimenty Premium ${plan}. ${moneda} ${monto} cada ${periodo}. Primer cobro al aprobar el pago con ${nombres[proveedor]}.`,
    };
  }
  const acept = pintarAceptaciones(cont, docs, { extra: { renovacion_automatica: textos().casilla } });
  const refrescar = () => {
    const t = textos();
    $('#acepta-renovacion_automatica', cont).checked = false;
    $('label[for=acepta-renovacion_automatica]', cont).textContent = t.casilla;
    $('#resumen-pago').textContent = t.resumen;
    $('#destino-pago').textContent = t.proveedor === 'transferencia'
      ? 'Te mostraremos un código y el concepto que debes poner en la transferencia. Tu Premium se activa al confirmar el ingreso.'
      : t.proveedor === 'paypal'
      ? 'Irás a PayPal para aprobar el pago recurrente. Si no regresas aquí, puedes consultar el estado en Mi cuenta. PayPal puede convertir la moneda según tu cuenta.'
      : 'Irás a Stripe para completar el pago recurrente. Puedes consultar el estado al regresar.';
    btn.textContent = t.proveedor === 'transferencia' ? 'Pedir datos de transferencia' : t.proveedor === 'paypal' ? 'Pagar con PayPal' : 'Pagar con tarjeta';
  };
  $$('input[type=radio]', form).forEach((input) => input.addEventListener('change', refrescar));
  refrescar();
  form.hidden = false;

  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (btn.disabled) return;
    if (!acept.completo()) {
      aviso(out, 'error', 'Faltan aceptaciones', 'Marca las casillas obligatorias e indica si autorizas la renovación.');
      out.focus();
      return;
    }
    ocultar(out);
    const t = textos();
    const campos = $$('fieldset', form);
    campos.forEach((campo) => { campo.disabled = true; });
    ocupado(btn, true, 'Abriendo el pago…');
    try {
      if (t.proveedor === 'transferencia') {
        const r = await api.transferencia({
          intento_id: intento,
          plan: t.plan,
          moneda: t.moneda,
          oferta_id: `premium-${t.plan}-${t.moneda.toLowerCase()}`,
          idioma: document.documentElement.lang,
          aceptaciones: acept.envio(),
          importe_visible_minor: t.minor,
        });
        mostrarTransferencia(out, form, r);
        return;
      }
      const response = await api.checkout({
        intento_id: intento,
        proveedor: t.proveedor,
        plan: t.plan,
        moneda: t.moneda,
        oferta_id: `premium-${t.plan}-${t.moneda.toLowerCase()}`,
        idioma: document.documentElement.lang,
        aceptaciones: acept.envio(),
        importe_visible_minor: t.minor,
      });
      const url = destinoCheckout(response, t.proveedor, intento);
      mem.set('intento', intento);
      location.assign(url);
    } catch (e) {
      campos.forEach((campo) => { campo.disabled = false; });
      ocupado(btn, false);
      aviso(out, 'error', 'No pudimos abrir el pago', mensajeError(e, { 409: 'Ya hay un intento en curso o la suscripción o el método han cambiado.', 422: 'Recarga la página y vuelve a revisar las aceptaciones vigentes.' }));
      out.append(h('p', {}, h('a', { href: estadoUrl(intento), text: 'Comprobar el estado del intento' })));
      out.focus();
    }
  });
}

const espera = {
  creado: ['Preparando el pago', 'Cloud todavía está preparando el intento.'],
  en_navegador: ['Esperando la aprobación del pago', 'Si ya lo aprobaste, espera unos minutos antes de volver a intentarlo.'],
  pagado_pendiente_webhook: ['Esperando la confirmación', 'El pago aún está pendiente de confirmación. No vuelvas a pagar mientras tanto.'],
};
const cerrado = {
  cancelado: ['Intento cancelado', 'Puedes volver a la página de suscripción.'],
  expirado: ['Intento vencido', 'Puedes crear otro intento desde la página de suscripción.'],
  fallido: ['No se confirmó el pago', 'Si ves un cargo, consulta Mi cuenta antes de volver a intentarlo.'],
};

function mostrarConfirmacion(out, recibo) {
  aviso(out, 'ok', 'Pago confirmado', 'Puedes volver a la app.');
  const guardar = h('button', { type: 'button', class: 'button button--outline', text: 'Descargar confirmación' });
  guardar.addEventListener('click', () => {
    const url = URL.createObjectURL(new Blob([JSON.stringify(recibo, null, 2)], { type: 'application/json' }));
    h('a', { href: url, download: 'ferimenty-confirmacion.json' }).click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  });
  out.append(h('dl', { class: 'kv' },
    h('dt', { text: 'Plan' }), h('dd', { text: recibo.plan }),
    h('dt', { text: 'Importe cobrado' }), h('dd', { text: dinero(recibo.importe_final_minor, recibo.moneda) }),
    h('dt', { text: 'Primer cobro' }), h('dd', { text: fecha(recibo.fecha_primer_cobro) }),
    h('dt', { text: 'Próxima renovación' }), h('dd', { text: fecha(recibo.fecha_renovacion) }),
    h('dt', { text: 'Descriptor' }), h('dd', { text: recibo.descriptor })),
  h('div', { class: 'actions' }, guardar, h('a', { href: '/cuenta/', text: 'Ir a Mi cuenta' })));
}

async function estado() {
  const out = $('#resultado'), btn = $('#comprobar');
  await exigirSesion();
  const intento = new URLSearchParams(location.search).get('intento') ?? mem.get('intento');
  if (!idValido(intento)) {
    aviso(out, 'ok', 'Revisa tu cuenta', 'No encontramos el identificador del intento.');
    out.append(h('p', {}, h('a', { href: '/cuenta/', text: 'Ir a Mi cuenta' })));
    return;
  }
  const retardos = [2, 4, 8, 16, 30];
  let n = 0, inicio = Date.now();
  async function consultar() {
    btn.hidden = true;
    let pausa = 0;
    try {
      const r = await api.estadoPago(intento);
      if (r.intento_id !== intento) throw new Error('intento distinto');
      if (r.estado === 'confirmado') {
        const recibo = await api.confirmacion(intento);
        if (recibo.intento_id !== intento) throw new Error('confirmación distinta');
        if (mem.get('intento') === intento) mem.del('intento');
        mostrarConfirmacion(out, recibo);
        return;
      }
      if (cerrado[r.estado]) {
        if (mem.get('intento') === intento) mem.del('intento');
        aviso(out, 'ok', ...cerrado[r.estado]);
        out.append(h('p', {}, h('a', { href: '/cuenta/suscripcion/', text: 'Volver a suscripción' })));
        return;
      }
      if (!espera[r.estado]) throw new Error('estado desconocido');
      aviso(out, 'ok', ...espera[r.estado]);
    } catch (e) {
      aviso(out, 'error', 'No pudimos consultar el pago', mensajeError(e));
      if (e instanceof ApiError && (e.status === 401 || e.status === 404)) return;
      pausa = e instanceof ApiError ? e.retryAfter ?? 0 : 0;
    }
    const retraso = Math.max(pausa, retardos[Math.min(n++, retardos.length - 1)] * (0.85 + Math.random() * 0.3)) * 1000;
    if (Date.now() + retraso >= inicio + 15 * 60 * 1000) { btn.hidden = false; return; }
    setTimeout(consultar, retraso);
  }
  btn.addEventListener('click', () => { n = 0; inicio = Date.now(); void consultar(); });
  await consultar();
}

if (document.body.dataset.page === 'suscripcion') await suscripcion();
else await estado();
