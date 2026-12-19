// mongosh. La conexión de administración se usa una sola vez por arranque de Compose.
const admin = db.getSiblingDB('admin');
admin.auth(process.env.MONGO_INITDB_ROOT_USERNAME, process.env.MONGO_INITDB_ROOT_PASSWORD);
let current;
try {
  current = admin.runCommand({ replSetGetConfig: 1 }).config;
} catch (error) {
  if (error.code !== 94) throw error;
}
if (!current) {
  const result = admin.runCommand({
    replSetInitiate: { _id: 'ferimenty-prod', members: [{ _id: 0, host: 'mongo:27017' }] },
  });
  assert.strictEqual(result.ok, 1);
} else {
  assert.strictEqual(current._id, 'ferimenty-prod');
  assert.strictEqual(current.members.length, 1);
  assert.strictEqual(current.members[0].host, 'mongo:27017');
}
let primary = false;
for (let attempt = 0; attempt < 60; attempt++) {
  if (admin.runCommand({ hello: 1 }).isWritablePrimary) {
    primary = true;
    break;
  }
  sleep(1000);
}
assert.strictEqual(primary, true, 'Mongo debe aceptar escrituras');
const app = db.getSiblingDB('ferimenty_cloud');
if (!app.getUser('ferimenty')) {
  app.createUser({ user: 'ferimenty', pwd: process.env.MONGO_APP_PASSWORD, roles: ['readWrite'] });
}
