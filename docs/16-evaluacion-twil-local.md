# Evaluación local de TwIL-8B en la Mac del dueño

Fecha: 18 de noviembre de 2026. Alcance: **evaluación local y personal del dueño**. TwIL-8B se distribuye bajo la *webAI Non-Commercial License 1.0*: no se usa en producción de Ferimenty ni se publican estos resultados. Etiquetas: **[MEDIDO]** = medido en esta sesión con los scripts de `bench/twil/`; **[PREVIO, trinity]** = medido antes por el dueño en el proyecto `trinity`; **[INFERIDO]** = cálculo a partir de lo medido, no una medición.

## 1. Entorno exacto

- MacBook Air M1, 8 GiB de memoria unificada, macOS (Darwin 25.6.0), con corriente. Docker Desktop cerrado y Brave sin abrir durante la medición; seguían abiertos Orca, Terminal y otras sesiones del dueño (no se cerraron).
- TwIL-8B: `TwIL-8B.i1-IQ4_XS.gguf` (cuantización IQ4_XS con matriz de importancia, `mradermacher/TwIL-8B-i1-GGUF`), 4 820 288 448 bytes, SHA-256 `b3e5ce05…af4690` según `trinity/models/manifest.json`. **Se usó en sitio, en solo lectura**, desde `/Users/luisran/Documents/trinity/models/twil-iq4xs/`; no se descargó nada ni se hizo `ollama create` (no se duplicó en `~/.ollama`). Existe además una variante abliterated/uncensored (`twil-abl-iq4xs`, predeterminada en trinity); **no se evaluó**, solo la estándar. No se usó el GGUF oficial Q4_K_M de 5,35 GB (ver `trinity/models/README.md`: no cabe de forma útil en 8 GiB).
- Runtime de TwIL: `llama-server` de Homebrew (versión 1.0.0, build 12359, commit b1b770d90), con la receta medida por trinity (V4.2.3): `-c 4096 -np 1 -ngl all -fit off -fa on -ctk q8_0 -ctv q8_0 -b 512 -ub 256`, más `--reasoning-budget 600` (tope de razonamiento fijado al cargar) en `127.0.0.1`. Plantilla de chat: la del GGUF (Jinja), con `chat_template_kwargs={"enable_thinking": false|true}` por petición.
- Referencia: `qwen3:4b-instruct-2507-q4_K_M` en Ollama 0.40.16 (`/api/chat`, `num_ctx` 4096, 100 % GPU). Un modelo a la vez; Ollama sin nada cargado antes de cada fase de TwIL.
- Temperaturas del pipeline real: escena y corrección 0,3; segmentación 0,3; escritor 0,8; crítico 0,2; semilla 7. Sin `format`/esquema (el pipeline pasa `json_schema: None` en escenas; trinity midió que gramática y razonamiento no se combinan).

## 2. Metodología

`bench/twil/` (Python 3 sin dependencias + una herramienta Rust descartable):

- `cases.json`: 14 beats de escena (11 tipos de beat; 2 en 16:9), 3 correcciones con spec inválida, 3 guiones para segmentar, 2 ideas para escritor/crítico (más un guion deliberadamente aplanado para probar al crítico).
- Prompts reales de `crates/ferimenty-playbook/assets/prompts/` y mensajes de usuario copiados de `crates/ferimenty-app/src/{stages/scenes.rs,llm.rs}`. El bloque ESTILO/CATALOGO lo genera `benchtool` con una copia literal de `catalog_block`.
- `benchtool/` (no es miembro del workspace; no modifica crates): enlaza `ferimenty-scene` y ejecuta el **validador real** `validate_spec` + `autofix`, con el mismo flujo de `check_spec` (normaliza identidad, valida, autocorrige, revalida). «Válida» = acepta el pipeline (con autofix); también se reporta sin autofix.
- Bucle: intento 1 = autor; si falla, intento 2 = corrector con los hallazgos reales del validador (o autor con feedback si no hubo JSON). Segmentación: reintento con el error como feedback (réplica de `validate_segmentation` en Python, aproximada).
- Modos: `qwen` (Qwen3-4B instruct), `twil-nothink` (`enable_thinking=false`), `twil-think` (razonamiento activo, tope 600 tokens; tope total 1300 por llamada).
- Memoria: RSS cada 3 s, `memory_pressure`, `vm.swapusage` y `kern.memorystatus_vm_pressure_level` (1 normal, 2 aviso, 4 crítico), con línea base al inicio.
- Resultados crudos: `bench/twil/resultados/*.jsonl` y `summary.md` (generado por `summarize.py`). Para repetir: `bench/twil/run_all.sh` y `run_think.sh`, y compilar `benchtool` con `CARGO_TARGET_DIR` fuera del repo.

