# Notas del agente de cuenta (cliente de cuenta y licencia de la app)

Crate nuevo `crates/ferimenty-account` (dependencias: domain, ports, config, licensing; externas: reqwest, tokio, ed25519-dalek, sha2, hex, base64, getrandom, chrono, serde). `arch.rs` actualizado.

## Diseño

- **Puertos** (`ferimenty-ports`): `Account` (estado, vínculo, continuar sin cuenta, cerrar sesión, abrir web) y `VideoQuota` (`reserve_video`, `quota_status`). `CatalogService::video_quota_status` (con implementación por omisión `None`) alimenta `get_video_options.readiness.quota`.
- **Servicio**: `AccountService` en `ferimenty-account`; `ferimenty::cuenta` lo compone (perfil `[cloud]` + variables + `Host::open_url` + aceptación de documentos de `arranque.json`). `compose::build` lo conecta a `App::set_video_quota`, así MCP, HTTP y CLI comparten la misma cuota. `serve` lanza el mantenimiento (claves, alta, renovación cada 15 min).
- **Adaptador HTTP**: `ferimenty-adapter-http/src/cuenta.rs`, rutas `/api/cuenta*` (contrato fijo, ver docs/14 §3.8). `GET /api/arranque` suma `cuenta:{decidido}`; `completo` no depende de la cuenta.
- **Identidad**: `<data_dir>/cuenta/identidad.json` (0600, carpeta 0700): `install_id` aleatorio de 128 bits y semilla Ed25519. No es huella de hardware. Un archivo dañado no se reemplaza en silencio.
- **Cliente de Cloud**: solo `https://` (`http://` solo a loopback, `is_secure_url`), sin redirecciones, tiempos de espera cortos. Cada POST lleva prueba de posesión FPP1 (destino = host del origen + ruta). **Toda** respuesta debe traer `Ferimenty-Response-Signature` verificable con las llaves de confianza; si no, se trata como «sin conexión».
- **Flujos**: alta (`/v1/instalaciones`, con catálogo legal vigente, prueba de trabajo de 16 bits con reintento a 20, y licencia gratis), código de dispositivo (`autorizar` → código y URL `/activar/?codigo=` → sondeo de `token`, respeta `slow_down`), renovación de licencia y de token, cierre de sesión (`licencia_revocada` o 401/403 devuelven a invitado).
- **Cuota** (`quota.rs`, sobre `ferimenty_licensing::quota::decide_for`): 1 al día invitado, 4 con cuenta, premium sin tope, día UTC con la hora estimada del servidor (reloj local + desfase de la última respuesta verificada). Se pide al empezar un video: `Plan::All` (run_all) y `Plan::Stage(Assemble)` (assemble_video) en `App::launch`, después de `precheck`; es idempotente por proyecto (un proyecto cuenta una vez). Error estable `quota_exceeded` (HTTP 429, mensaje en español con enlace `/planes/` y hora de reinicio).
- **Sin Cloud**: la cuota solo se aplica con una licencia FIRMADA y vigente (`Valid`, `ExpiringSoon`, `InGrace`; también `ClockTampered`, para que mover el reloj no levante el límite). Sin licencia, vencida, sin red, sin llaves o con el interruptor apagado: no se rechaza nada (se anota el uso si cabe).
- **Navegador**: `Host::open_url` (macOS `open <url>`; otros SO `false`). El servicio solo abre `<origen>/cuenta/`, `/planes/` y `/activar/?codigo=XXXX-XXXX`.

## Configuración

- Origen: `[cloud] origin`, o `FERIMENTY_CLOUD_ORIGIN`; por omisión `https://ferimenty.com`. Debe ser `https://` (o `http://` a loopback), sin ruta. **El servidor debe tener `api_host` igual al host del origen** (la prueba de posesión firma `host + ruta`); hoy `CloudConfig` usa `api.ferimenty.com` por omisión: hay que alinear una de las dos cosas al desplegar.
- Interruptor de desarrollo: `[cloud] enabled = false` o `FERIMENTY_CLOUD=off` (sin red y sin límites).
- Llaves de confianza: `[cloud] root_key` (Ed25519 pública, 64 hex) o `FERIMENTY_CLOUD_ROOT_KEY`; opcional `keyset_file` / `FERIMENTY_CLOUD_KEYSET_FILE` con el conjunto FKS1. Con solo la raíz, el cliente baja el FKS1 de `GET /v1/claves` (verificado con la raíz) y lo guarda en `cuenta/claves.fks1`. Hay una constante `BUILT_IN_ROOT_KEY` (hoy `None`) para embeber la raíz de producción tras la ceremonia (Q12). **Sin raíz ni conjunto de claves el conjunto es vacío: ni siquiera se intenta la red** (modo sin conexión con la cuenta).

## Qué falta / decisiones abiertas

- Almacén seguro del SO (Llavero, Credential Manager) para la identidad y los tokens: hoy archivos 0600.
- Llaves de producción y probar contra Cloud real (solo se probó contra el servidor en proceso).
- La ruta `GET /v1/claves` no existe aún en `ferimenty-cloud-adapter-http`; el cliente la tolera (falla = sin conexión) y también acepta el FKS1 por archivo.
- Tickets del servidor (FTK1): la cuota es local y de cortesía; borrar `cuenta/estado.json` la reinicia. La autoridad real llegará con la emisión/activación de tickets (pendiente en Cloud).
- Aceptaciones legales: el alta envía las filas `aceptacion` del catálogo del servidor (`momento=instalacion`) SOLO si la persona aceptó los documentos del primer arranque. Falta confirmar con el dueño que el set local (`DOCUMENTS_VERSION`) cubre lo que exige el servidor (p. ej. `mayoria_edad`).
- `correo`: Cloud no lo entrega a la app, `GET /api/cuenta` devuelve `null`; se añadió `usuario` (campo extra).
- La clave de cifrado X25519 del dispositivo es la forma Montgomery de la Ed25519 hasta que exista el sellado de la llave premium (P-9).
- Premium: licencias premium (lease) se verifican y dan cuota sin tope, pero Cloud aún no las emite (503 sin P-9); sin probar de extremo a extremo.
- Tras cerrar sesión, `POST /v1/licencia/renovar` sin sesión devuelve hoy una licencia de cuenta (4 al día) para ese dispositivo; si el dueño quiere que vuelva a 1 al día, es un cambio en Cloud (`build_license` sin vínculo activo). La app muestra lo que diga la licencia.
- Reproducir: `cargo test -p ferimenty-account -p ferimenty-cloud-adapter-http --test app_client -p ferimenty-adapter-http -p ferimenty-config`, más `cargo test -p ferimenty-testkit --test arch`.
