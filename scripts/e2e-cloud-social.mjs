#!/usr/bin/env node
import assert from 'node:assert/strict';
import { createHash, createHmac, createPrivateKey, createPublicKey, generateKeyPairSync, randomBytes, randomUUID, sign, verify } from 'node:crypto';
import { canonicalJson, sha256, signingMessage } from '../services/cloud/wire.mjs';
import { spawn, execFileSync } from 'node:child_process';
import { chmod, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createServer } from 'node:net';
import { createServer as createHttpServer } from 'node:https';
import { getCACertificates, setDefaultCACertificates } from 'node:tls';
import { setTimeout as sleep } from 'node:timers/promises';

assert.equal(process.env.FERIMENTY_IT_SOCIAL, '1', 'Ejecuta con FERIMENTY_IT_SOCIAL=1 y MongoDB local');
const context = execFileSync('docker', ['context', 'show'], { encoding: 'utf8' }).trim();
const endpoint = execFileSync('docker', ['context', 'inspect', context, '--format', '{{.Endpoints.docker.Host}}'], { encoding: 'utf8' }).trim();
assert.match(endpoint, /^unix:\/\//, 'La prueba requiere un motor Docker local');
const db = 'ferimenty_social_test_' + randomBytes(8).toString('hex');
function mongo(js) {
  return execFileSync('docker', ['--context', context, 'compose', '-f', 'deploy/cloud/compose.local.yaml',
    'exec', '-T', 'mongo', 'mongosh', `mongodb://127.0.0.1:27017/${db}?directConnection=true`,
    '--quiet', '--norc', '--eval', js], { encoding: 'utf8' });
}
const probe = createServer();
await new Promise((resolve) => probe.listen(0, '127.0.0.1', resolve));
const address = `127.0.0.1:${probe.address().port}`;
await new Promise((resolve) => probe.close(resolve));
const origin = 'https://' + address;
const dir = await mkdtemp(join(tmpdir(), 'ferimenty-social-'));
const ca = join(dir, 'ca.pem');
const cert = join(dir, 'cert.pem');
const key = join(dir, 'key.pem');
const openssl = (...args) => execFileSync('openssl', args, { cwd: dir, stdio: 'ignore' });
await writeFile(join(dir, 'leaf.cnf'), '[leaf]\nsubjectAltName=IP:127.0.0.1,DNS:localhost\nextendedKeyUsage=serverAuth\n');
openssl('req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '1', '-subj', '/CN=Ferimenty integration CA', '-keyout', 'ca.key', '-out', ca);
openssl('req', '-new', '-newkey', 'rsa:2048', '-nodes', '-subj', '/CN=localhost', '-keyout', key, '-out', 'leaf.csr');
openssl('x509', '-req', '-in', 'leaf.csr', '-CA', ca, '-CAkey', 'ca.key', '-CAcreateserial', '-days', '1', '-extfile', 'leaf.cnf', '-extensions', 'leaf', '-out', cert);
await chmod(key, 0o600);
setDefaultCACertificates([...getCACertificates('default'), await readFile(ca, 'utf8')]);
const mailbox = join(dir, 'mail.jsonl');
await writeFile(mailbox, '');
await chmod(mailbox, 0o600);
const webhookKey = 'whsec_' + randomBytes(18).toString('hex');
const stripeKey = 'sk_test_' + randomBytes(18).toString('hex');
const stripe = { metadata: null, paid: false, cancelled: false, period: Math.floor(Date.now() / 1000) };
const stripeStub = createHttpServer({ cert: await readFile(cert), key: await readFile(key) }, async (request, response) => {
  const json = (status, data) => {
    response.writeHead(status, { 'Content-Type': 'application/json' });
    response.end(JSON.stringify(data));
  };
  if (request.headers.authorization !== 'Bearer ' + stripeKey) return json(401, { error: { type: 'authentication_error' } });
  const { pathname } = new URL(request.url, origin);
  if (pathname.startsWith('/v1/prices/')) {
    const monthly = pathname.endsWith('m_test');
    return json(200, { active: true, currency: 'usd', unit_amount: monthly ? 199 : 1499, recurring: { interval: monthly ? 'month' : 'year', interval_count: 1 } });
  }
  if (request.method === 'POST' && pathname === '/v1/checkout/sessions') {
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    const body = new URLSearchParams(Buffer.concat(chunks).toString());
    stripe.metadata = { intento_id: body.get('metadata[intento_id]'), cuenta_id: body.get('metadata[cuenta_id]') };
    return json(200, { id: 'cs_test_loopback', url: 'https://checkout.stripe.com/c/pay/cs_test_loopback', expires_at: Number(body.get('expires_at')) });
  }
  if (pathname === '/v1/subscriptions/sub_loopback' && stripe.metadata) {
    if (request.method === 'POST') stripe.cancelled = true;
    return json(200, {
      id: 'sub_loopback', customer: 'cus_loopback', currency: 'usd', status: 'active',
      cancel_at_period_end: stripe.cancelled, metadata: stripe.metadata,
      items: { data: [{ price: { id: 'price_m_test' } }] },
    });
  }
  if (pathname === '/v1/invoices') {
    return json(200, { data: stripe.paid ? [{
      id: 'in_loopback', status: 'paid', total: 199, created: stripe.period,
      period_start: stripe.period, period_end: stripe.period + 30 * 86_400,
    }] : [] });
  }
  if (pathname === '/v1/billing_portal/sessions') {
    return json(200, { url: 'https://billing.stripe.com/p/session/loopback' });
  }
  return json(404, { error: { type: 'invalid_request_error', code: 'resource_missing' } });
});
await new Promise((resolve) => stripeStub.listen(0, '127.0.0.1', resolve));
const cloudMaster = randomBytes(32).toString('hex');
const server = spawn('target/debug/ferimenty-cloud', [], {
  stdio: ['ignore', 'ignore', 'inherit'],
  env: {
    PATH: process.env.PATH,
    FERIMENTY_CLOUD_DEV: '1',
    FERIMENTY_CLOUD_TLS_CERT: cert,
    FERIMENTY_CLOUD_TLS_KEY: key,
    FERIMENTY_CLOUD_BIND: address,
    FERIMENTY_SITE_ORIGIN: origin,
    FERIMENTY_API_HOST: 'api.ferimenty.test',
    FERIMENTY_MONGO_DB: db,
    FERIMENTY_CLOUD_MASTER_SECRET: cloudMaster,
    FERIMENTY_CLOUD_DEV_MAIL_FILE: mailbox,
    STRIPE_SECRET_KEY: stripeKey,
    STRIPE_WEBHOOK_SECRET: webhookKey,
    STRIPE_PRICE_MENSUAL_USD: 'price_m_test',
    STRIPE_PRICE_ANUAL_USD: 'price_a_test',
    STRIPE_CA_CERT: ca,
    STRIPE_API_BASE: 'https://127.0.0.1:' + stripeStub.address().port,
    FERIMENTY_SOCIAL_NETWORKS_JSON: JSON.stringify(['red-a', 'red-b'].map(
      (id) => ({ id, nombre: id, url: 'https://example.test/zeedatik/' + id }),
    )),
  },
});
let spawnError;
server.on('error', (error) => { spawnError = error; });

async function poll(fn, timeout = 8_000) {
  const until = Date.now() + timeout;
  do {
    if (spawnError) throw spawnError;
    if (server.exitCode !== null) throw new Error(`Cloud terminó (${server.exitCode})`);
    const match = await fn();
    if (match) return match;
    await sleep(200);
  } while (Date.now() < until);
  throw new Error('No se obtuvo el resultado antes del límite de espera');
}

async function call(path, status, { body, identity, csrf = true, method } = {}) {
  const headers = { Origin: origin };
  if (identity) {
    headers.Cookie = identity.cookie;
    if (csrf) headers['X-CSRF-Token'] = identity.csrf;
  }
  if (body !== undefined) headers['Content-Type'] = 'application/json';
  const result = await fetch(origin + path, {
    method: method ?? (body === undefined ? 'GET' : 'POST'), headers, redirect: 'manual',
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  assert.equal(result.status, status, path);
  assert.equal(result.headers.get('Cache-Control'), 'no-store');
  return { json: [204, 303].includes(result.status) ? null : await result.json(), headers: result.headers };
}

async function appFlow(identity) {
  const key = generateKeyPairSync('ed25519');
  const publicKey = key.publicKey.export({ format: 'jwk' }).x;
  const did = sha256(Buffer.from(publicKey, 'base64url'));
  const kid = 'dev-' + did.slice(0, 16);
  const install = randomBytes(16).toString('hex');
  const keys = { firma_ed25519: publicKey, cifrado_x25519: generateKeyPairSync('x25519').publicKey.export({ format: 'jwk' }).x };
  const integrity = { build_id: 'e2e-local' };
  const seed = createHmac('sha256', Buffer.from(cloudMaster, 'hex')).update('dev-keys').update('service').digest();
  const der = Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), seed]);
  const responseKey = createPublicKey(createPrivateKey({ key: der, format: 'der', type: 'pkcs8' }));

  async function device(path, expected, input, bearer) {
    const body = Buffer.from(input === undefined ? '' : JSON.stringify(input));
    const op = randomUUID();
    const now = Math.floor(Date.now() / 1000);
    const payload = Buffer.from(canonicalJson({
      ver: 1, kid, did, method: 'POST', dest: 'api.ferimenty.test' + path,
      body_sha256: sha256(body), op_id: op, iat: now, exp: now + 60,
    }));
    const signed = sign(null, signingMessage('FPP1', kid, payload), key.privateKey);
    const headers = {
      'Content-Type': 'application/json',
      'Ferimenty-Operation': op,
      'Ferimenty-Signature': `FPP1.${kid}.${payload.toString('base64url')}.${signed.toString('base64url')}`,
    };
    if (bearer) headers.Authorization = 'Bearer ' + bearer;
    const response = await fetch(origin + path, { method: 'POST', headers, body });
    assert.equal(response.status, expected, path);
    assert.equal(response.headers.get('cache-control'), 'no-store');
    const [service, encoded] = response.headers.get('ferimenty-response-signature').split('.');
    assert.equal(service, 'svc-dev');
    const data = Buffer.from(await response.arrayBuffer());
    assert.ok(verify(null, data, responseKey, Buffer.from(encoded, 'base64url')));
    return expected === 204 ? undefined : JSON.parse(data);
  }

  function licenseCap(reply) {
    return JSON.parse(Buffer.from(reply.frl1.split('.')[2], 'base64url')).tope_dia;
  }
  const { json: docs } = await call('/v1/legal/documentos/vigentes?momento=instalacion&idioma=es', 200);
  const aceptaciones = docs.filter((d) => d.modo === 'aceptacion').map(
    ({ documento_codigo, version, idioma, sha256 }) => ({ documento_codigo, version, idioma, sha256 }),
  );
  const desafio = install + ':' + new Date().toISOString().slice(0, 10);
  let solution = 0;
  while (!sha256(`${desafio}:${solution}`).startsWith('000')) solution++;
  const { licencia } = await device('/v1/instalaciones', 201, {
    install_id: install, claves: keys, aceptaciones, integridad: integrity,
    prueba_trabajo: { desafio, solucion: String(solution) },
  });
  assert.equal(licenseCap(licencia), 1);
  const request = await device('/v1/app/dispositivo/autorizar', 201);
  assert.match(request.user_code, /^[A-Z0-9]{4}-[A-Z0-9]{4}$/);
  await call('/v1/web/vincular/codigo', 200, { identity, body: { user_code: request.user_code } });
  const approval = await call('/v1/web/vincular/codigo/decision', 200, {
    identity, body: { decision: 'aprobar', user_code: request.user_code },
  });
  assert.equal(approval.headers.get('location'), null);
  const link = await device('/v1/app/dispositivo/token', 200, {
    device_code: request.device_code, install_id: install, claves: keys,
  });
  assert.equal(licenseCap(link.licencia), 4);
  assert.equal(licenseCap(await device('/v1/licencia/renovar', 200, { install_id: install, integridad: integrity }, link.token_acceso)), 4);
  assert.equal((await call('/v1/web/dispositivos', 200, { identity })).json.length, 1);
  await device('/v1/app/cerrar-sesion', 204, undefined, link.token_acceso);
  assert.equal((await call('/v1/web/dispositivos', 200, { identity })).json.length, 0);
  console.log('Cliente de integración: alta firmada, licencia de 1, enlace HTTPS por código de dispositivo, licencia de 4, renovación y desvinculación.');
}

async function subscriptionFlow(identity) {
  const base = '/v1/suscripciones';
  const { json: docs } = await call('/v1/legal/documentos/vigentes?momento=pago&idioma=es', 200);
  const aceptaciones = docs.filter((d) => d.modo === 'aceptacion').map(
    ({ documento_codigo, version, idioma, sha256 }) => ({ documento_codigo, version, idioma, sha256 }),
  );
  const offer = { plan: 'mensual', moneda: 'USD', oferta_id: 'premium-mensual-usd-v1', idioma: 'es',
    importe_visible_minor: 199, aceptaciones };
  const { json: checkout } = await call(base + '/checkout', 201, { identity, body: offer });
  assert.equal(checkout.intento_id, stripe.metadata.intento_id);
  const mine = async () => (await call(base + '/mia', 200, { identity })).json;
  const status = async () => (await call(base + '/estado/' + checkout.intento_id, 200, { identity })).json;
  assert.equal((await mine()).derechos.plan_efectivo, 'gratis');
  assert.equal((await status()).estado, 'en_navegador');
  const stamp = Math.floor(Date.now() / 1000);
  const event = JSON.stringify({ id: 'evt_loopback', type: 'invoice.paid', data: { object: { id: 'in_loopback', subscription: 'sub_loopback' } } });
  const signature = createHmac('sha256', webhookKey).update(`${stamp}.${event}`).digest('hex');
  const webhook = (sig) => fetch(origin + '/v1/webhooks/stripe', {
    method: 'POST', headers: { 'Stripe-Signature': `t=${stamp},v1=${sig}` }, body: event,
  });
  assert.equal((await webhook('0'.repeat(64))).status, 400);
  stripe.paid = true;
  assert.equal((await webhook(signature)).status, 200);
  await poll(async () => (await status()).estado === 'confirmado');
  const paid = await mine();
  assert.equal(paid.derechos.plan_efectivo, 'premium');
  assert.equal(paid.derechos.puede_invitar_premium, true);
  assert.equal((await webhook(signature)).status, 200);
  assert.equal((await mine()).derechos.version, paid.derechos.version);
  const { json: portal } = await call(base + '/portal', 201, { identity, body: {} });
  assert.match(portal.portal_url, /^https:\/\/billing\.stripe\.com\//);
  await call(base + '/cancelar', 202, { identity, body: {} });
  const ending = await mine();
  assert.ok(ending.cancel_at_period_end);
  assert.equal(ending.derechos.plan_efectivo, 'premium');
  console.log('Suscripción con proveedor HTTPS simulado: checkout, webhook firmado, pago, portal, idempotencia y cancelación.');
}

async function mails(kind, recipient) {
  const lines = (await readFile(mailbox, 'utf8')).split('\n');
  lines.pop(); // La última línea puede seguir en escritura.
  return lines.filter(Boolean).map(JSON.parse).filter((row) => row.kind === kind && row.to === recipient);
}

try {
  await poll(() => fetch(origin + '/readyz').then((r) => r.ok).catch(() => false), 35_000);
  const { json: docs } = await call('/v1/legal/documentos/vigentes?momento=registro&idioma=es', 200);
  const aceptaciones = docs.filter((d) => d.modo === 'aceptacion').map(
    ({ documento_codigo, version, idioma, sha256 }) => ({ documento_codigo, version, idioma, sha256 }),
  );
  async function login(correo, contrasena) {
    const prior = (await mails('LoginCode', correo)).length;
    const { json: challenge } = await call('/v1/web/login/paso1', 200, { body: { correo, contrasena } });
    const message = await poll(async () => (await mails('LoginCode', correo))[prior]);
    const response = await call('/v1/web/login/paso2', 200, {
      body: { desafio_id: challenge.desafio_id, codigo: message.vars.codigo },
    });
    return { correo, csrf: response.json.csrf_token, cookie: response.headers.get('Set-Cookie').split(';', 1)[0] };
  }
  async function account(usuario) {
    const correo = usuario + '@example.test';
    const contrasena = randomBytes(20).toString('hex');
    await call('/v1/web/registro', 202, { body: { usuario, correo, contrasena, aceptaciones } });
    return login(correo, contrasena);
  }

  const owner = await account('seguidor');
  const admin = await account('revisor');
  await appFlow(owner);
  assert.equal(mongo(`db.cuentas.updateOne({usuario:"revisor"},{$set:{rol:"admin"},$inc:{v:1}}).modifiedCount`).trim(), '1');
  const path = '/v1/web/promos/social';
  const review = path + '/revision';
  const redemption = path + '/canje';
  await call(path, 401);
  const { json: wallet } = await call(path, 200, { identity: owner });
  assert.equal(wallet.redes.length, 2);
  assert.equal(wallet.cupones.length, 0);
  const body = { solicitudes: wallet.redes.map(({ id }, i) => ({ red: id, usuario: 'seguidor-' + i })) };
  await call(path, 403, { identity: owner, body, csrf: false });
  const { json: submitted } = await call(path, 200, { identity: owner, body });
  const ids = { cupones: submitted.cupones.map(({ id }) => id) };
  assert.ok(submitted.cupones.every((coupon) => coupon.estado === 'pendiente'));
  await call(review, 403, { identity: owner });
  await call(redemption, 409, { identity: owner, body: ids });
  const { json: queue } = await call(review, 200, { identity: admin });
  assert.equal(queue.length, 2);
  await call(review + '/' + queue[0].id, 403, { identity: owner, body: { version: queue[0].v, aprobar: true } });
  for (const claim of queue) {
    await call(review + '/' + claim.id, 204, { identity: admin, body: { version: claim.v, aprobar: true } });
  }
  await call(redemption, 404, { identity: admin, body: ids });
  const { json: ready } = await call(path, 200, { identity: owner });
  assert.ok(ready.cupones.every((coupon) => coupon.estado === 'disponible'));
  assert.equal(ready.premium_hasta, null);
  const rights = async () => (await call('/v1/suscripciones/mia', 200, { identity: owner })).json.derechos;
  assert.equal((await rights()).plan_efectivo, 'gratis');

  const { json: activated } = await call(redemption, 200, { identity: owner, body: ids });
  assert.equal(Date.parse(activated.premium_hasta) - Date.parse(activated.premium_desde), 2 * 86_400_000);
  assert.ok(activated.cupones.every((coupon) => coupon.estado === 'canjeado'));
  const { json: replay } = await call(redemption, 200, { identity: owner, body: ids });
  assert.equal(replay.premium_hasta, activated.premium_hasta);
  const effective = await rights();
  assert.equal(effective.plan_efectivo, 'premium');
  assert.equal(effective.puede_invitar_premium, false);
  const queued = await poll(async () => {
    const list = await mails('SocialCouponReady', owner.correo);
    return list.length >= 2 && list;
  }, 37_000);
  assert.equal(queued.length, 2);
  assert.equal(new Set(queued.map((m) => m.vars.red)).size, 2);
  const support = '/v1/web/soporte';
  await call(support + '/usuarios', 403, { identity: owner });
  await call(support + '/metricas', 403, { identity: owner });
  const { json: adminList } = await call(support + '/usuarios', 200, { identity: admin });
  assert.equal(adminList.usuarios.length, 2);
  assert.equal(adminList.siguiente, null);
  const { json: searched } = await call(support + '/usuarios?buscar=' + encodeURIComponent(owner.correo), 200, { identity: admin });
  assert.equal(searched.usuarios.length, 1);
  const user = searched.usuarios[0];
  assert.equal(user.usuario, 'seguidor');
  assert.equal(user.correo_verificado, true);
  assert.ok(!Object.hasOwn(user, 'phc'));
  const { json: metrics } = await call(support + '/metricas', 200, { identity: admin });
  assert.equal(metrics.registrados, 2);
  assert.equal(metrics.activos, 2);
  assert.equal(metrics.premium_promocional, 1);
  assert.equal(metrics.premium_pagado, 0);
  const userPath = support + '/usuarios/' + user.id;
  await call(userPath + '/recuperacion', 403, { identity: owner, body: {} });
  await call(userPath + '/recuperacion', 403, { identity: admin, body: {}, csrf: false });
  await call(userPath + '/recuperacion', 204, { identity: admin, body: {} });
  const recovery = await poll(async () => (await mails('Recovery', owner.correo))[0]);
  assert.equal(typeof recovery.vars.token, 'string');
  const password = randomBytes(22).toString('hex');
  const replacement = { token: recovery.vars.token, contrasena_nueva: password };
  await call('/v1/web/recuperar/confirmar', 204, { body: replacement });
  await call('/v1/web/sesion', 401, { identity: owner });
  const recovered = await login(owner.correo, password);
  await call('/v1/web/sesion', 200, { identity: recovered });
  const adminPath = support + '/usuarios/' + adminList.usuarios.find((row) => row.es_admin).id;
  await call(adminPath, 403, { identity: admin, body: { version: 1, estado: 'suspendida' } });
  const { json: current } = await call(support + '/usuarios?buscar=seguidor', 200, { identity: admin });
  const recentVersion = current.usuarios[0].version;
  const { json: suspended } = await call(userPath, 200, { identity: admin, body: { version: recentVersion, estado: 'suspendida' } });
  assert.equal(suspended.estado, 'suspendida');
  await call('/v1/web/sesion', 401, { identity: recovered });
  await call(userPath, 409, { identity: admin, body: { version: recentVersion, estado: 'activa' } });
  const { json: reactivated } = await call(userPath, 200, { identity: admin, body: { version: suspended.version, estado: 'activa' } });
  await call('/v1/web/sesion', 401, { identity: recovered });
  await call(userPath, 409, { identity: admin, body: { version: reactivated.version, usuario: 'revisor' } });
  const { json: renamed } = await call(userPath, 200, { identity: admin, body: { version: reactivated.version, usuario: 'seguidor-editado' } });
  assert.equal(renamed.usuario, 'seguidor-editado');
  assert.equal((await call(support + '/usuarios?buscar=seguidor-editado', 200, { identity: admin })).json.usuarios.length, 1);
  await subscriptionFlow(await account('pagador'));
  const { json: paidStats } = await call(support + '/metricas', 200, { identity: admin });
  assert.equal(paidStats.registrados, 3);
  assert.equal(paidStats.premium_pagado, 1);
  assert.equal(paidStats.premium_promocional, 1);
  console.log('Soporte web: búsqueda, métricas, correo de recuperación, suspensión, reactivación y revocación de sesión.');
  console.log('Axum + MongoDB local: permisos, CSRF, dos revisiones, dos correos, canje de 48 h, reintento e invitación Premium deshabilitada.');
} finally {
  if (server.pid && server.exitCode === null) {
    server.kill('SIGTERM');
    await new Promise((resolve) => server.once('exit', resolve));
  }
  await new Promise((resolve) => stripeStub.close(resolve));
  try { mongo('db.dropDatabase().ok'); }
  finally { await rm(dir, { recursive: true, force: true }); }
}
