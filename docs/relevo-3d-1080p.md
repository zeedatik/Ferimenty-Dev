# Próxima compilación de Ferimenty · Motor 3D y exportación Full HD

[Próxima compilación · Componentes 3D, paquete Mac y verificación MCP](integracion-3d-agentes.md#próxima-compilación-de-ferimenty)

[Actuación facial v2 y diálogo](direccion-3d.md#actuación-de-rostro-y-diálogo-en-v2) · [Pruebas de Nico y Lía](../pruebas/3d-actuacion/README.md)

Estado comprobado el 26 de diciembre de 2026 en Mac arm64. Leer también [continuidad](continuidad.md), el [índice](README.md) y la [integración general](integracion-3d-agentes.md).

**Para la próxima versión**, compilar el núcleo y el motor desde el mismo árbol y comprobar el paquete. Las optimizaciones internas funcionan con cualquiera de las dos rutas. La salida directa RGB24 ya está integrada en el ensamblador, por clip (sección 2, puntos 1 a 6; resultados en [continuidad](continuidad.md)). Actualización del 28 de diciembre para el punto 7. La [ruta RGB](integracion-3d-agentes.md#montaje-rgb-y-edición-parcial) ya codifica una vez por clip y copia el video al unirlo. Hay varios procesos de FFmpeg y se conserva la caché por clip. Falta compilar y probar el paquete.

## Qué se entrega

| Componente | Estado y alcance |
| --- | --- |
| [Catálogo y dirección](direccion-3d.md) | La instalación Bases-3D ya incluía modelos reutilizables, revisión por toma, pistas y render ordenado en paralelo. Preservar los contratos del MCP y los documentos antiguos. |
| [Motor Rust](../tools/ferimenty-3d/src/main.rs) | Nueva salida `rgb24 -`. Se mantienen `check`, `frames` y `video`. Los cambios de [paisaje y ACES](../tools/ferimenty-3d/src/surface.rs) y [sombras](../tools/ferimenty-3d/src/render.rs) benefician a todas las salidas. |
| [Binario optimizado arm64](../releases/Mac/Render-1080/ferimenty-3d) | Coincide con `pruebas/gallina-1080/fast`. SHA-256 `6457e4e24767175ec5908a828e50561b1dd2a2af74cb94463c4510c1c47a9691`. Es una referencia local para comparar, no un paquete de aplicación. |
| [Prueba Full HD](../pruebas/gallina-1080/README.md) | [MP4](../releases/Mac/Ferimenty-Gallina-1080p.mp4), 30 tomas, 5400 cuadros, 1080 × 1920, 30 fps, 180 s. El motor de esta medición fue `pruebas/gallina-1080/motor`, anterior a los últimos tres cambios. |

Los **408,72 s** incluyen preparación, render, subtítulos y cierre del MP4 mediante [un proceso FFmpeg compartido](../pruebas/gallina-1080/render.py). Se reutilizaron audio AAC, tiempos, guion y escenas. El ensayo posterior de píxeles tardó 5,5818 s frente a 6,7265 s en las muestras Full HD, un 17 % menos en conjunto, con una medición más lenta. [Datos de ambas rondas](../pruebas/gallina-1080/compare.json). No extrapolar ese porcentaje al video completo ni tomar los 408,72 s como tiempo de la app.

## 1. Preparar la compilación

1. Revisar `git status --short`. Parte del motor y la documentación están sin seguimiento en este entorno. Incluir en la entrega los fuentes, manifiesto y lock del motor, esquemas, ejemplos requeridos por `include_str!`, scripts de empaquetado y los módulos compartidos de [ferimenty-scene](../crates/ferimenty-scene/src/), incluido `models_3d.json`. Verificar desde una copia limpia del conjunto a entregar. No limpiar el árbol del usuario ni incorporar bases locales, perfiles o binarios de pruebas al repositorio de fuentes.
2. En Mac arm64, desde la raíz, usar una carpeta de salida nueva. El motor tiene su propio manifiesto y lock. El script [build-app.sh](../deploy/macos/build-app.sh) compila ambos en release, copia el front e incluye los avisos de licencia. Usar un directorio de Cargo común para evitar resolver un motor antiguo.
3. Ejecutar en Bash con Cargo, FFmpeg, FFprobe, Chromium y las herramientas de compilación de macOS disponibles. Los resultados de esta sección son criterios para la próxima entrega. Este relevo no ejecutó una nueva compilación de la app.

```bash
set -euo pipefail
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
unset FERIMENTY_3D_BIN FERIMENTY_3D_AUTO FERIMENTY_3D_THREADS FERIMENTY_3D_AA
out="$PWD/releases/Mac/3D-$(date +%Y%m%d-%H%M%S)"
app="$out/Ferimenty.app"
mkdir -p "$out"
(cd tools/ferimenty-3d && cargo test --release --locked && cargo clippy --locked --all-targets -- -D warnings)
cargo test --locked -p ferimenty-scene -p ferimenty-app -p ferimenty-adapter-mcp -p ferimenty-render-plan -p ferimenty-adapter-ffmpeg --lib
cargo test --locked -p ferimenty --test scene3d
bash deploy/macos/build-app.sh --out "$app"
engine="$app/Contents/Resources/ferimenty-3d"
cmp "$engine" "$CARGO_TARGET_DIR/release/ferimenty-3d"
"$engine" check < tools/ferimenty-3d/examples/classic.json
bytes=$("$engine" rgb24 - 320 568 30 3 < tools/ferimenty-3d/examples/classic.json | wc -c)
test "$bytes" -eq 1635840
bash deploy/macos/smoke-app.sh "$app" --render
FERIMENTY_3D_BIN="$engine" cargo test --locked -p ferimenty --test scene3d end_to_end_real_engine_horizontal_and_vertical -- --ignored
```

Comprobar también el lanzamiento normal sin variables de desarrollo. [compose.rs](../crates/ferimenty/src/compose.rs) resuelve el binario junto al núcleo. El smoke general y la prueba con motor real cubren cosas distintas. En Windows compilar el ejecutable nativo y repetir las pruebas con tuberías binarias, rutas con espacios y cancelación. El binario arm64 solo corresponde a Mac.

## 2. Integrar RGB24 en la aplicación

**Estado al 27 de diciembre de 2026: puntos 1 a 6 integrados en el árbol; el 7 pendiente.** Las tomas 3D van del motor a FFmpeg por tubería si el motor supera una prueba de un cuadro de 16 × 16. `[capture] frames_3d = "jpeg"` fuerza la ruta anterior. Siguen en JPEG el HTML animado, la previsualización, la revisión, los motores antiguos y las exportaciones con varios formatos a la vez (así el motor renderiza una sola vez). El texto que sigue describe el diseño pedido; «Flujo existente» es el anterior al cambio.

**Flujo existente.** [assemble.rs](../crates/ferimenty-app/src/stages/assemble.rs) prepara los documentos, calcula tiempos y comprueba la caché. [capture_3d](../crates/ferimenty-adapter-capture-chromium/src/motion.rs) pide JPEG al motor. [clip_argv](../crates/ferimenty-render-plan/src/argv.rs) lee `f%05d.jpg` y el WAV. [FfmpegAssembler](../crates/ferimenty-adapter-ffmpeg/src/lib.rs) almacena los MOV en `.clips`, concatena y aplica subtítulos por parte. Cambiar solo el comando de captura rompería el contrato de archivos que espera FFmpeg.

**Primera integración recomendada, por clip.** Mantiene reanudación y permite volver al flujo anterior. Elimina JPEG intermedios de las tomas 3D. Sigue habiendo una etapa final de composición.

1. Conservar `prepare_motion`, `scene3d::for_assembly`, las marcas de voz, la validación de planos y revisión, `require_3d`, la reserva y `finish_3d`. Calcular una única cantidad de cuadros por toma y comprobar que coincide con la que usa el ensamblador. Respetar resolución, fps, ritmo y límites. Para una toma 3D exigida, un error de motor debe ser visible. Evitar sustituirla en silencio por una imagen fija.
2. Extender [los puertos](../crates/ferimenty-ports/src/out.rs) con una fuente de fotogramas por índice de clip y una capacidad explícita de lectura RGB. Mantener la ejecución de procesos en adaptadores. Conectar el productor desde la composición. Conservar los JPEG para previsualización, revisión, HTML y motores antiguos. Decidir la ruta antes de consultar `clip_is_cached`. El plan usado para consultar y el usado para ensamblar deben coincidir.
3. En `capture_motion` omitir la escritura JPEG solo para clips RGB aceptados. En el bucle de caché del ensamblador iniciar el productor únicamente ante un fallo de caché. Invocar `ferimenty-3d rgb24 - W H FPS N` sin shell. Escribir el JSON validado por stdin y cerrarlo. Stdout es binario RGB de 8 bits sin cabecera. Entregar exactamente `W × H × 3 × N` bytes, calculados con enteros de 64 bits y multiplicación comprobada. A 1080 × 1920 son 6 220 800 bytes por cuadro. No acumular la toma en RAM.
4. En `clip_argv` añadir una variante de entrada de movimiento con `-f rawvideo -pixel_format rgb24 -video_size WxH -framerate FPS -i pipe:0`. Mantener el WAV como segunda entrada, los filtros de movimiento, tempo, remuestreo, duración y códecs existentes. Evitar `stillimage` y una segunda cámara. Preservar los efectos, la marca de agua, ASS, subtítulos opcionales y división por partes de la app. No copiar el audio del MP4 de prueba en producción.
5. Bombear con contrapresión y memoria acotada. Consumir stderr de ambos procesos en paralelo, limitar el registro y contar cuadros para progreso y detección de inmovilidad. No tomar diferencias de bytes como certificación narrativa. Ante cancelación, error, salida truncada o cierre prematuro, cerrar tuberías, detener y esperar ambos procesos, retirar temporales y liberar la reserva según el resultado. Validar bytes y ambos códigos de salida antes de publicar el MOV por renombrado. No aceptar un archivo parcial como acierto.
6. Versionar la clave `motion_tag` para diferenciar JPEG de RGB, manteniendo contenido efectivo, AA, tamaño, fps, cuadros, audio y efectos en la identidad del clip. El número de hilos no cambia los píxeles. Conservar los aciertos válidos y la limpieza por trabajo. Evitar multiplicar procesos por los seis trabajadores internos. Usar `FERIMENTY_3D_THREADS=1` como control al medir.
7. Si se busca reproducir la **única codificación** del ensayo, evaluar aparte una ruta para exportaciones completas compatibles. Debe producir audio y tiempos desde el plan, resolver reanudación, subtítulos y partes, y conservar el camino por clips ante ediciones o proyectos mixtos. El script local necesita archivos previos y carece de estas garantías.

## 3. Aceptación y vuelta atrás

- Verificar con un proyecto de prueba y MCP nuevo que «estilo Roblox» propone `classic`, se conserva la variación del personaje y una edición invalida la revisión. Probar también un proyecto 2D, uno mixto, v3 con voz, narración, diálogo, planos sin protagonistas y una escena antigua.
- Medir la misma secuencia con caché fría, caliente y después de editar una toma. Confirmar que en caliente no arranca el motor para clips reutilizables. Registrar perfil, versión, tiempos por etapa, memoria y espacio temporal. Comparar píxeles antes de codificar para optimizaciones internas. Una secuencia JPEG y una RGB pueden diferir por la compresión JPEG.
- Probar tubo cortado, cancelación, disco lleno simulado y motor sin RGB. Verificar que no se publica una salida parcial ni se cobra dos veces al reintentar. Comprobar que funcionan las otras rutas al desactivar RGB.
- Usar FFprobe y decodificación completa con `ffmpeg -v error -xerror -i archivo.mp4 -map 0:v -map 0:a -f null -`. Revisar visualmente acción, continuidad y sincronía. Para la referencia de la gallina exigir 5400 cuadros y 180 s en ambas pistas. Otros proyectos se validan contra su propio plan.
- Antes de instalar conservar el paquete anterior. Usar [install-app.sh](../deploy/macos/install-app.sh) en la entrega aprobada. Las sesiones antiguas siguen con el código anterior hasta reiniciar la app y reconectar MCP. Para revertir, desactivar la ruta experimental si se incorporó o restaurar el paquete previo por el mismo instalador, sin modificar proyectos. Registrar resultados y pendientes en [continuidad](continuidad.md).
