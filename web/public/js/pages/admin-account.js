import { api } from '../api.js';
import { $, h, clear, aviso, ocupado, mensajeError, fecha } from '../ui.js';

const metricLabels = {
  registrados: 'Registrados', activos: 'Activos', pendientes: 'Pendientes de verificar',
  suspendidos: 'Suspendidos', cerrados: 'Cerrados', premium_pagado: 'Premium de pago',
  premium_promocional: 'Premium promocional', premium_dominio: 'Premium de dominio',
};

const accessLabels = {
  pago: 'Premium de pago', dominio: 'Premium permanente', promocion: 'Premium promocional', gratis: 'Gratis',
};

export async function adminAccount() {
  const message = h('div', { class: 'notice', hidden: true });
  const grid = h('dl', { class: 'grid admin-metrics' });
  const results = h('div', { class: 'table-wrap' });
  const previous = h('button', { type: 'button', class: 'button button--outline', disabled: true, text: 'Anterior' });
  const next = h('button', { type: 'button', class: 'button button--outline', disabled: true, text: 'Siguiente' });
  const field = h('input', { id: 'buscar-usuario', type: 'search', maxlength: 254, autocomplete: 'off' });
  const submit = h('button', { type: 'submit', class: 'button', text: 'Buscar' });
  const form = h('form', { class: 'form' },
    h('div', { class: 'field' }, h('label', { for: field.id, text: 'Usuario o correo exacto' }), field), submit);
  const section = h('section', { id: 'gestionar-cuentas', 'aria-labelledby': 'h-soporte' },
    h('h2', { id: 'h-soporte', text: 'Usuarios y actividad' }), message, grid, form, results,
    h('div', { class: 'actions' }, previous, next));
  $('#estado').closest('section').after(section);
  section.after(transferSection());
  const cursors = [undefined];
  let cursorIndex = 0;
  let search;

  async function metrics() {
    const data = await api.adminMetrics();
    clear(grid).append(...Object.entries(metricLabels).map(([key, title]) =>
      h('div', { class: 'card' }, h('dt', { text: title }), h('dd', { text: String(data[key] ?? 0) }))));
  }

  async function action(button, task) {
    ocupado(button, true);
    try { await task(); }
    catch (e) { aviso(message, 'error', 'No se completó la operación', mensajeError(e)); }
    finally { ocupado(button, false); }
  }

  async function users() {
    const data = await api.adminUsers({ buscar: search, desde: cursors[cursorIndex] });
    cursors.length = cursorIndex + 1;
    if (data.siguiente) cursors.push(data.siguiente);
    previous.disabled = cursorIndex === 0;
    next.disabled = !data.siguiente;
    clear(results);
    if (!data.usuarios.length) {
      results.append(h('p', { text: 'Sin cuentas que coincidan con la búsqueda.' }));
      return;
    }
    const body = h('tbody');
    for (const user of data.usuarios) {
      const controls = h('div', { class: 'admin-user-actions' });
      if (!user.es_admin && user.estado === 'activa' && user.correo_verificado) {
        const button = h('button', { type: 'button', class: 'button button--outline', text: 'Enviar recuperación' });
        button.addEventListener('click', () => action(button, async () => {
          if (!confirm(`¿Enviar un enlace de recuperación al correo registrado de ${user.usuario}?`)) return;
          await api.adminRecover(user.id);
          aviso(message, 'ok', 'Recuperación solicitada', 'El enlace se envía al correo registrado de la cuenta.');
        }));
        controls.append(button);
      }
      if (!user.es_admin && ['activa', 'suspendida'].includes(user.estado)) {
        const suspend = user.estado === 'activa';
        const button = h('button', { type: 'button', class: 'button button--outline', text: suspend ? 'Suspender' : 'Reactivar' });
        button.addEventListener('click', () => action(button, async () => {
          const verb = suspend ? 'suspender' : 'reactivar';
          if (!confirm(`¿Quieres ${verb} la cuenta de ${user.usuario}?`)) return;
          await api.adminUpdate(user.id, { estado: suspend ? 'suspendida' : 'activa', version: user.version });
          await Promise.all([users(), metrics()]);
          aviso(message, 'ok', 'Estado actualizado');
        }));
        controls.append(button);
        const name = h('input', { type: 'text', value: user.usuario, minlength: 3, maxlength: 32, pattern: '[a-z0-9_\\-]+', required: true });
        const save = h('button', { type: 'submit', class: 'button button--outline', text: 'Guardar usuario' });
        const edit = h('form', { class: 'form' }, h('label', {}, 'Nuevo usuario', name), save);
        edit.addEventListener('submit', (event) => {
          event.preventDefault();
          action(save, async () => {
            await api.adminUpdate(user.id, { usuario: name.value.trim(), version: user.version });
            await users();
            aviso(message, 'ok', 'Nombre de usuario actualizado');
          });
        });
        controls.append(h('details', {}, h('summary', { text: 'Editar usuario' }), edit));
      }
      const state = user.estado.replaceAll('_', ' ');
      body.append(h('tr', {}, h('th', { scope: 'row', text: user.usuario }),
        h('td', { text: user.correo }), h('td', { text: state }),
        h('td', { text: accessLabels[user.acceso] || '—' }), h('td', { text: fecha(user.creado_en) }), h('td', {}, controls)));
    }
    results.append(h('table', {}, h('thead', {}, h('tr', {},
      ['Usuario', 'Correo', 'Estado', 'Plan', 'Alta', 'Acciones'].map((title) => h('th', { scope: 'col', text: title })))), body));
  }

  form.addEventListener('submit', (event) => {
    event.preventDefault();
    search = field.value.trim() || undefined;
    cursorIndex = 0;
    action(submit, users);
  });
  async function navigate(index) {
    if (index < 0 || index >= cursors.length) return;
    const last = cursorIndex;
    cursorIndex = index;
    previous.disabled = true;
    next.disabled = true;
    try { await users(); }
    catch (error) {
      cursorIndex = last;
      previous.disabled = last === 0;
      next.disabled = last + 1 >= cursors.length;
      aviso(message, 'error', 'Error de consulta', mensajeError(error));
    }
  }
  previous.addEventListener('click', () => navigate(cursorIndex - 1));
  next.addEventListener('click', () => navigate(cursorIndex + 1));
  try { await Promise.all([users(), metrics()]); }
  catch (e) { aviso(message, 'error', 'No pudimos cargar el panel', mensajeError(e)); }
}

