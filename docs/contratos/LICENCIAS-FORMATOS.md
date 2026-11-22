# LICENCIAS-FORMATOS: formatos y criptografía de licencias (slice C1b + motor de cuotas C2)

> Contrato del crate [`crates/ferimenty-licensing`](../../crates/ferimenty-licensing). Implementa docs/18 §7 y §9, docs/19 LIC-01..LIC-22 y los hallazgos H-03, H-04 y H-05 de docs/20. Dominio **puro**: sin red, disco, hilos ni reloj del sistema; el tiempo entra siempre como parámetro (`Instant` = segundos Unix UTC, `i64`).
> Las claves de `tests/vectors/` son **de prueba y públicas**; nunca se usan fuera de pruebas.

## 1. Decisiones

| # | Decisión | Justificación |
|---|---|---|
| F-1 | **Serialización canónica = JSON estilo RFC 8785 (JCS) restringido a enteros** | El servidor (Node/Mongo), la web y los vectores leen JSON sin dependencias. CBOR determinista ahorraría bytes que aquí no importan (licencia ≈ 700 B). JCS exige imprimir *doubles* con el algoritmo de ECMAScript, fuente clásica de divergencias; los documentos no necesitan decimales (tiempos en segundos, créditos en medios créditos), así que se **prohíben**: cualquier número no entero o con \|n\| > 2^53−1 se rechaza al firmar y al verificar. |
| F-2 | **Sobre compacto `MAGIC.kid.b64url(payload).b64url(firma)`**, firma sobre `"ferimenty/<MAGIC>/v1\n<kid>\n" ‖ payload` | Separación de dominio (una firma de licencia no vale como ticket); `kid` en cabecera permite elegir la clave antes de interpretar la carga y se compara con `kid` de la carga; sin algoritmos negociables (análogo a un JWT sin `alg`). |
| F-3 | **Forma canónica obligatoria al verificar**: tras `verify_strict`, la carga se reserializa y debe ser idéntica byte a byte | Anula la maleabilidad (espacios, orden, claves duplicadas, `-0`, escapes alternos). |
| F-4 | **`verify_strict`** de `ed25519-dalek` 3.0.0 en todas las verificaciones | LIC-01: rechaza claves de orden pequeño y firmas maleables. |
| F-5 | **Versión y campos críticos**: `ver` debe ser `1`; `crit` (lista opcional) enumera campos que el verificador **debe** entender; si alguno es desconocido → `UnknownCriticalField` (estado `VersionTooOld`). Campos desconocidos no listados en `crit` se ignoran (siguen firmados) | Compatibilidad hacia adelante sin permitir que un cliente viejo ignore una restricción nueva. |
| F-6 | **Un solo consumo y dos vencimientos por ticket (H-03)** | `activar_hasta` firmado en FTK1; `cerrar_hasta` firmado en el recibo FTA1. Un reintento con la misma `op_id` devuelve el mismo resultado sin transición ni descuento. |
| F-7 | **Una sola gracia y tope de 35 días (H-05)** | `exp = min(lease.fuente_hasta + gracia_dias·86400, iat + 35 d)`; `fuente_hasta` es el fin del periodo **sin** gracia, así la mora de 3 días no se suma dos veces. |
| F-8 | **Alcance offline por fuente (H-05, pregunta nueva de docs/20)**: solo la `suscripcion` pagada tiene `generacion_offline` y gracia; `pase` y `referido` (días regalo) conservan funciones premium en línea | Valor provisional de docs/20; cambiarlo es un campo del lease, no del formato. |
| F-9 | **Sin dependencia de `rand`/`chrono`**: los tiempos son enteros y las claves de producción las produce la ceremonia de llaves (Q12), no la librería | Superficie mínima; el crate no puede “generar claves reales” por accidente. |

Estados y nombres añadidos sobre docs/18: `RevocationListStale` (el cliente tiene una lista de revocación más vieja que el `rev_epoch` que exige la licencia: no se falla abierto) y el error `KeyRetired`/`KeyRevoked` de claves.

## 2. Tipos y campos exactos

Todos los documentos son objetos JSON con `ver = 1`, `iss = "ferimenty-cloud"` y `kid` (1..64 caracteres `[a-z0-9_-]`; sin `.` porque es el separador del sobre). Instantes: enteros UTC. Huellas: SHA-256 en hex minúscula (64 caracteres).

### 2.1 Licencia `FRL1`

