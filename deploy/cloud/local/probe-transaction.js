// mongosh. Solo escribe fixtures en ferimenty_x3_probe.
const status = db.hello()
assert.eq('ferimenty-local', status.setName)
assert.eq(true, status.isWritablePrimary)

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

assert.eq(1, probeDb.reserve.findOne({ _id: committedId })?.units)
assert.eq(1, probeDb.ledger.findOne({ _id: committedId })?.units)
assert.eq(null, probeDb.reserve.findOne({ _id: abortedId }))
assert.eq(null, probeDb.ledger.findOne({ _id: abortedId }))
print('X3: commit y abort verificados en dos colecciones')