## 3. Resultados

Tamaños de muestra declarados; **no se extrapola**. Con n tan pequeño, una diferencia de una tarea no es significativa.

### 3.1 Escenas, correcciones, segmentación, guion [MEDIDO]

| Métrica | Qwen3-4B instruct | TwIL sin razonar | TwIL razonando (≤600) |
|---|---|---|---|
| Escenas, n | 14 | 14 | 6 (b01–b06; muestra reducida por tiempo) |
| JSON válido en 1.er intento | 14/14 | 14/14 | 6/6 |
| Spec válida 1.er intento (con autofix) | 11/14 | 8/14 | 6/6 |
| Spec válida en ≤ 2 intentos | 14/14 | 11/14 | 6/6 |
| Mismos beats b01–b06: válida 1.er intento / ≤2 | 5/6 / 6/6 | 4/6 / 5/6 | 6/6 / 6/6 |
| Fallos de escena (todos en `/props/0` o `/props/n`, error de esquema) | 3 en 1.er intento | 6 en 1.er intento; 3 sin resolver en 2.º | 0 |
| Dominio sobre specs válidas: título ≤ 7 / ≤ 5 palabras | 14/14 / 13/14 | 11/11 / 11/11 | 6/6 / 6/6 |
| Plantilla correcta para el `tipo` / fase correcta / duración copiada | 14/14 cada una | 11/11 cada una | 6/6 cada una |
| Título que copia la narración | 2/14 | 2/11 | 0/6 |
| Corrección con el error del checker, n | 3 | 3 | 3 |
| Corregida en 1.er / ≤ 2 intentos | 2/3 / 2/3 | 3/3 / 3/3 | 3/3 / 3/3 |
| Segmentación, n | 3 | 3 | no medida |
| JSON válido / válida 1.er intento / ≤ 2 | 1/3 / 0/3 / 1/3 | 3/3 / 1/3 / 1/3 | — |
| Guiones, n; palabras (objetivo ≈ 80) | 2; 297 y 280 | 2; 293 y 264 | no medido |
| Crítico: JSON+esquema+coherente / score propio | 2/2 / 8 y 8 | 2/2 / 7 y 6 | — |
| Crítico ante guion aplanado de prueba (n=1) | 4 | 4 | — |

Notas de lectura: (a) los guiones llegaron al tope de 500 tokens de mi harness en las cuatro pruebas, así que el recuento de palabras es un mínimo; ningún modelo respeta bien la longitud pedida (≈ 2 palabras/s). (b) La métrica de «cambios colaterales» de las correcciones es poco fiable (compara claves con el ejemplo base y sufre artefactos de flotantes) y no se usa para concluir. (c) Las 3 correcciones son fáciles (autofix resuelve casi todo lo demás); la única que Qwen no resolvió (`fix3`: falta `title` + `bg.vignette` fuera de rango) sí la resolvió TwIL. (d) Qwen y TwIL fallan en el mismo punto, `props` (error de esquema en `/props/0`): el corrector lo resolvió en el 2.º intento en 3 casos de Qwen y en 3 de TwIL sin razonar, y TwIL sin razonar repitió el mismo error en el 2.º intento en b04, b09 y b14.

