import { api } from '../api.js';
import { $, h, clear, aviso, ocupado, mensajeError, fechaHora } from '../ui.js';

const STATES = { pendiente: 'En revisión', disponible: 'Listo para activar', canjeado: 'Activado', rechazado: 'Revisión rechazada' };
const conflict = { 409: 'La solicitud cambió o este usuario ya tiene un cupón. Actualiza la página y revisa el estado.' };

export async function socialPromos(session, refreshSubscription) {
  const section = $('#promos');
  const content = $('#promos-cupones');
  const message = $('#msg-promos');

  function act(button, title, task) {
    return async (event) => {
      event.preventDefault();
      ocupado(button, true);
      try { await task(); }
      catch (error) { aviso(message, 'error', title, mensajeError(error, conflict)); }
      finally { ocupado(button, false); }
    };
  }

  function render(wallet) {
    section.hidden = !wallet.redes.length && !wallet.cupones.length && !wallet.premium_hasta && session.rol !== 'admin';
    clear(content);
    if (wallet.premium_hasta) {
      const since = Date.parse(wallet.premium_desde);
      content.append(h('p', { text: since > Date.now()
        ? `Días de la campaña programados del ${fechaHora(wallet.premium_desde)} al ${fechaHora(wallet.premium_hasta)}.`
        : `Días de la campaña activos hasta el ${fechaHora(wallet.premium_hasta)}.` }));
    }

    const available = wallet.redes.filter((red) => !wallet.cupones.some((c) => c.red === red.id && c.estado !== 'rechazado'));
    if (available.length) {
      const form = h('form', { class: 'form' });
      const choices = h('div', { class: 'promo-options', role: 'group', 'aria-label': 'Redes de Zeedatik' });
      const fields = h('div', { class: 'stack' });
      const send = h('button', { class: 'button', type: 'submit', disabled: true, text: 'Enviar a revisión' });
      const selected = new Map();
      for (const network of available) {
        const button = h('button', { class: 'button promo-option', type: 'button', 'aria-pressed': 'false', text: network.nombre });
        const previous = wallet.cupones.find((c) => c.red === network.id);
        const input = h('input', { id: 'social-' + network.id, required: true, maxlength: 80, autocomplete: 'off', value: previous?.usuario });
        const field = h('div', { class: 'field', hidden: true },
          h('label', { for: input.id, text: `Tu usuario en ${network.nombre}` }), input,
          h('a', { href: network.url, target: '_blank', rel: 'noopener noreferrer', text: `Abrir perfil de Zeedatik en ${network.nombre}` }));
        input.disabled = true;
        button.addEventListener('click', () => {
          const choose = !selected.has(network.id);
          button.setAttribute('aria-pressed', String(choose));
          input.disabled = field.hidden = !choose;
          if (choose) selected.set(network.id, input);
          else selected.delete(network.id);
          send.disabled = !selected.size;
        });
        choices.append(button);
        fields.append(field);
      }
      form.append(choices, fields, send);
      form.addEventListener('submit', act(send, 'No pudimos enviar la solicitud', async () => {
        const solicitudes = [...selected].map(([red, input]) => ({ red, usuario: input.value.trim() }));
        render(await api.enviarPromoSocial(solicitudes));
        aviso(message, 'ok', 'Solicitud recibida', 'El equipo verificará el seguimiento. Cuando apruebe un cupón, te enviaremos un correo.');
      }));
      content.append(form);
    }

    if (!wallet.cupones.length) return;
    const list = h('ul', { class: 'list-plain' });
    const redeem = h('button', { class: 'button', type: 'button', disabled: true, text: 'Activar días' });
    const all = h('button', { class: 'button button--outline', type: 'button', text: 'Seleccionar todos' });
    const checks = [];
    function update() {
      const count = checks.filter((input) => input.checked).length;
      redeem.disabled = count === 0;
      redeem.textContent = count ? `Activar ${count} ${count === 1 ? 'día' : 'días'}` : 'Activar días';
      all.textContent = count === checks.length ? 'Deseleccionar todos' : 'Seleccionar todos';
    }
    for (const coupon of wallet.cupones) {
      const label = `${coupon.nombre} · @${coupon.usuario} · ${STATES[coupon.estado]}`;
      if (coupon.estado !== 'disponible') {
        list.append(h('li', { class: 'row', text: label }));
        continue;
      }
      const input = h('input', { type: 'checkbox', value: coupon.id });
      input.addEventListener('change', update);
      checks.push(input);
      list.append(h('li', { class: 'row' }, h('label', {}, input, ' ', label + ' · 1 día')));
    }
    content.append(h('h3', { text: 'Mis cupones' }), list);
    if (!checks.length) return;
    all.addEventListener('click', () => {
      const select = checks.some((input) => !input.checked);
      for (const input of checks) input.checked = select;
      update();
    });
    redeem.addEventListener('click', act(redeem, 'No pudimos activar los días', async () => {
      const ids = checks.filter((input) => input.checked).map((input) => input.value);
      render(await api.canjearPromoSocial(ids));
      aviso(message, 'ok', 'Canje confirmado');
      await refreshSubscription();
    }));
    content.append(h('div', { class: 'actions' }, all, redeem));
  }

  async function review() {
    const panel = $('#promos-revision');
    const pending = await api.revisionPromoSocial();
    panel.hidden = false;
    clear(panel).append(h('h3', { text: 'Revisión de seguimientos' }));
    if (!pending.length) panel.append(h('p', { text: 'Sin solicitudes pendientes.' }));
    for (const claim of pending) {
      const buttons = [true, false].map((approve) => {
        const button = h('button', { type: 'button', class: 'button button--outline', text: approve ? 'Aprobar' : 'Rechazar' });
        button.addEventListener('click', act(button, 'No pudimos guardar la revisión', async () => {
          await api.decidirPromoSocial(claim.id, claim.v, approve);
          aviso(message, 'ok', approve ? 'Cupón aprobado' : 'Solicitud rechazada');
          await review();
        }));
        return button;
      });
      panel.append(h('div', { class: 'card' },
        h('p', {}, h('strong', { text: `@${claim.usuario}` }), ' en ',
          h('a', { href: claim.url, target: '_blank', rel: 'noopener noreferrer', text: claim.nombre })),
        h('div', { class: 'actions' }, buttons)));
    }
  }

  try { render(await api.promoSocial()); }
  catch (error) { section.hidden = false; aviso(message, 'error', 'No pudimos cargar la promoción', mensajeError(error)); }
  if (session.rol === 'admin') {
    try { await review(); }
    catch (error) { aviso(message, 'error', 'No pudimos cargar las solicitudes', mensajeError(error)); }
  }
}