/** Confirmar o rechazar una transferencia directa por su código. El importe se escribe en la moneda, p. ej. 1.99. */
function transferSection() {
  const message = h('div', { class: 'notice', hidden: true });
  const code = h('input', { id: 'codigo-transferencia', type: 'text', maxlength: 10, pattern: 'FER-[0-9A-Fa-f]{6}', autocomplete: 'off', required: true, placeholder: 'FER-A1B2C3' });
  const amount = h('input', { id: 'importe-transferencia', type: 'text', inputmode: 'decimal', autocomplete: 'off', required: true, placeholder: '1.99' });
  const confirmButton = h('button', { type: 'submit', class: 'button', text: 'Confirmar ingreso' });
  const rejectButton = h('button', { type: 'button', class: 'button button--outline', text: 'Rechazar intento' });
  const form = h('form', { class: 'form' },
    h('div', { class: 'field' }, h('label', { for: code.id, text: 'Código de la transferencia' }), code),
    h('div', { class: 'field' }, h('label', { for: amount.id, text: 'Importe recibido' }), amount),
    h('div', { class: 'actions' }, confirmButton, rejectButton));
  const codigo = () => code.value.trim().toUpperCase();
  const minor = () => {
    const text = amount.value.trim().replace(',', '.');
    return /^\d+(\.\d{1,2})?$/.test(text) ? Math.round(Number(text) * 100) : null;
  };
  async function run(button, task, done) {
    ocupado(button, true);
    try { await task(); aviso(message, 'ok', done); form.reset(); }
    catch (e) { aviso(message, 'error', 'No se completó la operación', mensajeError(e, { 404: 'No existe un intento con ese código.', 422: 'El importe no coincide con el del intento.' })); }
    finally { ocupado(button, false); }
  }
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    const value = minor();
    if (!/^FER-[0-9A-F]{6}$/.test(codigo()) || value === null) {
      aviso(message, 'error', 'Revisa los datos', 'Escribe el código completo y el importe con hasta dos decimales.');
      return;
    }
    if (!confirm(`¿Confirmas que llegó el pago de ${amount.value.trim()} con el código ${codigo()}? Se activará Premium.`)) return;
    void run(confirmButton, () => api.adminTransferConfirm(codigo(), value), 'Transferencia confirmada');
  });
  rejectButton.addEventListener('click', () => {
    if (!/^FER-[0-9A-F]{6}$/.test(codigo())) {
      aviso(message, 'error', 'Revisa los datos', 'Escribe el código completo.');
      return;
    }
    if (!confirm(`¿Rechazar el intento ${codigo()}?`)) return;
    void run(rejectButton, () => api.adminTransferReject(codigo()), 'Intento rechazado');
  });
  return h('section', { id: 'transferencias', 'aria-labelledby': 'h-transf' },
    h('h2', { id: 'h-transf', text: 'Transferencias directas' }),
    h('p', { class: 'hint', text: 'Confirma solo cuando el dinero ya esté en la cuenta. El registro queda en auditoría con tu cuenta, el código y el importe.' }),
    message, form);
}
