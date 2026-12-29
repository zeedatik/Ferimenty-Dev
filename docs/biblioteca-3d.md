# Biblioteca 3D del autor: modelos y escenarios propios

El autor define sus personajes, objetos y escenarios con formas y las escenas los citan por nombre. Ejemplos editables: [dos modelos y dos escenarios](../tools/ferimenty-3d/examples/biblioteca/). Los ocho modelos humanos anteriores siguen disponibles.

## Escena

Con `set` o modelos propios se puede omitir `v`, `nodes`, `keys` (se usa `at:[x,z]` y `yaw`), la cámara (encuadra a todos) y `from`/`until` de una acción. El documento puede llevar `models` y `sets` propios.

```json
{"models":{"seta":{"colors":{"color":"#D9534F"},"parts":[
   {"shape":"dome","at":[0,1.0,0],"size":[0.55,0.4,0.5]},
   {"shape":"cylinder","at":[0,0.72,0],"size":[0.26,0.3,0.24],"color":"#F3E3C3"}],
  "face":{"at":[0,0.72,0.26],"size":0.8},"arms":{"at":[0.24,0.7]},"legs":{}}},
 "performance":[{"id":"A","model":"seta","at":[-0.6,0]},{"id":"B","model":"classic"}],
 "direct":{"place":[{"id":"B","right_of":"A","facing":"A"}],
  "actions":[{"op":"jump","id":"A","until":0.5},{"op":"punch","id":"B","target":"A","from":0.5}]}}
```

```json
{"performance":[{"id":"D","model":"dragon"}],"direct":{"set":"faro","actions":[{"op":"walk","id":"D","to":[0.6,-1.05,0]}]}}
```

## Modelo

Origen en los pies (`y=0`), mirando a `+z`, altura habitual 1.2 a 1.8. `size` son semiejes o un radio. `at` por defecto `[0,0,0]`; `color` por defecto `$color`.

- `colors`: `{"color":"#2E8B57","panza":"#F2E3A0"}`; las piezas usan `"$panza"`. La pista puede cambiar `color` o `colors`.
- `parts`: `{"shape","at","size","color","rot","anchor","mirror","repeat","radial","swing","jitter"}`. Formas: `ball box cylinder torus rounded capsule brick barrel wedge cone dome half`, `{"shape":"tube","points":[[x,y,z],..],"radius":[r0,r1]}` y grupos `{"parts":[..],"at":[..],"color"}` (el color se hereda). En `torus` el agujero mira a +y y el grosor es 0.26 de `size`.
  - `mirror:"x"`; `repeat:{"count","move","turn","scale"}`; `radial:{"count","axis","start","arc","center"}`.
  - `swing:{"pivot","turn":[rx,ry,rz],"speed","phase","phase_step"}` para alas, colas y tentáculos.
- `face`: `{"at":[x,y,z],"size","curve","mood"}`. `at` va sobre la superficie; sin `curve` la cara sigue la redondez de la pieza que tiene debajo.
- `arms`: `{"at":[semiancho,altura],"length","color","hands"}`.
- `legs`: `{"hip","spread","pairs":1|2,"depth","color","shoes"}`, todo opcional. Sin `legs` se desliza.
- `glow`: `["$luz"]`, colores que emiten luz y halo (sol, lámpara, fuego, ventana). También en escenarios. Usa un color que no comparta otra pieza; iluminan alrededor las 6 más intensas.
- `anchors`: `{"lomo":[x,y,z]}` para colocar piezas con `anchor:"lomo"`.
- `performance[].wear` añade `karate_headband karate_belt cap chef_hat crown skateboard sword spoon`.

## Escenario

`{"sky","ground","floor":{"pattern":"tiles|cobble|planks|grass","accent"},"lighting","colors","nodes":[piezas],"foreground":"pots|crates|grass" o [piezas]}`. Las piezas usan el formato de arriba más `"layer":"back|mid"` y `"jitter":{"at","scale","colors"}`. `back` parte de la pared del fondo y `mid` está 1.2 más cerca. Se cita con `"set":"nombre"` o `{"name","seed","at"}`.

## Revisar

