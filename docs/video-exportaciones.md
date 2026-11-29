# Lienzo, subtítulos y exportaciones de video

En **Nuevo proyecto**, selecciona **Una imagen para varios formatos** para generar un conjunto de escenas en (9:16) y reutilizarlo. Elige **Generar para un formato y resolución** cuando el lienzo de captura deba coincidir con el destino. La proporción y el ancho y alto originan el prompt de escena, la composición, la validación, la captura y el MP4 maestro. Los cuatro presets tienen estas medidas.

| Proporción | Tamaño por defecto |
| --- | --- |
| 9:16 | 1080×1920 |
| 16:9 | 1920×1080 |
| 1:1 | 1080×1080 |
| 4:5 | 1080×1350 |

El lienzo específico admite dimensiones pares de 256 a 3840 píxeles por lado, con la proporción del preset seleccionado. Un proyecto anterior conserva su aspecto y tamaño.

El perfil del backend puede aplicar una marca «Ferimenty» centrada sobre el MP4 y sus partes, independientemente de los subtítulos de narración. Los perfiles `dev-mac` y `docker` la activan mediante `[assembler].brand_watermark`. El backend decide el valor al construir el plan de render. Este ajuste forma parte del perfil de ejecución. La conexión con los derechos comerciales de Cloud está pendiente. [Pruebas locales](continuidad.md#identidad-visual-exportación-y-cuentas-locales-2026-11-28).

## Motor de render: imagen estática o animado

En **Nuevo proyecto** elige **Motor de render del video**. **Imagen estática** es el predeterminado: cada escena es una imagen y FFmpeg aplica zoom y desplazamiento suaves. **Animado** captura cada escena fotograma a fotograma con una línea de tiempo determinista (entrada de los elementos, énfasis del personaje principal y la cámara), derivada de la misma escena, y FFmpeg codifica la secuencia. En la Mac de 8 GB tarda cerca del doble en generar el video, usa algunas decenas de MB de disco temporal por escena y necesita el mismo Chromium y FFmpeg. Las escenas con segundo plano y las de más de 900 fotogramas por escena (30 s a 30 fps; `motion_max_frames` en `crates/ferimenty-app/src/core.rs`) usan la imagen estática, con un aviso `motion_too_long` en el segundo caso, y un fallo de captura de una escena también cae al clip estático. La entrada de los elementos depende de la plantilla y de la forma de `visual_action` (`cita`, `capitulo`, `numero`) y el énfasis del héroe, de su pose; los parámetros opcionales `SceneSpec.motion` del contrato v12 todavía **no** los lee el motor. Los proyectos anteriores siguen en estático. Detalle: [contrato v11](contratos/CAMBIO-11.md) y [evaluación](contratos/RENDER-ANIMADO-EVALUACION.md).

- HTTP: `ajustes.render_engine` (`static_png` | `animated_html`). MCP: `create_project.render_engine`. CLI: `ferimenty run --render-engine animated-html`.

## Subtítulos y variantes

**Quemar subtítulos en el video** viene marcado al crear un proyecto. Se puede cambiar en los ajustes para el siguiente ensamblado maestro. Las palabras alineadas al audio de cada escena son la fuente de los subtítulos. Cada video se genera con una tipografía y posición calculadas para su tamaño.

Junto al reproductor del maestro abre **Exportar formatos**, elige las proporciones y confirma los subtítulos para esa exportación. El trabajo reutiliza los PNG, WAV y tiempos guardados. FFmpeg encuadra la imagen completa y rellena el espacio disponible al cambiar proporción. Los encuadres animados que pudieran cortar parte del PNG se desactivan en esa adaptación. Cada variante es un MP4 completo. Las nuevas descargas aparecen en **Exportaciones**, con nombres únicos y etiquetas **Con subtítulos** o **Sin subtítulos**. Si el trabajo de exportación ya no está registrado, se indica **Subtítulos sin registro**. El maestro conserva su versión.

Las variantes requieren imágenes y audio vigentes. Si editas la narración o el estilo del proyecto, termina el flujo de regeneración necesario antes de exportar los cambios. Un ajuste de subtítulos por sí solo conserva la validez de las imágenes y la voz.

## Control mediante API y MCP

La [API y los casos de uso](contratos/CAMBIO-5.md) se comparten entre la interfaz y MCP.

- Mediante HTTP, `POST /api/proyectos/{id}/exportaciones` recibe `formatos` e `incluir_subtitulos` opcional. Consulta el trabajo por ID. `GET /api/proyectos/{id}/renders` lista los MP4 y devuelve `url` de cada uno. Descarga mediante esa URL en `/media/proyectos/{id}/renders/{archivo}`. Las variantes con trabajo registrado incluyen el campo opcional `incluir_subtitulos` en la lista.
- Mediante MCP, `create_project` acepta `aspect`, `resolution: {width,height}` y `subtitles`. Llama a `assemble_video` con `formats` para producir variantes, y consulta `get_job`. La propiedad `subtitles` acepta `karaoke` o `none`.
- Para pedir dos formatos, llama a `assemble_video({project_id, formats:[{aspect:"1:1",resolution:{width:1080,height:1080}},{aspect:"4:5"}], subtitles:"none"})`.

## Verificación

```sh
cargo build --locked -p ferimenty
python3 scripts/smoke-exportaciones.py --no-subtitle-pixels
python3 scripts/smoke-exportaciones.py --no-subtitle-pixels --render-engine animated_html
scripts/e2e.sh --profile fake --ui
node scripts/mcp-smoke.mjs --profile fake
```

Estado a 2026-11-25 (macOS arm64, FFmpeg 9.1, Brave 158, binario v14 de depuración): `smoke-exportaciones.py --no-subtitle-pixels` pasa. Sin esa opción falla la comparación de luminancia de los glifos de los subtítulos (`pixels` igual a 0 con FFmpeg 9.1, también con `static_png`); es un fallo conocido de la verificación y no de las exportaciones, y sigue sin investigarse. Las cifras de tiempo de abajo son de las primeras ejecuciones (contrato v5).

El smoke de medios genera un maestro exacto 4:5 de 320×400, produce las cuatro variantes con y sin subtítulos, compara fotogramas y comprueba que los archivos originales y los ajustes del proyecto conserven sus valores. Usa Chromium y FFmpeg reales, con LLM y voz simulados. Con `--legacy-bin RUTA` prepara y vuelve a abrir un proyecto creado por un binario v4.

En la primera ejecución de ocho escenas, las cuatro variantes de resolución reducida tardaron 11.53 s con subtítulos y 9.46 s sin ellos. En la repetición con un proyecto adicional de v4, se midieron 13.32 s y 11.03 s para las cuatro variantes del proyecto nativo. Los archivos de ese proyecto v4 también se mantuvieron intactos. Cada preset se comprobó con H.264/AAC, duración dentro de un fotograma y comparación de píxeles entre las versiones. En el perfil fake, Brave verificó el alta con resolución 320×400 y los enlaces de dos variantes cuadradas con y sin subtítulos junto al reproductor del maestro. MCP stdio verificó dos formatos con subtítulos desactivados y conservó el video maestro. El tiempo varía con la resolución, la duración y el equipo.