| Campo | Tipo | Regla |
|---|---|---|
| `ver`, `iss`, `kid` | | `1`, `ferimenty-cloud`, clave firmante |
| `sub` | texto ≤128 | `install_id` (gratis anónimo) o `usuario_id` (nunca correo) |
| `sub_tipo` | `instalacion` \| `cuenta` | DD-1; **premium exige `cuenta`** (§7.5 regla 6) |
| `jti` | texto ≤128 | id de licencia (revocable) |
| `cnf` | hex32 | SHA-256 de la clave pública Ed25519 del dispositivo (`did`) |
| `plan` | `gratis` \| `premium` | |
| `esfuerzo_max` | `low`\|`medium`\|`high` | gratis: `medium` (Q-03) |
| `premium_hasta` | entero \| `null` | unión `max(fuentes)` (Q-05); `null` en gratis |
| `tope_dia`, `regen_por_video` | entero \| `null` | gratis: `4` y `6`; **premium: `null`** (DD-12) |
| `zona` | IANA | solo para mostrar la hora local del reinicio UTC (DD-3) |
| `iat`, `exp` | enteros | gratis: `exp ≤ iat + 48 h`; premium: ver F-7 |
| `bundle_min` | entero | versión mínima de activos cifrados |
| `rev_epoch` | entero | versión de la lista de revocación que el cliente debe tener |
| `min_version` | `M.m.p` | versión mínima del binario |
| `lease` | objeto \| `null` | **obligatorio en premium**, `null` en gratis |

`lease` (H-05): `fuente` (`suscripcion`\|`pase`\|`referido`), `fuente_hasta`, `gracia_dias` (0..3; solo suscripción), `generacion_offline` (bool; solo suscripción), `adaptable` (bool; lease de **7 días** para cuentas de riesgo: `exp ≤ iat + 7 d`), `bundle_max` (≥ `bundle_min`), `llave_sellada_sha256` (huella de la llave de contenido sellada que viaja con la licencia), `cnf_cifrado` (huella de la clave X25519 del dispositivo a la que se selló). Además `fuente_hasta ≤ premium_hasta` y `premium_hasta > iat`.

Ejemplo de carga canónica (gratis; `sha256` fijo en los vectores y en la prueba `golden_hash_of_canonical_license`):

```
{"bundle_min":1,"cnf":"09d0…81a5","esfuerzo_max":"medium","exp":1795348800,"iat":1795176000,"iss":"ferimenty-cloud","jti":"lic-free-0001","kid":"svc-2026-11","lease":null,"min_version":"0.1.0","plan":"gratis","premium_hasta":null,"regen_por_video":6,"rev_epoch":0,"sub":"inst-3f9a1c0e5b7d4a28","sub_tipo":"instalacion","tope_dia":4,"ver":1,"zona":"America/Mexico_City"}
sha256 = e36547df467bf6f1b8520006ba3e93bdd1f46f644ce7922d7d936ccbe6dcd5ed
```

Reglas de codificación: claves ordenadas por unidades UTF-16; sin espacios; escapes solo `\" \\ \b \t \n \f \r` y `\u00xx` (minúscula) para el resto de controles; todo lo demás UTF-8 literal; `null` explícito (las opciones no se omiten).

### 2.2 Ticket `FTK1` (H-03, H-04)

`tid` (el `jti` del ticket), `sub`, `sub_tipo`, `did` (hex32 del dispositivo; no transferible), `tipo` (`video`\|`regen`), `esfuerzo` (`low`\|`medium`\|`high`), `modo` (`local`\|`mcp`\|`web`), `proyecto_ref` (hex32 opaco: un ticket = un proyecto), `parent_tid` (obligatorio en `regen`, prohibido en `video`), `nonce` (≥32 hex, del cliente), `idx_ledger`, `emitido`, `activar_hasta` (1 s a 6 h tras `emitido`; **provisional CA-4: 15 min**), `min_version`, `rev_epoch`, y `reserva` = `{fuente, periodo, cantidad, grant_id}`:

| `reserva.fuente` | `cantidad` | Condiciones |
|---|---|---|
| `dia` | 1 | `tipo=video` |
| `extra` | 1 | `tipo=video`, `grant_id` presente, `esfuerzo ≠ high` (Q-06) |
| `regen` | 1 | `tipo=regen` |
| `credito` | medios créditos (2/3/4 = bajo/medio/alto) | `modo=web` |
| `libre` | 0 | premium local/MCP (DD-12): no descuenta nada |

`periodo` es el día UTC `YYYY-MM-DD` de la emisión: la reposición vuelve **a esa fuente y a ese periodo**, una sola vez (H-04).

