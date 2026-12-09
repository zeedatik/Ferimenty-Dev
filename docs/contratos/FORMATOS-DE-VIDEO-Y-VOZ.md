# Formatos de video, formato de voz y decisiones del proyecto

Estado: **implementado en parte** (2026-12-09). Recoge lo que decidió el dueño sobre cómo suena un video, qué tipos de video habrá y cómo debe comportarse una IA externa al crear proyectos.

## Formato de la voz (`ajustes.modo_voz`)
- **`narrador`** (predeterminado en proyectos nuevos): una sola voz en off, como un cuentacuentos o un presentador de producto. Si los personajes hablan, el narrador cuenta lo que dicen («—Ven —dijo Inés—.»); el guion no lleva marcas `[voz …]`.
- **`personajes`**: cada personaje con su propia voz; el guion usa `[voz femenina: NOMBRE]` o `[voz masculina: NOMBRE]` y cada turno es, como mínimo, una imagen.
- **Ausente** (proyectos anteriores): se respeta lo que traiga su guion.
- **Cómo lo usa el escritor local.** El prompt cambia según el ajuste (antes pedía marcas en ficción siempre, y un modelo de 4B las ponía hasta en la explicación de un taladro). Con `narrador`, un guion con marcas recibe el hallazgo `voice_marks_in_narrator_mode` y se reescribe. La decisión es del proyecto, no se adivina por palabras de la idea.
- **Un guion que SÍ trae una conversación** (porque la persona o su IA la escribió) con más turnos que imágenes ya no rechaza el proyecto: sube las imágenes a una por turno y avisa (`dialogue_images_raised`) hasta un tope de 3 veces el máximo o 12; más allá se rechaza.

## Estilo propio de las imágenes (`ajustes.ia.style`)
Solo en los modos de IA de pago (optimizado y detallado, donde esa IA hace las ilustraciones). Una descripción de hasta 800 caracteres, hasta 4 imágenes de referencia (PNG, JPEG o WebP de hasta 5 MB) o ambas; ninguna es obligatoria por separado, pero debe haber al menos una. Las imágenes se suben a `estilo/` del proyecto por `POST /api/proyectos/{id}/estilo/referencias`: el tipo se decide por los primeros bytes (nunca por el nombre ni la cabecera), la misma imagen dos veces es una sola, y quitar una referencia borra también el archivo. En modo híbrido no se usa y guardarlo es un error de validación (`ai_style_needs_external`).
**Pendiente:** el flujo que entrega estas referencias a la IA externa (por MCP) cuando ilustra; hoy solo se guardan y se leen del proyecto.

## Decisiones del proyecto y la IA externa (MCP)
`create_project` exige `decisions`: `confirmed_by_user` (la persona respondió las preguntas) o `delegated_by_user` (pidió que la IA decida). La descripción de la herramienta, las instrucciones del servidor y el prompt `make_story_video` obligan a **preguntar antes de crear**: duración, narrador o voces por personaje, relación de aspecto, estilo, subtítulos, cantidad de imágenes y modo de IA. Si la persona delega, la configuración es cosa de la IA de pago, y la respuesta de `create_project` devuelve `settings` para que se lo cuente. También acepta `voice_mode`, `ai_mode` y `style_description`.
Es un cambio incompatible para clientes MCP que no enviaban `decisions`: reciben un error de esquema que lo explica.

## Tipos de video
| Tipo | Estado |
|---|---|
| Historia o explicación con un narrador | Hecho (predeterminado) |
| Conversación con voces por personaje | Hecho (`modo_voz = personajes`) |
| Producto o presentación con un presentador | Hecho (es un narrador) |
| Video semi-animado con muchas imágenes | Motor `animated_html` y densidad alta; verificado en 9:16 y 16:9 con dos partes |
| **Video sin voz, solo texto y animación (estilo anuncio)** | **No incluido. Beta futura**, solo con la IA de pago y la app. Hace falta: un formato de línea de tiempo sin audio de voz (música o silencio), duración por texto, y subtítulos como protagonista. No se empieza hasta cerrar el flujo con la IA externa. |

## Verificación de render (`scripts/e2e-render-matriz.py`)
Voz de macOS, Chromium y ffmpeg reales, con el LLM simulado para aislar lo que no depende del modelo. Por cada relación de aspecto (9:16, 16:9, 1:1 y 4:5): resolución exacta de PNG y video, audio AAC audible y sin recorte, duración ≈ suma de audios, sin bordes negros y subtítulos centrados dentro de márgenes seguros (la caja real, medida con la diferencia entre el video con y sin subtítulos). 80 de 80 comprobaciones; con el motor animado y dos partes, 58 de 58 en 9:16 y 16:9. La marca de agua «Ferimenty» va centrada y semitransparente por diseño (plan gratis).
