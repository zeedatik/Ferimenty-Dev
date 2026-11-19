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

## Ronda 2: prompt detallado y siete pruebas de dificultad creciente

Estado: **parcial**. Se midieron las 4 condiciones con el prompt detallado v1; el prompt v2 se interrumpió por orden del dueño. Sin rúbrica numérica ni evaluación ciega (se omitieron por instrucción): la revisión visual es breve, de un solo evaluador (yo) y subjetiva. n = 7 pruebas por condición, una pasada por prueba, sin repeticiones. Material: `bench/twil/ronda2/` (`pruebas.json`, `autor_escena_detallado*.md`, `resultados/`, `png/`, `html/`, `solapes.json`); hoja general `bench/twil/ronda2/hojas/general.png` y por prueba `hojas/prueba_1.png` a `prueba_7.png`.

**Diseño [MEDIDO]:** 7 pruebas ordenadas por una dificultad objetiva (suma de personajes/props requeridos, longitud, relaciones de tamaño o espacio, abstracción, contraste, jerarquía, cifra, tono): p1 título (1 punto, simple-eficaz 9:16), p2 solo (3, flat-night 9:16), p3 prop con lupa (5, comic-warm 16:9), p4 cifra «25 %» (6, hud-dark 16:9), p5 duo con polen diminuto (7, simple-eficaz), p6 comparación de tamaños (7, flat-night), p7 comparación con alarma (10, comic-warm). Condiciones: A = Qwen3-4B + prompt actual; B = Qwen3-4B + detallado; C = TwIL sin razonar + actual; D = TwIL sin razonar + detallado. Bucle real: autor y hasta 2 correcciones (3 intentos), validador de `ferimenty-scene`, `fallback_spec` si falla. Contexto 6144 en todas (en la ronda 1 fue 4096 en TwIL), porque el prompt detallado suma ≈ 4 000 tokens (el actual, ≈ 2 200).

**Problema del prompt detallado v1 [MEDIDO]:** al reescribirlo perdí la línea con el esqueleto JSON completo de la spec que sí tiene el prompt actual. TwIL colocó `chip` dentro de `title` en el primer intento de las 7 pruebas (error de esquema «Additional properties are not allowed (chip)»); el corrector tardó 1 o 2 intentos más en resolverlo y en p1 y p4 no lo logró y cayó a `fallback_spec`. Qwen no se vio afectado en validez (7/7), pero sin autofix su validez al primer intento bajó de 6/7 a 4/7. Por tanto **D no mide el prompt detallado bien hecho**, sino un prompt defectuoso. Se escribió el v2 (con el esqueleto restaurado y la regla de `chip`), pero **no se completó**: solo corrió Qwen B en p1–p4 (4/4 válidas al primer intento, 30–69 s, sin cambios visibles de calidad) y TwIL D v2 no se ejecutó.

| Condición | Válida 1.er intento | Intentos (total / 7 pruebas) | Fallback | Tiempo medio por escena | Gen. tok/s (mediana) |
|---|---|---|---|---|---|
| A Qwen + actual | 7/7 | 7 | 0 | 17 s | 17,3 |
| B Qwen + detallado v1 | 7/7 | 7 | 0 | 21 s | 14,7 |
| C TwIL + actual | 3/7 | 12 | 0 | 114 s | 6,2 |
| D TwIL + detallado v1 | 0/7 | 20 | 2 (p1, p4) | 340 s | 3,9 |

Memoria: Qwen, RSS 2,9 GB, libre mínimo 15 %, nivel de presión máximo 2, swap máximo 2,6 GB. **TwIL: libre mínimo 3 %, swap máximo 4,9 GB y nivel de presión 4 (crítico) en algún momento**, peor que en la ronda 1 (máximo 2), probablemente por el contexto 6144 y el prompt más largo; la condición D fue además la más lenta (3,9 tok/s). Línea base de swap usado: 2,5 a 2,6 GB.