### 2.3 Recibo de activación `FTA1`
`tid`, `did`, `op_id`, `activado_en`, `cerrar_hasta` (≤ `activado_en + 12 h`, **provisional CA-4**). El servidor lo emite al activar; su `cerrar_hasta` es el segundo vencimiento de H-03.

### 2.4 Lista de revocación `FRV1`
`rev_epoch` (monótono; `accept_update` rechaza retrocesos), `iat`, `jtis`, `dids`, `kids`, `blocked_builds` (cada lista **ordenada y sin repetidos**), `min_version`. Firmada por una clave de servicio activa. Efecto: `jti`/`did`(=`cnf`)/`kid` listados → `Revoked`; `min_version` o build bloqueado → `VersionTooOld`.

### 2.5 Conjunto de claves `FKS1`
Firmado por la **raíz** (`kid = "root"`, fuera de línea). `serial` (monótono), `iat`, `keys[]` = `{kid, pk (hex 32 B), status, verify_until}`:

| `status` | Firma | Verifica | `verify_until` |
|---|---|---|---|
| `active` | sí | sí | `null` |
| `retiring` | no | hasta `verify_until` (solape de 30 días) | obligatorio |
| `revoked` | no | **nunca** (`KeyRevoked`); una clave revocada no vuelve a activarse | `null` |

### 2.6 Prueba de posesión `FPP1` (H-05)
Firma con la clave Ed25519 del dispositivo ligada a `method`, `dest`, `body_sha256`, `op_id` y vigencia (`iat`, `exp`, ventana ≤ 240 s, tolerancia −120 s). `kid = "dev-" + 16 primeros hex del did`. `did` = SHA-256 de la clave pública.


En HTTP, `possession::http_destination(trusted_host, path_and_query)` forma `host_en_minúsculas + ruta_y_query_literal`. Recibe un nombre DNS ASCII de la configuración, con etiquetas válidas, sin esquema, puerto, usuario ni punto final. La ruta debe comenzar por `/` y conserva exactamente la query original, orden, duplicados, valores vacíos y mayúsculas de los escapes porcentuales. Rechaza fragmentos, espacios, controles, barras invertidas literales y escapes inválidos. El constructor antiguo del token mantiene `dest` opaco para compatibilidad con vectores y transportes que ya construyeron el destino.

El cliente debe firmar la ruta y query de la URL efectivamente enviada. En el ingreso HTTP, el adaptador valida la autoridad de la petición frente a la configuración de la instalación y suministra el nombre del API configurado más el `PathAndQuery` original. Si Axum monta rutas anidadas, usar el URI previo al cambio de prefijo, como `OriginalUri`. El proxy de confianza preserva ruta y query crudas. Los valores de `Forwarded`, `X-Forwarded-Host` o `Host` no verificados no son fuentes de la autoridad firmada. El helper valida forma y composición. Corresponde al adaptador comprobar TLS, host y puerto de la autoridad configurada antes de usarlo.

## 3. Verificación

Orden (`verify_license`, `verify_ticket`, …): (1) separar el sobre (4 segmentos, `MAGIC` exacto, base64url estricto, firma de 64 B); (2) elegir la clave por `kid` del **conjunto de confianza** (`unknown` → `UnknownKey`; `revoked` → `KeyRevoked`; `retiring` vencida → `KeyRetired`); (3) `verify_strict`; (4) carga canónica; (5) `ver` y `crit`; (6) `kid` de cabecera = `kid` de la carga; (7) reglas estructurales (`validate()`).

Todo fallo de forma o de claims se informa como `BadSignature` en `evaluate_token` (un documento que no se puede interpretar no se puede confiar); `UnsupportedVersion`/`UnknownCriticalField` → `VersionTooOld`.

## 4. Evaluación del estado de una licencia

`evaluate_license(license, now, server_time_hint, last_seen_time)` (tiempo y reloj) y `evaluate_verified`/`evaluate_token` (añaden revocación, versión y firma). Orden: revocación → reloj → versión → lista obsoleta → tiempo.

**Reloj (LIC-08, tolerancia 5 min).** `ClockTampered` si (a) `last_seen_time − now > 5 min` (retroceso respecto al máximo visto), (b) `server_time_hint − now > 5 min` (reloj local atrasado frente al ancla del servidor, ya extrapolada con el reloj monótono), o (c) `iat − referencia > 5 min`. Referencia = hora del servidor si existe; si no, `max(now, last_seen)`. El tiempo local nunca extiende un lease.

