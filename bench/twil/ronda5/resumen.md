# Ronda 5: esfuerzo del guion (bajo, medio, alto) y memoria en dos pasos

Fecha 19 y 20-nov-2026. Mac M1 de 8 GB, Ollama con `qwen3:4b-instruct-2507-q4_K_M` (bajo; crítico y extractor de todos los esfuerzos) y `qwen3:4b-thinking-2507-q4_K_M` (escritor de medio y alto, crítico del alto), `num_ctx` 8192, un modelo cargado a la vez, Docker cerrado, `ollama ps` vacío antes y después de cada corrida. Arnés: `crates/ferimenty/examples/bench_guion.rs` (la etapa `guion` real con Ollama real; el resto simulado, repositorio en memoria). Duración objetivo de las cuatro ideas: 60 s (banda 138-186 palabras, objetivo 162). Datos crudos en `resultados/*.jsonl` (texto final, versiones, llamadas con tiempos y tokens, avisos). Tablas con `resumen.py`.

## Muestra y método

- Prueba (n = 4 por esfuerzo, mismas ideas): `t1_pizza` (fácil, comedia), `t2_planta` (media, romance), `t3_mina` (difícil, suspenso, sin nombre en la idea), `t4_factura` (trama plana, crimen). `ideas.json`.
- Ajuste de prompts y validadores con OTRAS dos ideas (`ideas_ajuste.json`: `a1_tren`, fantasía; `a2_juicio`, drama), cuatro pasadas de bajo y una de medio (`ajuste_*.jsonl`). Las ideas de prueba no se usaron para ajustar; los prompts quedaron congelados antes de correrlas. Aun así los validadores y prompts se afinaron con muestras de n = 2, y el ruido de muestreo (temperatura 0,8) es grande: una misma idea dio 123 y 178 palabras en pasadas con el mismo prompt.
- Alto: UNA corrida de humo (`t1_pizza`), con tope de 30 min (no se superó).
- Un evaluador (código), sin evaluación humana ciega.

## Resultados [MEDIDO]

| Idea | Esfuerzo | Estado | Tiempo (s) | Rondas | Puntaje | Palabras (banda) | En banda | Protagonista | Gancho | Memoria compl. | Memoria consist. | Extractor (intentos) | tok/s |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| t1_pizza | low | Succeeded | 129 | 1 | 10.0 | 140 (138-186) | si | Hugo ok | ok | 1.00 | 1.00 | 1 | 6.7 |
| t2_planta | low | Succeeded | 163 | 2 | 9.2 | 195 (138-186) | no | - FALTA | no | 1.00 | 1.00 | 1 | 6.8 |
| t3_mina | low | Succeeded | 125 | 1 | 10.0 | 204 (138-186) | no | Lorena ok | no | 1.00 | 1.00 | 1 | 7.3 |
| t4_factura | low | Succeeded | 87 | 1 | 10.0 | 148 (138-186) | si | Ana ok | ok | 1.00 | 1.00 | 1 | 8.9 |
| t1_pizza | medium | Succeeded | 521 | 2 | 10.0 | 124 (138-186) | no | Hugo ok | ok | 1.00 | 1.00 | 1 | 10.0 |
| t2_planta | medium | Succeeded | 736 | 3 | 10.0 | 122 (138-186) | no | Ana ok | ok | 1.00 | 1.00 | 1 | 10.3 |
| t3_mina | medium | Succeeded | 455 | 2 | 10.0 | 115 (138-186) | no | Elena ok | no | 1.00 | 1.00 | 1 | 11.4 |
| t4_factura | medium | Succeeded | 369 | 2 | 10.0 | 123 (138-186) | no | Marta ok | ok | 1.00 | 1.00 | 1 | 14.2 |

**low** (n=4): tiempo medio 126 s (escritor 50, crítico 41, extractor 34); puntaje 9.8; en banda 2/4; dentro de banda dura 4/4; protagonista 3/4; gancho 2/4; memoria presente 4/4; completitud 1.00; consistencia 1.00; rondas medias 1.2; tok/s 7.4

**medium** (n=4): tiempo medio 520 s (escritor 453, crítico 27, extractor 40); puntaje 10.0; en banda 0/4; dentro de banda dura 4/4; protagonista 4/4; gancho 3/4; memoria presente 4/4; completitud 1.00; consistencia 1.00; rondas medias 2.2; tok/s 11.5

Alto (humo, n = 1):

| Idea | Esfuerzo | Estado | Tiempo (s) | Rondas | Puntaje | Palabras (banda) | En banda | Protagonista | Gancho | Memoria compl. | Memoria consist. | Extractor (intentos) | tok/s |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| t1_pizza | high | Succeeded | 843 | 1 | 10.0 | 154 (138-186) | si | Hugo ok | ok | 0.92 | 1.00 | 2 | 7.8 |

**high** (n=1): tiempo medio 843 s (escritor 662, crítico 106, extractor 75); puntaje 10.0; en banda 1/1; dentro de banda dura 1/1; protagonista 1/1; gancho 1/1; memoria presente 1/1; completitud 0.92; consistencia 1.00; rondas medias 1.0; tok/s 7.8

