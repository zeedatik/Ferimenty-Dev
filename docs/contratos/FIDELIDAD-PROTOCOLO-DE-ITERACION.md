# Protocolo de iteración: ayudar a cualquier LLM local a dibujar lo que se narra

Estado: **vivo**. Escrito el 2026-12-02. Define cómo iterar de forma disciplinada sobre el problema central del producto: que las imágenes generadas con código sean fieles a la narración **incluso para sujetos, objetos y escenarios que el modelo local no ha visto**, y que lo logren con **cualquier** LLM local, no solo con Qwen3-4B. Complementa la [guía de retoma](FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md), el [diseño de estilos y entidades](ESTILOS-Y-ENTIDADES.md) y el [contrato de fidelidad](ESCENAS-FIDELIDAD.md).

> Honestidad: las cifras de este documento son de **una corrida por caso** en una Mac M1 de 8 GB con Qwen3-4B instruct, y la valoración visual es **humana y subjetiva** (hojas de contacto miradas a mano). Sirven para fijar la línea base y la dirección, no como tasas.

## 1. Meta y definición de «hecho»

Un plano es **fiel** cuando un espectador que ve la imagen sin oír la narración identifica: (1) el **sujeto principal** (lo que la narración dice que es el protagonista de la acción, sea persona, animal, máquina u objeto), (2) la **acción o estado** que se narra, (3) los **objetos clave** y (4) el **lugar**; y no ve nada que contradiga o que no tenga relación. Un plano que no puede ser fiel debe **decirlo** (marcador honesto) en lugar de rellenar.

Criterio de salida del programa de iteración (a calibrar con el dueño): en un conjunto de casos **nuevos** (no usados para ajustar), al menos X % de planos con sujeto presente y 0 % de planos vacíos o con iconos sin relación, repetido en **al menos tres corridas** y con **al menos dos modelos locales** distintos.

## 2. Línea base (2026-12-01, árbol de trabajo con los cambios de Codex sin commitear)

Entorno: macOS arm64, Qwen3-4B instruct (`qwen3:4b-instruct-2507-q4_K_M`), Ollama nativo, Brave 158, binario `.target-dibujo/debug/ferimenty`. Evidencia local: `pruebas/verificacion-inedita/` (`hoja-simple.png`, `hoja-stickman.png`, `hoja-ideas.png`) y `pruebas/ideas-a-imagen/run-w522p3_n/`.

**A. Escenas sueltas con reparto fijo del arnés** (`bench/fidelidad/fixtures/inedito-escenas.json`; limitación: la memoria solo ofrece cinco personajes, así que no puede aparecer un sujeto nuevo). Resultado igual con `simple-eficaz` y con `trazo-stickman`.

| Caso | Sujeto presente | Observación |
|---|---|---|
| V01 pulpo que toca el piano | no | persona y un icono de teclas |
| V02 astronauta repara un satélite | no | persona triste, satélite diminuto, llave en vez de llave inglesa |
| V03 abuela teje con nieve | no | persona joven y un icono de nube con nieve; sin bufanda ni tejido |
| V04 faro guía una barca | parcial | icono tipo faro; sin barca ni tormenta; persona pequeña ajena |
| V05 robot barista | no | personas y una copa; sin robot ni café |
| V06 telescopio y cometa | **sí** | única escena reconocible |

**B. Recorrido completo desde la idea** (`scripts/e2e-ideas-inedito.py`, fixtures `ideas-ineditas.json`; solo se ejecutaron `pulpo`, `robot` y `astronauta`; `abuela`, `faro` y `desierto` están sin medir). Voz del sistema, esfuerzo `low`, tres planos por idea.

| Plano | Sujeto presente | Observación |
|---|---|---|
| pulpo b01 a b03 | **no** (0 de 3) | siempre la misma mujer; iconos hoja, teclas, pulmones, interrogación, teclado |
| robot b01 | sí (parcial) | taza de café y corazón de espuma correctos |
| robot b02 | no | un hombre con copa y un dibujo local minúsculo; no se lee como robot |
| robot b03 | no | hombre enojado y una hoja sin relación |
| astronauta b01 | no | persona con chaqueta y una llave rosa |
| astronauta b02 | **no (cuadro casi vacío)** | solo el título |
| astronauta b03 | parcial | persona, planeta con anillo (no es la Tierra) y flecha |

Lectura: el sistema **detecta** el hueco (`catalog_gap`, `local_drawing_unavailable`) pero igualmente sustituye el sujeto por una persona, rellena con iconos de recuperación léxica sin relación o deja el cuadro vacío.

