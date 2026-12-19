---
name: ferimenty-direccion-visual
description: Úsala con Ferimenty ANTES de dibujar ninguna escena. Enseña a planear cada escena con plan_scene_visuals (qué se ve, plano, quién actúa y qué se mueve) para que el video muestre la historia en vez de repetir la misma imagen con subtítulos. submit_scene_art no funciona hasta que el plan está completo y tiene variedad.
---
<!-- ferimenty-skill v1 -->
# Dirección visual: piensa cada escena antes de dibujarla

El error más caro de un video hecho por IA es dibujar la misma imagen en todas las escenas: un busto tras un mostrador con la cabeza moviéndose, mientras la voz cuenta una persecución, una sobredosis y una transformación. La voz dice; **la imagen tiene que mostrar**. Para eso, antes de dibujar planeas TODAS las escenas con `plan_scene_visuals`. El servidor revisa el plan (reglas abajo) y no te deja dibujar hasta que está completo y con variedad.

## Cómo pensar una escena (30 segundos por escena)
1. **Lee su narración y subraya los verbos y los sustantivos.** Verbos: qué ocurre (acusar, correr, inyectar, transformarse, entregar, esconder). Sustantivos: qué hay (jeringa, carta, puerta, cámara de cine, calle, tribunal).
2. **Pregúntate: ¿qué ve alguien que apaga el audio?** Si la respuesta es «dos personas hablando», busca otra imagen: la acción, el objeto, el lugar o el momento que dispara la emoción.
3. **Elige el plano por su función:**
   - `wide`: el lugar entero, escala, soledad, contexto («una ciudad bajo la lluvia, una figura pequeña»).
   - `medium`: relación entre dos o tres personas, de la cintura para arriba.
   - `full_body`: acción física con el cuerpo entero (correr, pelear, bailar, caer).
   - `detail`: un objeto que cuenta algo (la jeringa, la carta, el reloj). Si hay una mano, el brazo entra desde el borde del cuadro: nunca una mano suelta.
   - `top_down`: mesas de juego, mapas, trampas, multitudes.
   - `low_angle`: poder, amenaza (el monstruo, el jefe).
   - `subjective`: lo que ve el personaje (miedo, descubrimiento).
4. **Di quién actúa y con qué cuerpo.** Una acción se ve con el cuerpo: `body: full` o `half`. El busto es para una reacción o un diálogo íntimo, y como mucho 3 de cada 10 escenas.
5. **Elige al menos dos piezas que se mueven** y cómo (entra corriendo por la izquierda, las gotas caen, la cámara del fondo parpadea). Lo que se mueve cuenta la acción.
6. **Cambia algo respecto a la escena anterior** (plano, lugar, composición) y dilo. Dos escenas seguidas no repiten plano y lugar.
7. **Emoción y luz:** una frase («tensión, luz roja de emergencia»). El color y la luz cambian con la emoción y el lugar.

## De narración a imagen (ejemplos)
- «Mia lo acusa»: `medium` o `low_angle`, Mia con el brazo extendido señalando (el brazo se mueve), Matt retrocede un paso; NO dos bustos mirando al frente.
- «Caitlyn le inyecta una dosis»: `detail` de la jeringa entrando en el brazo y, en la siguiente escena, `wide` de la habitación con la figura caída en la cama.
- «Persecución»: `wide` de la calle con Matt corriendo de cuerpo completo de izquierda a derecha, perseguidores detrás, edificios que pasan más lentos (profundidad).
- «Se transforma»: `detail` de la mano volviéndose arcilla (escala y opacidad cambian), luego `low_angle` de la criatura.
- «Años después…»: `wide` del lugar cambiado (otra hora, otra estación) antes de volver a los personajes.

