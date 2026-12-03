import {
  arrayOf, boolean, byteLength, ContractError, fields, hex32, integer, nullable, object, oneOf,
  open, rawPublicKey, readClaims, requireContract, sha256, split, text, uint, uint32, verifySignature,
} from './wire.mjs'

export const DAY = 86_400
export const HOURS = 3_600
export const creditCost = Object.freeze({ low: 2, medium: 3, high: 4 })
const subject = oneOf('instalacion', 'cuenta')
const effort = oneOf('low', 'medium', 'high')
const mode = oneOf('local', 'mcp', 'web')
const kind = oneOf('video', 'regen')
const valid = (condition, message) => requireContract(condition, 'InvalidClaims', message)

function version(value) {
  const parts = value?.split('.')
  if (parts?.length !== 3 || !parts.every(part => /^\+?\d+$/.test(part) && uint32(Number(part)))) return null
  return parts.map(Number)
}

function checkIssuer(document) {
  valid(document.iss === 'ferimenty-cloud', 'Emisor incorrecto')
}

const leaseFields = {
  fuente: oneOf('suscripcion', 'pase', 'referido'), fuente_hasta: integer,
  gracia_dias: uint32, generacion_offline: boolean, adaptable: boolean, bundle_max: uint32,
  llave_sellada_sha256: text, cnf_cifrado: text,
}

export function verifyLicense(token, trust, at) {
  const doc = open('FRL1', token, trust, at, {
    iss: text, sub: text, sub_tipo: subject, jti: text, cnf: text, plan: oneOf('gratis', 'premium'),
    esfuerzo_max: effort, premium_hasta: nullable(integer), tope_dia: nullable(uint32),
    regen_por_video: nullable(uint32), zona: text, iat: integer, exp: integer, bundle_min: uint32,
    rev_epoch: uint, min_version: text, lease: nullable(object),
  })
  if (doc.lease != null) fields(doc.lease, leaseFields)
  checkIssuer(doc)
  valid(byteLength(doc.sub, 1, 128) && byteLength(doc.jti, 1, 128), 'sub/jti inválidos')
  valid(hex32(doc.cnf) && byteLength(doc.zona, 1, 64) && version(doc.min_version), 'cnf, zona o versión inválida')
  valid(doc.exp > doc.iat, 'Vigencia inválida')
  if (doc.plan === 'gratis') {
    valid(doc.premium_hasta == null && doc.lease == null && doc.esfuerzo_max === 'medium' &&
      (doc.tope_dia === 4 || (doc.sub_tipo === 'instalacion' && doc.tope_dia === 1)) && doc.regen_por_video === 6 && doc.exp <= doc.iat + 48 * HOURS, 'Licencia gratis inválida')
  } else {
    valid(doc.sub_tipo === 'cuenta' && doc.premium_hasta != null && doc.premium_hasta > doc.iat &&
      doc.tope_dia == null && doc.regen_por_video == null && doc.lease != null, 'Licencia premium inválida')
    const lease = doc.lease
    const subscription = lease.fuente === 'suscripcion'
    valid(lease.gracia_dias <= 3 && (subscription || (lease.gracia_dias === 0 && !lease.generacion_offline)) &&
      hex32(lease.llave_sellada_sha256) && hex32(lease.cnf_cifrado) && doc.bundle_min <= lease.bundle_max,
    'Alcance del lease inválido')
    const limits = [lease.fuente_hasta + lease.gracia_dias * DAY, doc.iat + 35 * DAY]
    if (lease.adaptable) limits.push(doc.iat + 7 * DAY)
    if (!subscription) limits.push(doc.iat + 48 * HOURS)
    valid(doc.exp <= Math.min(...limits) && lease.fuente_hasta <= doc.premium_hasta, 'Vigencia del lease inválida')
  }
  return doc
}

export function verifyTicket(token, trust, at) {
  const doc = open('FTK1', token, trust, at, {
    iss: text, tid: text, sub: text, sub_tipo: subject, did: text, tipo: kind, esfuerzo: effort, modo: mode,
    proyecto_ref: text, parent_tid: nullable(text), nonce: text, idx_ledger: uint,
    emitido: integer, activar_hasta: integer, min_version: text, rev_epoch: uint, reserva: object,
  })
  const reserve = doc.reserva
  fields(reserve, {
    fuente: oneOf('libre', 'dia', 'extra', 'regen', 'credito'), periodo: text, cantidad: uint32, grant_id: nullable(text),
  })
  checkIssuer(doc)
  valid(byteLength(doc.tid, 1, 128) && byteLength(doc.sub, 1, 128) && hex32(doc.did) &&
    hex32(doc.proyecto_ref) && /^[0-9a-f]{32,128}$/.test(doc.nonce) && version(doc.min_version), 'Identidad o versión inválida')
  valid(doc.tipo === 'video' ? doc.parent_tid == null : doc.parent_tid && doc.parent_tid !== doc.tid,
    'Ticket padre inválido')
  valid(doc.activar_hasta > doc.emitido && doc.activar_hasta - doc.emitido <= 6 * HOURS, 'Plazo de activación inválido')
  const day = new Date(reserve.periodo + 'T00:00:00Z')
  valid(/^\d{4}-\d{2}-\d{2}$/.test(reserve.periodo) && !Number.isNaN(day.getTime()) &&
    day.toISOString().slice(0, 10) === reserve.periodo, 'Periodo de reserva inválido')
  const grant = reserve.grant_id != null
  const checks = {
    libre: reserve.cantidad === 0 && !grant,
    dia: doc.tipo === 'video' && reserve.cantidad === 1 && !grant,
    extra: doc.tipo === 'video' && reserve.cantidad === 1 && grant && doc.esfuerzo !== 'high',
    regen: doc.tipo === 'regen' && reserve.cantidad === 1 && !grant,
    credito: doc.modo === 'web' && reserve.cantidad === creditCost[doc.esfuerzo] && !grant,
  }
  valid(checks[reserve.fuente], 'Reserva incoherente')
  return doc
}

