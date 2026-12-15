---
name: ferimenty-cine
description: Úsala con Ferimenty cuando el proyecto tiene visual_tier=cinematic. Es el nivel para modelos de frontera que quieren un acabado cinematográfico: luz, profundidad de campo, brillo, grano, lluvia, reflejos y cámara en parallax, todo con SVG. Explica qué se abre, cuánto cuesta y cómo evitar los errores que arruinan el resultado.
---
<!-- ferimenty-skill v1 -->
# Nivel cinematográfico

Solo si el proyecto se creó con `visual_tier: cinematic` (la persona lo eligió sabiendo que tarda más y gasta más de su plan). El nivel estándar sigue igual. Aquí **el techo lo pone tu criterio, no la herramienta**: hay mucho más espacio y se abren filtros, patrones y mezcla de capas. La calidad sale de **luz, profundidad y movimiento**, no de más detalle sin intención. Todo lo demás de Ferimenty se mantiene: ficha verificada, plan de escenas, muestra aprobada por la persona, caras limpias.

## Qué se abre (y qué no)
- **Tamaños:** escena hasta 400 KB y 3000 elementos; biblioteca hasta 640 KB; hasta 120 pistas de movimiento de hasta 32 fotogramas.
- **Filtros** (`<filter>` con `feGaussianBlur`, `feTurbulence`, `feColorMatrix`, `feComposite`, `feMerge`, `feBlend`, `feOffset`, `feFlood`, `feMorphology`, `feDisplacementMap`, `feComponentTransfer`, `feDiffuseLighting`, `feSpecularLighting` con luces): se usan con `filter="url(#id)"`. **Máximo 24 filtros definidos y 80 usos por escena**, con rangos acotados (`stdDeviation` ≤ 120, `numOctaves` ≤ 6, `scale` ≤ 300).
- **Patrones** (`<pattern>`) para lluvia, rejillas, ventanas, tejas, ruido de puntos.
- **Mezcla de capas:** `style="mix-blend-mode: screen"` (también `multiply`, `overlay`, `soft-light`, `color-dodge`, `lighten`, `darken`…). Es la única propiedad de `style` permitida.
- **Sigue prohibido:** scripts, texto `<text>`, imágenes externas y `feImage`, `<animate>`, `<style>`, referencias fuera del documento. El movimiento va en `motion.tracks`.
- Para material propio se admiten hasta cuatro PNG estáticos con alfa de hasta 2048 × 2048 por escena expandida. Usa `<image width="640" height="480" href="data:image/png;base64,…"/>` dentro de una pieza con id. Consulta `get_illustration_tasks.art_budget` y prueba `submit_scene_art` con `dry_run: true` antes de renderizar. Los bytes normalizados cuentan en el presupuesto. Si se pide generación íntegramente interna, explica la procedencia de los recursos importados.
- Los filtros, degradados y patrones que dejes en la biblioteca (`define_art_assets`) se copian a cada escena que los use con `url(#id)`.

## La luz hace el 80 %
1. **Una dirección de luz por lugar** y úsala en todo: sombra, borde iluminado y brillo apuntan al mismo lado.
2. **Tres luces:** principal (clave), de relleno (más suave y fría o cálida opuesta) y de borde (rim light: una copia más clara del contorno del personaje, desplazada 2 a 4 unidades hacia la luz y recortada con `clipPath` al contorno, con `mix-blend-mode: screen`).
3. **Haces y volumen:** `radialGradient` o `linearGradient` de blanco cálido a transparente, en formas grandes con `mix-blend-mode: screen` y `opacity` 0,15 a 0,4; polvo y bruma como capas suaves.
4. **Brillo (bloom):** duplica la forma luminosa, aplícale `feGaussianBlur` (`stdDeviation` 8 a 30) y mézclala con `screen` debajo de la original. Un filtro para toda una capa de luces, no uno por foco.
5. **Gradación de color:** UN `feColorMatrix` sobre el grupo del fondo y otro sobre el de personajes para un look coherente (tonos fríos en sombras, cálidos en luz). Todos los planos de una misma escena comparten paleta.

## Profundidad
- **Cinco capas como mínimo:** lejano, medio, sujeto, primer plano, atmósfera. Cada una es un `<g>` de primer nivel (se anima como actor).
- **Perspectiva atmosférica:** lo lejano, más claro, menos saturado y con menos contraste; lo cercano, más oscuro y definido.
- **Profundidad de campo:** `feGaussianBlur` `stdDeviation` 3 a 8 sobre el primer plano y 2 a 5 sobre el fondo lejano cuando el sujeto es el foco. **Nunca sobre una cara que se ve.**
- **Escala y solapamiento:** objetos grandes y cortados por el borde delante; el sujeto nunca pegado al borde.

## Materiales y atmósfera
- **Grano de película:** UN solo rectángulo del lienzo con `feTurbulence type="fractalNoise" baseFrequency="0.7" numOctaves="2"` + `feColorMatrix type="saturate" values="0"`, `opacity` 0,05 a 0,12, encima de todo **excepto de las caras** (recórtalo con una máscara o ponlo por debajo de la capa de personajes).
- **Lluvia:** `<pattern>` de trazos finos inclinados y una pista que lo desplaza en `y` y `x` (movimiento continuo con `repeat`); dos capas a velocidades distintas dan profundidad; salpicaduras como elipses pequeñas que aparecen y desaparecen.
- **Reflejos en suelo mojado:** `<use>` de la escena de arriba con `scale(1 -1)`, `opacity` baja, máscara con degradado que se desvanece, y un `feDisplacementMap` suave (`scale` ≤ 30) sobre `feTurbulence` para el agua.
- **Calor, niebla, humo, agua:** ruido de baja frecuencia (`baseFrequency` 0.01 a 0.04) como máscara o desplazamiento.
- **Neón y pantallas:** forma plana + brillo (bloom) + reflejo tenue sobre las superficies cercanas.

## Cámara (con `motion.tracks`)
- **Parallax:** mueve cada capa a distinta velocidad (fondo lejano 2 %, medio 5 %, primer plano 9 % del ancho); es lo que da sensación de espacio.
- **Empuje lento:** el grupo del sujeto crece de `s` 1 a 1,06 en la escena; en un momento clave, empuje hacia la cara.
- **Movimiento de personajes** según `ferimenty-movimiento-2d` y `ferimenty-cuerpos` (hombros anchos, cuello, pose asimétrica).
- Un momento clave (`key_moment`) lleva más capas, más luz y su propia cámara; las escenas de transición, menos. **No todas las escenas tienen que ser el máximo.**

## Presupuesto y errores que arruinan el resultado
- **Filtros grandes son lo más caro de dibujar.** Aplícalos a **grupos** grandes y pocos; nunca a decenas de piezas pequeñas. Si una escena pasa de 12 usos de `filter`, junta capas.
- **No pongas grano, lluvia, haces ni desenfoque encima de una cara** (skill `ferimenty-rostros`). Las caras se ven nítidas.
- **Una luz que parece una mancha** (un círculo borroso encima de la ropa) no es iluminación: la luz tiene dirección, cae sobre algo y deja sombra.
- Mantén contraste y legibilidad: el sujeto se separa del fondo por luz y color, no por un contorno grueso.
- **Define una vez** en `define_art_assets`: los filtros (`bloom`, `gradacion-noche`, `grano`), el patrón de lluvia, los degradados de luz y los personajes. Cada escena los usa con `url(#id)` y `<use>` y pesa poco.
- Revisa con la muestra (3 escenas) y con `get_contact_sheet`: si todas parecen la misma luz o el mismo encuadre, cambia.
