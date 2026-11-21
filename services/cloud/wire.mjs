import { createHash, createPublicKey, verify } from 'node:crypto'

export class ContractError extends Error {
  constructor(code, message) {
    super(message)
    this.name = 'ContractError'
    this.code = code
  }
}

export function requireContract(condition, code, message) {
  if (!condition) throw new ContractError(code, message)
}

const malformed = (condition, message) => requireContract(condition, 'Malformed', message)
const wellFormed = value => !/[\uD800-\uDFFF]/u.test(value)
export const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')
export const validKid = value => typeof value === 'string' && /^[a-z0-9_-]{1,64}$/.test(value)

export function canonicalJson(value) {
  if (typeof value === 'number') {
    malformed(Number.isSafeInteger(value), 'Se esperaba un entero seguro')
    return String(value)
  }
  if (typeof value === 'string') {
    malformed(wellFormed(value), 'Texto Unicode inválido')
    return JSON.stringify(value)
  }
  if (value === null || typeof value === 'boolean') return JSON.stringify(value)
  if (Array.isArray(value)) return '[' + value.map(canonicalJson).join(',') + ']'
  malformed(typeof value === 'object', 'Se esperaba un valor JSON')
  const entries = Object.keys(value).sort().map(key => canonicalJson(key) + ':' + canonicalJson(value[key]))
  return '{' + entries.join(',') + '}'
}

export function parseCanonical(bytes) {
  let source, value
  try {
    source = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes)
    value = JSON.parse(source)
  } catch {
    throw new ContractError('Malformed', 'Se esperaba JSON UTF-8 válido')
  }
  // JSON.parse pierde la diferencia entre un entero y un flotante como 1.0.
  const lexicalValues = /"(?:[^"\\]|\\[\s\S])*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g
  for (const [lexeme] of source.matchAll(lexicalValues)) {
    if (!lexeme.startsWith('"')) {
      malformed(!/[.eE]/.test(lexeme) && lexeme !== '-0', 'Número con representación no entera')
    }
  }
  requireContract(Buffer.from(canonicalJson(value)).equals(bytes), 'NonCanonical', 'JSON no canónico')
  return value
}

function decode(segment) {
  malformed(/^[a-zA-Z0-9_-]*$/.test(segment), 'base64url inválido')
  const bytes = Buffer.from(segment, 'base64url')
  malformed(bytes.toString('base64url') === segment, 'base64url no canónico')
  return bytes
}

export function split(magic, token) {
  malformed(typeof token === 'string', 'Se esperaba un token')
  const segments = token.split('.')
  malformed(segments.length === 4 && segments[0] === magic && validKid(segments[1]), 'Sobre inválido')
  const signature = decode(segments[3])
  malformed(signature.length === 64, 'La firma debe ocupar 64 bytes')
  return { kid: segments[1], payload: decode(segments[2]), signature }
}

export function signingMessage(magic, kid, payload) {
  return Buffer.concat([Buffer.from(`ferimenty/${magic}/v1\n${kid}\n`), payload])
}

const ED25519_SPKI = Buffer.from('302a300506032b6570032100', 'hex')
const ED25519_ORDER = Buffer.from('1000000000000000000000000000000014def9dea2f79cd65812631a5cf5d3ed', 'hex')
const ED25519_FIELD = Buffer.from('7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffed', 'hex')

// Las ocho codificaciones de EIGHT_TORSION de curve25519-dalek se reducen
// a cinco coordenadas Y al quitar el bit de signo; sus variantes p y p+1
// también representan puntos débiles al reducirlas módulo p.
const SMALL_ORDER_Y = new Set([
  '0000000000000000000000000000000000000000000000000000000000000000',
  '0100000000000000000000000000000000000000000000000000000000000000',
  '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05',
  'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a',
  'ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
  'edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
  'eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
])

function pointY(point) {
  const y = Buffer.from(point)
  y[31] &= 0x7f
  return y
}

export function rawPublicKey(hex) {
  malformed(typeof hex === 'string' && /^[0-9a-fA-F]{64}$/.test(hex), 'Clave Ed25519 de 32 bytes')
  return Buffer.from(hex, 'hex')
}

