import { HOURS } from './documents.mjs'

export class TicketRecord {
  #state = 'issued'
  #operation
  #closeBy
  #refunded = false

  constructor(ticket) {
    this.ticket = ticket
  }

  #refund() {
    const { fuente, periodo, cantidad } = this.ticket.reserva
    if (this.#refunded || fuente === 'libre' || cantidad === 0) return null
    this.#refunded = true
    return { fuente, periodo, cantidad }
  }

  #tick(now) {
    if (this.#state === 'issued' && now > this.ticket.activar_hasta) {
      this.#state = 'expired'
      return this.#refund()
    }
    if (this.#state === 'consumed' && now > this.#closeBy) this.#state = 'expired'
    return null
  }

  apply({ op, op_id, did, now, verified }) {
    if (op === 'tick') return { outcome: 'ok', refund: this.#tick(now) }
    if (!['activate', 'complete', 'void'].includes(op)) throw new Error(`Operación de ticket desconocida: ${op}`)
    const finish = outcome => ({ outcome, refund: null })
    if (did !== this.ticket.did) return finish('WrongDevice')
    const refund = this.#tick(now)
    if (this.#state === 'expired') return { outcome: 'Expired', refund }

    if (op === 'activate') {
      if (this.#state === 'issued') {
        this.#state = 'consumed'
        this.#operation = op_id
        this.#closeBy = now + 12 * HOURS
        return finish('ok')
      }
      return finish(this.#state === 'consumed' && this.#operation === op_id ? 'replayed' : 'AlreadyConsumed')
    }
    if (op === 'complete') {
      if (this.#state === 'consumed') {
        this.#state = 'completed'
        this.#operation = op_id
        return finish('ok')
      }
      if (this.#state === 'completed') return finish(this.#operation === op_id ? 'replayed' : 'AlreadyClosed')
      return finish(this.#state === 'issued' ? 'NotActivated' : 'Terminal')
    }

    if (this.#state === 'voided') return finish('replayed')
    if (this.#state === 'issued') return finish('NotActivated')
    if (this.#state === 'completed') return finish('Terminal')
    if (!verified) return finish('NotVerifiable')
    this.#state = 'voided'
    return { outcome: 'ok', refund: this.#refund() }
  }
}
