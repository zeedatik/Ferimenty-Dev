# X3 · MongoDB local para pruebas de Cloud

`compose.local.yaml` prepara un replica set desechable de un miembro para transacciones reales. Usa datos sintéticos y el único puerto publicado es `127.0.0.1:27017`. El servicio de restauración se activa por perfil, sin puerto publicado y con almacenamiento temporal separado. La imagen oficial fijada soporta Linux amd64 y arm64. Se requiere un motor Docker local y Compose con `up --wait`. [Imagen MongoDB](https://hub.docker.com/_/mongo/tags?name=8.0.38) · [Puertos Docker](https://docs.docker.com/engine/network/port-publishing/)

## Validación sin daemon

Desde la raíz:

```sh
docker compose -f deploy/cloud/compose.local.yaml config --quiet
docker compose -f deploy/cloud/compose.local.yaml --profile restore config --quiet
node --check deploy/cloud/local/init-replica.js
node --check deploy/cloud/local/probe-transaction.js
```

## Replica set y prueba de transacciones

Ejecutar con Docker iniciado en un **contexto local Unix**. Los comandos usan Bash desde la raíz. La función del ejemplo fija un contexto local para evitar ejecutar el Compose en un host remoto.

```bash
set -euo pipefail
ferimenty_x3_context=$(docker context show)
ferimenty_x3_endpoint=$(docker context inspect "$ferimenty_x3_context" --format '{{.Endpoints.docker.Host}}')
case "$ferimenty_x3_endpoint" in
  unix://*) ;;
  *) printf 'Selecciona un contexto Docker local con socket Unix.\n' >&2; exit 1 ;;
esac
ferimenty_x3() {
  docker --context "$ferimenty_x3_context" compose -f deploy/cloud/compose.local.yaml "$@"
}
ferimenty_x3_mongo_uri='mongodb://127.0.0.1:27017/admin?directConnection=true&serverSelectionTimeoutMS=1000'

ferimenty_x3 up -d mongo
ferimenty_x3_ready=0
for ferimenty_x3_attempt in {1..30}; do
  if ferimenty_x3 exec -T mongo mongosh "$ferimenty_x3_mongo_uri" --quiet --norc \
    --eval 'quit(db.runCommand({ping: 1}).ok === 1 ? 0 : 1)' >/dev/null 2>&1; then
    ferimenty_x3_ready=1
    break
  fi
  sleep 1
done
test "$ferimenty_x3_ready" -eq 1
ferimenty_x3 exec -T mongo mongosh "$ferimenty_x3_mongo_uri" --quiet --norc \
  --file /opt/ferimenty-x3/init-replica.js
ferimenty_x3 up -d --wait --wait-timeout 60 mongo
ferimenty_x3 exec -T mongo mongosh "$ferimenty_x3_mongo_uri" --quiet --norc \
  --file /opt/ferimenty-x3/probe-transaction.js
```

La prueba comprueba que el nodo es el primario de `ferimenty-local`. Confirma una transacción de dos colecciones con `w: "majority"` y verifica que las escrituras de una segunda transacción abortada no quedan visibles. Usa únicamente `ferimenty_x3_probe`; los marcadores confirmados se reutilizan en cada corrida. El volumen se conserva al ejecutar `ferimenty_x3 down`.

Para el proceso Cloud del host, usar `mongodb://127.0.0.1:27017/ferimenty_cloud_test?replicaSet=ferimenty-local&directConnection=true`. La réplica anuncia `mongo:27017` dentro de Docker. `directConnection=true` permite que el cliente de prueba permanezca en la puerta publicada. [Conexión directa a réplica en Docker](https://www.mongodb.com/docs/mongodb-shell/connect/)

### Readiness de Cloud

La salud del contenedor verifica topología y primario. La readiness de Cloud debe verificar que el almacén de datos real cumple el contrato transaccional. Cuando el proceso axum use el adaptador Mongo, comprobar `GET /readyz` con el servicio enlazado a loopback. Aquí `$FERIMENTY_X3_CLOUD_URL` es su URL local.

```sh
curl -i "$FERIMENTY_X3_CLOUD_URL/readyz"
```

Esperar 200 con una réplica disponible y transacciones operativas. Con una base standalone o inaccesible, esperar 503. Para el caso standalone, conectar el servicio de prueba a una instancia aislada de control con gestión local, como el contenedor `mongo-restore` dentro de su propio espacio de red. No publicar ese puerto ni cambiar la conexión del proceso de producción. En modo restauración las mutaciones de tickets y leases quedan bloqueadas hasta reconciliar. [Contrato C1, H-04 y H-11](../../docs/contratos/CLOUD-C1.md#6-resolución-de-hallazgos)

## Copia y restauración de un fixture

Después de la prueba de transacciones, usar la misma función de arriba. La copia toma solo `ferimenty_x3_probe`, que se deja en reposo durante el dump. Conserva el archivo en el directorio temporal que imprime el comando. La restauración usa otro contenedor sin ruta hacia la base fuente y carga los datos en `ferimenty_x3_restored`. La instancia de destino debe estar vacía. [Copia de una base](https://www.mongodb.com/docs/manual/tutorial/backup-and-restore-tools/) · [Restaurar a otro namespace](https://www.mongodb.com/docs/database-tools/mongorestore/mongorestore-examples/)

```bash
umask 077
ferimenty_x3_snapshot=$(mktemp -d "${TMPDIR:-/tmp}/ferimenty-x3.XXXXXXXX")
ferimenty_x3_archive="$ferimenty_x3_snapshot/probe.archive.gz"
ferimenty_x3 exec -T mongo mongodump --quiet --host 127.0.0.1 --port 27017 \
  --db ferimenty_x3_probe --archive --gzip > "$ferimenty_x3_archive"
test -s "$ferimenty_x3_archive"
shasum -a 256 "$ferimenty_x3_archive" > "$ferimenty_x3_snapshot/probe.sha256"
shasum -a 256 -c "$ferimenty_x3_snapshot/probe.sha256"
printf 'Archivo de prueba: %s\n' "$ferimenty_x3_archive"

ferimenty_x3 --profile restore up -d --wait --wait-timeout 60 mongo-restore
ferimenty_x3 --profile restore exec -T mongo-restore mongosh "$ferimenty_x3_mongo_uri" --quiet --norc \
  --eval 'assert.strictEqual(db.getSiblingDB("ferimenty_x3_restored").getCollectionNames().length, 0)'
ferimenty_x3 --profile restore exec -T mongo-restore mongorestore --quiet --stopOnError \
  --host 127.0.0.1 --port 27017 --archive --gzip \
  --nsInclude 'ferimenty_x3_probe.*' --nsFrom 'ferimenty_x3_probe.*' --nsTo 'ferimenty_x3_restored.*' \
  < "$ferimenty_x3_archive"
ferimenty_x3 --profile restore exec -T mongo-restore mongosh "$ferimenty_x3_mongo_uri" --quiet --norc \
  --eval 'const restored = db.getSiblingDB("ferimenty_x3_restored"); for (const name of ["reserve", "ledger"]) { const collection = restored.getCollection(name); assert.strictEqual(collection.countDocuments(), 1); assert.strictEqual(collection.findOne({_id: "x3-commit"}).units, 1) } print("X3: fixture restaurado")'

ferimenty_x3 --profile restore stop mongo-restore
```

El ensayo termina cuando el archivo pasa la suma y ambos documentos confirmados aparecen en el destino. El contenedor de restauración usa `tmpfs`, por lo que se vacía al detenerse. Si un error interrumpió el intento, detener ese contenedor antes de repetir. La base fuente y su volumen quedan disponibles. Para eliminar solo los datos sintéticos de este proyecto, ejecutar `ferimenty_x3 --profile restore down --volumes` cuando la prueba haya terminado.

## Recuperación de Cloud según C1

El ejercicio anterior mide si una copia sintética es restaurable. Para completar la aceptación de Cloud, C1 requiere el siguiente recorrido con servicio real en un entorno de prueba aislado. [C1 H-11](../../docs/contratos/CLOUD-C1.md#h-11--mongo-backup-y-restauración-crítico-para-x3) · [Casos CT-RS](../../docs/contratos/CLOUD-PRUEBAS-ACEPTACION.md#restauración-h-11)

1. Tomar una copia consistente y registrar su corte UTC y la secuencia del journal. Las copias operativas quedan cifradas fuera del host. Para un dump completo de un replica set que recibe escrituras, elegir y probar una estrategia consistente como `mongodump --oplog` y `mongorestore --oplogReplay`. El dump filtrado del fixture sigue su propio procedimiento. [Copia con oplog](https://www.mongodb.com/docs/manual/tutorial/backup-and-restore-tools/)
2. Mantener fuera del host el journal de solo anexado que C1 define para revocaciones, lápidas de aceptación, reembolsos exitosos y webhooks aplicados. Preparar accesos separados para escritura del journal, lectura de restauración y mantenimiento de copias.
3. Restaurar la copia en aislamiento y reaplicar registros posteriores al corte de forma idempotente. Iniciar Cloud en `modo_restauracion`. Ejercitar CT-RS-1 con una lápida y una revocación posteriores al backup. Ejercitar CT-RS-2, verificando rechazo de tickets y leases durante el modo de restauración.
4. Reconciliar pagos, eventos y ledger. Publicar `rev_epoch = max + 1` y abrir el servicio después de validar el estado restaurado. Registrar versiones, corte de copia, última secuencia recuperada, inicio, fin y mediciones de pérdida y recuperación. RPO 24 h y RTO 2 h figuran en C1 como objetivos. La réplica de un miembro comparte un único dominio de falla.

### Estado de verificación

El 2026-11-21, en macOS arm64 con Docker Engine 29.9.2, Compose v5.6.1 y Node v26.13.0, se validó el Compose de ambos perfiles y la sintaxis de los scripts. La corrida fresca del proyecto `ferimenty-x3-mongo-fresh` usó MongoDB 8.0.38 arm64, mongosh 2.14.3 y Database Tools 100.20.1. Digest de la imagen de esa corrida: `sha256:52afee5c058069f3b4c1517eaf65a8326d9f58ce4ef4fd076043b8eab6905112`.

- La inicialización dejó `ferimenty-local` con un miembro primario y al repetirla verificó la configuración existente.
- La prueba imprimió `X3: commit y abort verificados en dos colecciones`.
- El archivo gzip de esa corrida tuvo 416 bytes y SHA-256 `2a12d95dd08574a627bdf9646666c29314bdf8f9c06a48a7f327c7cf2aa43f76`. Pasó su comprobación y se restauraron los dos documentos esperados. El contenedor de control confirmó que operaba como standalone.
- Se eliminaron los contenedores, redes y volúmenes de los proyectos sintéticos usados para el ensayo. Quedan por verificar `/readyz` con el adaptador Mongo, CT-RS-1/2 con servicio y journal externo, y las mediciones de RPO/RTO en ese entorno.

## Servidor Cloud de desarrollo y E2E de cobro con Stripe (modo test)

### Cuentas, cuotas y referidos en local

Cloud local procesa el registro, las aceptaciones, el acceso con código de correo, la sesión, su revocación y la recuperación. La prueba usa el correo de desarrollo `FERIMENTY_CLOUD_DEV_MAIL_FILE`. La web solicita estos servicios vía HTTP. Cloud también implementa la vinculación por navegador y código de dispositivo. El bundle local de generación aún carece de la integración cliente con esos servicios.

La biblioteca de cuota calcula cuatro videos cada día UTC y hasta seis regeneraciones por video y veinte por día sin Premium, con esfuerzo Bajo o Medio. Integrar estas reglas con generación requiere las rutas de tickets y su conexión con el pipeline. En el bundle autónomo se aplican límites técnicos de 30 a 600 segundos y 3 a 60 escenas. `GET /v1/web/referidos` devolvió 404 en Cloud local. Los videos extra, pases y cupones de referidos siguen como reglas de producto. [Plan de suscripción y referidos](../../docs/18-plan-suscripcion-referidos-y-proteccion.md).

`ferimenty-cloud` compone el servicio con Mongo y, si hay configuración, Stripe. **Es solo de desarrollo**: sin la custodia de la raíz (P-8) exige `FERIMENTY_CLOUD_DEV=1`, deriva sus llaves de `FERIMENTY_CLOUD_MASTER_SECRET` (hex, 32 bytes o más), solo atiende en loopback, escribe el correo en un archivo y acepta cualquier token de CAPTCHA. Rechaza llaves de Stripe que no sean de prueba.

```sh
export FERIMENTY_CLOUD_DEV=1
export FERIMENTY_CLOUD_MASTER_SECRET=$(openssl rand -hex 32)
export FERIMENTY_CLOUD_BIND=127.0.0.1:8790            # opcional
export FERIMENTY_MONGO_DB=ferimenty_cloud_dev         # opcional
export FERIMENTY_CLOUD_DEV_MAIL_FILE=/tmp/ferimenty-mail.jsonl   # opcional
# Stripe (todo o nada): llave de prueba, secreto del webhook y los dos precios
export STRIPE_SECRET_KEY=sk_test_...
export STRIPE_WEBHOOK_SECRET=whsec_...                # lo imprime `stripe listen --print-secret`
export STRIPE_PRICE_MENSUAL_USD=price_...
export STRIPE_PRICE_ANUAL_USD=price_...
cargo run --locked -p ferimenty-cloud
curl -i http://127.0.0.1:8790/readyz                  # 200 con la réplica disponible, 503 si no
```

Las llaves se leen solo del entorno y no se escriben en logs. Para reenviar webhooks reales: `stripe listen --forward-to http://127.0.0.1:8790/v1/webhooks/stripe`.

### Pruebas

- Sin red ni Docker: `cargo test --locked -p ferimenty-cloud-core -p ferimenty-cloud-testkit -p ferimenty-cloud-adapter-http -p ferimenty-cloud-adapter-stripe -p ferimenty-cloud`.
- Con el Mongo de esta guía: `cargo test --locked -p ferimenty-cloud-adapter-mongo -- --ignored`. Usa bases aisladas que elimina al terminar.
- E2E con Stripe: guardar `STRIPE_SECRET_KEY`, `STRIPE_PRICE_MENSUAL_USD` y `STRIPE_PRICE_ANUAL_USD` en `.env.stripe.local` (ignorado por git), hacer `stripe login` y ejecutar `FERIMENTY_IT_STRIPE=1 node scripts/e2e-cloud-stripe.mjs`. La página alojada de Checkout necesita navegador: el script verifica en Stripe la sesión que crea Cloud y simula el pago con la misma suscripción por API (`pm_card_visa`); con `E2E_MANUAL_PAY=1` espera a que se pague a mano con `4242 4242 4242 4242`.
