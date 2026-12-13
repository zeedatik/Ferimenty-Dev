---
name: ferimenty-hechos-reales
description: Úsala con Ferimenty cuando el video trate de algo que existe en el mundo real: personas, personajes de una película o serie, marcas, productos, lugares, épocas o hechos. Primero se investiga cómo es de verdad (rasgos, ropa, escenario) y se arma una ficha visual; después se ilustra. Nunca se dibuja de memoria lo que se puede verificar.
---
<!-- ferimenty-skill v1 -->
# Cosas reales: primero investiga, después ilustra

**Presupuesto: 3 a 5 mensajes de la persona para todo el video.** Si ilustras sin investigar y la persona te corrige, el video se paga dos veces. Por eso la investigación va ANTES del guion, con búsqueda web real (tu memoria no cubre estrenos recientes), y el servidor no deja planear ni dibujar un tema real sin ella: `submit_story_memory` exige `research` con `real_subject`, al menos 2 fuentes https y una ficha (`subjects`: pelo, ojos, ropa y fuente) por cada personaje que se dibuja. El reparto de actores no cuenta: hay que buscar cómo se VE cada personaje. Jamás pidas imágenes a la persona; dibujas a partir de la descripción verificada. Nunca uses sombras, siluetas ni símbolos para quien actúa en la historia; si no pudiste verificar un rasgo, dilo y descríbelo, pero dibújalo con cuerpo, rostro y ropa.

Un video que se equivoca en lo que se ve (el pelo de un actor, el color de un uniforme, un monumento al revés) pierde credibilidad aunque el guion sea bueno. Dibujar de memoria es la causa. La regla: **si existe, búscalo antes de dibujarlo.**

## 1. Detecta lo real (justo después del tema, antes del guion visual y de dibujar)
Haz una lista de todo lo que el video muestra y existe de verdad:
- personas (actores, deportistas, científicos, personajes históricos);
- personajes de una película, serie, juego o libro, **tal como salen en esa obra**;
- marcas, productos, logotipos, uniformes, vehículos;
- lugares y edificios; épocas y su ropa, objetos y paisaje;
- hechos, fechas y cifras.

Si en la lista hay algo, dilo en una línea a la persona («voy a verificar cómo se ve X antes de dibujarlo») y sigue estos pasos.

## 2. Búscalo
- Usa tu búsqueda web (o las fuentes que tengas). Prefiere fuentes confiables: sitios oficiales, enciclopedias, fichas de la obra, prensa seria.
- Para cada cosa anota lo que se **ve**: color y tipo de pelo, ojos, edad aparente, complexión, ropa y accesorios característicos en ESA escena o época, escenario, paleta de la obra, y lo que NO debe aparecer.
- Contrasta con una segunda fuente cuando sea un rasgo físico o un dato que se nota.
- Si cambia según la escena (otra película, otra época, otro año), usa el momento correcto.

## 2a. Cuánto detallar (obras existentes)
La persona elige `work_detail`: **bajo** (lo esencial: la línea principal, 3 a 5 momentos clave), **medio** (la historia completa con sus causas, 6 a 10) o **alto** (a fondo: cadena de hechos, todos los personajes con nombre, 10 a 20 y varias ilustraciones en los momentos icónicos). Decide con eso qué entra: da más escenas y detalle a lo que cambia la historia y no te extiendas en lo demás. El servidor cuenta tus `key_moment` contra el nivel.

## 2b. Busca los momentos imprescindibles
Si el tema es una película, una persona, un hecho histórico o un producto, busca los 5 a 10 momentos que todo el mundo reconoce (la escena más famosa, el giro, la pelea, el baile, la aparición, el final). Anótalos con su fuente y verifica que el guion los incluya; si faltan, reescribe. Después, en el plan visual, márcalos con `key_moment` y dales más detalle y más peso: planos amplios, más personajes de cuerpo entero, luz y movimiento propios y, si hace falta, más de una escena. La persona espera ver esos momentos y que se vean bien.

## 3. Arma una ficha visual y úsala en todas las escenas
Una línea por cosa (y entrégala con `submit_story_memory`, para que la persona la vea y tú la tengas siempre a mano): `Matt (película X): rubio, ojos azules, ~30 años, traje espacial blanco con parche…`. Mantén esa ficha a la vista y aplícala igual en cada escena en la que aparezca, junto con el estilo elegido. Si la persona pidió revisar el guion visual, inclúyela arriba (skill `ferimenty-guion-visual`).

## 4. Si no puedes verificarlo
- No lo inventes con aire de seguridad. Dile a la persona qué no pudiste confirmar y propón una opción: dibujarlo de forma genérica o estilizada, o que ella te dé una imagen de referencia (puede subirla a este chat y tú la describes), o que corrija el dato.
- Si la persona te corrige un rasgo, aplícalo en TODAS las escenas, no solo en la siguiente, y reenvía las que ya estén hechas.

## 5. Cuidado con personas reales
- Ilustra de forma estilizada y respetuosa; no pongas a una persona real en situaciones falsas que la dañen ni le atribuyas hechos que no ocurrieron sin decirlo.
- Para personas privadas (que no son figuras públicas) no las dibujes con rasgos reconocibles sin su permiso.
- Los hechos, fechas y cifras del guion también se verifican; si algo es leyenda o versión popular, dilo en la narración.

## 6. Antes de cerrar
Revisa cada escena con `get_scene_preview` contra la ficha: ¿el pelo, la ropa y el escenario coinciden? Si no, corrige y reenvía con `submit_scene_art`.

## 7. Muestra antes del lote
En temas reales dibuja solo 3 escenas (primer plano, vestuario, movimiento), enséñalas con `get_contact_sheet` y espera a la persona; el servidor bloquea más dibujos y el ensamblado hasta `approve_visual_sample`. Quien actúa en el plan debe tener ficha.