## 3. Taxonomía de fallos observados (usa estos códigos al registrar resultados)

| Código | Fallo | Ejemplo observado |
|---|---|---|
| F1 | **Sustitución del sujeto**: el sujeto no humano se reemplaza por una persona | pulpo, robot, astronauta → persona |
| F2 | **Icono sin relación** por recuperación léxica o alias débil | hoja, pulmones y «?» en la escena del pulpo; «cuenta» → calculadora |
| F3 | **Cuadro vacío o casi vacío** | astronauta b02 |
| F4 | **Dibujo local diminuto o ilegible** (existe pero no se lee) | robot b02; cítara y nautilo en las pruebas de Codex |
| F5 | **Objeto equivocado de la misma categoría** | llave en lugar de llave inglesa; copa en lugar de café |
| F6 | **Atributo ignorado** (color, cantidad, estado) | pluma azul dibujada amarilla (corregido luego en un caso) |
| F7 | **Acción no representada** (solo el objeto, sin acción) | «toca el piano» solo muestra teclas |
| F8 | **Elemento narrado sustituido por uno parecido pero erróneo** | Tierra por Saturno; huella por pata |
| F9 | **Texto del plano con errores o repetido** | `DBL`, `EXPOSE FOTOS`, rótulo repetido |
| F10 | **Desenlace o estado final no mostrado** | planos con la acción principal sin mostrar |

## 4. Conjuntos de casos y reglas anti-sobreajuste

| Conjunto | Dónde | Uso |
|---|---|---|
| **Comprobación nueva** | `bench/fidelidad/fixtures/ideas-ineditas.json` (6 ideas) y `inedito-escenas.json` (6 escenas) | **No ajustar prompts mirándolos.** Miden generalización. Cuando se hayan usado para decidir un cambio, pasan a regresión y se crea un conjunto nuevo. |
| **Regresión** | fixtures de Codex (`dibujo-local.json`, `dibujo-libre.json`, `encuadres-nuevos.json`, `editorial-inedita.json`, `profundidad-y-fantasia.json`, `elipsis.json`, `proporciones.json`…), `narraciones.json` (10) y `narraciones-heldout.json` (12) | Evitan romper lo que ya funciona. **No miden generalización** (el diseño se hizo sobre ellas). |
| **Rotación** | un conjunto nuevo de 6 a 12 casos cada vez que se «quema» el anterior | Temas distintos (animales raros, máquinas, oficios, fenómenos naturales, objetos históricos, escenas con 2 o 3 entidades nuevas, un dato numérico, un diálogo). |

Reglas: escribe los casos **antes** de tocar el sistema; no los edites después de verlos; anota en cada resultado qué conjunto era; un cambio que mejora la regresión pero no la comprobación nueva no cuenta como mejora de generalización.

## 5. Métricas

**Automáticas (en código, baratas y repetibles)** — a implementar si aún no existen:

1. `subject_present`: la entidad principal de la memoria o de `visual_action.subject` aparece en la spec (personaje, atuendo, prop, símbolo o dibujo local) con tamaño mínimo.
2. `irrelevant_icon_rate`: iconos cuya glosa no coincide con ningún sustantivo, verbo ni sinónimo aceptado de la narración del plano.
3. `empty_frame_rate`: planos sin personaje, sin prop y sin dibujo (más allá del título).
4. `gap_rate`: planos con `catalog_gap`; `drawing_unavailable_rate`: planos con `local_drawing_unavailable`.
5. `fallback_honest`: cuando hay hueco, existe un marcador visible con el nombre del sujeto (no una persona ni un icono ajeno).
6. Tiempo, tokens y llamadas por plano (los contadores del arnés `run_fidelidad.py` salen en 0 con el proxy actual: arréglalo o usa los de `server.log`).

**Humanas (rúbrica de 0 a 2 por plano, ciega)**: sujeto, acción, objeto clave, lugar, ausencia de elementos ajenos; más una nota con el código de fallo (sección 3). Dos evaluadores o el mismo en dos tandas separadas; la hoja de contacto se presenta **sin etiquetas** del modelo o versión.

## 6. Ciclo de iteración (una sola variable por vuelta)