## Qué escribir (30–60 palabras por escena, SIN frases genéricas)
No copies la frase de la escena en la pose, no repitas el mismo movimiento («luz y reflejos…») en varias escenas ni dejes la lista de objetos vacía: el servidor rechaza el relleno. Cada escena tiene sus gestos concretos, sus objetos y sus movimientos.
```
{ "scene_id": "s05",
  "what_happens": "Matt corre por el callejón mientras dos sombras lo persiguen y el barro le cubre un brazo",
  "place": "callejón de noche, contenedores y charcos",
  "shot": "wide",
  "characters": [{"who":"Matt","pose":"corre hacia la cámara","body":"full","expression":"pánico"}],
  "objects": ["contenedores", "charcos", "farol naranja"],
  "motion": [{"piece":"matt","action":"cruza de izquierda a derecha corriendo"},
             {"piece":"sombras","action":"lo persiguen a distancia, más lentas"},
             {"piece":"lluvia","action":"cae todo el tiempo"}],
  "mood_and_light": "tensión, luz fría y un farol naranja",
  "different_from_previous": "pasa de un plano medio en interior a un plano general exterior",
  "key_moment": null }
```
Entrégalas por tandas de 10 a 20 con `plan_scene_visuals`, y después planea el movimiento con `plan_scene_motion` (skill `ferimenty-movimiento-2d`). Lo rechazado vuelve con el motivo: corrige solo eso. Con `get_scene_plans` recuperas el plan si pierdes el hilo.

## Momentos imprescindibles (cuando el tema es real)
Marca con `key_moment` («la pelea del club», «la alfombra roja con la cara reconstruida») las escenas que la gente espera ver. Esas escenas exigen más detalle: plano `wide`, `full_body`, `low_angle`, `subjective` o `top_down`; al menos 3 piezas que se mueven, 3 objetos o rasgos del lugar y la luz descrita. Dales más peso: más de una escena si hace falta y los personajes importantes de cuerpo entero.

## Lo que el servidor comprueba
- Cada escena: frase con verbo (6–60 palabras), lugar, emoción y luz, al menos un objeto, al menos dos piezas que se mueven (con acción propia, no copiada), una pose propia por personaje y en qué se distingue de la anterior. Máximo 4 personajes principales por escena (una multitud va en `wide` o `top_down`).
- Una acción no se cuenta con bustos; un plano `wide` o `full_body` muestra figuras enteras.
- Dos escenas seguidas no repiten plano y lugar.
- En el conjunto: ningún plano en más del 40 % de las escenas, no más de 3 en 10 solo con bustos, algún plano general o de cuerpo completo (15 %) y ningún texto copiado en 3 o más escenas.

## Después del plan
Del plan sale lo que necesitas definir **una vez** con `define_art_assets`: los personajes de cuerpo completo (skill `ferimenty-cuerpos`) con sus expresiones (skill `ferimenty-rostros`) y un fondo por cada lugar distinto. Luego dibujas cada escena siguiendo SU plan (skill `ferimenty-movimiento-2d`) y revisas todo con `get_contact_sheet`: si varias escenas se parecen, cambia las que repiten.

Para un paisaje de catálogo, consulta `get_illustration_tasks.background_guide`. Puedes enviar el primer plano sobre transparencia y pedir en `submit_scene_art` un `assisted_background` como `{"place":"bosque","contacts":[{"x":50,"y":80,"width":22}]}`. El centro del apoyo y su ancho se expresan en porcentajes enteros del lienzo. Omite los contactos en saltos, agua o si se mueven los pies o la cámara. Conserva los gestos y los objetos de la historia. Revisa el PNG antes de continuar. Si necesitas un lugar preciso o ya dibujaste el fondo, omite la ayuda.

## Una o varias ilustraciones por narración
Tú decides cuántas necesita cada idea. Si una basta, una. Si la narración cuenta un cambio, un contraste, una secuencia o algo que un dibujo no explica bien, divídela con `define_beats` en dos o más beats seguidos. Corta en la palabra donde de verdad cambia lo que se ve, para que cada dibujo dure lo que dura su parte narrada (el audio real fija cuándo aparece cada uno; evita tomas menores de 1,5 s). Cuando son tomas de una misma idea, conserva encuadre, paleta y personajes, marca la siguiente con `before_after: true` (puede repetir plano y lugar) y di en `different_from_previous` qué cambió.