| Estado | Gratis | Premium |
|---|---|---|
| `Valid` | `ref < exp` (48 h) | `ref < min(premium_hasta, exp) − 4 d` |
| `ExpiringSoon{days_left}` | no aplica (renovación silenciosa) | banner: `min(premium_hasta, exp) − 4 d ≤ ref`, `days_left = ⌈restante/86400⌉` (LIC-18) |
| `InGrace` | `exp ≤ ref < iat + 72 h` (solo abrir/editar/exportar) | `premium_hasta ≤ ref < exp` (gracia única de mora; conserva derechos) |
| `Expired` | `ref ≥ iat + 72 h` | `ref ≥ exp` (≤ 35 d desde `iat`) |
| `Revoked` | `jti`, `cnf`(did) o `kid` en FRV1; clave firmante revocada | igual |
| `ClockTampered` | ver Reloj | igual |
| `UnknownKey` | `kid` ausente o clave en retiro vencida | igual |
| `BadSignature` | firma, forma canónica o claims inválidos | igual |
| `VersionTooOld` | app < `min_version` (licencia o lista), build bloqueado, `ver`/campo crítico desconocido | igual |
| `RevocationListStale` | `rev_epoch > 0` y la lista local es más vieja o no existe | igual |

Monotonía: con reloj honesto el rango `Valid < ExpiringSoon < InGrace < Expired` nunca baja (propiedad `evaluation_is_monotonic_in_time`).

**Derechos efectivos** (`entitlements`): `Valid`/`ExpiringSoon` → derechos del plan; `InGrace` premium → premium; resto (incl. `InGrace` gratis) → **solo lectura y edición** (`edit = true` siempre: nunca se borran datos, RE-20). Premium: `max_effort = high`, `daily_videos = regen_per_video = Unlimited`, `quota_model = PremiumLocalUnlimited`, `generate_offline = lease.generacion_offline`. Gratis: `medium`, `Capped(4)`, `Capped(6)`, `FreeDaily`, sin generación offline (DD-2).

## 5. Ciclo del ticket (módulo `lifecycle`)

```
Issued --activate--> Consumed --complete--> Completed
  |                    |  \--void (fallo verificable)--> Voided      (repone, una vez)
  |                    \--now > cerrar_hasta--> Expired{after:true}   (cuenta como usado)
  \--now > activar_hasta--> Expired{after:false}                       (repone)
```

Límites inclusivos (`now == activar_hasta` aún activa). `activate` con otra `op_id` sobre un ticket activado → `AlreadyConsumed`; con la misma → `replayed`. `complete` repetido con la misma `op_id` → `replayed`; con otra → `AlreadyClosed`. Dispositivo distinto → `WrongDevice` (sin cambio de estado). `void` exige `verified = true`; el tope de 2/día es del ledger (`Ledger::can_void`). `Refund` lleva fuente, periodo y cantidad **originales**; se genera como máximo una vez (carrera activar/expirar y anulación junto a expiración incluidas, ver vectores). `ReplayGuard` recuerda `tid`/`nonce` hasta su caducidad.

## 6. Motor de cuotas (módulo `quota`, tarea C2)

`decide(ledger, rights, request, now) -> Decision` es determinista y sin efectos; quien llama registra con `Ledger::record`. El ledger es una lista append-only (`Ticket`, `Refund`, `Grant`) de la que se **derivan** todos los contadores.

| Regla | Comportamiento |
|---|---|
| Q-01 | gratis: 4 videos por día UTC (suma de local, MCP y web) |
| Q-02 | se cuenta al emitir; la reposición repone a su día original una vez |
| Q-03 | `high` solo con derecho (premium); si no, `EffortNotAllowed` |
| Q-04 | gratis: 6 regeneraciones por video y 20 por día; la regeneración exige un video vigente (`UnknownParent`); premium nunca se rechaza |
| Q-05 | `Rights` une fuentes: `premium_hasta = max(fuentes activas)` |
| Q-06 | `videos_extra` tras agotar los 4 del día, vigentes 30 días, jamás con `high`; se consume primero la que caduca antes |
| Q-07 | solo `modo = web` y premium: bajo 1, medio 1,5, alto 2 créditos (2/3/4 medios créditos), tope 40 (80) por periodo (`WebPeriod`), 3 créditos/día si solo hay días de regalo. **[D]** la regeneración web consume como un video del mismo esfuerzo |
| Q-09 | derechos al instante del ticket; cambiar de plan no devuelve ni quita usos (los tickets `libre` no cuentan contra los 4 de gratis) |
| Q-12 | premium local/MCP sin topes: `Reserve{Libre, units 0}` |
| Idempotencia | mismo `request_id` → misma reserva con `replayed = true`, sin descontar |

