# Contrato v11. Motor de render animado

Cambio aditivo (proceso de docs/14 §4.4). `CONTRACT_VERSION` pasa de 10 (fidelidad de escenas, que ya incluye el editor v9) a 11. El número 12 queda reservado para la composición. Evaluación y veredicto: [RENDER-ANIMADO-EVALUACION](RENDER-ANIMADO-EVALUACION.md).

## Qué cambia

| Capa | Cambio |
| --- | --- |
| Dominio | `RenderEngine` (`static_png`, `animated_html`) y `ProjectSettings.render_engine`, con `#[serde(default)]` = `static_png`. Los proyectos guardados sin el campo siguen en `static_png`; el predeterminado de los proyectos nuevos también (`RenderEngine::DEFAULT_FOR_NEW`). `PlanClip.frames_dir: Option<PathBuf>` (omitido si es `None`). |
| Puertos | `MotionCapturer` (`capture_frames`, `motion_version`) con `MotionRequest` y `MotionResult`. `VideoAssembler::clip_is_cached` con implementación por defecto `false`. `SceneCapturer` no cambia. |
| render-plan | Módulo `motion`: `motion_for_spec(spec, duración)` deriva un `MotionPlan` (entrada, énfasis del héroe, cámara, foco), `animate_html` añade configuración y runtime al HTML estático y `motion_tag` produce la etiqueta de caché. `BeatInput.motion` y `MotionInput`. `clip_argv` acepta una secuencia `f%05d.jpg` (`ClipJob.frames_dir`). Sin dependencias nuevas. |
| Adaptador Chromium | Implementa `MotionCapturer` con una sesión de navegador por escena: fija `t = i / fps` con `window.__setTime(t)` y captura cada fotograma como JPEG calidad 92. Tope de 900 fotogramas por clip y de `30 s + 0,5 s` por fotograma de tiempo; cancelación entre fotogramas. Informa `distinct_frames`. |
| Adaptador FFmpeg | Codifica el clip desde la secuencia (sin `-tune stillimage`) y expone `clip_is_cached`. |
| App | `AppDeps.motion`. Convive con la caché de clips por resolución del editor v9: cada exportación sigue usando `work/exports/{ancho}x{alto}/.clips` (que se conserva) y los fotogramas viven en `work/motion/{job}` y se borran al terminar el trabajo. `motion_for_spec` recibe también la `visual_action` de la dirección (v10): una `form` de `cita` o `capitulo` entra con fundido y `numero`, con rebote. Con `animated_html`, la etapa `assemble` (y las exportaciones) compila el HTML animado de cada escena desde su misma `SceneSpec`, captura solo los clips que no están en caché y borra los fotogramas al terminar. Si una captura falla, ese beat usa el clip estático con el aviso `motion_failed`; `motion_static` avisa de una escena que no cambia y `motion_too_long`, de un beat de más de `motion_max_frames` (900). Los beats con segundo plano usan el clip estático. |
| HTTP | `ajustes.render_engine` en el alta y el parche (el objeto `ajustes` viaja completo). Sin rutas nuevas. |
| MCP | `create_project.render_engine`. Las 24 herramientas se mantienen. |
| CLI | `ferimenty run --render-engine static-png\|animated-html`. |
| Front | Selector «Motor de render del video» en Nuevo proyecto, con la descripción, el costo en tiempo y los requisitos. |
| Scripts | `scripts/e2e.sh --render-engine static_png\|animated_html`; `scripts/verify-render.py` informa `render_engine` y `motion_samples` y exige `animated_motion` en el motor animado; `scripts/smoke-exportaciones.py --render-engine`. |

## Contrato de movimiento (determinismo)

- El HTML animado es el HTML estático que compila `ferimenty-scene` más un `<script>` con `window.__anim_cfg` y el runtime. No se edita `ferimenty-scene` ni `ferimenty-playbook`.
- El runtime expone `window.__setTime(t)` y `window.__anim.ready` (promesa a `true`). Todo lo visible es función pura de `t`: sin `Date.now`, `Math.random`, temporizadores, `requestAnimationFrame` como reloj ni red, y sin capas promovidas al compositor (`will-change`). Una prueba rechaza esos tokens en el código del runtime y otra, con Chromium real, exige fotogramas idénticos en dos capturas.
- Presets cerrados: entrada `rise`, `pop`, `fade` (por plantilla); énfasis del héroe `pop`, `breathe`, `hop`, `none` (por la pose del héroe `cast.N` o `props.N`); cámara con los mismos ocho movimientos y amplitudes que el filtro `zoompan`. La transición de entrada sigue en FFmpeg.
- Clave de caché del clip: la del motor estático más `-m<etiqueta>`, donde la etiqueta resume el HTML animado, el lienzo, los fps y `MOTION_VERSION`. Cambiar una escena regenera solo su clip.
- Propuesta aditiva, no implementada: un campo opcional `motion` en `SceneSpec` (`entrance`, `emphasis`) que permita a `visual_action` elegir el preset. Mientras no exista, los presets salen de `template`, `hero`, `camera` y `framing`.

## Compatibilidad

- Un proyecto v8 a v10 abre sin migrar datos y conserva `static_png`. Al guardarlo se escribe `render_engine`.
- Un binario v10 lee un proyecto v11: `ProjectSettings` ignora el campo desconocido. No se verificó con un binario v10 real.
- Cambiar el motor de un proyecto con un PATCH aplica en el siguiente ensamblado; no invalida PNG ni audio (no entra en los hashes de entrada).
- Exportaciones 9:16, 16:9, 1:1 y 4:5: los fotogramas se capturan en el lienzo maestro y FFmpeg los encuadra como a un PNG; la cámara viaja dentro de los fotogramas.

## Verificación

```sh
cargo test -j2 --locked --workspace
cargo test -j2 --locked -p ferimenty-app --test motion
FERIMENTY_IT_MEDIA=1 cargo test -j2 --locked -p ferimenty --test motion_media -- --ignored
FERIMENTY_IT_MEDIA=1 cargo test -j2 --locked -p ferimenty-adapter-capture-chromium -p ferimenty-adapter-ffmpeg -- --ignored --test-threads=1
scripts/e2e.sh --profile fake --render-engine animated_html
scripts/e2e.sh --profile media --render-engine animated_html --force-approve
front/scripts/e2e-ui.sh   # requiere `node front/mocks/gen-datos.mjs` una vez
```
