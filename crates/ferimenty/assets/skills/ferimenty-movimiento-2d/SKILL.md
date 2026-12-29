---
name: ferimenty-movimiento-2d
description: Úsala con Ferimenty al dibujar cada escena con submit_scene_art. Enseña a separar el dibujo en piezas con id y a animarlas con pistas de movimiento (entrar, cruzar la escena, pasar un objeto de mano en mano, repartir cartas, caminar, fondo vivo, trazos que se dibujan) para que no parezca una presentación.
---
<!-- ferimenty-skill v1 -->
# Movimiento 2D real con `submit_scene_art`

Dibuja cada escena siguiendo SU plan de `plan_scene_visuals` (el plano, quién actúa y qué se mueve que tú misma escribiste). Los personajes son de cuerpo completo (skill `ferimenty-cuerpos`) y el movimiento sale de los verbos de la escena, no de mover la cabeza.

Un video no es una serie de imágenes que aparecen y desaparecen. Las cosas **viajan** por la escena, el fondo está **vivo** y lo que dice la voz se **ve hacer**.

Antes de dibujar, si aparece algo real (una persona, un personaje de una película, una marca, un lugar), ten a la vista su ficha visual verificada (skill `ferimenty-hechos-reales`) y respétala en cada escena.

Para personas y personajes con cara, sigue la skill `ferimenty-rostros` (receta de cara simétrica y qué efectos no deben cruzarla).

## Primero planea el movimiento (`plan_scene_motion`), y por qué
El movimiento de plantilla (un barrido de luz, un paso al costado y la cabeza que se inclina, igual en las 60 escenas) no cuenta nada: se rechaza. Después de `plan_scene_visuals` y ANTES de dibujar, planea con `plan_scene_motion` el movimiento de **cada** escena, pensando tú mismo en la historia:
1. **Contexto** (`story_context`): qué pasó antes, qué cambia aquí para los personajes y por qué la escena se mueve como se mueve.
2. **Quién se mueve** (`movers`): cada pieza (el id de su grupo en el dibujo), si **actúa**, **reacciona**, **expresa una emoción**, es un **objeto** o es el **ambiente**; **qué hace en concreto** (con verbo, dirección y con qué), **por qué** se mueve así según la historia, **cuándo** y **con qué fuerza** (pequeña, media o grande).
3. **La cámara**: quieta (`hold`), acercarse, alejarse, paneo, inclinación o temblor, con su razón. Se acerca cuando alguien entiende algo, se aleja en una pérdida, tiembla en el caos; en las demás, queda quieta.
4. **En qué se distingue** del movimiento de la escena anterior.

Lo que cuenta la narración **se mueve con fuerza grande**: quien golpea, quien se lanza, quien cae, quien huye. Una muerte necesita al que la causa (acción grande) y al que la sufre (reacción grande: se desploma). Un gesto pequeño (respirar, parpadear, ladear la cabeza) acompaña pero no sustituye la acción.

### Cuánto es «pequeño, medio y grande» (el servidor lo mide en tu pista)
| amplitud | desplazamiento | giro | escala |
|---|---|---|---|
| pequeña | 0,4 % del ancho | 2° | 0,02 |
| media | 3 % del ancho | 10° | 0,08 |
| grande | 8 % del ancho | 30° | 0,2 |
(con un lienzo de 1920 de ancho: media = 58 unidades en `x`, grande = 154). Basta con que **una** de las tres medidas llegue.

