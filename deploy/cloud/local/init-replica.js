// mongosh. Ejecutar desde el contenedor mongo con directConnection=true.
const admin = db.getSiblingDB('admin')
const replica = { _id: 'ferimenty-local', members: [{ _id: 0, host: 'mongo:27017' }] }

let current
try {
  current = admin.runCommand({ replSetGetConfig: 1 }).config
} catch (error) {
  // NotYetInitialized. Otros errores se propagan para no sobrescribir una réplica existente.
  if (error.code !== 94) throw error
}
if (current === undefined) {
  assert.commandWorked(admin.runCommand({ replSetInitiate: replica }))
  print('ferimenty-local: inicialización solicitada')
} else {
  assert.eq(replica._id, current._id)
  assert.eq(1, current.members.length)
  assert.eq(replica.members[0].host, current.members[0].host)
  print('ferimenty-local: configuración existente verificada')
}
