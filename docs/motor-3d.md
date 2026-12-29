# Motor externo Ferimenty 3D v3

[Próxima compilación · Componentes 3D, paquete Mac y verificación MCP](integracion-3d-agentes.md#próxima-compilación-de-ferimenty)

[Actuación facial v2 y diálogo](direccion-3d.md#actuación-de-rostro-y-diálogo-en-v2) · [Pruebas de Nico y Lía](../pruebas/3d-actuacion/README.md)

[Próxima compilación 3D en Mac y conexión de RGB24 con el ensamblador](relevo-3d-1080p.md)

[Dirección por escena, anatomía de bloques y revisión de movimiento](direccion-3d.md) · [Video de la gallina](../releases/Mac/Ferimenty-Gallina-v2.mp4)

[Integración con la app, estado de la pausa y pasos para el siguiente agente](integracion-3d-agentes.md)

## Salida directa RGB24

Para exportar varias escenas con un único codificador, `ferimenty-3d rgb24 - 1080 1920 30 180` lee un documento de stdin y emite 180 cuadros consecutivos en stdout. Son 3 bytes RGB por píxel, sin cabecera ni JSON final. Los errores salen por stderr. Respetar el orden y las mismas dimensiones y fps al concatenar las tomas. Comprobar el código de salida de cada proceso. Los modos frames y video siguen disponibles. Esta ruta se usa en la [prueba completa de la gallina](../pruebas/gallina-1080/README.md). El ensamblado normal de la app conserva la caché JPEG.

Ejemplo en el directorio del motor con el ejecutable en PATH y FFmpeg disponible.

```sh
set -o pipefail
ferimenty-3d rgb24 - 1080 1920 30 180 < examples/classic.json | \
  ffmpeg -n -f rawvideo -pixel_format rgb24 -video_size 1080x1920 -framerate 30 -i pipe:0 \
  -c:v libx264 -crf 16 -preset veryfast -pix_fmt yuv420p classic.mp4
```

## Narración y diálogo

En el [contrato v3](../tools/ferimenty-3d/script.schema.json), `beats` conserva el texto y `actions` permite una indicación escénica por frase. Una indicación no vacía sustituye al texto para calcular movimiento, sujeto y utilería. Se recomienda nombrar al actor y el objeto. Una cadena vacía recupera la interpretación del texto. En la captura automática el núcleo usa la acción de dirección disponible, hasta 140 caracteres, si el documento cabe en 64 KiB.

```json
{"v":3,"cast":["Max","Lía"],"beats":["Mi hermana tenía otros planes."],"actions":["Lía saluda a Max."],"voice_role":"narration"}
```

`narration` descarta la curva aunque llegue una por error. `dialogue` exige `speech.speaker` e indica que solo ese actor articula. En el [ejemplo hablado](../tools/ferimenty-3d/examples/acting.json) habla el primero y saluda el segundo. Para documentos anteriores sin `voice_role`, una curva explícita conserva la selección anterior, de lo contrario la boca queda en reposo.

En la aplicación, el modo narrador suprime las curvas en las tomas automáticas. Fuera de él, se usa un nombre del reparto seguido de dos puntos al comienzo de la frase, o en modo personajes una voz propia y un solo personaje presente identificable. En caso ambiguo no se adjunta curva. Los archivos manuales siguen usando sus instrucciones. El [video comparativo](../releases/Mac/Ferimenty-3D-relato.mp4) reproduce dos veces el mismo audio.

## Avenida, articulaciones y fonemas

El [ejemplo de avenida](../tools/ferimenty-3d/examples/avenue.json) usa `landmark: towers` en el decorado v3. Genera fachadas de alturas distintas, cornisas, balcones con barandillas, escaparates, toldos, jardineras, faroles y acera. El motor construye la calle una vez por lugar. El campo accent cambia una fachada y el fondo. Para humanos de silueta orgánica, usar anatomy.kind human, head ball y body ball. El cabello toma el color de una pieza cuyo art empiece por cabello, pelo o hair. Mantener rasgos distintos en proporciones y accesorios.

Los modelos pueden añadir hasta 24 piezas por personaje y 64 por decorado antes de los duplicados por simetría. El máximo global de entrada sigue siendo 64 KiB. Las piezas generadas internamente se compilan en lotes de hasta 192 nodos raíz. El perfil director reserva hasta 8000 tokens para el diseño inicial cuando está habilitado el cine. El perfil compacto conserva 3200. El coste depende de cuántos elementos y píxeles se rendericen.

### Contacto con movimiento

En cada malla, `travel` es un vector XYZ de desplazamiento en el mundo durante la toma, con longitud máxima de seis unidades. En v2 con physics, las esferas responden a la velocidad relativa de cada cara. La velocidad de traslación de la malla se limita a seis unidades por segundo. Si hay movimiento, la simulación usa 480 pasos por segundo. Con collider false la geometría es decorativa.

En v3 la malla con collider true se aparta de las zonas de contacto de los actores. Para varios beats, elegir shot. El motor usa 480 intervalos por toma y cuatro pasadas por intervalo, calculadas después de aplicar la pose y el recorrido. Cada segmento de extremidad usa una sucesión de esferas y las otras piezas grandes usan su radio menor. Las piezas pequeñas y los detalles finos pueden atravesar una cara. Para que rebote la malla usar `rebound` entre 0 y 1, por ejemplo 0,72. Con cero se conserva la trayectoria dirigida y se corrige la penetración. El actor conserva la acción. Quedan fuera los impulsos sobre las articulaciones, el giro de la malla y la colisión general entre dos mallas libres.

### Marcas fonéticas

El [ejemplo de voz](../tools/ferimenty-3d/examples/phones.json) usa la curva habitual a 40 Hz para la intensidad y una lista opcional `speech.phones` de hasta 1024 intervalos ordenados [inicio_ms, fin_ms, símbolo IPA]. El inicio pertenece al intervalo, el final se excluye. Las pausas explícitas sil y sp, así como huecos entre marcas, cierran la boca. El [mapa de símbolos](../tools/ferimenty-3d/src/script/acting.rs) rechaza entradas desconocidas. Si se indica duration_ms, el número de muestras debe coincidir con la duración redondeada hacia arriba a intervalos de 25 ms. Exportar la misma duración de audio y video. La narración descarta speech.

Sin marcas fonéticas el núcleo aprovecha la señal PCM y las palabras. Ajusta el final si detecta marcas proporcionales a la longitud del texto que incluyen una cola de silencio. Conserva marcas con pausas y usa fricación sostenida cerca de sibilantes. El canal de marcas explícitas lo proporciona el autor o un alineador. La voz de Ferimenty no genera una transcripción IPA certificada.

[Video de prueba](../releases/Mac/Ferimenty-3D-avenida.mp4) · [Método y mediciones](../pruebas/3d-avenida/README.md)

## Mallas y exteriores

El [ejemplo de rampa](../tools/ferimenty-3d/examples/mesh.json) usa el campo raíz `meshes` del [contrato v2](../tools/ferimenty-3d/story.schema.json). Un modelo puede construir un suelo inclinado con este fragmento.

```json
{"meshes":[{"vertices":[[-1,0,-1],[1,-0.5,-1],[1,-0.5,1],[-1,0,1]],"triangles":[[0,1,2],[0,2,3]],"color":"#FDBE39","collider":true}]}
```

Se mantienen los requisitos de nodes y shots. Cada malla está en coordenadas del mundo con Y hacia arriba. Los índices parten de cero. Se permiten hasta ocho mallas, entre 3 y 1024 vértices por malla dentro de ±12 y 1024 caras en total, siempre dentro de 64 KiB. El motor rechaza caras degeneradas e índices inválidos. Cada superficie es de doble cara y mantiene sus aberturas. Con `collider` activo participa en physics sin añadirla a walls. Un árbol de cajas descarta ramas lejanas antes de buscar el punto más próximo de caras, bordes y vértices. Por omisión las mallas en v2 permanecen en su posición. Un desplazamiento travel activa la traslación. No se calcula el interior de un volumen cerrado.

Las caras se proyectan con profundidad interpolada y participan en sombras y reflejos del suelo. En v2 y v3, `"effects":{"outdoors":true}` añade nubes procedimentales, claridad hacia la luz y tres planos de relieve con bruma. Si se omite, se activa en guiones v3 detectados como bosque. Usar false para desactivarlo. [Pruebas y comparación](../pruebas/3d-mallas/README.md).

En diálogo, la curva a 40 Hz aprovecha las marcas por palabra y la energía relativa de diferencias de muestras PCM para ajustar fricativas. El modelo agrupa ll, rr y ch, y anticipa el redondeo de o y u respetando cierres. Sin PCM válido conserva la temporización por palabras. La alineación es una estimación fonética del español.

## Colisiones y articulación

En v2, [impact.json](../tools/ferimenty-3d/examples/impact.json) ilustra el objeto opcional `physics`. Define `seconds` de 0,1 a 30, hasta 16 entradas de `balls` con id, velocity XYZ de módulo máximo 12 y bounce de 0 a 1. Cada cuerpo es una esfera de radio efectivo de 0,06 a 2. La lista `walls` admite hasta 32 [obstáculos rotados](../tools/ferimenty-3d/examples/ramp.json). Box, brick y rounded admiten semiejes distintos, con bisel físico basado en el menor. Cylinder requiere X y Z iguales. Ball, capsule, barrel y torus requieren escala uniforme. El aro conserva el hueco central. Los cuerpos deben ser raíces distintas sin acciones propias. El motor simula gravedad sobre Y, suelo a −1,05 y masas proporcionales al volumen. Precálculo a 240 pasos por segundo con cuatro iteraciones de contacto y velocidad limitada. Sin giro dinámico ni detección continua. Para duración real, usar 90 fotogramas a 30 fps en el ejemplo de tres segundos.

La actuación v3 añade ojos con iris y pupila, ropa, cabello por capas y dedos con postura de agarre. Los humanos y bípedos sitúan las palmas de radio 0,098 a 0,272 del centro de la pelota de radio 0,174. El motor usa cinemática para la entrega. La [ficha de pruebas](../pruebas/3d-contacto/README.md) describe el alcance de la física y las doce técnicas gráficas.

## Actuación, iluminación y materiales

[Pruebas reproducibles](../pruebas/3d-calidad/README.md) · [Diálogo v3](../tools/ferimenty-3d/examples/acting.json) · [Escena húmeda v2](../tools/ferimenty-3d/examples/materials.json)

En v2 y v3 se puede añadir al documento raíz el siguiente fragmento de configuración.

```json
{
  "lighting":"moon",
  "effects":{
    "floor":"wet",
    "fog":26,
    "filmic":true,
    "materials":{"#141723":"rubber","#D73C41":"paint","#FFDD81":"lamp","#329853":"leaf","#88909A":"stone"}
  }
}
```

- `lighting` acepta auto, studio, sunset y moon. Luz principal en el mundo, relleno hemisférico, borde rasante, oclusión local por diferencias de profundidad y sombras suaves proyectadas sobre el suelo. A partir de 144 píxeles en el eje menor se calcula un mapa de profundidad de la luz principal para sombras entre sólidos. Hasta seis lámparas aportan luz local con atenuación por distancia al cuadrado suavizada. Estas luces puntuales no proyectan sus propias sombras.
- `materials` admite hasta 32 colores distintos. El color base compartido selecciona el acabado en toda la escena. Reservar colores separados para piezas con acabados distintos. Los mapas de normal y rugosidad se calculan a partir de ruido en coordenadas locales. Stone y rubber dan más relieve, paint más brillo, leaf aproxima transmisión de luz y lamp emite un halo local. Plain mantiene el acabado base. No se cargan mapas UV externos.
- `floor` admite plain, asphalt, wet y water. El pavimento usa ruido estable en el mundo. Wet y water vuelven a dibujar la geometría reflejada en el plano de suelo y añaden coste de CPU y memoria. Solo water dibuja cáusticas animadas. El suelo especial reemplaza el dibujo del camino. `fog` de 0 a 100 aplica extinción aproximada según profundidad. `filmic` usa una curva ajustada de tipo ACES sobre la imagen RGB. No implementa el flujo ACES de producción, transporte volumétrico ni dispersión física bajo la superficie.
- `FERIMENTY_3D_AA=2` calcula cuatro muestras por píxel hasta 2.073.600 píxeles de salida. Con 1 se desactiva. Sin configurar, está activo en v3 hasta 518.400 píxeles. La aplicación incluye la opción en la clave de caché.
- En v3 `speech` es opcional. Cuando hay varias frases requiere `shot`. El objeto recibe `speaker` 0 o 1 y `curve` con 1 a 2400 pares de intensidad de 0 a 100 y forma de 0 a 7. En orden son cierre, extendida, redondeada, abierta, labiodental, sonrisa estrecha, redondeada estrecha y dental. Las cuatro primeras conservan los códigos anteriores. La función voice_curve_3d estima duraciones por letras españolas y optimiza las fronteras dentro de cada palabra por coste acústico y duración esperada. Para intervalos muy largos o muy cortos usa reparto ponderado. La curva web conserva cuatro formas. El motor interpola la pista a lo largo de la toma. La elección del actor por defecto solo aplica a curvas antiguas sin rol ni hablante. Un solo hablante por toma. Los movimientos de cámara dirigidos conservan prioridad.
- En el núcleo actualizado con `FERIMENTY_3D_AUTO=1`, la aplicación obtiene la curva a 40 Hz del WAV PCM16 y los tiempos de palabra. Si falta PCM compatible usa tiempos. Si el JSON supera 64 KiB omite la pista. Se aplica la selección de hablante descrita arriba. En frases automáticas se reconocen indicios locales de asfalto, charcos, niebla e inmersión. Los archivos explícitos se respetan tal como se entregan. El modelo puede usar solo el guion o especificar materiales y actuación en JSON. Se necesita el núcleo actualizado junto al motor para recibir la curva automática.

## Cámara y gestos en v2

Cada entrada de `shots` admite `camera_from` para iniciar un movimiento hacia `camera`. Los dos objetos aceptan `target`, `yaw` y `zoom` con los mismos límites. La trayectoria interpola las tres propiedades linealmente durante la toma. Para encadenar un recorrido, repetir la cámara final como origen de la siguiente toma. Al omitir el origen, la cámara queda fija. El giro usa los grados indicados, incluidos los recorridos largos. El parámetro opcional `linear` de la toma aplica interpolación lineal a posición, rotación y escala de los nodos. Sirve para encadenar muestras de una curva sin frenar en cada una. Por defecto se conserva el suavizado en ambos extremos.

Ejemplo mínimo de acercamiento y gesto para cualquier modelo que genere el [contrato v2](../tools/ferimenty-3d/story.schema.json).

```json
{"v":2,"nodes":[{"id":"cara","shape":"barrel","size":[0.4,0.4,0.4],"color":"#f9b069"},{"id":"ceja","parent":"cara","at":[0.1,0.1,0.39],"shape":"brick","size":[0.09,0.02,0.02],"color":"#341927"}],"shots":[{"camera_from":{"zoom":1},"camera":{"zoom":2.5},"linear":true,"changes":[{"id":"ceja","rot":[0,0,20]}]}]}
```

En [Nico HD](../releases/Mac/Nico-y-el-futuro-HD.mp4) el [generador de actuaciones](../pruebas/futuro/hd/animate.py) usa la jerarquía específica de Nico y Lía, el audio mezclado y la identidad del hablante. Mueve cejas, párpados simulados mediante escala de ojos, boca, cabeza, torso y brazos. Es una aproximación de apertura por intensidad de sonido. El generador y el montaje son externos a la aplicación. El motor recibe JSON y conserva el límite de 64 KiB por escena. Para reproducir la película con las escenas y la mezcla locales, ejecutar `sh pruebas/futuro/hd/producir.sh` desde la raíz. Ajustar `JOBS=2` para reducir el paralelismo. Se necesita Python 3, el binario Mac y FFmpeg con libass y libx264.

## Avatares de bloques

En v1 y en nodos v2, `brick` crea un bloque con bisel estrecho y `barrel` un cilindro con bordes redondeados. Ambos usan semiejes positivos en size. El [ejemplo de la taquería](../tools/ferimenty-3d/examples/bloques.json) reúne los brazos bajo pivotes de hombro y ancla los rasgos al giro de la cabeza. Para reproducirlo con una salida nueva usar `releases/Mac/ferimenty-3d video pruebas/futuro/demo.mp4 1280 720 30 150 < tools/ferimenty-3d/examples/bloques.json`.

## Modelos y escenarios propios, acciones y encuadre

La [biblioteca 3D](biblioteca-3d.md) describe el formato de autor: modelos propios (`models`), escenarios propios (`sets` y `direct.set`), accesorios (`wear`), acciones (`direct.actions`), colocación (`direct.place`), estado inicial y ocultación (`direct.initial`, `visible`), encuadre automático (`fit`), la hoja de revisión (`ferimenty-3d sheet`) y las formas `wedge`, `cone`, `dome` y `half`.

Límites por pista: 600 piezas, 128 claves de hasta 16 valores. Los canales 12 a 15 son brazo izquierdo y derecho hacia delante, inclinación del torso y agachado.

## Generación automática desde el guion

[Contrato v3](../tools/ferimenty-3d/script.schema.json) · [Guion de Lía y Teo](../tools/ferimenty-3d/examples/script.json) · [Dirección en Rust](../tools/ferimenty-3d/src/script.rs) · [Ejemplo nocturno](../tools/ferimenty-3d/examples/high-five.json)

En el núcleo recompilado, activar el modo para proyectos de dos personajes con captura real y animated_html. El ejemplo usa el perfil dev-mac con Ollama. Usar una carpeta nueva para cada salida del ejecutable.

```sh
export FERIMENTY_3D_BIN="$PWD/releases/Mac/ferimenty-3d"
export FERIMENTY_3D_AUTO=1
"$FERIMENTY_3D_BIN" plan < tools/ferimenty-3d/examples/script.json
cargo run --release --locked -p ferimenty -- serve --profile dev-mac
```

Durante el ensamble, la aplicación toma los dos nombres del reparto y la narración de todos los beats. Genera el JSON en memoria con el índice de la toma. El motor reconstruye cada pose desde el guion completo y usa los cuadros asignados al audio. Un archivo explícito en assets/3d tiene prioridad. Sus cambios no se propagan al plan automático. Para desactivar el modo automático, quitar FERIMENTY_3D_AUTO antes de arrancar el núcleo. El proyecto sigue requiriendo recursos 2D para el editor y los respaldos.

**Alcance del planificador.** Hasta 128 frases y 64 KiB. Se muestran dos personajes estilizados, izquierdo y derecho, según el orden del reparto. El diseño es compartido por todas las tomas automáticas. La detección usa vocabulario español y algunas formas en inglés. Escribir una acción por frase con el nombre del actor al inicio. El primer nombre detectado indica el actor y, si falta, se conserva el anterior. plan muestra índices desde cero y owner al inicio de cada toma. Las frases desconocidas o con negación pasan a escucha. El detector no resuelve diálogos complejos o referencias ambiguas.

Se interpretan acercamiento, saludo, asentimiento, salto, vuelo, entrega, devolución y choque de manos. Se conserva un solo objeto para toda la historia, ya sea pelota, caja o aro. Sin un diseño del modelo, se usa bosque o pradera, de día o de noche, para todo el relato. El choque de manos se sustituye por un saludo si hay un objeto en mano. La entrega comparte un punto de referencia entre el objeto y las manos, el hocico o el pico. Hay apoyos alternos, flexión del codo, parpadeo y anticipación del salto. No hay simulación física general ni sincronía labial.

Para generar un video independiente mudo, ejecutar `"$FERIMENTY_3D_BIN" video pruebas/3d-guion/demo.mp4 1280 720 30 360 < tools/ferimenty-3d/examples/script.json`. El modo independiente reparte la duración uniformemente. El comando split funciona también con v3.

### Perfiles de dirección y fichas reutilizables

Para proyectos con dos protagonistas, arrancar el núcleo recompilado con FERIMENTY_3D_AUTO=1, FERIMENTY_3D_CINEMA=1 y la ruta del ejecutable configurada como en la sección de recorridos. Añadir `export FERIMENTY_3D_PROFILE=director` o `export FERIMENTY_3D_PROFILE=compact`. Sin perfil se conserva la dirección de cine anterior. La selección del modelo se hace por separado en el proveedor de SceneDirector.

| Perfil | Trabajo del modelo | Trabajo de Rust |
| --- | --- | --- |
| compact | Diseño base de personajes y lugares | Deduce avance, regreso, edificios, cámara y transiciones mediante vocabulario del guion |
| director | Diseño base de hasta 8000 tokens y una segunda respuesta de hasta 12 000 tokens con las fichas y el plan compacto como contexto | Valida las tomas, calcula articulaciones y contactos, aplica el estilo de cada actor y mueve la cámara |

El [plan compacto](../crates/ferimenty-scene/src/compact_3d.rs) reconoce vocabulario limitado en español e inglés. El primer uso de cada lugar lo fija from. Los regresos se resuelven por paisaje conocido o por último lugar visitado. El guion debe identificar con claridad cada acción. Las decisiones son aproximadas cuando varios lugares tienen el mismo paisaje.

La [biblioteca de ejemplo](../tools/ferimenty-3d/examples/library/cast.json) contiene personajes originales. En un proyecto se puede guardar una biblioteca JSON de hasta 64 KiB en `assets/3d/cast.json`. Cada clave coincide exactamente con un nombre del reparto. Su valor es una ficha de actor v3 con anatomy y piezas locales. Solo se incorporan las fichas coincidentes. El modelo recibe esas fichas como contexto y genera los actores restantes y los decorados. Si se usa un proveedor remoto las fichas seleccionadas se envían a ese proveedor. La caché tiene en cuenta el perfil y la biblioteca. Los acabados y accesorios de cine pueden cambiar por historia. Las fichas no importan mallas ni extraen personajes desde imágenes.

El [contrato avanzado](../crates/ferimenty-playbook/assets/prompts/director_3d.md) permite combinar studio, ink, metal o matte en cinema.styles, en orden de reparto. En cada toma, blocking.gestures contiene dos valores entre auto, wave, nod y listen. Se aplican durante escucha, saludo y asentimiento. Se preservan las entregas y los saltos. La cámara interpola el encuadre hacia focus (left, right o both), zoom (75 a 165 %) y yaw (−25 a 25 grados). Los acercamientos pueden recortar al compañero. Comprobar las oclusiones y los puntos de corte.

Para ensayar desde la raíz del repositorio, los tres primeros ejemplos reutilizan diseños guardados. El último consulta Ollama con contexto de 16 384 tokens en la segunda petición. FERIMENTY_MODEL selecciona el modelo local.

```sh
export FERIMENTY_3D_BIN="$PWD/releases/Mac/ferimenty-3d"
e=tools/ferimenty-3d/examples
d=pruebas/3d-direccion
mkdir -p "$d"
"$FERIMENTY_3D_BIN" compact < "$e/journey-base.json" > "$d/plan-local.json"
python3 "$e/design.py" --profile compact --cast-file "$e/library/cast.json" < "$e/worlds-base.json" > "$d/reparto.json"
"$FERIMENTY_3D_BIN" video "$d/mundos.mp4" 1280 720 30 540 < "$e/worlds-designed.json"
python3 "$e/design.py" --profile director < "$e/journey-base.json" > "$d/variante.json"
```

El cliente reutiliza design cuando se incluye y se pide cine. Si persisten errores de índices después de un reintento, director recupera los índices del plan compacto. La aplicación conserva el diseño base si falla la validación de la segunda fase. Se mantienen los límites de 64 KiB por guion y dos personajes. El presupuesto de tokens no garantiza que el modelo o el proveedor acepten toda la solicitud.

### Recorridos y transiciones

[Guion](../tools/ferimenty-3d/examples/journey.json) · [Reparto y lugares](../tools/ferimenty-3d/examples/journey-base.json) · [Dirección revisada](../tools/ferimenty-3d/examples/journey-designed.json) · [Motor](../tools/ferimenty-3d/src/script/cinema.rs)

Para activar el segundo paso de dirección en Ferimenty sin seleccionar un perfil, arrancar el núcleo recompilado con las variables siguientes. Seleccionar en la configuración del proveedor el modelo de dirección de escenas que se quiera utilizar. La opción de cine usa ese mismo modelo, sin cambiar de proveedor ni contratar uno automáticamente.

```sh
export FERIMENTY_3D_BIN="$PWD/releases/Mac/ferimenty-3d"
export FERIMENTY_3D_AUTO=1 FERIMENTY_3D_CINEMA=1
cargo run --release --locked -p ferimenty -- serve --profile dev-mac
```

La narración y el reparto del proyecto alimentan el diseño base. La segunda petición incluye los lugares numerados, el guion y las descripciones del reparto. Permite hasta 5000 tokens de respuesta frente a los 3200 del diseño inicial. El límite real depende del modelo. Se guarda el diseño completo en caché. Con un recorrido inválido tras dos respuestas mal formadas, la aplicación conserva el diseño base sin guardar el recorrido. Para ahorrar la segunda petición, quitar FERIMENTY_3D_CINEMA. El cliente Python permite reutilizar directamente un guion con design. Si el modelo local sigue confundiendo los índices tras un reintento, el cliente usa el orden de aparición de los lugares y avisa por stderr. En ese caso hay que revisar los retornos.

```sh
e=tools/ferimenty-3d/examples
mkdir -p pruebas/3d-recorrido
python3 "$e/design.py" --cinema < "$e/journey-base.json" > pruebas/3d-recorrido/variante.json
"$FERIMENTY_3D_BIN" plan < "$e/journey-designed.json"
"$FERIMENTY_3D_BIN" video pruebas/3d-recorrido/viaje.mp4 1280 720 30 540 < "$e/journey-designed.json"
```

El bloque opcional design.cinema requiere anatomía en ambos actores. Sus tres campos se especifican en el [esquema](../crates/ferimenty-playbook/assets/schemas/diseno_3d.schema.json).

- **looks** contiene dos acabados. explorer añade sombrero, mochila, correas y cinturón. knight usa casco y hombreras. fur, scales y feathers añaden piezas de pelaje, escamas o plumas. plain conserva el modelo básico.
- **sites** contiene una entrada por decorado en orden. El camino puede ser stone, timber o trail. En buildings se admiten entre una y ocho construcciones de tipo arch, cottage, mill, oak o lantern con color hexadecimal y x entre −900 y 900 cm. El arco cruza el camino. Se conservan las piezas adicionales y sus coordenadas de mundo.
- **shots** contiene una entrada por frase. place identifica el lugar desde cero. Su primera aparición debe coincidir con from. Volver a usar el índice recupera el decorado y la última posición. advance mueve a ambos protagonistas entre −220 y 220 cm. Cero los deja en su sitio. Las entregas, choques de manos, saltos y vuelos se hacen en el sitio. El comando plan muestra el avance efectivo, start y end en centímetros.
- **camera** admite track, wide y push. **transition** permite cut, dissolve y wipe. En el fundido y el barrido se usa la última imagen de la toma previa durante el primer 22 % de la nueva. El audio conserva su duración. El comando video exporta sin voz. El ensamblador de Ferimenty usa los tiempos del audio.

El recorrido es lateral sobre suelo plano y ambos protagonistas avanzan juntos. La cámara es ortográfica. No hay navegación autónoma entre obstáculos ni colisiones generales. El modelo puede intercambiar edificios o introducir elementos que oculten al reparto. Revisar plan y una vista previa antes de la exportación definitiva.

### Esqueletos adaptativos

El modelo elige una anatomía por personaje y la mantiene durante toda la historia. El [motor Rust](../tools/ferimenty-3d/src/script/rig.rs) deriva las articulaciones de esa anatomía, la acción y el instante local. Se puede renderizar una toma aislada sin simular las anteriores. El comando `plan` muestra las proporciones efectivas y quién tiene el objeto al inicio de cada toma.

| Valor de anatomy.kind | Movimiento y contacto |
| --- | --- |
| human | Marcha erguida, rodillas y codos flexionados, entrega con la mano |
| biped | Bípedo estilizado de cadera más baja, con manos |
| quadruped | Apoyo diagonal de cuatro patas, saludo con la pata delantera y entrega con el hocico |
| bird | Dos patas cortas, alas con plumas si se activan y entrega con el pico |
| dragon | Cuatro patas, hocico, cola afilada y alas membranosas si se activan |

En cada actor, `anatomy` admite por ejemplo `{"kind":"dragon","legs":90,"torso":115,"tail":80,"wings":95}`. Los enteros legs y torso ajustan la altura de las patas y la longitud del tronco entre 80 y 120 %. Los enteros tail y wings van de 0 a 100. El cero desactiva el apéndice. Cualquier especie con alas puede volar. Si la frase del actor indica vuelo y el modelo omitió la envergadura de un ave o dragón poniéndola en cero, se usa 80 en toda la historia. El vuelo es un despegue con aleteo y aterrizaje en el sitio. Las demás especies sin alas escuchan. Se usa el color de la pieza de ala o, en su ausencia, suit. Tienen prioridad las menciones explícitas de alas turquesa, rojas, verdes, azules, doradas, blancas o violetas en una frase con el nombre del actor. Las piezas estáticas llamadas ala, cola, pico u hocico se descartan al usar esqueletos para evitar duplicados.

Para los modelos se exige el bloque completo. El lector Rust sigue aceptando guiones v3 anteriores sin anatomy y conserva su animación original. El motor admite dos actores y un objeto compartido. Los puntos de contacto guían la pose y las articulaciones pueden estirarse si el objeto queda fuera de alcance. No se resuelven colisiones generales, deformación de mallas ni esqueletos arbitrarios.

Con el ejecutable Mac o su equivalente compilado, usar los [guiones del bosque](../tools/ferimenty-3d/examples/trail.json) y [de las montañas](../tools/ferimenty-3d/examples/sky.json). Los archivos con sufijo -designed permiten repetir los ejemplos sin consultar al modelo. La última línea genera una variante mediante Ollama local. La opción --single-set del cliente Python limita la salida a un lugar para reducir el trabajo del modelo en relatos cortos.

```sh
export FERIMENTY_3D_BIN="$PWD/releases/Mac/ferimenty-3d"
e=tools/ferimenty-3d/examples
mkdir -p pruebas/3d-anatomia
"$FERIMENTY_3D_BIN" plan < "$e/trail-designed.json"
"$FERIMENTY_3D_BIN" video pruebas/3d-anatomia/vuelo.mp4 1280 720 30 360 < "$e/sky-designed.json"
python3 "$e/design.py" --single-set < "$e/sky.json" > pruebas/3d-anatomia/variante.json
```

### Diseño del reparto y de los lugares con el modelo configurado

[Instrucciones de diseño](../crates/ferimenty-playbook/assets/prompts/diseno_3d.md) · [Esquema de respuesta](../crates/ferimenty-playbook/assets/schemas/diseno_3d.schema.json) · [Guion de la isla](../tools/ferimenty-3d/examples/island.json) · [Ejemplo diseñado sin conexión](../tools/ferimenty-3d/examples/studio.json)

Con FERIMENTY_3D_AUTO activo, el primer beat automático que requiere captura solicita un diseño compartido para la historia. El backend de dirección de escenas recibe los dos nombres, sus descripciones (hasta 400 caracteres cada una) y las frases numeradas. El presupuesto de 5000 caracteres de narración se reparte entre todas las frases. Elegir el perfil dev-mac para Ollama local. Si se configura un proveedor remoto, la solicitud viaja a ese proveedor. El perfil media usa un modelo simulado y conserva los personajes base.

El modelo define left y right en el orden del reparto. Cada uno tiene silueta de cabeza y cuerpo, colores y entre una y 24 piezas originales ancladas al torso o la cabeza. El motor convierte las piezas al formato de nodos v2. Los rasgos acompañan a la pose, incluso durante un salto o un asentimiento. Las extremidades, el movimiento, las expresiones básicas y el contacto con el objeto siguen a cargo del motor.

Cada decorado comienza en el índice from indicado, contando desde cero. El primero debe empezar en 0 y los índices deben ser estrictamente crecientes. Se admiten hasta seis decorados con cielo, suelo, ambiente, un motivo principal (o custom) y hasta 64 piezas adicionales por decorado. El modelo elige entre palmeras, cúpula, montañas, torres, pinos, dunas y composición libre. El motor mantiene los decorados detrás de la acción. Las piezas usan centímetros enteros, semiejes positivos, giro roll en grados y mirror para simetría horizontal. El modelo puede equivocarse en la apariencia o colocación incluso con JSON válido.

El [núcleo](../crates/ferimenty-app/src/design_3d.rs) valida el esquema, la secuencia y el tamaño. Reintenta una vez ante una respuesta mal formada o truncada. Si falla el diseño, emite un aviso y usa la animación base. La cancelación se propaga. Los diseños válidos se guardan bajo assets/3d/designs en el proyecto con una clave derivada del guion, el reparto, las instrucciones, el esquema y la identificación declarada por el backend. La siguiente exportación reutiliza el diseño si sigue siendo válido. La caché no identifica por separado todos los modelos por rol de un mismo proveedor.

Para probar sin arrancar Ferimenty, con Ollama local y los ejecutables del ejemplo anterior, usar

```sh
mkdir -p pruebas/3d-diseno
python3 tools/ferimenty-3d/examples/design.py < tools/ferimenty-3d/examples/island.json > pruebas/3d-diseno/isla.json
"$FERIMENTY_3D_BIN" check < pruebas/3d-diseno/isla.json
"$FERIMENTY_3D_BIN" video pruebas/3d-diseno/isla.mp4 1280 720 30 360 < pruebas/3d-diseno/isla.json
```

El [diseño de Nila y Bruno guardado](../tools/ferimenty-3d/examples/island-designed.json) se puede enviar directamente al motor sin iniciar Ollama. El cliente Python es opcional. La integración en la aplicación es Rust. Para repetir la prueba narrada con la dirección real, usar Qwen3 4B Instruct en Ollama local y un directorio de salida nuevo.

```sh
export FERIMENTY_3D_BIN="$PWD/releases/Mac/ferimenty-3d" FERIMENTY_3D_AUTO=1
export FERIMENTY_3D_AUDIO="$PWD/pruebas/3d-diseno/nueva-voz"
python3 tools/ferimenty-3d/examples/narrate-mac.py "$FERIMENTY_3D_AUDIO" tools/ferimenty-3d/examples/island.json
FERIMENTY_TEST_DESIGN=1 cargo test --release --locked -p ferimenty --test motion_media narrated_script_3d -- --ignored
ffprobe -v error -show_entries stream=codec_name,width,height,duration,nb_frames,r_frame_rate -of json "$FERIMENTY_3D_AUDIO/renders/video.mp4"
```

Para repetir con el diseño anterior sin consultar al modelo, preparar otra carpeta con times.json, los WAV, designed.json y un subdirectorio renders vacío. Asignar su ruta a FERIMENTY_3D_AUDIO y ejecutar el mismo test con FERIMENTY_TEST_DESIGN=replay. Las etiquetas art ayudan a apoyar elementos como rocas y árboles en el suelo y a colocar pares de orejas o cuernos. Las piezas grandes en el centro de una cúpula se desplazan detrás del edificio. La pista de utilería elige el color en la frase que introduce el objeto.

### Comprobación narrada en macOS

La prueba usa la voz Paulina de macOS y WAV locales. Requiere FFmpeg, un directorio nuevo, las variables de arriba y el repositorio. Comprueba el adaptador de captura y el ensamblador con el mismo guion de prueba. La conversión de los campos del proyecto se prueba por separado.

```sh
export FERIMENTY_3D_AUDIO="$PWD/pruebas/3d-guion/repeticion"
python3 tools/ferimenty-3d/examples/narrate-mac.py "$FERIMENTY_3D_AUDIO"
cargo test --release --locked -p ferimenty-app --lib auto_3d_tests
cargo test --release --locked -p ferimenty --test motion_media 3d -- --ignored
ffprobe -v error -show_entries stream=codec_name,width,height,duration,nb_frames,r_frame_rate -of json "$FERIMENTY_3D_AUDIO/renders/video.mp4"
```

### Formas para el modelado libre

Los formatos v1 y v2 admiten también torus, capsule y rounded. El [ejemplo de geometrías](../tools/ferimenty-3d/examples/shapes.json) combina las tres. El aro rodea el eje Y y tiene radio central 0,74 y tubo de radio 0,26 antes de aplicar size. La cápsula se extiende sobre Y con radio local 0,45. La caja redondeada tiene radio de esquina 0,28 en coordenadas locales. El render limita la búsqueda de la superficie a la esfera envolvente y a 48 pasos por rayo. Estas piezas cuestan más CPU que las primitivas analíticas.

## Historias con personajes articulados

[Esquema para modelos grandes](../tools/ferimenty-3d/story.schema.json) · [Instrucciones de dirección](../tools/ferimenty-3d/examples/director.md) · [El jardín de Pip](../tools/ferimenty-3d/examples/garden.json) · [Motor de poses](../tools/ferimenty-3d/src/story.rs)

En v2 el modelo diseña la geometría de los personajes y el decorado una vez. El ejemplo del jardinero está definido íntegramente en JSON. El ejecutable desconoce a Pip. Una toma modifica las partes por identificador y conserva las demás. Por defecto, el cambio de cámara es un corte. El motor calcula el estado inicial incluso cuando solo se solicita una toma posterior.

Cada nodo usa coordenadas locales y puede depender de un padre declarado antes. Un grupo vacío sitúa el pivote. Las rotaciones XYZ en grados se componen en orden YXZ. Los cilindros se alinean con Y. La escala acumulada se limita a 0,001–10. Se aceptan hasta 12 niveles, 1024 nodos, 64 tomas y 2 MiB de entrada. El campo shot selecciona una toma desde cero. La duración total se reparte según weight. Al ensamblar por beat, Ferimenty usa los cuadros derivados del audio.

Desde la raíz, con el ejecutable instalado como se indica más abajo y destinos nuevos, ejecutar

```sh
export FERIMENTY_3D_BIN="$PWD/releases/Mac/ferimenty-3d"
s=tools/ferimenty-3d/examples/garden.json
"$FERIMENTY_3D_BIN" check < "$s"
"$FERIMENTY_3D_BIN" video pruebas/3d-historia/ejemplo.mp4 1280 720 30 240 < "$s"
"$FERIMENTY_3D_BIN" split pruebas/3d-historia/ejemplo < "$s"
```

Para el ensamble, split admite como destino un directorio nuevo assets/3d del proyecto y acepta después los identificadores reales de los beats en orden. Por omisión genera b01.json, b02.json y sucesivos. Cada archivo conserva la historia completa con un índice distinto. Si se modifica la historia hay que volver a generar el conjunto en una carpeta nueva. El comando rechaza nombres repetidos y separadores de ruta. No sustituye una carpeta existente.

Para un modelo local pequeño, el [cliente de dirección](../tools/ferimenty-3d/examples/direct.py) pide un gesto con parte, eje, amplitud y repeticiones. El cliente añade una toma al jardín y comprueba el resultado con el ejecutable. Solo se envía la instrucción del gesto a Ollama local.

```sh
python3 tools/ferimenty-3d/examples/direct.py 'El robot asiente dos veces con la cabeza en señal de agradecimiento.' > pruebas/3d-historia/dirigido.json
"$FERIMENTY_3D_BIN" video pruebas/3d-historia/dirigido.mp4 1280 720 30 300 < pruebas/3d-historia/dirigido.json
```

## Compatibilidad con escenas v1

El objetivo es que se entienda una acción sin voz. La primera acción representa a dos osos que se entregan un paquete. El mismo recorrido del paquete guía las dos manos. El modelo elige colores y cámara. El programa calcula el contacto y los tiempos. Para otras composiciones, el modelo puede describir hasta 48 sólidos independientes, también junto a los osos.

[Fuentes Rust](../tools/ferimenty-3d/src/main.rs) · [Contrato JSON](../tools/ferimenty-3d/scene.schema.json) · [Entrega](../tools/ferimenty-3d/examples/gift.json) · [Composición libre](../tools/ferimenty-3d/examples/orbit.json)

## Compilar y usar

Desde la raíz, en Mac con Rust y FFmpeg con libx264 en PATH. Cargo mantiene el motor en un workspace independiente. El destino de instalación es local.

```sh
cargo install --locked --path tools/ferimenty-3d --root pruebas/3d/install --force
mkdir -p releases/Mac
cp pruebas/3d/install/bin/ferimenty-3d releases/Mac/
export FERIMENTY_3D_BIN="$PWD/releases/Mac/ferimenty-3d"
"$FERIMENTY_3D_BIN" check < tools/ferimenty-3d/examples/gift.json
"$FERIMENTY_3D_BIN" video pruebas/3d/demo.mp4 1280 720 30 90 < tools/ferimenty-3d/examples/gift.json
"$FERIMENTY_3D_BIN" frames pruebas/3d/toma 540 960 30 30 < tools/ferimenty-3d/examples/orbit.json
```

El proceso recibe un objeto JSON UTF-8 de hasta 2 MiB por stdin hasta EOF. Devuelve una línea JSON por stdout si tiene éxito. Ante errores devuelve código 1 y el diagnóstico JSON al final de stderr. El anfitrión controla el ejecutable, destino, ancho, alto, fps y total de cuadros. Dimensiones pares de 16 a 3840, hasta 8 294 400 píxeles, 1–60 fps y hasta 900 cuadros o 30 segundos. Usar un destino nuevo en cada intento y descartar cualquier salida parcial si falla. El MP4 independiente es mudo. Solo el subcomando video invoca FFmpeg.

## Instrucciones para modelos

Para un modelo pequeño basta con pedir «Devuelve solo este JSON cambiando los tres colores hexadecimales y el giro en grados según el relato». Usar como ejemplo lo siguiente.

```json
{"v":1,"gift":{"left":"#eb7042","right":"#28adab","item":"#ffc540"},"orbit":32}
```

[Ejemplo con Ollama](../tools/ferimenty-3d/examples/local.py) para Qwen3 4B Instruct instalado. Ejecutar `python3 tools/ferimenty-3d/examples/local.py > pruebas/3d/local.json` y validar con `"$FERIMENTY_3D_BIN" check < pruebas/3d/local.json`. Para salidas estructuradas pasar el esquema al proveedor compatible y validar también con check. Enviar el error al modelo para corregir la entrada si falla. El anfitrión debe conservar los colores entre tomas para mantener la identidad.

Para dirigir la geometría, usar objects con shape ball, box, cylinder, rounded, capsule o torus, color, centro at y semiejes size en XYZ. X crece a la derecha, Y hacia arriba, Z hacia la cámara sin giro horizontal. Encuadre ortográfico centrado en el origen de al menos 4,85 × 3,05 unidades. El suelo visual está cerca de Y = −1. El desplazamiento hacia to se suaviza en ambos extremos, jump añade un arco de altura dada y spin gira sobre Y en grados. Orbit recorre de −orbit/2 a +orbit/2. Background define el color base del decorado. Las claves JSON van en minúscula. Cada cuadro se calcula independientemente según su índice normalizado. Los límites numéricos no garantizan que los elementos estén dentro del encuadre.

## Integración en Ferimenty

Iniciar el núcleo recompilado con la variable absoluta anterior y un perfil con captura real, por ejemplo `cargo run --release --locked -p ferimenty -- serve --profile dev-mac`. Guardar el JSON validado en `assets/3d/<id-del-beat>.json` dentro del proyecto antes de ensamblar con animated_html. El anfitrión escribe este archivo. El modelo solo devuelve datos. Sin ejecutable configurado se conserva la captura normal. Sin archivo se aplica el modo automático solo cuando está activado y el proyecto es compatible.

El ensamble requiere los recursos 2D y audio habituales. En tomas sin corte interno y dentro del límite de duración, el adaptador envía la escena al proceso con la resolución y los cuadros ajustados al audio. La clave del clip incluye el contenido y versión del motor. Los JPEG f00001.jpg en adelante pasan al ensamble existente. Una captura fallida conserva el aviso y el respaldo estático. Un archivo ilegible o demasiado grande falla en preparación. El editor y la previsualización siguen en 2D. La entrega del archivo también se hace por MCP (`submit_story_3d`, `submit_scene_3d`, `preview_scene_3d`), con cupo diario y motor configurable; ver [integración en la app](integracion-3d-agentes.md#integración-en-la-app). No se cambia la aplicación ya instalada ni se añade un selector en la interfaz.

## Decisión y límites

[Sculta](https://github.com/wrong-nebula/sculta) declara GPL-3.0-or-later y se especializa en modelado y conversión. Su documentación separa la animación en BoneDry. La [FAQ de GNU](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation) explica por qué importa cómo se combinan y distribuyen los componentes. [Three.js](https://github.com/mrdoob/three.js/blob/dev/LICENSE) tiene licencia MIT. Se eligió Rust para compartir una sola implementación de render entre el proceso autónomo y los fotogramas de Ferimenty. No se incorporaron esos motores ni se midió su rendimiento comparativo.

La CPU calcula intersecciones con elipsoides, cilindros y cajas dentro de sus límites proyectados, profundidad, normales, luz y sombras de contacto aproximadas. Se procesa un fotograma a la vez. No hay importación de archivos externos de geometría, esqueletos arbitrarios, inferencia automática de contactos entre personajes libres ni comprensión semántica general del relato. La verificación visual sigue siendo necesaria.

## Escena libre con un modelo local

Con la variable de ejecutable ya definida, el [cliente de ejemplo](../tools/ferimenty-3d/examples/compose.py) envía la idea a Ollama en loopback. Permite cambiar el modelo con FERIMENTY_MODEL. Usa el validador Rust antes de emitir el JSON y ofrece una segunda oportunidad al modelo ante un error. Especificar la forma y una zona para cada objeto ayuda a evitar cruces.

```sh
python3 tools/ferimenty-3d/examples/compose.py 'Un planeta naranja con tres lunas pequeñas de distintos colores a su alrededor. Todas las formas son ball. Cada luna tiene radio 0.15. La primera se mueve solo a la izquierda del planeta, la segunda solo arriba y la tercera solo a la derecha. No se cruzan. Sin saltos. La cámara gira 50 grados. Fondo azul oscuro.' > pruebas/3d/libre.json
"$FERIMENTY_3D_BIN" video pruebas/3d/libre.mp4 < pruebas/3d/libre.json
```

## Entrega local

Desde macOS arm64, una vez copiado el binario de release, ejecutar `python3 tools/ferimenty-3d/package-mac.py` para reunir el ejecutable, los ejemplos, el contrato y los avisos de los crates en releases/Mac. No incluye FFmpeg. Ejecutar check antes del primer ensamble para detectar demoras de arranque del sistema que excedan el tiempo de captura.

This software is based in part on the work of the Independent JPEG Group.
