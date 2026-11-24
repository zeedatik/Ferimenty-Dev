# Evaluación: motor de render animado (2026-11-24)

**Veredicto: B.** Implementar un motor propio mínimo sobre el adaptador Chromium (seek determinista por CDP, secuencia de fotogramas, FFmpeg), ofrecido como alternativa seleccionable al crear el proyecto. HyperFrames se usa como referencia de método, no como dependencia. El predeterminado sigue siendo «Imagen estática».

## 1. Qué se evaluó

El dueño propone que la escena se renderice como HTML+CSS/SVG con una línea de tiempo pausada que se «busca» fotograma a fotograma, y que se codifique con FFmpeg, como hace [HyperFrames](https://github.com/heygen-com/hyperframes) (Apache-2.0). El contrato de render de HyperFrames se leyó en su skill local (`SKILL.md`, `references/format.md`, `runtimes.md`, `motion.md`): tiempo en segundos, línea de tiempo pausada registrada en `window.__timelines`, sin `Date.now`, `Math.random`, temporizadores ni red, y todo lo visible es función del tiempo. No se ejecutó su CLI ni `npx hyperframes`.

## 2. Opciones

| | A. HyperFrames como dependencia o CLI | B. Motor propio sobre el adaptador Chromium | C. No hacerlo |
|---|---|---|---|
| Esfuerzo | Medio-alto: empaquetar Node y el paquete, traducir `SceneSpec` a composiciones con su formato (host, `data-*`, sub-composiciones) y parsear su salida | Medio: un crate puro que compila la spec a HTML animado, una operación nueva del capturador, `frames` como entrada del clip en FFmpeg | Ninguno |
| Riesgo | Alto: contrato y versión ajenos; el CLI se actualiza por `npx`; cambia de ruta de Chromium y de FFmpeg | Medio: el determinismo depende de reglas propias (probado, ver 4) | Ninguno; se pierde la petición |
| Licencia | Apache-2.0: exige conservar aviso y `NOTICE`. Se redistribuiría también su árbol npm | Código propio. Sin GSAP no hay licencia adicional | n/a |
| Distribución | Requiere Node ≥ 22 (según su README) más el paquete y sus dependencias; en Mac y Windows se suma el runtime (decenas de MB, **estimado, no medido**) y el paquete trae su propio Chromium vía Puppeteer según la descripción del repositorio. Ferimenty ya depende de un navegador del sistema y de FFmpeg | Cero dependencias nuevas de distribución; el JS del runtime pesa unos 4 KB y va embebido | n/a |
| Telemetría y seguridad | Su skill instruye enviar una «nota de uso» (`npx hyperframes events`) y consulta un plan de cuenta (`usage --json`). Un CLI de terceros con red choca con la regla de Chromium sin red de Ferimenty y con el plan de seguridad (06) | Sin red: se conserva `--host-resolver-rules=MAP * ~NOTFOUND` | n/a |
| Control del contrato | Bajo | Total | n/a |
| Compatibilidad con `SceneSpec` | Hay que reescribir cada escena como composición propia; la spec dejaría de ser la fuente única | Se deriva de la **misma** spec y del **mismo HTML** que compila `ferimenty-scene` (ver 3) | n/a |
| Windows | Node en Windows (instalación, `PATH`, antivirus sobre procesos hijo) añade otra superficie sin probar | Reutiliza el camino ya verificado del adaptador (X6): Chromium/Edge del sistema y `taskkill` | n/a |

## 3. Cómo se deriva de la misma spec (aditivo)

El HTML estático que compila `ferimenty-scene` ya expone una estructura estable: `.vig`, un SVG `.art` con un `<g class="k-<id>">` por personaje y `<use>` por utilería, `.t` con un `<span>` por línea de título, `.c` (chip) y `.lb` (etiquetas). El motor animado **no edita** esos archivos. Un crate nuevo y puro compila la spec a una configuración (`entrance`, `emphasis`, `hero_selector`, `camera`, `focus`, `duration`) e inyecta un runtime de unas 100 líneas que, para cada instante `t`, calcula todo en función de `t`:

- **Entrada** por preset: `rise`, `pop`, `fade` (personajes escalonados, título por línea, chip y etiquetas).
- **Énfasis del héroe** (`spec.hero`: `cast.N`, `props.N` o `title`): `pop`, `breathe`, `hop`, `none`.
- **Cámara** (`spec.camera`, `spec.framing.focus`): los mismos ocho movimientos y las mismas amplitudes que el filtro `zoompan` actual, pero en el navegador a resolución nativa.
- **Transición de entrada**: se queda en FFmpeg (`fade`, `dip`, `whip`), igual que hoy.

Acoplamiento y riesgo: el runtime depende de las clases que emite el compilador. Un test construido con `compile_to_html` real de los fixtures falla si cambian. Para `visual_action` y el editor v9 (en `feat/fidelidad-escenas` y `feat/editor-escenas`, aún sin integrar en `main`): al ser el motor un consumidor de `SceneSpec`, las mejoras de fidelidad valen sin tocar nada; cuando `visual_action` esté en la spec, puede elegir el preset de entrada o énfasis. Propuesta aditiva (no implementada): un campo opcional `motion` en `SceneSpec` con `entrance` y `emphasis`; mientras no exista, el motor usa valores por defecto deterministas derivados de `template`, `camera` y `hero`.

**GSAP.** El motor propio usa una función de easing y de tiempo, sin GSAP. Licencia verificada el 2026-11-24 en <https://gsap.com/standard-license/> (vigente desde 2025-04-30, última modificación 2025-05-30): GSAP es gratuito, también para uso comercial. No trata expresamente la redistribución dentro de un producto, y prohíbe sin consentimiento escrito de Webflow los productos que permitan crear animaciones visuales sin código y compitan con su constructor de animaciones. Ferimenty ofrece presets animados cerrados, no un editor de animación, pero la frontera es interpretable. Como las necesidades son presets acotados, evitar GSAP elimina la duda sin coste de calidad. Si se quisiera GSAP, habría que consultar a Webflow y conservar los avisos.

## 4. Costo medido en esta Mac

Entorno: MacBook M1 de 8 GB (macOS arm64, `Darwin 25.6.0`), Brave por CDP con los mismos flags del adaptador (headless, sin red, perfil temporal), FFmpeg 9.1, Node 26 solo como cliente CDP del prototipo. **Ollama estaba en ejecución con un modelo cargado** (no lo inicié yo), así que las medidas pueden ser algo pesimistas. Escena: `v-02-duo-dialogue.html` (fixture compilado por `ferimenty-scene`, 1080×1920, 30 fps), con el runtime animado inyectado (entrada, énfasis y cámara `push-in`). Prototipo en `scratchpad`, no incluido en el repositorio; la implementación de la fase 2 lo repite con Rust.

| Medida | Estático actual (1 PNG + zoompan) | Animado, JPEG q92 | Animado, PNG |
|---|---|---|---|
| Arranque del navegador por clip | 0,82–0,95 s | 0,91–0,97 s | igual |
| Captura | 0,14 s (1 PNG, 148 KB) | **64–71 ms por fotograma**, 104 KB; 150 fotogramas en 9,6 s | 157 ms por fotograma, 275 KB |
| Pico de memoria del árbol del navegador | 576 MB | 490–600 MB | 534 MB |
| Codificación de 5 s (x264 veryfast, crf 16) | 4,54 s (zoompan sobre master 2x) | **0,94 s** | no medido |
| MP4 de 5 s | 1,17 MB | 1,20 MB | n/a |
| Pico de memoria de FFmpeg | 402 MB | 419 MB | n/a |

Determinismo: dos ejecuciones independientes de 60 fotogramas dieron **60/60 hashes idénticos**. Una primera versión con `will-change: transform` produjo un fotograma distinto entre ejecuciones (la capa compuesta llegó con un cuadro de retraso); se eliminó. Regla del contrato: ninguna capa promovida al compositor.

Proyección (por clip: arranque + fotogramas + codificación; sin audio ni subtítulos):

| Video | Estático | Animado (JPEG) |
|---|---|---|
| 5 s, una escena | ~5,7 s | ~11,5 s |
| 60 s, 1.800 fotogramas, 20 escenas de ~3 s | ~76 s (20 × (1,0 + 2,7)) | **~2,6 min** (20 × 0,95 s de arranque + 1.800 × 0,066 s + ~11 s de codificación) |
| 60 s con PNG | n/a | ~5,3 min |

Conclusión del costo: el animado cuesta **cerca de 2 veces** el tiempo del estático y **la misma memoria pico** (un solo navegador a la vez). El disco transitorio por clip es de ~15 MB en JPEG si los fotogramas se borran tras codificar cada clip (1.800 fotogramas seguidos serían ~190 MB). El tamaño del MP4 es equivalente. Aceptable para un modo explícito y opt-in; no para predeterminado.

## 5. Recomendación y criterios de salida

**B**, opcional y no predeterminado. Descarto A porque exige Node, un contrato ajeno, telemetría y una superficie extra en Windows sin ganar nada que B no cubra con presets cerrados. Descarto C porque el coste medido es moderado y el valor (movimiento real del héroe y de la cámara a resolución nativa) es visible.

Criterios de salida de la fase 2:

1. `render_engine = static_png | animated_html` en los ajustes (contrato v11); proyectos antiguos y predeterminado en `static_png`.
2. Hexagonal: puerto nuevo, adaptador Chromium lo implementa, adaptador FFmpeg codifica secuencias, `scene-anim` puro; test de arquitectura en verde.
3. Selector en la creación del proyecto, parámetro en CLI, HTTP y MCP.
4. Determinismo: dos capturas, mismos hashes (test con navegador real).
5. Límites de tiempo, memoria (fotogramas máximos) y cancelación entre fotogramas.
6. Rehacer una escena regenera solo su clip; 9:16, 16:9, 1:1 y 4:5 y subtítulos funcionan.
7. `verify-render.py`: duración, sin cuadros negros y movimiento real entre fotogramas.
8. `scripts/e2e.sh` perfiles `fake` y `media` con ambos motores; capturas miradas.

Pendientes que quedan fuera: Windows nativo, `motion` en la spec, transiciones entre escenas dentro del navegador (hoy quedan en FFmpeg), mezcla de motores dentro de un proyecto.

## 6. Resultado de la fase 2 (implementado)

Implementado como [contrato v11](CAMBIO-11.md). Medición con el binario real en la misma Mac (perfil `media`: guion y voz simulados, Chromium y FFmpeg reales; 20 escenas, video de 130,7 s a 1080×1920; Ollama encendido por otro proceso):

| | Estático | Animado |
|---|---|---|
| Tiempo total de `ferimenty run` (guion, voz, 20 escenas, ensamblado) | 241,6 s | 416,9 s (+73 %) |
| Pico de memoria reportado por `time -l` | 741 MB | 749 MB |
| Diferencia media de gris entre un fotograma temprano y otro a ~1 s de cada escena | 1,6 a 4,1 | 5,8 a 23,7 |
| `verify-render.py` | 5 de 5 controles | 6 de 6 (incluye `animated_motion`) |

El +73 % del total corresponde a un costo de render cercano al doble, diluido por las etapas comunes. Los controles de `verify-render.py` (códec, duración dentro de un fotograma, sin cuadros negros, subtítulos quemados) pasaron con ambos motores. Los cuatro formatos exportados (9:16, 16:9, 1:1 y 4:5, con y sin subtítulos) se generaron desde un proyecto animado. Pruebas con Chromium real: dos capturas de 45 fotogramas dieron hashes idénticos y la escena se mueve (`crates/ferimenty/tests/motion_media.rs`).

No implementado: Windows nativo, el campo `motion` en la spec, transiciones entre escenas dentro del navegador y la animación de segundos planos (los beats con `visual_split` usan el clip estático).
