# CAMBIO-1: ajustes de contrato tras N1-N2d (contrato v2)

Fecha: 2026-11-17. Propusieron: D (render), G (Ollama), E (sqlite/fs; mismo tema de dev-dependency). Decide y aplica: A. Estado global: **RESUELTO** (contrato v2).

## 1. `PlanClip` con `transition` y `focus` (slice D) - RESUELTO
Se añaden a `domain::model::media::PlanClip`, ambos `#[serde(default)]` (aditivo, JSON v1 sigue deserializando):
- `transition: String` ("cut" | "fade" | "dip" | "whip"; vacío = "cut").
- `focus: Option<(f32, f32)>` (`None` = centro).

`ferimenty-render-plan::ClipFx` lee/escribe esos campos (`camera_move()`, `transition_name()`, `focus_field()`, `from_clip()`); el parche de sufijos en `camera_move` (`"push-in|t=fade|f=..."`) se eliminó. La clave de caché de clips usa `ClipFx::cache_tag()`.

Notas de implementación de D (no cambian contrato):
- Caché de clips: `<dir del mp4>/.clips/<cache_key>-<WxH>-<fps>-<frames>.mp4`.
- Partes: `<stem>_pN.mp4` (con 1 parte, el propio `out_mp4`); `.ass` recortado por parte.
- Transiciones: sin solape de clips (para conservar la sincronía), fade-in 0.15 s (`fade`) / 0.25 s (`dip`) y desenfoque horizontal 0.12 s (`whip`) al entrar el clip; `xfade` real queda diferido.

## 2. `ferimenty-testkit` como dev-dependency (slices D, E, G, C) - RESUELTO
Las suites de conformidad viven en `ferimenty-testkit` y los adaptadores las usan desde `[dev-dependencies]`. `arch.rs` (`internal_edges_follow_table_1_1`) permite ahora la arista `-> ferimenty-testkit` **solo con `kind == "dev"`** y solo desde adaptadores (`ferimenty-adapter-*`), `scene`, `render-plan`, `playbook` y `app` (`may_dev_depend_on_testkit`). Las dependencias normales no se relajan. `testkit` no depende de ningún adaptador: sin ciclos.

## 3. `ChatResponse.thinking_truncated` / `thinking_tokens` (slice G) - RESUELTO
`ChatResponse` gana `thinking_truncated: bool` y `thinking_tokens: Option<u32>` (`#[serde(default)]`). `OllamaBackend::chat` los rellena; `chat_detailed`/`ChatDetail` se conserva. `FakeLlm` devuelve `false`/`None`.

## 4. Pendiente
Nada. `CONTRACT_VERSION = 2`, tag `contract-v2`.