`ferimenty-3d sheet HOJA.jpg < peticion.json` con `{"models":{..},"model":"nombre"}` o `{"sets":{..},"set":"nombre"}`. Entrega una imagen (frente, tres cuartos, perfil, espalda, caminando, golpe, salto y caída; o 9:16 y 16:9 con figura de escala) y `warnings`: piezas flotantes, extremidades separadas, cara tapada, poco contraste y piso liso.

## API (`ferimenty-scene`)

`models_3d::Library::from_value`, `expand_with(&mut doc,&library)` antes de `direction_3d::compile`, `review::{model_sheet,set_sheet,lint_model}` y `MAX_EXPANDED_BYTES` (2 MiB). Los errores de modelos, escenarios y pistas llegan todos juntos, uno por línea.

## Cámara, acciones y estado

`direct.actions`: `walk run move drop pull punch kick jump dodge shake fall spin`, encadenables si no se solapan. `direct.place`: `near left_of right_of`, `gap`, `facing`. `direct.cuts[].to:{"fit":["A","B"]}` encuadra con zona para subtítulos. `direct.initial:{"A":{"at","yaw","scale","visible":false}}` fija el estado del cuadro 0. Un plano de menos de 5 cuadros se rechaza.

## Objetos en la mano y dirección de la acción

Comprueba escala, contraste y trayectoria desde la cámara elegida. Si interesa mostrar un contacto, deja espacio para verlo durante el gesto. Un mismo plano puede bastar.

Cada línea siguiente es una opción independiente para direct.actions. id es el actor y target es la pista del objeto. Sirve para block y para modelos propios con arms.

```json
[
  {"op":"hold","id":"ana","target":"bolsa","arm":"left","offset":[0,0.3,0]},
  {"op":"give","id":"ana","target":"caja","recipient":"sol","from":0.2,"until":0.8},
  {"op":"pour","id":"sol","target":"jarra","angle":-105,"offset":[-0.2,0.15,0]}
]
```

- Usa un objeto visible con una sola pose inicial. offset es el punto de agarre en coordenadas locales del objeto. Ajusta el asa o la base para que la palma quede libre. Una acción por objeto y una por mano en cada escena.
- hold sigue la mano durante toda la escena, incluso al caminar. En give y pour, from y until delimitan el gesto. Antes y después el objeto sigue en la mano correspondiente. Se admiten palabras únicas del audio en la app.
- give levanta los brazos lateralmente y cambia de mano a mitad del gesto. Para dos classic a escala 1, colócalos en X −1.02 y +1.02, a igual profundidad, mirando al frente. Por defecto entrega la derecha y recibe la izquierda. Puedes elegir arm y receive_arm. Si las muñecas quedan a más de 0.18 unidades en el centro, corrige las posiciones.
- pour levanta y gira el recipiente y lo devuelve a su posición. El líquido se dirige aparte. Termina la marcha antes de give o pour, o usa manual=true con poses de brazos propias. Conserva las claves manuales de objeto omitiendo la acción automática.
- Revisa warnings por escena antes de pedir imágenes. Si el gesto es importante, pon su objeto en focus. Verifica el encuadre y los subtítulos en el video. Los avisos estiman posiciones, sin comprobar oclusiones.

[Ejemplo completo de entrega](../tools/ferimenty-3d/examples/biblioteca/entrega.json)

## Del guion al plano

Los elementos móviles pueden usar pistas de performance y también nodos jerárquicos. Mueve el padre de un conjunto para conservar sus uniones. Para vincular un objeto a la mano, dale una pista propia y usa hold o anima el contacto con claves manuales. Separa las piezas que sigan trayectorias distintas.

Usa direct.initial para colocar las piezas desde el primer cuadro. En cada direct.cuts puedes incluir changes y linear igual que en shots. El at del corte admite una palabra única de la voz. El at de un cambio de nodo indica el destino al final del plano. Si el resultado debe verse al inicio de una palabra, termina el movimiento al cierre del plano anterior. reuse sin nodes propios conserva las últimas posiciones, rotaciones y escalas locales declaradas. Los arcos de jump y las oscilaciones de swing son transitorios.

En las hojas por lote, timeline relaciona palabras, cuadros, foco y hasta doce nodos con cambios por plano. Los cuadros se numeran del 1 al 9. Una lista vacía implica que el muestreo no captó ese plano. check_shots destaca también posibles entradas tardías desde debajo del suelo. Es una estimación sobre el centro de nodos raíz. Mira el contacto real en pantalla antes de aprobar.
