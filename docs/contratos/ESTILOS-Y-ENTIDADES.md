# Estilos de video y entidades dibujadas por el LLM (diseño y prueba de viabilidad; contrato v16 reservado)

Ferimenty ya incorpora [dibujo local por plano](ESCENAS-FIDELIDAD.md#dibujo-local-de-elementos-fuera-del-catálogo) para elementos sin arte disponible. El diseño de este documento describe el paso posterior de guardar y reutilizar visualmente la misma entidad a través de la historia.


El [contrato v15](CAMBIO-15.md) incluye densidad de escenas y las [familias de dibujo descritas abajo](#familias-de-dibujo-disponibles-en-v15). La persistencia de entidades que se estudia en este documento queda reservada para v16. Contexto y requisitos del dueño en la [guía de retoma de fidelidad visual](FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md). La prueba vive en `bench/entidades/` y se reproduce con el comando de la sección 2.

## 0. Decisión de producto que origina el diseño

El dueño decidió que **las células ya no son el protagonista por defecto**: el propósito es narrar historias como de película con personas y producir videos de otros tipos. Al crear el proyecto debe poder elegirse un estilo y unos protagonistas (células con accesorios, personas, ilustraciones sin personas, otras opciones). Cuando la historia menciona mascotas, animales, carros o edificios, la escena debe poder **representarlos** (si dice «se acerca un carro» sale un carro), con **consistencia** entre escenas, como imágenes estáticas que acompañan lo narrado (una cada N segundos, N configurable; esa parte es la densidad del contrato v15, no de este documento). La apuesta es que un LLM local **sabe cómo es** un carro y puede describirlo en un formato estructurado, algo que un modelo de imágenes hace mal.

Tres referencias del dueño (hojas de fotogramas en `pruebas/referencias/`) fijan los tipos de video que quiere poder producir:

| Ref | Tipo | Lo que hay que poder expresar |
| --- | --- | --- |
| 1 | Explicador **tipográfico** con pictogramas por rol | Titular grande con palabras que se iluminan una a una; fila de figuras-pictograma (CEO, CTO, COO, CFO), una por rol, cada una con su color y revelada en orden; etiquetas pequeñas; fondo oscuro casi vacío; carteles «01 · ROLES EN UNA STARTUP» |
| 2 | **Pixel art 8-bit** con ciudad persistente | Fondo de ciudad nocturna que **no cambia** entre escenas; edificio con rótulo («EMPRESA S.A.»); personajes (pentester, atacante) que persisten; barra de estado «DEFENSAS 100 %» que pasa a **69 %** entre escenas; objetos que aparecen (cartel «IA» tachado, bloque «?»); ventana de navegador («TIENDA ONLINE») con tres productos; cambio de ambiente (morado a verde) |
| 3 | **Ilustración plana con personaje arquetipo** de cuerpo entero | Cavernícola con brazos que **cambian de pose** (apoya la mano, señala), ciudad detrás, objeto que **entra** (cohete que sube), **llamada** con línea y etiqueta («EL MISMO CEREBRO») sobre un círculo, **barra de progreso** segmentada («300.000 AÑOS») que se llena |

### Familias de dibujo disponibles en v15

Cada preset de la app declara `character_art`. Simple y eficaz dibuja personas con mandíbula, peinado y ropa. HUD oscuro usa figuras mecánicas con visores. Ilustración plana nocturna usa cuerpos angulares, abrigos alargados y caras de pocos trazos. Cómic cálido amplía hombros y rasgos, con tinta y sombras de imprenta. Stickman usa cuerpos de línea. Pixel retro usa sprites de borde duro y fondos originales de pueblo, campo, interior y espacio.

Estas familias usan el reparto, la pose y el encuadre de la spec. El símbolo conecta a la figura con su ficha de reparto. El compilador escoge el arte a partir del preset y en Pixel retro adapta el fondo al lugar del plano. El catálogo de objetos, el dibujo libre y el modelo de la dirección se comparten. El catálogo público de presets ya incluye Pixel retro. Los paquetes con entidades persistentes de las secciones siguientes siguen descritos como diseño.

### Continuidad de personajes del reparto

Para cada plano local, el motor enlaza las figuras con el reparto de la toma por símbolo. Al leer el nombre en el reparto declarado o en la dirección admite una tilde omitida si el resultado es único. La identidad visual se calcula con el proyecto, el nombre y los rasgos de la ficha y la memoria aprobada. Se puede regenerar un plano suelto sin depender del orden de captura. La posición, la pose y el gesto pueden cambiar.

El [lector de apariencia](../../crates/ferimenty-app/src/stages/scene_look.rs) distingue el color del pelo y el de la prenda incluso en frases como «pelo rizado castaño y chaqueta larga de color amarillo». En automático se recupera un atuendo del catálogo, primero de la lista de accesorios y después de la descripción. Una indicación explícita del plano como «Inés se quita las gafas» puede omitirlo en esa toma. Las ediciones manuales tienen prioridad. La spec admite un atuendo por figura. Las expresiones en español se reconocen mediante reglas y las frases ambiguas pueden necesitar edición.

El compilador `scene-compiler/13` conserva el color del cabello al mostrar a la persona de espaldas en los estilos ilustrados y Pixel retro. Los estilos esquemáticos simplifican los rasgos. Esta continuidad se aplica al reparto identificado. Los dibujos libres de objetos o animales siguen siendo independientes por plano.

La [historia de prueba](../../bench/fidelidad/personajes-local.json) usa tres planos con Inés y Bruno. El [verificador](../../bench/fidelidad/verificar_personajes.py) comprueba el reparto, los colores, el peinado, las gafas y la presencia de PNG. La evaluación visual de las capturas es independiente.

### Actores no humanos y presencia entre planos

Desde `scene-compiler/27` la ficha (`cast[].look`) admite `species`: `alien`, `robot` o `creature`. Una persona no lleva la clave, así que las specs anteriores conservan su `spec_hash` y el arte externo de v25 y v26 sigue vigente. [species.rs](../../crates/ferimenty-playbook/src/species.rs) la deduce de la primera cláusula descriptiva o, sin descripción, del sustantivo que da nombre («el gato»). Ante la duda es una persona: «joven alienígena», «niño robot», «maestra amable. Mascota: un gato» y «El Zorro, justiciero de capa» son humanos, y un «robot de cocina» es un objeto.

Los nombres se comparan sin tildes ni determinantes iniciales. «La Llorona» o «El Zorro» conservan el artículo, «el guardia» y «la guardia» son distintos, y «doctora Ruiz» encuentra a «Ruiz». Si dos fichas encajan, la referencia sigue siendo ambigua.

El [dibujo](../../crates/ferimenty-scene/src/cast_art.rs) es un actor del reparto en todos los estilos, con las poses y expresiones comunes, piernas articuladas y brazos de dos segmentos terminados en una bolita. Visitante, robot y criatura neutra comparten cuerpo y cambian la cabeza. La criatura cubre animales y seres sin dibujo propio, y la escena lo avisa con `species_generic`. La paleta es fija por familia y un color de prenda descrito la sustituye. Las vistas de giro no existen para estas figuras.

[story_state.rs](../../crates/ferimenty-app/src/stages/story_state.rs) lee las narraciones anteriores y la actual, sin guardar estado, en planos automáticos y antes de la puesta en escena. La edición manual, la dirección del usuario, el arte externo y el fondo asistido no se reescriben. Por defecto respeta el reparto propuesto y la duda conserva la figura.

| Caso | Efecto |
|---|---|
| Sale físicamente («se fue», «se marchó», «desapareció», «partió», «volvió a su planeta», «subió a la nave») como sujeto claro | Se ve en ese plano; después se quita mientras no vuelva a actuar o a nombrarse |
| Solo se pregunta por él o se recuerda y nunca estuvo | Se quita |
| Cualquier mención posterior sin negación, pregunta ni recuerdo | Vuelve a estar |
| Actor no humano nombrado como sujeto, con menos de dos figuras | Se añade |

Las personas no se añaden solas, las figuras sin identidad no se quitan, el protagonista de la memoria nunca queda fuera y las piezas informativas solo añaden. Los motivos de objeto conservan las figuras, prefieren lo que se puede tener en la mano y no sustituyen un objeto del catálogo por la nave o la luz. El reconocimiento usa reglas de vocabulario en español: no detecta salidas con sujeto omitido ni trata «salió» como salida.

### Iluminación local y sombras

A partir de `scene-compiler/14`, el [renderizador](../../crates/ferimenty-scene/src/lighting.rs) toma la luz de arriba a la izquierda. Usa geometría vectorial y un degradado CSS. El escenario elegido determina el tono. El bosque recibe haces entre las copas, los interiores seleccionados reciben luz cálida y el fondo submarino usa luz azul. El efecto ambiental se aplica a Simple y eficaz, Cómic cálido e Ilustración plana nocturna. En la biblioteca con personas de cuerpo entero se separan las estanterías del suelo si la composición no dibuja un piso propio.

Las sombras se dibujan detrás de todos los personajes, con el tamaño y la inclinación de cada figura. Se omiten en bustos, saltos, escenas marinas, espacio, interior del cuerpo y composiciones especiales como el ciclista. Stickman conserva su sombra original. Pixel retro usa bordes escalonados. Los [brillos y sombras de cara, pelo y vestuario](../../crates/ferimenty-scene/src/cast_art.rs) se concentran en Simple y eficaz y Cómic cálido.

La luz es una decisión de ilustración fija. No se simulan fuentes tridimensionales ni se vuelven a iluminar dibujos completos externos. La [prueba de captura](../../crates/ferimenty/tests/lighting_media.rs) reutiliza las direcciones compiladas de tres escenas de Qwen sin solicitar otra generación.

### Integración con el paisaje

Desde `scene-compiler/17` los PNG locales se muestrean en una cuadrícula de 24 × 12 puntos por franja. El tercio superior orienta la sombra hacia el lado opuesto al más luminoso. El inferior aporta el tono reflejado en la figura. El ancho del apoyo y su altura en el encuadre determinan la extensión de la sombra. El título recibe un degradado. Con un PNG de bosque, parque o montaña y un apoyo visible entre el 56 y el 98 % de la altura, se dibuja un claro con un sendero en perspectiva. Se trata de una aproximación gráfica sin reconstrucción de profundidad.

El reparto automático usa la geometría de los pies. Un SVG externo puede declarar [apoyos explícitos](IA-EXTERNA-ILUSTRACION.md#fondo-asistido-para-un-primer-plano-transparente) y recibe la misma iluminación. Con fondo vectorial asistido se usa una paleta por lugar. El SVG completo sin ayuda conserva su iluminación original.

## 1. Resumen ejecutivo

**La respuesta corta a la pregunta clave: un Qwen3-4B local NO dibuja entidades arbitrarias como SVG libre de forma fiable, pero SÍ las representa bien si el código dibuja y el LLM solo elige.** Medido con el modelo real (Qwen3-4B instruct, Ollama nativo, 14 entidades en 3 estilos):

| | SVG libre (estrategia 1) | Plantilla paramétrica (estrategia 2) |
| --- | --- | --- |
| Válido a la primera | 20 de 42 (48 %) | 42 de 42 (100 %) |
| Válido tras hasta 2 reintentos | 32 de 42 (76 %) | 42 de 42 (100 %) |
| Reconocible / dudoso / no (mi juicio mirando los PNG) | **2 / 16 / 24** | **41 / 1 / 0** |
| Tiempo por entidad | ≈ 107 s (media de 3 estilos; 93 a 126 s) | ≈ 4,6 s (un solo llamado sirve a los 3 estilos) |
| Tokens por entidad (entrada / salida) | ≈ 1 520 / 1 140 (con reintentos) | 541 / 35 |

**Recomendación basada en datos:** la **plantilla paramétrica es la ruta principal** (cascada: catálogo del paquete, biblioteca de símbolos, plantilla, y el SVG libre solo como último recurso con aviso de calidad). El cuello de botella pasa de «el modelo no sabe dibujar» a «alguien tiene que dibujar la plantilla de cada clase»: 12 plantillas cubren los 14 pedidos de la prueba; una clase nueva (un camión de bomberos, un dragón) cuesta una plantilla nueva, o un SVG de un LLM anfitrión, o un hueco explícito. Se necesitan además la memoria estructurada ([4.0](#40-la-memoria-de-historia-es-la-fuente-única-de-las-entidades)) y la pantalla de entidades para que la elección se vea y se corrija antes de renderizar.

Hay un dato adverso que conviene decir: una entidad inusual **sin plantilla** vuelve a depender del SVG libre y, con esta prueba, ahí el 4B falla (con 3 intentos, 10 de 42 quedaron sin un SVG válido y casi ninguno de los válidos se reconoce).


## 2. Prueba de viabilidad con Qwen3-4B real

### 2.1 Qué se probó y cómo

- **Modelo y entorno**: Qwen3-4B instruct (`qwen3:4b-instruct-2507-q4_K_M`), Ollama nativo (el `ollama serve` de Ollama.app, no se arrancó otro), macOS arm64 (M1, 8 GB), perfil `dev-mac`, contexto 4096, temperatura 0,2, semilla 7, **una corrida por configuración** (sin repeticiones: la tasa tiene incertidumbre que no se midió). Render con Brave 158 headless (Chromium real). `ollama ps` quedó limpio al terminar.
- **14 entidades**: carro, edificio, perro, gato, árbol, casa, avión, bicicleta, barco, tren, persona de pie, persona caminando, mesa con silla, ventana de navegador. (El pedido nombraba «ventana/teléfono»; se probó la ventana de navegador, necesaria para la ref 2; la plantilla `device` también dibuja teléfono y monitor, sin medir.)
- **3 estilos**: `flat` (plano vectorial, contorno de 3), `pixel` (8 bits, rejilla de 32 x 32) y `picto` (pictograma de silueta).
- **Contrato cerrado** (estrategia 1): viewBox `0 0 128 128`, solo `g path circle ellipse rect line polyline polygon`, máximo 60 elementos, paleta y trazo del estilo, sin texto ni imágenes, y **ids semánticos por entidad** (`body`, `wheel-front`, `head`, `arm-l`...).
- **Saneador estricto** (`bench/entidades/sanear.py`): lista blanca, valores validados, 16 KiB, 96 nodos, 3 niveles de `<g>`, sin script, href, style ni foreignObject. **35 cargas hostiles rechazadas, 3 SVG válidos aceptados** (`python3 bench/entidades/test_sanear.py`).
- **Comprobación de render** en Chromium real: `getBBox` del contenido; se rechaza si hay menos de 2 formas, si ocupa menos del 6 % del lienzo o si se sale de 0..128. El rechazo vuelve al LLM como retroalimentación.
- **Reintentos**: hasta 2 (3 intentos) con el error del saneador o el motivo del render vacío.
- **Estrategia 2**: las 12 plantillas viven en `bench/entidades/plantillas.py` (esqueletos de código; la persona es un esqueleto con articulaciones y cinemática directa: pie, caminando y saludando son ángulos distintos; los tres estilos son tres renderizadores de las mismas partes, y el pixel rasteriza a la rejilla). El LLM recibe el catálogo de plantillas y devuelve un JSON `{template, params}`; el código valida contra enumeraciones. Se llama **una vez por entidad** y se renderiza en los 3 estilos.
- **Modelo mayor**: en Ollama solo hay `qwen3:4b-instruct`, `qwen3:4b-thinking` y `nomic-embed-text`. **No hay 8B**, así que no se hizo la pasada comparativa y no se descargó nada.

Comando de reproducción (macOS, con Ollama sirviendo y Brave instalado; ≈ 80 min por el SVG libre):

```sh
python3 bench/entidades/test_sanear.py
python3 bench/entidades/run_entidades.py --estrategias plantilla,libre   # reanuda: salta lo ya hecho
python3 bench/entidades/resumen.py                                       # tablas de abajo
```

**B5 en Rust.** `FERIMENTY_SCENE_CLASS_TEMPLATES=1` activa la cascada para el sujeto de los planos automáticos. Rust comprueba el catálogo, la plantilla de clase y el símbolo con glosa principal exacta, en ese orden. Si ninguna representación valida y alcanza el 18 % del alto, coloca un marcador con el sujeto. Las plantillas ocupan el lugar protagonista y retiran el reparto sustituto. El selector usa la clase en `direction.subject.class` si corresponde al sujeto y, para direcciones anteriores, el sustantivo principal. El [contrato de clase](FIDELIDAD-CLASE-DEL-SUJETO.md) enumera las formas y el campo previsto para el director. La bandera está apagada por defecto.

### 2.2 Resultados

| Estrategia | Estilo | Válido a la primera | Válido tras reintentos | Intentos medios | Tiempo medio por entidad | Tokens entrada / salida medios | Reconocible / dudoso / no |
|---|---|---|---|---|---|---|---|
| libre | flat | 6/14 | 10/14 | 2.0 | 102.0 s | 1879.6 / 1236.4 | 0 / 4 / 10 |
| libre | pixel | 7/14 | 11/14 | 1.7 | 126.1 s | 1553.8 / 1366.6 | 2 / 6 / 6 |
| libre | picto | 7/14 | 11/14 | 1.7 | 93.5 s | 1131.1 / 816.6 | 0 / 6 / 8 |
| plantilla | flat | 14/14 (JSON) · 14/14 (render) | 14/14 | 1.0 | 4.6 s | 540.9 / 35.0 | 14 / 0 / 0 |
| plantilla | pixel | 14/14 (JSON) · 14/14 (render) | 14/14 | 1.0 | 4.6 s | 540.9 / 35.0 | 13 / 1 / 0 |
| plantilla | picto | 14/14 (JSON) · 14/14 (render) | 14/14 | 1.0 | 4.6 s | 540.9 / 35.0 | 14 / 0 / 0 |

Rúbrica: **reconocible** (alguien que no sabe lo pedido lo nombraría), **dudoso** (se intuye con la leyenda), **no reconocible** (incluye «sin SVG válido tras 3 intentos»). Un solo juez (yo, mirando cada PNG con Read), sin ciego: sesgo posible. Los juicios están en `bench/entidades/juicio-qwen3_4b-instruct-2507-q4_k_m.json`.

Detalle del SVG libre por entidad (intentos, juicio y primer rechazo):

| Entidad | flat | pixel | picto |
|---|---|---|---|
| bicycle | FALLO en 3, N (la raiz debe ser <svg xmlns="http://ww) | FALLO en 3, N (XML mal formado: unclosed token: line ) | ok en 2, D (la raiz debe ser <svg xmlns="http://ww) |
| boat | ok en 1, D | ok en 1, D | ok en 1, D |
| building | FALLO en 3, N (<rect stroke="#264 53">: solo `none` o) | ok en 2, R (<rect fill="#5bc-0be">: solo `none` o ) | ok en 1, D |
| car | ok en 2, D (<rect stroke="#264 53">: solo `none` o) | ok en 1, D | ok en 2, D (<circle fill="#f-thanee">: solo `none`) |
| cat | ok en 3, N (la raiz debe ser <svg xmlns="http://ww) | FALLO en 3, N (la raiz debe ser <svg xmlns="http://ww) | ok en 2, N (la raiz debe ser <svg xmlns="http://ww) |
| dog | ok en 3, N (la raiz debe ser <svg xmlns="http://ww) | ok en 2, D (<rect fill="#3a5-6b">: solo `none` o u) | ok en 1, D |
| house | ok en 2, D (la raiz debe ser <svg xmlns="http://ww) | ok en 2, R (la raiz debe ser <svg xmlns="http://ww) | FALLO en 3, N (la raiz debe ser <svg xmlns="http://ww) |
| person-stand | ok en 1, D | ok en 1, D | ok en 1, D |
| person-walk | ok en 1, N | ok en 2, D (id="arm-l" repetido) | ok en 1, N |
| plane | ok en 1, N | ok en 1, N | ok en 2, N (<polygon fill="#1d3-57">: solo `none` ) |
| table | FALLO en 3, N (la figura se sale del lienzo 0..128; m) | FALLO en 3, N (la figura se sale del lienzo 0..128; m) | FALLO en 3, N (la figura se sale del lienzo 0..128; m) |
| train | ok en 1, N | ok en 1, N | ok en 1, N |
| tree | ok en 1, N | ok en 1, D | ok en 1, N |
| window | FALLO en 3, N (la figura se sale del lienzo 0..128; m) | ok en 1, N | FALLO en 3, N (la figura se sale del lienzo 0..128; m) |

### 2.3 Lo que se aprendió

1. **El SVG libre falla en la geometría y en la sintaxis menuda.** Los errores del primer intento fueron, sobre todo, colores hexadecimales corruptos a mitad de cadena (`#264 53`, `#5bc-0be`, `#f-thanee`), el elemento raíz sin `xmlns` (el saneador exige el espacio de nombres), ids repetidos, y figuras que se salen del lienzo (la mesa en los 3 estilos y la ventana en plano y pictograma agotaron los 3 intentos por eso). La instrucción «la base apoya en y=104» se leyó como «el borde superior en 104» (el carro quedó pegado al fondo del lienzo).
2. **Lo válido no es lo reconocible.** De 32 SVG libres válidos, solo 2 se reconocen sin duda (un edificio y una casa en pixel art, el estilo más fácil porque son rectángulos). Los demás son manchas con partes sueltas: un perro sin patas unidas, un tren que parece un edificio, una persona de pie sin cuello ni brazos. **Sin una comprobación visual el saneador deja pasar basura válida**; por eso el juicio de reconocibilidad no se puede automatizar con el 4B (no se midió un crítico por imagen) y la plantilla evita el problema.
3. **Los reintentos ayudan poco** (de 20 a 32 válidos) y cuestan mucho: la mediana de un reintento es otra llamada de 30 a 100 s. El caso extremo fue la bicicleta en pixel: 3 intentos, 709 s y 7 800 tokens, sin SVG válido.
4. **La plantilla es rápida y estable**: 4,6 s por entidad, 35 tokens de salida, 41 de 42 reconocibles. Las dos veces que no fue perfecta fueron fallos de la **capa de la prueba**, no del modelo: (a) el 4B escribe `"5"` y `"true"` como texto y la primera versión del validador los rechazó (3 intentos fallidos del edificio hasta añadir coerción de tipos; la corrida previa se conserva en `resultados/previo-sin-coercion/`); (b) el umbral «menos de 3 formas» de la comprobación de render rechazó el pino en pixel (2 paths porque el pixel agrupa celdas del mismo color), arreglado a «menos de 2» y repetido solo ese caso. Lo dudoso restante es la ventana en pixel (el blanco sobre fondo claro se pierde).
5. **El LLM elige bien el contenido**: pasó «caminando» a `pose: walk`, «gato» y «perro» a `animal` con la especie correcta, «velero» a `sailboat`. Se equivocó en cosas menores: eligió `pine` para «árbol frondoso» (la plantilla `round` era mejor) y puso el collar `gray` sin que nadie lo pidiera; no se midió la fidelidad de cada parámetro más allá de la validez. Para personas, el 4B repite los mismos valores (tono `tan`, pelo corto negro) en las dos pruebas: **la diversidad hay que pedirla desde la memoria estructurada**, no esperarla del modelo.
6. **Los tres estilos salen casi gratis de la plantilla** (mismo juicio en plano y pictograma; el pixel pierde contraste con colores claros). Con el SVG libre, cada estilo es un problema distinto: el pixel libre no cuadra la rejilla y el pictograma libre mezcla formas.
7. **Tiempo**: ≈ 107 s por entidad libre equivalen a ≈ 12 tokens/s (el modelo estaba solo, con Brave renderizando entre llamadas). Un proyecto con 8 entidades por SVG libre costaría unos 15 minutos y no sería fiable; con plantilla, unos 40 segundos.

Hojas de contacto, con los PNG por entidad, en `pruebas/entidades/qwen3_4b-instruct-2507-q4_k_m/` (`hoja-libre-flat.png`, `hoja-libre-pixel.png`, `hoja-libre-picto.png`, `hoja-plantilla-flat.png`, `hoja-plantilla-pixel.png`, `hoja-plantilla-picto.png`). El JSON de cada entidad (intentos, errores, tokens, SVG) está en `bench/entidades/resultados/qwen3_4b-instruct-2507-q4_k_m/`.


## 3. Paquetes de estilo

Un **paquete de estilo** (`StylePack`) es una carpeta de **datos** que convierte «una historia» en «un tipo de video». Hoy el playbook ya tiene `styles/*.json` (paleta, tipografía, tokens `--tok-*`); el paquete lo amplía sin cambiar de principio: el compilador lee datos, no código.

### 3.1 Qué contiene

```text
styles/<id>/            (empaquetado en la app y, para los del usuario, en ~/.ferimenty/styles/<id>/)
  pack.json             manifiesto: id, version, nombre, descripcion, licencia, contract_min, kind
  palette.json          tokens de color (--tok-*), contraste verificado, variantes de ambiente (dia, noche)
  stroke.json           grosor, contorno, sombra, rejilla (pixel: celda de 4), render (crispEdges o no)
  type.json             familias (OFL, empaquetadas), pesos, tamaños en px, tracking, reglas de titular y de subtitulo
  backdrops/*.svg       fondos saneados (ciudad, cuarto, calle, cielo estrellado) con zona segura y linea de suelo
  entities/*.svg        catalogo de entidades listas (saneadas) con rig opcional y puntos de anclaje
  rigs/*.json           esqueletos: articulaciones, longitudes, topes de angulo, partes intercambiables
  shots/*.json          plantillas de plano (general, medio, primer plano, panel, fila de pictogramas, ventana)
  banned.json           reglas BANNED: palabras, formas y combinaciones prohibidas del estilo
  motion.json           presets de animacion (entrada, aproximacion, llamada, barra, revelado) por nombre
  preview/*.png         vista previa para el selector (3 fotogramas generados por la propia app)
```

| Pieza | Para qué sirve | Ejemplo en las referencias |
| --- | --- | --- |
| Paleta | Tokens, no hexadecimales sueltos; el saneador solo deja pasar colores de la paleta del paquete | Ref 1 negro con celeste, lila, verde, durazno por rol; ref 2 morado nocturno con amarillo de ventanas |
| Trazo | Contorno y forma de render | Ref 3 sin contorno y con trama de puntos; ref 2 sin contorno y a rejilla |
| Tipografía | Fuente de titular y subtítulo; todas con licencia libre y empaquetadas | Ref 1 condensada en mayúsculas; ref 2 fuente de píxeles |
| Fondos | Mundo persistente: se elige una vez por proyecto y cada escena lo hereda | Ciudad de las refs 2 y 3 |
| Esqueletos | Poses y expresiones sin redibujar | Cavernícola de la ref 3, pentester de la ref 2 |
| Plantillas de plano | Composición determinista de Rust (ya existe desde v12) | Fila de 4 pictogramas, ventana con tres productos, círculo con llamada |
| BANNED | Prohibiciones del estilo (p. ej. sin degradados en pixel; sin contorno grueso en tipográfico) | Se aplican en el compilador y en la autocrítica |
| Presets de animación | Nombres que el motor animado (v11) entiende | `reveal-sequence`, `approach`, `callout-draw`, `meter-fill` |

### 3.2 Paquetes iniciales

| Id | Qué es | Protagonista | Base visual | Referencia |
| --- | --- | --- | --- | --- |
| `mascotas` | **Mascotas y células con accesorios** (el actual: 5 personajes, 7 atuendos, 7 poses de acción, 6 fondos, 10 props) | Células, defensas, sabio, doctor, enemigo | Vector plano con contorno | Hoy en `main` (v10 a v13); se migra a paquete sin cambiar su dibujo ni sus hashes |
| `personas` | **Personas**: ilustración plana diversa | Persona de cuerpo entero con rig: tonos de piel, peinados, ropa, edades (niño, adulto, mayor), complexión (delgada, media, ancha), accesorios | Vector plano sin contorno o con contorno fino; fondos de interior y exterior | La plantilla `person` de la prueba (sección 2) es el punto de partida |
| `pixel` | **Pixel art 8-bit** | Sprites de 16 a 32 celdas de alto con rig reducido | Rejilla de 4 unidades, paleta de 8 a 16 colores, `crispEdges`, fuente de píxeles | Ref 2 |
| `tipografico` | **Tipográfico con pictogramas por rol** | Pictogramas de silueta, uno por rol, sin cara | Fondo oscuro, titular grande con palabras que se iluminan, etiquetas pequeñas, rejilla de figuras | Ref 1 |
| `arquetipo` | **Ilustración plana con personaje arquetipo** | Un arquetipo de cuerpo entero (cavernícola, médico, soldado, científico) con atuendo y rig, sobre una ciudad o paisaje | Vector plano sin contorno con trama, color saturado, suelo claro | Ref 3 |
| `libre` | **Libre**: el LLM dibuja cada elemento (con las plantillas como primera opción y el SVG libre como último recurso) | Lo que pida la historia | Paleta del proyecto, trazo plano | La estrategia 1 de la prueba |
| `sin-personas` | **Ilustración sin personas** (objetos, lugares, diagramas) | Ninguno; el sujeto es un objeto o un lugar | Plano, con fondos y pictogramas | Pedido del dueño («a veces ilustraciones sin personas») |

El selector de creación muestra una tarjeta por paquete con tres fotogramas de vista previa (la propia app los renderiza con la misma historia de ejemplo), el nombre, una línea de «sirve para» y, si lo hay, un aviso de calidad medida (por ejemplo «Libre: el dibujo puede salir dudoso»).

### 3.3 Cómo se extiende por datos, sin recompilar

1. **Todo es dato validado**: JSON con esquema, SVG por el saneador de la sección 6, fuentes con licencia declarada. No hay código ni scripts en un paquete; por eso instalar uno no ejecuta nada.
2. **Dos orígenes**: incluidos en la app (los de arriba) y del usuario en `~/.ferimenty/styles/`. Al arrancar, el cargador valida cada paquete (esquema, límites, saneador, contraste mínimo, `contract_min <= CONTRACT_VERSION`); uno inválido no se carga y se informa con el motivo (no rompe el arranque).
3. **Herencia por dato**: `pack.json` admite `extends: "<id>"` y sobrescribe piezas (paleta, fondos, rigs); un paquete nuevo puede ser una paleta y dos fondos sobre el esqueleto de `personas`.
4. **Versión y hash**: el proyecto guarda `style_pack: {id, version, sha256, origin}`. Si el paquete cambia, el proyecto avisa («este proyecto usa `pixel` 1.0 y hay 1.1») y no cambia solo; el usuario decide actualizar (las escenas se re-renderizan y se invalidan sus hashes de render).
5. **Extensión de entidades**: soltar un SVG en `entities/` de un paquete lo añade al catálogo; se sanea al cargar y se indexa por alias en español para la recuperación léxica (la misma de v13) y por incrustación (`nomic-embed-text`, ya instalado) como segundo paso.

### 3.4 Lo que NO es un paquete

No es un tema de la interfaz ni un preset de voz. No decide el guion (eso es v8), solo cómo se **ve** y cómo se **mueve**. La música y la voz siguen siendo ajustes del proyecto.

## 4. Registro de entidades por proyecto

### 4.0 La memoria de historia es la fuente única de las entidades

Indicación del dueño: las entidades no se inventan en la etapa de imágenes; **salen de la memoria de la historia** que ya existe en SQLite ([MEMORIA-HISTORIA](MEMORIA-HISTORIA.md), [CAMBIO-8](CAMBIO-8.md)). Hoy `ScriptVersion.continuity: Option<StoryContinuity>` guarda `protagonist`, `characters`, `locations` (con `light`, `time_of_day`, `weather`, `colors`, `objects`), `recurring_props`, `tone`, `motifs` y `meta` (hash del texto, extractor), junto a la vista corta `story_memory` (`setting`, `cast`, `style`) que consumen la segmentación y el `SceneBrief`; la versión que toma el brief es la **aprobada por el usuario**. Se verificó leyendo `crates/ferimenty-domain/src/model/script.rs`. Lo que **falta** para dibujar un carro o un perro:

| Hueco actual | Consecuencia |
| --- | --- |
| No hay **tipo** de entidad; un animal o un carro solo cabe en `recurring_props` (nombre, descripción, dueño) | No se sabe qué plantilla usar |
| `appearance` es **texto libre** (`String`) | El dibujo depende de interpretar prosa; dos escenas pueden entenderla distinto |
| `characters` y `recurring_props` **no tienen id** (solo `locations.id`) | No hay clave estable para el dibujo |
| No hay **estado por beat** (dónde está, qué tamaño, si entra) | El director lo adivina en cada escena |
| El dibujo no se guarda con la versión del guion | No hay consistencia ni reproducibilidad |

**Cambios aditivos de v16** (todo `serde(default)`; un proyecto v14 abre sin migrar datos; ojo: las estructuras actuales usan `deny_unknown_fields`, así que un binario anterior no abre un guion con `entities`, lo normal en un contrato aditivo):

1. **`StoryContinuity.entities: Vec<ContinuityEntity>`** es la lista canónica:
   `{id, kind, name, aliases, role, inferred, visual: VisualSpec, user_edited}` con `kind` en `person | animal | vehicle | building | place | object | creature` (criatura cubre las células y mascotas del paquete `mascotas`).
2. **Descripción visual ESTRUCTURADA** (`VisualSpec`, con `notes` libre de hasta 120 caracteres solo como complemento). Los valores son **las mismas enumeraciones que los parámetros de las plantillas** de la prueba (sección 2), de modo que memoria a plantilla no necesita que el LLM «traduzca» otra vez:

| `kind` | Campos estructurados |
| --- | --- |
| `person` | `age` (niño, joven, adulto, mayor), `skin` (4 tonos), `hair_style` (corto, largo, moño, calvo, rizado), `hair` (color), `top` y `bottom` (colores), `outfit` (atuendo del catálogo, v10), `accessories` (gafas, sombrero, mochila u otros del catálogo), `build` (delgada, media, ancha) |
| `animal` | `species` (perro, gato, ...), `coat`, `pattern`, `collar`, tamaño |
| `vehicle` | `type` (sedán, furgoneta, camioneta, bus, bicicleta, tren, barco, avión), `color`, `accent`, rasgos (por ejemplo `lights_on`) |
| `building` | `type` (edificio, casa, torre), `floors`, `color`, `roof`, `windows` |
| `place` | `light`, `time_of_day`, `weather`, `colors`, `objects` (ya existen en `ContinuityLocation`), `backdrop` del paquete |
| `object` | `type`, `color`, `owner` |
| `creature` | `symbol_id` y `accessories` (el modelo actual de `cast`) |

   Un `kind` o un valor fuera de la enumeración del paquete se rechaza con pista (ENT-1), igual que hoy `unknown_asset`.
3. **Proyección, no duplicación.** `protagonist`, `characters`, `locations` y `recurring_props` se **conservan** para los lectores actuales (prompts del guion, MCP, `story_memory`), pero pasan a ser una **vista derivada** de `entities` que Rust regenera; nada la edita por separado, así no hay dos fuentes que diverjan (la razón por la que Trinity eligió SQLite como única memoria). Los proyectos sin `entities` se **migran al leer**, de forma determinista: protagonista y personajes pasan a `person`, locaciones a `place`, objetos a `object`; el texto de `appearance` se lee con un léxico (color y prenda, «gafas», «mochila», «mayor»...) y lo que no se entiende queda en `notes`.
4. **Id estable**: `id = slug(name)` con sufijo numérico si choca, asignado una vez y nunca reciclado; los renombrados cambian `name`, no `id`.
5. **El dibujo viaja con la versión del guion.** `ScriptVersion.entity_drawings: {entity_id: {sha256, source, template?, params?, model?, attempts, pack: {id, version}, locked, revisions[<=10]}}` en SQLite; el SVG saneado es un archivo del proyecto direccionado por hash (`entities/<sha256>.svg`). La versión **aprobada** fija los hashes que usan las escenas; un borrador posterior no los cambia (la misma regla que ya aplica a las anclas).
6. **Editar la memoria**: cambiar un campo estructurado, renombrar o añadir una entidad crea una **revisión** de la continuidad (`meta.revision += 1`, `user_edited` en la entidad) sin tocar el texto del guion ni su hash. Si el extractor se vuelve a ejecutar, **fusiona por id y nunca pisa** una entidad `user_edited`.

### 4.0.1 Segmentación: quién, dónde y en qué estado

El segmentador (hoy recibe nombres y símbolos del reparto) pasa a recibir la lista de entidades con `id`, `kind` y `name`, y marca **por beat**:

```text
Beat.place:   "loc-camino"                                  (id de ContinuityLocation; hereda el anterior si falta)
Beat.staging: [ { entity: "ent-carro-1",
                  state: enter | stay | exit,
                  depth: far | mid | near,                  (lista cerrada; el 4B solo elige)
                  side:  left | center | right,
                  scale: derivado por Rust de depth o de un verbo de movimiento } ]
```

El LLM solo elige **identificadores y valores de listas cerradas**; Rust completa lo demás (por léxico: «se acerca» da `far` a `near` y `scale` 0,4 a 1,0 entre el beat que lo dice y el siguiente; «se aleja» al revés; «entra» da `state: enter`) y arrastra el estado de un beat al siguiente (sección 5.1). El **director de escena (v10) parte de `staging`**: recibe quién está, dónde y en qué estado, y solo añade acción visual, pose y elementos de detalle; no decide el reparto. `staging` se guarda con el beat en SQLite junto a la versión del guion.

### 4.0.2 Cobertura contra la memoria

Se extiende la validación de v10 y v13 (que mide narración contra el léxico del catálogo) con la **lista de entidades del beat**:

- `expected = menciones léxicas de la narración (nombre y alias de cada entidad, sin tildes, por prefijo) ∪ staging.entity`.
- Errores o avisos nuevos: `entity_missing` (mencionada o en `staging` pero sin dibujar en `spec.entities`), `entity_unknown` (un id de `staging` o de `spec` que no existe en la memoria: error, el `autofix` lo quita), `entity_extra` (dibujada y no mencionada: aviso) y `entity_gap` (sin dibujo resuelto: pasa a `catalog_gap`).
- Métrica `entity_coverage = dibujadas ∩ expected / expected` por beat y por proyecto, en `report.metrics`, y reintento puntual como en v13 que nombra las entidades que faltan.
- Prueba determinista sin LLM: una narración con «se acerca un carro» y memoria con `ent-carro-1` debe fallar con `entity_missing` si la spec no lo dibuja.

### 4.0.3 Cuando el extractor de 4B falla

Hoy un fallo del extractor no tumba la aprobación: queda el aviso `memory_fallback` y el flujo sigue. Para entidades:

1. **Reintento** con el hallazgo (como el guionista).
2. **Fallback determinista** (sin LLM): un léxico de sustantivos por tipo (vehículos: carro, auto, coche, camión, bus, moto, bicicleta, tren, avión, barco; animales: perro, gato, caballo, pájaro...; edificios: casa, edificio, torre, escuela; objetos que ya reconoce la v13), más **nombres propios** (palabras con mayúscula que no abren frase) como `person`, y el color o adjetivo más cercano («carro rojo», «anciana») para rellenar `VisualSpec`. Todo se marca `inferred: true` y con valores por defecto de la plantilla.
3. **Lo que ni el léxico conoce** (un sustantivo raro) no se inventa: queda como `entity_gap` visible en la pantalla de entidades con un botón «añadir entidad».

### 4.0.4 Pantalla de entidades (antes de generar imágenes)

Entre aprobar el guion y generar imágenes hay una **pantalla de entidades**: una fila por entidad con vista previa (se dibuja en el paquete activo con plantilla o catálogo, sin llamar al LLM, por lo que es instantánea), campos estructurados editables con listas desplegables, en qué beats aparece, avisos (`inferred`, `entity_gap`) y acciones: añadir, quitar, **fusionar** dos entidades que son la misma, marcar protagonista, regenerar o reemplazar el dibujo. «Usar tal cual» confirma sin editar. Es la defensa contra lo que más molestó al dueño: un dibujo equivocado que se descubre cuando ya se renderizaron 30 imágenes. El mismo panel queda disponible en el editor v9 durante toda la vida del proyecto.

### 4.1 Idea

Cada personaje, animal, vehículo, edificio, objeto o lugar se **resuelve una sola vez**, se guarda con un **id estable** y se **reutiliza** en todas las escenas. Así «el carro» de la escena 3 es el mismo dibujo que el de la escena 7 (misma silueta, mismos colores, mismo hash). El LLM nunca redibuja una entidad por escena.

### 4.2 Registro (proyección de la memoria más sus dibujos, aditivo en v16)

El registro **no es otro almacén**: es la unión de `StoryContinuity.entities` y `ScriptVersion.entity_drawings` de la versión aprobada, más los archivos SVG direccionados por hash. La estructura de abajo es su vista de lectura (API y editor).

```text
Project.entities: [ Entity ]                       (serde(default), omitido si vacio)
Entity {
  id:       = id de la entidad de la MEMORIA (4.0); estable; lo referencian beats y escenas
  class:    character | animal | vehicle | building | object | place | symbol
  name:     <= 60                («carro rojo», «Lucía»)
  aliases:  <= 8 x 30            palabras de la narracion que lo invocan
  source:   pack | symbol | template | llm-free | user | host
  resolved: { template?, params?, pack_entity?, symbol_id?, prompt_hash?, model?, attempts }
  svg:      ruta a entities/<id>.svg dentro del proyecto (ya saneado)
  sha256:   hash del SVG saneado
  thumb:    miniatura PNG (256 x 256)
  rig:      { skeleton, pose?, expression? } | null
  anchor:   { ground: [x, y], bbox: [x, y, w, h] }
  locked:   bool                 el usuario la fijo; no se regenera sola
  style_pack: { id, version }    con el que se resolvio
}
```

El SVG se guarda **ya saneado y con ids prefijados** (`ent-carro-1--wheel-front`) para que dos entidades en una escena no choquen y ningún id de una entidad pueda sobrescribir los del compilador.

### 4.3 Cascada de resolución

Para cada entidad de la memoria sin dibujo (o cuyo `VisualSpec` cambió), el resolutor prueba en este orden y se detiene en el primero que sirve:

1. **Catálogo del paquete** (`entities/`): coincidencia léxica con alias y, si no, por incrustación. Es lo más barato y lo más consistente con el estilo.
2. **Biblioteca de símbolos** (v13, 821 iconos Tabler): para iconos y pictogramas (ref 1) y para objetos pequeños.
3. **Plantilla paramétrica** (estrategia 2 de la prueba): el LLM solo elige plantilla y parámetros; el dibujo lo hace el código. Cubre carro, edificio, casa, perro, gato, árbol, avión, bicicleta, barco, tren, persona (pie, caminando, saludando), mesa con silla y ventana o teléfono. Se procesa en los tres estilos (plano, pixel, pictograma).
4. **SVG libre del LLM** (estrategia 1): solo para lo que ninguna plantilla cubre y solo si el paquete lo permite (`libre`, o el usuario lo acepta). Pasa por el saneador, el render de comprobación, la autocrítica determinista y hasta 2 reintentos.
5. **Hueco explícito**: si todo falla, la entidad queda como `catalog_gap` (ya existe desde v10) con un pictograma genérico de la clase y un aviso en el informe de la escena. Nunca se inventa un dibujo malo sin avisar.

La resolución ocurre **al aprobar el guion** (una vez por entidad, con la `VisualSpec` estructurada como entrada, por lo que la estrategia de plantilla no necesita llamar al LLM), no escena por escena, y se muestra al usuario en la pantalla de entidades antes de renderizar. Si el usuario cambia el `VisualSpec`, se re-resuelve solo esa entidad.

### 4.4 Uso en las escenas (aditivo a `SceneSpec`)

```text
SceneSpec.entities: [ { ref: "ent-carro-1", pos: [x, y], scale, z, flip?, pose?, expression?, enter? } ]
```

El compilador estático emite `<use href="#ent-carro-1">` sobre un único `<defs>` por escena (el `href` es siempre un id interno, ya permitido por ENT-2). Poses y expresiones se logran con el **rig** (ángulos de articulaciones, partes intercambiables) y con **transformaciones** (`translate`, `rotate`, `scale`, `flip`), nunca redibujando: la persona caminando y la persona de pie de la prueba son la **misma plantilla con otros ángulos**, y un carro que se acerca es la **misma entidad** con otra escala y posición en planos consecutivos.

### 4.5 Editor v9: ver, regenerar, reemplazar

Un panel «Entidades del proyecto» lista cada una con miniatura, nombre, clase, origen, en qué escenas aparece y el aviso de calidad. Acciones:

| Acción | Efecto | Qué se invalida |
| --- | --- | --- |
| Ver | Muestra el SVG, sus ids y la plantilla y parámetros usados | Nada |
| Regenerar | Nueva elección de parámetros (o nuevo SVG libre) conservando el **id**; muestra antes y después y pide confirmar | Los renders de las escenas que la usan |
| Reemplazar | Elegir del catálogo o la biblioteca, o subir un SVG (pasa por el saneador) | Igual |
| Editar parámetros | Cambiar color, peinado, edad, etc. de una plantilla sin llamar al LLM | Igual |
| Fijar (`locked`) | La entidad no cambia aunque se regenere el proyecto | Nada |
| Renombrar y alias | Cambia lo que la narración invoca | Resolución de escenas pendientes |

Es el mismo principio que el rehacer escena de v9: la acción se ve, se confirma y se puede deshacer volviendo a la versión anterior del registro.

### Identidad al girar

En Simple y eficaz y Cómic cálido, el retrato frontal y las vistas alternativas comparten la paleta del personaje, incluso si falta `look`. La ficha reconoce también «pelo castaño recogido» y «melena atada». La ceja y la boca de perfil siguen la expresión incluso en el fotograma fijo. La vista lateral distingue barba y bigote, dibuja las gafas desde la sien y deja libre el ojo con pelo largo o bob. La nuca respeta el pelo rapado, corto o largo. Los hombros de espalda siguen las proporciones de cada estilo.

El vestido, la sudadera, la camisa, el abrigo y el suéter tienen costuras o adornos según el ángulo. La corona, el casco, el gorro, la banda, la capa y la bata tienen siluetas alternativas. Los rasgos de la cara se ocultan de espaldas. Las composiciones `looking-out` y `steps-into-depth` usan la misma figura de espalda. La identidad entre escenas depende de que la memoria suministre el mismo `look` y `outfit`.

### Orientación y ambiente

Desde `scene-compiler/24` y `motion/10`, los tres campos opcionales viven en la raíz de SceneSpec. Al omitirlos se conserva la vista previa.

- `viewpoint` admite `profile-left`, `profile-right`, `back`, `turn-left`, `turn-right` y `turn-away`. Usa una figura local en Simple y eficaz o Cómic cálido, sin otra relación física. La imagen fija muestra la postura final. La animación alterna dibujos de frente, lateral y espalda con extremidades articuladas.
- `elevation` admite `high` y `low`. La perspectiva se aplica al arte 2D y conserva los rótulos planos.
- `atmosphere` acepta hasta cinco entradas distintas entre `vegetation`, `wind`, `rain`, `water` y `smoke`. Los elementos se sitúan detrás del reparto. El agua añade reflejos sobre el fondo existente. Para un personaje de cuerpo entero, mar abierto con agua añade un muelle y ciudad con humo añade una azotea.

### Iluminación dinámica

En `scene-compiler/23` y `motion/9`, la sombra proyectada reutiliza la geometría articulada de la figura y cambia de longitud e inclinación. La cara y la ropa reciben luz lateral. Los pisos de habitación, biblioteca, cafetería, cocina, pasillo y oficina permiten un reflejo degradado. Se excluyen los escalones del reflejo y se omiten las proyecciones cuando falta un apoyo de suelo. El acabado del piso procede de la categoría del lugar. La iluminación es una aproximación vectorial.

### Expresiones en movimiento

En `scene-compiler/22` y `motion/8`, `cast[].expression` dirige la curva de la boca, la apertura de los ojos, las cejas, la mirada y la inclinación de la cabeza. `happy`, `joy` y `relieved` producen una sonrisa gradual. `surprised` abre ojos y boca, `sad` y `worried` bajan la mirada y `scared` añade una mirada inquieta. La voz dirige la apertura de los labios al hablar. La mirada conserva la orientación del diálogo o se dirige a la acción.

Si una figura sola tiene expresión neutra o tranquila, el director puede interpretar una señal explícita de la narración, por ejemplo «sonríe» o «está asustada». Una emoción ambigua o negada no fuerza el cambio.

### Manos y articulaciones

Desde `scene-compiler/19`, las figuras frontales de Simple y eficaz y Cómic cálido dibujan dos segmentos por brazo y pierna. Las posiciones de hombro, codo, muñeca, rodilla y tobillo dependen de la pose. Desde `scene-compiler/26`, los seis estilos terminan cada brazo en un círculo centrado en la muñeca. La posición del brazo expresa el gesto sin dibujar dedos. En Plano nocturno la cara tiene dos ojos, las mangas llegan al hombro y las piernas terminan en zapatos. Al escribir o cubrirse los oídos, las manos pasan por delante del cuerpo. La ficha de aspecto sigue definiendo la piel y las mangas.

Desde `scene-compiler/20`, el SVG local conserva las coordenadas de cada articulación y agrupa cara, torso y accesorios. En [Animado](../video-exportaciones.md#movimiento-de-personajes), `motion/6` calcula cada pose desde esas coordenadas y el tiempo solicitado. El brazo interior del abrazo se muestra durante la aproximación y se pliega tras el torso.

Desde `scene-compiler/21` y `motion/7`, las cejas se mueven independientemente de la nariz. La boca, la cabeza y las cejas responden a una curva numérica de voz. La figura y su sombra comparten el desplazamiento y la escala del [recorrido](ESCENAS-FIDELIDAD.md#recorridos-de-un-personaje).

Las [interacciones de dos personajes](ESCENAS-FIDELIDAD.md#interacciones-de-dos-personajes) comparten un plano de suelo y una escala. En un abrazo los brazos visibles se dibujan después de los dos torsos. En una entrega las dos manos circulares sostienen una sola pieza.

### Rasgos y vestuario de los personajes

Desde `scene-compiler/18`, el aspecto de un personaje admite tres campos opcionales junto al peinado y los colores. El generador local los obtiene de la descripción en español, por ejemplo «pelo corto, piel morena, bigote y camisa azul». Se conservan en la ficha del reparto y en la especificación de escena. Los proyectos antiguos pueden omitirlos.

| Campo de `look` | Valores | Representación |
|---|---|---|
| `skin` | `light`, `medium`, `brown`, `dark` | Tono explícito para la piel donde el estilo la dibuja. Si falta se conserva la paleta de la variante. |
| `facial_hair` | `beard`, `mustache` | Barba o bigote del color del pelo. |
| `garment` | `shirt`, `hoodie`, `dress`, `coat`, `sweater` | Camisa, sudadera, vestido, abrigo o suéter. La prenda puede coexistir con gafas u otro accesorio. |

Las figuras frontales de **Simple y eficaz** y **Cómic cálido** tienen cortes y detalles de ropa propios, vello facial y 13 combinaciones de cejas y boca. Los demás estilos conservan sus formas específicas. La ficha admite una prenda principal. En un plano automático centrado en el reparto, si el único objeto es un icono de esa misma prenda y la narración no la menciona, se omite el duplicado. Una prenda que interviene en el relato puede seguir apareciendo como objeto.

### Memoria visual entre proyectos

En **Nuevo proyecto → Personajes de otro proyecto**, elige la historia de origen. Con **Reparto nuevo** se empieza sin personajes heredados. En la API de creación se usa `ajustes.ia.cast_from_project` y en MCP se usa `create_project.cast_from_project`. Si el origen no existe o carece de personajes con nombre, la creación devuelve un error.

Ferimenty obtiene del origen hasta 64 fichas a partir del reparto heredado, la continuidad y la memoria del guion aprobado y los personajes registrados. Cada ficha guarda nombre, descripción de hasta 320 caracteres, aspecto y, cuando corresponde, un accesorio. Se aprovecha el aspecto de una escena cuando se puede identificar al personaje sin confundirlo con otro del mismo símbolo. La copia se guarda en `ajustes.ia.visual_cast`. El servidor calcula este campo y lo conserva al editar ajustes. Cambiar el original después de crear la continuación no modifica la copia.

Usa los mismos nombres en el nuevo guion. La coincidencia admite cambios de mayúsculas, acentos y espacios. El director recibe la descripción y la ilustración local reutiliza los rasgos. Se respetan el aspecto manual y las indicaciones de quitar accesorios, como «sin gafas». La copia no incluye los archivos SVG o PNG originales. Para el dibujo externo, consulta [la guía de continuidad](IA-EXTERNA-ILUSTRACION.md#continuidad-del-reparto).

## 5. Mundo persistente, estado entre escenas y animación

### 5.1 Qué se mantiene

- **Mundo** (`Project.world`): fondo elegido del paquete, ambiente (día, noche, color), props fijos y entidades presentes con su posición base. Una escena que no dice nada **hereda** el mundo de la anterior; solo guarda lo que **cambia** (`world_delta`). Rust calcula el mundo resuelto de cada escena plegando los deltas en orden (determinista, sin LLM).
- **Estado** (`world.state`): pares clave y valor tipados (`meter.defensas = 69`, `flag.ia_prohibida = true`). Una barra o un cartel leen su valor del estado, no de la narración; así «100 % a 69 %» es un cambio de estado en la escena 3 que todas las siguientes heredan.
- **Personajes persistentes**: son entidades del registro presentes en el mundo; entran y salen con `enter` y `exit`.

### 5.2 Qué es spec y qué es animación

Regla: **la spec dice QUÉ hay y en qué estado está en cada imagen; la animación dice CÓMO se llega de un estado a otro dentro o entre imágenes.** La spec es estática y suficiente para el motor estático (una imagen por PNG); la animación es opcional y vive en el motor animado (v11).

| Elemento de las referencias | Spec (aditiva a `SceneSpec`, v16) | Animación (motor animado v11 y preset del paquete) |
| --- | --- | --- |
| Fondo de ciudad que persiste | `world.backdrop` y `world_delta` | Paralaje leve y parpadeo de ventanas (preset) |
| Personaje que persiste | Entidad en `world` con `pos`, `pose` | Respiro, parpadeo, cambio de pose con anticipación (character.md) |
| Barra «DEFENSAS 100 % a 69 %» | `meters: [{id, label, value 0..100, style: bar\|segments}]`; `value` en `world.state` | `meter-fill`: el relleno recorre de `value_prev` a `value` (el **valor previo** sale del estado heredado) |
| Barra «300.000 AÑOS» segmentada | `meters` con `style: segments` | Relleno por segmentos |
| Objeto que entra (cohete, carro que se acerca) | `entities[].enter: {from: left\|right\|top\|bottom\|far, to: pos, scale_to}` | `approach` o `enter`: interpola `pos` y `scale` con curva de aterrizaje lento |
| «Se acerca un carro» en **planos consecutivos** | La **misma `ref`** con `scale 0.4` y `pos` lejana en el plano k y `scale 1.0` y `pos` cercana en el k+1 | Con motor estático: dos imágenes que cuentan el acercamiento; con motor animado: transición continua |
| Llamada con línea y etiqueta | `callouts: [{target: ref\|[x,y], label <= 28, side}]` | `callout-draw`: la línea se traza y aparece la etiqueta |
| Pictogramas que se revelan en orden | `reveal: [{ref\|panel, order}]` con `reveal_at: word-index` opcional | `reveal-sequence`: se iluminan al ritmo de la palabra (usa la alineación de la voz v14) |
| Cartel, bloque «?», ventana de navegador | Entidades de clase `object` o plantilla `device` con `content` | Entrada `pop` |
| Cambio de ambiente (morado a verde) | `world_delta.ambient` | Fundido de paleta |

Sin motor animado, todo lo que dice «animación» se degrada a **dos estados estáticos** (antes y después), que es lo que el dueño pidió («imágenes estáticas que acompañan lo narrado»). La spec nunca depende de la animación.

### 5.3 Qué decide Rust y qué el LLM

El LLM sigue eligiendo qué se muestra (sujeto, acción visual, elementos) con campos cortos (v10). Rust resuelve entidades, hereda el mundo, aplica verbos de movimiento por léxico (`se acerca`, `entra`, `sube`, `se aleja`) y coloca todo con las plantillas de plano. Un 4B no coloca bien un plano; con el mundo persistente tampoco recordaría el 69 %: el estado lo guarda el código.

## 6. Selección del paquete por defecto

Al crear el proyecto se **sugiere** un paquete leyendo la idea (`prompt_inicial`) y se muestra **por qué**.

| Señal en la idea | Paquete sugerido |
| --- | --- |
| Roles, siglas, cifras, «qué hace cada uno», listas, definiciones | `tipografico` |
| Hackeo, empresa, ciudad, videojuego, retro, ciberseguridad, servidores | `pixel` |
| Historia de la humanidad, época, arquetipo (cavernícola, médico, soldado), civilización, evolución | `arquetipo` |
| Personas con nombre y situaciones cotidianas, relatos, familia, trabajo | `personas` |
| Cuerpo humano, células, microbios, defensas, vacunas | `mascotas` |
| Producto, objeto, lugar, proceso, sin personajes | `sin-personas` |
| Ninguna señal fuerte | `personas` (el nuevo predeterminado, decisión del dueño pendiente en la sección 8) |

Cómo funciona: lista de reglas con peso en un archivo de datos del paquete (`signals.json`: lemas sin tilde y peso), suma por paquete y empate al orden fijo de la tabla. La interfaz muestra «Sugerido: **Pixel art 8-bit** porque la idea dice *hackea*, *empresa*, *ciudad* (3 señales)» y deja elegir otro con un clic.

**Por qué no hacerlo opaco**: (1) el estilo cambia todo el video y la elección equivocada cuesta una corrida completa; el usuario debe ver y corregir antes. (2) Una elección explicable se prueba (mismo texto, misma sugerencia) y se calibra con datos; una caja negra no. (3) El dueño lo ve como decisión creativa, no como detalle técnico. (4) La elección vive en el proyecto (`style_pack.origin: user | suggested | default`), así se sabe después quién decidió. Un LLM puede desempatar **solo** cuando las reglas empatan, y debe devolver sus motivos, que se muestran igual.

## 7. Seguridad y licencias

El SVG que escribe un LLM es **entrada no confiable**: puede traer `script`, `href`, `foreignObject`, entidades XML, estilos, referencias externas o simplemente ser enorme (por inyección de instrucciones en el texto de la idea o por una alucinación del modelo).

| Control | Qué hace | Dónde |
| --- | --- | --- |
| Saneador estricto (`sanitize_entity`) | Lista blanca de 9 elementos y atributos con valores validados; sin script, `href`, `style`, `foreignObject`, DOCTYPE, entidades, CDATA, comentarios; `viewBox` fijo `0 0 128 128`; ids `[a-z][a-z0-9-]` únicos; colores solo hexadecimales; `transform` limitado; 16 KiB, 96 nodos, 3 niveles de `<g>`; se vuelve a serializar | Prototipo en `bench/entidades/sanear.py`; producción: ampliar `ferimenty-playbook/src/icons.rs` (mismo estilo que `sanitize_icon`) |
| Paleta | Los colores se miden contra la paleta del paquete; fuera de paleta es aviso, y en el paquete `pixel` y `tipografico` se corrige al color más cercano | Compilador |
| CSP de la escena | Sin cambios: meta CSP cerrada con scripts por hash (ENT-2); `<use href>` solo a ids internos | `ferimenty-domain/src/logic/csp.rs` |
| Entidad como dato, no como HTML | El front muestra la miniatura como `<img>` (el navegador no ejecuta scripts de un SVG dentro de `<img>`) y nunca inserta el SVG en el DOM | Front |
| Aislamiento de ids | Prefijo `ent-<id>--` al incrustar; un SVG no puede capturar ids del compilador | Compilador |
| Límites por campo (ENT-1) | Nombre de entidad 60, alias 8 por 30, hasta 24 entidades por proyecto, hasta 12 por escena | `InputLimits` |
| Hash y registro | El hash del SVG saneado va en el proyecto; un cambio manual del archivo se detecta | Registro |
| Pruebas hostiles **ENT-4** | Las 35 cargas de `bench/entidades/test_sanear.py` (script, `onload`, `xlink:href`, DOCTYPE con entidades, CDATA, comentario, instrucción de proceso, `foreignObject`, `style`, `url(javascript:)`, `data:`, NUL, 97 nodos, 16 KiB, anidación, números enormes...) portadas a `cargo test` más el corpus de SVG del LLM de esta prueba (deben pasar o ser rechazados con motivo), integradas en `scripts/check-security.sh` | Por hacer en E1 |
| Modo LLM anfitrión (MCP) | El SVG que envía un cliente pasa por **el mismo** saneador y los mismos límites; el cliente no tiene un camino rápido | [MCP-LLM-ANFITRION](MCP-LLM-ANFITRION.md) |

### Licencias

- Biblioteca de símbolos: Tabler (MIT), ya en [THIRD-PARTY-NOTICES](../../THIRD-PARTY-NOTICES.md).
- Las plantillas y los rigs de la prueba son código propio del proyecto.
- **Los SVG que genera el LLM**: la titularidad de una obra generada por IA no está resuelta de forma uniforme; se tratan como contenido del proyecto del usuario y se declara en la interfaz que son generados. Pendiente de revisión con abogado junto con los textos legales.
- Fuentes de los paquetes: solo con licencia libre (OFL u equivalente), empaquetadas y listadas en THIRD-PARTY-NOTICES por paquete.
- **Las referencias del dueño son videos de terceros** (marcas de agua, personajes, textos propios): se usan **solo** como referencia de formato y de recursos de movimiento. No se copian sus personajes, rótulos ni marcas; los paquetes `pixel` y `arquetipo` llevan arte propio.
- Paquetes de terceros del usuario: `pack.json` declara licencia y autor; la app los muestra y no los redistribuye.

## 8. Qué NO resuelve un 4B y cómo se mitiga

| Lo que un 4B no hace bien | Qué se vio en la prueba o se sabe | Mitigación |
| --- | --- | --- |
| **Geometría**: proporciones, simetría, que las ruedas toquen el suelo, que el techo cubra la casa | Ver sección 2: el SVG libre colocó piezas fuera de lugar y mezcló lo que es base y lo que es parte | **Plantilla segura**: el código dibuja, el LLM solo elige partes y colores (estrategia 2) |
| **Escribir coordenadas consistentes en varias llamadas** | Cada llamada al SVG libre da otro dibujo | Una sola resolución por entidad, guardada con hash y reutilizada; nunca se redibuja por escena |
| **Tipos de valor**: escribe `"5"` en lugar de `5`, colores fuera de la lista | Con la validación estricta fallaron 3 de 3 intentos del edificio hasta coercionar números y booleanos escritos como texto | Capa JSON tolerante (coerción al tipo del esquema) más reintento con el error exacto |
| **Juzgar su propio dibujo** | No se midió que se autocorrija mirando una imagen | **Autocrítica determinista**: saneador, render no vacío, caja dentro del lienzo, formas mínimas, paleta, ids requeridos presentes; nada que dependa de que el modelo «vea» |
| **Entidades raras** (un sustantivo que ninguna plantilla cubre) | Las 12 plantillas cubren 14 pedidos; fuera de ellas solo queda el SVG libre | Cascada de resolución, SVG libre solo si el paquete lo permite, hueco explícito (`entity_gap`) con pictograma genérico y aviso |
| **Consistencia entre escenas** | No es problema de memoria del modelo si el dibujo se guarda | Registro con id y hash de la memoria (4.0) |
| **Estilo** (pixel art bien hecho, trama de la ref 3) | El pixel por LLM libre no cuadra la rejilla | El estilo lo aplica el renderizador de código sobre las mismas partes (rasterizador de 32 x 32 celdas, pictograma, plano) |
| **Estado a lo largo de la historia** (barra 100 % a 69 %) | Un 4B no recuerda cifras entre llamadas | El estado lo guarda Rust (5.1) |

**LLM anfitrión por MCP** (para quien tenga suscripción a un modelo mayor): el cliente puede enviar el SVG de una entidad por una herramienta (`entity.submit_svg`, rebanada E11) y también los `VisualSpec`; pasa por el mismo saneador y los mismos límites, y queda como `source: host`. Es la vía de **calidad alta** para el estilo `libre`, sin que Ferimenty dependa de ella. Sigue el diseño de [MCP-LLM-ANFITRION](MCP-LLM-ANFITRION.md), que hoy no está implementado.

Lo que **no se puede garantizar** con un 4B ni con estas mitigaciones: que un SVG libre de una entidad inusual se reconozca. Por eso la interfaz muestra el aviso de calidad y la pantalla de entidades deja corregir antes de gastar el render.


## 9. Plan por rebanadas

Estimación en días-persona de un desarrollador (sin medir; el arte de los paquetes incluye diseño). Cada rebanada termina con la medición indicada y una nota en `docs/continuidad.md`. Dependencias: **v15** (densidad de escenas, otro agente; toca `SceneSpec`), **editor v9** (integrado), **motor animado v11** (integrado), **voz v14** (integrada; da la alineación de palabras que usa `reveal`).

| Rebanada | Qué entrega | Criterio de salida verificable | Estimación | Depende de |
| --- | --- | --- | --- | --- |
| E1 | `sanitize_entity` en Rust (porte de `sanear.py`), límites y pruebas **ENT-4** | `cargo test -p ferimenty-playbook --test entity_sanitize` rechaza las 35 cargas y acepta el corpus válido; `scripts/check-security.sh` lo incluye y termina en `OK` | 1,5 | v14 |
| E2 | Contrato **v16**: `Project.style_pack`, `Project.world`, `StoryContinuity.entities` con `VisualSpec`, `ScriptVersion.entity_drawings`, `Beat.place/staging`, `SceneSpec.entities/meters/callouts/reveal/world_delta`, todo con `serde(default)`; migración determinista al leer; vista derivada de los campos antiguos | `CONTRACT_VERSION == 16`; un proyecto v14 abre sin cambios y las `entities` migradas reproducen `protagonist`, `characters`, `locations` y `recurring_props` byte a byte; esquema JSON ampliado | 4,5 | **v15 integrado** (evita colisión en `SceneSpec`) |
| E3 | Cargador de paquetes por datos, `GET /style-packs`, selector con vista previa en la creación del proyecto, paquetes `mascotas` (migrado, mismos hashes) y `personas` | Las 12 escenas del banco de fidelidad con `mascotas` dan el mismo hash que antes; el paquete inválido de prueba no se carga y se informa | 4 | E2 |
| E4 | Plantillas paramétricas en Rust (las 12 de `plantillas.py`, con los tres estilos) y resolutor por catálogo y léxico | Las 14 entidades del banco se resuelven con 100 % de SVG válido y render no vacío; instantáneas visuales por estilo | 6 | E1, E3 |
| E4b | **Extractor ampliado**: el prompt de memoria pide entidades estructuradas; fallback determinista por léxico y nombres propios; fusión por id sin pisar `user_edited` | 10 narraciones con Qwen3-4B real y con el extractor forzado a fallar: porcentaje de entidades mencionadas que la memoria recupera (meta propuesta: al menos 85 % con LLM y 60 % solo léxico; se mide, no se asume) | 3 | E2 |
| E4c | **Segmentación con `staging`**: quién, dónde, estado, profundidad y lado por beat; Rust deriva escala y arrastra el estado; el director parte de ello | En «se acerca un carro» el beat k tiene `far` y el k+1 `near` con la misma `ref`, sin que el director los escriba (prueba determinista y corrida real) | 3 | E2, E4b |
| E5 | Registro de entidades con clave = id de memoria: resolución en cascada con `VisualSpec`, SVG libre como último recurso con autocrítica, hash y revisiones en SQLite con la versión del guion, miniatura y reutilización | La misma entidad en 5 escenas produce el mismo `sha256`; una versión aprobada fija los hashes aunque un borrador regenere; una entidad no resuelta queda como `entity_gap` con aviso | 5 | E1, E2, E4 |
| E5b | **Cobertura contra la memoria**: `entity_missing`, `entity_unknown`, `entity_extra`, `entity_gap`, métrica `entity_coverage` y reintento puntual | La prueba «se acerca un carro» falla sin el carro y pasa con él; la cobertura de entidades sale en el informe | 2 | E4c, E5 |
| E6 | **Pantalla de entidades** (antes de generar imágenes) y panel en el editor v9: vista previa instantánea, campos estructurados, añadir, quitar, fusionar, regenerar, reemplazar, fijar | Editar un color cambia solo esa entidad; regenerar conserva el id, invalida solo las escenas que la usan y se puede deshacer; «usar tal cual» no pide nada | 6 | E5 |
| E7 | Mundo persistente y estado: herencia, `meters`, `callouts`, `reveal` en el motor estático | Tres escenas consecutivas con la barra 100 % a 69 % (la barra de la escena 3 muestra 69 y la 4 la hereda); el fondo es idéntico byte a byte | 5 | E2, E5 |
| E8 | Animación: `enter` y `approach`, `callout-draw`, `meter-fill`, `reveal-sequence` | Con `animated_html`, el carro cruza de escala 0,4 a 1,0 en 1,5 s sin saltos (`verify-render.py`) y el revelado sigue el tiempo de la palabra de la voz | 5 | E7, v11, v14 |
| E9a | Paquete `tipografico` (ref 1) | Una idea con 4 roles produce 4 pictogramas revelados en orden y el titular con palabra resaltada | 3 | E3, E8 |
| E9b | Paquete `pixel` (ref 2): ciudad, edificio con rótulo, 2 sprites, ventana de navegador, barra de estado | Tres escenas con la misma ciudad y la barra bajando; sin degradados (regla BANNED comprobada) | 5 | E7 |
| E9c | Paquete `arquetipo` (ref 3): cavernícola con rig y atuendos, ciudad, cohete, llamada y barra segmentada | Cuatro poses del arquetipo sin redibujar; cohete que entra; llamada sobre círculo | 5 | E7, E8 |
| E10 | Selección sugerida y explicada del paquete | Mismo texto, misma sugerencia (prueba unitaria con 20 ideas); la interfaz muestra las señales | 2 | E3 |
| E11 | Modo anfitrión: `entity.submit_svg` por MCP con el mismo saneador | El cliente MCP de prueba sube un SVG y uno hostil: el primero entra, el segundo se rechaza con motivo | 2 | E1, plan MCP |
| Total | | | **≈ 64** | |

Orden recomendado: E1, E2 (tras v15), E3, E4, E4b, E4c, E5, E5b, E7, E6, E8, E9b o E9c según el dueño, E10, E9a, E11. La **primera entrega útil** son E1 a E5b y E7 (con E6 mínima): personas, animales y vehículos consistentes en el estilo `personas`, nacidos de la memoria y sin animación (unos 34 días).

## 10. Decisiones que debe tomar el dueño

1. **Estilo predeterminado.** ¿`personas` cuando no hay señales (propuesto) o dejar `mascotas`?
2. **Qué paquetes entran en la primera entrega.** Propuesta: `personas` y `mascotas` (E3), con plantillas de entidades. `pixel`, `tipografico` y `arquetipo` son arte propio (13 días entre los tres) y se ordenan por el que el dueño quiera ver primero.
3. **Aceptar el SVG libre con calidad dudosa** en el estilo `libre`, con aviso visible, o permitirlo solo con LLM anfitrión.
4. **Alcance de la plantilla de persona**: tonos de piel, peinados, edades y complexiones listados en 4.0 son una propuesta; el dueño decide la lista final (sensibilidad cultural y estereotipos, por ejemplo cómo se representa un arquetipo como el cavernícola).
5. **Arte propio o encargado** para `pixel` y `arquetipo`, y fuentes (OFL) de cada paquete.
6. **Pantalla de entidades obligatoria u opcional**: propuesta, siempre visible con «usar tal cual» a un clic.
7. **Presupuesto de tiempo por entidad** con SVG libre: la prueba midió minutos por entidad en la Mac de 8 GB; ¿se aceptan o se limita a plantilla en el modo rápido?
8. **Titularidad de los SVG generados** y paquetes de terceros: revisión con abogado junto con los textos legales (Q26).
9. **Orden de v15 (densidad), v16 (este diseño) y modo anfitrión.**


## 11. Dónde está la evidencia

| Qué | Dónde |
| --- | --- |
| Saneador, plantillas, runner y resumen | `bench/entidades/` (`sanear.py`, `plantillas.py`, `render.py`, `run_entidades.py`, `resumen.py`) |
| Cargas hostiles | `python3 bench/entidades/test_sanear.py` (35 rechazadas, 3 válidas aceptadas) |
| Resultados por entidad | `bench/entidades/resultados/qwen3_4b-instruct-2507-q4_k_m/` y la corrida previa a la coerción en `resultados/previo-sin-coercion/` |
| Juicio de reconocibilidad | `bench/entidades/juicio-qwen3_4b-instruct-2507-q4_k_m.json` |
| Hojas de contacto | `pruebas/entidades/qwen3_4b-instruct-2507-q4_k_m/` (en la carpeta local de pruebas) |
| Referencias del dueño | `pruebas/referencias/` |
| Entorno | macOS arm64 (M1, 8 GB), Ollama nativo, Qwen3-4B instruct, Brave 158 headless, Python 3.9.6 |
| Continuidad | [registro](../continuidad.md) |

