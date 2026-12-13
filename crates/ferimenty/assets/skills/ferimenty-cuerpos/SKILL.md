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
<g id="ana-pierna-izq"><path d="M-22 -96 L-26 -10 L-4 -10 L-5 -96Z" fill="PANTALON" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><path d="M-30 -10 L-2 -10 L0 0 L-32 0Z" fill="CALZADO"/></g>
<g id="ana-pierna-der"><path d="M22 -96 L26 -10 L4 -10 L5 -96Z" fill="PANTALON" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><path d="M30 -10 L2 -10 L0 0 L32 0Z" fill="CALZADO"/></g>
<g id="ana-torso"><path d="M-32 -172 Q-38 -100 -28 -88 L28 -88 Q38 -100 32 -172 Q0 -182 -32 -172Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><rect x="-6" y="-186" width="12" height="16" fill="PIEL" stroke="CONTORNO" stroke-width="3"/></g>
<g id="ana-brazo-izq"><path d="M-30 -168 L-56 -112 L-46 -106 L-20 -160Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><circle cx="-52" cy="-106" r="9" fill="PIEL" stroke="CONTORNO" stroke-width="3"/></g>
<g id="ana-brazo-der"><path d="M30 -168 L56 -112 L46 -106 L20 -160Z" fill="ROPA" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/><circle cx="52" cy="-106" r="9" fill="PIEL" stroke="CONTORNO" stroke-width="3"/></g>
<g id="ana-cabeza" transform="translate(0 -222) scale(0.5)"> …cara de la skill ferimenty-rostros… </g>
<!-- otras expresiones: ana-cabeza-sorpresa, ana-cabeza-triste… (mismo rostro, cambian cejas y boca) -->
</defs></svg>
```
Cambia colores, ropa (vestido, abrigo, bata, armadura), pelo y proporciones por personaje; mantén la estructura de 6 piezas. Añade accesorios como piezas propias si se mueven (sombrero, bolso, arma).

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
- **Pivotes:** brazo izquierdo `[0.78, 0]`, brazo derecho `[0.22, 0]` (giran desde el hombro); piernas `[0.5, 0]` (desde la cadera); cabeza `[0.5, 1]`.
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