export function verifyActivation(token, trust, at) {
  const doc = open('FTA1', token, trust, at, {
    iss: text, tid: text, did: text, op_id: text, activado_en: integer, cerrar_hasta: integer,
  })
  checkIssuer(doc)
  valid(doc.tid.length && doc.op_id.length && hex32(doc.did), 'Recibo sin identidad válida')
  valid(doc.cerrar_hasta > doc.activado_en && doc.cerrar_hasta - doc.activado_en <= 12 * HOURS,
    'Plazo de cierre inválido')
  return doc
}

export function verifyRevocation(token, trust, at) {
  const doc = open('FRV1', token, trust, at, {
    iss: text, rev_epoch: uint, iat: integer, jtis: arrayOf(text), dids: arrayOf(text),
    kids: arrayOf(text), blocked_builds: arrayOf(text), min_version: text,
  })
  checkIssuer(doc)
  const sortedUnique = items => items.every((entry, index) =>
    index === 0 || Buffer.compare(Buffer.from(items[index - 1]), Buffer.from(entry)) < 0)
  valid(version(doc.min_version) && doc.dids.every(hex32) &&
    [doc.jtis, doc.dids, doc.kids, doc.blocked_builds].every(sortedUnique), 'Lista de revocación inválida')
  return doc
}

export function verifyPossession(token, publicKeyHex, request, now) {
  const parts = split('FPP1', token)
  const key = rawPublicKey(publicKeyHex)
  const did = sha256(key)
  valid(parts.kid === 'dev-' + did.slice(0, 16), 'kid no corresponde al dispositivo')
  verifySignature('FPP1', parts, key)
  const doc = readClaims(parts, {
    did: text, method: text, dest: text, body_sha256: text, op_id: text, iat: integer, exp: integer,
  })
  valid(doc.did === did && doc.method === request.method && doc.dest === request.dest &&
    doc.op_id === request.op_id && doc.body_sha256 === sha256(request.body), 'Prueba ajena a la petición')
  valid(doc.exp > doc.iat && doc.exp - doc.iat <= 240 && now >= doc.iat - 120 && now <= doc.exp,
    'Prueba de posesión fuera de vigencia')
  return doc
}

const state = value => ({ state: value })
const verificationStates = {
  UnknownKey: 'UnknownKey', KeyRetired: 'UnknownKey', KeyRevoked: 'Revoked',
  UnsupportedVersion: 'VersionTooOld', UnknownCriticalField: 'VersionTooOld',
}

export function evaluateLicense(token, trust, env) {
  let doc
  try {
    doc = verifyLicense(token, trust, env.server_time_hint ?? env.now)
  } catch (error) {
    if (!(error instanceof ContractError)) throw error
    return state(verificationStates[error.code] ?? 'BadSignature')
  }
  const list = env.revocations
  if (list && (list.jtis.includes(doc.jti) || list.dids.includes(doc.cnf) || list.kids.includes(doc.kid))) {
    return state('Revoked')
  }
  const reference = env.server_time_hint ?? Math.max(env.now, env.last_seen_time ?? env.now)
  if (env.last_seen_time - env.now > 300 || env.server_time_hint - env.now > 300 || doc.iat - reference > 300) {
    return state('ClockTampered')
  }
  const app = version(env.app_version)
  const tooOld = minimum => {
    if (!app) return false
    const target = version(minimum)
    const different = app.findIndex((component, index) => component !== target[index])
    return different !== -1 && app[different] < target[different]
  }
  if (tooOld(doc.min_version) || (list && (tooOld(list.min_version) || list.blocked_builds.includes(env.build_id)))) {
    return state('VersionTooOld')
  }
  if (doc.rev_epoch > 0 && (!list || list.rev_epoch < doc.rev_epoch)) return state('RevocationListStale')
  if (doc.plan === 'gratis') {
    if (reference < doc.exp) return state('Valid')
    if (reference < Math.max(doc.exp, doc.iat + 72 * HOURS)) return state('InGrace')
    return state('Expired')
  }
  if (reference >= doc.exp) return state('Expired')
  if (reference >= doc.premium_hasta) return state('InGrace')
  const end = Math.min(doc.premium_hasta, doc.exp)
  if (reference >= end - 4 * DAY) return { state: 'ExpiringSoon', days_left: Math.ceil((end - reference) / DAY) }
  return state('Valid')
}