Notas por esfuerzo: el escritor del medio razona hasta el tope (2048 tokens) en todas las llamadas (aviso `thinking_budget_reached`) y completa con el mismo modelo; el alto además razona en el crítico (106 s de crítico). Memoria alta: 11 de 12 campos exigidos (faltó uno de la localización).

## Comparación de arquitectura de memoria (solo bajo, n = 4, `resultados/prueba_arquitectura_A.jsonl`)

Brazo A = una sola llamada instruct que devuelve `{text, memory}` (ficha básica), sin crítico; brazo B = escritor de solo texto + extractor (primera ronda de las corridas de bajo).

| | A (una llamada) | B (dos pasos) |
|---|---|---|
| Tiempo de la primera ronda (escritor + memoria) | 17-33 s (media 27 s) | escritor 31-46 s + extractor 24-42 s (media 73 s) |
| JSON válido | 4/4 | 4/4 (el extractor reintentó en las pasadas de ajuste, no en la prueba final) |
| Protagonista nombrado (validador) | 2/4 | 3/4 de la versión final (tras reescritura) |
| En banda de palabras | 2/4 | 2/4 |
| Ficha completa (6 campos) | 3/4 (una ficha con 3/6) | 4/4 |
| Nombres/lugares de la ficha presentes en el texto | 10/12 | 100 % (verificado y reparado en código) |
| Texto truncado | 1/4 | 0/4 |

Lectura: A es más barato por ronda (el extractor de B cuesta 24-42 s, una vez), pero en estas cuatro corridas escribió peor la historia (protagonista ausente en 2/4, un texto truncado) y su ficha quedó menos completa; con A un fallo de ficha obliga a reescribir toda la historia. Con n = 4 y sin crítico en A no hay significación; se mantiene B por decisión del dueño y porque no empeora la historia.

## Veredicto honesto

- Funciona de punta a punta: bajo termina en 87-163 s (media 126 s), medio en 369-736 s (media 520 s ~ 8,7 min, cerca de la estimación de 8 min), alto en 843 s (14 min, dentro de los 16-24 min estimados; una sola corrida).
- Longitud: bajo cae en la banda 2/4 (dos pasadas largas: 195 y 204) y medio 0/4: sus guiones salen cortos (115-124 palabras, 75 % del objetivo) aunque todos dentro de la banda dura (113-211). Los avisos `script_length_out_of_band` no bloquean. Los prompts piden mínimo y no bastó: un 4B no cuenta palabras.
- Protagonista: 3/4 en bajo y 4/4 en medio. El fallo de bajo (t2) es el validador que no ve un nombre que solo aparece al inicio de frase; es heurística (falsos negativos y positivos posibles).
- Gancho (heurística): 2/4 bajo, 3/4 medio, normalmente por primera frase de más de 22 palabras; solo avisa.
- Crítico: puntaje medio 9,8 (bajo) y 10,0 (medio y alto): el crítico 4B sigue indulgente aunque la rúbrica es discreta. No discrimina entre bajo y medio: NO se puede afirmar que medio o alto mejoren la historia con el puntaje; no hay preferencia humana medida. El criterio (vii) del diseño (alto supera a medio en +0,5 y 60 % de preferencia) NO se evaluó (n = 1 en alto).
- Memoria: completa (1,00) y consistente (1,00) en las 8 corridas de bajo y medio, con un solo intento del extractor en la prueba final; 0,92 en alto. Consistencia 1,00 está garantizada por construcción (el código retira lo no verificable y degrada si falla el protagonista); no es una medida de contradicciones de atributos (no revisadas a mano).
- El texto no cambió nunca al extraer (hash idéntico en las 9 corridas con memoria).
- Tiempo: generación 6,7-14,2 tok/s según la carga del equipo (las pasadas varían ±30 % con la presión de memoria).

## Cambios que salieron de la medición

Retirados o relajados tras las pasadas de ajuste: `corchetes_en_linea` y la primera frase larga pasan de error a aviso (provocaban reescrituras caras de 200 s en medio que empeoraban la historia); el protagonista pasa a ser el nombre con suficientes menciones que se presenta primero, no el más repetido; esquema del extractor reducido por profundidad (el esquema completo hacía que el 4B desbordara el tope de 600 tokens y reintentara: 357 a 600 tokens por intento, 2 intentos en 3 de 4 pasadas de bajo); tope de salida del extractor 800 (bajo) y 1400 (medio) en vez de 600 y 1200; recorte de la rúbrica del crítico (`exigente, un 2 es excepcional`).

## Límites

n = 4 por esfuerzo (n = 1 en alto), una sola pasada por idea, ruido de muestreo alto, un evaluador, sin preferencia humana ciega, sin línea base con los prompts anteriores (no se comparó con el `escritor.md` retirado), umbrales (7,0, 7,5, 8,0) sin recalibrar porque el crítico puntúa casi siempre 10, banda de longitud y heurísticas sin calibrar con más datos, arquitectura A aproximada (sin crítico ni reescrituras).
