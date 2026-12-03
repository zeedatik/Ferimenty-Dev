import { creditCost, DAY } from './documents.mjs'

const deny = (reason, retryAt) => retryAt === undefined
  ? { decision: 'deny', reason }
  : { decision: 'deny', reason, retry_at: retryAt }

export class QuotaLedger {
  #tickets = new Map()
  #requests = new Map()
  #grants = new Map()
  #refunds = new Set()

  addGrant(grant) {
    if (this.#grants.has(grant.grant_id)) throw new Error('DuplicateGrant')
    this.#grants.set(grant.grant_id, grant)
  }

  refund(tid) {
    if (!this.#tickets.has(tid)) throw new Error('UnknownTicket')
    if (this.#refunds.has(tid)) throw new Error('AlreadyRefunded')
    this.#refunds.add(tid)
  }

  record(request, reserve) {
    if (this.#requests.has(request.request_id)) throw new Error('DuplicateRequest')
    if (this.#tickets.has(request.tid)) throw new Error('DuplicateTid')
    this.#requests.set(request.request_id, reserve)
    this.#tickets.set(request.tid, { request, reserve })
  }

  decide(rights, request, now, subject = 'cuenta') {
    const previous = this.#requests.get(request.request_id)
    if (previous) return { decision: 'allow', reserve: previous, replayed: true }
    if ((request.kind === 'regen') !== (request.parent_tid != null)) return deny('bad_request')
    const premium = rights.sources.filter(source => source.desde <= now && now < source.hasta)
    if (request.effort === 'high' && premium.length === 0) return deny('effort_not_allowed')

    const day = Math.floor(now / DAY)
    const reset = (day + 1) * DAY
    const allow = (source, units, grant_id = null) =>
      ({ decision: 'allow', reserve: { source, day, units, grant_id }, replayed: false })
    if (premium.length && request.mode !== 'web') return allow('libre', 0)

    const live = [...this.#tickets.values()].filter(({ request }) => !this.#refunds.has(request.tid))
    if (premium.length) {
      const units = creditCost[request.effort]
      const credits = (start, end) => live.reduce((used, { reserve }) =>
        reserve.source === 'credito' && start <= reserve.day && reserve.day <= end ? used + reserve.units : used, 0)
      if (premium.every(source => source.kind !== 'suscripcion')) {
        if (credits(day, day) + units > 6) return deny('web_credits_exhausted', reset)
      } else {
        const period = rights.web_period
        if (!period || day < period.start_day || day > period.end_day) return deny('missing_web_period')
        if (credits(period.start_day, period.end_day) + units > 80) {
          return deny('web_credits_exhausted', (period.end_day + 1) * DAY)
        }
      }
      return allow('credito', units)
    }

    if (request.kind === 'regen') {
      const parent = this.#tickets.get(request.parent_tid)
      if (parent?.request.kind !== 'video' || this.#refunds.has(request.parent_tid)) return deny('unknown_parent')
      const regenerations = live.filter(({ request }) => request.kind === 'regen')
      if (regenerations.filter(entry => entry.request.parent_tid === request.parent_tid).length >= 6) {
        return deny('regen_per_video_limit')
      }
      if (regenerations.filter(({ reserve }) => reserve.day === day).length >= 20) {
        return deny('regen_per_day_limit', reset)
      }
      return allow('regen', 1)
    }
    if (live.filter(({ request, reserve }) =>
      request.kind === 'video' && reserve.source === 'dia' && reserve.day === day).length < (subject === 'instalacion' ? 1 : 4)) {
      return allow('dia', 1)
    }

    const grants = [...this.#grants.values()].filter(grant =>
      grant.granted_at <= now && now < grant.expires_at &&
      live.filter(({ reserve }) => reserve.source === 'extra' && reserve.grant_id === grant.grant_id).length < grant.units)
    grants.sort((first, second) => first.expires_at - second.expires_at ||
      Buffer.compare(Buffer.from(first.grant_id), Buffer.from(second.grant_id)))
    if (grants.length) return allow('extra', 1, grants[0].grant_id)
    return deny('daily_video_limit', reset)
  }
}
