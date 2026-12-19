# Réplica de voz desde una muestra: diseño e implementación

Estado: **implementado** en el modo local (contrato [v14](contratos/CAMBIO-14.md)). Motor, decisión y mediciones: [VOZ-QWEN-TTS](contratos/VOZ-QWEN-TTS.md). La atestación legal sigue **pendiente de revisión del abogado** (`voz-atestacion-2026-11-r1`). La réplica solo está disponible cuando el modelo de voz está descargado; antes, el front lo dice y ofrece la descarga.

## Qué hace

La persona sube una muestra de su voz (3 a 60 s, ideal unos 30 s) y los audios de sus videos pueden generarse con esa voz. Se elige por proyecto (selector al crear) y por escena (editor v9, «Voz de esta escena»). Antes de usarla se puede escuchar una vista previa. «Olvidar esta voz» borra todo.

## Flujo en la interfaz

1. En «Nuevo proyecto» el selector muestra cada voz con su calidad («calidad alta», «calidad básica», «tu voz») y avisa si hay que descargar el modelo (tamaño, progreso en bytes, cancelar y reanudar).
2. «Replicar mi voz desde una muestra» se activa con el modelo descargado. Pide archivo y nombre, muestra el **texto completo** de la atestación (el que sirve `GET /api/voces/atestacion`, idéntico al de la [política de voz](legal/politica-de-voz-clonada-y-consentimiento.md) §3), cuatro casillas sin premarcar, la confirmación de mayoría de edad y deja el botón desactivado hasta marcar todo.
3. La voz creada **no se elige sola**: aparece en «Mis voces» con «Escuchar», «Usar en este proyecto» y «Olvidar esta voz».

## Validación y consentimiento (el servidor repite todo)

| Control | Dónde | Qué hace |
| --- | --- | --- |
| Consentimiento (VOZ-01, VOZ-11) | `logic::voice_sample::check_meta` | Exige las cuatro declaraciones, mayoría de edad y la versión y huella del texto vigente; rechaza un texto antiguo (`attestation_outdated`). |
| Tamaño y tipo por contenido | `check_upload` | Máximo 25 MiB (el entorno solo puede bajarlo con `FERIMENTY_LIMIT_SAMPLE_BYTES`); firma de WAV, MP3, OGG, FLAC, M4A o WebM. La extensión y el `Content-Type` no se miran. |
| Decodificación segura | `FfmpegAssembler::normalize_voice_sample` | `ffprobe` y `ffmpeg` sin shell, con el demuxer forzado al detectado, `-protocol_whitelist file`, tiempo máximo de 90 s; solo una pista de audio; duración 3 a 60 s; salida WAV mono 24 kHz recortada a 30 s sin metadatos; rechaza silencio (volumen medio menor de −55 dBFS), truncados y basura. |
| Límite de voces | `voice_svc` | Máximo 3 voces propias; la misma muestra no se duplica (el id depende de su huella). |
| Registro | `ConsentRecord` | Versión y huella del texto, idioma, fecha y hora UTC, declaraciones, mayoría de edad y SHA-256 de la muestra. **Sin IP.** |
| Almacenamiento | `QwenTts` | `…/Ferimenty/voces/clon-<huella>/{sample.wav, meta.json}`, permisos solo del dueño, nada sale del equipo, sin caché de vista previa. |
| Borrado | `DELETE /api/voces/{id}` y herramienta MCP `forget_voice` | Detiene el servicio, borra la carpeta y las vistas previas no existen. Los videos ya generados no se tocan (como indica la política §5). |

Pruebas: [`voice_clone.rs`](../crates/ferimenty-app/tests/voice_clone.rs) (servicio, consentimiento sin IP, hostiles), [`voice_media.rs`](../crates/ferimenty/tests/voice_media.rs) (FFmpeg real: ejecutable, script y listas renombrados a `.wav`, WAV truncado, 0 s, silencio, vídeo, formato raro, 45 s y 75 s, nombre con `$()`), dominio (`voice_sample`) y el script `scripts/check-security.sh`.

## Por qué el agente MCP no replica voces

La atestación es una declaración personal. Un agente no puede hacerla por la persona, así que MCP no ofrece subir muestras: solo listar voces, elegirlas por escena, consultar el motor y olvidar una voz con confirmación.

## Texto legal

Se reutiliza sin cambiar su sentido el de la [política de voz](legal/politica-de-voz-clonada-y-consentimiento.md) §3: la persona declara que la voz es suya o que tiene autorización, y **asume la responsabilidad** (declaración 4: «soy responsable ante el titular de la voz y ante terceros por el uso que haga de ella»). La mayoría de edad sigue la política §2 y el [doc 13](13-procedimientos-menores-y-denuncias.md). Una prueba (`attestation_text_matches_the_legal_policy_word_for_word`) falla si el texto del código y el del documento difieren. En el modo local no hay cuenta ni servidor propio: el registro vive en el equipo de la persona y **no sustituye** a la atestación del servicio web.

## Pendiente

- Revisión del abogado del texto, de la conservación del registro tras borrar la voz y de la verificación reforzada (frase aleatoria, política §3).
- Bloqueo por denuncia (doc 13 §8): pertenece al servicio web; el modo local no recibe denuncias.
- Aviso de contenido generado por IA en el video (SIN-01/SIN-02): no se añadió en este cambio.
- Réplica con ICL (referencia más transcripción) en equipos con 16 GB o más: implementada en el sidecar (`--icl auto`), sin medir.
- Calidad perceptiva y parecido de la voz replicada: **sin escuchar**. Solo hay [similitud de embedding](contratos/VOZ-QWEN-TTS.md#similitud-de-locutor), que mide con el codificador del propio modelo.

La réplica permite indicar el idioma del audio de referencia. Se guardan el WAV y el registro con su idioma antes de publicar la carpeta de la voz. Una segunda carga de la misma muestra devuelve la voz ya guardada, incluso si se alcanzó el límite de voces propias. El catálogo y la síntesis recuperan la referencia del disco después de reiniciar la aplicación. [Motor y catálogo](contratos/VOZ-QWEN-TTS.md#voces-de-inglés).