**Revisión visual breve (una sola pasada, no ciega):**
- p1 título: A «PORQUE ESTORNUDAS EN PRIMAVERA» (falta «por qué»), limpio. B «POR QUE …» sin tilde y añade cuerpo y flor que no se mencionan. C «ESTORNUDAS POR PRIMAVERA», limpio, sentido algo distinto. D fallback (cuerpo y alerta añadidos), único con «POR QUÉ» correcto.
- p2 solo: todas ponen 1 personaje con sudor; A y C con expresión de preocupación, B y D «suspicious». B añade burbuja y C una alerta que la narración no menciona.
- p3 prop con lupa: composición casi idéntica (doctor pequeño a la izquierda, flor en el centro, lupa arriba). Errores de texto en todas: A «EL DRÓTOR REVISAS LA FLOR», C «DOCTOR REVISITA LA FLOR», D «DR. REVISAN FLORES»; B «FLOR CON POLLEN» es correcto pero no dice nada del doctor.
- p4 cifra: A, B y C ponen la cifra en el título y a los dos personajes diminutos; B escribe «SUELE ALERGIA» y C «25% PUEBLO ALERGIA». D cae a quote-card (sin personajes), pero con el título mejor redactado, «25 % DE LA POBLACIÓN CON ALERGIA».
- p5 polen diminuto: **ninguna condición dibujó el polen** (props vacíos o una nube). B escribe «Grita» con minúsculas (el validador lo aceptó); C y D escriben «GRTA».
- p6 tamaños: A **invierte** la relación (cuerpo grande, defensa pequeña). B y D ponen la defensa grande (scale 1,2) y el cuerpo pequeño: la relación correcta; D titula «GRANO POLLEN CONTRA DEFENSA GIANT» (error y anglicismo) y B «UN GRANO DE POLEN FRENTES A LA» (título cortado). C pone a la defensa grande pero añade enemigo, lupa y chispa.
- p7: A deja a la defensa más grande que el enemigo, con alarma visible. B y C solapan la alerta con un personaje (cajas con solape de 0,76 en B enemigo-alerta y 0,95 en C defensa-alerta). D **invierte** los tamaños (defensa 0,6, enemigo 1,2) y no pone polen ni alarma.
- Solape objetivo: se midió con las cajas que entrega el compilador (`solapes.json`; las cajas son rectángulos, así que sobreestiman cuando el sprite es redondo). Con solape > 15 % del objeto menor: A 0, D 0, B 2 (p2, p7), C 3 (p2, p5, p7).

**Respuestas, con n = 7 [MEDIDO] y sin extrapolar:**
1. **¿Mejora Qwen con prompt detallado?** No de forma demostrada. Validez al primer intento igual (7/7), tiempo 17 s a 21 s con un prompt 1,8 veces más largo. Mejoró la relación de tamaños en p6 (A la invertía) pero empeoró en otras: solapes en p2 y p7, extras no pedidos en p1, títulos cortados o con errores en p4, p5 y p6.
2. **¿TwIL sigue ganando?** En esta ronda no. Con el prompt actual TwIL fue válido al primer intento en 3 de 7 pruebas frente a 7 de 7 de Qwen (falla en 4 de las 5 escenas con props: añade `pose` y `expression` dentro de los props); en la ronda 1, TwIL razonando era el mejor con n = 6. La impresión del dueño sobre b05 de la ronda 1 no se reprodujo aquí: ninguna condición ganó con claridad.
3. **¿Vale el costo de tiempo?** No con estos datos: 114 s por escena con TwIL y prompt actual (6,7 veces Qwen) y 340 s con el detallado v1 (20 veces), con presión de memoria crítica, sin mejora visual consistente.
4. **¿Dónde se degradan?** Qwen no falla la validez en ninguna prueba; su degradación es visual: tamaños invertidos en p6 (A), solapes y títulos con errores desde p4. TwIL falla la validez desde p2 (cuando hay props) y con el detallado v1 en todas; en las más difíciles, D invierte los tamaños de p7 y C ensucia y solapa en p6 y p7.

Límites: n = 7, una pasada, evaluador único y no ciego, sin rúbrica numérica; v2 no completado (así que no se sabe si el prompt detallado bien hecho ayuda a TwIL); carga de la Mac variable (swap inicial de 2,5 a 2,6 GB); contexto distinto al de la ronda 1; el validador no detecta errores de ortografía, y la mayoría de los títulos con error pasaron como válidos. Recomendación provisional: no cambiar el prompt del producto con estos datos; si se repite, completar v2 y añadir al prompt (actual) la forma exacta de los props (`{id, slot}`), que es el fallo más frecuente.
