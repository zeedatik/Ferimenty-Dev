# Ferimenty - Playbook de escenas PNG por código para un LLM pequeño

Base de conocimiento desacoplada del modelo. Objetivo: que un LLM local de 8B parámetros o menos genere, para cada momento clave de un guion, **una imagen estática** escrita como código (HTML/CSS/SVG) que se captura como PNG con Chromium headless; después ffmpeg ensambla los PNG con voz, subtítulos y un movimiento de cámara suave para producir el video final. Cuanto menos tenga que inventar el LLM, mejor sale el video.

> Cambio de alcance (decidido por el usuario): **no se renderizan videos animados con HyperFrames** y la base es vectorial. Desde diciembre de 2026 se admiten [fondos por difusión local](contratos/ESCENAS-FIDELIDAD.md#difusión-local-opcional). El pipeline sigue siendo el del código original analizado en el doc 01 (guion -> momentos clave -> imagen por momento -> voz -> alineación -> ensamblado con ffmpeg), pero la imagen de cada momento sale de código. Se conserva de HyperFrames lo que sirve para imagen estática: tokens de diseño, tipografía incluida, componentes y plantillas del registry (usados en su estado final), zonas seguras y el hábito de validar antes de entregar. Se descartan: timelines GSAP, `data-start/data-duration`, `hyperframes render`, aserciones de movimiento.

Fuentes: skills `hyperframes` (tokens, tipografía, vertical, zona segura), `hyperframes-registry` (bloques/componentes como fuente de HTML/CSS/SVG), `media-use` (voz, transcripción, música), y el análisis de cuatro videos de referencia (sección 1).

---

## 0. Resumen ejecutivo

1. El LLM chico NO escribe HTML libre. Escribe una **spec JSON de escena** validada por esquema; opcionalmente rellena huecos acotados con un fragmento SVG/CSS (sección 6.3). Un compilador determinista (plantillas + biblioteca de personajes/props + tokens) convierte la spec en un HTML **estático** (sin JS de animación).
2. Chromium headless abre el HTML a tamaño fijo y hace `screenshot` -> `sNN.png`. Esa es la unidad de entrega (también se pueden entregar los PNG sueltos).
3. Un validador de captura (DOM + píxeles) revisa desbordes, zona segura, contraste y legibilidad a 576x1024 y 16:9. Los errores vuelven al LLM en un bucle de autocorrección de máximo 2-3 intentos; si falla, se usa la plantilla semilla con los textos (degradación elegante).
4. **Voz y escenas son independientes**: la voz narra lo que se ve y los momentos clave fragmentan todo el guion, así que el orden entre ambas es irrelevante y pueden producirse **en paralelo** desde el guion aprobado. La voz (con su transcripción por palabra) fija el tiempo real; solo el **ensamblado final (E7)** une ambas, resolviendo la duración real de cada momento y los subtítulos a partir de `words.json`.
5. ffmpeg hace TODO el movimiento: Ken Burns (zoompan), cortes duros o crossfade, subtítulos (ASS) y mezcla de audio. El PNG no contiene animación; si se quiere que el título no se mueva con la cámara, se capturan **dos capas** (arte y texto) y ffmpeg las compone.
6. Estilo de referencia principal: **"simple y eficaz"** (video D, sección 1.1): fondo de color plano por capítulo, 1-2 personajes redondos expresivos, título condensado en mayúsculas arriba, subtítulo de 2-4 palabras con palabra activa en caja. Los estilos A/B/C son opcionales.
7. Formatos: vertical **1080x1920** (por defecto) y horizontal **1920x1080**; 30 fps en el video.

---

## 1. Qué muestran los videos de referencia

### 1.1 Video D (11.53.09 PM) - ESTILO DE REFERENCIA PRINCIPAL: "simple y eficaz"

Explainer de salud, "Cosas raras que tu cuerpo hace para salvarte" (alergias): personajes esféricos con cara (el cuerpo/"la persona" en turquesa, las defensas con casco blanco, un doctor, un virus verde) sobre fondos de color plano.

#### Datos medidos

| Dato | Valor |
|---|---|
| Duración | 83.3 s (1:23) |
| Resolución / FPS | 576x1024 (9:16) / 30 fps |
| Audio | 1 pista (narración en español; los subtítulos coinciden con una voz continua; no se transcribió el audio) |
| Bitrate de video | ~1.06 Mbps |
| Marca de plataforma | logo y `@usuario` de TikTok abajo a la derecha (~x 75-95 %, y 78-84 %) y una tarjeta final de TikTok (~4 s, 79.3 s en adelante). Es UI de la plataforma: no se replica, pero hay que **reservar esa zona** |

Método: 24 frames equidistantes (AVFoundation en Swift, hojas de contacto en `/private/tmp/claude-501/-Users-luisran-Documents-ferimenty/672c44b1-5b0e-49f5-8918-a4cc280c4f98/scratchpad/f/sheet0.jpg` y `sheet1.jpg`; los scripts `ex.swift`, `sheet.swift`, `cut.swift` están en el mismo directorio `scratchpad`, no en `_trabajo`) y detección de cambios de imagen cada 0.1 s por diferencia de luminancia. Las cifras de cadencia son aproximadas.

#### Estructura narrativa y de color (el color marca la fase)

| Tramo aprox. | Fondo | Fase | Contenido |
|---|---|---|---|
| 0-2.5 s | blanco | Gancho | Infografía 2x5 de bolitas con cara y etiqueta (FIEBRE, DESMAYO, VÓMITO...), título "COSAS RARAS QUE TU CUERPO HACE" + "PARA SALVARTE" en rojo |
| 3.4-14.7 s | verde azulado oscuro (teal) | Concepto/definición | Alergia, polen, "una defensa se equivocó de enemigo" |
| 14.7-~50 s | granate (maroon) | Mecanismo/alarma | Primera vez, memoria, alarma, histamina, síntomas |
| ~29-47 s | teal otra vez | Ejemplo | Primavera, estornudos, "si fuera un peligro de verdad" |
| ~47-62 s | gris carbón | Peligro/coste | Ronchas, garganta, choque alérgico |
| ~62-79 s | azul marino | Resolución/consejo y CTA | Al médico, "video completo en mi YouTube" |
| 79.3-83.3 s | negro | Tarjeta de plataforma | No es diseño |

Cambios de imagen detectados: ~22 en 83 s; **media ~3.7 s por imagen** (rango 2.5-4.5 s). Un mismo plano permanece mientras los subtítulos cambian varias veces. Casi todas las costuras son **corte duro**; no hay movimiento de cámara apreciable en los frames; el único "movimiento" es el cambio de palabra activa del subtítulo.

#### Composición de cada plano (zonas, % de alto)

```
  0-4 %    margen
  5-25 %   TÍTULO: 1-3 líneas, centrado, mayúsculas condensadas, blanco (acento rojo/amarillo en 1 palabra solo en el gancho)
 25-35 %   aire (respiro)
 35-72 %   ESCENA: 1-2 personajes grandes + 1-3 props pequeños, centrados, con sombra elíptica en el suelo
 70-76 %   SUBTÍTULO: 2-4 palabras, una línea, centrado
 77-85 %   zona de UI de la plataforma (libre)
 85-100 %  vacío del color de fondo
```

- Un solo sujeto dominante por plano (ocupa 35-60 % del ancho); el segundo personaje, más pequeño, a un lado; props de acento (flor, campana, lupa, signo de alerta, nube de humo) en 1-3 puntos periféricos.
- Mucho espacio vacío: ~45 % del lienzo es fondo plano. Eso es lo que lo hace legible a 576x1024.

#### Estilo visual

- Ilustración vectorial plana con contorno oscuro fino, sombreado de un solo tono, brillos blancos pequeños en los ojos, gotas de sudor/lágrimas como "marcas de emoción". Formas redondas simples; la emoción sale de los ojos, cejas y boca (pocos parámetros).
- Reparto fijo y reconocible: personaje principal (turquesa), "defensa" (blanca con casco), sabio (beige, gafas), doctor, enemigo (verde espinoso). Consistencia = identidad del video.
- Paleta limitada: 5 fondos (blanco, teal, granate, carbón, azul marino) + turquesa/blanco/beige de los personajes + acentos rojo, amarillo y naranja en props. Un color de fondo por fase del guion.
- Efectos "de cómic" estáticos: líneas de temblor, chispas, gotas, signos `?`/`!`, ondas de campana. Son SVG, no animación.

#### Texto

- **Título**: tipografía condensada bold en mayúsculas (tipo League Gothic/Bebas/Oswald), blanco, 1-3 líneas, <= ~7 palabras (a veces 9-10 con dos líneas), 4.5-6 % del alto por línea (~50 px en 1024). Dos pesos: algunos títulos en sans bold más ancha (primer tramo, "EN PRIMAVERA ESTORNUDAS SIN PARAR").
- **Subtítulo**: la misma condensada, mayúsculas, blanca con borde/sombra oscura, 2-4 palabras por grupo, ~3.5 % del alto de cap; **la palabra activa va dentro de una caja rosa/roja** (estilo karaoke). Cambia cada ~0.5-1 s. Se ve sobre la ilustración, justo encima de la UI.
- Contenido del texto: el título resume la idea del momento (no repite la narración palabra a palabra); el subtítulo sí sigue la voz.
- Un titular nunca compite con el subtítulo: van arriba y abajo de la escena, separados por el personaje.

#### Ritmo

- Imagen nueva cada ~3-4 s, subtítulo nuevo cada ~0.7 s: dos "relojes" de distinta velocidad mantienen la atención sin movimiento de cámara.
- Gancho en el primer segundo (infografía con promesa) y cierre con CTA.
- Los capítulos se alternan por color de fondo, lo que funciona como puntuación visual.

#### Por qué es eficaz

1. **Una idea por pantalla**: título corto + un personaje que "actúa" esa idea.
2. **Jerarquía de tres niveles claros**: título (qué), personaje (cómo), subtítulo (lo que se oye).
3. **Contraste alto y fondo plano**: texto blanco sobre color saturado oscuro, legible a tamaño pequeño y en pantalla de móvil.
4. **Personajes con emoción exagerada**: la cara cuenta la historia aunque no se lea.
5. **Consistencia**: mismo reparto, mismo grosor de línea, misma tipografía; el color cambia solo con la fase.
6. **Barato de producir**: no hay animación; cada plano es una imagen. Es justo lo que un pipeline imagen+voz puede reproducir.

#### Cómo se logra con una imagen estática por momento + ffmpeg

| Elemento del original | Cómo se hace en Ferimenty |
|---|---|
| Fondo de color por fase | Token `bg` por capítulo (`style.json`); el LLM solo elige la clave de fase |
| Título | Capa de texto HTML (fuente condensada incluida); 1-3 líneas con ajuste automático de tamaño |
| Personajes/props | SVG de la biblioteca (`<use>` de símbolos con pose y expresión paramétricas); el LLM elige reparto, pose, expresión, props |
| Sombra y marcas de emoción | SVG fijo anexado por la plantilla |
| Subtítulo con palabra activa en caja | **No va en el PNG**: ffmpeg lo quema con ASS (un evento por palabra activa, caja de color; palabras ya dichas/por decir en blanco) usando los tiempos de `words.json` |
| Corte duro entre planos | `concat` de clips de imagen con duración exacta del beat |
| "Vida" dentro del plano (el original casi no la tiene) | Ken Burns muy suave opcional (`zoompan` 1.00 -> 1.05) sobre la capa de arte; el título queda quieto si se usan dos capas |
| Cambio de capítulo | Crossfade corto (0.15-0.25 s) o dip, solo en las costuras de cambio de fondo; el resto, corte duro |
| Audio | voz + música baja con `amix`/`sidechaincompress` |

El estilo D se logra casi por completo con la capa estática; el movimiento de cámara es un extra de pulido, no un requisito.

### 1.2 Videos A, B y C (estilos opcionales)

Datos medidos previamente (576x1024, 30 fps, con voz, marca de TikTok incluida):

| Video | Duración | Formato visual |
|---|---|---|
| A (11.12.53 PM) | 161.9 s | Explainer "infografía/HUD" sobre fondo negro (startups: CEO/CTO/COO...) |
| B (11.13.28 PM) | 202.9 s | Historia de terror en ilustración vectorial plana (avión, asiento 14A, alienígena) |
| C (11.13.35 PM) | 87.4 s | Cómico POV en estilo cómic/AI, imagen 16:9 centrada con barras negras |

Hojas de contacto: `_trabajo/frames/sheet_a.jpg`, `sheet_b.jpg`, `sheet_c.jpg`. Cadencia aproximada: A capítulo cada ~5-7 s (~23 capítulos); B plano cada ~2-5 s; C plano cada ~1.5-3 s.

**A - HUD oscuro (`hud-dark`)**: marco con esquinas finas, titular condensado en mayúsculas en color acento (un color por concepto), metadatos en monoespaciada, píldoras con borde, negro azulado ~#07090c; rejillas que muestran porcentajes, líneas de tiempo, tarjetas con checklist; pie con fuente. Estático: se dibuja el **estado final** (rejilla ya llena, línea de tiempo completa); se pierde el relleno progresivo, se gana claridad. Subtítulo de 2-4 palabras abajo con palabra activa resaltada.

**B - Ilustración plana con chips (`flat-night`)**: un sujeto grande por plano (ventanilla, pase de abordar, pasillo en perspectiva), degradado/viñeta que cambia con la emoción, **chip de contexto** en píldora (`• 02:13 · EL ALA`; rojo para reglas/peligro, blanco para tiempo/lugar), subtítulo arriba con la palabra activa en caja azul. Estático: el empuje de cámara pasa a ffmpeg.

**C - Cómic/AI POV (`comic-warm`)**: ilustración horizontal centrada con barras negras, línea gruesa, tonos sepia/rojo, subtítulo de **una palabra a la vez** en mayúsculas con trazo. Estático: el desenfoque de movimiento y la cámara temblorosa pasan a ffmpeg (`zoompan` con offsets determinista, `gblur` direccional en el corte). Sin generador de imágenes, la ilustración se sustituye por escenas SVG de la biblioteca; es el estilo más difícil de igualar.

### 1.3 Rasgos comunes (lo que hay que reproducir)

1. Formato 9:16 con zona segura (nada crítico donde cae la UI de la plataforma; ver 7).
2. **Un concepto por plano**, con un sujeto dominante y un rótulo corto (título o chip).
3. **Subtítulos siempre presentes**, palabra activa resaltada, 1-5 palabras por grupo (D, A, B: 2-4; C: 1).
4. Cambio de imagen cada 1.5-6 s (D: ~3.7 s).
5. Paleta limitada por video y 2-3 familias tipográficas (display condensada, sans, mono opcional).
6. Gancho en el primer segundo y cierre con CTA.
7. Consistencia de reparto/tokens en todo el video.

### 1.4 Capas de una escena estática (de abajo a arriba)

1. Fondo (color plano o degradado, viñeta, grano opcional).
2. Personajes y props (SVG).
3. Marcas de emoción/FX estáticos (gotas, chispas, líneas de temblor).
4. Capa de información (título, chip, cifras, fuente al pie).
5. Marco HUD opcional (solo `hud-dark`).
6. *(No en el PNG)* subtítulos, flash/grano globales: los añade ffmpeg.

---

## 2. Presets de estilo y plantillas semilla

### 2.1 Preset `simple-eficaz` (D) - por defecto

Tokens (en `style.json`, cada adjetivo es un número):

| Token | Valor propuesto |
|---|---|
| Canvas | 1080x1920 (vertical) o 1920x1080 |
| Fondos de fase | `blanco #FFFFFF`, `teal #2A5C5E`, `granate #5E1F2D`, `carbon #343434`, `marino #1F2A4D` (ajustar a la paleta Zeedatik del kit de marca si se prefiere) |
| Texto | `#FFFFFF`; acento de título `#E23B3B`; caja de subtítulo `#E0405A` |
| Personajes | turquesa `#5BC6C2`, blanco `#F5F5F5`, beige `#D9C3A0`, naranja doctor `#F2A878`, verde enemigo `#6FAF3E`; contorno `#1B1B1B` 4 px |
| Display | League Gothic u Oswald (incluidas), mayúsculas, interlineado 0.95 |
| Título | 5-6 % del alto por línea, máx. 3 líneas, ancho máx. 86 % |
| Subtítulo | 3.5-4 % del alto, borde 3 px, banda y 70-76 % |
| Zonas | ver diagrama 1.1 |

Plantillas del preset (cada una es una semilla con `slots` y `cast`):

| Plantilla | Uso | Estructura |
|---|---|---|
| `title-infographic` | gancho / lista | cuadrícula 2xN de personajes con etiqueta y título arriba |
| `solo-reaction` | un personaje reaccionando | 1 personaje grande centrado + 1-3 props |
| `duo-dialogue` | dos personajes enfrentados | grande + pequeño, mirada cruzada |
| `prop-focus` | objeto protagonista | prop grande + personaje pequeño que lo mira |
| `scale-compare` | grande/pequeño, antes/después | 2 personajes de escala distinta |
| `thought-memory` | recuerdo/idea | personaje + burbuja de pensamiento con prop |
| `alert-scene` | alarma/peligro | personaje(s) + campana/signo `!` + líneas de temblor |
| `quote-card` | cita o dato sin personajes | título grande, 1 icono |
| `cta-end` | cierre | personaje sabio + icono genérico de reproducción/seguir |

### 2.2 Presets opcionales A, B y C: plantillas

**`hud-dark` (A)**: `hud-title-cards`, `stat-grid` (rejilla 10x10 con N celdas rellenas, cifra grande), `term-card`, `timeline-steps` (estado final), `crowd-grid`, `list-cards`, `photo-frame` (foto o ilustración en marco con pie), `cta-follow`.

**`flat-night` (B)**: `prop-card` (pase/ticket con campos), `window-scene`, `corridor-perspective`, `crowd-rows`, `portrait-focus`, `prop-device` (reloj/pantalla en monoespaciada), más el componente `lt-chip` (píldora de contexto) y `caption-boxed-word` (estilo de subtítulo ASS).

**`comic-warm` (C)**: `comic-shot` (SVG en contenedor 16:9 con barras) y `caption-one-word` (subtítulo ASS de una palabra).

Registry: cuando un bloque o componente encaje, se toma su HTML/CSS/SVG como base de la plantilla (`npx hyperframes catalog --query "<en inglés>" --json`, `add <nombre>`), se retira o congela su timeline (estado final) y se parametriza. Nombres a confirmar con `catalog`.

### 2.3 Estructura de proyecto

```
proyecto/
  SPEC.md                     # look, paleta, tipografía en números
  style.json                  # tokens elegidos (preset + acento)
  script.json  words.json  beats.json  storyboard.json
  assets/ (fonts, voz.wav, musica.mp3, lib/ personajes y props SVG)
  scenes/
    s01.html ... sNN.html     # HTML estático compilado (sin JS de animación)
  png/
    s01.png ...               # master 2160x3840 (DSF 2) o 1080x1920
    s01.art.png s01.text.png  # opcional: dos capas (fondo transparente en .text)
    delivery/s01.png ...      # entrega a 1080x1920 / 1920x1080
  subs/captions.ass
  out/ video.mp4  clips/s01.mp4 ...
```

---

## 3. Contrato de captura (reemplaza el contrato de render de HyperFrames)

Estas reglas se codifican en las plantillas y el validador; el LLM nunca las toca.

1. **HTML estático**: sin `<script>` (salvo el que el compilador inyecte para ajuste de texto), sin animaciones CSS, sin `transition`, sin `Math.random()`/`Date.now()`, sin red. Todo valor aleatorio (posición de gotas, chispas) sale de una semilla y se calcula en el compilador.
2. **Canvas fijo**: `<body>` de exactamente `W x H` (1080x1920 o 1920x1080), `margin:0`, `overflow:hidden`. Captura con `deviceScaleFactor` 1 (entrega) o 2 (master para zoompan sin pixelado).
3. **Una sola raíz** `#root` con las capas en orden fijo (sección 1.4) y ids únicos con prefijo de escena (`s03-title`).
4. **Fuentes**: solo las incluidas (Inter, Montserrat, Outfit, Oswald, League Gothic, Archivo Black, Space Mono, IBM Plex Mono, JetBrains Mono, EB Garamond, Playfair Display, Poppins, Roboto, Open Sans, Lato, Nunito, Source Code Pro, Noto Sans JP) o `@font-face` a `assets/fonts/`; esperar `document.fonts.ready` antes del screenshot.
5. **Rutas** `assets/...` relativas; sin imágenes remotas; SVG inline o `<use href="#...">` de una hoja de símbolos local.
6. **Sin `filter` pesado** (blur/drop-shadow grandes) por rendimiento y consistencia; sombras como formas SVG.
7. **Zona segura**: contenido en el 90 % central; texto clave en el 80 %; reservar la banda inferior-derecha de la plataforma (7.3).
8. **Captura**: `page.screenshot({ type:'png', omitBackground: false })` para la imagen completa; para capas, ocultar la capa contraria por clase y `omitBackground: true` en la capa de texto.
9. **Determinismo**: mismas entradas -> mismos bytes (misma versión de Chromium, mismas fuentes, sin animaciones). Se fija la versión en el contenedor Docker.

Herramientas: Playwright o Puppeteer con Chromium headless (dentro del contenedor del backend), ffmpeg para ensamblado. Alternativa para reutilizar un bloque del registry con GSAP: cargarlo, llevar su timeline al final (`tl.progress(1)`) y capturar (requiere el runtime GSAP; opcional).

---

## 4. PLAYBOOK por etapa del pipeline

Etapas: **E0 Dirección de arte -> E1 Guion**; a partir del guion aprobado, dos pistas **independientes y paralelas**: **pista de voz** (**EV Voz y tiempos**) y **pista de escenas** (**E2 Momentos clave -> E3 Storyboard/spec -> E4 Compilación a HTML -> E5 Validación -> E6 Captura PNG**); y por último **E7 Ensamblado ffmpeg**, la única etapa que depende de ambas pistas (doc 04 §3.2).

### E0. Dirección de arte (una vez por video)

- **Entrada**: género, tono, duración objetivo, formato (9:16 por defecto).
- **Salida**: `style.json` (preset, fondos por fase, acento, reparto de personajes, tipografías, estilo de subtítulo) y `SPEC.md`.
- Los presets disponibles son `simple-eficaz` (predeterminado), `hud-dark`, `flat-night`, `comic-warm`, `trazo-stickman` y `pixel-retro`. El preset define la familia geométrica del reparto. La dirección de escena comunica quién aparece, qué hace y dónde ocurre. [Familias de dibujo](contratos/ESTILOS-Y-ENTIDADES.md#familias-de-dibujo-disponibles-en-v15).
- **Restricciones**: sin gradientes morado-azul genéricos ni neón por defecto; los hex salen del preset.
- **Checklist**: contraste texto/fondo >= 4.5:1; fuentes de la lista incluida; reparto definido (3-5 personajes máx.).

### E1. Guion

- **Entrada**: idea/tema, género, duración.
- **Salida**: `script.json`: párrafos con `id`, `text`, `emotion` (neutral/tension/humor/revelation/calm), `phase` (gancho/concepto/mecanismo/ejemplo/peligro/cierre) y marcas de énfasis `*palabra*`.
- **Reglas**: ~150-170 palabras por minuto; oraciones <= 18 palabras; gancho en las primeras 12 palabras; cierre con CTA o giro; cada oración se imagina como "un personaje haciendo algo" (el reparto fijo ayuda).
- **Checklist**: palabras / 2.7 ≈ segundos; ningún párrafo > 35 palabras; primer párrafo con gancho.

### EV. Voz y tiempos (pista de voz, independiente de las escenas)

- **Entrada**: `script.json` aprobado (no necesita beats ni escenas; puede correr a la vez que E2-E6). **Salida**: `voz.wav` y `words.json` = `[{id, text, start, end}]`.
- **Cómo**: TTS local (ver doc 03) y transcripción con alineación por palabra (pasar siempre idioma `es`; el modelo `.en` traduce al inglés).
- **Reglas**: leer la transcripción antes de usarla; alinear con el guion por posición, no por texto; descartar tokens en silencios.
- **Checklist**: start<end monótono; cobertura >= 95 % de las palabras del guion.

### E2. Momentos clave (guion -> beats)

- **Entrada**: `script.json` (no necesita voz ni `words.json`). **Salida**: `beats.json`: `{beat_id, para_ids[], sent_ids[], est_dur, concept, type, emotion, phase, key_words[]}`. Los tiempos reales `t_start`/`t_end` **no se escriben aquí**: los resuelve E7 cruzando `sent_ids` con `words.json`.
- **Reglas**: un beat = una imagen mental; duración objetivo **2.5-5 s (media ~3.7 s, como el video D)**, estimada por palabras (`est_dur` = palabras / 2.7 s); corte en final de oración o de cláusula del **texto** del guion; todas las oraciones cubiertas, sin huecos ni solapes. La voz narra lo que se ve y los beats solo fragmentan el guion: no hace falta esperar a la voz.
- **Restricciones**: <= 14 palabras de narración por beat en estilos D/B/C, hasta 30 en A; <= 3 beats seguidos con la misma plantilla.
- **Cómo lo hace el LLM**: clasificación: por oración devuelve `concept` (<= 8 palabras) y `type` ∈ {title, solo, duo, prop, compare, thought, alert, stat, quote, list, cta}; el corte en beats y la `est_dur` los calcula código a partir del texto del guion.
- **Checklist**: cada oración del guion pertenece a un único beat; suma de `est_dur` ≈ duración estimada del guion; ningún beat < 1.5 s ni > 8 s estimados; hay gancho (beat 1) y cierre. (La comprobación contra la duración real de la voz, ± 0.1 s, se hace en E7.)

### E3. Storyboard / spec de escena (JSON)

- **Entrada**: `beats.json` + `style.json` + catálogo de plantillas y biblioteca de personajes. **Salida**: `storyboard.json` conforme a `scene.schema.json` (6.2).
- **Reglas**: elegir `template` según `type`; rellenar `slots` con límites de longitud; `cast` (personaje, pose, expresión, posición) y `props` de listas cerradas; `bg` por `phase`; `camera` y `transition_in` de listas cerradas (para ffmpeg); título distinto de la narración literal.
- **Restricciones**: <= 2 personajes + <= 3 props; título <= 7 palabras (<= 3 líneas); chip <= 28 caracteres; 1 héroe por escena.
- **Checklist**: valida contra JSON Schema; `est_dur` = la del beat (la duración real se fija en E7); alternancia de plantillas; cada escena define `hero`.

### E4. Compilación a HTML estático

- **Entrada**: una escena del storyboard + plantilla + biblioteca. **Salida**: `scenes/sNN.html`.
- **Modo recomendado**: compilador `spec -> HTML` (plantillas Mustache/JS). El LLM no escribe HTML. Cuando se necesite algo nuevo (un prop), el LLM propone un **fragmento SVG acotado** en un hueco `<!-- LLM:SLOT -->`, pasado por un sanitizador de lista blanca (6.3).
- **Reglas**: ajuste de texto automático (reducir tamaño hasta caber, mínimo legible); el compilador coloca zonas, capas e ids.
- **Checklist**: HTML < 150 líneas; ids con prefijo; sin scripts del LLM; texto dentro de zona segura.

### E5. Validación (puerta de calidad antes y después de capturar)

Orden: (1) esquema JSON; (2) sanitizador del fragmento SVG; (3) comprobaciones de DOM en Chromium (desbordes de texto, cajas dentro de zona segura, fuentes cargadas, solapes título/escena/subtítulo); (4) captura y comprobaciones de píxeles (imagen no vacía/no plana, contraste calculado, no recortado en bordes, legibilidad a 576x1024); (5) opcional, un VLM pequeño con preguntas cerradas.

- **Salida**: `report.json` por escena `{ok, errors[], warnings[], metrics{}}`.
- **Reglas**: error -> bucle de autocorrección (6.5); advertencia de layout/contraste -> también se corrige.
- **Checklist**: 0 errores; <= 2 advertencias aceptadas por escena y registradas.

### E6. Captura PNG

- **Entrada**: `scenes/sNN.html` validado. **Salida**: `png/sNN.png` (master) y `png/delivery/sNN.png`; opcional `sNN.art.png` + `sNN.text.png`.
- **Cómo**: Chromium headless, viewport `W x H`, `deviceScaleFactor` 2 para master; reducir a 1080x1920 / 1920x1080 para entrega. Escenas en paralelo (cada una es un proceso independiente) y caché por hash de la spec.
- **Entrega de PNG sueltos**: la imagen completa (fondo + personajes + título) sin subtítulos, nombrada `NN_concepto.png`, con el `storyboard.json` y `beats.json` de acompañamiento (tiempos). Opción de entregar también la versión sin texto (`.art.png`) para que el usuario la reutilice.
- **Checklist**: dimensiones exactas; archivo no vacío; hash estable en dos capturas.

### E7. Ensamblado con ffmpeg (audio, subtítulos, movimiento)

- **Entrada**: PNG, `voz.wav`, `words.json`, música/sfx opcionales. **Salida**: `out/video.mp4`.
- **Resolución de tiempos (primer paso de E7)**: ahora que existen la voz y las escenas, cada beat obtiene `t_start` (inicio de la primera palabra de su primera oración en `words.json`) y `t_end` (fin de la última palabra de su última oración); se rellenan huecos entre beats para no dejar silencios sin imagen. Cada PNG dura `t_end - t_start` (código calcula frames; usar frames enteros: `d = round(dur*30)`). Si un beat resulta < 1.5 s o > 8 s con los tiempos reales, E7 lo señala (aviso) y el usuario puede editar el beat.
- **Movimiento de cámara** (sección 6.2, `camera`): por defecto `none` o `push-in` muy suave; con `zoompan` sobre el master 2x para evitar saltos de subpíxel. Ejemplo conceptual:
  `ffmpeg -loop 1 -framerate 30 -t D -i sNN.png -vf "zoompan=z='min(zoom+0.0004,1.05)':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=F:s=1080x1920:fps=30,format=yuv420p" clips/sNN.mp4`
  Con dos capas: zoompan sobre `art` y `overlay` de `text` sin movimiento.
- **Costuras**: corte duro por defecto (`concat`); `xfade` (fade/dip, 0.15-0.25 s) solo en cambio de fase/fondo. Si se usa `xfade`, restar el solape a las duraciones para mantener la sincronía.
- **Subtítulos**: generar `captions.ass` con libass: grupos de 2-4 palabras (1 en estilo C), un grupo visible a la vez, cada palabra activa en caja de color (un evento por palabra con `\3c`/`\bord` o `BorderStyle=3` + override), texto blanco con borde oscuro, fuente condensada (la misma del título), `Alignment=2` y `MarginV` para caer a 24-30 % del alto desde abajo (zona 70-76 %); estilo B arriba. Se quema con `-vf subtitles=captions.ass:fontsdir=assets/fonts`.
- **Audio**: voz a -16 LUFS aprox.; música 15-20 dB por debajo (`sidechaincompress`); picos < -1 dBFS; sfx opcional solo sobre cambios visibles.
- **Reglas**: ffmpeg debe compilarse con libass y libfreetype; una sola pasada de codificación final (H.264, `-crf 18`, `-pix_fmt yuv420p`, `-movflags +faststart`).
- **Checklist**: duración del video = duración de la voz ± 1 frame; cada palabra de `words.json` aparece en subtítulos; sin solapes de grupos; sin frames negros no previstos; audio presente.

---

## 5. Diagramas Mermaid

### 5.1 Flujo general

```mermaid
flowchart TD
  A[Idea / tema] --> E1[E1 Guion<br/>script.json]
  E1 --> EV[EV Voz + transcripcion<br/>pista de voz<br/>voz.wav + words.json]
  A --> E0[E0 Direccion de arte<br/>style.json]
  E1 --> E2[E2 Momentos clave<br/>pista de escenas<br/>beats.json desde el texto]
  E2 --> E3[E3 Storyboard / spec JSON]
  E0 --> E3
  CAT[(Plantillas + personajes SVG<br/>+ registry congelado)] --> E3
  E3 --> E4[E4 Compilador spec a HTML estatico]
  CAT --> E4
  E4 --> E5{E5 Validacion<br/>DOM + pixeles}
  E5 -- errores --> FIX[Autocorreccion max 3]
  FIX --> E4
  FIX -- agotado --> FALL[Plantilla semilla con textos]
  FALL --> E5
  E5 -- ok --> E6[E6 Captura PNG<br/>Chromium headless]
  E6 --> PNGS[(PNG sueltos)]
  E6 --> E7[E7 espera a ambas pistas: resuelve tiempos<br/>con words.json; ffmpeg: Ken Burns + cortes<br/>+ ASS + audio]
  EV --> E7
  E7 --> OUT[(video final .mp4)]
```

### 5.2 Bucle de autocorrección

```mermaid
sequenceDiagram
  participant G as Generador (LLM chico)
  participant C as Compilador
  participant V as Validador (schema + DOM + pixeles)
  G->>C: spec JSON (decodificacion restringida)
  C->>V: HTML + captura
  V-->>C: errores con regla
  alt hay errores e intentos < 3
    C->>G: spec + errores traducidos a reglas cortas
    G->>C: parche JSON (solo campos afectados)
  else agotado
    C->>C: plantilla semilla con parametros por defecto
  end
  C->>V: HTML final
  V-->>C: ok / informe
```

### 5.3 Capas de una escena

```mermaid
flowchart BT
  L1[1 Fondo plano por fase] --> L2[2 Personajes y props SVG]
  L2 --> L3[3 Marcas de emocion: gotas, chispas, temblor]
  L3 --> L4[4 Titulo / chip / cifras]
  L4 --> L5[5 Marco HUD opcional]
  L5 -. fuera del PNG .-> L6[6 Subtitulos ASS]
  L6 -.-> L7[7 Fundidos y audio en ffmpeg]
```

---

## 6. Cómo enseñarle a un LLM pequeño (<= 8B)

Principio: **convertir generación en selección y rellenado**. Un 8B clasifica, elige de listas y rellena campos bien; mantiene mal la coherencia de 200 líneas de HTML/SVG con reglas sutiles.

### 6.1 Niveles de "código" que escribe el LLM

| Nivel | Qué escribe el LLM | Uso | Riesgo |
|---|---|---|---|
| 1 | Spec JSON (plantilla, textos, reparto, props, cámara) | Siempre | Bajo |
| 2 | Fragmento SVG/CSS en un hueco acotado (un prop nuevo o una composición de símbolos de la biblioteca) | Cuando la biblioteca no tiene el objeto | Medio: sanitizador + validación visual |
| 3 | HTML completo | **No recomendado**; solo como experimento, <= 80 líneas, con las mismas validaciones | Alto |

| Qué decide el LLM | Qué decide el código |
|---|---|
| Plantilla (enum), `phase`, hero | Estructura HTML, clases, ids |
| Textos de slots (con máx.) | Tamaños, fuentes, colores (de `style.json`) |
| Personaje, pose, expresión, props (enums) | Posición exacta, escala, sombras, zona segura |
| Intensidad de efectos (1-3) | Semillas, cantidades, trazos |
| Cámara/transición (listas cerradas) | Comandos ffmpeg y tiempos |

### 6.2 Spec JSON de escena (propuesta, sin animación)

```json
{
  "scene_id": "s07",
  "beat_id": "b07",
  "est_duration": 3.9,
  "t_start": null,
  "duration": null,
  "aspect": "9:16",
  "template": "duo-dialogue",
  "style_ref": "simple-eficaz",
  "phase": "mecanismo",
  "bg": {"token": "granate", "vignette": 1},
  "title": {"text": "LA PRIMERA VEZ QUE ENTRA EN CONTACTO", "accent_word": null},
  "chip": null,
  "cast": [
    {"id": "cuerpo", "pose": "front", "expression": "worried", "slot": "left", "scale": 1.0},
    {"id": "defensa", "pose": "peek", "expression": "suspicious", "slot": "right", "scale": 0.6}
  ],
  "props": [{"id": "flor", "slot": "above-left"}],
  "marks": ["sweat"],
  "hero": "cast.0",
  "framing": {"focus": {"x": 0.5, "y": 0.55}, "safe_profile": "tiktok-9x16"},
  "camera": {"move": "push-in", "amount": 1, "anchor": "focus"},
  "transition_in": {"kind": "cut"},
  "layers": ["art", "text"],
  "caption_zone": "bottom",
  "sfx": []
}
```

Esquema (resumido; JSON Schema con `additionalProperties: false`):

```json
{
  "type": "object",
  "required": ["scene_id","est_duration","template","phase","bg","title","hero","camera","transition_in"],
  "additionalProperties": false,
  "properties": {
    "est_duration": {"type":"number","minimum":1.5,"maximum":8},
    "duration": {"type":["number","null"],"minimum":1.5,"maximum":8, "description":"real, la fija E7 con words.json"},
    "aspect": {"enum": ["9:16","16:9"]},
    "template": {"enum": ["title-infographic","solo-reaction","duo-dialogue","prop-focus","scale-compare","thought-memory","alert-scene","quote-card","cta-end","hud-title-cards","stat-grid","term-card","timeline-steps","list-cards","prop-card","window-scene","corridor-perspective","portrait-focus","prop-device","comic-shot","scene-vector"]},
    "phase": {"enum": ["gancho","concepto","mecanismo","ejemplo","peligro","cierre"]},
    "title": {"properties":{"text":{"type":"string","maxLength":64},"accent_word":{"type":["string","null"]}}},
    "cast": {"type":"array","maxItems":2},
    "props": {"type":"array","maxItems":3},
    "camera": {"properties":{
      "move":{"enum":["none","push-in","pull-out","pan-left","pan-right","drift-up","drift-down","shake-soft"]},
      "amount":{"enum":[1,2,3]},
      "anchor":{"enum":["center","focus","top","bottom"]}}},
    "transition_in": {"properties":{"kind":{"enum":["cut","fade","dip","whip"]}}},
    "layers": {"type":"array","items":{"enum":["art","text"]}}
  }
}
```

Semántica de los campos de cámara (los traduce el compilador de E7, el LLM solo elige el enum):

| `camera.move` / `amount` | Zoom inicial -> final | Desplazamiento | Notas |
|---|---|---|---|
| `none` | 1.00 -> 1.00 | ninguno | por defecto en D |
| `push-in` 1/2/3 | 1.00 -> 1.04/1.07/1.10 | hacia `anchor` | suave, lineal |
| `pull-out` | inverso | - | cierres |
| `pan-left/right` | 1.06 fijo | 4-8 % del ancho | para master 2x |
| `drift-up/down` | 1.05 fijo | 3-6 % del alto | escenas contemplativas |
| `shake-soft` | 1.04 fijo | offsets deterministas (semilla) | solo clímax |

`framing.focus` (0-1) es el punto que no debe salir del cuadro con el zoom; el validador comprueba que, con el zoom máximo, el texto y el héroe siguen dentro de la zona segura. `transition_in`: `cut` = corte duro (por defecto); `fade/dip` = `xfade` 0.15-0.25 s; `whip` = blur horizontal breve solo en clímax. Con `layers: ["art","text"]` la cámara se aplica solo al arte.

Ventajas: validable, diff-eable, editable por el usuario en la web de Ferimenty, intercambiable entre LLMs (el contrato es la spec, no el modelo).

### 6.3 Fragmentos SVG/CSS libres (nivel 2)

- Hueco `<!-- LLM:SLOT id -->` con `viewBox` fijo (p. ej. 0 0 200 200).
- Lista blanca de etiquetas: `svg, g, path, circle, ellipse, rect, line, polyline, polygon, use, defs, linearGradient, radialGradient, stop`; atributos de presentación; **sin** `script`, `foreignObject`, `image`, `href` externos, `style` con `url()`, filtros, `animate`.
- Colores solo `var(--tok-*)` del preset; contorno `var(--ink)` con el grosor del reparto; <= 40 nodos; <= 1 fragmento por escena.
- Dar al modelo los símbolos disponibles (`#ball`, `#helmet`, `#glasses`, `#flower`, `#bell`...) y pedirle que componga con `<use>` antes que dibujar de cero.
- Ejemplo correcto/incorrecto en el prompt (p. ej. "usa `<use href=\"#bell\" x=.. y=..>`; no `<image>`").

### 6.4 Decodificación restringida y prompts

- JSON Schema como gramática (GBNF / `format` de Ollama / Outlines): con enums cerrados no se inventan plantillas, personajes ni cámaras.
- JSON corto (< 400 tokens por escena); primero los campos de decisión (`template`, `phase`, `hero`) y luego los textos.
- Temperatura 0.2-0.4 para estructura; hasta 0.7 solo para el texto del título en llamada separada.
- Escena por escena, con resumen de estilo constante en el prefijo (prefix caching). Formato: `[ESTILO] [PLANTILLAS Y REPARTO] [BEAT] [2-3 EJEMPLOS] [SALIDA JSON]`.
- Few-shot: 3-5 ejemplos por `type` (concepto -> spec), recuperados por similitud, más un ejemplo negativo breve ("mal: título de 12 palabras; bien: 5").

### 6.5 Bucle de autocorrección

1. Ejecutar validación E5 y leer cada hallazgo (`rule`, `message`).
2. Primero **correcciones deterministas**: acortar texto, reducir tamaño, aplicar color sugerido para contraste, reubicar `slot`, bajar `camera.amount`.
3. Si no basta, devolver al LLM la spec + lista de errores traducida a reglas de una línea y pedir **solo un parche JSON**:
   - `text_overflow` -> "title.text a <= 5 palabras".
   - `out_of_safe_zone` -> "mover cast a otro slot o reducir scale".
   - `fragment_rejected` -> "rehacer el fragmento solo con `<use>` y formas básicas".
   - `low_contrast` -> automático, sin LLM.
   - `unreadable_at_576` -> "subir tamaño de título o quitar palabras".
4. Máximo 3 iteraciones; luego fallback a la plantilla semilla con textos truncados; registrar el fallo.
5. Guardar pares (error, parche exitoso) como corpus de few-shot y, más adelante, para afinar (LoRA).

### 6.6 Límites de complejidad por escena

| Parámetro | Límite |
|---|---|
| Duración | 1.5-8 s (media 3-5 s; D ≈ 3.7 s) |
| Personajes | <= 2 (1 grande + 1 pequeño) |
| Props | <= 3 |
| Marcas de emoción | <= 4 |
| Efectos de fondo | <= 1 (viñeta o grano) |
| Título | <= 7 palabras / <= 3 líneas / <= 64 caracteres |
| Chip | <= 28 caracteres |
| Datos | 1 dato héroe por escena |
| Colores de acento | solo tokens del preset (máx. 4 por video) |
| Fragmento libre | 1 `<svg>` de <= 40 nodos, sin otros scripts |
| HTML por escena | <= 150 líneas (compilado) |
| Movimiento de cámara | 1 |

### 6.7 Biblioteca de escenas semilla

Cada semilla = spec JSON + HTML compilado + PNG de referencia. Conjunto mínimo (v1, ~24):

- **Preset `simple-eficaz`**: `title-infographic`, `solo-reaction`, `duo-dialogue`, `prop-focus`, `scale-compare`, `thought-memory`, `alert-scene`, `quote-card`, `cta-end`.
- **Texto/dato (A)**: `hud-title-cards`, `stat-grid`, `term-card`, `list-cards`, `timeline-steps`, `compare-two`, `cta-follow`.
- **Narrativas (B/C)**: `location-card`, `prop-card`, `prop-device`, `window-scene`, `corridor-perspective`, `portrait-focus`, `comic-shot`, `scene-vector`.
- **Personajes/props SVG**: ~20 símbolos con poses y expresiones paramétricas: bola-personaje (ojos: abiertos, cerrados, preocupados, enojados, llorosos; boca: neutra, abierta, mueca), casco, gafas, bata de doctor, enemigo espinoso; flor, campana, signo `!`/`?`, nube, lupa, burbuja de pensamiento, cruz médica, reloj, ventana, avión.
- **Marcas estáticas**: gota de sudor, lágrima, chispa, línea de temblor, estrella de brillo, ondas de sonido.
- Cada semilla declara `emotion_fit` y `phase_fit` para que el selector varíe el ritmo.

Crecimiento: todo fragmento libre que pase la validación y apruebe un revisor humano se promueve a semilla.

### 6.8 Otras palancas

- **Dos pasadas**: (1) plantilla y fase para todo el video (visión global del ritmo), (2) slots escena por escena.
- **Variedad forzada por código**: máscara en el enum para no repetir plantilla/cámara en 2 escenas seguidas.
- **Revisor VLM opcional**: preguntas cerradas sobre la captura ("¿texto cortado? sí/no", "¿el personaje está centrado? sí/no").
- **Caché**: hash de la spec -> HTML/PNG; no recapturar escenas sin cambios.
- **Modelos sugeridos** (locales, instrucciones + JSON): Qwen2.5/Qwen3 7-8B, Llama 3.1 8B, Gemma 2/3 9B; para fragmentos SVG, un modelo de código (p. ej. Qwen2.5-Coder 7B). Se elige según licencia (ver doc 03); el diseño no depende de ninguno.

---

## 7. Criterios de calidad medibles

| # | Criterio | Umbral | Cómo se mide |
|---|---|---|---|
| 1 | Validación | 0 errores, <= 2 advertencias por escena | `report.json` |
| 2 | Contraste texto/fondo | >= 4.5:1 (>= 3:1 titulares enormes) | colores del DOM + muestreo de píxeles |
| 3 | Zona segura | 100 % del contenido en el 90 %; texto en el 80 %; en 9:16 nada importante en la franja de UI de la plataforma (x > 70 %, y 77-86 %) y subtítulo en 70-76 % | cajas del DOM |
| 4 | **Legibilidad a 576x1024** | Reducir la captura vertical a 576x1024: título >= 4.5 % del alto por línea (>= 46 px a 576 de ancho), cualquier texto >= 2.2 % del alto (>= 22 px); subtítulo >= 3.5 % | cálculo en spec + comprobación sobre imagen reducida |
| 5 | **Legibilidad en 16:9** | Verificar a 1024x576: título >= 7 % del alto, texto secundario >= 4 % (>= 22 px a 576 de alto); texto en el 80 % central; ancho de línea <= 70 % | idem |
| 6 | Cadencia de imágenes | media 2.5-5 s; ninguna > 8 s | `storyboard.json` |
| 7 | Cambios de texto | subtítulo nuevo cada 0.4-1.2 s; título visible >= 1.5 s | `captions.ass` |
| 8 | Gancho | primera imagen con título desde el frame 0; no negro | frame 0 del video |
| 9 | Espacio vacío | 30-55 % del lienzo en color de fondo (evita saturar) | ratio de píxeles de fondo |
| 10 | Variedad | no repetir plantilla/cámara 3 veces seguidas; >= 3 expresiones distintas por video | script sobre storyboard |
| 11 | Coherencia | <= 4 acentos; mismo reparto y grosor de contorno en todo el video | `style.json` + hash de símbolos |
| 12 | Sincronía voz-subtítulos | error <= 80 ms | `words.json` vs ASS |
| 13 | Audio | voz ≈ -16 LUFS; música >= 15 dB por debajo | `loudnorm` / `ebur128` |
| 14 | Tasa de éxito del LLM | >= 90 % de escenas válidas en <= 2 intentos | métrica del pipeline |
| 15 | Tiempo de cómputo | captura <= 3 s por escena; ensamblado <= 0.5x duración (calibrar en la máquina) | cronómetro |
| 16 | Determinismo | dos capturas idénticas byte a byte | hashes |

### Anti-patrones (prohibidos por nombre)

1. HTML libre del LLM de 80+ líneas sin plantilla.
2. Texto pequeño sobre fondo vacío; título de más de 7 palabras o de más de 3 líneas.
3. Más de 2 personajes principales por plano o escenas recargadas (sin respiro de fondo).
4. Cambiar de reparto, estilo de contorno o tipografía a mitad del video.
5. Gradientes morado-azul genéricos, neón por defecto.
6. Texto bajo la UI de la plataforma o cortado por el borde; subtítulos incrustados en el PNG (van por ASS).
7. Más de 3 familias tipográficas; fuentes no incluidas sin `@font-face`.
8. `Math.random()`, `Date.now()`, red o animaciones CSS en el HTML (rompen el determinismo de la captura).
9. Fragmentos SVG con `script`, `image`, enlaces externos, `foreignObject` o filtros.
10. Zoom de cámara que recorte el texto o el héroe (comprobar con `framing.focus`).
11. Cortes duros y crossfades mezclados sin criterio (fade solo en cambio de fase).
12. Representar la historia con formas abstractas cuando hay objetos concretos (el reloj es un reloj).
13. Inventar datos o fuentes: las cifras vienen del guion.
14. Copiar logos o UI de terceros (TikTok, YouTube) en el arte; usar iconos genéricos.

---

## 8. Adaptación posterior: comerciales sin voz (fase futura)

- **El tiempo lo manda la música**: ffmpeg corta en el beat (frames por beat = fps x 60 / BPM, desde el índice).
- **El texto sustituye a la narración**: titulares como protagonistas (4-9 % del alto, palabra acento), tarjetas de beneficio, una idea por imagen; sin subtítulos de voz, pero el gancho de texto en el primer segundo es obligatorio.
- **Assets reales**: capturas de producto, logos y fotos del cliente en plantillas `product-showcase`, `before-after`, `feature-callout`, `price-offer`, `cta-end-card` (las imágenes del cliente se incrustan, no se dibujan).
- **Spec**: añadir `bpm`, `beat_sync`, `brand_kit` a `style.json`; duración 6-30 s; entrega en 9:16, 1:1 y 16:9 recomponiendo (no estirando).
- **Calidad**: legibilidad sin sonido y logo visible >= 1.5 s al final.

---

## 9. Próximos pasos sugeridos

1. Instalar ffmpeg con libass (`brew install ffmpeg`; hoy no está) y Playwright/Chromium en el contenedor de pruebas.
2. Construir la biblioteca SVG mínima de personajes (bola-personaje con 6 expresiones, casco, gafas) y las 5 semillas `solo-reaction`, `duo-dialogue`, `title-infographic`, `alert-scene`, `cta-end`, más el generador de `captions.ass` con palabra activa en caja.
3. Redactar `scene.schema.json` definitivo, el compilador `spec -> HTML` y el script de captura (E6) + ensamblado (E7).
4. Reproducir a mano el video D (guion de ~80 s, ~22 escenas) y compararlo lado a lado con el original.
5. Banco de pruebas con 20 beats y medir la métrica 14 con 2-3 modelos locales; decidir si el nivel 2 (fragmentos SVG) se activa por defecto.
6. Evaluar el estilo C (ilustración compleja): aceptar SVG o dejar un generador de imágenes opcional para el futuro.
