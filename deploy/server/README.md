# Ferimenty Cloud de desarrollo en un servidor propio

El paquete de producción usa otro perfil, puerto y almacenamiento. [Despliegue de producción](prod/README.md).

Este paquete publica el **sitio** (`web/`) y el **backend Cloud** (`crates/ferimenty-cloud` + MongoDB) en un servidor Linux con Docker,
con una sola cosa expuesta a internet: el frontend.

```
Internet -> Cloudflare -> Tunnel (cloudflared del host) -> 127.0.0.1:8080
   frontend (nginx)  --- red interna, sin salida --->  puente -> backend (Cloud, TLS) -> mongo
```

- **Solo el frontend publica un puerto**, y solo en `127.0.0.1:8080`. Es lo que recoge el túnel. Ningún otro puerto se publica.
- **backend y mongo viven en una red `internal: true`**: no tienen salida a internet y nadie de fuera llega a ellos. El frontend es el
  único que les habla, y solo reenvía la ruta `/v1/` (la API que usan el sitio y la app).
- **El backend solo atiende en loopback y exige TLS** (así está hecho el servidor). Por eso el contenedor `puente` comparte su espacio de red
  y reenvía, sin descifrar, el 8443 de la red interna a su loopback. nginx habla con él por TLS verificado con una autoridad interna que crea
  `bootstrap.sh` (certificado para el nombre `backend`).
- No se publican `/readyz` ni `/v1/webhooks/` (no hay pasarelas de pago configuradas).
- Límites de tasa por IP real del visitante (`CF-Connecting-IP`): general para la API y estricto para registro, acceso y recuperación.
- Contenedores con sistema de archivos de solo lectura, sin capacidades, sin privilegios nuevos y con límites de memoria y CPU.

## Lo que este despliegue NO es (léelo)

Este Compose **usa el perfil de desarrollo** (`FERIMENTY_CLOUD_DEV=1`, la custodia de la raíz P-8 sigue pendiente):

1. **No envía correos.** Los correos (códigos de verificación y recuperación) se escriben en un archivo dentro del contenedor:
   `docker compose exec backend cat /var/lib/ferimenty/correo.jsonl`. Un registro real necesita un proveedor de correo (pendiente).
2. **El CAPTCHA acepta cualquier token.** Con registro público abierto, cualquiera puede crear cuentas. Los límites de nginx y las
   reglas de Cloudflare mitigan, no resuelven.
3. **Las llaves se derivan de un secreto** (`FERIMENTY_CLOUD_MASTER_SECRET`), no de una raíz offline. Si se pierde `.env`, se pierden las
   llaves de licencia; si se filtra, quien lo tenga puede firmar licencias.
4. **Pagos desactivados.** Solo acepta llaves de prueba de Stripe, y aquí no se configura ninguna.
5. **MongoDB sin autenticación ni copias.** Es seguro respecto a la red (nadie llega a él), pero sin respaldos. Mira «Copias» abajo.
6. La app de macOS solo aplica la cuota de videos con una raíz de confianza embebida (`BUILT_IN_ROOT_KEY`), que aún no existe.
   Este backend no cambia eso por sí solo.

## Variables que usan los scripts (en tu Mac)

El repositorio es público: aquí no hay IP, usuario ni ruta de llave. Se pasan por entorno.

```sh
export FERIMENTY_SERVER=usuario@host-o-ip-del-servidor
export FERIMENTY_SSH_KEY=/ruta/a/tu/llave
export FERIMENTY_DOMAIN=ferimenty.com            # opcional; es el valor por omisión
export FERIMENTY_REMOTE_DIR=ferimenty            # opcional; carpeta en el servidor (~/ferimenty)
```

La llave lleva frase de paso: **tú** la cargas (`ssh-add --apple-use-keychain /ruta/a/tu/llave`). Los scripts se niegan a seguir si no está cargada.

## Orden de trabajo

### 1. Antes de desplegar (tú)
- Carga la llave SSH.
- Comprueba que **el puerto 8080 del servidor esté libre** (`ss -ltn | grep 8080`). Si el proyecto anterior (Mesa de Ayuda, k3s) sigue
  ahí, desmóntalo antes: `up.sh` se niega a continuar si el 8080 está ocupado por otra cosa.

### 2. Dominio y túnel (tú, una vez; no se puede automatizar sin tus credenciales)
1. **Cloudflare:** agrega el dominio (plan gratuito). Cloudflare te da dos *nameservers*.
2. **Porkbun:** en el dominio, cambia los *nameservers* por esos dos. Espera a que Cloudflare lo marque como activo.
3. **Cloudflare Zero Trust → Networks → Tunnels → (tu túnel) → Published application:**
   `ferimenty.com` (y `www.ferimenty.com` si lo quieres) → `HTTP` → `localhost:8080`.
4. **Cloudflare → SSL/TLS:** modo *Full* y *Always Use HTTPS* activado. Es recomendable una regla de tasa sobre `/v1/web/*` (el plan
   gratuito permite una; si ya está ocupada por otro proyecto, edítala).
No levantes otro `cloudflared` ni toques el túnel existente.

### 3. Despliegue (desde la carpeta `deploy/server` de tu Mac)
```sh
./sync.sh    # genera el sitio, lo copia junto con el código de Cloud y crea .env y los certificados internos
./build.sh   # CARGA PESADA: compila Cloud dentro de Docker en el servidor (varios minutos de CPU). Hazlo con permiso del dueño.
./up.sh      # levanta todo
./check.sh   # verifica rutas, cabeceras y, sobre todo, el aislamiento
```
`check.sh` comprueba, entre otras cosas, que el 8080 no responde desde otra máquina de la LAN, que mongo y el backend **no tienen salida a
internet** y que el backend no publica ningún puerto.

### 4. Verificar desde fuera
```sh
curl -sI https://ferimenty.com/ | head -8
curl -s https://ferimenty.com/v1/legal/documentos/vigentes | head -c 200
```

## Operación

```sh
ssh ... "cd ~/ferimenty && docker compose ps"
ssh ... "cd ~/ferimenty && docker compose logs --tail=100 backend"
ssh ... "cd ~/ferimenty && docker compose exec backend cat /var/lib/ferimenty/correo.jsonl"   # correos de desarrollo
```
- **Actualizar el sitio** (solo páginas): `./sync.sh && ./up.sh`. No hace falta recompilar.
- **Actualizar Cloud:** `./sync.sh && ./build.sh && ./up.sh`.
- **Detener sin borrar datos:** `docker compose down` (nunca `-v`: borraría la base de datos).

### Copias
No hay copias automáticas. Para una copia manual de la base:
```sh
ssh ... "cd ~/ferimenty && mkdir -p ~/respaldos && docker compose exec -T mongo mongodump --quiet --db ferimenty_cloud --archive --gzip > ~/respaldos/cloud-\$(date +%F).archive.gz"
```
Guarda `.env` y `certs/` fuera del servidor (gestor de contraseñas): sin ellos no se pueden verificar las licencias emitidas.

## Cómo encaja con la app

La app de macOS usa `https://ferimenty.com` por omisión (`[cloud] origin`). El servidor se configura con `FERIMENTY_API_HOST` igual al host de ese
origen (ya lo hace `compose.yaml` con el dominio). La app y el sitio llaman a las mismas rutas `/v1/...` por el mismo nombre.
