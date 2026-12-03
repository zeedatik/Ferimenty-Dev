# Diseño: esfuerzo del guion y memoria enriquecida (propuesta, contrato v8)

Estado: IMPLEMENTADO (2026-11-20, contrato v8, [CAMBIO-8](CAMBIO-8.md)) con las decisiones del dueño del apartado 9 y medido con Qwen3-4B en la Mac de 8 GiB ([ronda 5](../../bench/twil/ronda5/resumen.md)). Lo que el texto de abajo dice en futuro o como propuesta ya es código, con estas diferencias medidas: tope de salida del extractor 800 y 1400 (no 600 y 1200); `corchetes_en_linea` y la primera frase larga solo avisan; el protagonista es el nombre con suficientes menciones que se presenta primero; cierre solo exige puntuación final; el esquema del extractor se reduce por profundidad. Tiempos medidos para 60 s: bajo 87-163 s (media 126 s), medio 369-736 s (media 520 s), alto 843 s (una corrida). NO verificado: calidad frente a los prompts anteriores, preferencia humana ciega, criterio (vii) de alto frente a medio (n = 1), recalibración de umbrales (el crítico 4B puntúa casi siempre 10), comparación de A frente a B con crítico (solo n = 4 sin él), lectura de un proyecto v8 con un binario v7 real. Cifras de tiempo de las tablas de abajo: estimaciones previas a la medida.

Alcance. El esfuerzo cambia SOLO el guion: modelos, detalle del prompt, rondas del crítico, validadores y extracción de memoria. La generación de escenas sigue siendo Qwen3-4B instruct en dos etapas (rama `slice/escena-dos-etapas`, contrato v7 de otro agente) y este documento no la toca. No se modifican `scenes.rs`, `SceneContext`, `SceneDirection` ni los prompts de escenas. Las ediciones que propone el plan de implementación se hacen después de que v7 se integre en `main`.

Documentos de partida: [memoria de guion](MEMORIA-HISTORIA.md), [modo de guion v4](CAMBIO-4.md), [análisis de StoryForge](../01-analisis-storyforge.md) (flujo escritor-crítico, tonos, restricciones, umbral), [medidas de velocidad](../16-evaluacion-twil-local.md), [latencia y residencia de Ollama](../17-ollama-latencia.md). Los borradores completos de los prompts están en [prompts-guion/](prompts-guion/README.md).

## Propósito editorial

El propósito guía el guion, la revisión y el corte de escenas. Ferimenty reconoce indicaciones explícitas como «Documental sobre…», «¿Cómo funciona…?» y «Una historia sobre…». Cuando la idea queda abierta, el escritor y el crítico deducen su propósito a partir de ella. El preset gráfico se elige por separado.

| Propósito | Desarrollo |
| --- | --- |
| Historia | Cambio que abre el relato, decisiones de los personajes, consecuencias y desenlace. |
| Documental | Contraste verificable, ubicación del caso, hechos que explican el cambio y su consecuencia. Se conserva el grado de certeza de la evidencia. |
| Explicativo | Pregunta o efecto inicial, partes, pasos que conectan causa y resultado, y respuesta final. |

El crítico mantiene los mismos campos del contrato. En una pieza informativa `protagonista` evalúa el tema central y `arco` evalúa la progresión de hechos o pasos. Un objeto, un lugar o un mecanismo pueden sostener la narración. La profundidad ajusta cuánto contexto y detalle desarrolla cada formato. En documentales explícitos, una cifra escrita con dígitos que falta en la idea genera una corrección antes de aprobar. La pauta también pide conservar las causas y citas aportadas. Este control compara texto del proyecto y la verificación editorial de hechos sigue siendo responsabilidad de quien publica. [Pautas editoriales](../../crates/ferimenty-app/src/script_prompts.rs).

## Apertura, continuidad y nombres

