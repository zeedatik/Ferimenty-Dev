# Actuación 3D por escena

[Acción inicial, encuadre por sujeto y descubrimientos · El helado fugitivo](descubrimiento-3d.md)

[Dirección por palabra y apoyo de pies · Entrega exprés](direccion-vertical.md)

[Movimiento natural, anticipación y entorno · Ensayo de Rayo](movimiento-natural-3d.md)

[Encuadre, desplazamiento y contacto en 3D](puesta-escena-3d.md) · [Ensayo autónomo de Rayo](../pruebas/agente-escena/README.md)

[Dirección 3D por palabra, continuidad, revisión MCP y piloto de la palanca](direccion-palanca.md)

Para escenas con varios protagonistas o proporciones de bloques, usar `submit_scene_3d` con el [esquema v2](../tools/ferimenty-3d/story.schema.json) y [el ejemplo de la mochila](../tools/ferimenty-3d/examples/backpack.json). El motor conserva nodos jerárquicos, mallas y cámara. El campo opcional `performance` añade hasta 48 pistas independientes, cada una con un id único, color hexadecimal y una de cuatro formas.

| kind | Comportamiento |
| --- | --- |
| block | Cabeza de cilindro redondeado, torso prismático, dos brazos rectos y piernas separadas. La raíz son los pies. skin, hair y legs son colores opcionales. |
| bird | Pájaro con alas y cabeza móviles. La raíz es el centro del cuerpo. |
| egg | Ovoide con traslación, escala y rotación. |
| custom | Grupo de 1 a 24 piezas. Usar también parts para añadir accesorios a las otras formas. |

Cada pista lleva de 1 a 64 claves `[t,x,y,z,escala,yaw,roll,brazo_izq,brazo_der,pierna_izq,pierna_der,inclinacion_cabeza]`. El tiempo va de 0 a 1 sobre el clip entero. Los ángulos en grados son opcionales y comienzan en cero. Al cambiar de clave, repetir los ángulos que se quieran conservar. Escala cero oculta el objeto. Se interpola entre claves y se sostiene la primera y la última fuera del intervalo. Los accesorios usan shape, color, at, size y opcionalmente anchor head, left o right. En block los brazos giran desde los hombros. Las posiciones son coordenadas del mundo, con Y arriba. El suelo está en −1,05.

## Estilo Roblox y modelos reutilizables

Pasar la petición original a `get_video_options.idea`. Con 3D disponible, «estilo Roblox» propone animación 3D y entrega una pista en `readiness.three_d.starter`. Al crear el proyecto conservar `style_description` y elegir `animation=3d` si se confirmó. La aplicación también reconoce la indicación en el texto inicial. La detección usa expresiones concretas, no interpreta todas las paráfrasis. Mencionar la historia de Roblox como tema no activa por sí solo este estilo.

Usar [la escena mínima](../tools/ferimenty-3d/examples/classic.json) y el [catálogo](../crates/ferimenty-scene/src/models_3d.json). La pista necesita id, model y keys. Las variantes classic, student, pilot, chef, scientist y athlete comparten una geometría fija. hen y egg son modelos adicionales. Cada pista puede sobrescribir color, legs, skin, hair y parts. parts sustituye la lista completa. La app expande los valores al recibirlos y guarda la copia en la escena. Para mantener continuidad, repetir la misma ficha por id, cambiar solo keys y conservar el decorado cuando se vuelve al mismo lugar. El LLM dirige el fondo con nodes, luces y cámara a partir del guion. En un plano sin reparto indicar en movers solo objetos, ambiente o cámara. La validación de movimiento no juzga la coherencia del fondo.

## Actuación de rostro y diálogo en v2

[Ejemplo breve para cualquier agente](../tools/ferimenty-3d/examples/expressive.json) · [Comparativa](../releases/Mac/Nico-Lia-comparativa.mp4) · [Evidencia](../pruebas/3d-actuacion/README.md)

Para primeros planos usar `model: "actor"` o añadir `face` a cualquier bloque. El cuerpo y los anclajes se conservan. Sin face, los documentos clásicos mantienen su gesto original. El modelo actor trae una expresión calmada. La nueva guía MCP propone una pista classic con claves faciales editables. Adaptar siempre la reacción y el momento al guion.

```json
{"id":"Lia","model":"actor","keys":[[0,0,-1.05,0,1],[1,0,-1.05,0,1,0,0,15,30]],"face":[{"at":0,"mood":"happy"},{"at":0.43,"mood":"skeptical","look":0.6},{"at":0.46,"mood":"skeptical","blink":1},{"at":0.49,"mood":"surprised","nod":-0.4},{"at":1,"mood":"worried"}]}
```

