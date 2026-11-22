// mongosh. Solo escribe fixtures en ferimenty_x3_probe.
const status = db.hello()
assert.strictEqual(status.setName, 'ferimenty-local')
assert.strictEqual(status.isWritablePrimary, true)

const database = 'ferimenty_x3_probe'
const probeDb = db.getSiblingDB(database)
const session = db.getMongo().startSession()
const scopedDb = session.getDatabase(database)
const committedId = 'x3-commit'
const abortedId = new ObjectId()

try {
  session.startTransaction({ writeConcern: { w: 'majority', j: true } })
  scopedDb.reserve.replaceOne({ _id: committedId }, { _id: committedId, units: 1 }, { upsert: true })
  scopedDb.ledger.replaceOne({ _id: committedId }, { _id: committedId, units: 1 }, { upsert: true })
  session.commitTransaction()

  session.startTransaction()
  scopedDb.reserve.insertOne({ _id: abortedId, units: 1 })
  scopedDb.ledger.insertOne({ _id: abortedId, units: 1 })
  session.abortTransaction()
} finally {
  session.endSession()
}

assert.strictEqual(probeDb.reserve.findOne({ _id: committedId })?.units, 1)
assert.strictEqual(probeDb.ledger.findOne({ _id: committedId })?.units, 1)
assert.strictEqual(probeDb.reserve.findOne({ _id: abortedId }), null)
assert.strictEqual(probeDb.ledger.findOne({ _id: abortedId }), null)
print('X3: commit y abort verificados en dos colecciones')