El escritor recibe una pauta para abrir con una acción o pregunta concreta en los primeros 3–6 segundos, mover la situación con cada párrafo y resolver en el cierre lo que plantea la apertura. El crítico señala saltos de tiempo y lugar que comprometen la continuidad. Son criterios editoriales adaptados de las guías de TikTok para piezas publicitarias. La retención de Ferimenty queda por medir con audiencia. [Creative Codes](https://ads.tiktok.com/business/en-US/creative-codes) · [Global SMB Creative Playbook](https://ads.tiktok.com/business/library/Global_SMB_Creative_Playbook.pdf).

La sugerencia de nombres se elige de forma estable por identificador del proyecto y varía entre proyectos. El escritor conserva los nombres de la idea cuando se proporcionan y puede dejar a una voz narradora sin nombre. Si hay diálogo directo usa un párrafo por turno. [Voces y turnos](VOZ-QWEN-TTS.md#voces-y-turnos-de-diálogo).

## Profundidad de la historia

El ajuste `ajustes.profundidad_historia` es opcional y se guarda por proyecto. La interfaz de creación propone **Equilibrada**. También se puede cambiar desde Editar detalles para la próxima generación del guion. Los proyectos sin el campo conservan la pauta anterior. Para CLI usar `ferimenty run --story-depth low|medium|high`. Para MCP, `create_project.story_depth` acepta los mismos valores.

| Nivel | Qué pide al escritor | Banda y objetivo para 60 s |
| --- | --- | --- |
| Breve (`low`) | Acción principal, objetivo y resultado | 133–159, objetivo 146 palabras |
| Equilibrada (`medium`) | Motivación, obstáculo y consecuencia principal | 146–175, objetivo 162 palabras |
| A fondo (`high`) | Decisiones con costo, consecuencias y detalles que preparan el desenlace | 159–188, objetivo 177 palabras |

Las cifras se calculan a partir de la duración pedida. La revisión mide el texto narrado y exige el mínimo del nivel. Si queda corto, la siguiente ronda pide una cantidad concreta de palabras adicionales y propone desarrollar una acción, su motivo o su consecuencia. El crítico recibe el mismo nivel. La reescritura respeta los límites de tiempo y rondas del esfuerzo elegido. Se conserva el borrador si se agotan las rondas, con el hallazgo de longitud y la posibilidad habitual de revisión manual.

El esfuerzo selecciona los modelos y el presupuesto de revisión. La profundidad guía lo que cuenta el guion. El perfil local normal usa Instruct para ilustrar. El arnés de fidelidad acepta `--thinking-tokens 192` para ensayar un modelo de razonamiento con una deliberación acotada y el presupuesto habitual de salida para el JSON. [Registro de pruebas](../continuidad.md#profundidad-de-la-historia-y-thinking-visual-2026-11-28).

## 0. Hallazgos del código y de las medidas que condicionan el diseño

1. El crítico actual no mide longitud: en la muestra del 19 de noviembre de 2026 (30 s pedidos) el modelo escribió 330 palabras y el crítico dio 10,0 ([MEMORIA-HISTORIA](MEMORIA-HISTORIA.md), final). En la ronda 1 los guiones se cortaron en el tope de 500 tokens del harness y ningún modelo respetó la longitud pedida ([16 §3.1, nota a](../16-evaluacion-twil-local.md)). Un crítico 4B puntúa alto (8, 8, 9,0 y 10,0 en las muestras citadas): no basta como único filtro.
2. Hay dos constantes de ritmo que no coinciden: el prompt del escritor dice «unas 2.0 palabras por segundo» (`prompts/escritor.md`, regla 2) y el código usa `WORDS_PER_SECOND = 2.7` (`ferimenty-domain/src/logic/timeline.rs`) para segmentar y estimar la duración. Un 4B no hace aritmética fiable: hay que darle el rango de palabras ya calculado, no los segundos.
3. Hoy `ScriptMode::Thinking` aplica el presupuesto al escritor Y al crítico (`stages/script.rs`, `iterate`), y `Thinking::Budget` usa siempre el modelo de razonamiento (`adapter-llm-ollama/src/lib.rs`, `model_for` y la selección con `thinking_model`). El adaptador ya sabe cambiar de modelo dentro de un turno (descarga y comprobación de `active_model`). Para que el crítico del modo medio sea instruct basta que su `Generation` lleve `Thinking::Off`.
4. `parse_script_draft` (`app/src/llm.rs`) exige un JSON con exactamente `text` y `story_memory` y rechaza TODO el borrador si la memoria falla la validación: un fallo de memoria obliga a regenerar la historia entera. Existe ya una ruta de texto plano (`allow_plain`, usada por el perfil fake).
5. `StoryMemory` tiene `deny_unknown_fields`: un binario v6 no puede leer una memoria con campos nuevos dentro de ella.
6. Capacidad medida en la Mac de 8 GiB: el modelo Qwen3-4B ocupa 3,23 GB con contexto 8192 y el pico de RSS muestreado de `llama-server` fue 3,1 GB ([15](../15-verificacion-medios.md), tabla de memoria). Un solo modelo residente a la vez bajo el turno pesado (`heavy-turn.lock`, [17](../17-ollama-latencia.md)).

## 1. Los tres modos de esfuerzo (apartado a)

Valores de partida para el perfil `dev-mac` (Mac M1 de 8 GiB). Los umbrales y rondas son política del producto (código), no del perfil; los modelos y topes de razonamiento sí van en el perfil (apartado 6.3).

| | Bajo («Rápido») | Medio («Equilibrado») | Alto («A fondo»), variante A decidida |
|---|---|---|---|
| Modelo del escritor | `qwen3:4b-instruct-2507-q4_K_M` | `qwen3:4b-thinking-2507-q4_K_M` | `qwen3:4b-thinking-2507-q4_K_M` |
| Modelo del crítico | instruct | instruct (por defecto; ver justificación) | thinking con tope 1024 (justificado abajo) |
| Tope de razonamiento del escritor | 0 (sin razonamiento) | 2048 tokens (valor actual `thinking_budget_tokens`); el mismo modelo completa con el parcial | 4096 tokens, mismo mecanismo |
| Tope de razonamiento del crítico | 0 | 0 | 1024 tokens |
| Prompt del escritor | corto, ~330 palabras: bloque obligatorio + formato | ~620 palabras: obligatorio + plantilla de arco + detalle visual + autocomprobación | ~900 a 1000 palabras: obligatorio + plan previo guiado (a-g) + oficio + autocomprobación |
| Tokens del prompt de sistema (estimación, 2 tokens por palabra) | ~700 | ~1300 | ~2100 |
| Rondas máximas del crítico (`max_iteraciones_guion`) | 2 (1 reescritura) | 3 (2 reescrituras) | 4 (3 reescrituras) |
| Umbral inicial (rúbrica nueva, a calibrar) | 7,0 | 7,5 | 8,0 |
| Vetos del crítico | protagonista = 0 o gancho = 0 | igual | igual |
| Validadores deterministas (apartado 5) | sí; los errores bloquean la aprobación automática | sí | sí; además un aviso de gancho también provoca reescritura |
| Presupuesto de tiempo suave del guion | 5 min | 15 min | 30 min |
| Extracción de memoria (apartados 3 y 4) | sí, profundidad `basica` | sí, `estandar` | sí, `profunda`, con una pasada de reparación si el código halla hallazgos |
| Modelo del extractor | instruct | instruct | instruct |
| Salida máxima del extractor | 600 tokens | 1200 | 2000 |
| Contexto (`num_ctx`) | 8192 | 8192 | 8192 (suficiente; ver nota) |

Nota de contexto del modo alto: el prompt del sistema (~2100 tokens) más el de usuario con la idea, el guion anterior y el feedback (~900) más 4096 de razonamiento más 800 de respuesta suman unos 7900 de 8192. Es justo pero cabe; con una idea larga el código recorta primero el feedback antiguo y no el guion. Subir el tope a 6144 exigiría `num_ctx` de 10240 o más y la caché KV (estimación por arquitectura: 36 capas, 8 cabezas KV, 128 dimensiones, 2 bytes, unos 147 KB por token, es decir ~1,2 GB a 8192 y ~1,5 GB a 10240; por verificar) restaría memoria a una Mac de 8 GiB. Por eso el tope propuesto es 4096.

### Justificación del crítico por modo

- Bajo: instruct para ambos, sin recargas del modelo; es la ruta más rápida y la misma que el proyecto usa hoy.
- Medio: instruct por defecto (decisión del dueño). Coste: el escritor thinking y el crítico instruct son modelos distintos, así que cada ronda recarga el modelo dos veces. No hay medida de la carga; se estima 5 a 10 s por recarga (estimación; el primer token de 5,5 s de [16 §3.2](../16-evaluacion-twil-local.md) es el único dato cercano). La extracción de memoria, la segmentación y las escenas posteriores usan instruct, así que terminar la etapa con el modelo instruct evita una recarga más.
- Alto: propongo crítico thinking con tope 1024 porque el punto débil medido es que el crítico instruct es indulgente (puntúa de 8 a 10 incluso sin respetar la longitud). El razonamiento corto mejora la discriminación y, como el modelo es el mismo del escritor, elimina las recargas de cada ronda (el efecto neto en tiempo es pequeño). Es una decisión mía que el dueño puede revertir a instruct.

### Variantes propuestas para el modo alto («Qwen normal» es ambiguo)

| | A. Razonamiento profundo (DECIDIDA por el dueño) | B. Instruct exhaustivo |
|---|---|---|
| Idea | Subir lo que ya diferencia al modo medio: más razonamiento, más rondas, prompt más guiado, crítico con razonamiento | Mantener instruct y gastar el esfuerzo en estructura: paso de planificación aparte, más rondas y dos evaluaciones del crítico |
| Escritor | thinking, tope 4096, prompt `escritor-alto` | instruct; primero una llamada de plan (premisa, protagonista, conflicto, apuestas, arco, cierre; ~200 tokens) y luego la redacción con el plan |
| Crítico | thinking, tope 1024 | instruct, dos evaluaciones (temperatura 0,2 y 0,5) promediadas |
| Rondas máximas | 4 | 5 |
| Tiempo típico / peor (estimación, video de 60 s) | 16 min / 24 min (30 min con 4 rondas completas) | 6 min / 9 min |
| Ventaja | Escalera monótona (más esfuerzo, más tiempo, más calidad esperada); aprovecha la hipótesis del dueño sobre el modelo thinking; el razonamiento ayuda a planear arco y apuestas | Rápido y sin recargas; más repetible |
| Riesgo | Lento; el razonamiento puede agotar el tope sin mejorar la historia (no hay medida de calidad de thinking en guiones, solo un 9,0 en un guion de 150 palabras con tope 64, [CAMBIO-4](CAMBIO-4.md)); contexto justo | Un 4B instruct planea peor sin razonamiento; el alto podría quedar por debajo del medio en calidad |

Decisión del dueño: variante A. Se reconsidera B solo si el plan empírico del apartado 4.4 (paso 9) no muestra que A supere al medio en al menos 0,5 puntos del crítico y en 60 % de preferencia ciega.

### Tiempos esperados (estimación para un video de 60 s, Mac M1 de 8 GiB)

Fuentes. Medido: generación de 13,8 tok/s de mediana con Qwen3-4B instruct, ingesta de prompt de 458 tok/s y primer token de 5,5 s ([16 §3.2](../16-evaluacion-twil-local.md)); 17,3 tok/s con el prompt actual y 14,7 con el detallado en la ronda 2 ([16, ronda 2](../16-evaluacion-twil-local.md)) y 13,6 tok/s de mediana en la ronda 3 ([17](../17-ollama-latencia.md)); escritor más crítico en 69 s y 54 s para guiones de ~280 palabras con tope de 500 tokens ([16 §3.2](../16-evaluacion-twil-local.md)); guion aprobado con memoria en 190,4 s para 330 palabras ([MEMORIA-HISTORIA](MEMORIA-HISTORIA.md)); thinking con tope 64: 89,6 s y 150 palabras ([CAMBIO-4](CAMBIO-4.md)).

ESTIMACIONES mías: 14 tok/s; 2 tokens por palabra; 162 palabras objetivo (60 s por 2,7 palabras/s, constante del código); razonamiento que agota el tope (supuesto conservador); recarga de modelo de 8 s; memoria JSON de ~350, ~850 y ~1500 tokens según profundidad. La velocidad del modelo thinking no se midió por separado; se supone igual a la del instruct.

| Concepto (estimación) | Bajo | Medio | Alto A |
|---|---|---|---|
| Llamada del escritor | ~30 s | ~181 s (146 s de razonamiento + 35 s de completado) | ~335 s (293 s + 42 s) |
| Llamada del crítico | ~18 s | ~18 s más 2 recargas (~16 s) | ~92 s (73 s de razonamiento + ~19 s) |
| Extractor (una vez, al final) | ~32 s | ~70 s | ~115 s (+ ~40 s si repara) |
| Típico (rondas medias: 1,5 / 2 / 2) | ~1,8 min | ~8 min | ~16,5 min |
| Peor caso (todas las rondas) | ~2,2 min | ~11,7 min | ~24 min con 3 rondas; ~30 min con las 4 |
| Coste en RAM | un modelo de ~3,2 GB, contexto 8192 | igual, con 3 a 5 recargas del modelo por turno | igual, sin recargas por ronda |
| Turnos pesados | 1 (la etapa de guion y su extracción comparten el turno) | 1 | 1 |

Con la arquitectura A (una llamada que también devuelve memoria) cada llamada del escritor añade los tokens de memoria (~25, ~60 y ~105 s a 14 tok/s) y se repite en cada reescritura; con B se paga una vez. En el modo bajo el coste es casi igual (~1,8 min en ambas); con más rondas y más profundidad crece la ventaja de B.

El esfuerzo no añade turnos pesados: el extractor corre dentro de la misma tenencia del turno de la etapa de guion. Excepción: la re-extracción tras una edición del usuario (apartado 4.3), que toma un turno corto de LLM instruct.

## 2. Diseño de prompts por esfuerzo (apartado b)

### 2.1 Estructura común

Todo prompt de escritor se compone de bloques. El orden importa para un 4B: lo obligatorio va primero y numerado.

| Bloque | Bajo | Medio | Alto | Contenido |
|---|---|---|---|---|
| R. Rol | sí | sí | sí | una frase |
| O1. PROTAGONISTA | sí | sí | sí | nombre propio, nombrado en las primeras 30 palabras, recurrente, toma decisiones; respeta el nombre de la idea |
| O2. GANCHO | sí | sí | sí | primera frase con pregunta, peligro o sorpresa; aperturas prohibidas; 8 a 22 palabras (en bajo solo la prohibición) |
| O3. ARCO | resumido | sí | sí | conflicto, apuestas, giro, clímax, cierre sin moraleja |
| O4. LONGITUD | sí | sí | sí | rango de palabras ya calculado por código (`{{palabras_min}}`, `{{palabras_max}}`, `{{palabras_objetivo}}`, `{{parrafos_aprox}}`) |
| O5. FIDELIDAD | sí | sí | sí | desarrollar los beats de la idea sin cambiar el final (regla #1 actual) |
| O6. FORMATO | sí | sí | sí | texto del narrador, corchetes para sonido, sin metatexto (reglas #3 y de sonido actuales) |
| E1. Plantilla de arco con reparto de palabras | no | lista | porcentajes | guía de estructura |
| E2. Detalle visual estable en la narración | no | sí | sí | rasgo visible del protagonista y lugar con luz, dichos de forma natural |
| E3. Plan previo (a-g) en el razonamiento | no | no | sí | solo con modelo thinking |
| E4. Oficio (mostrar, ritmo, cierre) | no | breve | completo | |
| E5. Autocomprobación | no | sí | sí | lista que el modelo verifica en silencio |
| E6. Reescritura | sí | sí | sí | tratar HALLAZGOS y FEEDBACK como tareas |
| S. Salida | A o B | A o B | A o B | A: JSON `text` + `story_memory`; B: solo texto (DECIDIDA) |

Mensaje de usuario (lo compone el código, igual en los tres): idea, `duracion_objetivo`, rango de palabras, `tono`, `restricciones`, `protagonista_sugerido` si la idea trae un nombre y, en reescritura, el guion anterior, los HALLAZGOS del validador y el FEEDBACK del crítico. Los 11 tonos y las 12 restricciones de [01 §2.5 y §2.6](../01-analisis-storyforge.md) siguen entrando como hoy.

Principio de diseño: los tres niveles comparten íntegros los bloques O1 a O6; solo cambian los E. Así el mínimo (protagonista nombrado, gancho, arco, longitud) se mantiene sea cual sea el esfuerzo.

### 2.2 Borradores completos

| Prompt | Archivo |
|---|---|
| Escritor, bajo | [escritor-bajo.md](prompts-guion/escritor-bajo.md) |
| Escritor, medio | [escritor-medio.md](prompts-guion/escritor-medio.md) |
| Escritor, alto | [escritor-alto.md](prompts-guion/escritor-alto.md) |
| Crítico (rúbrica de atractivo y protagonista) | [critico.md](prompts-guion/critico.md) |
| Extractor de memoria (arquitectura B) | [extractor-memoria.md](prompts-guion/extractor-memoria.md) |

Diseño del crítico: criterios discretos de 0 a 2 (gancho, protagonista, conflicto y apuestas, arco, cierre, desarrollo, ritmo y claridad) con cita del fragmento. El código calcula `score = 10 * suma ponderada / 20` y aplica los vetos; el `aprobado` del modelo se ignora (decisión heredada de StoryForge, [01 §3.1](../01-analisis-storyforge.md)). Una escala de tres valores por criterio resiste mejor la inflación de un 4B que un número libre de 0 a 10. El crítico recibe los DATOS MEDIDOS por el código (palabras, protagonista detectado) para no tener que contarlos. El umbral original de StoryForge era 8,0; los 7,0 y 7,5 de los modos bajo y medio son provisionales hasta calibrar con la rúbrica nueva (apartado 4.4).

## 3. Memoria enriquecida (apartado c)

### 3.1 Principio de compatibilidad

El esquema lógico «story_memory v2» es un superconjunto del actual: conserva `setting`, `cast` y `style` con la misma semántica (las consumen el segmentador y el sistema de escenas, incluido lo que prepare v7) y añade campos opcionales. Hay dos formas de almacenarlo:

- Opción 1: añadir los campos dentro de `StoryMemory` con `#[serde(default)]`. Lee proyectos v4 a v6, pero un binario v6 no puede leer una memoria v2 por `deny_unknown_fields`, y se toca la estructura que lee el sistema de escenas.
- Opción 2 (DECIDIDA): conservar `StoryMemory` exactamente como está y añadir `ScriptVersion.continuity: Option<StoryContinuity>` con los campos nuevos y su metadato. `ScriptVersion` no usa `deny_unknown_fields`, así que un binario anterior ignora el campo. Las superficies de lectura (MCP, HTTP) exponen una vista fusionada `story_memory` con `memory_schema: 2`. Ninguna línea de `SceneContext` cambia; el consumo de `continuity` por las escenas es un paso posterior, coordinado con el dueño de v7.

Reglas de unión entre ambas partes: `continuity.protagonist.name` DEBE coincidir (sin distinguir mayúsculas ni tildes) con una entrada de `cast`; los nombres de `continuity.characters` que aparezcan en `cast` DEBEN coincidir con ellos; `cast` sigue limitado a 4 y es el único portador de `symbol_id` y accesorios del catálogo.

### 3.2 Esquema JSON (vista lógica fusionada)

```json
{
  "memory_schema": 2,
  "setting": {"place": "Faro de la isla Norte", "era": "Actual", "backdrop": "Acantilado con faro blanco"},
  "cast": [{"name": "Marta", "symbol_id": "cuerpo", "anchor": "Gorra verde y linterna", "accessories": ["linterna"]}],
  "style": {"preset": "simple-eficaz", "palette": ["blanco", "marino"]},

  "protagonist": {
    "name": "Marta", "role": "Farera joven",
    "appearance": "Treinta años, trenza oscura, gorra verde, chaqueta amarilla",
    "personality": "Tenaz y callada", "goal": "Encender el faro antes de la tormenta",
    "flaw": "No pide ayuda", "distinguishing_features": ["gorra verde", "cicatriz en la ceja"],
    "inferred": false
  },
  "characters": [
    {"name": "Tomás", "role": "Pescador", "appearance": "Barba gris, gorro de lana",
     "personality": "Bromista", "relation": "Vecino de Marta", "distinguishing_features": ["pipa"], "inferred": true}
  ],
  "locations": [
    {"id": "l1", "name": "Faro", "kind": "principal", "description": "Torre blanca de piedra con linterna de cobre",
     "light": "Luz grisácea de tormenta", "time_of_day": "Atardecer", "weather": "Viento fuerte",
     "colors": ["blanco", "gris", "cobre"], "objects": ["escalera de caracol", "farol"], "inferred": true},
    {"id": "l2", "name": "Muelle", "kind": "secundaria", "description": "Madera mojada y barcas",
     "light": "", "time_of_day": "", "weather": "", "colors": [], "objects": [], "inferred": true}
  ],
  "recurring_props": [{"name": "Linterna", "description": "Linterna de latón con cristal roto", "owner": "Marta", "accessory_id": "linterna"}],
  "tone": "Tenso y esperanzador",
  "motifs": ["luz frente a la oscuridad", "ayuda aceptada"],

  "meta": {"text_sha256": "…", "depth": "estandar", "extractor": "qwen3:4b-instruct-2507-q4_K_M", "architecture": "B", "created_at": "2026-11-19T00:00:00Z"}
}
```

Las claves nuevas están en inglés y en snake_case, igual que `setting`, `cast` y `style`; `recurring_props` equivale al `props_recurrentes` del borrador del dueño. Los textos que genera el modelo son frases nominales en español.

### 3.3 Límites de tamaño

Presupuesto: el autor de escenas con un modelo 4B usa contexto 6144 u 8192 y el prompt detallado ronda las 4000 tokens ([16, ronda 2](../16-evaluacion-twil-local.md), [17](../17-ollama-latencia.md)); [17](../17-ollama-latencia.md) estima 3 caracteres por token en español. Por eso la memoria completa guardada se limita y, además, la «ficha por beat» que reciba el autor tiene un tope propio.

| Campo | Límite |
|---|---|
| `protagonist` | `name` 32 caracteres; `role` 60; `appearance` 160; `personality` 100; `goal` 100; `flaw` 80; `distinguishing_features` hasta 4 de 40 |
| `characters` | hasta 5; `name` 32; `role` 60; `appearance` 120; `personality` 80; `relation` 80; `distinguishing_features` hasta 3 de 40 |
| `cast` | hasta 4 (límite actual); `anchor` 160; 3 accesorios |
| `locations` | hasta 4 (1 `principal` y hasta 3 `secundaria`); `id` `l1` a `l4`; `name` 48; `description` 160; `light` 60; `time_of_day` 30; `weather` 30; `colors` hasta 4 de 20; `objects` hasta 5 de 30 |
| `recurring_props` | hasta 4; `name` 32; `description` 80; `owner` 32 |
| `tone` y `motifs` | `tone` 80; `motifs` hasta 4 de 40 |
| Total del JSON serializado | bajo 2000 caracteres; medio 4000; alto 6000 (≈ 700, 1300 y 2000 tokens) |
| Ficha por beat para el autor (derivada; nunca el JSON completo) | 1200 caracteres (≈ 400 tokens): protagonista resumido (≤ 260) si está en el beat, hasta 3 personajes presentes (≤ 200 c/u), la localización del beat (≤ 300), props relevantes (≤ 120), `tone` y 2 `motifs` (≤ 100) |

La ficha por beat es una función pura del dominio (`continuity.slice_for_beat`) que el sistema de escenas podrá llamar cuando decida usarla. Con 400 tokens de ficha, un prompt detallado de 4000 y 1024 de salida se alcanzan ~5400 tokens, dentro de 6144.

### 3.4 Reglas de validación (código, sin LLM)

- Estructurales: `deny_unknown_fields` en los tipos nuevos; textos obligatorios no vacíos tras recortar espacios; listas dentro de los límites; exactamente una localización `principal`; ids únicos; `memory_schema` = 2; `meta.text_sha256` igual al hash canónico del texto de la versión (apartado 4.3); `meta.depth` igual al pedido.
- Catálogo: `cast.symbol_id`, `accessories`, `recurring_props.accessory_id` y `style` siguen las validaciones actuales de `parse_script_draft`.
- Consistencia con el texto (apartado 4.2): cada nombre de personaje y de localización aparece en el texto; el protagonista es uno de los candidatos que el código detectó; `protagonist.name` está en `cast`; cada personaje de `characters` aparece; ningún nombre de `cast` es ajeno al texto.
- Profundidad: `basica` exige `protagonist` con `name`, `role`, `appearance` y `goal`, `cast` y `locations[0]` con `name` y `description`. `estandar` añade al menos un personaje con `appearance` (si el texto nombra otros) y `recurring_props` si hay un objeto que se repite. `profunda` añade `light`, `time_of_day`, `colors` y `objects` en la localización principal, y `tone`.
- Completitud medida: porcentaje de campos exigidos por la profundidad que quedan con texto útil (lo usa el plan empírico).

## 4. Comparación de arquitecturas (apartado d)

### 4.1 Las dos arquitecturas

- A (actual): una sola llamada del escritor devuelve `{"text","story_memory"}`; el crítico evalúa `text`; cada reescritura vuelve a producir texto y memoria.
- B: el escritor devuelve solo texto (la ruta `parse_script` ya existe); el crítico evalúa; al cerrar el bucle (versión aprobada o mejor candidata) un «extractor de memoria» instruct lee el texto fijo y devuelve la memoria. El extractor no devuelve ni modifica el texto.

### 4.2 Evaluación

| Criterio | A: una llamada | B: escritor, luego extractor |
|---|---|---|
| Calidad de la historia con 4B | Riesgo: el modelo escribe prosa dentro de una cadena JSON (comillas y saltos escapados) y comparte atención con un esquema grande, que crece con la memoria enriquecida. Hoy el parser descarta TODO el borrador si falla la memoria, así que un defecto de ficha obliga a regenerar la historia | La historia se escribe sin esquema, lo más cercano al uso natural del modelo. Un fallo de memoria no toca el texto |
| Riesgo de truncado | La salida del escritor sube con la memoria (~350 a 1500 tokens extra); el tope del harness ya cortó guiones en la ronda 1 | Salida del escritor más corta; el truncado se detecta con el validador de cierre (apartado 5) |
| Tiempo | La memoria se regenera en CADA ronda: +25, +60 o +105 s por llamada del escritor (estimación) | Una sola extracción al final (~32, ~70 o ~115 s) |
| Turno pesado y RAM (8 GiB) | Un modelo en el escritor | El extractor es instruct: en bajo no hay recarga; en medio el crítico ya deja cargado instruct; en alto hay una recarga única. Mismo turno que la etapa de guion |
| Consistencia memoria/texto | La memoria se escribe en el mismo acto que el texto; el modelo puede describir lo que pensaba escribir y no lo que escribió, sobre todo al reescribir (hoy se le pide «corrige lo que dejó de ocurrir») | Se extrae del texto final: coincide por construcción en nombres y lugares; los detalles inferidos se marcan `inferred` |
| Verificación en código | La misma, pero un fallo fuerza otra generación completa | La misma; un fallo reintenta solo el extractor, una vez, con los hallazgos, y luego degrada sin tocar la historia |
| El usuario edita la historia | La edición manual crea una versión sin memoria (comportamiento actual) y no hay forma de regenerarla sin reescribir el texto | Re-extracción natural al aprobar si el hash no coincide (apartado 4.3) |
| Complejidad de implementación | Menor (cambian prompts y validaciones) | Mayor: un rol nuevo, su parser y un caso de uso de re-extracción |
| Reutilización | n/a | Usa `parse_script` y el perfil fake actual para el texto plano |

### 4.3 Invalidación por hash y re-extracción

- Hash canónico `text_sha256`: SHA-256 del texto normalizado (NFC, fin de línea LF, espacios finales recortados, líneas en blanco consecutivas reducidas a una).
- La memoria guarda el hash del texto del que se extrajo. Si la versión se edita (nueva versión por `write_script` o edición del front), la nueva versión nace sin `continuity`.
- Al aprobar, o al empezar la segmentación, si `continuity` falta o su hash no coincide con el texto de la versión aprobada, el sistema marca `memory_stale` y ejecuta el extractor en un turno corto (instruct, ~30 a 115 s según profundidad, estimación). Un cambio solo de espacios o saltos de línea no altera el hash y no re-extrae.
- Si el perfil no tiene LLM (modo con un cliente MCP externo), la versión queda sin memoria enriquecida, como hoy, y el flujo sigue con `story_memory` v6 si existe.
- Un botón del front («Regenerar memoria») llama a un endpoint HTTP que repite el extractor sobre la versión visible sin modificar el texto.

### 4.4 Decisión: B (dos pasos), con la prueba empírica que queda

Decidido: B. Razones: separa la creatividad (texto libre) de la estructura (JSON); el fallo de memoria deja de costar una historia; la memoria se paga una vez en vez de una por ronda; encaja con el caso del usuario que edita; y el código puede verificarla contra un texto ya fijo. Su coste es un rol y un caso de uso nuevos y entre 30 y 115 s adicionales al final, parcialmente compensados por no generar memoria en cada reescritura. A no se implementa: los bloques «SOLO A» de los borradores de prompts se descartan al copiarlos al producto.

Prueba empírica restante (no ejecutada; se hace al implementar, paso 9, en una ventana de la Mac sin otros usos de Ollama). Como B está decidida, ya no se compara con A; se verifica que B cumple y se calibran los valores provisionales:

1. Material. 12 ideas fijas (4 de 30 s, 4 de 60 s, 4 de 120 s) con mezcla de tonos de [01 §2.5](../01-analisis-storyforge.md); 3 con protagonista nombrado en la idea, 3 sin él y 2 de trama plana. Mismo perfil y misma versión de Ollama, un modelo cargado a la vez, semilla fija si el adaptador la acepta, orden alternado, corridas con presión de memoria alta descartadas.
2. Brazos. (a) Bajo y medio con los prompts nuevos frente a los prompts actuales de producción (línea base, 12 ideas en bajo y 6 en medio), para comprobar que el cambio no empeora la historia. (b) Alto A frente a medio (6 ideas) para la regla de reconsiderar B del apartado 1; solo si falla esa regla se prueba la variante B del alto.
3. Métricas por corrida: puntaje del crítico por criterio y total; longitud frente a la banda (`palabras / objetivo`); protagonista presente según el validador; gancho por heurística; número de reescrituras y de reintentos del extractor; JSON válido del extractor en el primer intento; completitud de la memoria (campos exigidos por la profundidad con texto útil); consistencia (porcentaje de nombres y lugares de la memoria presentes en el texto, y contradicciones de atributos revisadas a mano en 6 muestras por esfuerzo); hash del texto idéntico antes y después de extraer; tiempo por etapa (escritor, crítico, extractor, recargas); tokens por segundo; presión de memoria y swap.
4. Evaluación humana ciega del dueño: gancho, protagonista y cierre de 1 a 5 en pares (nuevo frente a actual en bajo y medio; alto frente a medio).
5. Criterios de salida (con n pequeño no hay significación estadística; se decide por umbrales y se publican los datos por ítem): (i) el puntaje medio del crítico y la preferencia humana de los prompts nuevos no son peores que los actuales en más de 0,3 puntos y no bajan de 40 % de preferencia; (ii) al menos 90 % de las corridas dentro de la banda de palabras o con aviso (no error) tras las rondas; (iii) protagonista válido en al menos 95 %; (iv) completitud de la memoria de al menos 90 % de los campos exigidos y consistencia de al menos 95 % de nombres y lugares verificables; (v) el texto no cambia nunca al extraer; (vi) los tiempos medidos se contrastan con la tabla del apartado 1 y se corrige la tabla; (vii) alto sigue como A solo si supera al medio en +0,5 de puntaje del crítico y 60 % de preferencia ciega, si no se reconsidera B; (viii) se recalibran umbrales (7,0, 7,5 y 8,0), la banda de longitud y las heurísticas del apartado 5.
6. Reporte: tabla por ítem y por brazo en `bench/guion/` (carpeta nueva con el estilo de `bench/twil/`) más un resumen que cite cada cifra.

## 5. Validadores deterministas del guion (apartado e)

Módulo propuesto: `ferimenty-domain/src/logic/script_checks.rs`, funciones puras sin E/S. Resultado: `ScriptFindings { errors, warnings, measured }`. Los errores bloquean la aprobación automática (`run_all`) y se envían al escritor como HALLAZGOS antes de gastar una llamada del crítico (si hay errores, se reescribe sin evaluar; esa ronda cuenta contra el máximo de rondas). Los avisos pasan al crítico como DATOS MEDIDOS y se emiten como avisos del progreso. Todas las normalizaciones ignoran mayúsculas y tildes y usan límites de palabra.

| Validador | Regla | Gravedad |
|---|---|---|
| Longitud por banda | objetivo = `round(duracion_objetivo_seg * WORDS_PER_SECOND)`; fuera de [0,70; 1,30] del objetivo es error; entre 0,70 y 0,85 o entre 1,15 y 1,30 es aviso. Para duraciones de 15 s o menos, tolerancia absoluta de ±12 palabras. Al escritor se le da el rango ya calculado y la instrucción «recorta» o «desarrolla los beats» | error o aviso |
| Cierre no truncado | el último carácter útil es `.`, `?`, `!`, `…`, `»` o `"`, y el último párrafo tiene al menos 8 palabras | error `truncado` |
| Protagonista nombrado | detecta candidatos (palabras con mayúscula inicial en posición no inicial de frase, o repetidas al menos 3 veces aunque inicien frase; se unen nombres de dos palabras adyacentes; lista de exclusión de meses, días y arranques comunes); el protagonista es el de más apariciones; exige al menos 3 apariciones (2 si el texto tiene menos de 90 palabras), la primera entre las primeras 40 palabras (aviso entre 31 y 40) y una aparición en el último 25 % del texto (aviso si falta) | error `sin_protagonista_nombrado` |
| Nombres coherentes | dos candidatos con distancia de edición 1 y mismo prefijo de 3 letras («Marta» y «Martha») | aviso `nombre_variante` |
| Gancho | primera frase de 4 a 22 palabras (aviso hasta 30, error por encima); lista de aperturas prohibidas («había una vez», «érase una vez», «hoy vamos a», «esta es la historia de», «te voy a contar», «hola», «bienvenid», «en un lugar», «era una»); señal positiva (signo de interrogación, cifra o raíz de un léxico de tensión de unas 40 raíces: «miedo», «secreto», «desaparec», «último», «nadie», «mentira», «peligro»...) en las dos primeras frases | error si hay apertura prohibida; aviso si falta la señal positiva (heurística, no fiable) |
| Metatexto y formato | sin títulos, viñetas, markdown, «Nota:», «Revisión», «he cambiado» ni explicaciones tras el guion; los corchetes de sonido solo en su propia línea | error |
| Idioma | proporción de palabras funcionales del español superior a 25 % | aviso |
| Memoria (A y B) | apartado 3.4: nombres y lugares verificables en el texto, protagonista dentro de los candidatos, `protagonist.name` en `cast` | error del extractor (reintento) |

Los números (0,70, 0,85, 40 palabras, 22 palabras de gancho, 3 apariciones) son valores de partida y se calibran con las corridas del apartado 4.4. La longitud usa una sola constante, la del código (`WORDS_PER_SECOND`); al implementar se retira del prompt la cifra de 2,0 palabras por segundo y se pasa el rango calculado (pregunta al dueño en el apartado 8).

Aprobación: `script_approved(score, umbral)` pasa a `script_approved(score, umbral, &findings, &vetos)`. Al agotar las rondas, la mejor versión se escoge por (menos errores, mayor puntaje, más reciente).

Casos de prueba fijos: la muestra de 330 palabras para 30 s debe dar error de longitud; un guion que abre con «Había una vez» da error de gancho; un guion sin nombre propio da error de protagonista; «Marta» y «Martha» dan aviso; un guion que termina sin punto da error `truncado`.

## 6. Superficie de configuración y compatibilidad (apartado f)

### 6.1 Campo y mapeo

`ajustes.esfuerzo: Option<ScriptEffort>` con `low | medium | high`, serializado con `skip_serializing_if = "Option::is_none"`. El campo actual `modo_guion` (`fast | thinking`) se conserva.

- Esfuerzo efectivo de un proyecto = `esfuerzo` si existe; si no, `Fast` da `low` y `Thinking` da `medium`. Un proyecto guardado en v4 a v6 nunca tiene `esfuerzo`; sigue funcionando sin migrar datos. No hay cambio de esquema SQLite: el agregado se guarda como JSON.
- Si el cliente envía `esfuerzo`, el servidor escribe también `modo_guion` (`low` da `fast`; `medium` y `high` dan `thinking`) para que un binario anterior lo lea de forma coherente. Si el cliente envía ambos y no coinciden, gana `esfuerzo` y se emite el aviso `script_mode_ignored`.
- Cambio de comportamiento para proyectos `thinking` heredados: pasan a medio, donde el crítico es instruct (hoy es thinking) y se usan los prompts nuevos. Solo afecta a un guion que se vuelva a generar; los guiones ya generados no cambian. Se anota como diferencia en las notas del contrato.
- Valor por defecto de proyectos nuevos: `low`, decidido por el dueño (conserva la velocidad y el comportamiento por defecto actual).
- Rondas y umbral: `umbral_aprobacion_guion` y `max_iteraciones_guion` existentes se conservan. Al crear un proyecto con `esfuerzo`, si la petición no los trae, se rellenan con la política del modo (apartado 1) y se guardan en el proyecto. Los valores explícitos del cliente prevalecen. Los proyectos antiguos conservan los que ya tienen guardados.

### 6.2 Superficies

| Superficie | Cambio aditivo | Etiquetas para el usuario (español) |
|---|---|---|
| Front | En Nuevo proyecto, Ajustes avanzados, el selector «Modo del guion» pasa a «Esfuerzo del guion» con tres opciones y su tiempo estimado; las no disponibles se muestran desactivadas con el motivo | «Rápido: guion en pocos minutos»; «Equilibrado: razona antes de escribir, unos 8 minutos»; «A fondo: más razonamiento y más revisiones, unos 15 a 25 minutos». Ayuda: «Solo cambia cómo se escribe el guion; las imágenes se generan igual». Aviso: «Los tiempos dependen del equipo» |
| CLI | `ferimenty run --effort low\|medium\|high`; `--script-mode` queda como alias heredado (mapeo del apartado 6.1) | n/a |
| HTTP | `ajustes.esfuerzo` en `POST /api/proyectos` y en la edición del proyecto; las capacidades añaden `esfuerzos_disponibles`; nuevo `POST /api/proyectos/{id}/guion/memoria` (regenerar memoria, apartado 4.3) | n/a |
| MCP | `create_project.effort` (`low`, `medium`, `high`); `script_mode` se mantiene; `read_script` añade la vista fusionada con `memory_schema: 2` cuando existe `continuity`; las 24 herramientas se mantienen | n/a |
| Eventos | avisos nuevos: `script_length_out_of_band`, `script_no_protagonist`, `script_hook_weak`, `memory_inconsistent`, `memory_stale`, `memory_fallback`, `script_time_budget`, `script_mode_ignored` | n/a |

### 6.3 Perfil del adaptador

El perfil sigue declarando `thinking_model` y `thinking_budget_tokens` (este último se interpreta como el tope del modo medio). Tabla nueva opcional:

```toml
[llm.effort.low]
writer_model = "instruct"
critic_model = "instruct"

[llm.effort.medium]
writer_model = "thinking"
writer_thinking_tokens = 2048
critic_model = "instruct"

[llm.effort.high]
writer_model = "thinking"
writer_thinking_tokens = 4096
critic_model = "thinking"
critic_thinking_tokens = 1024
```

Sin la tabla se usan estos valores. Un perfil sin `thinking_model` devuelve `TOOL_MISSING` si se pide medio o alto (mismo contrato que v4) y `esfuerzos_disponibles` lo anuncia. El rol nuevo `LlmRole::MemoryExtractor` usa el modelo instruct (`planner_model`).

### 6.4 Contrato v8 propuesto, aditivo

| Elemento | Cambio |
|---|---|
| `CONTRACT_VERSION` | 8 (la numeración depende de que v7 llegue antes a `main`; el que llegue segundo toma el número siguiente) |
| Dominio | `ScriptEffort`; `ProjectSettings.esfuerzo`; `ScriptVersion.continuity` y `StoryContinuity`; `ScriptFindings`; `LlmRole::MemoryExtractor` |
| Persistencia | solo JSON con campos opcionales; sin migración |
| Compatibilidad de lectura | un binario v6 lee un proyecto v8 sin errores (ignora los campos nuevos); un binario v8 lee proyectos v4 a v6 |
| Colisiones con v7 | v7 toca `scenes.rs`, `SceneContext`, `SceneDirection` y los prompts de escenas; v8 no toca ninguno. Archivos compartidos probables: `ferimenty-ports/src/out.rs` (`LlmRole`), el adaptador Ollama (`model_for`), `ferimenty-domain/src/lib.rs` (`CONTRACT_VERSION`) y su prueba `contract_version_is_one`; se resuelven en el rebase posterior a v7 |

## 7. Plan de implementación (apartado g)

Condición previa: v7 integrado en `main`; se rebasa la rama de implementación sobre él. Los pasos son pequeños y cada uno cierra con pruebas y un criterio verificable.

| Paso | Cambio | Archivos propietarios | Pruebas | Criterio de salida |
|---|---|---|---|---|
| 1 | Tipos: `ScriptEffort`, `esfuerzo`, `StoryContinuity`, `ScriptFindings`, hash canónico | `ferimenty-domain/src/model/{project.rs,script.rs}`, `logic/hash.rs` (nuevo) | Unitarias: un JSON de proyecto v6 y otro de v4 se leen sin error; un proyecto v8 se lee con el esquema v6 simulado (campos ignorados); límites del apartado 3.3; el hash no cambia con solo espacios | `cargo test -p ferimenty-domain` verde y los JSON de ejemplo de v4 a v6 siguen deserializando idénticos |
| 2 | Validadores del apartado 5 | `ferimenty-domain/src/logic/script_checks.rs` y fixtures en `tests/` | Los 5 casos fijos del apartado 5 y textos de tonos distintos; los guiones de `bench/twil` no dan error espurio de protagonista salvo los que carecen de nombre propio | `cargo test -p ferimenty-domain script_checks` verde; falsos positivos revisados a mano |
| 3 | Política de esfuerzo, constante de ritmo única y perfil | `ferimenty-domain` (`EffortPolicy`: bajo 2 rondas y umbral 7,0, medio 3 y 7,5, alto 4 y 8,0; `esfuerzo` por defecto `low` en proyectos nuevos), `ferimenty-config/src/lib.rs`, `deploy/profiles/*.toml` | Mapeo `modo_guion` a esfuerzo; proyecto nuevo sin esfuerzo resuelve `low`; relleno de rondas y umbral al crear; un solo `WORDS_PER_SECOND` (2,7) y el rango `palabras_min`/`palabras_max` calculado a partir de él; perfil sin `thinking_model` devuelve `TOOL_MISSING` | pruebas de config verdes; `dev-mac.toml` carga con y sin la tabla nueva; ningún prompt contiene una cifra de palabras por segundo (comprobación por búsqueda en las pruebas del paso 4) |
| 4 | Prompts y compositor (solo variante B, texto plano) | copiar los borradores a `ferimenty-playbook/assets/prompts/` sin los bloques «SOLO A», reemplazar la regla #2 del `escritor.md` actual (que dice 2,0 palabras por segundo) por el rango calculado, y crear `ferimenty-app/src/script_prompts.rs` | no quedan `{{` ni «2.0 palabras»; el rango entregado coincide con `duracion * WORDS_PER_SECOND` en los tres esfuerzos; tamaño en caracteres dentro del presupuesto por modo | `cargo test -p ferimenty-app script_prompts` verde |
| 5 | Etapa de guion con política, validadores y crítico con criterios; el escritor devuelve solo texto | `ferimenty-app/src/stages/script.rs`; en `llm.rs` solo `critic_user`, `parse_critic` y funciones nuevas; `parse_script_draft` deja de exigir memoria en la ruta nueva (la ruta con JSON queda solo para proyectos y perfiles heredados) | Con `FakeLlm` por rol: el pre-gate reescribe sin llamar al crítico; el veto impide aprobar; la mejor versión se escoge por (errores, puntaje); un crítico antiguo con `score` sigue aceptado; el presupuesto de tiempo corta con aviso; crítico del alto con `Thinking::Budget` 1024 y del medio con `Thinking::Off` | `cargo test -p ferimenty-app script_` verde; el recorrido fake de `scripts/e2e.sh --profile fake` sigue igual |
| 6 | Extractor (B), re-extracción automática al aprobar, botón manual y rol nuevo | `ferimenty-ports/src/out.rs` (`LlmRole::MemoryExtractor`), `adapter-llm-ollama/src/lib.rs` (`model_for`), `app/src/stages/script.rs` (fin del bucle, mismo turno), caso de uso `refresh_memory` en `app/src/pipeline_svc.rs`, fake | Con fakes: extracción correcta a tres profundidades; un nombre ausente del texto provoca un reintento y luego degrada; el texto NO cambia (hash antes y después); una edición con otro hash dispara `memory_stale` y re-extracción automática al aprobar; solo espacios no la dispara; `refresh_memory` manual funciona sobre la versión visible; memoria mínima determinista si falla | pruebas verdes y el hash del texto es idéntico antes y después en todas |
| 7 | Superficies | `ferimenty-adapter-http`, `ferimenty-adapter-mcp`, `ferimenty/src/main.rs`, `front/` | Rutas y errores HTTP; el MCP sigue con 24 herramientas; mapeo en CLI; `node front/tests/contract.mjs`; capturas a 390, 1100 y 1280 px | `scripts/e2e.sh --profile fake --ui` verde; un proyecto v6 guardado abre y se exporta |
| 8 | Adaptador con mock de Ollama | `crates/ferimenty/tests/script_mode.rs` ampliado | Mock con los tres esfuerzos: en medio el crítico va al modelo instruct y el escritor al thinking con su tope; recargas esperadas; en alto el crítico usa thinking | prueba de integración verde |
| 9 | Prueba empírica restante con Qwen (ventana reservada) | `bench/guion/` (nuevo) con un arnés como el de `bench/twil/` | Plan del apartado 4.4: prompts nuevos frente a actuales, alto frente a medio, métricas de B, calibración de umbrales | resumen con cada cifra citada y criterios (i) a (viii) del apartado 4.4 evaluados; si falla (vii) se abre una decisión sobre la variante B del alto |
| 10 | Documentación y registro | nuevo `CAMBIO-N` con el número que corresponda, `docs/README.md`, `docs/continuidad.md` | n/a | enlaces comprobados y estado de verificación honesto |

Reglas: un solo agente por paso; los pasos 1 a 3 no dependen de v7 y pueden prepararse en paralelo porque tocan archivos distintos; el 5 y el 6 comparten `stages/script.rs`, así que van en serie. Los pasos 4 a 8 se prueban con fakes y mocks; solo el 9 usa un modelo real.

## 8. Riesgos

Riesgos:

1. El 4B puede no respetar la banda de palabras ni con el rango explícito; los validadores y el pre-gate lo corrigen a costa de rondas. Mitigación: calibrar la banda con el plan 4.4.
2. El crítico 4B es indulgente. La rúbrica discreta y los vetos reducen el riesgo; aun así los umbrales son provisionales.
3. El modo alto puede no mejorar la calidad y ser el más lento (~16 a 24 min en 60 s de video, estimación). Se comprueba con el plan antes de ofrecerlo como definitivo.
4. Recargas del modelo en el modo medio (3 a 5 por turno): sin medir. Si pesan, el crítico del medio pasa a thinking con tope corto (la misma lógica del alto).
5. Los detalles `inferred` de la memoria son invención del modelo (no contradicen el texto por regla del extractor, pero pueden chocar visualmente con las escenas). Se marcan para poder ignorarlos.
6. Colisión de numeración de contrato y de archivos con v7 (apartado 6.4).
7. Heurísticas de gancho y de protagonista con falsos positivos y negativos en español (nombres comunes con mayúscula, historias sin personaje humano); por eso el gancho solo avisa y el protagonista admite un nombre dado en la idea.
8. No hay medida de thinking en guiones sobre este hardware; todas las duraciones del apartado 1 son estimaciones.

## 9. Decisiones del dueño (2026-11-19)

Las preguntas abiertas de la primera versión de este documento quedan resueltas así. Las cuatro primeras las fijó el dueño; las demás son los valores por defecto que adoptó la coordinación en su nombre.

| # | Decisión | Efecto en el diseño |
|---|---|---|
| 1 | Modo alto = variante A: escritor thinking con tope 4096, crítico thinking con tope 1024, 4 rondas y memoria profunda. Si la prueba no muestra +0,5 de puntaje del crítico sobre el medio y 60 % de preferencia ciega, se reconsidera la variante B | Apartados 1 y 4.4; criterio (vii) del paso 9 |
| 2 | Memoria = arquitectura B: el escritor entrega solo texto y un extractor instruct lee el texto fijo sin modificarlo | Apartado 4; pasos 4 a 6; se descartan los bloques «SOLO A» de los prompts |
| 3 | Esfuerzo por defecto de los proyectos nuevos = bajo | Apartado 6.1; paso 3 |
| 4 | Ritmo = 2,7 palabras por segundo, una sola constante; el prompt del escritor recibe el rango calculado de palabras y no la cifra | Apartado 5; pasos 3 y 4 |
| 5 | La re-extracción de memoria es automática al aprobar una edición del texto y hay botón manual | Apartado 4.3; paso 6 y 7 |
| 6 | Memoria enriquecida en el campo hermano `ScriptVersion.continuity` | Apartado 3.1 |
| 7 | Contrato v8, numerado después del v7 del otro agente | Apartado 6.4 |
| 8 | Umbrales provisionales 7,0, 7,5 y 8,0, con crítico thinking en el alto | Apartado 1; el paso 9 los recalibra |

Sigue abierto, por ser una decisión de producto menor sin valor por defecto fijado: si el usuario puede editar la memoria enriquecida en el front o solo regenerarla. Hasta decidirlo, solo se regenera.