### 3.2 Velocidad, razonamiento y tiempo [MEDIDO]

| Métrica (mediana por llamada) | Qwen3-4B | TwIL sin razonar | TwIL razonando |
|---|---|---|---|
| Generación, tokens/s | 13,8 (n=32 llamadas) | 4,7 (n=33) | 6,9 (escenas, n=6); 6,5 (correcciones, n=3) |
| Prompt, tokens/s | 458 | 39 | 66 / 55 |
| Tiempo hasta primer token | 5,5 s | 23,0 s | 13,6 s / 18,3 s |
| Tokens de razonamiento | 0 | 0 | 582 (máx. 587): **siempre agota el tope de 600** |
| Tiempo total por escena (media) | 23,0 s (n=14) | 109,9 s (n=14) | 149,6 s (n=6) |
| Mismas b01–b06 (media) | 22,3 s | 94,6 s | 149,6 s |
| Corrección (media de 3) | 45,7 s | 111,7 s | 182,3 s |
| Segmentación (3 tareas) | 109, 76, 85 s | 374, 284, 142 s | — |
| Escritor + crítico (2 guiones) | 69 y 54 s | 220 y 192 s | — |

Aclaración: `llama-server` reutiliza el prefijo de prompt (prompt_n mediano ≈ 690 frente a ≈ 2 350 la primera vez), así que el «prompt tokens/s» de TwIL subestima su ingesta en frío; la primera llamada tras cargar dio 84 tok/s en la prueba de humo. La velocidad de TwIL en la corrida sin razonar bajó de 5,8 a 4,5 tok/s a lo largo de 14 escenas, con la Mac muy cargada (promedio de carga 22–38 con 20 sesiones; ver §5).

### 3.3 Memoria, presión y swap [MEDIDO]

| | Qwen3-4B (Ollama) | TwIL sin razonar | TwIL razonando |
|---|---|---|---|
| Línea base antes de la fase (libre / swap usado / nivel) | 68 % / 3 113 MB / 1 | 63 % / 2 818 MB / 1 | 44 % / 1 543 MB / 1 (escenas); 63 % / 2 172 MB / 1 (correcciones) |
| RSS pico del proceso | 2 697 MB (suma de procesos `ollama`) | 442 MB | 367 MB |
| Libre mínimo del sistema | 13 % | **3 %** | 3 % (escenas); 4 % (correcciones) |
| Swap usado máximo | 3 869 MB | **5 380 MB** | 4 034 MB (escenas); 3 845 MB (correcciones) |
| Nivel de presión máximo | 2 (aviso) | 2 (aviso) | 2 (aviso) |
| Carga del modelo | n/d (Ollama) | 8,9 s | 20,1 s y 52,0 s |

El RSS de `llama-server` es engañoso: los pesos van con `mmap` y Metal, y no cuentan como RSS (trinity midió una huella de ≈ 425–453 MB [PREVIO, trinity] y una receta total de ≈ 5,5 GiB para el modelo completo en GPU). Lo que pesa es la presión del sistema. **Nunca se llegó al nivel crítico (4)** y la guardia automática no detuvo ninguna corrida, pero el libre cayó a 3–5 % y el swap llegó a 5,4 GB (el tamaño total del swap fue creciendo: 3,0, 5,0, 6,1 GB en distintos momentos). Una línea base con 1,5–3,1 GB de swap ya usado indica que la Mac venía cargada antes de empezar.

### 3.4 Referencias previas del dueño [PREVIO, trinity]

