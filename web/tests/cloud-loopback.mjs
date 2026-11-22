import assert from 'node:assert/strict';
import { api, configure, ApiError } from '../public/js/api.js';

const base = process.argv[2];
assert.match(base ?? '', /^http:\/\/127\.0\.0\.1:\d+$/);
let cookie;
configure({
  base,
  fetch: async (url, init) => {
    assert.equal(new URL(url).origin, base);
    const headers = new Headers(init.headers);
    headers.set('Origin', base);
    if (cookie) headers.set('Cookie', cookie);
    const response = await fetch(url, { ...init, headers });
    for (const field of response.headers.getSetCookie()) {
      assert.match(field, /^__Host-fsid=/);
      assert.match(field, /; Secure;/);
      assert.match(field, /; HttpOnly;/);
      cookie = /Max-Age=0/.test(field) ? undefined : field.split(';', 1)[0];
    }
    return response;
  },
});

async function mail(kind) {
  const response = await fetch(`${base}/_fixture/mail`);
  assert.equal(response.status, 200);
  const [message, ...rest] = await response.json();
  assert.equal(rest.length, 0);
  assert.equal(message?.kind, kind);
  return message;
}

const docs = await api.legalVigentes('registro');
const aceptaciones = docs.filter((item) => item.modo === 'aceptacion').map(
  ({ documento_codigo, version, idioma, sha256 }) => ({ documento_codigo, version, idioma, sha256 }),
);
assert.ok(aceptaciones.length > 0);
const cuenta = { correo: 'loopback@example.test', usuario: 'loopback', contrasena: 'solo-fake-una-contrasena-42', aceptaciones };
assert.deepEqual(await api.registro(cuenta), { ok: true });
const { desafio_id } = await api.loginPaso1({ correo: cuenta.correo, contrasena: cuenta.contrasena });
assert.equal((await api.loginPaso2({ desafio_id, codigo: (await mail('login')).codigo })).autenticado, true);
assert.equal((await api.sesion()).usuario, cuenta.usuario);
await api.logout();
await assert.rejects(() => api.sesion(), (error) => error instanceof ApiError && error.status === 401);

assert.deepEqual(await api.w0Apuntar({ correo: 'w0-loopback@example.test', consentimiento: { texto_version: 'w0-loopback', sha256: 'a'.repeat(64) }, captcha_token: 'loopback-smoke' }), { ok: true });
assert.deepEqual(await api.w0Confirmar((await mail('confirm')).token), { ok: true });
assert.deepEqual(await api.w0Baja((await mail('welcome')).baja_token), { ok: true });
console.log('Cliente web → Axum TCP loopback: cuentas, sesión y W0');
