# Fidelidad de imagen: banderas por configuración, no por entorno

Estado: **diseño** (2026-12-06), sin implementar. Responde a que Ferimenty se prueba en tres destinos a la vez: macOS, Windows (aún sin probar en real) y web (primero con simulaciones locales que llaman a la infraestructura internamente, con un servidor con Ollama **solo para pruebas**). Complementa el [plan de fidelidad](PLAN-FIDELIDAD-IMAGEN-LLM-LOCAL.md) y la [auditoría de prompts](FIDELIDAD-AUDITORIA-PROMPTS.md).

## Problema

Las banderas de la fidelidad se leen hoy con `std::env::var` en código de librería. Eran correctas para medir en una Mac con un proceso y un usuario; en un servidor web con varios proyectos son **globales**: no pueden variar por proyecto ni por petición, y activarlas para una prueba las activa para todos.

| Bandera | Dónde se lee hoy | Ya llega por configuración |
|---|---|---|
| `FERIMENTY_SCENE_SEQUENCE_CONTEXT` (FI.2.1) | `playbook::sequence::enabled` | no |
| `FERIMENTY_SCENE_FACT_SHEET` (FI.2.2) | `playbook::facts::enabled` | no |
| `FERIMENTY_SCENE_FREE_PLACE` (FI.2.3) | `playbook::brief::free_place_enabled` | no |
| `FERIMENTY_SCENE_PROMPT_V2` (FI.2.4) | `playbook::prompts::v2_enabled` | no |
| `FERIMENTY_SCRIPT_KEEP_SUBJECT` (C11) | `app::script_prompts` | no |
| `FERIMENTY_SCENE_SUBJECT_GUARD` (B3) | `scene::subject_guard::enabled` | **sí**, `AppConfig::subject_guard` |
| `FERIMENTY_SCENE_REPEAT_GUARD` (B4) | `scene::continuity::repeat_guard_enabled` | **sí**, `AppConfig::repeat_guard` |
| `FERIMENTY_LLM_TRACE` (FI.1.1) | `app::llm_trace` (en `compose.rs`) | no |

Además la traza del LLM guarda el **texto del usuario** en disco.

## Diseño

1. **`FidelityFlags`** (siete booleanos apagados por defecto: `sequence_context`, `fact_sheet`, `free_place`, `prompt_v2`, `keep_subject`, `subject_guard`, `repeat_guard`) más `trace_dir: Option<PathBuf>`. Vive en `ferimenty-config` como sección `[fidelity]` del perfil TOML.
2. **Orden de resolución:** entorno (solo anulación de desarrollo) > ajustes del proyecto > perfil > apagado. Los ajustes del proyecto son un campo opcional **aditivo** de `ProjectSettings` (`serde(default)`; los proyectos v14 y v15 abren sin cambios y no hay cambio de contrato).
3. **Plomería.** `BriefInput` pasa a llevar `options: BriefOptions` (ya existe y ya se usa en las pruebas); `compose` sigue leyendo el entorno solo como respaldo para las pruebas. Los seis sitios de producción que componen un brief (`edit_svc`, `scene_staging`, `scene_look` y `scenes.rs`) reciben las opciones de la configuración efectiva del proyecto. `prompts::director_system_v2` y `casting_hint_with` ya se eligen por parámetro: solo cambia quién les da el booleano.
4. **Privacidad.** `trace_dir` solo se respeta si el servidor escucha en loopback; con otra dirección de bind se rechaza al arrancar con un error claro. Nunca se activa por proyecto.
5. **Windows.** La traza usa permisos 0600 solo en Unix; en Windows queda con la ACL del perfil del usuario (decisión pendiente: restringirla explícitamente). El candado de Ollama de las mediciones (`mkdir ~/.cache/ferimenty-bench.lock`) es una convención de shell de Mac: se sustituye por un candado en Rust con ruta configurable (`FERIMENTY_BENCH_LOCK`, por defecto bajo el directorio de datos), que usa `create_dir` atómico y sirve en los tres destinos.
6. **Web.** El LLM del servidor de pruebas entra por `[llm] base_url`, que ya existe; la simulación local usa ese mismo camino. El turno pesado (una sola carga a la vez) sigue valiendo para una instancia con un modelo; si el servidor de pruebas aloja más de uno, el límite pasa a configuración.

## Pruebas que exige

- Con todo apagado, el brief, su `hash` y los mensajes son idénticos a los de hoy (ya fijado por las pruebas de cada bandera y por la [comprobación de equivalencia](#comprobación-de-equivalencia-entre-binarios)).
- **Dos proyectos en el mismo proceso con banderas distintas producen mensajes de director distintos** (el caso web que hoy es imposible).
- Perfil, proyecto y entorno se resuelven en el orden indicado.
- Un bind no loopback con `trace_dir` falla al arrancar.

## Orden de implementación (cada paso pequeño y con su prueba)

1. `FidelityFlags` y su lectura del perfil TOML. 2. `AppConfig::fidelity` con anulación por entorno. 3. Brief y prompts reciben las opciones por parámetro. 4. Las guardias leen la configuración efectiva. 5. Campo opcional en `ProjectSettings`. 6. Retirar las lecturas de entorno de la librería (queda solo la raíz de composición).

## Comprobación de equivalencia entre binarios

`crates/ferimenty-app/tests/message_log.rs` escribe, si `FERIMENTY_EQUIV_OUT` está definida, los mensajes enviados al LLM y las specs finales de un escenario fijo con LLM y capturador simulados. Se copia sin cambios a dos commits, se corre en cada uno y se comparan los dos archivos con `git diff --no-index`. Sirve para fijar que el control histórico de F0.6 (`771136e`) y los binarios de las variantes (`0ff906a`) reciben lo mismo con las banderas apagadas. Es una prueba de entradas, no de salidas de un modelo real: el muestreo del modelo sigue siendo la fuente de ruido.
