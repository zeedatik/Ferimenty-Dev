# Publicación del video terminado: título, hashtags y portada

Cuando un video está ensamblado, la IA de pago propone cómo publicarlo y Ferimenty valida, compone y guarda.
Debajo de «Versiones», en Resultado, aparece el panel **Publicación** con título, hashtags y portada listos para copiar.

## Qué se propone
- **Título** atractivo y fiel al video. Máximo: el menor límite de las redes con título (YouTube/Shorts: 100 caracteres).
- **Hashtags**: `hashtag_budget()` en total, que son **3 del tema + 1 de gancho viral** (el último). El total es
  `min(4, tope común de las redes)`; el tope común es el de la red más estricta.
- **Descripción** (opcional): hasta 1800 caracteres, sin hashtags. Va entre el título y los hashtags en el texto para pegar.
- **Portada**, con la **misma proporción del video**, de una de estas dos formas:
  - **Imagen terminada** (`cover_path`, PNG o JPG de este equipo, también hecha con otra IA). Se guarda sin nada encima.
    Con `cover_has_title: false` la imagen no trae título y Ferimenty lo compone.
  - **Ilustración** (`cover_svg`) **sin texto**: Ferimenty pone el título encima para que siempre quepa y se lea.
- Cada versión por idioma es un proyecto y lleva su propia portada, título, descripción y hashtags.

## Límites de las redes
Viven en `crates/ferimenty-domain/src/logic/publication.rs` (`NETWORKS`), cada uno con fecha de revisión y fuente. Cambian
seguido y las fuentes a veces se contradicen (Instagram: 5 según medios desde dic. 2025, 3 según otros, 30 según su
ayuda; TikTok: aviso de «máximo 5»; YouTube: 15 según guías de terceros). Para ajustar una cifra, edita la tabla y
recompila. Ninguna fuente es la ayuda oficial de TikTok ni de Meta: confirma ahí antes de depender de una cifra.

## API
- `GET /api/proyectos/{id}/publicacion` → límites, tamaño de la portada y lo guardado.
- `PUT /api/proyectos/{id}/publicacion` `{title, hashtags[], hook, cover_svg?}` → valida (hashtags con letras, sin
  espacios, sin repetidos; cantidad exacta; ilustración con `sanitize_art`) y guarda. Responde `422` con la causa.
- `PUT` admite además `description`. `cover_path` solo existe en MCP: por HTTP se ignora, para que una página no pueda
  pedir archivos del disco.
- `portada.guardada` describe el archivo real (`ancho`, `alto`, `bytes`, `sha256`, `url`); `completa` y `falta` dicen si la
  publicación está lista. Se calculan leyendo el proyecto, no de lo que dijo quien la entregó.
- La portada se sirve en `/media/proyectos/{id}/publicacion/portada.png`.
- MCP: `get_publication_tasks` y `submit_publication` (mismas reglas). El servidor las recomienda tras `assemble_video`.

## Dónde queda
- En el proyecto: `publicacion/kit.json` y `publicacion/portada.png`.
- Con `[delivery]` activo, copia en `Documentos/Ferimenty/<Proyecto>/`: «Proyecto publicación.txt» (título y hashtags
  listos para pegar) y «Proyecto portada.png».

## Lo que no promete
- El gancho viral lo elige la IA con lo que sepa o encuentre en la web; ninguna red ofrece una API para ver los
  hashtags de los videos virales. Es una sugerencia, y la pantalla no promete alcance.
- Con solo IA local no hay ilustración de portada: el texto lo puede proponer cualquier cliente MCP, pero la portada
  requiere que alguien envíe la imagen o el SVG.
