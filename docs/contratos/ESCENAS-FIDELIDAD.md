# Fidelidad de las escenas a la narración: diagnóstico y rediseño

Para escenas narrativas locales automáticas, el compilador conserva el lugar si no encuentra un cambio de escenario y consulta la identidad aprobada antes de usar un rol genérico. Hay dibujos para visitante extraterrestre, búho, nave espacial, piedra luminosa, luz azul y linterna. Un contraplano breve con elementos genéricos puede recuperar el motivo anterior. El visitante pequeño comparte suelo con el personaje. La propuesta se valida antes de sustituir la composición. Se conservan las instrucciones manuales y las puestas en escena específicas. La [prueba con 24 escenas](../../pruebas/dani-revision/local-revisado.jpg) muestra el alcance y las repeticiones que aún quedan.

Estado: diseño (2026-11-23); F0 a F3 implementadas el 2026-11-24 (ver «Estado de implementación»). Datos de apoyo: [narraciones de prueba y rúbrica](../../bench/fidelidad/narraciones.json) y [verificador de cobertura](../../bench/fidelidad/cobertura.py). Parte de [Escenas en dos etapas (v7)](ESCENAS-DOS-ETAPAS.md) y de la [ronda 4](../../bench/twil/ronda4/resumen.md); el [playbook](../02-playbook-escenas-png.md) sigue siendo la referencia del compilador.

## Fondo a lo largo de la secuencia

Decisión del 2026-12-22. El fondo de un plano automático lo decide una sola función (`scene_backdrop::resolve`); autor, director y puesta en escena solo proponen.

- El lugar de la secuencia se deriva de los planos anteriores (último fondo, o el destino de un traslado en un plano sin fondo) y, si no hay, de `setting.place`. No se guarda ningún campo nuevo.
- Cambia un lugar confirmado un complemento de lugar («en la cocina», «dentro de su cuerpo») o un traslado con destino conocido. Una palabra suelta no sitúa. Un traslado sin destino deja el plano sin fondo y anota el motivo. Ante la duda, se conserva.
- Después de una salida sin destino, solo la voz fija otro lugar: ni el autor ni el director lo devuelven. Volver a un sitio del propio cuadro («a la mesa») no es salir, y lo que no camina (una carta, el invierno) no se traslada.
- `interior-cuerpo`, `bajo-agua`, `mar-abierto` y `espacio` no se establecen solo por una propuesta.
- La edición del usuario y el arte externo no se reescriben, y su fondo pasa a la secuencia.
- El informe y `direction.place` (solo si es automática) se ajustan al fondo final.
- En un relato, una `title-infographic` sin lista, cifra ni dato declarado no rotula con nombres del catálogo lo que dibuja: Rust marca `hide_labels` en la spec y el compilador lo respeta. No cambia la plantilla, así que conserva personajes, objetos y título, y admite el fondo de la secuencia. El modelo no ve ni escribe ese campo; las specs anteriores no lo traen y conservan su hash; una spec entregada o editada a mano (también por una IA externa) se guarda siempre con rótulos.

Límites: la detección es léxica y en español. La lista de sujetos que no caminan es corta. Las cantidades («los dos») cuentan como lista y mantienen los rótulos. La salida que la memoria de relato detecta para el reparto es independiente de la del fondo. Un recuerdo («los veranos en la montaña») puede contar como lugar, y una forma verbal no prevista deja el lugar anterior.

## Cámara según la emoción

Cuando el segmento tiene un único personaje aprobado y la acción del modelo lo nombra como sujeto, un rol episódico contradictorio no puede sustituirlo en la dirección individual. Por ejemplo, si el director asigna «bosque» como rol a otra figura mientras pide que Inés se gire, prevalece la ficha de Inés. Cuando el modelo omite el reparto, la acción debe confirmar explícitamente el símbolo de la ficha para restaurarlo. Se conservan las notas del usuario y los acompañantes que no representan fondos. La búsqueda de objetos en la narración omite el miedo como sinónimo de fantasma y las direcciones de giro como sinónimos de flecha. La lista automática de elementos visibles también separa de los objetos las etiquetas de miedo y dirección para el protagonista individual. Las peticiones literales de esos objetos siguen disponibles.

Tras resolver la ficha y los accesorios, el motor local propone una cámara para una reacción individual de Simple y eficaz o Cómic cálido. Se usa la emoción del segmento. El tamaño de modelo no entra en el cálculo.

| Emoción | Plano preferido | Movimiento |
| --- | --- | --- |
| Tensión | Primer plano | Acercamiento del 7 % |
| Revelación | Primer plano | Acercamiento del 10 % |
| Calma | General con fondo o medio sin fondo | Alejamiento desde el 104 % |
| Humor | Medio | Alejamiento desde el 107 % |
| Neutral | Se conserva | Se conserva |

Se alterna la escala si coincide con el plano anterior. Los perfiles dejan espacio hacia la mirada dentro de la zona segura. Para los primeros planos individuales con `camera.anchor=focus` se reserva espacio para la cabeza y el pelo durante el zoom y se permite recortar el torso. El foco se calcula con las coordenadas de la figura ya colocada.

La propuesta se valida antes de aceptarla. Se excluyen las direcciones editadas, las notas y acciones del usuario, los datos, el arte y los fragmentos de autor, las escenas con objetos, los desplazamientos y las relaciones físicas. Un foco previo, un anclaje fuera del centro, una intensidad superior a uno o una cámara con temblor también conservan la decisión anterior. El caso local [I01](../../bench/fidelidad/identidad-camara.json) parte de una narración sin especificación precalculada.

## Perspectiva y ambiente

La etapa local compartida por los dos tamaños de modelo interpreta la narración en español tras resolver las acciones. En un plano individual de Simple y eficaz o Cómic cálido con protagonista `cast.0`, «camina de perfil hacia la izquierda bajo la lluvia» combina marcha, `profile-left` y `rain`. «Da media vuelta» pasa por el perfil antes de mostrar la espalda. «De espaldas» empieza ya en esa vista. «Plano picado» y «contrapicado» eligen la inclinación.

