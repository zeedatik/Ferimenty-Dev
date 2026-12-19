# Ferimenty Cloud para producción

La entrega `releases/Web/ferimenty-cloud-prod.tar.gz` incluye el sitio público, Docker Compose y el código para construir la imagen de Cloud en Linux. Usa un proyecto Compose propio (`ferimenty-prod`) y datos persistentes propios. El túnel entrega las solicitudes a nginx por `127.0.0.1:8081`. nginx verifica el certificado interno del backend. MongoDB usa una réplica autenticada de un miembro para las transacciones, con un usuario limitado a la base de Ferimenty. Backend y Mongo solo se conectan a redes internas. Squid permite al backend abrir conexiones HTTPS a los nombres exactos `api.resend.com` y `challenges.cloudflare.com`. Mongo queda fuera de la red del proxy.

## Preparar las claves

En una máquina de confianza, compila `cargo build --locked -p ferimenty-cloud --bin ferimenty-cloud-keyset`. Usa el binario compilado para generar las claves y firmar el conjunto de servicio. Conserva la privada raíz fuera de línea y guarda una copia protegida.

```sh
umask 077
ferimenty-cloud-keyset generate raiz.priv > raiz.pub
ferimenty-cloud-keyset generate servicio.priv > servicio.pub
ferimenty-cloud-keyset sign raiz.priv "$(cat servicio.pub)" svc-prod-1 1 > service.fks1
```

Usa la misma raíz ya distribuida si existe. El número de serie aumenta con cada rotación. Transfiere al servidor solamente `service.fks1`, la clave **pública** raíz y la privada del servicio. Los clientes de escritorio deben confiar en esa misma raíz. Las distribuciones que todavía traen `BUILT_IN_ROOT_KEY = None` requieren configurar la clave pública explícitamente o construir una entrega que la traiga incorporada.

## Instalar en el host

1. Desde la Mac, ejecuta `ssh-add --apple-use-keychain ~/.ssh/thinkcentre_ed25519`. La frase se introduce en la terminal. Desde fuera de la LAN, conecta WARP antes de usar la IP privada. Consulta el usuario, la IP y la huella esperada en tu copia local de `SERVER.md`. Comprueba el acceso con `ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -i ~/.ssh/thinkcentre_ed25519 usuario@host hostname`.
2. Copia el paquete y su SHA-256 a tu cuenta por SCP. En el host, comprueba `sha256sum -c ferimenty-cloud-prod.tar.gz.sha256`, extrae el paquete en tu directorio personal y entra a `ferimenty-cloud-prod`. Para una actualización, conserva `.env`, `state/`, `certs/` y los volúmenes Compose. Reemplaza los archivos de la entrega de forma que el proceso mantenga su ruta de datos.
3. Verifica `ss -ltnH 'sport = :8081'`. Si aparece otro servicio, elige otro puerto libre. Ejecuta `./bootstrap.sh ferimenty.com 8081 ./src`, ajustando el puerto si hizo falta. El script inicializa el entorno, Mongo y TLS. Para cambiar el puerto después del arranque inicial, edita `FERIMENTY_HTTP_PORT` en `.env`.
4. En Resend, verifica el dominio remitente y crea una API key con permiso de envío. En Cloudflare Turnstile, crea un widget para `ferimenty.com`. Guarda la clave pública del widget en `state/turnstile-sitekey.txt` y copia el conjunto firmado a `state/service.fks1`. Completa `state/backend.env` con `FERIMENTY_RESEND_API_KEY`, `FERIMENTY_RESEND_FROM` (dirección de correo), `FERIMENTY_TURNSTILE_SECRET`, `FERIMENTY_CLOUD_ROOT_PUBLIC` y `FERIMENTY_CLOUD_SIGNING_KEY` (claves Ed25519 de 32 bytes en hex). Usa un editor en la sesión SSH y conserva permisos 600 para los archivos de credenciales.
5. Con autorización para construir en el ThinkCentre, ejecuta `docker compose build backend proxy`, `./up.sh` y `./check.sh`. El chequeo local comprueba la API, el FKS1, el rechazo de recuperación sin CAPTCHA y el único puerto publicado, el aislamiento de MongoDB y el backend, y los destinos admitidos por el proxy. Docker rechaza un puerto ya ocupado. Usa `docker compose config -q` para validar configuración sin mostrar las variables secretas.
6. En el túnel existente, configura `ferimenty.com` con origen HTTP `127.0.0.1:8081` o el puerto elegido. En Cloudflare configura el redirect de `www` hacia el dominio canónico, para conservar el mismo origen en autenticación y CAPTCHA. Desde otra máquina, verifica que el puerto del host esté cerrado y que `https://ferimenty.com/v1/legal/documentos/vigentes?momento=registro&idioma=es` responda. Completa un recorrido con un buzón autorizado y comprueba registro, código de acceso, recuperación y confirmación de la lista de espera.
 
`docker compose pull mongo mongo-init frontend` descarga las imágenes base de ejecución. El contenedor de Cloud se construye para la arquitectura del host. El puerto 8080 interno de nginx pertenece al contenedor. El host publica el puerto alternativo configurado.

## Publicar ferimenty.com

