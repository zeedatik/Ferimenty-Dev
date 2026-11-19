# Ronda 2: resumen (parcial)

Ver el apéndice de `docs/16-evaluacion-twil-local.md`.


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