Una acción física con `staging` tiene prioridad sobre el giro. La detección respeta las opciones ya pobladas, las notas y acciones manuales, los datos y el dibujo de autor. Reconoce negaciones cercanas por palabras y puede fallar con negaciones largas o metáforas. La brisa en bosque o parque añade ramas y hojas. «Olas» anima reflejos y «humo» activa una chimenea. Se omite la detección de ambiente sobre un PNG local. Para dirigir un caso ambiguo usa los [campos de escena](ESTILOS-Y-ENTIDADES.md#orientación-y-ambiente).

## Acciones con el entorno

En Simple y eficaz y Cómic cálido, usa `solo-reaction`, un personaje con `body=parado`, `hero=cast.0` y plano general. Elige una sola acción en `composition.staging.kind`. La columna de objetos indica qué debe contener `props`. El compilador dibuja los demás elementos en la misma escala que la figura.

| Valor | Narración de ejemplo | Objetos | Movimiento en Animado |
|---|---|---|---|
| `open-door` | Ana abre la puerta. | Ninguno | Alcanza el picaporte y da un paso mientras gira la hoja. |
| `sit-down` | Ana se sienta en una silla. | Ninguno | Baja la cadera al asiento y flexiona las rodillas. |
| `pick-up` | Ana recoge un regalo rojo. | Una pieza portátil | Se agacha y levanta la misma pieza hasta la palma. |
| `climb-stairs` | Ana sube las escaleras. | Ninguno | Alterna los apoyos al subir tres peldaños. |
| `hammer` | Ana golpea el clavo con un martillo. | Ninguno | La herramienta acompaña a la muñeca y el clavo se hunde en tres golpes. |

La dirección local reconoce acciones explícitas en español y evita imponer una acción negada o varias a la vez. Para recoger reconoce regalo, llave, libro, cuaderno, sobre, carta, taza o flor. La especificación manual admite una pieza portátil del catálogo. La escena estática muestra una pose fija. Las acciones usan elementos vectoriales del compilador y no buscan objetos dentro de una fotografía.

## Continuidad en cortes locales

El motor de render calcula una secuencia de planos para la vista previa y el ensamblado. Usa las duraciones de audio ajustadas a fotogramas y comparte el tiempo del cuerpo, los gestos y la trayectoria. El tiempo de voz es local a cada plano. Si todavía faltan audios posteriores, la vista previa solo puede considerar el tramo disponible.

- Se requiere un corte directo, el mismo estilo, formato, plantilla, ubicación identificada y reparto compatible en el mismo orden. Se comparan nombres presentes, símbolos, aspecto y accesorios. El primer plano establece la colocación del reparto y los objetos. Se conserva la escala de plano pedida en el corte siguiente.
- Una expresión neutra conserva la anterior. Una expresión nueva explícita empieza en el plano que la pide. Repetir una acción compatible reparte el movimiento entre los planos. Un plano posterior en reposo puede mantener el final de una recogida, una entrega o una presentación sin duplicar la pieza.
- Una acción distinta, una indicación de que se suelta o guarda la pieza, una pieza incompatible, un cambio de lugar o de reparto, un fundido, una escena dividida o una duración por encima del límite interrumpen la secuencia. La dirección explícita de usuario, las escenas manuales y de cliente MCP y el SVG completo conservan su propia puesta en escena.
- La continuidad se aplica durante el render. La especificación guardada y el PNG de cada escena permanecen disponibles en su forma original.

## Recorridos de un personaje

Para [Animado](../video-exportaciones.md#movimiento-de-personajes), usa una figura frontal en plano general. Con una pose neutra y una sola acción afirmativa, el director reconoce «camina», «corre» o «entra al cuarto». Se conserva la dirección explícita del usuario. En el recorrido, los objetos separados próximos al suelo sirven para calcular el desvío en profundidad. El sistema no extrae caminos ni puertas de una imagen.

## Interacciones de dos personajes

En Simple y eficaz y Cómic cálido, `composition.staging.kind` permite dirigir estos planos. Para una pareja usa la plantilla `duo-dialogue`, dos personajes con `body=parado`, primero a la izquierda y segundo a la derecha. La composición resuelve la escala y la posición de las figuras. El compilador mantiene la ropa y los accesorios.

| Valor | Resultado | Ejemplo de narración |
|---|---|---|
| `facing` | Miradas hacia el otro personaje | Inés y Bruno se miran. |
| `conversation` | El primero gesticula y el segundo escucha | Bruno le dice algo a Inés. |
| `embrace` | Brazos cruzados sobre los dos torsos | Inés y Bruno se abrazan. |
| `handoff` | Un solo objeto apoyado en ambas manos | Bruno le entrega un sobre rojo a Inés. |
| `presenting` | El primero sostiene un objeto, solo o acompañado | Inés muestra una llave. |

Los tres primeros requieren `props` vacío. Para una entrega o presentación se usa un objeto portátil. La selección automática reconoce una acción explícita en español con personajes de símbolos distintos en el reparto del plano. Para entregar se requiere un nombre delante del verbo. También se reconocen «se dan un abrazo» e «intercambian un sobre». Los objetos reconocidos incluyen sobre, carta, llave, libro, cuaderno, flor, taza, boleto, billete y regalo. Si la acción está negada o hay varias acciones de pareja, se evita imponer el encuentro. La dirección manual y el arte completo mantienen su propia puesta en escena.

La imagen fija representa el instante de contacto. En [Animado](../video-exportaciones.md#movimiento-de-personajes), `conversation` cambia de turno cerca de una pausa central de la voz y `embrace` acerca a la pareja antes de cruzar los brazos. En `handoff` la pieza sale de la izquierda, descansa sobre ambas palmas entre el 43 % y el 57 % del plano y termina a la derecha. En `presenting` permanece con quien la muestra. Para arte externo consulta la [guía de interacción](IA-EXTERNA-ILUSTRACION.md#interacción-en-una-ilustración).

## Revisión visual local con Ollama

La revisión es opcional y requiere captura real con Chromium. Desde la raíz, con Ollama en ejecución y el binario de desarrollo compilado, ejecuta

```sh
ollama pull qwen3-vl:2b
tools/difusion-local/con-vision.sh "${CARGO_TARGET_DIR:-target}/debug/ferimenty" serve --profile dev-mac
```

El script activa `FERIMENTY_LOCAL_VISION=1` solo para el proceso hijo. Funciona con fondos vectoriales y con difusión. El revisor envía una miniatura PNG de hasta 560 píxeles por lado a `127.0.0.1:11434`, sin narración ni rutas. Usa [Qwen3-VL 2B](https://ollama.com/library/qwen3-vl:2b) mediante la [API de visión de Ollama](https://docs.ollama.com/capabilities/vision) y solicita liberar el modelo al terminar.

Se revisa la captura elegida si hay reparto o arte completo. Abre **Revisión visual local** en el informe de escena o consulta `metrics.vision`. Las observaciones admiten sí, no e incierto. Si hay varias figuras, se responde afirmativamente cuando alguna muestra el rasgo. La respuesta admite hasta 1200 tokens. El revisor avisa de posibles cabezas recortadas (`vision_head_crop`) y figuras flotantes cuando se espera apoyo fijo (`vision_floating`). Solo compara gafas y mano levantada con lo previsto cuando hay un personaje local único (`vision_glasses`, `vision_hand`). Una observación incierta no desencadena esos avisos.

Si el servicio falla, aparece `vision_unavailable` y se conserva la captura. Los avisos orientan una revisión humana. No descartan ni regeneran el dibujo. Una captura aislada no permite evaluar el movimiento ni comprobar por separado la identidad de varios personajes.

## Continuidad de planos y rótulos

La dirección parte de una acción visible de la escena. En una metáfora, el modelo busca un gesto, un objeto real o un efecto que comunique la idea. Cuando vuelve un objeto, puede cambiar el encuadre o mostrar la reacción que provoca. La memoria aporta los rasgos propios de los personajes presentes y la voz aprobada del diálogo puede aclarar su identidad. El lugar se deduce del plano y su narración. [Criterio visual](../../crates/ferimenty-playbook/assets/prompts/criterio_visual.md).

En un documental o explicativo con sujeto dibujable y sin reparto confirmado, el encuadre da tamaño al objeto principal e incorpora hasta dos elementos adicionales nombrados en la voz. Busca primero expresiones completas y prioriza los objetos que reaparecen. Los cuadros con datos mantienen su composición específica. Los objetos reconocidos por el catálogo o la biblioteca quedan como objetos aunque el director los haya propuesto como figuras episódicas. La ortografía «Wi‑Fi» y «wifi» consulta la misma entrada. Las coincidencias parciales deben conservar el sustantivo principal, como «escaparate» en «escaparate vacío». [Resolución del sujeto](../../crates/ferimenty-app/src/stages/scenes.rs) · [Biblioteca](../../crates/ferimenty-playbook/src/icons.rs).

Un lugar solo aporta fondo cuando existe una coincidencia ambiental. Los planos de varios objetos sin reparto les dan espacios propios según el aspecto del lienzo. En los símbolos rellenos se trazan los detalles interiores con contraste para conservar rasgos pequeños. El compilador identifica este cambio como `scene-compiler/10`. [Composición](../../crates/ferimenty-scene/src/composition.rs) · [Arte de símbolos](../../crates/ferimenty-playbook/src/icons.rs).

La captura PNG y el motor animado reservan el rótulo editorial para la apertura, una lámina de texto, una cita, un dato o una indicación explícita. Los subtítulos responden a su ajuste del proyecto. [Pruebas de composición](../../crates/ferimenty-scene/tests/composition.rs).

## Apoyo, contacto y color en escenas narrativas

La cobertura de objetos comprueba presencia. La composición usa además señales recuperables de la narración para dibujar algunas relaciones físicas. Un objeto apoyado puede quedar como protagonista sobre un tejado, una superficie de madera o una encimera. La vista desde arriba permite mostrar el objeto sobre un banco o mesa con un plano de detalle. Una bicicleta que se está usando dibuja a una figura sobre el asiento, con manos en el manillar y pies cerca de los pedales. Un observador se ubica en primer plano y un coche mencionado conserva un carril de fondo. Los cambios se guardan como `composition.staging` y se validan junto con los elementos requeridos.

Cuando el sujeto se mueve de perfil, los bordes del camino se mantienen en el mismo eje. Al mostrar una ruta ascendente se usa una vista desde atrás y peldaños que decrecen hacia el fondo. El interior del vagón conserva la ventanilla en perspectiva y muestra a la persona mirando hacia ella. Una abertura del entorno se conserva como parte del fondo mientras no represente el acto central. Si la voz sitúa una puerta al fondo como destino visible, se coloca como elemento arquitectónico apoyado. Si el personaje presenta un objeto pequeño, el punto de montaje del objeto coincide con la mano. Cuando las dos acciones ocurren a lados distintos de una abertura, el segmentador puede usar dos planos dentro de su presupuesto.

En un beat de objeto o criatura, con el reparto vacío y una silueta sin recurso equivalente, el director puede pedir un dibujo propio. Si el recurso existe pero omite un rasgo mencionado, queda de respaldo mientras el dibujante compone el sujeto completo. Los rasgos explícitos que ya determinan una geometría pueden fijar una estructura rellena antes de pedir coordenadas libres. Por ejemplo, una cúpula sobre un cuerpo ovalado, un contorno que se desvanece o un número anómalo de ojos son instrucciones reutilizables de composición. Las reglas y validaciones se aplican a cualquier adaptador local. La nueva versión del compilador marca las capturas viejas para volver a renderizar. Para aplicar cambios de dirección en una escena guardada, se regenera su especificación.


Los dibujos de silueta propia pueden aceptar un tono del preset por medio de `props[].tint`. Cuando la narración nombra el objeto y el color, la composición conserva su identidad visual y aplica el tono. Si la acción deja una bicicleta estacionada, el motor dibuja solo la bicicleta y conserva el apoyo y la puerta que menciona la narración. Se reserva el énfasis tipográfico automático para datos explícitos. Los rótulos narrativos generados usan un solo color. Instruct es el modelo del perfil normal de imágenes. [Pruebas y límites](../continuidad.md#relaciones-físicas-en-el-plano-2026-11-28).

## 0. Resumen

El dueño probó un video y las escenas «no tenían nada que ver con lo que se narraba». Ejemplo: la narración decía que las células del cuerpo se preparaban para combatir y apareció la misma célula del inicio, en lugar de un par de células con casco. La lectura del código y de la ronda 4 confirma que no es un descuido del modelo: **el sistema hoy no puede dibujar esa escena aunque el modelo la pida**, y además **no comprueba** que la escena refleje la acción.

Tres causas, en orden de peso:

1. **El catálogo no tiene el vocabulario visual.** Hay 5 personajes fijos (una bolita con cara), 5 poses (casi todas se ven igual), 14 props (iconos con una etiqueta), 1 fondo plano por fase, 0 atuendos, 0 ambientes y 0 metáforas. El casco azul existe solo pegado al personaje `defensa`; no es un atuendo reutilizable.
2. **La intención visual se pierde por el camino.** El segmentador entrega un `concepto` de 8 palabras; el director escribe textos libres de 160 caracteres que ningún código revisa contra la spec; el autor elige poses y expresiones sin que nadie compruebe nada; el `autofix` borra en silencio lo que el catálogo no conoce.
3. **Los validadores miran la forma, no el sentido.** Comprueban esquema, slots, contraste, ortografía del título y que el reparto y los props de la dirección aparezcan. No comprueban que la acción, la pose, el ambiente o la metáfora narrados estén representados, ni que una escena no repita a la anterior.

Qué se propone (§2): un campo explícito `visual_action` (verbo, sujeto, metáfora, elementos obligatorios) que el usuario ve y edita como el prompt de la imagen; un catálogo parametrizable (atuendos, poses de acción, expresiones, fondos, metáforas) con una lista priorizada; validación semántica barata en Rust (cobertura, no repetición, variedad); y dinamismo con lo que FFmpeg ya hace. Todo con Qwen3-4B, sin cambiar de modelo, y con menos tokens de salida. Plan en §7: 11 rebanadas, ≈ 30 días-persona en total; las cuatro primeras (≈ 11 días) ya hacen posible el caso de las células.

Honestidad sobre la evidencia: no vi el video del dueño ni sus PNG. El diagnóstico sale de leer el catálogo, los prompts, los validadores y las 16 escenas medidas de la ronda 4 (Qwen3-4B instruct real). La narración de las células (N01) es una reconstrucción de su ejemplo; la primera tarea de medición (§7, F0) es generarla con el perfil real y guardar el PNG como línea base.

## Estado de implementación (2026-11-24, rama `feat/fidelidad-escenas`, contrato [v10](CAMBIO-10.md))

| Rebanada | Estado | Criterio de salida |
| --- | --- | --- |
| F0 línea base y pérdida visible | Parcial | Cumple: `autofix` ya no pierde en silencio (`catalog_gap`, prueba en `scenes.rs`). No cumple: la línea base real se midió con el binario v9 sobre las 10 narraciones (`bench/fidelidad/resultados/base-v9-diez/`) y sobre N01, N04 y N07 en dos corridas, pero sin la hoja de contacto de 10 escenas. |
| F1 acción visual | Cumple | Pruebas de playbook (parseo, límites, derivado, edición); `two_stage` con fakes; con Qwen real 8/10 válidas al primer intento (línea base 3/10) y el director escribe 165 tokens de media (máx. 182). |
| F2 validación semántica | Parcial | Hecho: léxico (34 conceptos), cobertura (duros solo desde la dirección), `action_not_shown`, `catalog_gap`, `repeats_previous` y `too_similar`, erratas de título corregidas por Rust. Falta: tabla de cobertura esperada de los 10 casos como prueba y la coincidencia Rust y `cobertura.py` sobre los 8 casos de la ronda 4; `repeats_previous` es aviso, no error. |
| F3 atuendos y poses de acción | Cumple | Hoja de contacto de los 14 elementos (`hoja-f3.png`, Brave headless), compilación determinista y N01 con casco y pose de acción sin leer el título. |
| F4 fondos | Parcial | 6 de 8 fondos (`interior-cuerpo`, `biblioteca`, `pasillo`, `ciudad`, `montana`, `espacio`), `bg.scene`, mapeo desde la acción, la narración y la memoria (`setting.backdrop`). Sin prueba de contraste por estilo. |
| F5 props y plantillas | Parcial | 10 de 12 props nuevos. Faltan las plantillas `formation`, `flow-steps`, `inside-out` y las metáforas con receta: N09 («tres pasos») sigue sin imagen propia. |
| F6 tokens | Parcial | Campos cortos y derivados por Rust (director 165 tokens). Sin `json_schema` por rol. |
| F7 cámara y planos | Parcial | Cámara por `shot` variando respecto de la escena anterior. Sin segundo plano por cambio de verbo. |
| F8 a F10 | Sin hacer | |

### Medición con Qwen3-4B instruct real (perfil `dev-mac`, 10 narraciones, una corrida por configuración)

Misma memoria aprobada y reparto para todas (el lugar de la historia es «interior del cuerpo»). Cobertura con `bench/fidelidad/resumen.py` (reglas de `narraciones.json`, un evaluador automático; no sustituye a la lectura visual). Comando: `python3 -I bench/fidelidad/run_fidelidad.py --bin RUTA --out DIR --ids N01,...,N10` y `python3 -I bench/fidelidad/resumen.py DIR`.

| Configuración | Cobertura | Primer intento | Pared (10 escenas) | Tokens generados |
| --- | --- | --- | --- | --- |
| Base v9 (`base-v9-diez`) | 16/38 (42 %) | 3/10 | 706 s | 8585 |
| v10, primera versión (`v10-diez`, con un fallo propio: el lugar en la acción derivada disparaba «personaje no está en el reparto») | 20/38 | 2/10 | 740 s | 10390 |
| v10 con prompts por bloques (`v10-diez-b`) | 24/38 (63 %) | 6/10 | 727 s | 5533 |
| v10 final (`v10-diez-c`) | 24/38 (63 %) | 8/10 | 713 s | 4630 |
| v10 final con pasada de crítica del director (`v10-diez-revision`, `FERIMENTY_SCENE_DIRECTION_REVIEW=1`) | 21/38 | 6/10 | 1303 s | 8036 |

Lectura honesta: la cobertura sube de 42 % a 63 % sin subir el tiempo (713 s frente a 706 s) y con casi la mitad de tokens, porque hay menos reintentos y el director escribe campos cortos. La pasada de crítica añadió +83 % de tiempo (+590 s en 10 escenas) y no mejoró la cobertura (21/38 frente a 24/38, dentro del ruido); queda apagada por defecto. En N01, N04 y N07 con tres corridas más por configuración, la cobertura fue 12/24 (base) frente a 27/36 (v10) y el tiempo por escena de 86 s a 35 s, en parte por la corrección de erratas del título, que también habría ayudado a v9. Una corrida por configuración y 10 escenas: el ruido de muestreo es grande. La corrida base v9 de 10 escenas coincidió con un `cargo check` breve en la misma máquina (no se repitió).

Lectura visual (`pruebas/fidelidad/`, carpetas `base-v9/` y `v10-final/`): N01 pasa de dos células lisas a dos células con casco y brazos en guardia; N02 muestra al virus sobre la célula en el torrente; N03 muestra una moneda grande, una flecha que sube y una montaña. Fallos que se ven: en N01 las dos figuras se solapan; N05 y N09 llevan el fondo de interior del cuerpo de la memoria aunque la narración no lo pida (la memoria fija un lugar para toda la historia); N09 («tres pasos») es un personaje pequeño con una etiqueta y mucho vacío, porque `flow-steps` no existe (F5).

## Estado v12: composición

Rama `feat/fidelidad-composicion`, contrato [v12](CAMBIO-12.md). Problema que ataca: en 9:16 el héroe de v10 ocupaba ≈ 25 % del alto, quedaba arriba y la mitad inferior estaba vacía; caras iguales y de ojos cerrados; «tres pasos» casi vacío; sin tercer personaje; respaldo genérico; fondo de la memoria impuesto sin venir al caso.

| Rebanada | Estado v12 | Qué hay |
| --- | --- | --- |
| Composición por plano y espacio inferior | Cumple en las escenas de personajes con plano medio; parcial en `general` de un solo personaje | `composition::place` (general, medio, primer plano; cuerpo entero, suelo y sombra), `analyze`/`check` y avisos `hero_too_small`, `empty_quadrant`, `composition_repeats`; autoajuste en `compose` y baja de plano en el `autofix`. Prueba: `cargo test -p ferimenty-scene --test composition` |
| F3 cuerpo entero y expresiones | Cumple | 4 cuerpos (`parado`, `zancada`, `guardia`, `agachado`) con brazos en los hombros; `determined`, `scared`, `joy`, `doubt` y `calm` con ojos abiertos; expresión por emoción y narración |
| F5 plantillas de información | Cumple en N06 y N09 | `flow-steps`, `data-figures` («N de cada M» resaltadas), `compare-split` (probada en pruebas y hoja offline, sin caso en las 10 narraciones), `trio-group`; `panels` y `figures` los deriva Rust de la narración |
| Reparto de 2 y 3 | Cumple | N07 dibuja los tres personajes (`trio-group`) |
| F4 fondo condicionado | Cumple en N04, N05, N06, N08, N09 | El fondo de la memoria solo se queda si la escena muestra a un personaje del lugar (`native_cast`) o la narración lo nombra |
| Respaldo ilustrado | Parcial | `illustrate_fallback` (sujeto, atuendo, pose, props, fondo de la dirección) y la plantilla segura también se compone; probado solo con fakes (en la medición ninguna escena cayó al respaldo) |
| F7 micro-movimiento | Solo datos | `SceneSpec.motion` con entrada, énfasis y zoom derivados por plano, fase y emoción; el render animado de v11 aún no lo lee |
| Calibración (F10) | Sin hacer | Los umbrales 40 % y 62 % de vacío son de HyperFrames y de ojo, no calibrados |

### Medición con Qwen3-4B instruct real (perfil `dev-mac`, 10 narraciones, una corrida; `bench/fidelidad/resultados/v12-diez`)

Comando: `python3 -I bench/fidelidad/run_fidelidad.py --bin RUTA --out DIR --ids N01,...,N10`; luego `resumen.py DIR` y `composicion.py DIR_PNG`. Entorno: macOS arm64, 8 GB, Ollama con `qwen3:4b-instruct-2507-q4_K_M`, binario release del commit medido. Imágenes y hoja de contacto: `pruebas/fidelidad/v11/` (la carpeta se llama v11 por pedido del orquestador; el contrato es v12).

| | v10-final | v12 |
| --- | --- | --- |
| Cobertura (`resumen.py`) | 24/38 | 20/38 (ver nota) |
| Primer intento válido | 8/10 | 5/10 |
| Pared de 10 escenas | 713 s | 507 s |
| Tokens generados | 4630 | 5641 |
| Métrica de tinta sobre el PNG (`composicion.py`): caja del contenido, % del alto del campo / del ancho | 49,3 % / 71,0 % (media) | 65,0 % / 77,8 % (media) |
| Peor cuadrante vacío según esa métrica (media) | 97,0 % | 93,8 % |
| Escenas con personaje de cuerpo entero y suelo o fondo | 0/10 | 7/10 |

La métrica de tinta (`composicion.py`) cuenta solo los píxeles del color de contorno: el suelo, la sombra y los fondos planos no tienen contorno y cuentan como vacío, así que subestima el uso del espacio inferior y la mejora que se ve en la hoja (el torso y las piernas sí cuentan; el suelo no). La métrica por cajas de Rust (`composition::analyze`, avisos `empty_quadrant` y `hero_too_small`) cuenta el suelo y el fondo ambiental. Con ella, sobre las specs de v10 compuestas con `compose` (`examples/hoja.rs`), el héroe pasó de ≈ 25 % a 45–74 % del alto del campo y el peor cuadrante vacío quedó entre 23 y 84 % (el 84 % es N04, un solo personaje en plano general). Sobre la corrida real quedaron 4 avisos `empty_quadrant` (N04, N05, N08 y N10) y ningún `hero_too_small`.

Notas honestas. La cobertura baja porque `cobertura.py` busca ids de personaje y props en la spec: en N06 y N09 el héroe pasó a ser una plantilla de información sin reparto (0/5 y 0/3), y la lectura visual sí las da por buenas. N09 se aceptó con los avisos `direction_cast_missing` y `low_coverage` tras tres intentos. El primer intento válido bajó de 8 a 5 porque el director y el autor ahora pueden pedir tres personajes y plantillas con datos (`direction_cast_missing`, esquema); la pared bajó porque hay menos reintentos largos y el autor escribe menos en N06. Una corrida por configuración: el ruido de muestreo es grande.

**Lectura visual** (hoja `v11/hoja-v11.png` frente a `v10-final`): ahora hay jerarquía y variedad. N01 muestra dos defensas con casco, la grande en zancada con cuerpo entero y la pequeña en guardia; N02 y N07 usan plano general y medio con sombra en el suelo; N07 dibuja los tres personajes (sabio asustado tapándose los oídos, enemigo, doctor pequeño); N03, N05 y N08 son planos medios con el héroe en torno al 70 % del alto del campo y expresiones distintas (determinación, alegría, ceño); N06 es una rejilla de 10 figuras con 9 resaltadas y N09 tres pasos numerados con icono y pista de progreso. Fallos que se ven: N10 sigue con el personaje pequeño en la plantilla `cta-end` (la composición no se aplicó y no quedó el aviso `composition_skipped`; causa sin diagnosticar); N04 y N08, con un solo personaje en plano general, dejan cuadrantes vacíos (`empty_quadrant`); en N02 el virus es muy pequeño frente a la célula.

## Estado v13: biblioteca de símbolos y cobertura

Rama `feat/fidelidad-iconos-cobertura`, contrato [v13](CAMBIO-13.md). Evaluación honesta primero: conjunto held-out de 12 narraciones de temas variados ([narraciones-heldout.json](../../bench/fidelidad/narraciones-heldout.json), escrito y congelado antes de medir y de construir la biblioteca; no se usó para ajustar nada) y evaluador (`cobertura.py`) que entiende las plantillas v12 (`data-figures`, `flow-steps`) y cuenta como no representable lo que el binario medido no podía dibujar.

| Rebanada | Estado v13 |
| --- | --- |
| Evaluación held-out y línea base | Cumple (v12 medido con el binario `ferimenty-v12-base`) |
| Biblioteca de símbolos y recuperación | Cumple en léxico (821 iconos, saneador, estilo, editor); embedding guardado y probado pero apagado por defecto (no mejoró) |
| Reintento por cobertura y composición determinista | Cumple, con la salvedad de falsos positivos por alias |
| Variedad y continuidad | Parcial: plano nunca repetido y avisos de secuencia; sin validar identidad de atuendo entre escenas |
| Deudas v12 | Parcial: plano general de un solo personaje corregido; N10/`cta-end`, título repetido con subtítulo y comparación sin caso sin resolver |

### Medición con Qwen3-4B instruct real (`dev-mac`, una corrida por configuración, `bench/fidelidad/resultados/v13-*`)

Entorno: macOS arm64 8 GB, Ollama nativo, binario release de cada commit; la máquina tenía otra carga durante la línea base (load average 11 a 23): sus tiempos son altos y no comparables con la tabla v12. Cobertura con el evaluador corregido, con `--sin-biblioteca` para la línea base. Imágenes y hojas: `pruebas/fidelidad/v13/`.

| | Ajuste (10) base v12 | Ajuste v13 | Held-out (12) base v12 | Held-out v13 |
| --- | --- | --- | --- | --- |
| Cobertura | 22/38 (58 %) | 27/38 (71 %) | 12/41 (29 %) | 25/41 (61 %) |
| No representables | 2 | 2 | 20 | 1 |
| Primer intento válido | 7/10 | 4/10 | 9/12 | 7/12 |
| Pared | 813 s | 715 s | 855 s | 653 s |
| Tiempo LLM por escena | 77,6 s | 69,9 s | 69,2 s | 53,2 s |
| Tokens generados por escena | 602 | 679 | 569 | 562 |
| `catalog_gap` | 3 | 2 | 15 | 6 |

Lectura honesta. La cobertura casi se duplica en el held-out (29 % a 61 %) porque ahora hay con qué dibujar; en el conjunto de ajuste sube de 58 % a 71 %. El primer intento válido baja (7/10 a 4/10 y 9/12 a 7/12): el reintento por cobertura cuenta como segundo intento. El tiempo no sube, pero la línea base se midió con la máquina cargada, así que la bajada de pared no se puede atribuir a v13. Una corrida por configuración: el ruido es grande.

Lectura visual (`hoja-final-heldout.png` frente a `hoja-base-heldout.png`): ahora aparecen mapa y brújula (H01), balón y estadio (H03; el estadio se ve como un icono ambiguo), puerta (H05), corazón (H06), tren, mochila y boleto (H07), microscopio y gota (H08), cerebro y ojo cerrado (H10), libro (H11); antes todas eran el mismo personaje sin objetos. Siguen sin reflejar la narración: H02 (cocina: el título quedó en «baja la harina», sin huevos, pan ni horno), H04 (semilla a árbol: cayó al respaldo de plantilla y muestra una lupa), H05 (teléfono y candado no aparecen), H09 (alcancía: composición casi vacía con tres iconos pequeños de la plantilla genérica), H12 (cifra y figuras bien, sin cama ni cerebro). Defectos nuevos: los símbolos se colocan en slots que a veces tapan la cara del héroe (H03, H06, H08, H10); «cuenta» dio una calculadora (N04) y aparece un signo de interrogación en N03; N10 (`cta-end`) sigue con el personaje pequeño y sin composición.

### Principios del método de arte y de HyperFrames: cuáles se aplicaron

HyperFrames (HeyGen, HTML a video) se leyó solo como fuente de método; no se ejecutó. Aplicados: guion visual explícito antes de la imagen y editable (sujeto, verbo físico, metáfora, lugar, momento, plano; `visual_action`); elegir primero la forma de la información (`form`, lista cerrada que recomienda plantilla); objetos legibles sin etiqueta (atuendos, 10 props y 6 fondos con material y detalles); bloque de RESTRICCIONES ABSOLUTAS y lista PROHIBIDA en los prompts del director y del autor; textos siempre dibujados por código; identidad consistente (mismo reparto y paleta, variedad por plano, pose y fondo); cámara por intención del plano y variada entre escenas; ejemplos variados (6, no solo biología); autocrítica determinista (cobertura, repetición, erratas). No aplicados: cifras duras de composición («el héroe ocupa 40 %», un movimiento héroe) solo están en el prompt, sin validación en Rust; «algo nuevo cada 2 a 4 s» y diagramas que crecen por beat (necesitan animación real); intercalado sistemático de tarjetas de datos; progresión de beats; validación de centrado. La lista BANNED no se amplió con un primer render sistemático. El segundo plano y las capas animadas siguen en F7 y F8.

Opción a futuro (solo registrada): HyperFrames podría ser un motor de render con animación real (GSAP) en lugar de PNG estático más zoom de FFmpeg; no se evaluó.

## B3 · verificación del sujeto en escenas automáticas

La variable `FERIMENTY_SCENE_SUBJECT_GUARD=1` habilita la comprobación al terminar el dibujo local. Sin ella, el guardia permanece apagado. El guardia conserva intactas las plantillas editoriales `data-figures`, `quote-card`, `cta-end`, `title-infographic`, `flow-steps` y `compare-split`, así como las escenas sin sujeto identificado. Los planos que ya cumplen la escala conservan marcas y paneles. La comprobación usa el sujeto y los hechos del brief, la narración, el reparto y los términos principales de los iconos. Ignora candidatos que son lugares o paisajes y exige una identificación explícita del sujeto. Respeta las figuras de la dirección resueltas por el catálogo, incluidas las episódicas ajenas al reparto del brief. Retira personajes sin respaldo y omite los iconos que solo coinciden por un alias secundario. Conserva hasta dos iconos decorativos pertinentes y reencuadra si estorban una cara. El horizonte de escala es el 18 % del alto del lienzo para el sujeto y los objetos clave. Si un objeto secundario no cabe a esa escala, el primer plano conserva el sujeto.

Cuando falta un sujeto verificable, Rust guarda `resolution.resolved_by=placeholder` con el nombre y el motivo. El compilador muestra una tarjeta tipográfica al 48 % del alto. El informe de la escena conserva el hallazgo y el editor puede mostrar su estado con advertencias. La altura de arte se estima en la composición; la comprobación sistemática sobre capturas corresponde a F7. Los reintentos basados en hallazgos se conectan en el punto de aceptación de escenas, según la petición del tablero.

## 1. Diagnóstico

### 1.1 Qué puede dibujar hoy

Fuente: `crates/ferimenty-playbook/assets/symbols/catalog.json`, `characters.svg`, `props.svg`, `templates/*.json`, `styles/*.json` y el compilador `crates/ferimenty-scene/src/compile.rs`.

| Capa | Inventario real | Límite que importa |
| --- | --- | --- |
| Personajes | 5 símbolos: `cuerpo` (turquesa), `defensa` (blanca con casco azul), `sabio` (gafas), `doctor` (bata y espejo), `enemigo` (verde con espinas). Un círculo con cara; los brazos son dos trazos (`a-down`, `a-up`). | No hay cuerpo, piernas, manos ni objetos agarrados. Un personaje nuevo exige dibujar un SVG. |
| Atuendos | Ninguno reutilizable. Cuatro superposiciones `c-<id>-o` atadas a su personaje (casco de `defensa`, gafas de `sabio`, espejo y cruz de `doctor`). | No se puede poner casco o gorro a `cuerpo`, `enemigo` ni a un personaje nuevo. |
| Poses | `front`, `side`, `peek`, `jump`, `slump`: giro de ±10°, desplazamiento vertical, escala y brazos arriba o abajo (`compile.rs`, función `cast_svg`). | No hay poses de acción (guardia, marcha, corre, señala, se tapa los oídos). En la ronda 4, 8 de las 12 escenas tienen todas sus figuras en `front` (6 de 6 en `single`, 2 de 6 en `two_stage`). |
| Expresiones | 8: neutral, happy, worried, angry, surprised, sad, suspicious, calm. | Suficientes para emoción; no sustituyen a la acción. |
| Props | 14 iconos: flor, campana, alerta, exclamación, interrogación, nube, lupa, burbuja, cruz, reloj, ventana, avión, play, bombilla. Se dibujan pequeños con su etiqueta en mayúsculas (`PropDef.label`). | No hay libro, puerta, escudo, moneda, germen, casco suelto, reloj de arena, flecha. Sin etiqueta no se entiende el icono, y la etiqueta lo convierte en un inventario. |
| Marcas | 6: sudor, lágrima, destello, estrella, temblor, sonido. | Acentos mínimos junto a la cara. |
| Fondos | Un color plano por fase (`phase_bg` del estilo: gancho blanco, concepto teal, mecanismo granate, ejemplo teal, peligro carbón, cierre marino) más viñeta 0-3 y el destello `burst` de `alert-scene`. | Ningún lugar ni época: la memoria aprobada tiene `setting.place/era/backdrop`, pero solo viaja como texto al prompt. Nada lo dibuja. |
| Plantillas | 10: title-infographic, solo-reaction, duo-dialogue, prop-focus, scale-compare, thought-memory, alert-scene, quote-card, cta-end, scene-vector. Los slots son fijos (`left`, `right`, `center`, `above-left`…). | Máximo 2 personajes y 3 props; composición fija por plantilla. |
| Escape | `scene-vector` admite un fragmento SVG del LLM (≤ 16 KB, ≤ 40 nodos, solo `var(--tok-*)` y símbolos de la biblioteca). | El prompt de la etapa 2 manda `fragment: null`; nunca se usa. |

Lo que se ve en la ronda 4 (hoja `bench/twil/ronda4/hojas/proyecto_A_simple-eficaz.png`): en `n6`, `two_stage` produce título, dos caras pequeñas con la etiqueta SABIO y DOCTOR, y tres iconos con etiqueta (TIEMPO, ALARMA) sobre un fondo marino plano con mucho espacio vacío. No se ve a nadie hacer nada.

### 1.2 Qué falta, por tipo de acción narrada

| Narración | Lo que el espectador debería ver | Falta en el catálogo |
| --- | --- | --- |
| Las células se preparan para combatir | Dos células con casco o gorro militar en posición de guardia o en formación | Atuendo `casco-militar`/`gorro-militar` para cualquier personaje; poses `guardia` y `marcha`; plantilla de formación; fondo de interior del cuerpo |
| El virus entra en una célula | Una célula grande con membrana y un virus pequeño atravesándola | Pose `entrando`; prop `germen`; fondo `interior-cuerpo`; metáfora membrana |
| El dinero crece como bola de nieve | Monedas y una bola que crece cuesta abajo | Props `moneda`, `billete`, `bola-nieve`; metáfora «crecimiento»; fondo `montana` |
| El tiempo se acaba | Reloj de arena casi vacío y alguien corriendo | Prop `reloj-arena`; pose `corre` |
| El sabio abre un libro | Un libro abierto en sus manos | Prop `libro` (el `autofix` lo quita: «prop `libro` desconocido quitado», ronda 4 t1 y n6 `single`) |
| Primero, después, por último | Tres pasos numerados | Plantilla `flow-steps`, prop `puerta` |

### 1.3 Dónde se pierde la información

Cada fila es un punto concreto del código donde la idea visual se degrada o desaparece.

| # | Etapa (código) | Qué recibe | Qué pierde | Evidencia |
| --- | --- | --- | --- | --- |
| P1 | Segmentador (`segmentador.md`, `parse_segmentation`) | El guion aprobado | El único rastro visual es `concepto` (≤ 8 palabras), `tipo` y `emocion` (listas cerradas) y `personajes_presentes` (≤ 2, de un máximo de 4 personajes del proyecto). No hay campo de acción ni de ambiente. «Las células se preparan para combatir» se resume en «células listas para el combate» y el verbo se vuelve emoción `tension`. | `Beat` en `crates/ferimenty-domain/src/model/beat.rs` |
| P2 | Personajes (`segmentador.md`, reglas de `descripcion`) | Rasgos «en inglés», p. ej. «military helmet» | Se guardan como texto (`anchor`, `accessories`) y llegan al director, pero el compilador no sabe dibujar un casco: solo hay `symbol_id` entre 5. El rasgo es prosa sin efecto. | `brief.rs` `compose`; `catalog.json` |
| P3 | Brief (`compose`, `render_director_input`) | Beat, memoria, estilo, catálogo | El reparto del brief es solo el del beat. Si el segmentador no incluyó a `defensa` en `personajes_presentes`, el director no la ve, y nombrar un personaje fuera del reparto es un error de validación. Los fondos del catálogo no se listan (no existen). | `validate_direction`: «personaje nombrado ... fuera del reparto» |
| P4 | Director (`director_escena.md`) | El brief | `action` ≤ 160 caracteres, `composition` ≤ 160; los textos libres `action`, `composition`, `emphasis`, `mood` no se leen en ningún sitio más que en el prompt del autor. Regla del prompt: «props solo si la narración los nombra; no agregues objetos decorativos»: bloquea justo los props de contexto y metáfora. `mood` («fondo de pasillo azul con ventanal») no tiene dónde aterrizar. | Ronda 4 t1: la dirección dice «fondo de pasillo azul con ventanal»; la spec lleva `bg.token: blanco` |
| P5 | Validación de dirección (`validate_direction`) | La dirección | Revisa longitud, reparto, props del catálogo, título, `data_point` y tamaños. No revisa que `action` contenga un verbo reflejado ni que `intent` (pose y expresión) sea distinto de «de frente». | Código `brief.rs` |
| P6 | Autor (`autor_escena_dos_etapas.md`) | Brief y dirección | Elige `pose` y `expression` de listas cerradas; sin poses de acción elige `front`. El prompt fija `fragment: null`, `bg.token` por fase, cámara «none o push-in suave». Rust impone fondo, título, fase y duración. | Ronda 4: todas las figuras en `front` en 8 de 12 escenas |
| P7 | Coherencia (`check_spec_against_direction`) | Spec y dirección | Solo comprueba reparto presente, props presentes, slots únicos y escala. La pose, la expresión, la composición y la acción no se verifican. | Código `brief.rs` |
| P8 | `autofix` y poda (`prune_props_not_in_direction`, `autofix.rs`) | Spec con elementos desconocidos | Quita en silencio props que el catálogo no conoce y lo registra solo como `auto_fixes`. El usuario no ve que se perdió «libro». | `informe.auto_fixes` en `ronda4.jsonl` |
| P9 | Fondo por fase (`style.phase_bg`) | La fase | Todas las escenas de una fase tienen el mismo color; dos beats seguidos de la misma fase se ven iguales. | `styles/simple-eficaz.json` |
| P10 | Variedad entre escenas | Ninguna | No existe ninguna comprobación entre escenas. El segmentador pide variar el `tipo` («no más de 3 seguidos»), pero tipo no es composición: `solo-reaction` con `sabio front calm` se repite sin aviso. | Búsqueda: `validate_spec` recibe una sola escena |
| P11 | Respaldo (`fallback_spec`) | El beat | Plantilla semilla con título truncado y reparto por defecto: la «célula aburrida» es exactamente lo que produce. Se usa tras agotar intentos. | `fallback.rs` |

Conclusión del diagnóstico: aunque el modelo escribiera una dirección perfecta («dos células con casco en posición de guardia»), P2, P6 y P8 la reducen a una cara sin casco, de frente. Arreglar solo el prompt no basta; hay que ampliar el catálogo y comprobar el resultado.

### 1.4 Medición: cuánto de lo narrado llega a la spec

El verificador de prototipo (`python3 -I bench/fidelidad/cobertura.py`) compara los elementos obligatorios de cuatro narraciones de la ronda 4 con la spec que se generó. Cuenta como «no representable» lo que ninguna combinación del catálogo v1 puede dibujar. Entorno: salida guardada de la ronda 4 (Qwen3-4B instruct real, Mac M1 de 8 GB, `dev-mac`), sin ejecutar el modelo.

| Escena | Cumplidos | Ausentes aunque se podían dibujar | No representables hoy |
| --- | --- | --- | --- |
| t1 `single` / `two_stage` (sabio, libro) | 2 / 2 | 0 / 0 | libro, lugar |
| n6 `single` (9 de 10, alarma, libro, reloj) | 1 | alarma | cifra, libro, anotar |
| n6 `two_stage` | 2 | 0 | cifra, libro, anotar |
| n4 (lupa, nube, reloj) `single` / `two_stage` | 3 / 3 | 0 / 0 | pared |
| n5 `single` (campana, enemigo gigante, sabio se tapa los oídos) | 2 | campana, sabio, risa | ninguno |
| n5 `two_stage` | 3 | sabio, risa | ninguno |
| **Total (8 escenas, 36 elementos)** | **18/36** | **6** | **12** |

Lectura: un tercio de lo que se narra (12 de 36) no se puede dibujar hoy, y de lo que sí se puede se cumple el 75 % (18 de 24). Los dos números mejoran por caminos distintos: el catálogo (F3 a F5) mueve el primero, la validación (F2) y la acción visual (F1) el segundo. Es una muestra de 4 narraciones, un solo evaluador automático y reglas de evidencia escritas a mano; sirve para fijar la línea base, no para afirmar una tasa general.

## 2. Rediseño

Principios: (a) la idea visual se escribe una vez, corta y estructurada, y viaja intacta hasta el compilador; (b) lo que el catálogo no puede dibujar se **dice** al usuario, no se borra; (c) Rust comprueba el sentido con reglas baratas y devuelve hallazgos con `fix`; (d) todo cabe en el presupuesto de PNG actual y en lo que FFmpeg ya anima; (e) cambios aditivos con `serde(default)`, como v7.

### 2.1 Acción visual explícita (contrato)

Nuevo objeto `visual_action`, campo opcional de `SceneDirection` y del brief de salida (no del `SceneBrief` determinista de entrada, salvo la sugerencia inicial, ver abajo):

```json
{
  "subject": "células de defensa",
  "verb": "prepararse para combatir",
  "metaphor": "soldados en formación",
  "must_show": ["casco militar", "formación", "interior del cuerpo"],
  "shot": "medio",
  "source": "model"
}
```

| Campo | Regla | Límite |
| --- | --- | --- |
| `subject` | Sustantivo de la narración o personaje del reparto | ≤ 40 caracteres |
| `verb` | Infinitivo que resume lo que ocurre; vacío no se admite | ≤ 32 caracteres |
| `metaphor` | Opcional. Imagen concreta para un concepto abstracto; puede ser un id del catálogo de metáforas o texto libre | ≤ 40 caracteres |
| `must_show` | 1 a 4 elementos que un espectador sin audio debe ver; cada uno corto | ≤ 24 caracteres cada uno |
| `shot` | `general`, `medio` o `detalle`; orienta la cámara (§2.4) | enumeración |
| `source` | `model`, `user` o `template`; `user` impide que una regeneración lo reescriba | enumeración |

Rust añade, sin pasar por el LLM, el campo de solo lectura `resolved`: para cada `must_show`, el elemento del catálogo al que se resolvió (`{kind: "outfit"|"prop"|"pose"|"bg"|"metaphor", id}`) o `null` si no existe. Es lo que el usuario ve como «lo que se dibujará» y «lo que no se puede dibujar todavía» (hoy el libro desaparece sin aviso). Un `must_show` sin resolver genera el hallazgo `catalog_gap` (aviso, no error), con el texto del elemento, y se acumula en un registro de huecos del catálogo (§2.3) que alimenta la lista de prioridades.

**Quién lo produce.** Dos opciones, se recomienda la B:

- A. El segmentador añade `visual_action` a cada nodo. Ventaja: nace con todo el guion a la vista. Riesgo: engorda la salida del segmentador (hoy `max_tokens` 6144 con 8 a 60 nodos) y Qwen3-4B ya debe cuidar cobertura del guion y número de nodos.
- B. El director lo produce por escena, junto con el resto de su salida. La salida del director baja (§4), porque `visual_action` sustituye a `action`, `focal_point`, `composition` y `emphasis`, que son textos largos. El segmentador solo gana un campo opcional `accion` de ≤ 12 palabras, ya copiable de la frase del guion, que el director toma como sugerencia (la «sugerencia inicial» del brief).

**Cómo se ve y se edita.** El usuario ve una sola línea por escena, el **prompt de la imagen**, generada de forma determinista a partir del objeto: «Células de defensa: prepararse para combatir. Como: soldados en formación. Mostrar: casco militar, formación, interior del cuerpo.» La editan dos vías: el campo de texto (se parsea de vuelta con el mismo formato, y si no se puede, se guarda en `must_show` como un único elemento libre y `source: user`) o los campos sueltos. Al guardar con `source: user` la regeneración **salta la etapa 1** y va directo al autor con esa acción, igual que hoy se salta cuando la dirección ya existe. La parte visible para el usuario, el control de regeneración y la persistencia son del editor por escena (contrato v9, otro agente); este documento fija el contenido del campo y la coordinación (§7, «Dependencias»).

**Qué cambia en la validación de dirección.** El límite de 160 caracteres deja de aplicar a un texto libre (que causaba 6 de 6 reintentos en `single`, ronda 4) y pasa a campos cortos con límites propios y cobertura (§2.3). `action`, `focal_point`, `composition` y `emphasis` se conservan como campos opcionales deprecados para leer proyectos v7; el director nuevo no los escribe.

### 2.2 Catálogo ampliado y parametrizable

Cambio de modelo del catálogo: pasar de «personaje = símbolo atómico» a «personaje = base + atuendo + pose + expresión», y añadir capas de **fondo** y **metáforas**. Todo SVG estático con los tokens del preset, como hoy; el compilador ya apila símbolos con `<use>` (cuerpo, brazos, cara, `-o`).

```json
{
  "outfits": {
    "casco-militar": {"label": "casco militar", "aliases": ["casco", "gorro militar", "soldado"], "anchor": "top", "scale": 0.9},
    "gorro-militar": {"label": "gorro militar", "aliases": ["quepis", "boina"], "anchor": "top", "scale": 0.8}
  },
  "poses2": {
    "guardia": {"aliases": ["posición de guardia", "preparado", "en guardia"], "arms": "a-guard", "tilt": -4, "dy": 0, "sx": 1.04, "sy": 0.98},
    "marcha":  {"aliases": ["en formación", "desfila"], "arms": "a-march", "tilt": 3, "dy": -0.03}
  },
  "backdrops": {
    "interior-cuerpo": {"aliases": ["dentro del cuerpo", "vena", "torrente"], "tokens": ["rosa", "granate"], "layers": 3}
  },
  "metaphors": {
    "soldados-formacion": {"aliases": ["ejército", "tropa", "defensas"], "template": "formation", "needs": ["outfit:casco-militar", "pose:guardia"]}
  }
}
```

Spec v2 (campos opcionales, aditivos): `cast[].outfit` (id o null), `cast[].pose` ampliado con los ids nuevos, `bg.scene` (id de fondo o null; `bg.token` se mantiene), `props[].scale` (0.6 a 1.4) y `props[].tilt`. Una spec v1 se lee igual. `validate_spec` rechaza ids desconocidos con el mismo `unknown_asset` de hoy, ahora con la lista de alternativas cercanas como `hint`.

**Atuendos.** Cada atuendo es un símbolo `o-<id>` dibujado en el mismo lienzo 200×200 que los personajes y colocado por `anchor` (`top`, `face`, `body`, `hand`). Hoy `c-defensa-o` ya hace esto para un personaje; se generaliza y los `-o` actuales se convierten en atuendos por defecto del personaje (`outfit` implícito) para no tocar proyectos existentes. Esto resuelve directamente el «gorro militar».

**Poses de acción.** Una pose es un conjunto de parámetros del compilador (inclinación, desplazamiento, escala x/y, brazos) más, para las nuevas, un símbolo de brazos propio. Es lo mismo que hace hoy `cast_svg`, parametrizado por datos en lugar de un `match`. Los brazos nuevos (`a-guard`, `a-march`, `a-point`, `a-cover`, `a-write`, `a-run`) son los únicos dibujos nuevos de esta capa.

**Fondos y ambientes.** Símbolo `bg-<id>` de 1 a 3 capas (cielo/suelo/detalle) en el espacio del lienzo, dibujado con los colores del preset y con contraste comprobado como los fondos de hoy (`style_tokens_resolve_and_contrast_is_enough`). Se elige por la memoria (`setting.backdrop` → fondo por alias) y por la narración; si no hay coincidencia queda el color de fase. La plantilla fija el área segura del título: los fondos no pueden invadirla.

**Metáforas.** Una metáfora es una receta de composición: una plantilla más requisitos de catálogo (por ejemplo `soldados-formacion` pide `formation`, un atuendo y la pose `guardia`), o un prop compuesto (`bola-nieve` creciente en tres tamaños). Rust la resuelve a elementos concretos antes del autor; el autor solo coloca. Para los conceptos que tienen una metáfora estándar (tiempo → reloj de arena, dinero → monedas y flecha, defensa → escudo o soldados, célula → círculo con membrana, peligro → rayo o nube oscura) se añaden alias que las activan sin que el modelo tenga que inventarlas.

**Plantillas nuevas** (3, con el mismo formato JSON de `templates/*.json`): `formation` (2 a 3 figuras en fila con pose `guardia` o `marcha`, fondo opcional), `flow-steps` (tres pasos numerados con prop), `inside-out` (una figura grande como contenedor y otra pequeña dentro o entrando, para virus, membrana, «dentro de»). Con ellas, los casos de las células, el virus y las listas tienen composición propia y dejan de caer en `solo-reaction`.

**Lista priorizada** (esfuerzo en días-persona de diseño gráfico SVG más código; la cifra incluye pruebas de captura. Es una estimación, sin medir):

| Prioridad | Qué añadir | Cuántos | Por qué | Esfuerzo |
| --- | --- | --- | --- | --- |
| P0 | Atuendos generalizados: `casco-militar`, `gorro-militar`, `gafas`, `bata`, `capa`, `corona`, `banda` | 7 | Cierra el caso de las células; barato porque ya existe el patrón `-o` | 1,5 |
| P0 | Poses de acción: `guardia`, `marcha`, `corre`, `señala`, `cubre-oidos`, `escribe`, `entrando` (brazos nuevos) | 7 | El verbo se ve sin leer el título | 1,5 |
| P1 | Fondos: `interior-cuerpo`, `pasillo-hospital`, `biblioteca`, `ciudad`, `montana`, `oficina`, `espacio`, `campo` | 8 | Lugar y época; hoy cero | 3 |
| P1 | Props que faltan por frecuencia de uso: `libro`, `escudo`, `moneda`, `billete`, `germen`, `puerta`, `reloj-arena`, `flecha-sube`, `flecha-baja`, `corazon`, `candado`, `mapa` | 12 | `libro` se pierde hoy; resto cubre dinero, defensa, tiempo y seguridad | 2 |
| P1 | Plantillas `formation`, `flow-steps`, `inside-out` | 3 | Composición propia para acciones colectivas, listas y «dentro de» | 2 |
| P2 | Metáforas con receta: `soldados-formacion`, `bola-nieve`, `escudo-protector`, `membrana`, `reloj-arena-vacio` | 5 | Conceptos abstractos | 1,5 |
| P2 | Personajes nuevos genéricos: `soldado` (célula con casco por defecto), `virus`, `moneda-viva`, `robot`, `nino`, `anciano` | 6 | Reparto más variado | 3 |
| P3 | Nuevas expresiones: `determined`, `scared`, `proud`, `sleepy` | 4 | Matiz emocional | 0,5 |
| P3 | Marcas: `lines-speed`, `question-marks`, `zzz`, `heart`, `lightning` | 5 | Acentos y movimiento | 0,5 |

El orden sale de la tabla de §1.2: lo primero es lo que desbloquea la narración del dueño. Medir la frecuencia real de huecos con el registro de `catalog_gap` (§2.3) y reordenar P1 a P3 con esos datos.

**Fragmento SVG como válvula.** `scene-vector` ya existe y su validación es segura. La propuesta no lo activa por defecto: Qwen3-4B escribiendo SVG de 40 nodos es la pregunta abierta del playbook (docs/02 §6.3, hito de medición «nivel 2»). Se incluye una rebanada de prueba (F9) para decidir, no para asumir.

### 2.3 Validación semántica barata

Todo en Rust, determinista, sin llamadas al LLM. Corre dentro de `validate_direction` (coherencia con la narración) y de `check_spec_against_direction` (coherencia con la spec). Cada hallazgo usa el formato actual (`code`, `path`, `message`, `hint`, `fix`), porque ese formato ya vuelve al modelo como «HALLAZGOS».

**(a) Cobertura narración → spec.**

1. Un léxico `vocab/semantica.json` mapea lemas de la narración a elementos del catálogo: `{"lemas": ["célula", "células"], "mapea": [{"kind":"cast","id":"cuerpo"}], "peso": 1}`, `{"lemas": ["combat", "pele", "defend"], "mapea": [{"kind":"pose","id":"guardia"},{"kind":"outfit","id":"casco-militar"}]}`. Los lemas son prefijos de 5 letras tras normalizar tildes (propuesta; la ortografía del título usa hoy distancia de edición contra `es-comun.txt`, otra técnica).
2. Se tokeniza la narración, se quitan palabras vacías y se obtiene el conjunto de **conceptos esperados**: sustantivos y verbos con entrada en el léxico, más los `must_show` de la acción visual resueltos.
3. Cobertura = conceptos esperados presentes en la spec ÷ conceptos esperados. Presente significa: el id del cast, prop, atuendo, pose, fondo o plantilla aparece en la spec (el mismo criterio que usa `bench/fidelidad/cobertura.py`).
4. Umbrales propuestos: menos de 0,5 con 2 o más conceptos → error `low_coverage` con `fix` (el elemento que más falta); entre 0,5 y 0,8 → aviso. Ajustables por perfil; el valor real se calibra en F2 con las 10 narraciones.
5. Lemas sin entrada en el léxico no fallan: se anotan como `catalog_gap` con su frecuencia, que es la cola de trabajo de §2.2.

**(b) La escena no repite a la anterior.** Firma = (plantilla, ids de cast con pose y atuendo, fondo, héroe). Igual a la de la escena anterior → error `repeats_previous` con `hint` «cambia pose, atuendo o fondo». Distancia de Jaccard de rasgos ≥ 0,75 → aviso `too_similar`. Requiere pasar la spec anterior al validador; en la etapa de escenas se generan en orden, por lo que ya está disponible.

**(c) Variedad entre escenas consecutivas** (ventana de 3): no más de 2 seguidas con la misma plantilla, algún cambio de pose entre figuras que repiten, fondo distinto como mínimo cada 3 escenas dentro de una fase larga, y cámara distinta en dos escenas seguidas. Son avisos que se convierten en `fix` sugerido, no errores, para no hacer fallar una escena válida por el vecino.

**(d) Pérdida silenciosa.** `autofix` deja de borrar un elemento desconocido sin dejar rastro: lo convierte en el hallazgo `catalog_gap` visible en el informe de la escena y en la interfaz. Quitarlo del dibujo se mantiene (el compilador no puede renderizarlo), pero el usuario se entera.

**(e) Pose y verbo.** Si el léxico mapea el verbo a una pose de acción y la spec usa solo `front`, aviso `action_not_shown` con la pose sugerida como `fix`.

Costo: operaciones sobre cadenas cortas, microsegundos; no afecta al presupuesto de tokens. Riesgo principal: el léxico a mano es sesgado hacia los casos ya vistos. Mitigación: nace de las 10 narraciones, crece por el registro de huecos y se prueba con la rúbrica visual (§5).

### 2.4 Dinamismo: más de un plano, acentos y transiciones

Qué hay hoy y qué cuesta cada mejora. Todo lo propuesto usa el mismo ensamblado `ffmpeg` (`crates/ferimenty-render-plan/src/argv.rs`), que ya aplica por clip: escala a lienzo, `zoompan` sobre un maestro 2x (movimientos `push-in`, `pull-out`, `pan-left`, `pan-right`, `drift-up`, `drift-down`, `shake-soft`, hasta ≈ 1,10 de zoom) y transiciones `fade`, `dip` y `whip` de entrada.

| Mejora | Cómo | Presupuesto de PNG | Riesgo |
| --- | --- | --- | --- |
| Segundo plano por defecto | `visual_split` ya existe: un beat tiene dos PNG (`before`, `after`) sobre el mismo audio con corte en una palabra, ≥ 1,5 s por lado y ≥ 5 palabras por lado. Proponer el corte cuando `visual_action` cambia de verbo o hay dos acciones en la narración, y se aprueba solo si caben bajo `nodos_objetivo`. | Cuenta contra el tope (`planned_image_count`); el usuario ya lo controla | Queda el límite de 8 a 60 PNG |
| Cámara por rol de plano | Tabla determinista según `shot` y fase: `general` → `pull-out` o `pan`, `medio` → `push-in` suave, `detalle` → `push-in` fuerte, peligro → `shake-soft`. Hoy el prompt del autor pide «none o push-in suave». Con regla de variedad (§2.3c). | 0 | Respetar el margen de zoom que ya valida `out_of_safe_zone` |
| Transiciones | Mantener la regla de hoy (`fade`/`dip` solo en cambio de fase, anti-patrón `transiciones-mezcladas`) y añadir `whip` para el salto entre planos de un mismo beat con acción distinta. | 0 | Ninguno nuevo: ya existen en `argv.rs` |
| Acentos | Marcas existentes (`spark`, `sound`, `shake`) más las de P3 (líneas de velocidad, `!`). El destello `burst` de `alert-scene` ya se dibuja. Estáticos, dentro del mismo PNG. | 0 | Saturar: máximo 4 marcas (validado hoy) |
| Entradas animadas de elementos | **Capas.** Compilar la misma spec a 2 o 3 PNG con fondo transparente (fondo, figuras, acento; Chromium captura con `omit_background`) y componerlos con `overlay` de `ffmpeg` con `enable='between(t,a,b)'` y una `x`/`y` en función de `t` para el deslizamiento, o con `fade=alpha=1`. Mismos mecanismos que ya usa `zoompan`. | No cuenta como imagen del LLM: salen deterministas de la misma spec, pero sí aumentan capturas de Chromium (×2 a ×3) y el tamaño en disco | Cambia `PlanClip` y los verificadores de medios; hay que probar que el reloj de audio no se desplaza. No evaluado: se prototipa en F8 antes de adoptarlo |
| `xfade` entre escenas | Descartado: solapa clips y mueve la línea de tiempo, que se ajustó con cuidado al reloj AAC (continuidad, «Rutas y reloj de ffmpeg»). | - | - |

El modelo no cambia: todo lo anterior son decisiones de Rust a partir de `visual_action.shot`, de la fase y de la comparación con la escena anterior. Verificación: pruebas de `argv.rs` que ya recorren las combinaciones cámara × transición, y el verificador de medios (`docs/15-verificacion-medios.md`) para duración y negro.

## 3. Compatibilidad y contrato (CAMBIO nuevo)

El cambio se numera al integrarse, después del contrato v9 del editor por escena (otro agente); el [modo anfitrión](MCP-LLM-ANFITRION.md) toma el número siguiente. Se redacta junto con la primera rebanada que toque el esquema. Resumen, todo aditivo:

| Capa | Cambio |
| --- | --- |
| Dominio | `SceneDirection.visual_action` (+ `resolved`, solo lectura); `SceneSpec.cast[].outfit`, `bg.scene`, `props[].scale/tilt`; `Beat.accion` (opcional). Todos con `serde(default)`; un proyecto v7 u v8 se lee igual y se reescribe sin cambios. |
| Playbook | `outfits`, `poses2`, `backdrops`, `metaphors` en `catalog.json`; `vocab/semantica.json`; prompts `director_escena` y `autor_escena_dos_etapas` nuevos; las 3 plantillas. |
| Escenas | `validate_visual`, `coverage`, `repeats_previous`, `catalog_gap`; el `autofix` deja de borrar sin informar. |
| Puertos y HTTP/MCP | La dirección ya viaja por `GET .../brief` y por el recurso MCP `.../brief`; `visual_action` se añade a ambos. El editor (v9) define la escritura. Las 24 herramientas no cambian. |
| `schema_version` de la spec | Sigue en 1: los campos nuevos son opcionales. Si el editor v9 sube la versión, se alinea. |

## 4. Reducir tokens de salida: plantilla más campos cortos

Hoy la salida del director es JSON con ocho campos de texto libre de hasta 160 caracteres; en la ronda 4 el modelo escribía 221 a 259 caracteres en `composition` y por eso fallaba el primer intento. Media medida por escena en `two_stage`: 440 tokens generados (director y autor) y 3366 de prompt, a 12,2 tok/s.

Propuesta (estimación a validar en F1, no medida):

1. **Plantilla fija en el prompt, el modelo solo rellena valores cortos.** El director devuelve `visual_action` (5 campos de ≤ 40 caracteres) más `cast[].intent` reducido a dos palabras clave del catálogo (`pose`, `expresion`) en lugar de prosa, y `title`. Se eliminan `action`, `focal_point`, `composition`, `emphasis` y `mood` libres. Estimación: 120 a 220 tokens de salida del director; hoy no hay una medida separada del director (los 440 son director más autor), así que F6 mide primero.
2. **Rust deriva lo que antes pedía al modelo:** `focal_point` (primer `must_show`), `emphasis` (orden por plantilla), `composition` (slots por plantilla y tamaños) y `mood` (tono del brief y fondo resuelto).
3. **El autor recibe ids, no prosa.** Su entrada incluye `resolved` en lugar de los textos libres del director; menos tokens de prompt y menos ambigüedad. Presupuesto de entrada del autor: hoy ≤ 1700 tokens (medido 1323); objetivo ≤ 1500.
4. **Esquema por rol en la petición.** `ChatRequest.json_schema` existe y hoy se envía vacío desde `Inner::chat`; con un esquema por rol, el decodificador de Ollama restringe la forma y se evitan reintentos por JSON roto. Es la misma pieza que necesita el modo anfitrión ([MCP-LLM-ANFITRION](MCP-LLM-ANFITRION.md)).
5. El tiempo por escena baja casi lineal con los tokens generados: a 12 tok/s, 150 tokens menos son ≈ 12 s por escena, ≈ 2,5 min en un video de 12 escenas. Es una cota superior; no se promete hasta medir.

## 5. Cómo medir la calidad

Conjunto de 10 narraciones en [`bench/fidelidad/narraciones.json`](../../bench/fidelidad/narraciones.json): cuatro de la ronda 4 (N05 a N08), la de las células (N01) y cinco nuevas que cubren virus, dinero (metáfora), tiempo, lista de pasos y cierre. Cada una declara la acción esperada (sujeto, verbo, metáfora, elementos obligatorios), los elementos `requerido` con la evidencia que cuenta y la rúbrica visual de seis criterios (sujeto, acción, objetos y metáfora, ambiente, variedad, legibilidad; escala 0 a 2).

| Tipo | Qué se mide | Cómo | Umbral propuesto de aceptación |
| --- | --- | --- | --- |
| Automático | Cobertura de elementos requeridos | `python3 -I bench/fidelidad/cobertura.py` (prototipo) y, desde F2, el mismo cálculo en Rust | Línea base hoy 18/36. Objetivo tras F5: ≥ 0,8 sobre los representables y ≤ 10 % no representables |
| Automático | No repetición y variedad entre consecutivas | Firmas de §2.3 sobre el video completo | 0 `repeats_previous`; ≤ 10 % de avisos de variedad |
| Automático | Primer intento válido y tiempo por escena | Igual que la ronda 4 (`bench/twil/ronda4/run_ronda4.py`) | ≥ 5/6 válidas al primer intento (la cifra 6/6 de la ronda 4 está sobreajustada; la media de siete pasadas fue 4,1/6) |
| Visual | Rúbrica R1 a R6 sobre hojas de contacto | Un evaluador (el dueño) y un segundo si es posible; hojas como `hojas/proyecto_A_*.png` | Media ≥ 1,5 y R1 a R3 sin ceros en ≥ 8 de 10 narraciones |
| Visual | Caso del dueño (N01) | Generarlo antes y después de cada rebanada; guardar el PNG junto al informe | «Dos células con casco o gorro, en guardia o formación» visible sin leer el título |

Protocolo: perfil `dev-mac` con Qwen3-4B instruct real (`num_ctx` 8192, temperatura 0,3) y Docker cerrado, como la ronda 4; 3 repeticiones por narración para ver varianza; informe en `bench/fidelidad/resultados/` con salida cruda, spec, PNG y puntuaciones. Un solo evaluador visual y n pequeño: se declara en cada informe, y el criterio automático no sustituye a la rúbrica visual.

## 6. Qué verifica este documento y qué no

Verificado leyendo código y ejecutando: el inventario del catálogo, los puntos de pérdida P1 a P11, y la línea base 18/36 con el verificador de prototipo (entorno: macOS arm64, Python 3, salida guardada de la ronda 4 sin ejecutar el modelo). No verificado: el video del dueño, que Qwen3-4B produzca `visual_action` útil con estos campos cortos, los umbrales de cobertura, el esfuerzo de dibujar los SVG nuevos (estimación) y la viabilidad de las capas animadas con `ffmpeg`.

## 7. Plan por rebanadas

Ordenadas por impacto sobre el caso del dueño. Esfuerzo en días-persona (estimación, un desarrollador; los SVG incluyen diseño). Cada rebanada termina con una medición con las 10 narraciones y una nota en `docs/continuidad.md`.

| Rebanada | Qué entrega | Criterio de salida verificable | Esfuerzo | Depende de |
| --- | --- | --- | --- | --- |
| **F0** Línea base y pérdida visible | Generar las 10 narraciones con el perfil real, guardar PNG y resultados; `autofix` informa el elemento quitado (`catalog_gap`) | `bench/fidelidad/resultados/base/` con 10 escenas y la hoja de contacto; el informe de t1 de la ronda 4 muestra «libro» como hueco; prueba de `autofix` | 1 | Ollama y Chromium locales |
| **F1** Acción visual | `visual_action` en dirección y brief, prompt director nuevo, prompt de imagen derivado, `resolved` | Pruebas de playbook (parseo, límites, derivado); `two_stage` con fakes; con Qwen real ≥ 5/6 válidas al primer intento y salida del director medida (tokens) | 3 | Contrato v9 para editarla (§Dependencias) |
| **F2** Validación semántica | Léxico, cobertura, `repeats_previous`, variedad, `action_not_shown`, `catalog_gap` con registro | Pruebas unitarias con los 10 casos (cobertura esperada documentada); el verificador de Rust y `cobertura.py` coinciden en los 8 casos de la ronda 4; sin regresión en `cargo test -p ferimenty-scene -p ferimenty-playbook` | 3 | F1 (usa `must_show`) |
| **F3** Atuendos y poses de acción (P0) | 7 atuendos, 7 poses, spec aditiva, compilador parametrizado por datos | Captura por Chromium de una hoja con los 14 elementos; prueba de compilación determinista (mismo hash); N01 muestra casco en `cuerpo` y `guardia` sin leer el título | 4 | F1 (para que el modelo los pida) |
| **F4** Fondos (P1) | 8 fondos, `bg.scene`, mapeo desde `setting.backdrop`, contraste y área del título | Prueba de contraste para cada fondo y estilo (como `style_tokens_resolve_and_contrast_is_enough`); N02, N05, N08 con ambiente visible | 3 | F3 (misma capa de compilador) |
| **F5** Props y plantillas (P1) y metáforas (P2) | 12 props, `formation`, `flow-steps`, `inside-out`, 5 metáforas con receta | Cada plantilla con ejemplo válido e inválido (`assets/examples`); N01, N03, N09 sin `no_representable` en su rúbrica | 6 | F3, F4 |
| **F6** Tokens | Plantilla con campos cortos, derivados por Rust, `json_schema` por rol | Tokens de salida del director medidos en 6 escenas (objetivo ≤ 220) y entrada del autor ≤ 1500 con el test de presupuesto existente | 1,5 | F1 |
| **F7** Cámara y planos | Tabla cámara por `shot`, segundo plano propuesto por cambio de verbo, regla de variedad | Pruebas de `argv.rs` por combinación; en las 10 narraciones, ≥ 2 movimientos distintos entre consecutivas y N01 con 2 planos si hay presupuesto | 2 | F1, F2 |
| **F8** Prototipo de capas animadas | Una escena de prueba con 2 capas y entrada `overlay` | Un MP4 de 8 s con duración correcta y sin negro (verificador de medios); decisión escrita: adoptar o descartar | 3 | F3 |
| **F9** Fragmento SVG con Qwen | Medir si el 4B produce fragmentos válidos con `scene-vector` | 12 intentos con tasa de validez y revisión visual; decisión escrita | 1,5 | F5 |
| **F10** Segunda medición y calibración | Rúbrica visual completa, umbrales, reordenar P1 a P3 con `catalog_gap` | Informe `bench/fidelidad/resultados/final/` y entrada en continuidad | 1,5 | todas |

Suma: ≈ 29,5 días-persona. El tramo F0 a F3 (≈ 11 días) ya hace posible el caso de las células.

### Dependencias con el editor por escena (contrato v9)

No leí el contrato v9 (lo implementa otro agente); estas son las condiciones que este diseño necesita y que hay que acordar antes de F1:

1. **El prompt de imagen es el objeto `visual_action`, no un texto suelto.** El editor lo muestra como una línea y debe guardar los campos (`must_show`, `source`) para que la validación semántica funcione. Si v9 solo guarda texto libre, se mapea a `must_show: [texto]` con `source: user` (degradación definida en §2.1).
2. **Regeneración con acción editada.** Debe existir un modo de regeneración que acepte la dirección editada y salte la etapa 1 (hoy no existe un `RegenMode` que lo haga; es el pendiente documentado de v7). `source: user` impide que el director la reescriba.
3. **`brief_hash` y obsolescencia.** El brief cambia al ampliarse el catálogo; la dirección de un proyecto antiguo queda marcada `direction_stale`, como ya ocurre.
4. **El usuario ve `resolved` y los `catalog_gap`.** Es la forma de no repetir «el libro desaparece sin aviso».
5. **Orden.** F1 puede empezar con el campo en solo lectura (el front ya muestra la dirección en solo lectura) y activar la edición cuando v9 la publique.


## Dibujo local de elementos fuera del catálogo

El director nombra los elementos concretos en `visual_action.must_show`, aunque no existan en el catálogo. Tras la resolución normal, si el sujeto o un elemento solicitado queda sin resolver y hay una posición disponible, el rol `SceneIllustrator` recibe la narración, la acción visual, la indicación del editor y los colores del preset. Elige un candidato, una receta y rasgos pequeños como el tipo de pico, cola o soporte. Rust dibuja el perfil de cuadrúpedos, la bocina sobre una base y el frente de electrodomésticos con proporciones y uniones definidas. El dibujo libre admite hasta 24 capas de elipses, rectángulos, polígonos, trazos abiertos y curvas cuadráticas abiertas o rellenas. Si el modelo entrega capas propias, esas capas tienen prioridad sobre una receta incluida en la misma respuesta. Rust interpreta coordenadas acotadas y construye el SVG. Rust construye el SVG en un lienzo de 100 × 100, aplica la validación de fragmentos y prueba los slots libres. Si el plano está lleno, un dibujo puede ocupar el lugar de un apoyo secundario. Cuando el sujeto necesita dibujo, también puede sustituir un símbolo que solo represente una parte del sujeto. Se respetan los personajes del reparto, los props explícitos y las elecciones de símbolo fijadas por el usuario. Cuando el dibujo es el sujeto y el plano carece de reparto y objetos pedidos expresamente, se centra en primer plano y desplaza los apoyos automáticos.

En un plano de objeto automático, una solicitud de dibujo del sujeto completo puede usar directamente su silueta cuando se reconoce el sustantivo y, opcionalmente, el color. Se admiten delfín, ballena, serpiente o culebra, elefante, ajolote, pangolín, jirafa, tortuga, mariposa, bicicleta y piano. Esto incluye `@dibujo` escrito por el director local. Una indicación del usuario, una metáfora, un cambio físico reconocido o una descripción más específica conservan la vía de autoría anterior. La biblioteca genérica por clase sigue siendo opcional. La [prueba de animales](../../bench/fidelidad/animales-local.json) contiene dos narraciones reproducibles.

El dibujo libre se centra con un margen de cinco unidades cuando hay espacio y una ampliación máxima de 2×. El encuadre incluye los controles de las curvas, los bordes de las franjas y los trazos. La comprobación opcional de altura mide los extremos visibles de las curvas cuadráticas. El esquema y el decodificador solo admiten la receta de recorrido obstruido cuando el verbo del modelo indica una obstrucción y la narración nombra una vía física.

El [prompt del dibujante](../../crates/ferimenty-playbook/assets/prompts/dibujante_escena_v2.md) y la salida JSON describen formas y rasgos que cualquier backend del puerto `LlmBackend` puede producir. La versión predeterminada evita ejemplos de coordenadas que se copiaban entre sujetos. Para comparar con el prompt anterior se puede usar `FERIMENTY_SCENE_DRAWER_V2=0`. En un perfil Ollama, `[llm].illustration_model` permite asignar un modelo distinto. Si se omite, hereda `scene_model`. El adaptador descarga el modelo anterior antes de cambiar y libera el del dibujante antes de la captura.

Se persiste un `fragment` y un prop con el id reservado `dibujo-local`. El prop usa los slots y la geometría de los demás objetos. El editor muestra un aviso con el elemento generado y permite precisar rasgos en el prompt y regenerar la imagen. En `Mostrar:`, el sufijo `@dibujo` solicita el modo libre para un elemento incluso si el catálogo lo reconoce. Si hay varias solicitudes en un plano se procesa la primera para respetar el espacio de dibujo disponible. Si el modelo se abstiene o falla, se conserva la escena anterior al dibujo y se registra el aviso. Si se pide un dibujo y la respuesta es inutilizable, se permite un reintento. Se guarda hasta un dibujo por plano. El registro compartido entre escenas y los paquetes de estilo siguen en [Estilos y entidades](ESTILOS-Y-ENTIDADES.md).


## Elipsis visual y protagonistas stickman

La dirección interna del modelo local puede usar `visual_action.form = "elipsis"`. El fotograma muestra una pista, una reacción, el resultado de una acción o una relación entre dos elementos. La narración conserva los hechos y completa la parte que la imagen omite. Si la pista es una caja fuerte cerrada, se puede acompañar de una interrogación y dejar ocultos el contenido y el acto de guardar. Una vista lateral con una persona y un coche sitúa un incidente de tráfico con una calle o un tramo de suelo.

La cobertura de una elipsis sigue exigiendo el reparto, los objetos y las señales que la dirección eligió mostrar. El relleno automático deja fuera el inventario de la narración y los objetos omitidos pasan fuera de la cola de dibujo. La plantilla `prop-focus` permite poner un objeto en primer plano con reparto opcional. Los fondos de calle y habitación separan el suelo con una línea horizontal y un color distinto. La calle añade edificios en segundo plano, acera y marcas viales. Los perfiles de suelo del catálogo describen un símbolo sin medallón, su altura relativa a una persona y su proporción de ancho a alto. En una composición con una figura de cuerpo entero, el primer objeto compatible en un slot inferior comparte la línea de apoyo con la figura. Un objeto héroe situado al centro también puede usar este encuadre. El motor ajusta la escala al espacio disponible. Los perfiles de coche, bicicleta, sillón y puerta funcionan con diferentes fondos y personajes. Si la dirección local menciona el suelo o la sombra como ambiente, el motor los compone. En una viñeta de conducción y frenado con reparto, agrega un vehículo identificable cuando la dirección omitió ese apoyo.

El selector de estilo ofrece **Stickman · historias con personas** (`trazo-stickman`). Los personajes usan cabeza circular, extremidades de línea, expresiones y poses del reparto. El preset admite fondos y objetos ambientales igual que la composición habitual. El ajuste anterior de migración del identificador histórico `stickman` conserva su equivalencia a `simple-eficaz`.

Estas pautas entran en los prompts de autoría interna. Las herramientas MCP que reciben una spec de un creador externo conservan su validación y su capacidad de entregar una composición propia.


Las imágenes que se guardan como PNG salen del compilador Rust y de la captura local con Chromium. El LLM local propone la dirección y la spec en la autoría interna. Cuando se corrige un símbolo, un fondo o una proporción del compilador, se puede recapturar esa misma spec y conservar así una comparación de render reproducible.


## Del plano general al detalle

El segmentador local puede planear un plano de contexto seguido de un acercamiento a la pista que explica la historia. El concepto de cada plano guía a su director. El detalle puede usar una elipsis, encuadrar una pieza grande y dejar fuera el objeto entero o el reparto sin perder el vínculo narrativo. Se respetan la densidad elegida, los cortes de voz y el presupuesto de PNG. [Presupuesto y corte interno](CAMBIO-6.md).

En la autoría de dos etapas, un detalle aislado se encuadra con `prop-focus`. La pista elegida por el director ocupa el centro y se conservan los apoyos visuales que haya pedido. Si la pista requiere un personaje, su pose o su atuendo, la composición conserva ese reparto. La regla usa la dirección y los elementos resueltos del cuadro. También puede pasar un objeto nuevo al dibujante vectorial. En el plano inicial de un corte interno, un objeto de suelo del catálogo puede tomar un slot inferior libre junto a la figura para conservar su escala.

## Dirección según la narración de cada plano

La guía compartida de autoría local parte de la narración completa del plano y elige qué se reconoce de un vistazo. El tipo del nodo propone una composición. Los datos de continuidad aportan nombres, símbolos y rasgos reconocibles por el catálogo. Las descripciones globales de lugares y las acciones futuras de la memoria se reservan para el brief consultable. Si la voz nombra una identidad aprobada que el segmentador omitió, el director vuelve a tenerla disponible.

Los modos de una llamada y de dos etapas guardan `visual_action`. Cuando la dirección elige una figura episódica, `role` vincula un símbolo libre a un papel mencionado en la voz y `outfit` permite darle un rasgo visual. Si el modelo escribe el papel en texto, Rust asigna un símbolo libre a un rol que aparece literalmente en el plano. Los símbolos genéricos del segmentador dejan de aportar una identidad cuando la memoria conoce personajes con nombre. La preparación de la spec concilia el reparto con el plan, retira los props que el autor agregó fuera de la dirección y pasa los objetos descritos que sigan sin símbolo al dibujante vectorial. Con una forma visual elegida, la cobertura se limita a los objetos que pidió el plan. La cobertura automática por sustantivos sigue disponible para planes que no eligen forma. La generación de escenas conserva libertad para usar una metáfora reconocible, un entorno o un detalle aislado.

La guía pide una justificación breve en `emphasis` antes de componer. La razón cita el hecho central de la voz y vincula la elección visual con ese hecho. El render usa el título y la escena. Una reacción puede quedar en la expresión del personaje si el objetivo o la prueba cuentan mejor la historia.

El autor local conserva paneles de comparación cuando la narración expresa un contraste y sustenta ambos rótulos. Una interacción puede usar un solo encuadre con los personajes. La composición automática dejó de generar rótulos a partir de los identificadores de personajes. Las comparaciones de escala siguen disponibles dentro de un plano.

Cuando el sujeto elegido es un prop resuelto en una composición con figuras, el motor puede darle el foco principal. Los dibujos nuevos en planos con reparto se apoyan en una palabra de la voz o en una metáfora explícita. Las descripciones de identidad y pose quedan en el reparto. Los títulos del autor local pueden corregir tildes, acortarse y recuperar una frase corta de la voz cuando introducen varias palabras ajenas al plano.

En dos etapas, si la dirección se quedó en una imagen secundaria y omitió algo que está en juego en un objetivo explícito de la voz, el director recibe ese fragmento para revisar su elección. Se hace una revisión por dirección y se conserva la propuesta previa si la respuesta no valida. En un lienzo vertical, un prop protagonista sin perfil de apoyo físico ocupa una franja por encima del reparto. Los props secundarios se acomodan a sus lados.

Si la voz vuelve a mencionar el sujeto de un plano anterior que tuvo un prop protagonista, el siguiente autor local recibe ese símbolo como referencia. Puede reutilizar la silueta si corresponde a la misma entidad. Para mostrar un cambio, el plan puede usar una señal secundaria como una gráfica ascendente sin cifras. La intención de alivio tiene una expresión propia. Cuando el objeto basta, la guía puede elegir un detalle con el reparto vacío.

El director local puede pedir un contorno nuevo con `@dibujo` al final de la primera pista. Cuando la pista principal o su acción contienen un modificador de estado físico, como «partido», «doblado» o «caído», el motor busca una variante del símbolo con ese estado. Una caída o inversión puede componerse orientando la silueta conocida. Para otros cambios sin variante, el dibujante recibe el objeto y el estado que debe mostrar y devuelve las capas. El fragmento validado tiene prioridad como foco y puede sustituir el símbolo anterior del mismo sujeto. Si la pista es un plano de detalle, puede ocupar la composición por sí sola. Las señales de apoyo se eligen por su contribución a la escena, con indicaciones para dejar a la voz los sonidos y reacciones que ya explica.

Las reglas operan sobre la dirección interna y el contrato de capas del dibujante. El [corpus de encuadres](../../bench/fidelidad/fixtures/encuadres-nuevos.json) permite comparar el hecho narrado, el plan, la spec y el PNG en historias de temas distintos.

El dibujante recibe instrucciones para que los recorridos, sus bordes y el punto de contacto se lean en una vista común. La capa `strip` dibuja una superficie rellena a partir de filas `[y, izquierda, derecha]` ordenadas de arriba abajo. Permite alinear franjas anidadas y variar su ancho en perspectiva. En un primer plano aislado generado automáticamente, el fondo ambiental requiere respaldo de la narración o de su reparto. Las indicaciones del editor conservan prioridad. [Instrucciones del dibujante](../../crates/ferimenty-playbook/assets/prompts/dibujante_escena.md).

El director puede pedir una única ilustración para conservar el contacto físico entre dos objetos. Si la primera respuesta para un dibujo solicitado contiene geometría inutilizable, el dibujante puede reintentarlo una vez con formas más sencillas. El lector de direcciones del modelo interpreta las etiquetas normales mediante el catálogo y reserva los símbolos fijados para las elecciones del editor.

Si el autor agota los intentos, el respaldo puede conservar un objeto del plan o de la narración como foco cuando el plano carece de reparto. Conserva la dirección disponible para que el dibujante pueda resolver una solicitud pendiente. El resultado conserva su estado de respaldo.

Si hay un sujeto principal fuera del catálogo, su dibujo puede desplazar una solicitud automática de un detalle secundario. El arte de biblioteca aplica el color explícito del objeto mediante su relleno o trazo, con las líneas interiores legibles.

La recuperación automática de símbolos deja fuera menciones explícitas de ausencia, como «sin un motor». Si el objeto también aparece afirmativamente en el plano, puede ser candidato. En un explicativo sin reparto, cuando las palabras del foco aparecen en la narración y el catálogo carece de ese objeto, la dirección puede enviarlo al dibujante antes de sustituirlo por un sustantivo más frecuente.

Un plano aislado de un cierre con bisagra puede usar una composición con marco y hoja compartidos entre estados. El borde diferencia el contacto de la abertura. La composición coloca un obstáculo visible en la junta y representa el sentido del flujo si la narración lo indica. Para una narración con estados opuestos y espacio para otra imagen, la segmentación propone un corte en una pausa. El segundo plano requiere tiempos de palabra válidos y al menos 1,5 segundos de lectura a cada lado. El modo de cantidad exacta conserva su presupuesto y las direcciones editadas conservan prioridad.

Para un recorrido obstruido, el dibujante puede elegir materiales y una forma de obstáculo. Si la dirección pide un dibujo y la voz confirma un recorrido físico y un obstáculo reconocible, Rust puede componerlos directamente sobre un eje común con colores disponibles en los seis presets del núcleo. Cuando hay varias formas de obstáculo posibles, el instante elegido por el director debe identificar cuál se ve. La vía de capas libres sigue disponible para formas que requieren otra construcción.

### Fondos según la narración

El motor local contrasta el lugar propuesto por el modelo con la voz del plano. Busca palabras completas sin distinguir mayúsculas ni acentos. Si falta el lugar, puede recuperar una ubicación explícita del catálogo, como «en la biblioteca». Las decisiones del editor y sus notas conservan prioridad.

Los tres entornos naturales usan [reglas en español](../../crates/ferimenty-app/src/stages/scene_backdrop.rs). Una ballena que sube a la superficie activa `mar-abierto`. Un buzo que se sumerge en el océano activa `bajo-agua`. Un pinar activa `bosque`. El agua por sí sola, un acuario y una fotografía del delfín no bastan para situar la escena en el mar. Las reglas cubren frases concretas y pueden fallar con negaciones o metáforas nuevas.

El [arte vectorial](../../crates/ferimenty-playbook/assets/symbols/nature.svg) separa planos mediante escala y superposición. El bosque usa un sendero en perspectiva. Cada entorno incluye una versión Pixel retro. Los seis estilos definen el color base. La selección y el dibujo del fondo se ejecutan localmente sin una llamada adicional al modelo. La versión `scene-compiler/12` invalida la caché de las escenas anteriores.

### Revisión automática de gestos y encuadre

El [revisor local](../../crates/ferimenty-scene/src/review.rs) actúa antes y después de la captura. Al terminar la composición automática contrasta la pose con la narración de la toma. Si hay una sola figura y una indicación clara, puede corregir una mano levantada o una señal hacia arriba. La pose `senala-arriba` también satisface las peticiones genéricas de señalar y de levantar la mano. El lector prioriza la expresión más específica y distingue «saludar» de «salud». Se valida el cambio antes de aceptarlo. Se excluyen las ediciones manuales, las elipsis visuales, el arte completo externo y las composiciones con puesta en escena especial.

Chromium mide la caja de cada figura SVG de cuerpo completo en las composiciones compatibles. Quedan fuera los dibujos de espaldas, Stickman y el estilo heredado. Un plano medio o un primer plano puede cortar las piernas intencionadamente. Si la única clase de error es `clipped_edges` bajo `/cast/`, el [flujo de imágenes](../../crates/ferimenty-app/src/stages/scenes.rs) puede probar una vez por captura un plano general centrado antes de volver al modelo. Se exige que la alternativa pase la validación, conserve el reparto medido, carezca de errores de captura y produzca un PNG decodificable del tamaño solicitado. Una alternativa fallida se descarta y sigue la política existente de reintentos. Las correcciones aceptadas quedan en `informe.auto_fixes`.

El compilador usa `scene-compiler/15`. Esta revisión combina reglas de español y medidas del navegador. No reconoce de forma general objetos, anatomía ni significado a partir del PNG. La [prueba de Chromium](../../crates/ferimenty/tests/review_media.rs) usa una escena guardada y un desplazamiento artificial para reproducir un recorte.

## Objetos ilustrados por estilo

El compilador coloca la silueta de los símbolos de la biblioteca directamente en el plano. Usa color en las superficies cerradas y conserva los detalles abiertos como trazos. Aplica el mismo arte a un símbolo usado dentro de un fragmento para representar un objeto tumbado o invertido. Los perfiles de suelo siguen aportando su geometría física cuando corresponden.

La dirección local puede elegir una forma compuesta cuando el sujeto tiene una cabeza y un mango reconocibles. El motor une las piezas y pinta superficies y reflejos con colores del preset. Una cuchara o una sartén con el mango doblado comparte la construcción del mango, y la cabeza distingue el objeto. Cada perfil admite un mango recto o doblado. Las formas sin un perfil apropiado pueden pasar al dibujante de capas, que recibe instrucciones para dar volumen con dos tonos y mantener legible el contorno. La autoría de estos planos sigue usando el puerto `LlmBackend`.

### Ambiente y detalle moderado

En la autoría interna, la paleta toma primero la iluminación que indica la voz. Si el fondo ambiental coincide con el plano anterior, conserva su tono. Cuando cambia el entorno, usa el color de ese lugar. La emoción aporta el color de respaldo si el plano carece de lugar. Cocina y taller tienen fondos con pocas superficies y elementos de referencia. El título conserva contraste con el fondo al quitar el acento cromático cuando resulta insuficiente. Cada preset aporta sus tonos mediante `scene_bg`. El compositor comparte estas reglas entre la autoría de una llamada, la de dos etapas y el respaldo local.

La autoría local usa pose y expresión para mostrar una reacción. El motor retira viñeta, chips y marcas añadidas por el autor automático. El compilador omite la burbuja vacía y el destello implícitos de las plantillas de pensamiento y alerta. Los símbolos que forman parte de la acción visual siguen disponibles como props. El dibujante usa una silueta, unos rasgos distintivos y un brillo o sombra discreta cuando comunica el material. Puede añadir piezas si explican la función o el cambio físico narrado.

Cuando hay reparto visible en un plano medio o general, un brazo, una mano o una mirada puede representarse mediante el gesto del personaje. La etapa de dibujo libre evita generar una pieza separada para ese gesto. Las capas del dibujo libre reservan el espacio exterior transparente. El compositor descarta capas identificadas como adorno de fondo y las superficies de escena que casi cubren el lienzo del objeto. En el perfil de objetos con mango, una mancha elegida por la dirección y descrita por la voz se puede pintar en la superficie con un color de material.

## Visión y difusión locales: ajustes del proyecto

Desde esta versión no hacen falta variables de entorno. `ProjectSettings` tiene dos ajustes, ambos apagados por defecto y ausentes en los proyectos anteriores:

- `vision_local`: revisa con el modelo de visión de Ollama cada captura de las escenas automáticas (solo advierte).
- `difusion_local`: genera con Stable Diffusion el paisaje de fondo de las escenas automáticas.

`GET /api/salud` informa `vision_local_disponible` (hay captura real y Ollama) y `difusion_local_disponible` (macOS con Apple Silicon y el entorno preparado con `tools/difusion-local/preparar.sh`, en `~/Library/Application Support/Ferimenty/diffusion-runtime` o `FERIMENTY_DIFFUSION_HOME`). El formulario de Nuevo proyecto ofrece las dos casillas y las deshabilita con el motivo cuando el equipo no cumple. `create_project` acepta `local_vision` y `local_diffusion`, y `get_video_options.readiness` informa `local_vision` y `local_diffusion`. `FERIMENTY_LOCAL_VISION=1` y `FERIMENTY_LOCAL_DIFFUSION=1` siguen forzándolos para todos los proyectos. La petición explícita de fondo asistido de una IA externa no depende de `difusion_local`.

La vista previa del movimiento de una escena (antes solo `get_scene_preview` por MCP) tiene ahora `POST /api/proyectos/{id}/escenas/{nodo}/movimiento/vista-previa` y un botón «Ver el movimiento» en el editor.

## Difusión local opcional

En macOS con Apple Silicon se puede generar el paisaje de las escenas automáticas con [Stable Diffusion 1.5](https://huggingface.co/stable-diffusion-v1-5/stable-diffusion-v1-5). Consulta la licencia CreativeML OpenRAIL-M de la ficha antes de descargar o redistribuir los pesos. El personaje, el gesto, los objetos y el título siguen siendo capas del compilador. La opción viene desactivada por el coste de tiempo y memoria.

**Instalación desde la app.** En un Mac con Apple Silicon el asistente de primer arranque ofrece instalarla con un botón («Instalar los fondos con difusión local»): descarga los pesos con verificación SHA-256 y prepara un entorno aislado con `uv` y dependencias fijadas por hash, sin Python del sistema ni terminal. Lo que sigue es la instalación manual, equivalente.

Desde la raíz del repositorio, con Python 3.12 y el entorno habitual del perfil `dev-mac`, ejecuta estos comandos.

```sh
tools/difusion-local/preparar.sh
cargo build --locked -j 3 -p ferimenty
tools/difusion-local/ferimenty.sh "${CARGO_TARGET_DIR:-target}/debug/ferimenty" serve --profile dev-mac
```

El primer comando requiere red para instalar las dependencias y bajar los archivos que falten. Se comprueban las huellas de [la revisión fijada](../../tools/difusion-local/sd15.json). El entorno ocupa unos 3,3 GB en el M1 de pruebas. Se guarda en `~/Library/Application Support/Ferimenty/diffusion-runtime`. Se puede elegir otra ruta absoluta con `FERIMENTY_DIFFUSION_HOME` y otro intérprete de preparación con `PYTHON312`. El lanzador define `FERIMENTY_LOCAL_DIFFUSION=1`, `FERIMENTY_PHOTO_PYTHON` y `FERIMENTY_PHOTO_MODEL` solo para el comando que recibe. Iniciar sin el lanzador mantiene la configuración habitual.

- Se requiere captura real con Chromium. Se admiten bosque, biblioteca, calle, parque, montaña, mar abierto y bajo el agua en `simple-eficaz`, `comic-warm` y `flat-night`. La selección automática excluye planos con dirección manual, arte propio, escenas sobre superficies, vehículos, escaleras, miradas de espaldas y plantillas no componibles. Los encuentros entre personajes sí admiten estos fondos. Para arte externo existe la [petición explícita de fondo asistido](IA-EXTERNA-ILUSTRACION.md#fondo-asistido-para-un-primer-plano-transparente).
- Tras liberar el LLM, se consulta la biblioteca y se genera el fondo si aún no hay una coincidencia válida. El proceso recibe una descripción de catálogo, formato y semilla 42. La inferencia es local, con 16 pasos y pesos safetensors. La difusión usa Metal en el M1 y la decodificación y el verificador de contenido usan CPU en FP32. Las resoluciones de generación son 384 × 640, 640 × 384, 512 × 512 y 448 × 576 según el formato. El compilador adapta el encuadre a la salida.
- El motor tiene un límite de cinco minutos por intento. Una respuesta inválida, un rechazo del verificador o un fallo del motor conserva el vector y deja `diffusion_unavailable` en el informe. El fallo se recuerda en esa ejecución. Cancelar interrumpe el proceso.
- El PNG estático se guarda en `bg.local_png` con un máximo de 393 216 caracteres base64. Se valida y recodifica antes de incrustarse en el SVG. Forma parte de la huella de la escena y permite recapturas sin el modelo. Al editar una especificación se conserva el fondo previo si coinciden lugar, formato y estilo. La autoría del LLM y la edición manual no pueden introducir píxeles en ese campo.

### Biblioteca local de fondos

La autoría local y el fondo asistido de la IA externa comparten `biblioteca/fondos` dentro del directorio de datos. Solo se guardan fondos de catálogo generados con difusión. El guion, las referencias del usuario y los SVG no se almacenan aquí. La clave contempla la descripción con estilo y lugar, las dimensiones, la semilla, el código del generador y las rutas, tamaños y fechas de los archivos del modelo. La aplicación necesita la configuración de difusión activa para consultar esta biblioteca.

Se guardan hasta 96 entradas de hasta 288 KiB de PNG cada una más su huella SHA-256. Se retiran primero las más antiguas. Se comprueban la huella, el tamaño, las dimensiones y la decodificación antes de reutilizar una imagen. Si se pierde o se daña una entrada, se vuelve a generar. Un fallo de escritura en la biblioteca no descarta un fondo válido. Borrar esta carpeta no afecta a los PNG ya incorporados a las escenas.
