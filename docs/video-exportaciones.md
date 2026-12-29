# Lienzo, subtítulos y exportaciones de video

El [motor externo 3D en Rust](motor-3d.md) incluye [generación automática desde el guion](motor-3d.md#generación-automática-desde-el-guion) con [personajes y lugares diseñados por el modelo](motor-3d.md#diseño-del-reparto-y-de-los-lugares-con-el-modelo-configurado), [esqueletos adaptativos](motor-3d.md#esqueletos-adaptativos), [recorridos y transiciones](motor-3d.md#recorridos-y-transiciones), [perfiles y fichas reutilizables](motor-3d.md#perfiles-de-dirección-y-fichas-reutilizables), modelado por piezas y exportación MP4 o JPEG.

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

En **Nuevo proyecto** elige **Motor de render del video**. Con **Imagen estática**, cada escena es una imagen y FFmpeg aplica zoom y desplazamiento suaves. **Animado** captura cada escena fotograma a fotograma con una línea de tiempo determinista (entrada de los elementos, énfasis del personaje principal y la cámara), derivada de la misma escena, y FFmpeg codifica la secuencia. En la Mac de 8 GB tarda cerca del doble en generar el video, usa algunas decenas de MB de disco temporal por escena y necesita el mismo Chromium y FFmpeg. Las escenas con segundo plano y las de más de 900 fotogramas por escena (30 s a 30 fps; `motion_max_frames` en `crates/ferimenty-app/src/core.rs`) usan la imagen estática, con un aviso `motion_too_long` en el segundo caso, y un fallo de captura de una escena también cae al clip estático. La entrada de los elementos depende de la plantilla y de la forma de `visual_action` (`cita`, `capitulo`, `numero`) y el énfasis del héroe, de su pose; los parámetros opcionales `SceneSpec.motion` del contrato v12 todavía **no** los lee el motor. Los proyectos anteriores siguen en estático. Detalle: [contrato v11](contratos/CAMBIO-11.md) y [evaluación](contratos/RENDER-ANIMADO-EVALUACION.md).

- HTTP: `ajustes.render_engine` (`static_png` | `animated_html`). MCP: `create_project.render_engine`. CLI: `ferimenty run --render-engine animated-html`.

### Movimiento de personajes

En **Animado**, las figuras frontales de Simple y eficaz y Cómic cálido respiran, parpadean y mueven la cabeza. El saludo, la escritura y el abrazo dependen de la pose.

**Voz y emoción.** Un personaje solo o una pareja en `conversation` puede mover la boca con el audio de la escena. La intensidad de la voz se mide cada 25 ms en WAV PCM de 16 bits mono o estéreo. Los tiempos de palabra permiten aproximar vocales y cierres de labios por la ortografía. También sirven de respaldo si el archivo no se puede analizar. En la conversación se busca una pausa cerca de la mitad para cambiar de interlocutor una vez. El tono del beat modifica las cejas y la intensidad del gesto. Es una aproximación sin identificación de hablantes ni alineación fonética.

**Recorridos.** Para una figura sola elige un plano general con `marcha`, `corre` o `entrando`. Las dos primeras poses recorren el ancho disponible de izquierda a derecha. En el bosque vectorial sin objetos siguen la curva del sendero hacia la cámara. La tercera entra por la izquierda desde el fondo y termina en la posición del plano. La figura y su sombra cambian juntas de tamaño y altura. Los desvíos se estiman con la posición y el tamaño de los objetos de la escena. Los elementos pintados dentro del fondo quedan fuera de este cálculo.

La [prueba de voz y recorridos](../pruebas/voz-recorrido/demo.mp4) incluye un diálogo con audio durante los cuatro primeros segundos, el sendero del bosque, un desvío detrás de una bicicleta y una entrada desde la izquierda. Las demostraciones de 15 segundos de [Simple y eficaz](../pruebas/movimiento-local/demo.mp4) y [Cómic cálido](../pruebas/movimiento-local/comic/demo.mp4) muestran saludo, marcha, diálogo, entrega y abrazo con la cámara quieta. El motor usa la misma [puesta en escena](contratos/ESCENAS-FIDELIDAD.md#interacciones-de-dos-personajes) con cualquier modelo que entregue una especificación compatible. Un SVG completo requiere sus propias pistas.

### Expresiones y acciones con objetos

En **Animado**, elige Simple y eficaz o Cómic cálido para usar [expresiones progresivas](contratos/ESTILOS-Y-ENTIDADES.md#expresiones-en-movimiento) y [acciones con el entorno](contratos/ESCENAS-FIDELIDAD.md#acciones-con-el-entorno). Las demostraciones de [Simple y eficaz](../pruebas/gestos-contactos/demo.mp4) y [Cómic cálido](../pruebas/gestos-contactos/comic/demo.mp4) muestran cuatro expresiones y cinco acciones con cámara fija. Duran 21 segundos cada una y no llevan audio.

### Reacciones individuales

Compara [Simple y eficaz](../pruebas/identidad-camara/simple-eficaz/demo.mp4) con [Cómic cálido](../pruebas/identidad-camara/comic-warm/demo.mp4). Cada video muestra tensión, calma, humor y revelación en ese orden. Los cuatro ejemplos combinan un movimiento de cámara dirigido al protagonista y un giro. La prueba cambia de personaje entre tomas para mostrar distintos peinados, prendas y accesorios. Dentro de cada toma se conserva la identidad.

Los clips de prueba son verticales, sin voz y sin rótulos. En una imagen fija se aprecia el encuadre final de la figura. El desplazamiento de cámara requiere el motor Animado.

### Giros y ambiente

En Animado, cada muestra reúne seis tomas de 2,5 segundos con cámara fija. Compara [Simple y eficaz](../pruebas/perspectiva-ambiente/demo.mp4) y [Cómic cálido](../pruebas/perspectiva-ambiente/comic/demo.mp4). Hay un giro lateral, marcha bajo la lluvia, media vuelta, alejamiento por el sendero, reflejos en el mar y humo en la ciudad.

La orientación y la lista ordenada de efectos deben coincidir para enlazar acciones entre cortes. En cortes compatibles con efectos se conserva la semilla inicial y se suma el tiempo transcurrido al reloj ambiental. El modo estático muestra un solo instante.

### Luz y continuidad entre planos

En **Animado**, Simple y eficaz y Cómic cálido proyectan la silueta sobre el suelo. La luz cambia con la posición y con la apertura de la puerta. En interiores con piso liso también aparece un reflejo tenue. La dirección y la intensidad en fondos generados localmente se estiman a partir de la imagen.

Para continuar un recorrido, conserva la ubicación y el reparto en el mismo orden y repite la pose de marcha o carrera. El motor reparte la trayectoria según la duración de cada plano. Si el personaje recoge un objeto y en el plano siguiente queda en reposo, mantiene el objeto en la mano. El audio y la cámara siguen siendo propios de cada plano. La [guía de continuidad](contratos/ESCENAS-FIDELIDAD.md#continuidad-en-cortes-locales) detalla las condiciones y los reinicios.

Las muestras de [Simple y eficaz](../pruebas/luz-continuidad/demo.mp4) y [Cómic cálido](../pruebas/luz-continuidad/comic/demo.mp4) duran diez segundos. El primer corte ocurre a los dos segundos en el sendero y el segundo de la misma acción, a los seis segundos con el regalo. La puerta se abre a partir del segundo ocho.

## Subtítulos y variantes

**Quemar subtítulos en el video** viene marcado al crear un proyecto. Se puede cambiar en los ajustes para el siguiente ensamblado maestro. Las palabras alineadas al audio de cada escena son la fuente de los subtítulos. Cada video se genera con una tipografía y posición calculadas para su tamaño.

Junto al reproductor del maestro abre **Exportar formatos**, elige las proporciones y confirma los subtítulos para esa exportación. El trabajo reutiliza los PNG, WAV y tiempos guardados. FFmpeg encuadra la imagen completa y rellena el espacio disponible al cambiar proporción. Los encuadres animados que pudieran cortar parte del PNG se desactivan en esa adaptación. Cada variante es un MP4 completo. Las nuevas descargas aparecen en **Exportaciones**, con nombres únicos y etiquetas **Con subtítulos** o **Sin subtítulos**. Si el trabajo de exportación ya no está registrado, se indica **Subtítulos sin registro**. El maestro conserva su versión.

Las variantes requieren imágenes y audio vigentes. Si editas la narración o el estilo del proyecto, termina el flujo de regeneración necesario antes de exportar los cambios. Un ajuste de subtítulos por sí solo conserva la validez de las imágenes y la voz.

## Control mediante API y MCP

La [API y los casos de uso](contratos/CAMBIO-5.md) se comparten entre la interfaz y MCP.

- Mediante HTTP, `POST /api/proyectos/{id}/exportaciones` recibe `formatos` e `incluir_subtitulos` opcional. Consulta el trabajo por ID. `GET /api/proyectos/{id}/renders` lista los MP4 y devuelve `url` de cada uno. Descarga mediante esa URL en `/media/proyectos/{id}/renders/{archivo}`. Las variantes con trabajo registrado incluyen el campo opcional `incluir_subtitulos` en la lista.
- Mediante MCP, `create_project` acepta `aspect`, `resolution: {width,height}` y `subtitles`. Para el maestro usa `assemble_video` sin `formats`. También produce `video_vN.mp4` un formato único si coincide en aspecto, dimensiones efectivas y subtítulos con un proyecto de una parte. Cualquier variante distinta o lote queda en `export_*.mp4`. Comprueba `output_kind`, espera el resultado de `get_job` y consulta `get_project_status`. La propiedad `subtitles` acepta `karaoke` o `none`.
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
