import assert from 'node:assert/strict'
import { createPrivateKey, createPublicKey, sign } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { evaluateLicense, verifyActivation, verifyLicense, verifyPossession, verifyRevocation, verifyTicket } from '../documents.mjs'
import { QuotaLedger } from '../quota.mjs'
import { TicketRecord } from '../tickets.mjs'
import { applyKeyset, canonicalJson, parseCanonical, sha256, signingMessage } from '../wire.mjs'

const vectorDirectory = new URL('../../../crates/ferimenty-licensing/tests/vectors/', import.meta.url)
const files = ['canonical', 'keys', 'licenses', 'quota', 'revocation', 'tickets']
const load = name => JSON.parse(readFileSync(new URL(name + '.json', vectorDirectory), 'utf8'))
const keys = load('keys')
const root = keys.root.pk_hex
const at = keys.T0
const trust = applyKeyset(keys.keyset_token, root, at)

function shape(record, required, optional = []) {
  assert.deepEqual(Object.keys(record).filter(key => !optional.includes(key)).sort(), [...required].sort())
}

function expect(call, code) {
  return code === 'ok' ? assert.doesNotThrow(call) : assert.throws(call, { code })
}

function signatureMutation(token) {
  const parts = token.split('.')
  const signature = Buffer.from(parts[3], 'base64url')
  signature[0] ^= 1
  parts[3] = signature.toString('base64url')
  return parts.join('.')
}

function mutatedCode(token, now, magic) {
  const [format, kid] = token.split('.')
  if (format !== magic) return 'Malformed'
  const entry = trust.keys.get(kid)
  if (!entry) return 'UnknownKey'
  if (entry.status === 'revoked') return 'KeyRevoked'
  if (entry.status === 'retiring' && now > entry.verify_until) return 'KeyRetired'
  return 'BadSignature'
}

// Estas semillas son exclusivamente los fixtures públicos de prueba de Rust.
function privateKey(seed) {
  return createPrivateKey({
    key: Buffer.from('302e020100300506032b657004220420' + seed, 'hex'),
    format: 'der', type: 'pkcs8',
  })
}

function publicHex(seed) {
  return createPublicKey(privateKey(seed)).export({ format: 'der', type: 'spki' }).subarray(-32).toString('hex')
}

function signFixture(magic, document, seed) {
  const body = Buffer.from(canonicalJson(document))
  const signature = sign(null, signingMessage(magic, document.kid, body), privateKey(seed))
  return [magic, document.kid, body.toString('base64url'), signature.toString('base64url')].join('.')
}

test('IOP-1 consume los seis archivos de vectores', () => {
  assert.deepEqual(readdirSync(vectorDirectory).filter(name => name.endsWith('.json')).sort(),
    files.map(name => name + '.json'))
})

test('FKS1, raíz, rotación y fixtures de claves', () => {
  shape(keys, ['T0', 'T0_iso', '_warning', 'devices', 'keyset_payload', 'keyset_rollback_token',
    'keyset_signed_by_service_key_token', 'keyset_token', 'root', 'service_keys', 'test_only'])
  assert.equal(keys.test_only, true)
  assert.equal(Date.parse(keys.T0_iso) / 1_000, at)
  assert.equal(keys.root.kid, 'root')
  assert.equal(publicHex(keys.root.seed_hex), root)
  for (const key of Object.values(keys.devices)) {
    assert.equal(publicHex(key.seed_hex), key.pk_hex)
    assert.equal(sha256(Buffer.from(key.pk_hex, 'hex')), key.did)
  }
  for (const [kid, key] of Object.entries(keys.service_keys)) {
    assert.equal(publicHex(key.seed_hex), key.pk_hex)
    assert.equal(trust.keys.get(kid)?.status ?? 'not in key set', key.status)
    if (trust.keys.has(kid)) assert.equal(trust.keys.get(kid).key.toString('hex'), key.pk_hex)
  }
  assert.equal(trust.serial, 7)
  assert.deepEqual(trust.document, keys.keyset_payload)
  expect(() => applyKeyset(keys.keyset_rollback_token, root, at, trust), 'InvalidClaims')
  expect(() => applyKeyset(keys.keyset_signed_by_service_key_token, root, at, trust), 'BadSignature')
  for (const token of [keys.keyset_token, keys.keyset_rollback_token, keys.keyset_signed_by_service_key_token]) {
    expect(() => applyKeyset(signatureMutation(token), root, at, trust), 'BadSignature')
  }
})