## Contexto de la historia al ilustrar
`get_illustration_tasks` entrega, junto a cada escena, la narración de las dos anteriores (`previous`), la siguiente (`next`) y la memoria de la historia (`story_memory`: personajes con su aspecto, lugares, época y tono). Úsalos como contexto, no como límite: mantén a cada personaje igual de una escena a otra, retoma el lugar donde quedó la anterior y deja preparada la siguiente. Si la memoria trae algo que verificaste distinto, corrígela con `submit_story_memory` antes de seguir.

## Fondos: un lugar, un fondo (y no el mismo ventanal en todas partes)
El fallo más visible de un video largo es que **todas las escenas ocurren en la misma habitación**: el mismo ventanal con skyline, el mismo suelo en perspectiva con líneas que convergen y los mismos haces de luz, aunque la historia pase del club a la alfombra roja y al laboratorio. Reglas:
- **Cada lugar del plan tiene su propio fondo** (`define_art_assets`, id con `fondo-`: `fondo-club`, `fondo-alfombra`), con su arquitectura, su paleta, su hora y sus objetos propios. El servidor rechaza (`background_reused`) usar la misma pieza de fondo para más de dos lugares distintos del plan, y el plan se rechaza si hay muy pocos lugares para las escenas (al menos uno por cada 10) o si un lugar ocupa más de un cuarto del video.
- **Los fondos salen de cómo es el lugar de verdad.** En obras o hechos reales, describe cada lugar importante en `locations[].description` de `submit_story_memory` (mínimo 3, con arquitectura, color y luz verificados) y dibuja desde esa descripción.
- **No uses una plantilla de fondo por defecto** (ventanal + ciudad + piso con rejilla). Si dos lugares se parecen de verdad (dos pasillos), cambia lo que los distingue: color dominante, objetos grandes, hora, clima.
- **El mismo lugar puede repetir su fondo** pero con otro encuadre (acércate a un rincón, cámbialo de lado), otra hora o otra luz, y con elementos que cambian (la puerta abierta, el vaso roto).
- En la hoja de contacto, si al mirarla de lejos no distingues dónde ocurre cada escena, los fondos se repiten: rehaz los que se parezcan.

## Escribe el plan TÚ, escena por escena, con el contexto de la historia
El plan no se genera con una regla, una plantilla ni un bucle que rellena frases con el nombre de la escena («Cambia el foco hacia…», «al avanzar la toma», «luces se desplazan hacia la izquierda detrás de X en Y»). Eso se rechaza (`plan_rejected`: «la frase … aparece en N escenas»). Para cada escena, antes de escribirla, piensa tú mismo:
1. **Dónde está la historia:** qué pasó justo antes, qué va a pasar después y qué cambia en esta escena para los personajes (qué sabe, qué quiere, qué pierde).
2. **Qué dice la narración de ESTA escena:** el hecho concreto (quién hace qué a quién) y su verbo. Eso es lo que se debe ver, con ese verbo.
3. **Cómo lo contaría la película o la obra:** el ángulo, el gesto, el objeto clave, la luz. En obras reales, usa lo que investigaste.
4. **Qué imagen lo cuenta sola** si la persona apagara el sonido.
Solo entonces escribe `what_happens` (con verbo y contacto), las poses con el cuerpo, los movimientos y la luz, con palabras propias de esa escena.

## Lo que la narración cuenta se muestra
Si la narración dice que alguien **mata, golpea, arranca, muerde, dispara, besa, abraza, se derrite, inyecta o atropella**, la imagen lo muestra: el contacto (la mano en el cuello, el arma, la mordida, los labios) y, en una muerte, cómo queda la víctima (cae, yace inmóvil). El servidor rechaza un plan que suaviza la acción («Frank cae mientras forcejea» cuando el texto dice que Matt le arranca la mandíbula y lo mata). La obra manda: si la película es violenta, la escena lo es, **estilizada** (formas planas, sangre o barro como color, planos que cortan, sombras) pero **literal**, sin gore gratuito. Una escena cuya acción es mortal no se resuelve con dos personajes de pie y un brazo estirado que toca el hombro.
- Si la escena de verdad no debe mostrar el hecho (un recuerdo, una amenaza, algo que solo se menciona), explícalo en `metaphor` y muéstralo como tal; para una muerte o un golpe de la historia, no sirve.
