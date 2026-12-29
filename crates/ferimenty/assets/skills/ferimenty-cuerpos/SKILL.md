---
name: ferimenty-cuerpos
description: Úsala con Ferimenty al definir personajes para submit_scene_art. Da una figura de cuerpo completo articulada (cabeza, torso, brazos y piernas como piezas con id) para que los personajes caminen, corran, señalen o caigan, y no sean solo busto con la cabeza moviéndose.
---
<!-- ferimenty-skill v1 -->
# Personajes de cuerpo completo

Un busto con la cabeza moviéndose no cuenta acción. Para que un personaje corra, señale, entregue algo o caiga, necesita cuerpo, y el cuerpo en piezas separadas para poder moverlas. Defínelo UNA vez con `define_art_assets` y úsalo en todas las escenas.

## Figura base (origen en los pies; y negativo hacia arriba; ~230 de alto)
```
<svg><defs>
<g id="ana-pierna-izq"><path d="M-24 -96 L-26 -10 L-4 -10 L-4 -96Z" fill="PANTALON" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><path d="M-30 -10 L-2 -10 L0 0 L-32 0Z" fill="CALZADO"/></g>
<g id="ana-pierna-der"><path d="M24 -96 L26 -10 L4 -10 L4 -96Z" fill="PANTALON" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><path d="M30 -10 L2 -10 L0 0 L32 0Z" fill="CALZADO"/></g>
<g id="ana-torso"><path d="M-40 -166 Q-42 -176 -28 -178 L-8 -181 L8 -181 L28 -178 Q42 -176 40 -166 L30 -92 Q0 -86 -30 -92Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/></g>
<g id="ana-cuello"><path d="M-9 -208 L-9 -172 Q0 -166 9 -172 L9 -208Z" fill="PIEL" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/></g>
<g id="ana-brazo-izq"><path d="M-40 -168 Q-50 -166 -51 -150 L-54 -104 L-42 -102 L-38 -150 Q-37 -163 -40 -168Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><circle cx="-48" cy="-96" r="9" fill="PIEL" stroke="CONTORNO" stroke-width="3"/></g>
<g id="ana-brazo-der"><path d="M40 -168 Q50 -166 51 -150 L54 -104 L42 -102 L38 -150 Q37 -163 40 -168Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><circle cx="48" cy="-96" r="9" fill="PIEL" stroke="CONTORNO" stroke-width="3"/></g>
<g id="ana-cabeza" transform="translate(0 -222) scale(0.5)"> …cara de la skill ferimenty-rostros… </g>
<!-- otras expresiones: ana-cabeza-sorpresa, ana-cabeza-triste… (mismo rostro, cambian cejas y boca) -->
</defs></svg>
```
**El cuello une la cabeza al cuerpo.** La cara de `ferimenty-rostros` es solo la cara: sin cuello, la cabeza queda flotando sobre los hombros (el fallo más visible). Reglas: la barbilla queda en `y_cabeza + radio_y × escala` (aquí -222 + 56 × 0,5 = **-194**); el cuello sube hasta **10 a 14 unidades por encima de la barbilla** (-208) para quedar tapado por la cabeza y baja hasta debajo del cuello de la ropa (-172); se dibuja ANTES del torso y de la cabeza, y su ancho es de un tercio del ancho de la cara. El servidor rechaza (`art_assets_floating_head`) una biblioteca con cabeza, brazos y piernas pero sin pieza `cuello` o `neck`. Con pelo largo, el cabello va detrás del cuello y los hombros, no tapando el hueco.

Cambia colores, ropa (vestido, abrigo, bata, armadura), pelo y proporciones por personaje; mantén la estructura de 7 piezas (cuello incluido). Añade accesorios como piezas propias si se mueven (sombrero, bolso, arma).

## Anatomía: cómo evitar el aspecto de maniquí con los hombros hacia adentro
- **Hombros anchos y horizontales.** El ancho de los hombros es de 1,6 a 1,9 veces el de la cabeza (en la figura base, ±40 con la cabeza de ±26). Un torso que se estrecha hacia el cuello, o cuyos hombros miran hacia dentro, se ve encogido y raro.
- **El brazo nace del borde EXTERIOR del hombro**, no de dentro del torso, y cae paralelo al cuerpo con 5 a 10° de apertura hacia fuera. Nunca en diagonal hacia el centro, formando una V.
- **Proporciones:** el hombro queda a una cabeza y media bajo la barbilla; las manos llegan a la cadera o al muslo; el torso es más ancho arriba que en la cintura (pecho y hombros) y las caderas se insinúan; el cuello es corto y ancho, no un palito.
- **Pose, no maniquí.** Ningún personaje de pie con los dos brazos colgando simétricos y mirando de frente: apoya el peso en una pierna, gira un poco el torso (`scale` en x menor que 1 en el torso), alza un hombro, usa un brazo en acción o en la cintura y ladea la cabeza. Con dos personajes frente a frente, que cada uno tenga una pose distinta.
- **Revisa** la hoja de contacto mirando los hombros, las manos y la pose: si todos tienen los brazos pegados y simétricos, rehaz esas piezas antes de seguir.

