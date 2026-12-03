#!/usr/bin/env node
// E2E del cobro de Ferimenty Cloud contra Stripe en MODO TEST, Mongo local y la Stripe CLI.
// Docs: deploy/cloud/README.md (sección «E2E de cobro con Stripe»).
//
//   FERIMENTY_IT_STRIPE=1 node scripts/e2e-cloud-stripe.mjs
//
// Requisitos: Mongo local de X3 en marcha, Stripe CLI con sesión (`stripe login`) y un archivo
// `.env.stripe.local` (ignorado por git) con STRIPE_SECRET_KEY (sk_test_...) y los dos
// STRIPE_PRICE_*_USD. El secreto del webhook lo entrega `stripe listen`; no hace falta guardarlo.
//
// Límite conocido: la página alojada de Checkout necesita un navegador. Aquí se crea la sesión
// con la API de Cloud (y se verifica en Stripe), y el pago se SIMULA creando por API la misma
// suscripción que produciría Checkout (metadata incluida) con la tarjeta de prueba pm_card_visa.
// Los webhooks, la firma y la aplicación son reales. Con E2E_MANUAL_PAY=1 se pausa para pagar en
// el navegador con 4242 4242 4242 4242 en lugar de simular el pago.
import { getCACertificates, setDefaultCACertificates } from 'node:tls';
import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

if (process.env.FERIMENTY_IT_STRIPE !== '1') {
  console.log('E2E de Stripe omitido: defina FERIMENTY_IT_STRIPE=1 para ejecutarlo.');
  process.exit(0);
}

const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
const PORT = Number(process.env.E2E_PORT || 8791);
const BASE = `https://127.0.0.1:${PORT}`;
const ORIGIN = 'https://ferimenty.test';
const STRIPE_CLI = process.env.STRIPE_CLI || (existsSync(`${process.env.HOME}/.stripe/bin/stripe`) ? `${process.env.HOME}/.stripe/bin/stripe` : 'stripe');