- Entre 1 y 32 claves con tiempos crecientes normalizados de 0 a 1. Usar calm, happy, worried, surprised, angry o skeptical. look orienta ojos y cabeza y nod inclina la cabeza, ambos de −1 a 1. blink va de 0 a 1. Los controles omitidos valen cero. Para un parpadeo breve colocar claves de apertura a ambos lados. Ajustar la separación a la duración de la toma.
- En diálogo, marcar `dialogue: true` solo en el hablante. Usar su nombre real de guion como id o bind. La app comprueba la etiqueta de voz o el personaje único con voz propia en modo personajes. Sin identificación o en narración se conserva la reacción sin articular la voz. Dividir las réplicas de distintos personajes en tomas.
- No enviar speech por MCP. La app lo deriva de la voz durante entrega, previsualización y ensamblado. Aprovecha marcas IPA válidas de `assets/3d/<beat>.phones.json` con el hash del audio correspondiente. Sin ellas usa la curva estimada. Si cambia el resultado repetir la revisión. Respetar 64 KiB incluyendo la curva. Para CLI se permite speech directamente dentro de la pista con dialogue y face.
- Un cambio de emoción o de mirada pronunciado puede justificar una reacción. Un parpadeo solo no basta. Si el plan pide una acción física debe moverse el cuerpo u objeto. Alternar plano compartido, detalle del hablante y reacción del oyente, sin perder el contacto visual.

## Rendimiento

El motor calcula hasta seis cuadros simultáneos con salida ordenada, limitado por CPU y tamaño de imagen incluido el sobremuestreo. `FERIMENTY_3D_THREADS=1` permite medir en serie o evitar exceso de hilos si otro programa ya paraleliza tomas. [Mediciones y comandos](../pruebas/3d-bases/README.md).

## Flujo para agentes

1. Convertir la referencia en proporciones y fichas de color. Usar los mismos identificadores y accesorios al volver a cada personaje. El motor fija las proporciones de block. No analiza imágenes por sí mismo.
2. Planear cada acción en `plan_scene_motion` con los nombres correctos. No reutilizar el protagonista como responsable de lo que otro hace. Definir objeto, posición inicial, contacto y cambio visible al final. Mantener el respaldo 2D que pide el editor.
3. Entregar una escena v2 con un nodo de escenario como mínimo. Hacer coincidir id o bind con el nombre piece del plan. La [auditoría](../crates/ferimenty-app/src/scene3d_audit.rs) contrasta los movimientos de personajes y objetos con los cambios numéricos de sus pistas. El ambiente se revisa visualmente. Los términos de estilo de bloques se leen de la descripción guardada.
4. Llamar a `preview_scene_3d`. En performance contrastar las nueve imágenes con narration, motion_plan y visibility_hints. Si un objeto tapa la cara, un contacto no se ve o se mueve el actor equivocado, corregir y repetir. Si coinciden, reenviar el documento mediante `submit_scene_3d` añadiendo el campo raíz `reviewed` con el valor exacto de `review_token`. El núcleo retira este campo antes de enviar JSON al motor. No incluirlo al usar la CLI.
5. Ensamblar después de revisar las tomas. El núcleo compara el documento, texto, plan, tamaño y criterio de bloques con la revisión. Las pistas idénticas en tres tomas se rechazan. En historias v3 de seis o más tomas, se rechaza el patrón de avance cero en todas y al menos dos tercios con ambos gestos automáticos. El modo v3 sigue siendo útil para la actuación automática de dos personajes con articulación facial.

Estas comprobaciones detectan discrepancias concretas. Un gesto equivocado también puede cambiar coordenadas. El token acredita la previsualización y la confirmación del agente, sin determinar la intención semántica. Las advertencias de ilustración 2D conservan su significado separado. Las pistas v2 tienen rostro simple fijo y no heredan la articulación de voz v3.

En proyectos marcados como 3D con los audios completos el núcleo ajusta el ritmo al objetivo si la variación relativa es como máximo 8 % y el ritmo real queda entre 0,8 y 1,3. Fuera de ese margen se conserva el ritmo solicitado. Revisar siempre la duración resultante.

## Validación en Mac arm64

[Video de tres minutos](../releases/Mac/Ferimenty-Gallina-v2.mp4) · [Escenas editables](../releases/Mac/Direccion-3D/Gallina-30-tomas.zip) · [Evidencia](../pruebas/3d-direccion/README-gallina.md).

El MP4 anterior se generó con la CLI del motor y FFmpeg. La compilación del catálogo (paquete ya borrado) se instaló en /Applications. Reiniciar las sesiones previas de la app y el servidor MCP para cargar el núcleo nuevo.
