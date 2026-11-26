# Contrato v14. Voz de calidad con Qwen3-TTS local y réplica de voz con consentimiento

Cambio aditivo (proceso de docs/14 §4.4). `CONTRACT_VERSION` pasa de 13 (biblioteca de símbolos, [CAMBIO-13](CAMBIO-13.md)) a 14. Diseño, decisión y riesgos: [VOZ-QWEN-TTS](VOZ-QWEN-TTS.md). Flujo de réplica y consentimiento: [voz-clonacion-diseno](../voz-clonacion-diseno.md). Compatible con proyectos v4 a v13: ningún campo existente cambia de significado.

## Qué cambia

| Área | Cambio |
| --- | --- |
| Dominio | `VoiceInfo` gana `calidad` (`alta`\|`baja`), `genero` y `requiere_modelo` (todos omitidos si vacíos). Tipos nuevos: `ConsentRecord`, `VoiceEngineStatus`, `VoiceSampleInfo`, constantes de la atestación y límites de la muestra. Funciones puras: `logic::tts_text::normalize_for_speech` (cifras, siglas, abreviaturas y puntuación para el motor de voz) y `logic::voice_sample` (detección por contenido, consentimiento, ids `clon-<12 hex>`). `FerimentyError::invalid` y `from_issues`. |
| Puertos | `SpeechSynthesizer`: `clone_voice`, `delete_voice`, `unload`, `engine_status`, `install_engine`, `cancel_install`, `remove_engine` (todos con implementación por defecto: los adaptadores existentes no cambian). `VideoAssembler::normalize_voice_sample`. `CatalogService`: `voice_attestation`, `voice_engine_status`, `voice_engine_install`, `voice_engine_cancel`, `clone_voice`, `forget_voice` (con valor por defecto). |
| HTTP | `GET /api/voces/atestacion`, `GET /api/voces/modelo`, `POST /api/voces/modelo/descargar`, `POST /api/voces/modelo/cancelar`, `POST /api/voces/propias` (cuerpo binario hasta 25 MiB, único con tope propio), `DELETE /api/voces/{id}`. `GET /api/voces` añade `motor` y el estado `modelo_no_descargado`. Tabla en docs/14 §3.8. |
| MCP | Dos herramientas nuevas, 32 en total: `get_voice_engine` y `forget_voice`. La réplica NO se ofrece por MCP: la atestación la hace una persona en la interfaz, no un agente. `list_voices` añade `kind`, `quality`, `gender`, `requires_model`. |
| Sidecar TTS | Aditivo: `GET /capabilities`; `voice.kind = "sample"` con `path` dentro del almacén de voces; `GET /voices` con `calidad` y `genero`. Servidor de referencia: `tools/tts-sidecar/qwen_server.py`. |
| Configuración | `[tts] adapter = "qwen"` con `fallback = "say"` e `idle_seconds`. Perfil nuevo `media-voz` (medios reales + voz Qwen). `dev-mac` pasa a `qwen` con respaldo `say`. |
| Turno local | `tts` entra en `uses_host_turn`: el modelo de voz no coincide con Ollama ni Chromium (otro proceso incluido). La etapa de voz y la vista previa descargan el modelo antes de soltar el turno. |

## Compatibilidad

Sin migración. Un binario v13 ignora los campos nuevos de `VoiceInfo`. Los proyectos que usan `say` siguen sonando igual. `audio_input_hash` no cambia con el estado de la descarga (la versión del adaptador es estable); cambia al pasar de `say` a Qwen porque cambia la versión.

## Verificación

```sh
cargo test -j2 --locked -p ferimenty-domain --lib -- tts_text voice_sample
cargo test -j2 --locked -p ferimenty-app --test voice_clone
cargo test -j2 --locked -p ferimenty-adapter-tts-http
FERIMENTY_IT_MEDIA=1 cargo test -p ferimenty --test voice_media -- --ignored --test-threads=1
FERIMENTY_IT_VOICE=1 FERIMENTY_VOICE_DATA=DIR FERIMENTY_VOICE_OUT=DIR cargo test -p ferimenty --test voice_real -- --ignored --nocapture
node front/tests/contract.mjs
```

Mediciones reales y entorno: [VOZ-QWEN-TTS](VOZ-QWEN-TTS.md#resultados-medidos).
