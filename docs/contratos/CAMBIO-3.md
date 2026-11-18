# CAMBIO-3: casos de uso para MCP N7 (contrato Rust v3)

Los métodos existentes de los puertos siguen disponibles para la CLI y HTTP. `CONTRACT_VERSION = 3` identifica la interfaz Rust y se muestra en `ferimenty version`. Los proyectos conservan sus tipos JSON, la versión de SQLite y las rutas guardadas. Los clientes MCP negocian su propia revisión del protocolo.

- `PipelineService::cancel_job(job_id)` comprueba el identificador del trabajo activo antes de cancelar. El método por proyecto se conserva con el mismo comportamiento.
- `SceneEditService::submit_scene_spec_with_level(..., Full, ...)` valida y captura el candidato antes de guardar. La identificación del archivo es única para cada captura candidata; una validación fallida o un conflicto de versión no sustituye el PNG registrado. El método original sigue realizando validación y autofix de esquema.
- `SceneEditService::capture_scene_with_report` permite consultar métricas de la captura. El método original sigue devolviendo el artefacto PNG.
- Si todos los PNG están vigentes, se puede pasar de `AUDIO_LISTO` a `IMAGENES_LISTAS` al terminar el último PNG o al terminar la voz. La transición permite ensamblar un proyecto con escenas entregadas por el cliente MCP.
- La representación persistida del guion conserva texto, versión y aprobación. Los datos de emoción, fase y énfasis enviados con `write_script` no forman parte de `ScriptVersion`; la lectura devuelve el texto estructurado en párrafos.
- La tabla de dependencias externas autoriza las nuevas dependencias de MCP. Axum y rmcp sirven el transporte. JSON Schema y Serde validan y decodifican entradas. Image y Base64 producen la vista previa y los blobs. Getrandom, hex, subtle y tempfile generan, validan y guardan el token local y delimitan exportaciones. Se conservan las aristas internas.
