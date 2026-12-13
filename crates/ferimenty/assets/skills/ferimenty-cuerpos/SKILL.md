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
<g id="ana-torso"><path d="M-40 -166 Q-42 -176 -28 -178 L-8 -181 L8 -181 L28 -178 Q42 -176 40 -166 L30 -92 Q0 -86 -30 -92Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><rect x="-7" y="-188" width="14" height="14" fill="PIEL" stroke="CONTORNO" stroke-width="3"/></g>
<g id="ana-brazo-izq"><path d="M-40 -168 Q-50 -166 -51 -150 L-54 -104 L-42 -102 L-38 -150 Q-37 -163 -40 -168Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><circle cx="-48" cy="-96" r="9" fill="PIEL" stroke="CONTORNO" stroke-width="3"/></g>
<g id="ana-brazo-der"><path d="M40 -168 Q50 -166 51 -150 L54 -104 L42 -102 L38 -150 Q37 -163 40 -168Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><circle cx="48" cy="-96" r="9" fill="PIEL" stroke="CONTORNO" stroke-width="3"/></g>
<g id="ana-cabeza" transform="translate(0 -222) scale(0.5)"> …cara de la skill ferimenty-rostros… </g>
<!-- otras expresiones: ana-cabeza-sorpresa, ana-cabeza-triste… (mismo rostro, cambian cejas y boca) -->
</defs></svg>
```
Cambia colores, ropa (vestido, abrigo, bata, armadura), pelo y proporciones por personaje; mantén la estructura de 6 piezas. Añade accesorios como piezas propias si se mueven (sombrero, bolso, arma).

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

## Manos
La mano va **dentro de la pieza del brazo** (el brazo ya trae la suya). Nunca definas una pieza «mano» suelta: flota sobre la escena y se ve mal; el servidor la rechaza. Si un personaje agarra algo, usa el brazo completo con el objeto en la mano. Para un primer plano de una mano, dibuja el brazo entrando desde el borde del cuadro.

## Reglas
- Todo personaje con cabeza lleva también torso, brazos y piernas como piezas; sin ellos el servidor no te deja dibujar escenas con la biblioteca.
- Cuerpo entero en planos `wide`, `full_body` y en cualquier acción; busto o medio cuerpo solo para reacciones y diálogo cercano.
- Cada personaje conserva ropa, colores y proporciones en todas las escenas (ya lo garantiza usar las mismas piezas).
- Varía la pose entre escenas: no repitas la misma postura de pie de frente.
