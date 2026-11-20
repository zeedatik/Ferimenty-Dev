# Ronda 4: escenas `single` frente a `two_stage` (Qwen3-4B instruct, memoria y tono reales)

Fecha 19-nov-2026. Mac M1 de 8 GB, Ollama con `qwen3:4b-instruct-2507-q4_K_M` (`num_ctx` 8192, temperatura 0,3), Docker cerrado, `ollama ps` vacío antes y después de cada ejecución. Se usó el binario real (`ferimenty serve`, perfil `dev-mac` con captura Chromium) detrás de un proxy de registro (`run_ronda4.py`). Cada ejecución corre la etapa `imagenes` completa del proyecto (una sola carga pesada, descarga confirmada antes de Chromium).

## Diseño de la muestra

Historia de ejemplo: hospital del pueblo, época actual, pasillo azul; reparto Sabio, Doctor (con lupa) y Enemigo con ancla; tonos `suspenso` y `misterio`; memoria aprobada inyectada en SQLite como la dejaría el guionista. Dos proyectos, dos estilos y dos aspectos. A: `simple-eficaz` 9:16 (t1 fácil, t3 difícil y n6 muy difícil con cifra «9 de cada 10»). B: `comic-warm` 16:9 (t2 media con contraste de tamaños, n4 media con tres props, n5 difícil con «gigante» y «apenas le llega al tobillo»). t1, t2 y t3 son las narraciones de la ronda 3; n4 a n6 son nuevas. n = 6 escenas por modo, un evaluador.

Archivos: `resultados/ronda4.jsonl` (final: `single` de la primera pasada y `two_stage` final, con respuestas crudas del modelo), `resultados/pasadas/pasada1..6.jsonl` (las pasadas de `two_stage` durante el ajuste), `png/`, `hojas/proyecto_A_simple-eficaz.png`, `hojas/proyecto_B_comic-warm.png`, `hojas_pasada1/`, `png_pasada1/`, `resultados/keepalive0/` (una ejecución con `keep_alive = "0"`).

## Resultados [MEDIDO]

| Métrica (n = 6) | `single` (prompt de producción) | `two_stage` (versión final) |
|---|---|---|
| Válida al 1.er intento | 0/6 | 6/6 |
| Intentos por escena | 2, 2, 2, 2, 2, 3 | 1 en todas |
| Respaldos (`fallback_spec`) | 1 (n5) | 0 |
| Tiempo LLM por escena (media, sin carga) | 77,1 s | 56,5 s |
| Duración de la etapa de 3 escenas con captura | 231 s (A), 261 s (B) | 164 s (A), 197 s (B) |
| Llamadas al modelo por proyecto de 3 escenas | 6-7 | 6 |
| Tokens generados por escena (media) | 1056 | 440 |
| Tokens de prompt por escena (media) | 4254 | 3366 |
| Generación (media) | 16,1 tok/s | 12,2 tok/s |

Estimación para 12 escenas con un solo reparto de cargas: `two_stage` ≈ 12 × 60 s ≈ 12 min de etapa (34 a 74 s de LLM por escena sin reintentos en las pasadas medidas); `single` ≈ 12 × 82 s ≈ 16 min con la tasa de reintentos medida. Con reintentos, `two_stage` llegó a 130 s por escena (n5 en una pasada intermedia): el costo por escena es variable.

La única causa de que `single` fallara al 1.er intento fue el límite de 160 caracteres de `direction.composition` (el modelo escribió entre 221 y 259 en las seis escenas); no es un fallo de la spec. Es una comparación contra el prompt de producción sin ajustar, no contra el mejor `single` posible.

## Variabilidad y ajuste (honesto)

`two_stage` se ajustó en seis pasadas sobre estas mismas seis escenas. Primer intento válido por pasada: 4/6, 3/6, 4/6, 6/6, 4/6, 2/6 y la final 6/6. Las pasadas 5 y 6 empeoraron por reglas nuevas (colisión de slots, poda de props) que se corrigieron en Rust en lugar de pedírselas al modelo. La media de las siete pasadas es ≈ 4,1/6, no 6/6: la cifra final está sobreajustada a esta muestra y tiene ruido de muestreo. No se repitió `single` tras cada cambio de validación (no cambió).

Cambios que salieron de la medición: (1) `keep_alive = "0"` en el perfil recargaba el modelo en cada llamada (hasta 25 s con memoria apretada); ahora `5m` y la descarga la hace el turno pesado; (2) props solo si la narración los nombra o son accesorios (el modelo añadía lupa, ventana, reloj), con poda en Rust; (3) tamaños `large`+`small` cuando la narración compara; (4) fondo, fase y duración impuestos por Rust (una pasada devolvió `phase: "example"` y cayó a respaldo); (5) etiqueta visible del prop como alias («alarma» = campana); (6) slots superpuestos reasignados en Rust tras el autofix.

## Calidad visual (hojas, un evaluador, subjetivo)

- Tono, estilo y ambientación: el fondo de cada fase sale del estilo en ambos modos (impuesto en `two_stage`, elegido por el modelo en `single`). Ninguno muestra lugar ni época (el catálogo no tiene fondos de hospital): el reflejo del tono se limita a la elección del fondo oscuro de peligro y al texto de `mood`, que no se ve en el PNG.
- Reparto: `two_stage` muestra siempre a los personajes del beat con su ancla de símbolo; `single` también, salvo n5 (respaldo con dos figuras sin relación de escala pedida).
- Props nombrados: `two_stage` muestra campana, reloj y nube en t3 y la campana en t2/n5; no aparece el libro (no existe en el catálogo) en ninguno. `single` omitió la campana en t3.
- Ortografía del título: sin errores en ninguno de los 12. `two_stage` produjo títulos más pobres en n4 («DR DOCTOR LUPA NUBE») y abreviaturas («DR.», «DR PEQUEÑO») que el validador no detecta; `single` escribió «ENEMIGO VS DR.».
- Tamaños según la narración: t2 y n5 en `two_stage` cumplen enemigo grande y doctor pequeño; en `single` n5 cayó a plantilla y t2 es correcto.
- Dato visualizado: en `two_stage` la cifra queda resaltada (acento en «3» y «9»); en `single` el acento cae en «ALARMA» o «DOCTORES».
- Fallos de `two_stage`: n4 pone un reloj gigante y la lupa pequeña (composición pobre); t1 deja la mitad inferior vacía; el título de t3 («SABIO REVELA 3 DE CADA 10») pierde «ignoran la alarma».

## Veredicto

Con esta muestra pequeña, `two_stage` es al menos tan válido como `single` (6/6 frente a 0/6 al primer intento por una causa que `single` tiene arreglable), tarda menos por escena (56 s frente a 77 s, sin contar la carga), respeta mejor los tamaños y destaca el dato, y los hallazgos de ortografía y reparto se revisan en Rust. No es mejor en composición ni en títulos: sigue repitiendo plantillas y hay vacíos visuales. Por decisión del dueño queda como predeterminado de los proyectos nuevos; los resultados justifican no desactivarlo, y piden ampliar la muestra y un revisor de composición (solapes, vacío) antes de afirmar mejora de calidad general.

Límites: n = 6 por modo, una sola pasada de `single`, ajuste iterativo de `two_stage` sobre la misma muestra, un evaluador, Mac con swap de 2-3,5 GB y otro Brave abierto (los tiempos absolutos son pesimistas), tiempos por escena sin captura.
