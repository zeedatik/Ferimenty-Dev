# CAMBIO-2: `ferimenty-app` necesita `serde_json` y tests de integración con SQLite/FS (propone F-app; decide y aplica A)

Fecha: 2026-11-17. Estado: **RESUELTO** (2026-11-17, integrado por A). Slice solicitante: F (app, hito N3).

## 1. `serde_json` como dependencia normal de `ferimenty-app`
La tabla 1.1 de docs/14 (y `EXTERNAL` en `arch.rs`) lista para `app` solo `tokio, tokio-util, async-trait, tracing, futures`. Pero los puertos y el dominio exponen `serde_json::Value` en su API
(`Job.result`, `ValidationReport.metrics`, `RegenMode::ApplySpec`, `scene::validate_spec(&Value, ..)`, `extract_json -> Value`), y `app` debe construir y leer esos valores (resultados de job, prompts con specs, parseo de la salida del LLM).
No hay forma de nombrar/crear un `Value` sin la crate, así que se añadió `serde_json.workspace = true` a `crates/ferimenty-app/Cargo.toml` (ya está en `[workspace.dependencies]`; no se añade nada nuevo al árbol de compilación).

**Petición a A**: añadir `"serde_json"` a la entrada `ferimenty-app` de `EXTERNAL` en `crates/ferimenty-testkit/tests/arch.rs` y a la fila `ferimenty-app` de la tabla 1.1 de docs/14.
Hasta entonces `cargo test -p ferimenty-testkit --test arch` falla SOLO en `external_dependencies_follow_table_1_1` (`ferimenty-app -> serde_json`); con la línea añadida pasan los 5 tests (verificado en local sin commitear el cambio).

## 2. Prueba e2e con SQLite + FS reales
`app` no puede depender (ni como dev-dependency) de los adaptadores (`arch.rs`: "app no conoce adaptadores"), y `testkit` tampoco. Por eso el escenario vive en `ferimenty_app::scenario::create_and_run_all(&App)`
(crear -> `run_all(force_approve)` -> espera -> comprueba ENSAMBLADO) y se ejecuta:
- con los `Memory*` en `crates/ferimenty-app/tests/e2e.rs`;
- con `SqliteRepository` + `FsArtifactStore` desde un test del binario `ferimenty` (propiedad de A), p. ej. `crates/ferimenty/tests/app_sqlite_fs.rs` (el bin ya conoce todos los adaptadores y `ferimenty-testkit` como dev-dependency).

Se verificó en local (con dev-dependencias temporales, no commiteadas): el mismo escenario con SQLite + FS pasa en ~1.5 s. Test usado:

```rust
use ferimenty_adapter_fs::FsArtifactStore;
use ferimenty_adapter_sqlite::SqliteRepository;
use ferimenty_app::{App, AppConfig, AppDeps, SemaphoreGate, SequentialIdGen};
use ferimenty_testkit::*;
use std::sync::Arc;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sqlite_fs_e2e() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(FixedClock::default());
    let db = Arc::new(SqliteRepository::open(dir.path().join("f.db"), clock.clone()).unwrap());
    let fs = Arc::new(FsArtifactStore::new(dir.path().join("proyectos")));
    let deps = AppDeps {
        llm: Arc::new(FakeLlm::new()), tts: Arc::new(FakeTts::new()), aligner: Arc::new(FakeAligner),
        capturer: Arc::new(FakeCapturer::new()), assembler: Arc::new(FakeAssembler::new()),
        repo: db.clone(), jobs: db.clone(), events: db.clone(), artifacts: fs.clone(), clock,
        ids: Arc::new(SequentialIdGen::new("s")), gate: Arc::new(SemaphoreGate::new(1)),
    };
    let app = App::new(deps, AppConfig::default());
    let id = ferimenty_app::scenario::create_and_run_all(&app).await.unwrap();
    assert_eq!(fs.list_renders(&id).await.unwrap().len(), 1);
}
```

Alternativa (si A prefiere tenerlo en `app`): permitir en `arch.rs` la arista dev `ferimenty-app -> ferimenty-adapter-sqlite|fs`.

## 3. Decisiones menores de F-app (sin cambio de contrato)
- `submit_scene_spec` no captura (el trait no lleva `level`): valida + autofix y guarda; el PNG se obtiene con `capture_scene`. `SceneSubmitReport.png` es siempre `None`. Origen de la escena: `Manual`.
- `SceneSpec.duration` ("la fija la etapa de voz") NO se escribe: cambiaría `spec_hash` y volvería obsoleto el PNG al regenerar solo la voz.
- `EDITADO` se decide al reensamblar: si el proyecto cambió de `version` desde el último ensamblado exitoso (se guarda `assembled_version` en `Job.result`).
- `app` no incluye `Clock`/`IdGen` de sistema (necesitarían `chrono`/`uuid`); aporta `RandomIdGen` y `SequentialIdGen`, y la raíz de composición debe inyectar un `Clock` real.

## 4. Resolución (A)
- `serde_json` permitido a `ferimenty-app` en `arch.rs` y docs/14 §1.1. Mismo cambio para `sha2` y la feature `net` de tokio en `capture-chromium`, `serde_json` en `tts-http` y `tempfile` en `tts-say`; el código a mano de H (SHA-256, JSON y tokenizador de `/voices`, directorio temporal) se sustituyó por `sha2`, `serde_json` y `tempfile`.
- El e2e con SQLite + FS vive en `crates/ferimenty/tests/app_sqlite_fs.rs` (vía la raíz de composición, perfil `fake`); no se añadió ninguna arista `app -> adapter`.
- El binario añade `ferimenty-testkit` (dependencia normal, para el perfil `fake`) y `chrono` (el `SystemClock` real) a sus permitidas.
- `SystemClock` e `IdGen` (`RandomIdGen` de `app`) se inyectan en `crates/ferimenty/src/compose.rs`.
