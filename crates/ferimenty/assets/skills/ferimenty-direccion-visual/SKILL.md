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
   - `detail`: un objeto o una mano que cuenta algo (la jeringa, la carta, el reloj).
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

## Qué escribir (lo justo, 30–60 palabras por escena)
```
{ "scene_id": "s05",
  "what_happens": "Matt corre por el callejón mientras dos sombras lo persiguen y el barro le cubre un brazo",
  "place": "callejón de noche, contenedores y charcos",
  "shot": "wide",
  "characters": [{"who":"Matt","pose":"corre hacia la cámara","body":"full","expression":"pánico"}],
  "objects": ["contenedores", "charcos"],
  "motion": [{"piece":"matt","action":"cruza de izquierda a derecha corriendo"},
             {"piece":"sombras","action":"lo persiguen a distancia, más lentas"},
             {"piece":"lluvia","action":"cae todo el tiempo"}],
  "mood_and_light": "tensión, luz fría y un farol naranja",
  "different_from_previous": "pasa de un plano medio en interior a un plano general exterior" }
```
Entrégalas por tandas de 10 a 20 con `plan_scene_visuals`. Lo rechazado vuelve con el motivo: corrige solo eso. Con `get_scene_plans` recuperas el plan si pierdes el hilo.

## Lo que el servidor comprueba
- Cada escena: frase con verbo (6–60 palabras), lugar, emoción y luz, al menos dos piezas que se mueven, y en qué se distingue de la anterior.
- Una acción no se cuenta con bustos; un plano `wide` o `full_body` muestra figuras enteras.
- Dos escenas seguidas no repiten plano y lugar.
- En el conjunto: ningún plano en más del 40 % de las escenas, no más de 3 en 10 solo con bustos, algún plano general o de cuerpo completo (15 %) y algún detalle.

## Después del plan
Del plan sale lo que necesitas definir **una vez** con `define_art_assets`: los personajes de cuerpo completo (skill `ferimenty-cuerpos`) con sus expresiones (skill `ferimenty-rostros`) y un fondo por cada lugar distinto. Luego dibujas cada escena siguiendo SU plan (skill `ferimenty-movimiento-2d`) y revisas todo con `get_contact_sheet`: si varias escenas se parecen, cambia las que repiten.