Con la misma receta (`-c 4096`, KV q8_0, IQ4_XS): ≈ 5,3 tok/s de generación y 47 tok/s de prompt en modo de bajo consumo y con batería, con libre 8 % tras cargar y swap ≈ 1 GB; recetas posteriores documentan ≈ 11 tok/s [PREVIO, trinity, V4.2.3]. Lo medido hoy (4,7–6,9 tok/s con corriente) coincide con el extremo bajo, no con 11. Trinity también midió fiabilidad de ciclos de tareas (variante sin censura 7/14 frente a 10/14 de referencia): es otra tarea y no es comparable con lo de aquí.

## 4. Revisión cualitativa y PNG [MEDIDO]

Se compilaron con el compilador real las specs de b02, b03 y b05 de cada modo y se capturaron a 1080×1920 con Brave headless, con TwIL ya descargado de memoria. Se revisaron los PNG de Qwen b03, TwIL razonando b03 y TwIL sin razonar b05:

- **Dominio:** todas las specs válidas respetan el playbook: título ≤ 5 palabras en mayúsculas, plantilla del `tipo`, fase del beat, `est_duration` copiada, ids del catálogo. Qwen: «EL CUERPO Y LA DEFENSA SE MIRAN» (6 palabras), cast cuerpo+defensa con `sweat`. TwIL razonando: «CUERPO Y DEFENSA SE MIRAN» (más corto), con la alerta como prop; compone igual de limpio.
- **Errores de redacción que el validador no detecta:** Qwen escribió «POLLEN VS DEFENSA» (anglicismo) en b05; TwIL sin razonar escribió «GIANTESCA» (palabra inexistente; en `b01` un título «EL MOVEL VIBRA» en la prueba de humo). TwIL razonando no mostró estos errores en 6 títulos, pero n=6.
- Ninguna spec válida ofreció un PNG ilegible o con texto fuera de zona. En el crítico, TwIL fue más severo (6–7 frente a 8 y 8) y penalizó explícitamente el aplanado de beats, que es lo que pide el prompt; ambos dieron 4 al guion aplanado.

## 5. Límites de la medición

- Muestras muy pequeñas (n=2 a 14). `twil-think` solo cubre 6 escenas y las 3 correcciones, porque el tiempo por tarea (≈ 150–180 s) era alto; no se midió segmentación ni guion con razonamiento.
- Contención: la corrida de Qwen y la de TwIL sin razonar ocurrieron con otras sesiones del dueño abiertas (carga alta de CPU y swap de 3–5 GB). Parte de la lentitud de TwIL sin razonar (4,7 tok/s, 87 s por escena) pudo deberse a ello; la corrida con razonamiento, hecha con menos carga, dio 6,5–6,9 tok/s. Las comparaciones de tiempo TwIL-vs-Qwen son por tanto un orden de magnitud, no una cifra fina.
- El equipo se bloqueó durante la sesión; el modo `twil-think` se ejecutó más tarde, en otra franja.
- La réplica Python de la validación de segmentación es aproximada (cobertura 0,85–1,15, ±2 nodos, enums, fases, gancho y cta). `max_tokens` del harness (escena 700, segmentación 900, escritor 500, con razonamiento 1300/1500/1100) es menor que el de la app (2048/6144/4096).
- Contexto de 4096 (receta de trinity): el prompt de escena ocupa ≈ 2 350 tokens, así que queda margen justo para razonar 600 y responder ~400.
- Sin semillas múltiples ni repeticiones. Sin esquema JSON (`format`).

## 6. Conclusiones