export function verifySignature(magic, parts, key) {
  const r = pointY(parts.signature.subarray(0, 32))
  const s = Buffer.from(parts.signature.subarray(32, 64)).reverse()
  requireContract(!SMALL_ORDER_Y.has(pointY(key).toString('hex')) && !SMALL_ORDER_Y.has(r.toString('hex')) &&
    Buffer.compare(r.reverse(), ED25519_FIELD) < 0 && Buffer.compare(s, ED25519_ORDER) < 0,
  'BadSignature', 'Punto Ed25519 de orden pequeño o firma no canónica')
  const publicKey = createPublicKey({
    key: Buffer.concat([ED25519_SPKI, key]), format: 'der', type: 'spki',
  })
  requireContract(verify(null, signingMessage(magic, parts.kid, parts.payload), publicKey, parts.signature),
    'BadSignature', 'Firma Ed25519 inválida')
}

export const text = value => typeof value === 'string'
export const uint32 = value => Number.isSafeInteger(value) && value >= 0 && value <= 0xffffffff
export const uint = value => Number.isSafeInteger(value) && value >= 0
export const integer = Number.isSafeInteger
export const boolean = value => typeof value === 'boolean'
export const object = value => value !== null && typeof value === 'object' && !Array.isArray(value)
export const nullable = validator => value => value == null || validator(value)
export const oneOf = (...allowed) => value => allowed.includes(value)
export const arrayOf = validator => value => Array.isArray(value) && value.every(validator)
export const hex32 = value => text(value) && /^[0-9a-f]{64}$/.test(value)
export const byteLength = (value, min, max) => Buffer.byteLength(value) >= min && Buffer.byteLength(value) <= max

export function fields(document, shape) {
  malformed(object(document), 'Se esperaba un objeto')
  for (const [field, accepts] of Object.entries(shape)) {
    malformed(accepts(Object.hasOwn(document, field) ? document[field] : undefined), `Campo inválido: ${field}`)
  }
}

export function readClaims(parts, shape) {
  const document = parseCanonical(parts.payload)
  fields(document, { ver: uint })
  requireContract(document.ver === 1, 'UnsupportedVersion', 'Versión de formato no soportada')
  if (Object.hasOwn(document, 'crit')) {
    malformed(arrayOf(text)(document.crit), 'crit debe ser una lista de textos')
    for (const name of document.crit) {
      requireContract(name === 'crit' || name === 'ver' || name === 'kid' || Object.hasOwn(shape, name),
        'UnknownCriticalField', `Campo crítico desconocido: ${name}`)
    }
  }
  requireContract(document.kid === parts.kid, 'InvalidClaims', 'kid no coincide con el sobre')
  fields(document, shape)
  return document
}

export function open(magic, token, trust, at, shape) {
  const parts = split(magic, token)
  const entry = trust.get(parts.kid)
  requireContract(entry, 'UnknownKey', 'kid desconocido')
  requireContract(entry.status !== 'revoked', 'KeyRevoked', 'Clave revocada')
  requireContract(entry.status !== 'retiring' || at <= entry.verify_until, 'KeyRetired', 'Clave retirada')
  verifySignature(magic, parts, entry.key)
  return readClaims(parts, shape)
}

function keyDescription(value) {
  return object(value) && text(value.kid) && text(value.pk) &&
    oneOf('active', 'retiring', 'revoked')(value.status) && nullable(integer)(value.verify_until)
}

export function applyKeyset(token, rootHex, at, previous = { serial: 0, keys: new Map() }) {
  const root = rawPublicKey(rootHex)
  const rootOnly = new Map([['root', { key: root, status: 'active' }]])
  const doc = open('FKS1', token, rootOnly, at, {
    iss: text, serial: uint, iat: integer, keys: arrayOf(keyDescription),
  })
  const valid = (condition, message) => requireContract(condition, 'InvalidClaims', message)
  valid(doc.iss === 'ferimenty-cloud' && doc.kid === 'root', 'Autoridad FKS1 inválida')
  valid(doc.serial >= previous.serial, 'Retroceso del serial FKS1')
  const keys = new Map([['root', { key: root, status: 'active' }], ...previous.keys])
  const seen = new Set(['root'])
  for (const entry of doc.keys) {
    const { kid, pk, status, verify_until } = entry
    valid(validKid(kid) && !seen.has(kid), 'kid inválido o repetido')
    seen.add(kid)
    valid(keys.get(kid)?.status !== 'revoked' || status === 'revoked', 'Clave revocada no se reactiva')
    valid((status === 'retiring') === (verify_until != null), 'Estado incompatible con verify_until')
    keys.set(kid, { key: rawPublicKey(pk), status, verify_until })
  }
  return { serial: doc.serial, keys, document: doc }
}