1. **Línea base**: ≥3 corridas de la comprobación nueva con el árbol limpio; registra métricas y hojas.
2. **Elige un código de fallo** (empieza por F1, F2 y F3: los que más rompen el sentido).
3. **Hipótesis y cambio mínimo** (un solo cambio; ver el catálogo de intervenciones en la sección 8).
4. **Repite** las mismas corridas; compara con la línea base y con la regresión.
5. **Revisión visual ciega** de las hojas; rellena la rúbrica.
6. **Decide**: conservar, ajustar o revertir. Si no mejora el código de fallo elegido, se revierte aunque «parezca mejor».
7. **Registra** en `docs/continuidad.md`: decisión, resultado, comando, entorno, evidencia y pendientes (obligatorio por `AGENTS.md`).
8. **Regresión + seguridad**: `cargo test`, `scripts/check-security.sh`, `python3 -I scripts/check-doc-links.py` y los conjuntos de regresión.

## 7. Independiente del modelo (cualquier LLM local)

- **Niveles de capacidad** (el sistema debe degradar con gracia): nivel 0, marcador honesto con el nombre del sujeto; nivel 1, plantillas paramétricas por clase elegidas por el LLM con salida cerrada (en la prueba de viabilidad, 41 de 42 entidades reconocibles con 35 tokens por entidad); nivel 2, dibujo libre por capas o SVG saneado (inestable con un 4B); nivel 3, un LLM mayor o el modo anfitrión.
- **Matriz de modelos**: ejecuta la comprobación nueva con al menos dos modelos (por ejemplo Qwen3-4B instruct y otro de familia distinta, o uno mayor si cabe en memoria), registrando el *digest* de Ollama, la cuantización y el contexto. Hay ajustes por rol (`[llm].scene_model`, `[llm].illustration_model`): úsalos para aislar el rol que se prueba.
- **Evita trucos de prompt específicos de Qwen**; prefiere restricciones estructurales (esquemas cerrados, enumeraciones, validadores en código), que sirven con cualquier modelo.
- **Memoria**: un solo modelo cargado a la vez y un destino de compilación propio (`CARGO_TARGET_DIR`).

## 8. Catálogo de intervenciones, ordenado por impacto esperado

(Hipótesis a probar con el ciclo de la sección 6; ninguna está medida todavía.)

1. **Respaldo honesto** (F1, F2, F3, F5): si el sujeto no se puede dibujar, mostrar un marcador con su nombre (silueta con rótulo o tarjeta tipográfica) y marcar el plano como «requiere atención» en el editor. **Nunca** sustituirlo por una persona ni por un icono de otra cosa; nunca dejar el cuadro vacío.
2. **Sujeto primero**: obligar al director a emitir un campo `subject` (id de entidad y tipo) antes del resto y validar en código que la spec contiene un elemento que lo represente; si no, un reintento con retroalimentación y después el respaldo honesto.
3. **Umbral de recuperación de iconos con coincidencia por término principal** (F2): rechazar un icono si su término principal no aparece en la narración o en la memoria; nada de alias genéricos.
4. **Entidades de la memoria con descripción visual estructurada** (plan E4b, E4c y E5 de `ESTILOS-Y-ENTIDADES.md`), de modo que el pulpo o el robot existan como entidad antes de las escenas.
5. **Plantillas paramétricas por clase** (E4): animal cuadrúpedo, ave, pez y cefalópodo, vehículo terrestre, aéreo y acuático, máquina, edificio, mueble, herramienta; el LLM elige clase y rasgos y el código dibuja.
6. **Decodificación restringida con JSON Schema** (Ollama `format`) en director, autor y dibujante: JSON válido por construcción y campos de enumeración.
7. **Mejor de N con puntuador en código**: generar 2 o 3 candidatos de dirección y elegir el que más cobertura y sujeto tenga (se acepta más tiempo: la calidad va antes que la velocidad).
8. **Guardia contra el cuadro vacío** y el dibujo diminuto (F3, F4): tamaño mínimo y reescalado determinista.
9. **Más de un dibujo por plano** (hoy uno) cuando la narración nombra dos sujetos nuevos.
10. **Ajuste fino** del director y el segmentador (ver guía de retoma §8) solo cuando 1 a 6 estén medidos y quede una brecha frente al techo con un modelo mayor.

## 9. Cómo reproducir la línea base

```sh
# escenas sueltas con reparto fijo (limitación documentada)
FIDELIDAD_SET=heldout python3 -u bench/fidelidad/run_fidelidad.py \
  --bin ./.target-dibujo/debug/ferimenty --out pruebas/verificacion-inedita/simple \
  --narraciones bench/fidelidad/fixtures/inedito-escenas.json --ids V01,V02,V03,V04,V05,V06
# añade --preset trazo-stickman para el otro estilo

# recorrido completo desde la idea (guion, memoria, segmentación, voz del sistema, imágenes)
FERIMENTY_PRUEBA_IDEAS=1 FERIMENTY_PRUEBA_ESFUERZO=low \
FERIMENTY_PRUEBA_PERFIL=pruebas/ideas-a-imagen/dev-mac-say.toml \
FERIMENTY_PRUEBA_BIN=.target-dibujo/debug/ferimenty \
python3 -u scripts/e2e-ideas-inedito.py        # FERIMENTY_PRUEBA_CASO=pulpo para uno solo
```

