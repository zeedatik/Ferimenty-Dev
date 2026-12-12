---
name: ferimenty-rostros
description: Úsala con Ferimenty cada vez que dibujes personas o personajes con cara en submit_scene_art. Evita rostros deformes o raros: construcción simétrica y simple, expresiones por cejas y boca, y reglas para que la luz, la lluvia, las sombras y las texturas no crucen la cara.
---
<!-- ferimenty-skill v1 -->
# Rostros que se ven bien

La cara es lo primero que mira la persona. Un ojo más grande que el otro, una sombra de borde duro que cruza la mejilla o una raya encima de la frente se ven como una deformación, sobre todo cuando la imagen es pequeña. Lo que más falla no son las formas de la cara: son los **efectos que se le dibujan encima**.

## Qué suele salir mal (y cómo evitarlo)
1. **Luz, lluvia, grano, líneas de textura o humo dibujados ENCIMA de la cara.** Pon esos efectos **detrás** de los personajes (capa de fondo) o recórtalos con `clipPath` para que no entren en el rostro. Nunca una raya o un haz de luz con borde duro cruzando una mejilla o los ojos.
2. **Sombras de polígonos con borde duro sobre la piel.** Si necesitas volumen, usa UNA sombra suave y consistente (el mismo tono más oscuro con `opacity` baja) en el mismo lado para todos, o ninguna. Sin parches de varios tonos.
3. **Ojos desiguales o mal puestos.** Los dos ojos del mismo tamaño, simétricos, en la misma línea. Si la cabeza gira, cambia la forma, no el tamaño.
4. **Demasiado detalle en una cara pequeña.** Menos es más: ojos, cejas, un trazo de nariz y la boca. Sin arrugas, poros, pestañas sueltas ni cicatrices a menos que el guion las pida.
5. **Cara de tres cuartos improvisada.** Si no la dominas, dibuja de frente o de perfil simple. Un rostro de frente bien hecho se ve mejor que uno de lado deforme.
6. **Máscaras, medias caras y superposiciones.** Si una escena necesita algo sobre la cara (una máscara, una mano, una sombra de otro personaje), dibújalo completo y limpio, o cámbialo por un encuadre donde no tape el rostro.
7. **Cambiar de cara entre escenas.** Cada personaje tiene su construcción fija (forma, pelo, color de ojos, rasgo distintivo) y se repite igual.

## Define cada cara una vez
Dibuja cada personaje con sus expresiones UNA sola vez como piezas (`ana-neutral`, `ana-sorpresa`, `ana-triste`…) con `define_art_assets`, y úsalas en todas las escenas con `<use>`. Así la cara es idéntica en todo el video, no se deforma de escena en escena y no la reescribes 30 veces.

## Receta base (simétrica y limpia)
Coordenadas con el centro de la cara en (0,0), ancho de cabeza ~92 unidades. Envuélvela en un `<g id="..." transform="translate(x y) scale(s)">` para ubicarla y animarla. Cambia solo los colores y el pelo para cada personaje.

```
<g id="ana-cara" transform="translate(800 320) scale(2)">
  <!-- orejas y cabeza -->
  <ellipse cx="-48" cy="6" rx="7" ry="11" fill="PIEL" stroke="CONTORNO" stroke-width="3"/>
  <ellipse cx="48" cy="6" rx="7" ry="11" fill="PIEL" stroke="CONTORNO" stroke-width="3"/>
  <ellipse cx="0" cy="0" rx="46" ry="56" fill="PIEL" stroke="CONTORNO" stroke-width="3"/>
  <!-- pelo (cubre la parte alta de la cabeza) -->
  <path d="M-49 -6 C-56 -84 56 -84 49 -6 C40 -36 -40 -36 -49 -6Z" fill="PELO" stroke="CONTORNO" stroke-width="3" stroke-linejoin="round"/>
  <!-- ojos: misma línea, misma separación y tamaño -->
  <ellipse cx="-18" cy="-2" rx="7.5" ry="5.5" fill="#fff" stroke="CONTORNO" stroke-width="2"/>
  <ellipse cx="18" cy="-2" rx="7.5" ry="5.5" fill="#fff" stroke="CONTORNO" stroke-width="2"/>
  <circle cx="-18" cy="-2" r="3.4" fill="COLOR_OJOS"/>
  <circle cx="18" cy="-2" r="3.4" fill="COLOR_OJOS"/>
  <!-- nariz: un trazo corto -->
  <path d="M0 6 Q-5 16 1 18" fill="none" stroke="CONTORNO" stroke-width="2.4" stroke-linecap="round"/>
  <!-- cejas y boca: aquí vive la expresión -->
  <path d="M-27 -16 Q-18 -21 -9 -16 M9 -16 Q18 -21 27 -16" fill="none" stroke="CONTORNO" stroke-width="3" stroke-linecap="round"/>
  <path d="M-12 32 Q0 38 12 32" fill="none" stroke="CONTORNO" stroke-width="3" stroke-linecap="round"/>
</g>
```
Pon las cejas encima del pelo si el flequillo las toca; si hace falta, sube el borde del pelo.

**Expresiones (solo cambian cejas y boca):**
- **Neutral/contento:** cejas curvas suaves; boca `M-12 32 Q0 38 12 32` (sonrisa leve).
- **Sorpresa:** cejas altas `M-27 -22 Q-18 -28 -9 -22 …`; boca elipse `ellipse cx=0 cy=34 rx=7 ry=9` rellena de color oscuro.
- **Triste/preocupado:** cejas inclinadas hacia arriba por dentro `M-27 -12 L-9 -19 M9 -19 L27 -12`; boca invertida `M-13 36 Q0 28 13 36`.
- **Risa/grito:** boca abierta `M-14 30 Q0 44 14 30 Z` rellena de color oscuro.
- **Enojo:** cejas inclinadas hacia abajo por dentro `M-27 -19 L-9 -12 M9 -12 L27 -19`; boca recta o apretada.
Rasgos distintivos (barba, lentes, cicatriz, calvicie) se añaden como formas limpias sobre esta base, sin tapar ojos ni boca.

## Variedad sin deformar
Cambia entre personajes: forma del pelo, color de piel y de ojos, ancho de la cara (`rx`), accesorios, ropa. Mantén la misma construcción de los rasgos (misma separación de ojos, misma línea).

## Personas y personajes reales
Aplica la skill `ferimenty-hechos-reales`: busca los rasgos reales (color de pelo y ojos, barba, lentes, edad) y refléjalos con esos elementos distintivos sobre la receta base, de forma estilizada. No busques parecido fotográfico; busca que se reconozca por sus rasgos clave.

## Revisa antes de enviar
Mira **las caras de cerca** una sola vez: define las piezas, compón una escena y revísala con `get_scene_preview` (`max_px` 1000); si las caras están bien, el resto del video las reutiliza. Al final `get_contact_sheet`. Qué comprobar: ¿ojos iguales y a la misma altura?, ¿alguna raya, sombra o textura cruza un rostro?, ¿se ve igual que en la escena anterior? Si algo se ve raro, simplifica y reenvía.
