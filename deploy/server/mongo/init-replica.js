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
  assert.strictEqual(admin.runCommand({ replSetInitiate: replica }).ok, 1)
  print('ferimenty-local: inicialización solicitada')
} else {
  assert.strictEqual(current._id, replica._id)
  assert.strictEqual(current.members.length, 1)
  assert.strictEqual(current.members[0].host, replica.members[0].host)
  print('ferimenty-local: configuración existente verificada')
}