Antes: `CARGO_TARGET_DIR=$PWD/.target-dibujo cargo build -j2 --locked -p ferimenty`, Ollama sin ningún modelo cargado (`ollama ps`) y nada compilando durante la medición. Un recorrido de tres ideas tarda unos 20 a 30 minutos en esta Mac.

## 10. Estado de lo que ya existe (para no repetirlo)

Codex y las ramas anteriores dejaron: dibujo local de elementos fuera del catálogo por capas (hasta 24; un dibujo por plano; `@dibujo` fuerza el modo libre), `SceneIllustrator` como rol aparte, recetas por familia (perfil animal, bocina sobre base, frente de electrodoméstico), geometría de recorridos y obstáculos, dos tomas de un cambio de estado, presets (`simple-eficaz`, `trazo-stickman`, `pixel-retro`, `hud-oscuro`, `flat-night`…), prioridad del elemento que cuenta el plano y reglas de pertenencia de fondo. Sus entradas con comandos y evidencia están en [continuidad](../continuidad.md) (secciones del 26 al 29 de noviembre). Todo eso se diseñó y verificó sobre sus propios casos; **la generalización a sujetos nuevos es el hueco que este protocolo mide.**

## 11. Registro de iteraciones

Añade aquí una fila por vuelta del ciclo (fecha, código de fallo atacado, cambio, conjunto, métricas antes y después, decisión, enlace a la entrada de continuidad).

| Fecha | Fallo | Cambio | Conjunto | Antes | Después | Decisión |
|---|---|---|---|---|---|---|
| 2026-12-01 | F1 a F10 | (línea base, sin cambio) | comprobación nueva | — | 1 de 6 escenas y 1 de 9 planos con sujeto presente y fiel; 1 plano vacío | punto de partida |
| 2026-12-03 | F3, F4 y repetición | B1, métricas sobre PNG | 9 capturas históricas de tres ideas | Hoja histórica con sustituciones y cuadro vacío | 0 pares dHash/RGB a distancia menor de 0,08; novedad mínima 0,1875; área y vacío requieren referencias | Instrumentación sin cambios de render. Calibración pendiente. [Continuidad](../continuidad.md#agente-b--b1--métricas-de-imagen) |
| 2026-12-05 | Repetición y fallos previos a captura | F0.6, línea base | 12 ideas congeladas, 3 repeticiones por modelo, Qwen3-4B y Llama 3.2 3B | Binario de `771136e` | 265 de 276 PNG, 3 fallos en 72 casos, 4 pares casi idénticos, novedad mínima 0,05036 | Referencia para B3; puntuación ciega y área del sujeto pendientes. [Continuidad](../continuidad.md#agente-b--f06--cierre-de-la-línea-base-2026-12-05) |
| 2026-12-05 | Pérdida de información (FI) | A2 y A3, línea base de información sin cambiar comportamiento | 12 ideas congeladas, 3 repeticiones por modelo (6 informes) y 3 casos con traza real, Qwen3-4B y Llama 3.2 3B | — | Hechos de la narración que sobreviven (Qwen / Llama, rango de 3 repeticiones): concepto 0,20–0,30 / 0,26–0,33, dirección 0,75–0,78 / 0,44–0,54, spec 0,43–0,49 / 0,32–0,34; idea→guion 0,78–0,85 / 0,80–0,90; `subject_present` 0,51 / 0,56–0,64; entrada real del director ≈ 5 050 tokens (65 % de `num_ctx`) frente a ≈ 2 100 de presupuesto | punto de partida de FI.2; ver [auditoría](FIDELIDAD-AUDITORIA-PROMPTS.md) |
| 2026-12-06 | Repetición de planos | B4, solo `FERIMENTY_SCENE_REPEAT_GUARD=1` | F0.7, 24 planos del T4 con Qwen y Chromium | 2 pares casi idénticos, novedad mínima 0,1094, 36 min 20 s | 0 pares, novedad mínima 0,1250, 60 min 41 s, 17 reintentos y ninguna recaptura ganadora | Una pareja de corridas. Bandera apagada por defecto; falta contraste S1 y evidencia real de recaptura ganadora. [Continuidad](../continuidad.md#agente-b--resultado-de-b4-en-t4-2026-12-06) |
