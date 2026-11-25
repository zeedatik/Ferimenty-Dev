# Réplica de voz desde una muestra: diseño pendiente

Estado: diseño corto, sin implementar. Hoy **no existe un motor de clonación** en Ferimenty. El selector de voz del front muestra «Subir un fragmento para replicar la voz» como «Próximamente», con el texto de atestación visible y el botón desactivado. `GET /api/voces` responde `clonacion: {disponible: false, estado: "proximamente"}` y no hay ninguna ruta de subida de muestras.

## Qué existe y qué falta

| Pieza | Estado |
| --- | --- |
| Muestras de las voces incluidas | Hecho: `GET /api/voces/{id}/preview` con caché en disco (adaptadores `say` y `tts-http`). |
| Texto de atestación y su versión | Definido en la [política de voz](legal/politica-de-voz-clonada-y-consentimiento.md) §3 (`voz-atestacion-2026-11-r1`, pendiente de abogado). El front lo muestra. |
| Reglas de consentimiento (VOZ-01, VOZ-08, VOZ-11) | Diseñadas en el [plan de seguridad](06-plan-de-seguridad.md) y el [doc 13](13-procedimientos-menores-y-denuncias.md) §8.7. Sin código. |
| Motor que clona | **No existe.** `say` no clona (`VoiceRef::Sample` devuelve error). El contrato del sidecar HTTP admite `voice.kind = "sample"`, pero ningún sidecar lo implementa. |
| Endpoint de subida con consentimiento | No existe, a propósito. |

## Qué motor haría falta

El [doc 12](12-voces-incluidas.md) §2 y §3.4 propone Pocket TTS (Kyutai: código MIT, pesos CC BY 4.0, CPU, clonación con unos 30 s) detrás de un sidecar. Requisitos mínimos del motor, sea ese u otro:

1. Licencia de los pesos que permita uso comercial y redistribución de las salidas. Quedan excluidos XTTS-v2 (CPML) y F5-TTS (CC BY-NC).
2. Clonación a partir de una muestra de 10 a 30 s, en español, ejecutable en la Mac de 8 GB sin competir con Ollama y Chromium (turno de recursos del perfil `dev-mac`).
3. Cuota de tiempo real medida en CPU o Metal, y tamaño de modelo acordes con el [plan de distribución](distribucion.md).
4. Embedding derivado borrable, con la versión del modelo en la clave de caché.

## Contrato propuesto (sidecar)

Se ampliaría el contrato de `tools/tts-sidecar` sin romper el actual:

- `GET /capabilities` → `{"cloning": true, "model": "...", "model_version": "...", "min_sample_s": 10, "max_sample_s": 30}`. Si falta o `cloning` es falso, `SpeechSynthesizer::supports_cloning()` devuelve `false`.
- `POST /voices/clone` con el WAV de la muestra (cuerpo binario, `Content-Type: audio/wav`) → `{"voice_id": "...", "model_version": "..."}`. El sidecar guarda solo el embedding.
- `DELETE /voices/{voice_id}` borra el embedding (VOZ-05 y derecho al olvido).
- `POST /synthesize` con `voice: {"kind": "sample", "id": "<voice_id>"}` (hoy `path`) → WAV.

En Rust:

- Puerto saliente `SpeechSynthesizer`: `supports_cloning()` ya existe (por defecto `false`). Se añadiría `clone_voice(sample_wav, attestation) -> VoiceRef` y `delete_voice`. Solo `tts-http` lo implementaría, y solo si `/capabilities` lo declara.
- Puerto entrante nuevo `VoiceCloneService` en `ferimenty-ports`, implementado en `ferimenty-app`. Es la única puerta: valida la atestación, calcula el hash y llama al puerto saliente.
- Adaptador HTTP: `POST /api/voces/propias` (multipart o binario con límite de tamaño propio, distinto del límite de 128 KiB del resto de la API). Responde 404 mientras `voice_cloning_available()` sea falso.

## Flujo con consentimiento

1. El usuario abre «Subir un fragmento para replicar la voz». El front muestra el **texto completo** de la atestación (no un enlace), sin casilla premarcada, y pide confirmar la mayoría de edad.
2. Sin las casillas marcadas, el botón de subida sigue desactivado y el servidor rechaza la petición (400/409), aunque el front se manipule.
3. Con la subida, el cuerpo incluye `atestacion_version` y `atestacion_sha256` (huella del texto exacto mostrado), `idioma`, `mayor_de_edad: true` y las declaraciones marcadas. El servidor compara la huella con la versión vigente y rechaza una antigua (VOZ-11).
4. Registro, por muestra: versión y huella del texto, idioma, fecha y hora UTC, declaraciones marcadas, huella SHA-256 del archivo y el identificador local de la voz. **No se guarda la IP** (decisión unificada con VOZ-01 y el modelo de datos §3.10).
5. La muestra cruda no se conserva tras calcular el embedding, salvo que la política legal lo exija. La huella sí, para detectar la misma muestra repetida (limitación conocida: recodificar la evade).
6. Antes de ofrecer la voz resultante: tope de 3 voces propias, bloqueo inmediato ante denuncia, aviso de contenido generado por IA en el video (SIN-01/SIN-02) y borrado a petición.

En el modo local el registro vive en SQLite; en la web, en el catálogo de Mongo del doc 05. La atestación del modo local no sustituye a la del servicio web.

## Condiciones para activarlo

- Elegir el motor y completar la prueba auditiva del doc 12 §6.
- Implementar el sidecar con `/capabilities`, `/voices/clone` y `DELETE`.
- Implementar `VoiceCloneService` con pruebas: sin atestación no hay subida, huella antigua rechazada, cuarta voz rechazada, sin IP en el registro.
- Revisión del abogado del texto de atestación.
- Solo entonces cambiar el front de «Próximamente» a flujo activo.