const canonical = load('canonical')
shape(canonical, ['_note', 'cases', 'rejected'])
for (const [index, item] of canonical.cases.entries()) {
  test(`JSON canónico y SHA-256 ${index + 1}`, () => {
    shape(item, ['canonical', 'input', 'sha256'])
    assert.equal(canonicalJson(item.input), item.canonical)
    assert.equal(sha256(item.canonical), item.sha256)
    assert.deepEqual(parseCanonical(Buffer.from(item.canonical)), item.input)
  })
}
for (const item of canonical.rejected) {
  test(`JSON rechazado: ${item.why}`, () => {
    shape(item, ['json', 'why'])
    expect(() => parseCanonical(Buffer.from(item.json)), item.why.startsWith('no canonico') ? 'NonCanonical' : 'Malformed')
  })
}

const revocation = load('revocation')
test('FRV1: carga, mutación y clave ajena', () => {
  shape(revocation, ['_warning', 'payload', 'signed_by_unknown_key_token', 'tampered_token', 'token'])
  assert.deepEqual(verifyRevocation(revocation.token, trust.keys, at), revocation.payload)
  expect(() => verifyRevocation(revocation.tampered_token, trust.keys, at), 'BadSignature')
  expect(() => verifyRevocation(revocation.signed_by_unknown_key_token, trust.keys, at), 'UnknownKey')
  for (const token of [revocation.token, revocation.tampered_token, revocation.signed_by_unknown_key_token]) {
    expect(() => verifyRevocation(signatureMutation(token), trust.keys, at), mutatedCode(token, at, 'FRV1'))
  }
})

const licenses = load('licenses')
shape(licenses, ['_warning', 'cases'])
const licenseStates = { UnknownKey: 'UnknownKey', KeyRetired: 'UnknownKey', KeyRevoked: 'Revoked' }
for (const item of licenses.cases) {
  test(`FRL1: ${item.name}`, () => {
    shape(item, ['name', 'description', 'token', 'now', 'app_version', 'build_id', 'last_seen_time', 'server_time_hint',
      'revocation_list', 'expect'])
    const list = item.revocation_list ? verifyRevocation(item.revocation_list, trust.keys, at) : null
    const env = { ...item, revocations: list }
    const actual = evaluateLicense(item.token, trust.keys, env)
    assert.deepEqual({ days_left: null, ...actual }, item.expect)
    const mutated = signatureMutation(item.token)
    const now = item.server_time_hint ?? item.now
    const code = mutatedCode(item.token, now, 'FRL1')
    expect(() => verifyLicense(mutated, trust.keys, now), code)
    assert.equal(evaluateLicense(mutated, trust.keys, env).state, licenseStates[code] ?? 'BadSignature')
    if (item.revocation_list) {
      expect(() => verifyRevocation(signatureMutation(item.revocation_list), trust.keys, at), 'BadSignature')
    }
  })
}

const tickets = load('tickets')
shape(tickets, ['_warning', 'lifecycle', 'possession', 'verify'])
for (const item of tickets.verify) {
  test(`FTK1: ${item.name}`, () => {
    shape(item, ['name', 'description', 'token', 'now', 'expect'])
    expect(() => verifyTicket(item.token, trust.keys, item.now), item.expect)
    expect(() => verifyTicket(signatureMutation(item.token), trust.keys, item.now),
      mutatedCode(item.token, item.now, 'FTK1'))
  })
}

for (const scenario of tickets.lifecycle) {
  test(`Ciclo de ticket: ${scenario.name}`, () => {
    shape(scenario, ['name', 'description', 'steps', 'ticket'])
    const record = new TicketRecord(verifyTicket(scenario.ticket, trust.keys, at))
    expect(() => verifyTicket(signatureMutation(scenario.ticket), trust.keys, at), 'BadSignature')
    for (const [index, step] of scenario.steps.entries()) {
      shape(step, ['did', 'expect', 'now', 'op', 'op_id', 'refund', 'verified'])
      assert.deepEqual(record.apply(step), { outcome: step.expect, refund: step.refund }, `paso ${index + 1}`)
    }
  })
}

