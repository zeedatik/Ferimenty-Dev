# CAMBIO-1 (slice D): `PlanClip` con transición y foco; testkit como dev-dependency de adaptadores

Estado: propuesta. Proponente: D (render). Afecta a: A (domain::model::media, arch.rs).

## 1. `PlanClip` (domain::model::media)
`PlanClip` solo lleva `camera_move`/`camera_amount`; faltan `transition_in.kind` y `framing.focus` (docs/02 §6.2), necesarios para el argv de cada clip.

Interino (sin cambiar el contrato): `ferimenty-render-plan::ClipFx::encode/decode` los transporta como sufijos de `camera_move` (`"push-in|t=fade|f=0.50,0.55"`). Un `camera_move` sin sufijos sigue siendo válido.

Propuesta: añadir a `PlanClip` con `#[serde(default)]`:
- `transition: String` ("cut" | "fade" | "dip" | "whip", def. "cut")
- `focus: Option<(f32, f32)>`

Cuando se apruebe, `ClipFx` pasa a leer/escribir esos campos y el sufijo se elimina. `CONTRACT_VERSION` no cambia (campos opcionales).

## 2. `arch.rs`
La tabla INTERNAL no permite `ferimenty-testkit` ni como dev-dependency. Las suites de conformidad (`aligner_suite!`, `assembler_suite!`) exigen que `adapter-align-proportional` y `adapter-ffmpeg` lo usen en `[dev-dependencies]`. Propuesta: permitir `testkit` como arista dev para todos los adaptadores (como `DEV_EXTRA` para las externas) y añadir `tempfile` a las dev-deps de ambos.

## 3. Notas de implementación (no cambian contrato)
- Cache de clips: `<dir del mp4>/.clips/<cache_key>-<WxH>-<fps>-<frames>.mp4`.
- Partes: `<stem>_pN.mp4` (con 1 parte, el propio `out_mp4`); `.ass` recortado por parte.
- Transiciones: sin solape de clips (para conservar la sincronía), fade-in 0.15 s (`fade`) / 0.25 s (`dip`) y desenfoque horizontal 0.12 s (`whip`) al entrar el clip; `xfade` real queda diferido.