1. En la cuenta de Cloudflare del túnel existente, abre **Domains → Onboard a domain** y agrega `ferimenty.com`. Antes de cambiar la delegación, comprueba en la nueva zona que se conserven los MX de reenvío de Porkbun (`fwd1.porkbun.com` prioridad 10 y `fwd2.porkbun.com` prioridad 20), el TXT SPF y los demás registros que aún se usen. [Alta de DNS en Cloudflare](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/) · [Correo de Porkbun con DNS externo](https://kb.porkbun.com/article/47-how-to-use-porkbun-email-when-your-dns-is-hosted-elsewhere).
2. En Porkbun abre **Domain Management → Details → Nameservers** y reemplaza la lista por los dos servidores que asignó Cloudflare a esta zona. Espera a que la zona aparezca activa. Las siguientes altas de registros se hacen en Cloudflare. [Cambio de nameservers en Porkbun](https://kb.porkbun.com/article/22-how-to-change-your-nameservers).
3. En Resend, verifica un subdominio de envío, por ejemplo `notificaciones.ferimenty.com`, con los valores DNS que muestre Resend. Crea una clave **Sending access** limitada al dominio verificado. En una sesión SSH iniciada por el operador, entra a `~/ferimenty-cloud-prod`, aplica `chmod 600 state/backend.env` y abre el archivo con un editor de terminal. Pega la clave en `FERIMENTY_RESEND_API_KEY` y pon, por ejemplo, `avisos@notificaciones.ferimenty.com` en `FERIMENTY_RESEND_FROM`. Guarda los secretos directamente ahí, fuera del repositorio y del historial de la terminal. [Dominios de Resend](https://resend.com/docs/dashboard/domains/introduction) · [Claves de Resend](https://resend.com/docs/dashboard/api-keys/introduction).
4. En Cloudflare **Turnstile → Add widget**, registra el hostname `ferimenty.com`. Guarda la sitekey en `state/turnstile-sitekey.txt` y el secreto en `FERIMENTY_TURNSTILE_SECRET` dentro de `state/backend.env`. Instala el FKS1, la clave pública raíz y la clave privada de servicio según «Preparar las claves». Ejecuta `./up.sh` y `./check.sh`. Si las imágenes ya están construidas en el host, `up.sh` las reutiliza. [Panel de Turnstile](https://developers.cloudflare.com/turnstile/get-started/widget-management/dashboard/).
5. En Cloudflare **Networking → Tunnels → túnel existente → Routes → Add route → Published application**, selecciona `ferimenty.com`, deja vacíos el subdominio y el path, y usa `http://127.0.0.1:8081` como Service URL. Si un registro de parking para el dominio raíz impide crear la ruta, retira ese registro de la zona de Cloudflare. La ruta publica el sitio y la API `/v1/`. Comprueba el HTTPS público y el inicio de sesión con un buzón de prueba. [Publicar en el túnel](https://developers.cloudflare.com/tunnel/get-started/#publish-an-application).

## Correo y datos

Al crear cuenta, el primer inicio de sesión confirma el correo con un código de ocho dígitos. Resend recibe el correo desde una cola SQLite persistente, con claves de idempotencia, reintentos y caducidad. Activa los avisos de cuota en la cuenta Resend y desactiva el seguimiento de clics para el dominio remitente para que los enlaces de recuperación no pasen por un redirect de seguimiento. El plan gratuito de correos transaccionales ofrece 100 al día y 3.000 al mes. [Precios de Resend](https://resend.com/pricing).

Antes de abrir al público, copia los secretos y organiza copias cifradas de Mongo fuera del equipo. Para una copia consistente del conjunto Mongo de un miembro, usa `mongodump --oplog` con una credencial de respaldo y ensaya `mongorestore --oplogReplay` en un destino separado. Guarda por separado los secretos de firma del servicio y el archivo SQLite de correo si necesitas mantener entregas pendientes. El TLS interno dura 397 días. Renuévalo antes de caducar y recrea backend y frontend juntos.

Los cobros de Stripe, PayPal y transferencia siguen deshabilitados en este perfil. Quedan pendientes la confirmación pública del recorrido y de las copias, y una entrega de escritorio con la raíz elegida. Los documentos legales del sitio siguen siendo borradores.

## Premium permanente y administración

Las cuentas activas de `zeedatik.com` y `ferimenty.com` obtienen Premium permanente en el portal tras confirmar su correo con el código de inicio de sesión. La bonificación no crea una suscripción. El panel muestra el plan efectivo de cada usuario, con prioridad al pago vigente cuando existe. Los privilegios de invitación por pago siguen sujetos a una factura pagada. La emisión de Premium para escritorio sigue pendiente del sellado P-9 y la raíz confiable en la distribución.

Para habilitar el panel, guarda `FERIMENTY_ADMIN_EMAIL=CORREO_EXACTO` en `state/admin.env` con permisos 600 y recrea el backend. Esa dirección entra por el flujo normal. El rol se concede después de verificar su buzón. Un cambio de dirección invalida una sesión cuyo rol deje de coincidir. En **Mi cuenta → Usuarios y actividad** se puede buscar por usuario o correo exacto, consultar Premium de pago, de dominio o promocional, editar el nombre, enviar recuperación, suspender y reactivar. Las operaciones están protegidas por el rol y las escrituras por sesión, origen y CSRF.
