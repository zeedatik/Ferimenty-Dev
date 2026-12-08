# Plan: que el LLM local dibuje lo que se narra (sin pegatinas, sin repetir escenas)

Estado: **propuesto, sin implementar** (2026-12-03, revisión 2 con el canal de información y el reparto en paralelo entre dos agentes). Nada de este plan se ha tocado en el código. Se escribe para que el dueño lo apruebe y lo reordene antes de empezar.

> **Lo más importante, según el dueño:** cómo **lee** el LLM los detalles y qué información **le llega** realmente. Es la [Fase FI](#fi-canal-de-información-hacia-el-llm-prioridad-máxima) y va primero. Dibujar mejor no sirve si el modelo recibe un plano sin contexto, sin lo ya mostrado y con instrucciones contradictorias. El trabajo se reparte en dos agentes que avanzan a la vez: ver [§8. Trabajo en paralelo](#8-trabajo-en-paralelo-claude-agente-a-y-codex-agente-b). Complementa y **concreta** tres documentos que ya existen: la [guía de retoma](FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md), el [protocolo de iteración](FIDELIDAD-PROTOCOLO-DE-ITERACION.md) (métricas, taxonomía F1 a F10, ciclo de una variable por vuelta) y el [diseño de estilos y entidades](ESTILOS-Y-ENTIDADES.md) (rebanadas E1 a E11). Aquí se ordena todo en un solo camino con criterios de salida medibles.

> Honestidad: las cifras citadas salen de esos documentos y del registro de continuidad (una corrida por caso, Mac M1 de 8 GB, Qwen3-4B instruct, valoración visual humana). Lo marcado como *hipótesis* no está medido. Las estimaciones de esfuerzo son órdenes de magnitud, no compromisos.

## 1. Lo que pide el dueño, traducido a requisitos comprobables

| # | Requisito (palabras del dueño) | Requisito medible |
|---|---|---|
| R1 | El LLM local **sabe** hacer las imágenes acordes a lo narrado | En casos **nuevos**, el sujeto principal, la acción y el lugar de cada plano son identificables sin oír la narración |
| R2 | **Nada de** representaciones en una etiqueta pequeña de cualquier color | 0 planos donde el sujeto narrado aparece como icono/pegatina de menos del X % del alto del lienzo; 0 iconos sin relación con la narración |
| R3 | **Nada de repetir escenas** | Entre planos consecutivos, siempre cambia algo narrado (plano, sujeto, estado o lugar); ninguna imagen casi idéntica a otra de la misma ventana |
| R4 | Cualquier tema, no solo los del catálogo | Mismo criterio R1 con sujetos que no están en el catálogo (pulpo, robot, astronauta, faro…) |
| R5 | Consistencia entre escenas | La misma entidad se ve igual en todos los planos donde aparece |
| R6 | Cualquier LLM local, no solo Qwen3-4B | R1 a R3 se cumplen con al menos dos modelos locales; los modelos débiles degradan con gracia, no con basura |

Los umbrales (X %, número de casos, tasas) se fijan con el dueño en la sección 11; mientras tanto el criterio de «hecho» de la sección 10 usa valores propuestos.

## 2. Diagnóstico: por qué pasa hoy lo que el dueño ve

Evidencia mirada a mano: la hoja `pruebas/verificacion-inedita/hoja-ideas.png` (copia local) muestra, en nueve planos de tres ideas nuevas, **la misma persona en todos** (F1), iconos pequeños de hoja, pulmones, teclado y «?» pegados alrededor (F2), un plano casi vacío con solo el título (F3) y un planeta con anillo donde se narraba la Tierra (F8). La línea base del protocolo dice: 1 de 6 escenas y 1 de 9 planos con sujeto presente y fiel. El análisis del T4 antiguo dice: habitación y calle reutilizadas en 35 de 41 planos.

Causas, de la más a la menos determinante, con el sitio del código donde viven:

| Causa | Qué ocurre | Dónde está |
|---|---|---|
| **C0. El LLM trabaja a ciegas (ver [FI](#fi-canal-de-información-hacia-el-llm-prioridad-máxima)).** | El director recibe **solo el beat actual**: su narración, su concepto de ≤8 palabras y el catálogo. No recibe el beat anterior ni el siguiente, ni lo que ya se mostró, ni la premisa del video. El prompt le dice «cambia respecto de lo anterior» sin darle lo anterior. Además el prompt mezcla órdenes contradictorias y sus ejemplos son casi todos del mundo de células y doctores. | `BriefInput` y `SceneBrief` (`crates/ferimenty-playbook/src/brief.rs`, `crates/ferimenty-domain/src/model/brief.rs`), `director_escena.md` |
| **C1. El hueco se detecta pero no bloquea.** | `catalog_gap`, `local_drawing_unavailable`, `repeats_previous`, `too_similar` son avisos informativos (`INFO_CODES`): se guardan en el informe y la escena sigue con lo que haya. El sistema sabe que no pudo dibujar al pulpo y entrega igual a una persona con un teclado. | `crates/ferimenty-app/src/stages/scenes.rs` (`INFO_CODES`), `crates/ferimenty-playbook/src/fidelity.rs` (`check_visual`, `catalog_gap`) |
| **C2. Relleno por recuperación léxica.** | Para cubrir elementos que no están en el catálogo, la biblioteca de 821 iconos Tabler se busca por palabras y alias, y el mejor candidato se coloca aunque no se parezca («cuenta» da una calculadora; «aire» da pulmones). Los iconos se colocan en *slots* alrededor del héroe: de ahí las pegatinas. | `fidelity.rs` (resolución de elementos), `crates/ferimenty-playbook/src/icons.rs`, `crates/ferimenty-scene/src/composition.rs` |
| **C3. El reparto es un cuadro cerrado.** | El brief solo ofrece personas de la memoria. Un sujeto no humano no tiene dónde existir y se sustituye por una persona (F1). La memoria no tiene entidad para vehículo, animal, criatura o máquina con aspecto estructurado. | `crates/ferimenty-playbook/src/brief.rs`, `crates/ferimenty-domain/src/model/script.rs` |
| **C4. No hay una «escena», hay un héroe con adornos.** | Composición = héroe grande + elementos en slots. No existe fondo por lugar, escala relativa ni relación espacial entre los elementos; el dibujo local (por capas, uno por plano) puede salir diminuto (F4). | `composition.rs`, `scene_drawing.rs`, `scene_drawing_shapes.rs` |
| **C5. Las escenas se generan casi independientes.** | La variedad se impone escena a escena (nunca el mismo plano que la anterior) y `continuity::check_sequence` solo **avisa** (`shot_repeats`, `template_streak`, `expression_stuck`, `palette_drift`). No hay un estado de escena que el segmentador arrastre ni una novedad exigida por beat. De ahí fondos y personaje repetidos. | `crates/ferimenty-scene/src/continuity.rs`, `segment.rs`, `scenes.rs` |
| **C6. Se valida la forma, no el sentido.** | La cobertura narración→elementos es por palabras; nadie mira la imagen final. Nada detecta una pegatina de 6 % del lienzo ni dos PNG casi iguales. | `bench/fidelidad/cobertura.py`, `fidelity.rs` |
| **C7. Un 4B razona poco y a veces falla el JSON.** | Elige de listas razonablemente; relaciones espaciales, ortografía y SVG libre, mal (SVG libre: 2 de 42 reconocibles; plantilla paramétrica: 41 de 42). | `docs/contratos/ESTILOS-Y-ENTIDADES.md` §1 |

Conclusión que ordena el plan: **el cuello de botella ya no es «el modelo no sabe», sino que el sistema acepta salidas que sabe malas (C1, C2) y no le da al modelo una estructura donde representar lo nuevo (C3, C4) ni memoria de lo ya mostrado (C5).** Por eso las primeras fases son de código determinista y no de prompts.

## 3. Principios de diseño

1. **Sin sujeto no hay imagen aceptada.** Un plano cuyo sujeto principal no está representado no se da por bueno: se reintenta con retroalimentación puntual y, si no se logra, se usa un **marcador honesto grande** (silueta con el nombre del sujeto) y el plano queda marcado «requiere atención». Nunca una persona ajena, nunca un icono ajeno, nunca un cuadro vacío.
2. **El LLM decide semántica; Rust decide geometría y dibuja.** El modelo elige sujeto, clase, rasgos, acción y plano con salidas cerradas; el código fija tamaños, posiciones, escala y dibuja las plantillas. Cada adjetivo se convierte en un número.
3. **Escala mínima como contrato.** El sujeto narrado ocupa un mínimo del lienzo; los objetos secundarios no pueden ser pegatinas: o tienen tamaño legible o no se muestran.
4. **Lo que se acaba de mostrar se recuerda.** Cada plano nace de un estado de escena heredado más un cambio declarado; la repetición se bloquea, no se avisa.
5. **Mirar la imagen, no solo la spec.** Verificaciones baratas sobre el PNG renderizado (ocupación, hash perceptual contra el plano anterior).
6. **Una variable por vuelta y casos nuevos** (protocolo §6): un cambio que mejora la regresión pero no la comprobación nueva no cuenta.
7. **Degradación por niveles, independiente del modelo:** nivel 0 marcador honesto; 1 plantilla paramétrica por clase; 2 dibujo libre por capas; 3 LLM mayor o modo anfitrión. Preferir restricciones estructurales (esquemas, enumeraciones, validadores) sobre trucos de prompt de una familia de modelos.

## 4. Mapa del plan (fases y dependencias)

```
S0 contratos ──┬─ Línea A (Claude): FI.1 traza y libro de hechos ─► FI.2 contexto, hechos, lugar, prompt ─► F2 sujeto primero ─► F3 entidades ─► F6 esquemas ─┐
               │                                                                                                                                          ├─► INT
               └─ Línea B (Codex):  F0.3/F0.5 métricas de imagen ─► F1 marcador y sin pegatinas ─► F5 bloqueo + hash ─► F4 plantillas, cascada, escena ─► F7 ┘
F8 matriz de modelos y modo anfitrión (continuo)      F9 ajuste fino (condicional: solo si queda brecha medida)
```

Orden: **la Fase FI va primero** (decide qué le llega al modelo) y corre a la vez que F1 (decide qué se acepta y se ve). Dentro de cada línea, el orden es el de la flecha; entre líneas solo hay dos esperas (A6←B3 y B6←A7, ver [§8.3](#83-paquetes-de-trabajo-y-dependencias)). F1 y F5 siguen siendo lo que el dueño notaría primero (se acaban las pegatinas y las repeticiones), aunque aún no se dibujen todos los sujetos.

## 5. Fases en detalle

### FI. Canal de información hacia el LLM (prioridad máxima)

Pregunta que responde esta fase: **¿qué ve exactamente el modelo en cada llamada, y qué se pierde entre una etapa y la siguiente?** Hasta aquí se ha iterado sobre prompts y catálogo sin un registro de lo que de verdad entra y sale. Esta fase lo arregla primero, porque si la entrada es pobre o contradictoria, ninguna mejora de dibujo se nota.

#### FI.0 Lo verificado leyendo el código (2026-12-03) y lo que falta por auditar

| # | Hallazgo | Evidencia | Estado |
|---|---|---|---|
| I1 | **El director ve un solo beat.** `BriefInput` solo tiene proyecto, beat, plano, estilo y hallazgos; `SceneBrief` no tiene beat anterior ni siguiente, ni plano k de N, ni lo ya mostrado, ni la premisa de la idea. El prompt dice «cambia respecto de lo anterior» y «el mismo plano que el anterior» está prohibido, pero **no se le entrega lo anterior**: la repetición solo se detecta después (`repeats_previous`, `too_similar`, `composition_repeats`) y solo como aviso. | `brief.rs` (`BriefInput`), `domain/model/brief.rs` (`SceneBrief`), `director_escena.md` | Verificado |
| I2 | **El concepto es el único rastro visual que llega.** El segmentador devuelve `concepto` de ≤8 palabras, `tipo` y `emocion` de listas cerradas y `personajes_presentes`. No hay sujeto, acción, lugar ni «qué cambia». «Las células se preparan para combatir» se vuelve «células listas para el combate» y el verbo se convierte en la emoción `tension`. | `segmentador.md`, `Beat` en `domain/model/beat.rs`; ya documentado como P1 en [ESCENAS-FIDELIDAD §1.3](ESCENAS-FIDELIDAD.md#13-dónde-se-pierde-la-información) | Verificado |
| I3 | **Instrucciones contradictorias en el mismo prompt.** «Catálogo cerrado: solo ids del catálogo» frente a «Nombra los rasgos visibles aunque el elemento no exista en el catálogo» y al sufijo `@dibujo`. «Props solo si la narración los nombra» frente a «metáfora: un objeto que la encarne». «Cambia respecto de lo anterior» sin dato de lo anterior (I1). Un 4B resuelve la contradicción al azar. | `director_escena.md` BLOQUES 3 y 5, «ELIPSIS VISUAL», «MONTAJE Y DETALLE LOCAL» | Verificado |
| I4 | **El prompt creció por capas y no se re-midió.** El director pasó de seis bloques a seis bloques más tres secciones largas (elipsis, montaje y detalle, recorridos y criaturas). La guía de retoma midió ≈3 366 tokens de prompt por escena antes de esas capas; el presupuesto documentado del director es ≤1 100 tokens de entrada más ≈1 000 de sistema. Nadie ha vuelto a medir tras las últimas adiciones. | `director_escena.md` (63 líneas), `ESCENAS-DOS-ETAPAS.md` (presupuesto) | Verificado el tamaño del archivo; **falta medir tokens reales** |
| I5 | **Ejemplos sesgados.** De siete ejemplos del director, seis usan personajes del catálogo (doctor, defensa, sabio, enemigo, cuerpo) y ninguno muestra un sujeto no humano, un lugar fuera de los 6 ambientes ni una negación. El modelo aprende de los ejemplos más que de las reglas. | `director_escena.md` EJEMPLOS | Verificado |
| I6 | **El lugar se estrecha al catálogo.** El prompt pide `place` como «un fondo ambiental del catálogo (interior del cuerpo, biblioteca, hospital, ciudad, montaña, espacio)» y el mensaje del director lista `fondos ambientales (lugar)`. Cualquier otro lugar (faro, taller, océano) no tiene dónde aterrizar; Rust fija además el fondo por fase. En la ronda 4 la dirección decía «pasillo azul con ventanal» y la spec llevó fondo blanco. | `brief.rs` (`render_director_input`), ESCENAS-FIDELIDAD P4/P9 | Verificado |
| I7 | **Los textos libres de la dirección no aterrizan.** `action`, `composition`, `emphasis`, `mood` solo se leen en el prompt del autor; el resto del sistema no los usa. | ESCENAS-FIDELIDAD P4, P7 | Verificado en documentación; **falta confirmar con el código actual** (la v10 añadió `visual_action`) |
| I8 | **Identidad recortada por heurística.** El texto de identidad del personaje se corta en la primera palabra «después/luego/posteriormente/finalmente» y los atuendos se deducen buscando palabras del catálogo dentro del ancla; lo que no esté en el catálogo desaparece de la identidad dibujable. | `brief.rs` (`render_local_identities`) | Verificado |
| I9 | **Negaciones, cantidades y atributos se leen por palabras.** Casos reales: «sin llave» dibujó una llave; «sello de tinta» salió dos veces sin que la narración lo pidiera; la pluma azul salió amarilla; «cuenta» dio calculadora. La cobertura compara palabras, no gramática. | `continuidad.md` (pruebas de refrigerador y teatro), `fidelity.rs`, F2/F6/F8 del protocolo | Verificado en registro |
| I10 | **Pérdidas silenciosas.** `autofix` y la poda de props quitan lo desconocido y solo dejan un rastro en `auto_fixes`; hoy parte se registra como `catalog_gap`, pero el usuario no lo ve y el modelo no recibe la razón en el reintento (hasta 4 hallazgos). | `autofix.rs`, `scenes.rs` (`catalog_gap_from_autofix`), `brief.rs` (`MAX_FINDINGS`) | Verificado |
| I11 | **Textos truncados con «…».** `short()` recorta con puntos suspensivos; los campos libres de la dirección fallan por encima de 160 caracteres; `single` falló 0/6 por ese límite. | `brief.rs` (`short`), `validate_direction` | Verificado |
| I12 | **Idiomas mezclados.** Los rasgos de personaje se piden «SIEMPRE en inglés» y todo lo demás en español; en el director llegan juntos. Efecto sobre un 4B sin medir. | `segmentador.md` | Verificado el diseño; efecto **sin medir** |
| I13 | **Lo que el dibujante, el autor y el extractor reciben exactamente.** Se leyó el prompt del dibujante y el del extractor, pero no el mensaje completo que se envía en cada llamada real. | — | **Auditar** (FI.1) |

#### FI.1 Registro de lo que de verdad pasa (primero, sin cambiar comportamiento)

| Tarea | Detalle | Salida verificable |
|---|---|---|
| FI.1.1 Traza de mensajes por llamada | Guardar, por plano y por rol (segmentador, extractor, director, autor, dibujante, corrector), el **mensaje exacto de sistema y de usuario**, los parámetros (`num_ctx`, temperatura, formato) y la respuesta cruda, en el informe del plano (solo local, bajo el modo de diagnóstico). Sin tocar prompts | `informe.llm_trace` o archivo por corrida; una prueba verifica que lo guardado coincide byte a byte con lo enviado al LLM simulado |
| FI.1.2 Medidor de tokens real | Contar tokens reales por rol (Ollama devuelve `prompt_eval_count` y `eval_count`) y compararlos con el presupuesto de `ESCENAS-DOS-ETAPAS.md` | Tabla por rol: tokens de sistema, de usuario, de salida y % del `num_ctx` |
| FI.1.3 Libro de hechos (*fact ledger*) | Para cada plano, extraer de la narración los **hechos visuales** de forma determinista: sujetos, objetos, atributos (color, cantidad, tamaño), lugar, acción y **negaciones**. Luego medir en cada etapa cuántos sobreviven: concepto del segmentador → dirección → spec → PNG (`sujeto, objeto, atributo, lugar, negación`). Responde «¿dónde murió cada dato?» | Informe por plano y agregado: `fact_survival` por etapa; histograma de la etapa donde más se pierde |
| FI.1.4 Auditoría de contradicciones | Revisión escrita, por rol, de cada par de instrucciones en tensión (I3) y de los ejemplos (I5), con su corrección propuesta | Documento corto + prueba que falla si un prompt supera su presupuesto de tokens |
| FI.1.5 Línea base de información | Con la traza y el libro de hechos, correr los casos de F0 y registrar dónde se pierde cada dato **antes** de intervenir | Fila en el registro de iteraciones (§7 del protocolo) |

Métricas nuevas (se suman a las de F0): `fact_survival` por etapa, `negation_violations` (algo negado que aparece), `attribute_match` (color/cantidad/tamaño correcto), `place_fidelity` (el lugar narrado coincide con el fondo), `prompt_tokens` por rol y `context_utilization` (parte del contexto que el director usó: ¿cita lo anterior?).

#### FI.2 Darle al modelo lo que le falta (una variable por vuelta, en este orden)

| Orden | Cambio | Qué corrige | Cómo se mide |
|---|---|---|---|
| FI.2.1 | **Contexto de secuencia en el brief** (contrato aditivo, hash incluido): `position` (plano k de N y fase), `premise` (la idea del video resumida a ≤200 caracteres), `previous` (los dos planos anteriores: narración corta y **lo que se mostró**: plano, sujeto, lugar, elementos clave, tomado de la spec ya generada), `next` (concepto del siguiente) y `already_shown` (sujetos, lugares y objetos usados en los últimos 3 planos). Presupuesto estimado +150 a 250 tokens: cabe en el ≤1 100 del director (medido 725) | I1; repetición (R3) | `dup_in_window`, `frame_novelty`, `context_utilization`; el director deja de repetir sin que Rust lo fuerce |
| FI.2.2 | **Hoja de hechos del plano** (determinista, con opción de un paso corto del LLM validado por Rust): `sujeto`, `acción`, `objetos`, `atributos` (color, cantidad, tamaño), `lugar`, `ausentes` (negaciones: «sin llave»), `cambia` (qué cambia respecto del plano anterior). Cada hecho debe poder encontrarse en la narración o ser derivable; Rust descarta lo inventado. Se entrega al director **antes** del catálogo | I2, I9 (negación, color, cantidad) | `fact_survival` director→spec; `negation_violations` = 0; `attribute_match` |
| FI.2.3 | **Desacoplar el lugar del catálogo**: el director recibe los **lugares de la memoria del guion** (con luz, hora y clima) y escribe `place` libre; Rust lo mapea al fondo más cercano o a un fondo dibujado localmente, y registra la distancia. Los 6 ambientes pasan a ser un recurso, no un límite | I6, T4 (fondo repetido) | `place_fidelity`; reutilización de fondo solo si el lugar es el mismo |
| FI.2.4 | **Higiene del prompt**: núcleo estable ≤600 tokens (sujeto y acción, forma de la información, plano, restricciones) y **módulos condicionales** (elipsis, recorridos, criaturas, detalle) que se inyectan solo cuando un disparador determinista los pide. Se eliminan las contradicciones de FI.1.4. Ejemplos reequilibrados: al menos uno de sujeto no humano, uno con lugar fuera del catálogo, uno con negación, uno de dato numérico, uno de diálogo, uno de continuación (usa `previous`) | I3, I4, I5 | `prompt_tokens` ↓, válidas al 1.er intento ≥ línea base, cobertura en la comprobación nueva |
| FI.2.5 | **Identidad completa y estructurada**: en vez del corte por «después/luego», rasgos como campos (edad, pelo, ropa, accesorios, color) y los que el catálogo no dibuja se envían igual al dibujante local en lugar de perderse | I8, I10 | `attribute_match` en personajes |
| FI.2.6 | **Reintento con la razón completa**: el hallazgo que provoca el reintento incluye qué se perdió, dónde y qué dato exacto («falta: llave inglesa; la narración dice “sin llave”»), sin truncar a 4 y sin «…» | I10, I11 | Tasa de corrección en el segundo intento |
| FI.2.7 | **Idioma coherente**: probar rasgos en español frente a inglés para un 4B (una variable, A/B) y quedarse con lo que mida mejor | I12 | `attribute_match` |
| FI.2.8 | **Segmentador con campos visuales** (solo si FI.2.1 y FI.2.2 no bastan): `sujeto`, `acción`, `lugar`, `cambia` por nodo, en salidas cortas y cerradas. Se deja para el final porque agranda la salida de un 4B y toca el contrato de `Beat` | I2 | Comparar con la hoja de hechos determinista |

Reglas de esta fase: no se cambia el prompt y el contexto en la misma vuelta; cada cambio nace con su prueba que **fija el mensaje exacto** (comparación de texto contra un archivo guardado) para que nadie vuelva a degradarlo sin querer; todo lo que se pierda de forma intencional queda como hallazgo visible, nunca en silencio.

Criterio de salida de FI: en la comprobación nueva (≥3 corridas, ≥2 modelos), `fact_survival` director→spec ≥ 85 % de los hechos del plano, `negation_violations` = 0, `dup_in_window` = 0 **gracias al contexto** (sin depender del bloqueo de F5.2), y prompts dentro de su presupuesto de tokens. Las cifras son metas propuestas; se calibran con la línea base FI.1.5.

### F0. Medición antes de tocar nada (preparar el terreno)

Objetivo: que cada fase siguiente se pueda demostrar con números y no con «parece mejor».

| Tarea | Detalle | Salida verificable |
|---|---|---|
| F0.1 Conjunto nuevo de casos | Escribir **antes** de cambiar el sistema 12 ideas nuevas de 3 a 5 planos: animales raros, máquinas, oficios, fenómenos, objetos históricos, 2 o 3 entidades nuevas por escena, un dato numérico, un diálogo, un explicador abstracto. Congelarlas. Las existentes (`ideas-ineditas.json`, `inedito-escenas.json`) pasan a regresión cuando se usen para decidir | Fixtures nuevas en `bench/fidelidad/fixtures/` con hash registrado |
| F0.2 Métricas automáticas de spec | Implementar las del protocolo §5: `subject_present`, `irrelevant_icon_rate`, `empty_frame_rate`, `gap_rate`, `drawing_unavailable_rate`, `fallback_honest`. Añadir `sticker_rate` (elementos con altura < umbral del lienzo que son el sujeto narrado) | Script/Rust con pruebas; reporte JSON por corrida |
| F0.3 Métricas sobre la imagen | `subject_area`: fracción del lienzo del sujeto o dibujo principal; `frame_novelty`: distancia de hash perceptual (dHash/pHash) entre PNG consecutivos; `dup_in_window`: pares casi idénticos en una ventana de 5 planos | Función en Rust o Python reutilizable en el arnés y en el pipeline (F7) |
| F0.4 Contadores del arnés | Arreglar los tokens/llamadas que salen en 0 con el proxy (o leerlos de `server.log`) | Tiempo, tokens y llamadas por plano en el resumen |
| F0.5 Rúbrica ciega | Hoja de contacto sin etiquetas, rúbrica 0 a 2 (sujeto, acción, objeto clave, lugar, ausencia de ajenos) y nota con código F1–F10; dos tandas separadas | Plantilla y script que baraja y oculta la versión |
| F0.6 Línea base | ≥3 corridas del conjunto nuevo con el árbol limpio, **dos modelos** (Qwen3-4B instruct y otro de familia distinta que quepa en 8 GB; registrar *digest*, cuantización y contexto) | Fila en el registro de iteraciones del protocolo §11 |
| F0.7 Secuencias largas | Un guion de 20+ planos para medir repetición (R3), no solo 3 planos por idea | Caso largo en el banco |

Reglas de entorno (CLAUDE.md): usar el directorio de compilación compartido `~/.cache/cargo-target`, sin `.target-*` propios, borrar el worktree al terminar. Un solo modelo cargado a la vez en Ollama.

### F1. Cortar lo malo: marcador honesto y fin de las pegatinas

Ataca C1, C2, parte de C4. Es la fase con mejor relación valor/esfuerzo: no requiere que el modelo dibuje mejor, solo que el sistema deje de aceptar basura.

| Tarea | Detalle | Prueba |
|---|---|---|
| F1.1 Promover avisos a política | `catalog_gap` sobre el **sujeto principal** y `local_drawing_unavailable` dejan de ser informativos: disparan el camino «sujeto no representado» (F2.3 y marcador). Siguen siendo informativos para detalles secundarios, que simplemente se omiten sin relleno | Prueba: un plano con pulpo sin dibujo → no sale persona con teclado |
| F1.2 Marcador honesto (nivel 0) | Componente compilado por Rust: silueta grande y neutra del sujeto (ocupa el mínimo de escala del héroe) con el **nombre** del sujeto legible; nunca una persona. Se marca el plano «requiere atención» en el editor v9 con el motivo | Instantánea visual por preset; el `fallback_honest` de F0.2 pasa |
| F1.3 Umbral de recuperación de iconos por término principal | Un icono solo se acepta si su término principal (no un alias genérico) aparece en la narración o en la memoria. Lista de alias peligrosos («cuenta», «aire», «cosa»…) revisada contra el glosario | `irrelevant_icon_rate` baja a 0 en el conjunto de regresión conocido (pulmones, «?», hoja) |
| F1.4 Piso de tamaño | Ningún elemento que **cuenta el plano** se renderiza por debajo del piso (propuesta inicial: 18 % del alto del lienzo); si no cabe, se escala o se descarta, no se deja diminuto. Los iconos decorativos pasan a máximo 2 por plano y nunca tapan la cara del héroe | Prueba de composición en vertical, cuadrado y horizontal; `sticker_rate` = 0 |
| F1.5 Guardia de cuadro vacío | Si tras componer queda solo título (F3), no se acepta: se aplica el marcador o un reintento | `empty_frame_rate` = 0 |
| F1.6 Personaje ajeno | Un personaje humano solo aparece si la narración o la memoria lo pide. Quitar el «héroe por defecto» cuando el sujeto no es humano | Casos pulpo, robot, astronauta |

Criterio de salida F1 (en la comprobación nueva, 3 corridas): `sticker_rate` = 0, `irrelevant_icon_rate` = 0, `empty_frame_rate` = 0, `fallback_honest` = 100 %. **Es posible que `subject_present` aún sea bajo**; F1 solo garantiza que lo que falta se ve como falta, no como disfraz.

### F2. Sujeto primero y reintento guiado

Ataca F1/F5/F7 de la taxonomía (sustitución, objeto equivocado, acción ausente).

| Tarea | Detalle | Prueba |
|---|---|---|
| F2.1 Campo `subject` obligatorio en la dirección | El director emite primero, con salida cerrada, `subject` (id de entidad o clase), `verb` y `place`; el resto se calcula después. Contrato aditivo (`serde(default)`; proyectos antiguos abren igual) | Esquema + prueba de compatibilidad con proyectos v14/v15 |
| F2.2 Validación de que el sujeto está en la spec | Rust comprueba que existe un elemento (personaje, atuendo, prop, símbolo, plantilla o dibujo local) que lo representa, con tamaño ≥ piso | `subject_present` calculado en producción, no solo en el banco |
| F2.3 Reintento único con retroalimentación puntual | «falta: pulpo; sujeto: e2; acción: tocar piano». Luego plantilla paramétrica (F4), luego marcador honesto (F1.2) | Prueba con LLM simulado que falla y se recupera |
| F2.4 Acción visible | Para el verbo del plano, la spec debe contener la pose, el contacto o la relación que lo expresa (p. ej. «toca el piano» exige instrumento y contacto, no solo teclas) | Casos F7 del protocolo |
| F2.5 Atributos | Color, cantidad y estado de la narración pasan a la spec como parámetros y se verifican (F6 de la taxonomía) | Pluma azul azul; «tres carabelas» dibuja tres |

### F3. Entidades y plan por beat (memoria extendida como fuente única)

Ataca C3 y C5. Es el cambio de modelo de datos; sigue lo ya diseñado en [ESTILOS-Y-ENTIDADES](ESTILOS-Y-ENTIDADES.md) (rebanadas E1, E2, E4b, E4c, E5, E5b, reservado para contrato v16).

| Tarea | Detalle | Prueba |
|---|---|---|
| F3.1 Saneador de entidades en Rust (E1) | Porte de `bench/entidades/sanear.py`; límites; las 35 cargas hostiles rechazadas | `cargo test` + `scripts/check-security.sh` en verde |
| F3.2 Contrato v16 aditivo (E2) | `StoryContinuity.entities` con `kind` (persona, animal, vehículo, edificio, lugar, objeto, criatura, máquina) y descripción visual estructurada; migración determinista; todo con `serde(default)` | Un proyecto v14/v15 abre sin cambios |
| F3.3 Extractor ampliado (E4b) | El prompt de memoria devuelve entidades estructuradas con **respaldo determinista** (sustantivos y nombres propios de la narración) si el 4B falla | % de entidades mencionadas que la memoria recupera (propuesta ≥85 % con LLM, ≥60 % solo léxico: se mide) |
| F3.4 Segmentación con plan (E4c) | Por beat: quién (ids), dónde, estado, lado, profundidad. Rust deriva la escala y arrastra el estado; el director **parte de este plan**. «Se acerca un carro» = misma entidad en `far` y luego `near` | Prueba determinista: beat k lejos, k+1 cerca, sin que el director lo escriba |
| F3.5 Cobertura contra la memoria (E5b) | `entity_missing`, `entity_unknown`, `entity_extra`, `entity_gap`; reintento puntual | Falla sin el carro, pasa con él |
| F3.6 Pantalla de entidades (E6, versión mínima) | Antes de generar imágenes: ver entidades, editarlas, «usar tal cual» a un clic | UI: editar un color cambia solo esa entidad |

### F4. Dibujo por clases y escena integrada

Ataca C4 y C7. Aquí es donde el LLM local «sabe cómo son las cosas»: **elige clase y rasgos, el código dibuja**.

| Tarea | Detalle | Prueba |
|---|---|---|
| F4.1 Plantillas paramétricas por clase (E4) | Portar y ampliar las 12 de `bench/entidades/plantillas.py` a Rust: cuadrúpedo, ave, pez/cefalópodo, vehículo terrestre/aéreo/acuático, máquina/robot, edificio, mueble, herramienta, persona con rig. Una salida `{template, params}` por entidad (≈35 tokens). Clase nueva = plantilla nueva, o SVG de modelo mayor, o marcador honesto | 14 entidades del banco con 100 % de SVG válido y render no vacío; instantáneas por preset |
| F4.2 Cascada de resolución | catálogo del preset → plantilla de clase → biblioteca de símbolos (con F1.3) → dibujo libre por capas → marcador honesto. Cada nivel registra su `resolved_by` para medir | Distribución de niveles en el informe |
| F4.3 Registro de entidades (E5) | Una entidad, un dibujo: se resuelve **una vez**, se guarda con id, hash y miniatura, y se reutiliza en todos los planos (consistencia R5). Versión de guion aprobada fija los hashes | La misma entidad en 5 escenas = mismo `sha256` |
| F4.4 Escena integrada | Dejar el «héroe + slots»: componer **fondo por lugar** (de la entidad `lugar`), **suelo/horizonte**, **escala relativa** entre entidades (un barco sobre agua, un carro en una calle) y **relaciones** (sobre, dentro, junto a, entrando) con geometría de Rust. Se extiende la geometría de recorridos y obstáculos que ya existe en dibujo local | Casos «tres carabelas cruzan el océano», «baja la harina», «el faro guía una barca» |
| F4.5 Más de un dibujo por plano | Hoy uno; pasar a hasta 3 cuando la narración nombra dos o tres sujetos nuevos, con presupuesto de tiempo | Caso con 2 entidades nuevas |
| F4.6 Ortografía de títulos | Verificar cada palabra con diccionario español y corregir por distancia de edición o regenerar el título desde la narración (F9 de la taxonomía) | 0 palabras fuera de diccionario en el conjunto nuevo |
| F4.7 Estilos | Que las plantillas rendericen en los presets existentes (simple, stickman, pixel, HUD, flat-night); paquetes `tipografico`, `pixel` con ciudad persistente y `arquetipo` quedan para después de la primera entrega útil | Instantánea por preset |

### F5. Anti-repetición (R3)

Ataca C5. La parte determinista puede empezar justo tras F0, en paralelo con F1.

| Tarea | Detalle | Prueba |
|---|---|---|
| F5.1 Estado de escena y «cambio declarado» | Cada beat declara **qué cambia** respecto al anterior (sujeto, estado, lugar, plano, objeto). El segmentador lo emite; si no cambia nada narrable, se fusiona con el beat vecino o se marca | Caso largo (F0.7): cada plano con ≥1 cambio declarado |
| F5.2 Bloqueo, no aviso | `shot_repeats`, `template_streak`, `expression_stuck`, `palette_drift`, `repeats_previous` y `too_similar` pasan de aviso a **reintento obligatorio** con un cambio de plano/encuadre/atuendo/pose/lugar propuesto por Rust. Tope de reintentos y luego se acepta con marca | Prueba determinista sobre secuencias con repetición |
| F5.3 Presupuesto de variedad | Reglas numéricas sobre ventana móvil (p. ej. no más de 2 planos seguidos con el mismo fondo, no repetir el mismo rótulo, no repetir el mismo objeto decorativo sin cambio de estado), derivadas de los avisos reales del T4 | `dup_in_window` = 0 |
| F5.4 Hash perceptual sobre PNG | Tras capturar, comparar dHash/pHash con los 4 planos previos; si distancia < umbral, recomponer con otro encuadre. Barato (sin LLM) | `frame_novelty` por encima del umbral en el caso largo |
| F5.5 Lugar con identidad | Fondos por lugar **de la memoria** (no 6 genéricos): dos lugares distintos nunca comparten fondo; un mismo lugar siempre igual (continuidad) | T4 reproducido: reutilización de fondo solo cuando es el mismo lugar |
| F5.6 Rótulos | Un rótulo repetido o el reloj repetido sin cambio de hora se bloquean | Caso del video v1 |
| F5.7 Mejor de N (opcional) | Generar 2 o 3 candidatos de dirección y elegir el de mayor cobertura de sujeto y novedad. Se acepta más tiempo (calidad antes que velocidad) | Medir mejora vs. coste en tiempo |

### F6. Decodificación restringida y prompts

Transversal; reduce reintentos y errores de forma para que F1–F5 trabajen sobre salidas válidas.

| Tarea | Detalle | Prueba |
|---|---|---|
| F6.1 JSON Schema por rol (Ollama `format`) | Director, autor, dibujante, segmentador y extractor con enumeraciones cerradas (clases, verbos, planos, ids de entidades) | Válidas al 1.er intento ≥ línea base; tokens de salida por plano ↓ |
| F6.2 Orden de campos | «Qué ve el espectador» antes de la lista de elementos (*hipótesis*) | A/B con una sola variable |
| F6.3 Ejemplos variados | 4 a 6 ejemplos de temas distintos (acción física, abstracto, dato, emoción, diálogo, **sujeto no humano**) con contexto estable al inicio para caché de prefijo | Cobertura en la comprobación nueva |
| F6.4 Bloque BANNED | Lista fija: fondo vacío con cosas pequeñas, todo centrado, tres tarjetas en fila, icono pegatina como sujeto, persona sustituta | Revisión ciega |
| F6.5 No pedir aritmética ni conteo | Cantidades y duraciones las calcula Rust | Revisión de prompts |

### F7. Verificación sobre la imagen renderizada

| Tarea | Detalle | Prueba |
|---|---|---|
| F7.1 Comprobaciones post-captura | `subject_area` ≥ piso, `frame_novelty`, vacío y desbordes sobre el PNG | Integradas al pipeline; resultan en reintento (F2.3/F5.4) |
| F7.2 Juez visual opcional | Probar si un modelo de visión pequeño cabe en 8 GB **sin** coexistir con el LLM (un recurso pesado por turno). Si no cabe, queda solo como herramienta del arnés y del modo anfitrión | Medición de memoria y de acuerdo con la rúbrica humana antes de adoptarlo |
| F7.3 Informe al usuario | El editor muestra por plano: sujeto representado sí/no, nivel de resolución (plantilla, libre, marcador) y repetición detectada | UI + pruebas e2e del front |

### F8. Independiente del modelo y modo anfitrión

| Tarea | Detalle |
|---|---|
| F8.1 Matriz de modelos | Cada vuelta del ciclo se corre con ≥2 modelos locales; registrar *digest*, cuantización y contexto. Usar `[llm].scene_model` e `[llm].illustration_model` para aislar roles |
| F8.2 Niveles de capacidad | Un perfil con un modelo débil debe terminar en nivel 0 o 1 con calidad predecible; el modelo fuerte sube a 2 o 3. Sin trucos específicos de Qwen |
| F8.3 Modo anfitrión (MCP) | Un LLM grande de suscripción ejecuta director y dibujo (`entity.submit_svg` con el mismo saneador). Es la vía a calidad alta sin cargar la Mac. Diseño en `MCP-LLM-ANFITRION.md` |
| F8.4 Modelo mayor local | Retomar `exp/qwen-8b-escenas` (detenido) aplicado a dibujo de entidades y dirección, para medir el **techo** |

### F9. Ajuste fino (condicional)

Solo si, terminadas F1 a F6, existe una brecha medida entre Qwen3-4B con restricciones y el techo (F8.4). Orden de valor: director de escena, segmentador con plan, extractor de entidades, dibujo de entidades. Datos sintéticos con rejection sampling por validadores de Rust, DPO con salidas inválidas, ediciones reales **solo con consentimiento**. Revisar términos de uso del modelo maestro antes de entrenar. Detalle en la [guía de retoma §8](FIDELIDAD-VISUAL-GUIA-DE-RETOMA.md).

## 6. Pruebas y regresión por fase

- **Automáticas:** pruebas unitarias en los crates `ferimenty-playbook`, `ferimenty-scene`, `ferimenty-app` (hoy 151 en los crates de escenas), pruebas de composición en tres aspectos, `scripts/check-security.sh` (obligatorio al tocar saneadores o SVG), `python3 -I scripts/check-doc-links.py`.
- **Hostiles:** todo SVG que venga de un LLM o de un host MCP es entrada no confiable: saneador, CSP y las 35 cargas de `test_sanear.py` portadas.
- **Visuales:** instantáneas por preset y hoja de contacto con la rúbrica ciega.
- **Compatibilidad:** un proyecto v14 y uno v15 abren sin cambios tras cada contrato aditivo.
- **Generalización:** el conjunto de F0.1 no se usa para ajustar; al «quemarse», se reemplaza (rotación).

## 7. Cómo se trabaja cada vuelta

1. Elegir **un** código de fallo (empezar F1, F2, F3 de la taxonomía) y **un** cambio.
2. Correr el conjunto nuevo ≥3 veces con ≥2 modelos y la regresión.
3. Rúbrica ciega sobre las hojas.
4. Conservar, ajustar o **revertir** (si no mejora el fallo elegido, se revierte aunque parezca mejor).
5. Registrar en `docs/continuidad.md` (decisión, resultado, comando, entorno, evidencia, pendientes) y una fila en el registro de iteraciones del protocolo.
6. `cargo test`, seguridad, enlaces. Compilar con el directorio compartido; no dejar `target/`, `node_modules/` ni `build/` en worktrees; borrar el worktree al terminar.

## 8. Trabajo en paralelo: Claude (agente A) y Codex (agente B)

Dos agentes trabajan a la vez, cada uno en su rama y su worktree, sobre áreas del código **distintas**, y se juntan en puntos de sincronización fijos. El reparto sigue una línea natural del problema: **A se ocupa de lo que entra al LLM** (qué lee, qué contexto recibe, qué memoria tiene) y **B de lo que sale y se dibuja** (qué se acepta, cómo se compone y se renderiza, qué se ve en la imagen). Codex ya escribió buena parte del dibujo local y la composición (commit `7d6b772` y anteriores), así que B continúa sobre código que conoce; A trabaja sobre prompts, brief y memoria.

### 8.1 Reparto

| Agente | Área | Fases | Archivos propios (nadie más los edita sin avisar) |
|---|---|---|---|
| **A (Claude)** | Canal de información, memoria, entidades, prompts y esquemas | **FI completa**, F2 (sujeto primero y reintento guiado), F3 (entidades y plan por beat), F6 (esquemas y prompts), F5.1 y F5.5 (cambio declarado y lugar con identidad), F8.1–F8.2 | `crates/ferimenty-playbook/src/{brief,fidelity}.rs`, `crates/ferimenty-playbook/assets/prompts/*`, `crates/ferimenty-domain/src/model/{brief,beat,script}.rs`, `crates/ferimenty-app/src/stages/{segment,scenes,script}.rs`, `crates/ferimenty-app/src/memory.rs`, nueva traza de mensajes, `bench/fidelidad/` (libro de hechos y métricas de spec) |
| **B (Codex)** | Salida, composición, dibujo y verificación sobre la imagen | F1 (marcador honesto, fin de pegatinas, piso de tamaño, iconos, cuadro vacío), F4 (plantillas por clase, cascada, registro, escena integrada, ortografía de títulos), F5.2–F5.4 y F5.6 (bloqueo, presupuesto de variedad, hash perceptual, rótulos), F7 | `crates/ferimenty-scene/src/*`, `crates/ferimenty-app/src/stages/scene_{drawing,drawing_shapes,look,mechanism,staging}.rs`, `crates/ferimenty-playbook/src/icons.rs`, `tools/biblioteca/`, `bench/entidades/`, nuevo `ferimenty-scene/src/image_metrics.rs`, hojas de contacto y arnés visual |
| **Compartido** | Contratos, medición y documentación | F0, F8.3–F8.4, F9, informe final | `crates/ferimenty-domain/src/model/scene.rs` (solo el commit S0 de contratos), `scripts/e2e-*.py`, `docs/` |

Regla de oro: **nadie edita un archivo del otro**. Si A necesita un cambio en el área de B (o al revés), lo pide como una petición corta en el tablero (§8.4) con el comportamiento esperado y una prueba; el dueño del archivo lo implementa.

### 8.2 Contratos de interfaz (punto S0, antes de empezar a divergir)

Lo que A produce y B consume, y viceversa, se fija en **un solo commit inicial (S0)** que hace A y se fusiona primero; así ambos arrancan con los mismos tipos y no hay conflictos de fusión por cambios en el dominio:

| Contrato | Productor | Consumidor | Forma (aditiva, `serde(default)`, compatible con v14 y v15) |
|---|---|---|---|
| `SceneBrief` v2 con `position`, `premise`, `previous`, `next`, `already_shown`, hoja de hechos | A | B (lo lee el dibujante y el marcador) | Campos opcionales en `domain/model/brief.rs`; entran al `hash` |
| `SceneDirection.subject` obligatorio y `facts` | A | B | Ídem en la dirección |
| `SceneSpec.resolution`: `resolved_by` (`catalog`, `symbol`, `template`, `free`, `placeholder`) y `placeholder` (`subject`, `reason`) | **B decide el valor**, A lo consume en los reintentos | A | Campos opcionales en `scene.rs`, creados vacíos en S0 |
| Informe de métricas por plano y por corrida: `MetricsReport` JSON con los nombres de la §9 | A (spec y libro de hechos), B (imagen) | ambos y el informe final | Esquema JSON fijo en S0; cada agente rellena sus claves |
| Hallazgos bloqueantes frente a informativos | A define la política (`BLOCKING_CODES`) | B (emite los códigos) | Lista en `scenes.rs` creada en S0 |

Cualquier cambio posterior a un contrato de S0 se anuncia en el tablero y se fusiona solo por quien lo definió.

### 8.3 Paquetes de trabajo y dependencias

| ID | Paquete | Agente | Depende de | Se puede hacer a la vez que | Estado |
|---|---|---|---|---|---|
| WP0 | **S0**: contratos de interfaz y esquema de métricas (un solo commit) | A | — | — (es lo primero y lo único bloqueante) | fusionado en `main` (`6052b05`) |
| A1 | FI.1.1 traza de mensajes y FI.1.2 medidor de tokens | A | S0 | B1, B2 | fusionado (`b6f4c7e`); sin revisión de B todavía |
| A2 | FI.1.3 libro de hechos y métricas de spec (`subject_present`, `irrelevant_icon_rate`, `fact_survival`…) | A | S0 | B2 | fusionado (`f0dd142`); sin revisión de B todavía |
| A3 | FI.1.4 auditoría de contradicciones y FI.1.5 línea base de información | A | A1, A2 | B3 | listo para fusionar (rama `plan/info-a3`): auditoría, prueba de presupuesto y línea base; falta la revisión de B |
| A4 | **FI.2.1** contexto de secuencia · **FI.2.2** hoja de hechos · **FI.2.3** lugar libre | A | A3 | B4, B5 | en curso: banderas apagadas y sin medir con modelo real: **FI.2.1** `FERIMENTY_SCENE_SEQUENCE_CONTEXT`, **FI.2.2** `FERIMENTY_SCENE_FACT_SHEET`, **FI.2.3** `FERIMENTY_SCENE_FREE_PLACE` (solo contexto), **C11** `FERIMENTY_SCRIPT_KEEP_SUBJECT` y **FI.2.4** `FERIMENTY_SCENE_PROMPT_V2` (prompt v2 del director con módulos); siguen FI.2.5 a FI.2.7 y la medición de cada bandera por separado |
| A5 | FI.2.4 higiene del prompt y ejemplos · FI.2.5 identidad · FI.2.6 reintento con razón | A | A4 | B5, B6 | pendiente |
| A6 | F2 sujeto primero y reintento guiado (usa `resolved_by` de B) | A | A4, B3 | B6 | pendiente |
| A7 | F3 entidades, extractor ampliado, plan por beat | A | A5 | B7 | pendiente |
| A8 | F6 esquemas JSON por rol | A | A5 | B7 | pendiente |
| F0.6 | Línea base sobre el conjunto F0.1 congelado | B | B1, B2, F0.1 | A1, A2 | seis repeticiones verificadas, 265 PNG y tres fallos de proyecto; quedan la puntuación ciega y las referencias de sujeto |
| B1 | Métricas sobre la imagen: `subject_area`, `frame_novelty` (dHash/pHash), `dup_in_window`, vacío (F0.3) | B | S0 | A1, A2 | fusionado (`1c29815`); revisado por A en `674b602`; falta que B produzca las PNG de referencia (condición de B3/F7.1) |
| B2 | Arnés: contadores de tokens, hoja de contacto **ciega**, rúbrica (F0.4, F0.5) | B | S0 | A1, A2 | fusionado (`1c29815`); revisado por A; evaluación ciega y regresión con modelo real pendientes |
| B3 | **F1** marcador honesto, piso de tamaño, umbral de iconos, cuadro vacío, personaje ajeno | B | S0 | A3 | integrado con el guardia apagado por defecto; corrección de sujeto, paisaje y reparto revisada por A y fusionada (`42ded26`); comparación S1 pendiente |
| B4 | F5.2–F5.4 y F5.6: bloqueo de repetición, presupuesto de variedad, hash perceptual sobre PNG, rótulos | B | B1, B3 | A4 | fusionado tras bandera; F0.7 medido con Qwen y Chromium: 2 → 0 pares repetidos, novedad mínima 0,1094 → 0,1250, costo de pared +67 % y ninguna recaptura ganadora; S1 en curso
| B5 | F4.1–F4.2 plantillas por clase y cascada de resolución | B | B3 | A4, A5 | implementado en `plan/render-b5`, tras `FERIMENTY_SCENE_CLASS_TEMPLATES`; reproducción B2a con dos animales focales; pendiente revisión cruzada y evaluación ciega F0.2 |
| B6 | F4.3–F4.5 registro de entidades por hash, escena integrada, más de un dibujo | B | B5, A7 (para ids de entidad) | A6 | pendiente |
| B7 | F4.6–F4.7 ortografía, presets, y F7.1 verificación post-captura | B | B5 | A7, A8 | pendiente |
| INT | **Integración y verificación conjunta** (§8.6) | A y B | A8, B7 | — | pendiente |
| petición B → A | Conectar la clase cerrada del director a B5 según [el contrato del sujeto](FIDELIDAD-CLASE-DEL-SUJETO.md) | A | B5 | M3 | Aceptación: con la bandera de clase activa, una dirección que nombra a Nadia como mamífero entrega la clase al selector, usa plantilla y retira el cuerpo humano. Conexión comprobada sobre `4f3504b` con Nadia y un proveedor simulado. Una clase desconocida se guarda como `otro`; falta el hallazgo informativo que exige el contrato. |
| petición B → A | Entregar los casos F0.1 para congelar el conjunto y revisar los diffs de B1 y B2 | A | S0 | B2 | Aceptación: se identifican los 12 casos de 3 a 5 planos y B puede registrar su hash antes de cambiar el render; A registra la revisión de cada diff por separado · **Atendida por A:** F0.1 en `bench/fidelidad/fixtures/f01-ideas-nuevas.json`, fusionado en `main` (congelado por B en continuidad con el SHA-256 completo `82c09506a29c1b7cc77a84f6b7bb6a7c47754b10b3b4f0803f27aa296c6fc118`); revisión de B1 y B2 registrada en `docs/continuidad.md` |
| petición B → A | Conectar el guardia B3 al punto de aceptación de `scenes.rs` y descartar `resolution` del LLM | A | B3 | A6 | Aceptación: con la bandera B3 activa y una respuesta simulada que propone una persona para un pulpo, `BLOCKING_CODES` activa el reintento por sujeto ausente, diminuto, cuadro vacío o repetición según la fase; `irrelevant_icon` queda informativo porque el guardia lo retira. Al agotarse, se persiste el marcador del pulpo en `resolution` y se captura. Aplicar el mismo criterio al regenerar. La bandera apagada conserva el camino habitual de autoría. · **Atendida por A** (rama `plan/info-s1`): un reintento del corrector con la razón exacta y, al agotarse, marcador y `resolution` persistidos; mismo `llm_loop` al regenerar; prueba `subject_guard_retry`; `AppConfig::subject_guard` sustituye la lectura directa del entorno en `fill_gap` (una línea en `scene_drawing.rs`) |
| petición B → A | Conectar B4 al punto de aceptación y captura de `scenes.rs` | A | B4 | A6 | Con `FERIMENTY_SCENE_REPEAT_GUARD=1`, evaluar el candidato contra los cuatro planos aprobados anteriores en orden de video, incluidos los que se conservan al regenerar un plano. Usar `continuity::repeat_findings` con la visibilidad real del título y elevar `repeats_previous` y `too_similar` a `repetition_blocked`. Probar un reencuadre o un reintento acotado según el hallazgo. Tras una captura repetida, `png_repeat_finding` y `reframe_repeat` permiten una sola recaptura; conservar la opción válida con menos duplicados, sin incluir intentos descartados en la ventana. Aceptación: PNG repetido, recaptura distinta, una sola recaptura, arte y hechos conservados; si persiste el duplicado, guardar advertencia. Con la bandera apagada queda la ruta habitual. · **Atendida por A** (`AppConfig::repeat_guard`): reintento único del autor y recaptura única reencuadrada en `scenes.rs`; prueba `repeat_guard`; falta que B mida el efecto con Chromium real sobre una secuencia real |
| petición B → A | Conservar el PNG original si la recaptura B4 es ilegible o inválida | A | B4 | S1 | Aceptación: una recaptura que devuelve éxito sin archivo o con PNG corrupto conserva la spec y el archivo originales. Si gana un PNG válido con menos duplicados, se conservan los hallazgos de captura de esa alternativa. Cubrir ambas ramas con un capturador controlado. · **Atendida por A** (`repeat_guard_capture`): una recaptura ilegible conserva spec y archivo originales; si gana una válida con menos duplicados se conservan los hallazgos de esa captura |
| petición B → A | Leer la resolución y el arte persistidos en el libro de hechos | A | B3, A2 | S1 | Aceptación: un marcador de pulpo cuenta como `fallback_honest=true`, `subject_present=false` y `empty_frame=false`; un icono retirado de la spec deja de contarse como dibujado aunque siga en `visual_action.resolved`. Validar ambas métricas con un caso simulado. · **Atendida por A** (`libro_hechos@2`): marcador = `fallback_honest` verdadero, `subject_present` falso y `empty_frame` falso; un icono retirado no cuenta; probado con casos simulados |
| petición B → A | Aplicar el acuerdo de C7 antes de medir FI.2.4 | A y B | A3 | A5 | Acordado: B conserva el respaldo de emoción en Rust y emite `composition_imposed` solo al cambiar la expresión. A revisa la instrucción redundante del autor en FI.2.4. Medir en una vuelta separada de B3. Aceptación: el caso neutral conserva su expresión sin aviso de cambio; una emoción que exige ajuste produce la expresión esperada y un aviso. |
| recurso S1 | Qwen y Llama, contraste de guardia y reintento con F0.1 | B | B3, A3 | — | barrido amplio pausado. Piloto 2026-12-05 desde 20:16:49 UTC, con evidencia en `pruebas/fidelidad-s1/`. repetición focalizada terminada el 2026-12-05 a las 20:57:11 UTC, con 3 de 3 casos recuperados y 11 PNG; turnos y estado en `pruebas/fidelidad-s1/fallos-f06/` |
| recurso B4/S1 | Comparación Chromium en T4 de 24 planos, seguida de S1 por bandera | B | B4 | — | T4 control 2026-12-05 23:11:05–23:47:25 UTC; B4 2026-12-05 23:47:25 a 2026-12-06 00:48:06 UTC, candado liberado por brazo. S1 comenzó a las 00:48:24 UTC y cambió a control histórico a las 02:53:32 UTC. F0.6 `771136e`, ocho controles nuevos y variantes en `0ff906a`; se conservan los controles piloto. Equivalencia pendiente de A. El dueño fijó un corte temprano de 48 variantes tras los ocho controles, con aviso y pausa para evaluar si amplía. Evidencia y candados por ejecución en `pruebas/fidelidad-s1/aislado-0ff906a/`. |
| recurso B3 | Chromium para la matriz de antes, después y referencia alineada | B | — | — | 2026-12-05 UTC, 19:20:36–19:21:07; candado liberado, Ollama vacío |
| recurso B3 | Ollama y Chromium para V01 con la bandera activa | B | — | — | 2026-12-05 UTC, 19:21:45–19:23:37; candado liberado, Ollama vacío |
| recurso B2 | Chromium para matriz B2 y S0 | B | — | — | 2026-12-04 UTC, 04:34:54–04:35:10 y 04:36:01–04:36:13; candado liberado, Ollama vacío |
| recurso B2 | Ollama y Chromium para V01 de regresión | B | — | — | 2026-12-04 UTC, 04:36:45–04:38:35; candado liberado, Ollama vacío |
| recurso F0.6 | Qwen en ajolote y pangolín, repetición 1 | B | — | A1 | 2026-12-04 UTC, 13:54:14–13:55:54 y 13:56:16–14:03:07; candado liberado y Ollama vacío tras cada caso. Siguientes turnos en `pruebas/fidelidad-f0/` por caso. |
| recurso F0.6 | Prueba aislada de concurrencia en Qwen | B | — | — | 2026-12-04 UTC, 21:25:05–21:28:00; candado liberado. Dos solicitudes fueron más lentas y el supervisor cortó el segundo par por aumento de swap. La línea base retomó la ejecución secuencial. |
| recurso F0.6 | Cierre de las corridas de Qwen y Llama | B | — | A1 | Qwen: 2026-12-04 13:54:14 UTC a 2026-12-05 00:55:52 UTC. Llama: 2026-12-05 00:56:16 a 06:36:51 UTC. Se incluyen pausas de los procesos dentro de cada intervalo. Turnos por caso en la evidencia local. Candado liberado y Ollama vacío al cierre. |


Lo que **no** se puede paralelizar: S0 (primero), y las dependencias cruzadas A6←B3 y B6←A7, donde el consumidor espera al productor. Esas dos esperas se amortiguan con el contrato S0 (el consumidor trabaja contra el tipo vacío y una prueba con datos simulados).

### 8.4 Cómo se coordinan (reglas operativas)

1. **Ramas y worktrees.** `plan/info-*` (A) y `plan/render-*` (B), cada una en su worktree. Se rebasan sobre `main` al menos una vez al día y antes de cada fusión. Un cambio por rama, pequeño y con su prueba. Al terminar, se borra el worktree y no queda `target/`, `node_modules/` ni `build/` dentro (regla de `CLAUDE.md`).
2. **Compilación.** Directorio compartido `~/.cache/cargo-target`, **sin** `CARGO_TARGET_DIR` propio ni `.target-*` (esto manda sobre lo que dicen las guías antiguas de fidelidad). Como Cargo bloquea el directorio, dos compilaciones a la vez se serializan; usar `-j2` y no lanzar pruebas pesadas mientras el otro compila.
3. **Un recurso pesado a la vez.** La Mac tiene 8 GB: **solo un agente** corre Ollama real o Chromium en cada momento. Se usa un candado `mkdir ~/.cache/ferimenty-bench.lock` (se libera con `rmdir` al terminar; si lleva más de 90 min, se pregunta antes de forzar) y cada uso se anota en el tablero con hora de inicio y fin. Las pruebas con modelo simulado no necesitan candado. Al terminar, `ollama ps` debe quedar vacío.
4. **Tablero.** `docs/contratos/PLAN-FIDELIDAD-IMAGEN-LLM-LOCAL.md` §8.3 mantiene el estado de cada paquete (`pendiente`, `en curso`, `listo para fusionar`, `fusionado`, `bloqueado por X`). Cada agente edita **solo sus filas** y lo hace en un commit aparte para no chocar. Las peticiones al otro agente van como filas «petición» con su prueba de aceptación.
5. **Fusión a `main`.** Se fusiona un paquete cuando: pasan `cargo test --locked` de los tres crates de escenas más el suyo, `scripts/check-security.sh`, `python3 -I scripts/check-doc-links.py` y los casos de regresión; y el otro agente ha leído el diff (revisión cruzada breve). Se fusiona de uno en uno; el segundo rebasa y re-prueba.
6. **Registro de continuidad.** Cada agente añade su entrada en `docs/continuidad.md` bajo su propio encabezado, con decisión, comando, entorno, evidencia y pendientes (`AGENTS.md`). Los conflictos de este archivo se resuelven conservando ambas entradas.
7. **Una variable por vuelta.** Vale para cada agente por separado y para el conjunto: si A cambia el contexto y B cambia el bloqueo en la misma corrida de medición, no se sabe qué mejoró. Las mediciones comparativas se hacen con **una sola** novedad activa (banderas de funcionalidad por cambio, apagadas por defecto hasta medirlas).
8. **Sin pisarse los casos.** El conjunto nuevo de F0.1 lo escribe A y lo congela B antes de que ninguno cambie el sistema; ninguno lo edita después de verlo.

### 8.5 Puntos de sincronización

| Punto | Cuándo | Qué se junta | Criterio para seguir |
|---|---|---|---|
| **S0** | Día 0 | Contratos de interfaz y esquema de métricas fusionados | Compila, pruebas verdes, proyectos v14/v15 abren |
| **S1** | Tras A3 y B3 | Línea base de información (A) + marcador honesto y piso de tamaño (B) | Medición conjunta: ya no hay pegatinas ni cuadros vacíos; sabemos **dónde se pierde** cada dato |
| **S2** | Tras A5 y B5 | Contexto, hechos y prompt nuevos (A) + plantillas y cascada (B) | Primera medición con ambos activos; comparar contra S1 con una novedad a la vez |
| **S3** | Tras A8 y B7 | Todo integrado | Entrada a INT |
| **INT** | Final | Verificación conjunta (§8.6) | Informe y decisión del dueño |

En cada punto se corre la comprobación nueva (≥3 corridas, ≥2 modelos) **una sola vez con el árbol fusionado**, y se anota el resultado en el registro de iteraciones del protocolo.

### 8.6 Integración y verificación final (cuando todo esté probado)

Solo se entra aquí cuando A8 y B7 están fusionados y cada paquete pasó sus pruebas. Pasos:

1. **Congelar** `main` (nadie fusiona salvo correcciones de INT) y construir el binario de release arm64 una sola vez, con el directorio compartido.
2. **Regresión completa:** `cargo test --locked` de todos los crates tocados, `scripts/check-security.sh`, `python3 -I scripts/check-doc-links.py`, los conjuntos de regresión (`dibujo-local.json`, `dibujo-libre.json`, `encuadres-nuevos.json`, `editorial-inedita.json`, `profundidad-y-fantasia.json`, `elipsis.json`, `proporciones.json`, `narraciones.json`, `narraciones-heldout.json`) y los proyectos v14/v15 de compatibilidad.
3. **Medición final contra la línea base de F0 y FI.1.5:** comprobación **nueva** y un **segundo conjunto fresco** que ningún agente haya visto (lo escribe el dueño o se genera una vez con temas distintos), con ≥3 corridas y ≥2 modelos. Un solo árbol, todo activado.
4. **Un recorrido de punta a punta** desde la idea hasta el MP4 con voz real, de 20 o más planos, que **nunca se ha hecho completo** según la guía de retoma §11. Se mira el video, no solo las hojas.
5. **Verificación cruzada y ciega:** A puntúa con la rúbrica las hojas de B sin etiquetas y B las de A (o el dueño, si prefiere). Se compara con la puntuación automática; si difieren mucho, se investiga la métrica.
6. **Informe** `docs/contratos/INFORME-FIDELIDAD-IMAGEN.md`: tabla antes/después por métrica (§9), por modelo y por conjunto, con el ruido de las corridas; qué sí y qué no se logró; fallos F1–F10 que persisten con ejemplos; tiempo y tokens por plano y por video; regresiones. Honestidad: lo que no mejoró se dice igual que lo que mejoró.
7. **Decisión del dueño** sobre qué banderas quedan activadas por defecto, qué se revierte y qué sigue (F9, estilos nuevos). Después se actualizan `docs/continuidad.md`, `docs/README.md`, el protocolo y el bundle de macOS, se borran los worktrees y se libera el candado.

## 9. Hitos y orden de entrega

Con dos agentes en paralelo, los hitos se leen por **línea de trabajo** y se encuentran en los puntos de sincronización:

| Hito | Línea A (información) | Línea B (salida y dibujo) | Qué notará el dueño | Esfuerzo orientativo* |
|---|---|---|---|---|
| **H0 (S0 a S1)** | S0, traza de mensajes, tokens, libro de hechos, auditoría, línea base de información | Métricas sobre imagen, arnés ciego, **F1 completo** (marcador, sin pegatinas, sin cuadros vacíos) | Se acabaron las pegatinas y las personas sustitutas; y hay un mapa de **dónde se pierde cada dato** | 6 a 9 días por línea, en paralelo |
| **H1 (S1 a S2)** | FI.2.1 a FI.2.3 (contexto de secuencia, hoja de hechos, lugar libre) y FI.2.4 (prompt) | Bloqueo de repetición y hash perceptual (F5.2–F5.4), plantillas por clase iniciales | El director ya sabe lo anterior: se repite mucho menos; las negaciones y los colores se respetan más; fondos distintos por lugar | 8 a 12 días por línea |
| **H2 (S2 a S3)** | FI.2.5–FI.2.6, F2 (sujeto primero), F3 (entidades), F6 | Cascada y registro de entidades, escena integrada, ortografía, verificación sobre imagen | Pulpo, robot, astronauta o faro **dibujados** y en su entorno; misma entidad igual en todos los planos | 14 a 20 días por línea |
| **INT** | Verificación conjunta | Verificación conjunta | Informe antes/después y un video completo revisado | 3 a 5 días |
| **H3** | F8.3–F8.4 (anfitrión y modelo mayor), F9 si procede | Estilos nuevos (pixel, tipográfico, arquetipo) | Más estilos y techo de calidad medido | decidir con datos |

\* Días-persona estimados sin medir, a partir de ESTILOS-Y-ENTIDADES §9 (≈34 días para su primera entrega útil). Con dos agentes, el calendario baja aproximadamente a la mitad **si** las dependencias cruzadas (A6←B3, B6←A7) no bloquean; no es una promesa.

**Primera entrega útil recomendada:** H0 completo (A y B a la vez, ≈ 6 a 9 días de calendario). Ya resuelve lo que el dueño describió como inaceptable (pegatinas, vacío, personas sustitutas) **y** deja medido dónde se pierde la información, que es lo que decide el resto del plan.

## 10. Criterios de salida (propuestos; el dueño los calibra)

Sobre la **comprobación nueva** (12 ideas, ≥3 corridas, ≥2 modelos locales):

| Métrica | Tras H0 (S1) | Tras H1 (S2) | Tras H2 (S3) | INT (final) |
|---|---|---|---|---|
| `sticker_rate` | 0 | 0 | 0 | 0 |
| `irrelevant_icon_rate` | 0 | 0 | 0 | 0 |
| `empty_frame_rate` | 0 | 0 | 0 | 0 |
| `fallback_honest` (cuando hay hueco) | 100 % | 100 % | 100 % | 100 % |
| `dup_in_window` (secuencia de 20+ planos) | medido | 0 | 0 | 0 |
| `fact_survival` director→spec (FI) | medido (línea base) | ≥ 70 % | ≥ 85 % | ≥ 85 % |
| `negation_violations` | medido | 0 | 0 | 0 |
| `attribute_match` (color, cantidad, tamaño) | medido | ≥ 70 % | ≥ 85 % | ≥ 85 % |
| `place_fidelity` | medido | ≥ 60 % | ≥ 75 % | ≥ 75 % |
| Prompts dentro de su presupuesto de tokens | medido | sí | sí | sí |
| `subject_present` | sin exigir | ≥ 50 % | ≥ 70 % | ≥ 85 % |
| Rúbrica ciega: planos con sujeto + acción correctos (puntaje 2 en ambos) | sin exigir | ≥ 35 % | ≥ 55 % | ≥ 75 % |
| Válidas al 1.er intento | ≥ línea base | ≥ línea base | ≥ línea base | ≥ 70 % |
| Misma entidad, mismo `sha256` en todos los planos | — | — | 100 % | 100 % |
| Seguridad y regresión | verde | verde | verde | verde |

Los porcentajes de `subject_present` y rúbrica son **metas propuestas, no medidas**: y los de FI se confirman o se ajustan al cerrar la línea base de información (FI.1.5).

## 11. Decisiones que necesito del dueño antes de empezar

1. **Piso de tamaño** del sujeto y de los objetos clave (propuesta: 18 % del alto) y máximo de iconos decorativos por plano (propuesta: 2).
2. **Marcador honesto:** ¿silueta con nombre (propuesto) o tarjeta tipográfica? ¿Se acepta que un plano así salga en el video final o se bloquea la exportación hasta resolverlo?
3. **Estilo por defecto** cuando no hay señales (¿`personas`?) y qué paquetes entran primero (pixel, tipográfico, arquetipo son arte propio).
4. **Tiempo por plano aceptable:** F5.7 (mejor de N) y los reintentos suman tiempo; «calidad antes que velocidad» ya está decidido, pero ¿hay un tope por video?
5. **Segundo modelo local** para la matriz (¿cuál cabe y se quiere soportar?) y si se autoriza descargarlo.
6. **Pantalla de entidades:** obligatoria u opcional («usar tal cual» a un clic, propuesto).
7. **Juez visual con modelo de visión:** ¿se explora (F7.2) o se descarta por memoria?
8. **Orden de contratos** v15 (densidad), v16 (entidades) y modo anfitrión.
9. **Reparto A/B:** ¿aprobado tal cual (A = canal de información, memoria y prompts; B = salida, composición, dibujo e imagen)? ¿Quién puede fusionar a `main` y quién hace la revisión cruzada?
10. **Candado de recursos:** ¿se acepta que solo un agente use Ollama o Chromium a la vez, con turnos anotados en el tablero?
11. **Segundo conjunto fresco** para la verificación final: ¿lo escribes tú (recomendado, para que ninguno de los dos lo haya visto) o se genera una vez?
12. **Registro de mensajes del LLM (FI.1.1):** guarda texto del usuario y del guion en el informe local del plano; ¿se deja solo en modo diagnóstico (propuesto) y se borra al exportar?

## 12. Riesgos y qué no se promete

- **Un 4B no dibuja SVG libre fiable** (medido). El plan no depende de eso: depende de plantillas por clase y del marcador honesto. Una clase sin plantilla y sin modelo mayor terminará en marcador honesto, no en un dibujo.
- **Plantillas = arte a mano:** cada clase nueva cuesta una plantilla. Las 12 iniciales cubren las 14 entidades de la prueba; la cobertura real de ideas abiertas es desconocida y se mide en F0/F4.
- **Sobreajuste a los casos:** ya ocurrió en la ronda 4. Mitigación: conjuntos congelados y rotación.
- **Ruido de medición:** una sola corrida por caso no basta; mínimo 3 y el estado de carga de la Mac registrado.
- **Aumento de tiempo** por reintentos y verificación de imagen; se mide en cada vuelta.
- **Seguridad:** el SVG de LLM y de hosts MCP es entrada no confiable; ninguna fase se cierra sin `check-security.sh`.
- **Deriva de contratos:** cambiar catálogo o esquema invalida datos de ajuste fino; versionar prompt, catálogo y esquema.
- **No se promete** que cualquier idea abierta salga ilustrada perfecta con un 4B: se promete que sale **fiel o declarada como pendiente**, nunca disfrazada.

## 13. Archivos que se tocarán (referencia rápida)

| Área | Archivos |
|---|---|
| Política de avisos y reintentos | `crates/ferimenty-app/src/stages/scenes.rs`, `crates/ferimenty-playbook/src/fidelity.rs` |
| Marcador, tamaño, composición | `crates/ferimenty-scene/src/{composition,fallback,compile,layout}.rs` |
| Iconos | `crates/ferimenty-playbook/src/icons.rs`, `tools/biblioteca/` (glosario y alias) |
| Dibujo local y plantillas | `crates/ferimenty-app/src/stages/{scene_drawing,scene_drawing_shapes,scene_look,scene_mechanism,scene_staging}.rs`, nuevo módulo de plantillas portado de `bench/entidades/plantillas.py` |
| Memoria y entidades | `crates/ferimenty-domain/src/model/{script,scene,beat}.rs`, `crates/ferimenty-playbook/src/brief.rs`, `prompts/extractor_memoria.md` |
| Segmentación y secuencia | `crates/ferimenty-app/src/stages/segment.rs`, `crates/ferimenty-scene/src/continuity.rs`, `prompts/segmentador.md` |
| Prompts | `crates/ferimenty-playbook/assets/prompts/{director_escena,autor_escena_dos_etapas,dibujante_escena,criterio_visual}.md` |
| Medición | `bench/fidelidad/`, `bench/entidades/`, `scripts/e2e-ideas-inedito.py`, `scripts/e2e-video-dialogue.py` |
| Docs a actualizar al implementar | `docs/continuidad.md`, `docs/README.md`, este plan, el protocolo (§11), contratos `CAMBIO-N.md` de los contratos aditivos |
| petición A → B | Corregir la elección del sujeto de la guardia (hallazgo de los tres casos recuperados) | B | B3 | S1 | Aceptación con los proyectos guardados de `pruebas/fidelidad-s1/fallos-f06/`: `luthier b05` («taller») y `aurora b01` («lago helado») sin marcador porque un lugar o paisaje no es sujeto; `ajolote b03` sin marcador «Rocío» (no se usa un nombre del reparto solo por mencionarse); la figura de `direction.cast` (Julia) no se retira aunque `brief.cast` no la liste. A fijará el sujeto con la narración y el contexto en FI.2.2. · **Atendida por B** y revisada por A (`42ded26`): acceptance reproducida sobre los proyectos reales |