const possession = tickets.possession
shape(possession, ['_warning', 'cases', 'device_pk_hex', 'request', 'token'])
shape(possession.request, ['method', 'dest', 'body', 'op_id'])
for (const item of possession.cases) {
  test(`FPP1: ${item.name}`, () => {
    shape(item, ['name', 'now', 'expect'], ['device_pk_hex', 'method', 'dest', 'body', 'op_id'])
    const request = { ...possession.request, ...item }
    const device = item.device_pk_hex ?? possession.device_pk_hex
    expect(() => verifyPossession(possession.token, device, request, item.now), item.expect)
    expect(() => verifyPossession(signatureMutation(possession.token), device, request, item.now),
      device === possession.device_pk_hex ? 'BadSignature' : 'InvalidClaims')
  })
}

test('FTA1 ligado al ticket, el dispositivo y la operación', () => {
  const ticket = verifyTicket(tickets.lifecycle[0].ticket, trust.keys, at)
  const document = {
    ver: 1, iss: ticket.iss, kid: ticket.kid, tid: ticket.tid, did: ticket.did,
    op_id: 'op-a1', activado_en: at + 60, cerrar_hasta: at + 60 + 43_200,
  }
  const seed = keys.service_keys[ticket.kid].seed_hex
  const receipt = signFixture('FTA1', document, seed)
  assert.deepEqual(verifyActivation(receipt, trust.keys, at), document)
  expect(() => verifyActivation(signatureMutation(receipt), trust.keys, at), 'BadSignature')
  const late = signFixture('FTA1', { ...document, cerrar_hasta: document.cerrar_hasta + 1 }, seed)
  expect(() => verifyActivation(late, trust.keys, at), 'InvalidClaims')
  expect(() => verifyActivation(tickets.lifecycle[0].ticket, trust.keys, at), 'Malformed')
})

test('Ed25519 rechaza claves y R débiles, y S fuera del rango canónico', () => {
  const [magic, kid, payload, signature] = revocation.token.split('.')
  const identity = Buffer.alloc(32)
  identity[0] = 1
  const weakTrust = new Map(trust.keys)
  weakTrust.set(kid, { key: identity, status: 'active' })
  expect(() => verifyRevocation(revocation.token, weakTrust, at), 'BadSignature')

  const invalidPoint = Buffer.from(signature, 'base64url')
  identity.copy(invalidPoint)
  expect(() => verifyRevocation([magic, kid, payload, invalidPoint.toString('base64url')].join('.'),
    trust.keys, at), 'BadSignature')

  const invalidScalar = Buffer.from(signature, 'base64url')
  invalidScalar.fill(0xff, 32)
  expect(() => verifyRevocation([magic, kid, payload, invalidScalar.toString('base64url')].join('.'),
    trust.keys, at), 'BadSignature')
})

const quota = load('quota')
shape(quota, ['_note', 'scenarios'])
for (const scenario of quota.scenarios) {
  test(`Cuota: ${scenario.name}`, () => {
    shape(scenario, ['name', 'description', 'rights', 'steps'])
    const ledger = new QuotaLedger()
    for (const [index, step] of scenario.steps.entries()) {
      switch (step.op) {
        case 'grant':
          shape(step, ['op', 'grant'])
          ledger.addGrant(step.grant)
          break
        case 'refund':
          shape(step, ['op', 'tid', 'at', 'cause'])
          ledger.refund(step.tid)
          break
        case 'decide': {
          shape(step, ['op', 'request', 'now', 'expect'])
          const decision = ledger.decide(scenario.rights, step.request, step.now)
          assert.deepEqual(decision, step.expect, `paso ${index + 1}`)
          if (decision.decision === 'allow' && !decision.replayed) ledger.record(step.request, decision.reserve)
          break
        }
        default: assert.fail(`Operación de cuota desconocida: ${step.op}`)
      }
    }
  })
}