// ---- configuración local (sin imprimir secretos)
const envFile = join(root, '.env.stripe.local');
if (!existsSync(envFile)) fail(`falta ${envFile} (STRIPE_SECRET_KEY, STRIPE_PRICE_MENSUAL_USD, STRIPE_PRICE_ANUAL_USD)`);
for (const line of readFileSync(envFile, 'utf8').split('\n')) {
  const m = line.match(/^\s*([A-Z0-9_]+)\s*=\s*(.*?)\s*$/);
  if (m && !line.trim().startsWith('#')) process.env[m[1]] ??= m[2].replace(/^["']|["']$/g, '');
}
for (const name of ['FERIMENTY_CLOUD_TLS_CERT', 'FERIMENTY_CLOUD_TLS_KEY', 'E2E_TLS_CA']) {
  if (!process.env[name] || !existsSync(process.env[name])) fail(`falta el archivo ${name}`);
}
setDefaultCACertificates([...getCACertificates('default'), readFileSync(process.env.E2E_TLS_CA, 'utf8')]);
const KEY = process.env.STRIPE_SECRET_KEY || '';
if (!/^(sk|rk)_test_/.test(KEY)) fail('STRIPE_SECRET_KEY debe ser una llave de prueba (sk_test_ o rk_test_)');
for (const v of ['STRIPE_PRICE_MENSUAL_USD', 'STRIPE_PRICE_ANUAL_USD']) if (!process.env[v]) fail(`falta ${v}`);

const results = [];
const children = [];
const cleanup = [];

function fail(msg) {
  console.error(`ERROR: ${msg}`);
  process.exit(2);
}
function check(name, ok, detail = '') {
  results.push({ name, ok });
  console.log(`${ok ? 'OK  ' : 'FAIL'} ${name}${ok || !detail ? '' : ` — ${detail}`}`);
  if (!ok) throw new Error(`falló: ${name}`);
}
const redact = (t) => String(t).replace(/whsec_\w+/g, 'whsec_***').replace(/(sk|rk)_test_\w+/g, '$1_test_***').slice(0, 400);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(what, fn, ms = 60000) {
  const end = Date.now() + ms;
  let last;
  while (Date.now() < end) {
    last = await fn();
    if (last) return last;
    await sleep(500);
  }
  throw new Error(`tiempo agotado esperando: ${what}`);
}

// ---- Stripe API directa (solo para verificar y para simular el pago)
async function stripe(method, path, params = {}) {
  const body = new URLSearchParams(params).toString();
  const res = await fetch(`https://api.stripe.com${path}${method === 'GET' && body ? `?${body}` : ''}`, {
    method,
    headers: { Authorization: `Bearer ${KEY}`, 'Stripe-Version': '2024-06-20', ...(method === 'POST' ? { 'Content-Type': 'application/x-www-form-urlencoded' } : {}) },
    body: method === 'POST' ? body : undefined,
  });
  const json = await res.json();
  if (!res.ok) throw new Error(`Stripe ${method} ${path}: ${json.error?.code ?? res.status}`);
  return json;
}

// ---- API de Cloud
let cookie = '';
let csrf = '';
async function api(method, path, body, extra = {}) {
  const res = await fetch(`${BASE}${path}`, {
    method,
    headers: { 'content-type': 'application/json', origin: ORIGIN, ...(cookie ? { cookie } : {}), ...(csrf ? { 'x-csrf-token': csrf } : {}), ...extra },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  let json = null;
  try { json = JSON.parse(text); } catch { /* sin cuerpo JSON */ }
  return { status: res.status, json, headers: res.headers };
}

function accept(docs) {
  const list = Array.isArray(docs) ? docs : docs.documentos ?? docs.vigentes ?? [];
  return list.filter((d) => d.modo === 'aceptacion').map(({ documento_codigo, version, idioma, sha256 }) => ({ documento_codigo, version, idioma, sha256 }));
}

async function main() {
  // 1. Compilar y levantar el servidor y el reenvío de webhooks.
  const build = spawnSync('cargo', ['build', '--locked', '-p', 'ferimenty-cloud'], { cwd: root, stdio: 'inherit' });
  if (build.status !== 0) fail('no compiló ferimenty-cloud');

  const secretOut = spawnSync(STRIPE_CLI, ['listen', '--api-key', KEY, '--print-secret'], { encoding: 'utf8' });
  const whsec = (secretOut.stdout || '').trim();
  if (!/^whsec_/.test(whsec)) fail('`stripe listen --print-secret` no devolvió un secreto (¿sesión de la CLI?)');

  const EVENTS = 'checkout.session.completed,customer.subscription.created,customer.subscription.updated,customer.subscription.deleted,invoice.paid,invoice.payment_failed';
  const listener = spawn(STRIPE_CLI, ['listen', '--api-key', KEY, '--events', EVENTS, '--forward-to', `${BASE}/v1/webhooks/stripe`], { stdio: ['ignore', 'pipe', 'pipe'] });
  children.push(listener);
  await new Promise((ok, no) => {
    let seen = '';
    const t = setTimeout(() => no(new Error(`stripe listen no quedó listo: ${redact(seen)}`)), 30000);
    const onData = (d) => {
      seen += String(d);
      if (seen.includes('Ready!')) { clearTimeout(t); ok(); }
    };
    listener.stdout.on('data', onData);
    listener.stderr.on('data', onData);
    listener.on('exit', (code) => { clearTimeout(t); no(new Error(`stripe listen terminó (${code}): ${redact(seen)}`)); });
  });

  const work = mkdtempSync(join(tmpdir(), 'ferimenty-e2e-'));
  cleanup.push(() => rmSync(work, { recursive: true, force: true }));
  const mailFile = join(work, 'mail.jsonl');
  const db = `ferimenty_e2e_${Date.now()}`;
  const server = spawn(join(root, 'target/debug/ferimenty-cloud'), [], {
    env: {
      ...process.env,
      FERIMENTY_CLOUD_DEV: '1',
      FERIMENTY_CLOUD_MASTER_SECRET: randomBytes(32).toString('hex'),
      FERIMENTY_CLOUD_BIND: `127.0.0.1:${PORT}`,
      FERIMENTY_MONGO_DB: db,
      FERIMENTY_SITE_ORIGIN: ORIGIN,
      FERIMENTY_CLOUD_DEV_MAIL_FILE: mailFile,
      STRIPE_WEBHOOK_SECRET: whsec,
      RUST_LOG: 'warn',
    },
    stdio: ['ignore', 'inherit', 'inherit'],
  });
  children.push(server);
  cleanup.push(() => spawnSync('docker', ['compose', '-f', join(root, 'deploy/cloud/compose.local.yaml'), 'exec', '-T', 'mongo', 'mongosh', `mongodb://127.0.0.1:27017/${db}?directConnection=true`, '--quiet', '--norc', '--eval', 'db.dropDatabase().ok'], { stdio: 'ignore' }));
  await until('/readyz', async () => (await fetch(`${BASE}/readyz`).catch(() => ({ status: 0 }))).status === 200, 30000);
  check('servidor listo con Mongo real (readyz 200)', true);

  // 2. Cuenta y sesión.
  const reg = await (await fetch(`${BASE}/v1/legal/documentos/vigentes?momento=registro&idioma=es`)).json();
  const email = `e2e-${Date.now()}@example.test`;
  const pass = 'una-clave-de-prueba-901';
  let r = await api('POST', '/v1/web/registro', { correo: email, usuario: `e2e${Date.now() % 1e6}`, contrasena: pass, aceptaciones: accept(reg) });
  check('registro aceptado (202)', r.status === 202, `HTTP ${r.status}`);
  r = await api('POST', '/v1/web/login/paso1', { correo: email, contrasena: pass });
  const mails = () => (existsSync(mailFile) ? readFileSync(mailFile, 'utf8').trim().split('\n').filter(Boolean).map((l) => JSON.parse(l)) : []);
  const code = await until('código de acceso', () => mails().find((m) => m.kind === 'LoginCode')?.vars?.codigo);
  r = await api('POST', '/v1/web/login/paso2', { desafio_id: r.json.desafio_id, codigo: code });
  check('login con código (200)', r.status === 200, `HTTP ${r.status}`);
  cookie = r.headers.get('set-cookie').split(';')[0];
  csrf = r.json.csrf_token;

  // 3. Checkout por la API de Cloud, verificado en Stripe.
  const pay = await (await fetch(`${BASE}/v1/legal/documentos/vigentes?momento=pago&idioma=es`)).json();
  const checkoutBody = { plan: 'mensual', moneda: 'USD', oferta_id: 'premium-mensual-usd-v1', idioma: 'es', importe_visible_minor: 199, aceptaciones: accept(pay) };
  r = await api('POST', '/v1/suscripciones/checkout', checkoutBody);
  check('checkout creado (201) con URL alojada de Stripe', r.status === 201 && /^https:\/\/checkout\.stripe\.com\//.test(r.json?.checkout_url ?? ''), `HTTP ${r.status} ${JSON.stringify(r.json)}`);
  const intento = r.json.intento_id;
  const sessionId = new URL(r.json.checkout_url).pathname.split('/').find((p) => p.startsWith('cs_test_'));
  const session = await stripe('GET', `/v1/checkout/sessions/${sessionId}`, { 'expand[]': 'line_items' });
  check('la sesión es de suscripción, abierta y con el precio mensual', session.mode === 'subscription' && session.status === 'open' && session.line_items.data[0].price.id === process.env.STRIPE_PRICE_MENSUAL_USD);
  check('la sesión lleva intento_id y cuenta_id en metadata', session.metadata.intento_id === intento && !!session.metadata.cuenta_id);
  r = await api('POST', '/v1/suscripciones/checkout', checkoutBody);
  check('segundo checkout rechazado (409 intento_en_curso)', r.status === 409 && r.json?.code === 'intento_en_curso', `HTTP ${r.status}`);
  r = await api('GET', '/v1/suscripciones/mia');
  check('antes de pagar no hay derechos Premium', r.json?.estado_proveedor === 'ninguna' && r.json?.derechos?.plan_efectivo === 'gratis');

  // 4. Pago (simulado por API o manual).
  let customer;
  let subscription;
  if (process.env.E2E_MANUAL_PAY === '1') {
    console.log(`\nPague en el navegador con 4242 4242 4242 4242:\n${session.url}\n`);
  } else {
    customer = await stripe('POST', '/v1/customers', { description: 'ferimenty e2e (test)' });
    cleanup.push(() => stripe('DELETE', `/v1/customers/${customer.id}`).catch(() => {}));
    await stripe('POST', '/v1/payment_methods/pm_card_visa/attach', { customer: customer.id });
    subscription = await stripe('POST', '/v1/subscriptions', {
      customer: customer.id,
      'items[0][price]': process.env.STRIPE_PRICE_MENSUAL_USD,
      default_payment_method: (await stripe('GET', '/v1/payment_methods', { customer: customer.id, type: 'card' })).data[0].id,
      'metadata[intento_id]': intento,
      'metadata[cuenta_id]': session.metadata.cuenta_id,
    });
    cleanup.push(() => stripe('DELETE', `/v1/subscriptions/${subscription.id}`).catch(() => {}));
  }

  // 5. Los webhooks reales deben llevar a Premium (y solo por webhook).
  const premium = await until('derechos Premium por webhook', async () => {
    const x = await api('GET', '/v1/suscripciones/mia');
    return x.json?.derechos?.plan_efectivo === 'premium' ? x.json : null;
  }, 90000);
  check('derechos Premium tras los webhooks de Stripe', premium.estado_proveedor === 'active' && premium.plan === 'mensual');
  check('la versión de derechos es 1', premium.derechos.version === 1, `versión ${premium.derechos.version}`);
  r = await api('GET', `/v1/suscripciones/estado/${intento}`);
  check('el intento queda confirmado', r.json?.estado === 'confirmado', JSON.stringify(r.json));

  // 6. Firma inválida: 400.
  const bad = await fetch(`${BASE}/v1/webhooks/stripe`, { method: 'POST', headers: { 'stripe-signature': `t=${Math.floor(Date.now() / 1000)},v1=${'0'.repeat(64)}` }, body: '{}' });
  check('webhook con firma inválida: 400', bad.status === 400, `HTTP ${bad.status}`);

  // 7. Cancelación al fin del periodo, convergida con Stripe.
  r = await api('POST', '/v1/suscripciones/cancelar', {});
  check('cancelación aceptada (202)', r.status === 202, `HTTP ${r.status}`);
  const cancelled = await until('cancel_at_period_end', async () => {
    const x = await api('GET', '/v1/suscripciones/mia');
    return x.json?.cancel_at_period_end ? x.json : null;
  });
  check('cancel_at_period_end converge y sube la versión de derechos', cancelled.derechos.version === 2 && cancelled.derechos.plan_efectivo === 'premium', JSON.stringify(cancelled.derechos));
  if (subscription) {
    const remote = await stripe('GET', `/v1/subscriptions/${subscription.id}`);
    check('Stripe confirma cancel_at_period_end', remote.cancel_at_period_end === true);
  }
}

let exit = 0;
try {
  await main();
} catch (e) {
  console.error(`\nE2E fallido: ${e.message}`);
  exit = 1;
} finally {
  for (const c of children) c.kill('SIGTERM');
  await sleep(500);
  for (const fn of cleanup.reverse()) { try { await fn(); } catch { /* limpieza best effort */ } }
  const ok = results.filter((x) => x.ok).length;
  console.log(`\n${ok}/${results.length} comprobaciones superadas${exit ? ' (con fallo)' : ''}`);
}
process.exit(exit);