### Vocabulario de movimientos con la fuerza que necesitan
- **Correr o huir:** `x` de 600 a 1200 unidades en poco tiempo, `ease: out`, un rebote vertical pequeño; el cuerpo inclinado `r` 8°.
- **Golpear o lanzarse:** el atacante avanza `x` 150 a 300 con `ease: back` y vuelve; la víctima retrocede `x` -120, `r` -15 y se dobla.
- **Caer o morir:** el grupo gira `r` 70 a 90 con pivote en los pies y baja `y` 80 a 200; después queda inmóvil.
- **Estrangular o forcejear:** los dos cuerpos se agitan con `repeat` 4 a 8 y `yoyo`, `x` ±20, `r` ±4; el atacante sobre la víctima.
- **Abrazar o besar:** los dos avanzan uno hacia el otro `x` 80 a 200 y se detienen pegados.
- **Susto o impacto:** escala `s` 1 a 1,12 con `ease: spring`, o sacudida corta.
- **Temblar o llorar:** `r` ±1,5 con `repeat` 8 y `yoyo` (pequeño).
- **Cámara que se acerca:** el grupo `camera` crece `s` 1 a 1,08 en toda la escena; **se aleja:** de 1,08 a 1; **paneo:** `x` 40 a 120; **temblor:** `repeat` 6 o más con `r` ±0,6.

### Cómo se entrega el plan en el dibujo
- Cada pieza del plan es un `<g id="…">` del SVG y tiene **su** pista en `motion.tracks` con `target` igual a ese id (o que empieza por «id-»). Planeaste que se mueve → hay pista con la amplitud planeada; si no, `motion_rejected`.
- La cámara se hace envolviendo el mundo en `<g id="camera">…</g>` y animando ese grupo.
- No hagas pistas de más (como mucho dos de ambiente) ni copies las de otra escena: el servidor rechaza una pista idéntica repetida en muchas escenas (`motion_boilerplate`).

## 0. Piezas reutilizables (lo que se repite)
Lo que se repite entre escenas (personajes con sus expresiones, fondos, objetos) se define UNA vez con `define_art_assets` y cada escena lo usa con `<use href="#id" x=… y=…/>`. Lo que se repite ya no lo reescribes; el fondo, la luz, los objetos y los gestos propios de cada escena sí van completos. Dentro de cada escena sigue valiendo todo lo de abajo (grupos con `id`, `motion.tracks`): el `id` del grupo que envuelve al `<use>` es el que mueves.

```
define_art_assets:  <svg><defs><g id="ana-neutral">…</g><g id="ana-sorpresa">…</g><g id="plaza">…</g></defs></svg>
submit_scene_art:   <svg viewBox="0 0 1600 900">
                      <use href="#plaza"/>
                      <g id="ana"><use href="#ana-neutral" x="400" y="520"/></g>
                      <g id="diablo"><use href="#diablo-ri" x="1100" y="500"/></g>
                    </svg>
```
Las piezas que usa la escena se copian solas dentro de ella al entregarla. La escena ya expandida debe tener fondo en capas y al menos 30 elementos.

## 1. Dibuja en piezas, cada una con `id`
```
<svg viewBox="0 0 1600 900">
  <rect .../>                      <!-- fondo fijo -->
  <g id="nubes">…</g>              <!-- se mueve solo -->
  <g id="diablo1">…</g>            <!-- entra -->
  <g id="mendigo"><g id="brazo">…</g></g>
  <g id="pan">…</g>                <!-- pasa de una mano a otra -->
</svg>
```
- viewBox con la proporción del proyecto: 16:9 → `0 0 1600 900`, 9:16 → `0 0 900 1600`, 1:1 → `0 0 1000 1000`, 4:5 → `0 0 1000 1250`.
- Separa en grupos con `id` lo que se mueve distinto: cuerpo, brazo terminado en una sola bolita sin dedos, objeto, humo, nube, línea de carretera, carta.
- Mínimo 30 elementos por escena, fondo en 3 capas, sujeto grande (≥40 % del alto), franja superior libre (título) y 20 % inferior libre (subtítulos).

## 2. Pistas (`motion.tracks`)
Cada pista mueve un `id` con fotogramas clave. `t` va de 0 (empieza la escena) a 1 (termina); `x`/`y` son desplazamientos desde donde dibujaste la pieza, en unidades del viewBox; `r` grados; `s` escala; `o` opacidad; `d` cuánto del trazo está dibujado.