Las respuestas de rechazo llevan `retry_at` (hora del servidor del próximo reinicio 00:00 UTC o del fin del periodo).

## 7. Vectores de prueba (`crates/ferimenty-licensing/tests/vectors/`)

| Archivo | Contenido |
|---|---|
| `keys.json` | **claves de prueba** (semilla = SHA-256 de `FERIMENTY TEST ONLY KEY :: <etiqueta>`), `T0 = 2026-11-20T12:00:00Z`, conjunto FKS1 (serial 7: `svc-2026-10` en retiro hasta T0+30 d, `svc-2026-11` activa, `svc-leaked` revocada, `svc-rogue` ausente), variantes de rollback y de firma ajena |
| `canonical.json` | entradas → bytes canónicos y SHA-256, y entradas rechazadas |
| `licenses.json` | ~45 casos `{token, now, server_time_hint, last_seen_time, app_version, build_id, revocation_list, expect:{state, days_left}}`: válidas, vencimientos y borde de banner, reloj retrocedido/adelantado, revocadas, `kid` desconocido, clave en retiro, campo/firma alterados, no canónica, `crit`, `ver 2`, float, gracia doble, lease > 35 d |
| `tickets.json` | `verify[]` (FTK1 válidos e inválidos), `lifecycle[]` (pasos con `op_id`, `did`, `now`, resultado y reposición esperados) y `possession` (FPP1 opaco y casos HTTP) |
| `integrity.json` | máscara RE-17 v1, posiciones, máscara vacía y todos los bits activos, combinaciones y rechazos de versión y bits desconocidos |
| `revocation.json` | lista FRV1 y variantes manipuladas |
| `quota.json` | escenarios `grant`/`decide`/`refund` con decisiones esperadas (día UTC, extras, regeneración, premium, créditos web, reposición cruzando medianoche, idempotencia, unión de fuentes) |

Cómo los reutiliza otro lenguaje: cargar `keys.json` → verificar `keyset_token` con la clave pública raíz → construir el almacén de claves → para cada caso verificar el token y evaluar con los parámetros dados. `vectors_are_up_to_date` regenera los archivos de forma determinista (Ed25519 y las claves son deterministas) y falla si difieren; `FERIMENTY_UPDATE_VECTORS=1 cargo test -p ferimenty-licensing --test vectors` los reescribe. `vector_files_verify_independently` y `http_possession_and_integrity_vectors` ejecutan los archivos desde disco contra la API pública. El [verificador Node de IOP-1](../../services/cloud/README.md) consume los mismos datos.

## 8. Cómo rotar claves (LIC-01, LIC-14)

1. **Ciclo normal (90 días, solape 30).** La raíz (offline) firma un FKS1 nuevo con `serial + 1`: la clave nueva `active`, la anterior `retiring` con `verify_until = hoy + 30 d`. El servidor pasa a firmar con la nueva; los clientes aplican el conjunto con `TrustStore::apply_keyset` (antes de usar una licencia con `kid` desconocido renuevan en línea: `UnknownKey` fuerza renovación). Tras `verify_until` la vieja deja de verificar (`UnknownKey`) y se elimina del siguiente conjunto.
2. **Compromiso de una clave de servicio.** FKS1 nuevo con esa clave `revoked` (verifica nunca) y una clave nueva `active`; subir `bundle_min` y, si hace falta, listar `kid` en FRV1. `apply_keyset` no permite reactivar una clave revocada ni retroceder el `serial`.
3. **Compromiso de la raíz.** Requiere un binario nuevo con otra clave pública raíz (`min_version` en FRV1 fuerza la actualización). La clave de actualizaciones (RE-16) es distinta.
4. El binario embebe **solo** la clave pública raíz (y opcionalmente un FKS1 inicial); la custodia de la raíz es Q12.

## 9. Fuera de alcance de este crate

Sin red, Mongo, Stripe, ni almacenamiento seguro; sin generación de claves reales; sin cifrado de bundles (AES-GCM, sellado X25519; solo se firman las **huellas** de la llave sellada y de la clave de cifrado). Los contratos de nube están en `docs/contratos/CLOUD-C1.md` (otro slice). Pendientes del dueño que afectan campos: CA-1/CA-4 (plazos de ticket, hoy 15 min/12 h provisionales como constantes `ACTIVATE_WINDOW_SECS`/`CLOSE_WINDOW_SECS`) y alcance offline de pases (F-8).
