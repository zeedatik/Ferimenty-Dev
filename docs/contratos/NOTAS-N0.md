# Notas de N0 (Contratos y esqueleto)

Fecha: 2026-11-17. Slice A. Aquí se documentan las ambigüedades de docs/14 y la opción simple elegida. No cambian el alcance.

## Decisiones

1. **Tipos de apoyo en `domain`, no en `ports`.** `RenderPlan`/`PlanClip`, `MediaInfo`, `RenderFile`, `BackendInfo`, `VoiceInfo` viven en `domain::model::media` porque §1.1 solo deja a `ports` depender de `domain`, y `AssembleRequest` necesita `RenderPlan` (que §1.1 atribuye a `render-plan`). `render-plan` (D) CALCULA el plan y `adapter-ffmpeg` lo consume. Su forma concreta (campos de `PlanClip`) es provisional: D puede proponer cambios por §4.4.
2. **DTOs de los casos de uso en `ports::dto`** (`CreateProject`, `ProjectPatch`, `BeatInput`, `BeatPatch`, `ScriptParagraph`, `ScriptSubmitReport`, `SceneSummary`, `SceneSubmitReport`, `ValidateLevel`, `RegenMode`, `StylePresetInfo`, `TemplateInfo`, `HealthReport`). §3.6 los nombra sin definirlos. Los de dominio (`Job`, `PipelineStatus`, `ProjectSummary`, `StaleMark`, `NewEvent`) están en `domain`.
3. **`PipelineStatus`** se tipa con los nombres del JSON de §3.8. `BeatStatus.audio/escena` son `String` (el documento no cierra los valores); `StageRunState` sí es enum cerrado (§3.8 lo enumera).
4. **`SceneSpec`**: `pose`, `expression`, `slot` de cast/props, `marks` y `bg.token` son `String` (los catálogos cerrados los define C en `playbook`; enumerarlos ahora sería inventar). `template` es enum cerrado de las 10 plantillas del núcleo (§3.4). `hero` admite `cast.N`, `props.N` o `title` (para plantillas sin reparto). `bg.vignette` 0..=3. `html` es opcional (solo `HtmlExperimental`) y no se serializa si es `None`. `deny_unknown_fields` en todos los niveles, igual que `additionalProperties:false`.
5. **`scene.schema.json`** lo escribe A en N0 (§4.4); C es su propietario desde N1. Los límites no expresables en JSON Schema (<= 7 palabras en `title.text`, <= 40 nodos del fragmento) quedan para `scene::validate_spec`. El test `ferimenty-scene/tests/schema_n0.rs` valida los JSON de ejemplo contra el esquema (andamiaje de A, cedido a C). Los fixtures de ejemplo están en `crates/ferimenty-domain/src/model/fixtures/`.
6. **`VoiceRef`** serializa en snake_case (`{"builtin":"Monica"}`); `Aspect` como `"9:16"`/`"16:9"`; `Template` y `CameraMove` en kebab-case.
7. **Stubs de B**: `domain::logic::{state,hash}` tienen las firmas de §3.1/§3.2 con `unimplemented!`; `catalog`, `llm_text`, `timeline`, `validate` son módulos vacíos. B los reemplaza en N1.
8. **`GateGuard`** es una estructura con cierre de liberación ejecutado en `Drop` (un `Drop` no puede ser `async`; el descargar del LLM lo programa la implementación de la puerta).
9. **Funciones de `scene`** (§3.4: `validate_spec`, `compile_to_html`, ...) y sus tipos (`StyleTokens`, `AssetCatalog`, `CompiledScene`) NO se escriben en N0: `ferimenty-scene` es de C y N0 pide crates vacíos. Solo está el contrato de datos (`SceneSpec` + esquema).
10. **Subcomando MCP**: `ferimenty mcp` con alias `mcp-stdio` (el §0 dice `mcp-stdio`, el encargo de N0 `mcp`). `doctor`, `probe` y `watch` (§0) llegan con su hito.
11. **Dependencias**: cada crate declara en N0 solo sus aristas internas y las externas ligeras que usa; las pesadas (`rusqlite`, `reqwest`, `axum`, `rmcp`, `image`, `minijinja`, `quick-xml`...) están fijadas en `[workspace.dependencies]` pero cada slice las añade con `x.workspace = true` al implementar. `rmcp` y `tower-http` sin features verificadas (K/I las ajustan, §4.4). El test `arch.rs` comprueba también las externas contra la tabla 1.1 (dev-deps de pruebas admitidas aparte).
12. **Versiones fijadas** (verificadas con `cargo add` el 2026-11-17): edición 2024, resolver 3, toolchain `1.99.1`.
13. **`cargo-deny`** instalado con `brew install cargo-deny` (0.21.0, bottle; sin compilar). Se ignora `RUSTSEC-2026-0543` (chrono "unmaintained", sin vulnerabilidad) porque §1.1 exige chrono; reevaluar con §4.4.
14. **`check-ownership.sh`**: `Cargo.lock` lo pueden tocar todos los slices; A puede tocar `crates/*/Cargo.toml` (manifests). `scripts/e2e.sh` aún no existe: `ci.sh` lo invoca solo cuando exista (N5/N8).

## Incoherencias menores de docs/14 detectadas
- §0 nombra `mcp-stdio`; §3.9 y el encargo `mcp`. Resuelto con alias.
- §3.1 `Beat.escena`/`audio` en español pero `SceneSpec` en inglés: se respeta tal cual (la API mezcla a propósito).
- §4.2 N0 exige tag `contract-v1` y `CONTRACT_VERSION=1` (`ferimenty_domain::CONTRACT_VERSION`).

## Ajustes posteriores
- Testkit: se permiten `chrono`, `serde_json` y `sha2` solo a `ferimenty-testkit` (tabla `EXTERNAL` de `arch.rs` y tabla 1.1 de docs/14). Justificacion: `Clock` usa `DateTime<Utc>`, `CaptureResult` lleva `serde_json::Value` y `put_bytes` devuelve sha256.
- Integracion N1-N2d (2026-11-17, contrato v2): fusionados E, G, D, C. `CONTRACT_VERSION = 2`, tag `contract-v2`.
  - `arch.rs`: `ferimenty-testkit` admitido como arista **dev** (adaptadores, scene, render-plan, playbook, app); las normales no cambian.
  - `PlanClip` gana `transition: String` y `focus: Option<(f32, f32)>` (serde default); `ClipFx` ya no usa sufijos en `camera_move`.
  - `ChatResponse` gana `thinking_truncated` y `thinking_tokens` (serde default); Ollama los rellena en `chat`.
  - Avisos de slices movidos a `docs/contratos/`: `NOTAS-N2a.md` y `CAMBIO-1.md` (resuelto). `crates/ferimenty-adapter-llm-ollama/NOTAS.md` sigue en su crate.
  - Calidad: `domain::logic::hash::sha256_hex` usa `sha2`/`hex` (se retira el SHA-256 propio; `sha2` y `hex` ya constaban en la tabla del dominio de arch.rs y docs/14 §1.1).
  - `deny.toml` sigue ignorando RUSTSEC-2026-0543 (chrono). **Hay que reevaluarlo** (actualizar chrono o sustituirlo) antes de publicar.
  - `deny.toml`: se admite la licencia MIT-0 (permisiva; `borrow-or-share` vía `jsonschema` de scene).