Campos de la pista: `target`, `keys`, `ease` (`linear`, `out`, `in_out`, `back` rebota, `spring` oscila), `repeat` (1–30), `yoyo`, `pivot` (`[0.5,0.5]` centro; un brazo gira desde el hombro, p. ej. `[0.1,0.1]`).

Pon `"entrance": "none"` para que nada aparezca por fundido: solo se mueve lo que dicen las pistas.

## 3. Recetas
**Entra por el lado (con rebote):**
`{"target":"diablo1","ease":"back","keys":[{"t":0,"x":-900},{"t":0.35,"x":0}]}`

**Pasa un objeto de una mano a otra** (el pan viaja del que da al que recibe, y el brazo acompaña):
`{"target":"pan","ease":"in_out","keys":[{"t":0.3},{"t":0.55,"x":320,"y":-40}]}`
`{"target":"brazo","pivot":[0.1,0.1],"ease":"out","keys":[{"t":0.2,"r":0},{"t":0.4,"r":-35},{"t":0.6,"r":0}]}`

**Reparte cartas:** una pista por carta, con `t` escalonado (0.2, 0.28, 0.36…), `x`/`y` hacia cada jugador y `r` distinto.

**Camina:** el grupo avanza en `x` (`linear`) y otra pista de `y` pequeña con `repeat` y `yoyo` simula el paso.

**Respira / parpadea / llama de vela:** `s` o `o` con cambios mínimos, `repeat` alto, `yoyo`.

**Fondo vivo:** nubes que cruzan (`x` grande, `linear`, `repeat`), humo que sube (`y` negativo y `o` bajando), estrellas que titilan (`o`), olas (`x` pequeño con `yoyo`), líneas de carretera que pasan (pista `linear` con `repeat`, dibujando el patrón al doble de ancho).

**Línea o subrayado que se dibuja solo:** `{"target":"raya","keys":[{"t":0,"d":0},{"t":0.8,"d":1}]}`

**Barra que se llena:** `s` en x de 0 a 1 con `pivot":[0,0.5]`.

**Golpe o sorpresa:** `s` 1 → 1.25 → 1 con `back`, y un pequeño temblor de `r` o `x`.

## 3b. Composición limpia
- Deja aire: no encimes personajes. Cada figura importante tiene su espacio y su tamaño según el plano; los que están detrás, más chicos y más arriba.
- Máximo 4 personajes principales por escena; una multitud va en `wide` o `top_down` con figuras simples.
- Nada de manos, brazos o cabezas que flotan: todo lo que se ve pertenece a un cuerpo.
- Un solo foco por escena; el resto acompaña.
- El orden de capas importa: fondo, luz de fondo, personajes lejanos, personajes cercanos, objetos de primer plano. Los efectos de luz nunca encima de los rostros.

## 4. Reglas
- Al menos **2 o 3 cosas se mueven** en cada escena, y el movimiento cuenta lo que dice la narración en ese momento.
- Varía las entradas: por los lados, desde arriba, con rebote, escalando. No siempre el mismo fundido.
- Que el movimiento ocurra cuando la voz lo dice: reparte los `t` según dónde cae cada acción en la frase.
- Un máximo de 40 pistas por escena y de 16 fotogramas por pista; si algo se mueve igual que otra pieza, agrúpalo dentro de un mismo `<g id>`.
- No muevas una pieza más de 3 veces el ancho del viewBox.
- La cámara (acercamiento, paneo) ya se mueve sola.

## 5. Revisa
Revisa con `get_contact_sheet` (una imagen con todas las escenas) cuando termines, no escena por escena; muestra la composición sin movimiento (el movimiento lo ves en el video ensamblado). Para una escena puntual, `get_scene_preview` con `max_px` bajo. Si falla `submit_scene_art`, lee `errors` (dice qué `id` no existe o qué número se pasó del rango) y reenvía.
