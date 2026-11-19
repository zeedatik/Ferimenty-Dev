# CAMBIO-5: formatos de proyecto y exportaciones derivadas

El contrato de video añade dos formatos. Los cuatro presets son `9:16` (1080×1920), `16:9` (1920×1080), `1:1` (1080×1080) y `4:5` (1080×1350). Se conserva `9:16` como formato por defecto del núcleo.

El modo para varios formatos conserva un juego de escenas y audio en el lienzo del proyecto. Las variantes centran la imagen completa en el lienzo de salida y rellenan el espacio libre. El modo para un formato específico usa el aspecto elegido y admite `ajustes.estilo.resolucion: {ancho, alto}`. Ambos lados deben ser pares, entre 256 y 3840 px, y coincidir con la proporción seleccionada. El prompt, el compilador, el validador y Chromium usan las dimensiones del lienzo. La omisión del campo conserva el tamaño original del preset.

Los subtítulos se queman por defecto. `incluir_subtitulos` configura el render maestro y puede desmarcarse al crear o editar el proyecto. La exportación hereda el ajuste o lo sobreescribe para ese trabajo. La fuente de subtítulos es la alineación existente del audio por escena.

La API `POST /api/proyectos/{id}/exportaciones` acepta `{formatos:[{aspecto,resolucion?}], incluir_subtitulos?:boolean}`, devuelve un `job_id` y lista variantes completadas mediante `GET /api/proyectos/{id}/renders`. El trabajo utiliza los PNG, los WAV y la alineación del proyecto. Conserva el estado, la configuración y el render maestro. Cada ejecución publica archivos con un nombre único. La lista devuelve `url` bajo `/media/proyectos/{id}/renders/{archivo}` y añade `incluir_subtitulos` cuando conserva el resultado del trabajo de exportación.

Contrato Rust v5. Los clientes mantienen los ajustes anteriores al omitir los campos nuevos. En MCP, `create_project` acepta `resolution` y `subtitles`, y `assemble_video` admite `formats` para derivar variantes. Consulta el [manual de video y sus comprobaciones](../video-exportaciones.md).

Consulta los campos opcionales de [memoria de guion y dirección de escena](MEMORIA-HISTORIA.md), incorporados al contrato v5.