1. **TwIL-8B IQ4_XS funciona en esta Mac**, pero al límite: carga en 9–52 s, 100 % en GPU, nunca presión crítica, y con el sistema en 3–5 % libre y hasta 5,4 GB de swap. Es utilizable solo con la Mac «reservada» (sin Docker, Brave ni otras cargas).
2. **Escenas y corrección:** con razonamiento acotado (600 tokens) fue la mejor calidad de la muestra (6/6 válidas al primer intento, 3/3 correcciones, cero errores de redacción visibles), pero con n=6 y a 150 s por escena. Sin razonar fue **peor que Qwen** (8/14 vs 11/14 al primer intento; 11/14 vs 14/14 en ≤ 2 intentos) y ≈ 5 veces más lento. Como corrector, TwIL (3/3) superó a Qwen (2/3) en una muestra de 3.
3. **Segmentación:** TwIL devolvió JSON siempre (3/3) frente a 1/3 de Qwen, pero ambos fallaron la validación del 1.er intento casi siempre (1/3 vs 0/3); con 3 casos no hay ventaja demostrable. TwIL es unas 3 veces más lento.
4. **Guion:** ambos desbordan la longitud pedida. El crítico de TwIL es más estricto y discriminó mejor (6–7 frente a 8/8), lo que puede servir como revisor pero no demuestra mejor criterio con n=2.
5. **Junto a Chromium: no simultáneamente.** TwIL dejó 3 % libre; la captura con Chromium compite por la misma memoria. Fases separadas (como ya hace el pipeline: `unload` del LLM antes de capturar) son obligatorias: TwIL descargado antes de abrir Brave/Chromium. Los PNG de este documento se renderizaron así.

### Tiempo estimado de una etapa de LLM para 12 escenas [INFERIDO]

A partir de las medias medidas: escenas 12 × 23,0 s ≈ **276 s** con Qwen, 12 × 109,9 s ≈ **1 319 s** con TwIL sin razonar y 12 × 149,6 s ≈ **1 795 s** con TwIL razonando. Sumando una segmentación (mediana 85 s Qwen, 284 s TwIL) y una iteración de guion (≈ 62 s Qwen, ≈ 206 s TwIL), el LLM tarda ≈ 420 s con Qwen frente a ≈ 1 800 s (sin razonar) o ≈ 2 300 s (escenas razonadas) con TwIL, sin contar la carga ni las iteraciones extra del crítico. La referencia de N10 fueron **2 508 s** de punta a punta (13 escenas, con voz, captura y FFmpeg, y con procesos concurrentes), de los que no tengo el desglose por etapa [MEDIDO en N10, doc 15]. Sustituir Qwen por TwIL en todo el LLM sumaría del orden de +1 400 a +1 900 s, es decir, un video de ≈ 65–75 min en lugar de ≈ 42 min, estimación con la incertidumbre de §5.

## 7. Recomendaciones

- **Por rol (en esta Mac):** autor de escena y segmentador: **Qwen3-4B instruct** (rápido, 14/14 en ≤ 2 intentos). Corrector y crítico: TwIL con razonamiento acotado solo si se acepta ≈ 3 min por tarea y la Mac libre; en el resto, Qwen. Escritor de guion: ninguno destaca; el limitante es la longitud, no el modelo.
- **Tope de razonamiento:** 600 tokens se agotaron siempre (582 de media); no hay evidencia de que más sea necesario, y 600 ya ocupa un tercio de los 4096 de contexto. No subirlo sin ampliar el contexto, que en 8 GiB cuesta memoria.
- **Cuándo no usarlo:** durante la captura con Chromium, con Docker o Brave abiertos, para volumen (video de 12 escenas ×4 de tiempo) o en producción (licencia).
- **Próximos pasos de medición, si se quiere decidir:** repetir con la Mac recién reiniciada y sin otras sesiones, ≥ 30 escenas por modo, `twil-think` completo (segmentación y guion), y probar `format` con esquema sin razonamiento. Aún no se ha probado la variante `abliterated`.

## 8. Licencia y límites de uso

TwIL-8B: webAI Non-Commercial License 1.0 (derivado de `ibm-granite/granite-4.2-8b`, Apache-2.0). Solo uso personal y local del dueño: no se publican estos resultados, no se redistribuye el GGUF y no entra al bundle ni al VPS de Ferimenty. Qwen3-4B-Instruct-2507: Apache-2.0.
