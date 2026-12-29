# Videos 3D: qué mejoró, qué falta y cómo bajar los tiempos

Fecha: 2026-12-28. Versión instalada ese día en `/Applications/Ferimenty.app`.

## Codificación por clip, geometría compartida y edición parcial

En fuentes el 28 de diciembre. Pendiente de empaquetar.

- **Exportación.** Si hay entrada RGB24 y se usan las fuentes predeterminadas, el plan integra subtítulos y marca durante la codificación H.264 de cada clip, también en montajes mixtos. FFmpeg une el video con copia directa y prepara el audio AAC. Se mantienen la resolución, los fps y el CRF 16 del clip. La pista ASS global sigue disponible para auditoría. Cambiar texto invalida la caché del clip afectado y cambiar la marca afecta a todos los clips que la llevan. Una corrección de subtítulos en un clip ya codificado puede requerir volver a renderizar sus imágenes. La ruta convencional sigue disponible para proyectos sin RGB o con directorio de fuentes personalizado.
- **Motor v2.** Calcula una vez las transformaciones y sólidos estáticos y las poses fijas elegibles. Conserva el orden de dibujo. La cámara y los elementos animados siguen evaluándose por fotograma, incluidos descendientes de padres móviles, física, gestos y habla. El motor aún copia los sólidos al preparar cada fotograma.
- **MCP.** El agente puede seguir enviando documentos completos o [editar por ruta o identificador](direccion-agentes-3d.md#corregir-un-detalle-sin-reenviar-la-escena). Ahorra texto enviado en correcciones puntuales. Ferimenty vuelve a expandir y validar la escena completa. Hay que revisar la nueva actuación antes de aprobarla.

[Pruebas cortas y comandos](continuidad.md#codificación-por-clip-geometría-y-edición-parcial--2026-12-28) · [Integración](integracion-3d-agentes.md#montaje-rgb-y-edición-parcial). Falta medir el tiempo total y el tamaño de salida en un proyecto real.

## Vistas previas y renderizado progresivo

Implementado en fuentes el 28 de diciembre. Pendiente de empaquetar. El agente sigue entregando, revisando y aprobando por lotes. Puede aprobar una tanda ya revisada y continuar dirigiendo las siguientes sin esperar ni hacer consultas adicionales.

- **Vistas previas.** Ferimenty conserva secuencias completas en memoria hasta 32 MiB de fotogramas o 128 entradas por instancia. Descarta primero las menos usadas recientemente. Repetir la misma consulta dentro de esa instancia evita capturar de nuevo. La respuesta indica `preview_cache_hit` por escena. La app vuelve a verificar la vigencia del proyecto y a calcular informe y comprobante. Reiniciar el servicio vacía esta caché.
- **Clips.** Al aprobar escenas con actuación de un proyecto Animado 3D con voz completa, `background_queued` indica cuántas se añadieron a la cola, hasta 128 pendientes. Un único trabajador por instancia vuelve a comprobar la aprobación, el documento, la voz y la disponibilidad de cupo. Si hay RGB24 y un ensamblador compatible, prepara un clip a la vez en la caché de montaje. Los archivos completos sobreviven al reinicio. La cola en memoria se pierde al cerrar.
- **Prioridad.** Una solicitud de recursos en primer plano de la misma instancia puede interrumpir la codificación. Hay un reintento tras 500 ms si se interrumpe o el recurso está ocupado. Si falta un clip o cambia su clave, el ensamblado normal lo procesa. Se conservan las comprobaciones de revisión y las reservas de cupo al ensamblar. El precálculo usa el mismo texto local que el montaje.
- **Alcance.** Las pruebas cortas comprobaron reutilización y prioridad. En un segundo de señal RGB sintética a 64 × 64 con FFmpeg real coincidieron audio y video decodificados con y sin precálculo. Falta medir el ahorro en una historia completa y la presión de memoria en la app empaquetada. [Evidencia y comandos](continuidad.md#caché-de-vistas-previas-y-renderizado-progresivo--2026-12-28).

## Imagen del editor y comprobación de escenas compartidas

Cambios del 28 de diciembre pendientes de empaquetar. Con un motor compatible, cada imagen del editor calcula únicamente el segundo cuadro de la secuencia original de tres. La vista de revisión conserva nueve muestras para las escenas con actuación. El video conserva su configuración.

| Prueba local del motor, 144 × 256 | RGB de tres cuadros | Imagen individual |
|---|---:|---:|
| Mediana de tiempo transcurrido | 24,36 ms | 17,60 ms |
| Mediana de CPU del proceso hijo | 56,91 ms | 16,35 ms |
| Bytes por la tubería | 331 776 | 110 592 |

[Medición](../pruebas/rendimiento-editor-3d/compara.log) con el motor real de depuración en Mac arm64. Se alternó el orden de los procesos y se descartó el primer par para la mediana. Los cinco pares coincidieron byte por byte. La medición incluye arranque y salida RGB. Quedan fuera la detección inicial de capacidades, el PNG, el editor y la exportación. La diferencia relativa de esta muestra pequeña no predice el ahorro a resolución de producción.

Cada consulta comprueba una vez la versión de cada diseño compartido y la contrasta con la versión guardada de cada escena. La siguiente consulta vuelve a leer los diseños. Se reutiliza el comprobante de revisión leído con la escena. En lotes, reuse toma prestado el documento de origen y las escenas sin diálogo evitan mantener un segundo documento completo para voz. La caché de vistas previas ya se incorporó en fuentes. Queda medir el resultado en proyectos reales. [Integración](integracion-3d-agentes.md#próxima-compilación-de-ferimenty).

## Dirección reutilizable en fuentes

La [guía de dirección](direccion-agentes-3d.md) se incluye en el recurso v2 existente. El flujo mantiene la entrega por lotes sin añadir peticiones ni planes obligatorios. La auditoría distingue la cámara, las piezas animadas y el decorado de las acciones declaradas para cada sujeto. Busca reducir correcciones innecesarias. El ahorro de tiempo y la calidad narrativa en proyectos nuevos siguen sin medirse. El proyecto histórico de abajo se conserva como evidencia de una ejecución.

## Proyecto de Claude · En mi pueblo, la comida pelea

[Registro extraído en modo lectura](../pruebas/claude-direccion/resumen.json). El MP4 dura 120 s, tiene 25 escenas y 59 planos declarados. En 16 escenas el primer plano lleva peso 0,02. Varias usan el inicio para colocar objetos. Ese peso es relativo a los demás planos. El montaje se hizo con la versión anterior.

Entre el primer y el último evento transcurrieron 64 min 46 s. El estado registra 2 min 7 s de voz, 27 min 31 s de escenas, incluidos 17 min 22 s de dos trabajos fallidos por conflicto de versión, y 4 min 32 s de montaje. Hubo también un intento de montaje rechazado por falta de revisión. Los intervalos restantes no permiten separar escritura, espera, revisión e intervención humana. No hay conteo histórico de llamadas MCP en este proyecto. Los 35 minutos del informe previo no se pueden atribuir íntegramente a trabajos de escenas.

En 55–56 s, Mateo reacciona pero la tapa no lo protege. En b13 el nodo lid sale de Y −3 y alcanza Y −0,4 al final del último plano. El motor actual [rechazó el arranque fugaz](../pruebas/claude-direccion/tapa.log). En una copia con las posiciones del arranque trasladadas al estado inicial, [detectó la entrada tardía](../pruebas/claude-direccion/tapa-inicio.log). En 82–86 s aparece la familia, pero el abrazo se lee débilmente. Se contrastaron imágenes, documentos de escena y marcas de subtítulos, sin valoración auditiva.

### Cambios posteriores en fuentes

Las hojas por lote conservan la relación entre palabras, cuadros y nodos animados. La auditoría de proyectos 3D omite las lecturas y advertencias de arte 2D heredado. El esquema extenso de historias v3 se consulta en ferimenty://playbook/3d-v3. [Ejemplo del recurso principal](../tools/ferimenty-3d/examples/biblioteca/regalo-vivo.json) y [seis cuadros](../pruebas/claude-direccion/planos.jpg). El informe de revisión no demuestra correspondencia semántica. Queda medir los tiempos en un proyecto nuevo.

## Revisión en fuentes del 28 de diciembre

El informe de la versión instalada sigue debajo. Los cambios de esta revisión están pendientes de empaquetar.

- La entrega por lote carga la biblioteca una vez. En escenas sin diseños locales se usa prestada. Los modelos humanos se deserializan una vez por proceso. La vista previa individual y la lectura de una escena previa con reuse comprueban los archivos de esa escena sin leer los demás. Se conservan las comprobaciones de vigencia. Las acciones dirigidas a alguien consultan sus claves sin copiar las geometrías de todo el reparto.
- En la entrega individual o por lotes se estiman tres instantes por plano. Hay avisos si la cara del sujeto sale del cuadro, si la zona de subtítulos puede cubrir la cara u objeto focal o si en vertical la acción queda arriba. Para identificar al sujeto usa focus. Las cajas proyectadas no prueban visibilidad exacta ni detectan obstáculos.
- [hold, give y pour](biblioteca-3d.md#objetos-en-la-mano-y-dirección-de-la-acción) funcionan para actores de bloques y diseños con brazos. El agarre y la auditoría comparten el cálculo de la muñeca. [Ejemplo en cinco cuadros](../pruebas/direccion-objetos/entrega.jpg). El vertido anima el recipiente y requiere una pista aparte para el líquido.

En esa revisión todavía no se había incorporado el render en segundo plano. En el próximo video real comparar tiempos de entrega, vistas previas y rondas de corrección, con igual número de escenas, resolución y caché.

## Resumen de la versión instalada

- Un video 3D de 2 minutos tardó **67 min** con la versión anterior.
- Con la nueva, una historia de **22,9 s** tardó **9 min 45 s** de la primera llamada al MP4, con arreglos de código y tres compilaciones incluidos.
- Para 2 minutos se estiman **de 10 a 20 min**. No está medido. La app pone unos 7 min; el resto es lo que tarde la IA en escribir y corregir.

## Qué mejoró

### Tiempo

| Antes | Ahora |
|---|---|
| Pedía imágenes 2D de respaldo aunque todo fuera 3D (unos 35 de los 67 min) | Un proyecto 3D no las pide |
| La app abierta guardaba el proyecto al consultarlo y provocaba conflictos con la IA | Consultar ya no escribe |
| Las escenas se podían atender una por una | Entrega, vista previa y aprobación por lotes |
| La IA preguntaba muchas veces si ya había terminado | `get_job` espera hasta 50 s por llamada |
| No se sabía en qué se iba el tiempo | `get_project_status` da segundos por etapa y número de llamadas |

### Herramientas para la IA

- `design_3d`: crea sus propios personajes, objetos y escenarios, y recibe una hoja para revisarlos.
- Formas nuevas: cuña, cono, domo, media esfera y tubo curvo.
- `glow`: piezas que dan luz (sol, lámparas, fuego, ventanas).
- Encuadre automático de varios personajes con espacio para subtítulos.
- Colocación relativa: cerca de, a la izquierda de, mirando a.
- Los objetos sin brazos ni piernas ya tienen hoja de revisión. También se corrigieron tamaños de cápsulas, colores heredados y caras despegadas.

### Voz y reproductor

- Ritmo 1.15x, que ya no se frena para cuadrar la duración.
- Recorte de silencios: en un proyecto de prueba la voz pasó de 122,6 a 114,2 s.
- Flechas y `< >` saltan 5 s. Pantalla completa permitida.

## Tiempos medidos

| Etapa | Historia de 22,9 s (5 escenas) | Proyecto de unos 2 min (25 escenas) |
|---|---|---|
| Voz | 32 s | 127 s |
| Entregar escenas | 0,4 s | 2,2 s |
| Vista previa | 0,8 s | 5,8 s |
| Aprobar | 0,3 s | 4,4 s |
| Montaje | 41 s | 273 s |
| **Total de la app** | **unos 75 s** | **unos 6 min 53 s** |

La segunda columna junta mediciones separadas de un proyecto existente: voz y montaje salen de su registro anterior, y lo demás se midió en una copia con un build sin optimizar. No es un video hecho de principio a fin.

**Dónde se va el tiempo:** en la app, el montaje es cerca del 66 % y la voz el 31 %. En el total estimado, más o menos la mitad o más es la IA escribiendo y corrigiendo.

## Propuestas originales para bajar los tiempos

En orden de prioridad. Las ganancias que no dicen «medido» son hipótesis.

1. **Medir un video real de 2 min con la IA del usuario.** Sin ese dato no se sabe si la meta de 15 min se cumple. Hay que separar tiempo de app, tiempo de la IA y número de correcciones.
2. **Menos rondas de corrección.** La prueba necesitó 4 rondas de diseño y 3 de escenas; parte fue por defectos de la app ya corregidos. Ayudaría avisar antes de la vista previa de:
   - subtítulo encima de un objeto importante;
   - personaje cortado en un acercamiento;
   - demasiado suelo vacío en vertical.
3. **Menos texto por escena.** En la versión instalada, sostener, dar o verter se anima a mano, calculando la mano cuadro por cuadro. Acciones como `hold`, `give` y `pour` ahorrarían buena parte de esa escritura y evitarían objetos separados de la mano. La animación a mano seguiría disponible.
4. **Adelantar el render de las escenas aprobadas.** Ya implementado en fuentes para clips RGB24. Falta medir la competencia por recursos en una Mac de 8 GB.
5. **Codificar una sola vez.** Implementado en fuentes por clip en la ruta RGB. La unión final copia la pista de video y conserva la reutilización por clip.
6. **Biblioteca personal entre proyectos.** Reutilizar personajes y escenarios propios evitaría rediseñarlos en cada video.
7. **Vista previa a elección.** Poder pedir ciertos instantes o un tamaño mayor evitaría rehacer hojas completas.

Ya aprovechado: mandar los cuadros a FFmpeg sin JPEG intermedio bajó el montaje un 11 % en frío (medido).

## Qué falta

### Calidad visual

- Suelo vacío bajo los subtítulos en planos abiertos verticales.
- Subtítulos sobre objetos en algunos acercamientos.
- El halo de una luz todavía puede aparecer o desaparecer de golpe si un objeto tapa su centro.
- El escenario de ejemplo del faro sale cortado en 16:9.

### Duración

- El cálculo de palabras por segundo (2,7) no se ajustó al ritmo nuevo. Los videos pueden salir cerca de un 9 % más cortos que lo pedido.

### Pruebas y código

- Pasan las de escenas, app, MCP, motor, arquitectura y la app empaquetada.
- No se corrió la suite completa del proyecto después de estos cambios.
- Clippy estricto falla por 5 avisos de estilo en `ferimenty-render-plan`; hay 9 avisos más en `ferimenty-app`.
- Nada de esto tiene commit. Hay respaldo en `releases/Mac/Respaldos/20261228-antes-herramientas-3d/`.

### Antes de vender

- Clave de licencias de producción.
- Contador del cupo 3D en servidor; hoy es local.
- Probar en Windows y web.
- Renovar la licencia de prueba de esta Mac antes del 2027-01-30.

## Próxima medición

Registrar el siguiente video real desde la primera llamada hasta el MP4. Separar latencia del agente, segundos de la app y número de correcciones. La estimación de 10 a 20 minutos sigue sin validación de extremo a extremo.

[Integración](integracion-3d-agentes.md) · [Continuidad](continuidad.md)