## Ponerlo en una escena
```
<g id="ana" transform="translate(420 800) scale(1.6)">
  <g id="ana-pi"><use href="#ana-pierna-izq"/></g>
  <g id="ana-pd"><use href="#ana-pierna-der"/></g>
  <use href="#ana-cuello"/>
  <use href="#ana-torso"/>
  <g id="ana-bi"><use href="#ana-brazo-izq"/></g>
  <g id="ana-bd"><use href="#ana-brazo-der"/></g>
  <use href="#ana-cabeza"/>
</g>
```
`scale` y `translate` del grupo la ubican y la achican o agrandan según el plano (en un plano general, `scale` pequeño; en un plano de cuerpo completo, grande). Para mirar al otro lado: `transform="translate(x y) scale(-1.6 1.6)"`.

## Movimiento con `motion.tracks` (pivotes: fracción de la pieza)
Una rotación positiva `r` gira en sentido horario: en la pierna o el brazo izquierdo abre hacia la izquierda; en los derechos, usa negativo para abrir hacia la derecha.
- **Pivotes:** brazo izquierdo `[0.65, 0]`, brazo derecho `[0.35, 0]` (giran desde el hombro; ajústalo si cambias la forma del brazo: el pivote es el hombro, nunca el centro); piernas `[0.5, 0]` (desde la cadera); cabeza `[0.5, 1]`.
- **Caminar:** `ana-pi` `r` de 18 a -18 y `ana-pd` al revés, `ease: "in_out"`, `repeat: 8`, `yoyo: true`; `ana-bi` y `ana-bd` al contrario que las piernas con la mitad de amplitud; el grupo `ana` avanza en `x` con `ease: "linear"`.
- **Correr:** igual pero con amplitud 40°, el grupo inclinado `r: 8` y mucho más `x`; `repeat` mayor.
- **Señalar:** `ana-bd` `r` de 0 a -80 con `ease: "back"`; la cabeza gira un poco.
- **Saludar:** `ana-bd` `r` -150 y un vaivén pequeño de `r` ±15 con `repeat` 6 y `yoyo`.
- **Entregar / recibir un objeto:** el brazo avanza (`r`), el objeto viaja de una mano a la otra con su propia pista (`x`, `y`).
- **Caer o desmayarse:** el grupo `ana` gira `r` de 0 a 90 con pivote en los pies y baja un poco en `y`.
- **Respirar/esperar:** torso `s` 1 → 1.02 → 1, `repeat` alto.

## Poses de contacto (golpear, estrangular, matar, abrazar, caer)
Dos personajes que interactúan **se tocan** y **no son dos maniquíes de frente con un brazo estirado**:
- **Ataque:** el atacante se inclina hacia delante con el peso en la pierna adelantada, el brazo que ataca llega al cuello, el pecho o la cara del otro, el otro brazo se equilibra; la víctima se echa hacia atrás con la cabeza ladeada y las manos intentando apartar.
- **Estrangular o arrancar:** las dos manos (o la mano de barro) sobre el cuello o la cara, los cuerpos casi pegados, el torso de la víctima arqueado.
- **Caída o muerte:** el cuerpo cambia de eje (rota hasta 80 a 90° con pivote en los pies o la cadera), cabeza y brazos colgando, y después yace en el suelo con las piernas dobladas; no se queda de pie.
- **Abrazo y beso:** brazos que rodean, cabezas ladeadas, torsos pegados; un solo perfil compuesto, no dos figuras de frente una al lado de la otra.
- Para que dos figuras se toquen, dibuja el brazo con la mano ya sobre el otro cuerpo (varios ángulos del brazo como piezas: `ana-brazo-ataca`, `ana-brazo-sujeta`), y superpón la mano por encima del torso del otro con el orden de las capas.

## Manos
En cada estilo termina el brazo con una sola bolita centrada en la muñeca. Usa un único `circle`, sin dedos, pulgar ni líneas de palma. En `rig.arms` ese círculo va solo dentro del grupo `hand` que sigue al antebrazo.

La mano va **dentro de la pieza del brazo** (el brazo ya trae la suya). Nunca definas una pieza «mano» suelta: flota sobre la escena y se ve mal; el servidor la rechaza. Si un personaje agarra algo, usa el brazo completo con el objeto en la mano. Para un primer plano de una mano, dibuja el brazo entrando desde el borde del cuadro.

## Reglas
- Todo personaje con cabeza lleva también cuello, torso, brazos y piernas como piezas; sin ellos el servidor no te deja dibujar escenas con la biblioteca.
- Cuerpo entero en planos `wide`, `full_body` y en cualquier acción; busto o medio cuerpo solo para reacciones y diálogo cercano.
- Cada personaje conserva ropa, colores y proporciones en todas las escenas (ya lo garantiza usar las mismas piezas).
- Varía la pose entre escenas: no repitas la misma postura de pie de frente.
