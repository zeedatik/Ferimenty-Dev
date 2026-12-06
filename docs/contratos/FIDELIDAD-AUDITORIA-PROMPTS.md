# Auditoría de prompts: contradicciones, ejemplos y tamaño (FI.1.4)

Estado: **vivo** (2026-12-05). Revisión escrita de los prompts de sistema que alimentan al LLM en el [plan de fidelidad](PLAN-FIDELIDAD-IMAGEN-LLM-LOCAL.md), con la corrección propuesta y la tarea de FI.2 que la aplica. **No cambia ningún prompt**: una variable por vuelta, y primero se mide ([línea base de información](#línea-base-de-información-fi15)). Fuente: `crates/ferimenty-playbook/assets/prompts/*.md` en `main` y las trazas de [ESCENAS-DOS-ETAPAS](ESCENAS-DOS-ETAPAS.md#traza-de-diagnóstico-del-llm-fi11-y-fi12).

Lo que sí se fija ya: una prueba (`cargo test -p ferimenty-playbook --test prompt_budget`) impide que un prompt de sistema **crezca** por encima de su tamaño actual. Es un trinquete, no una meta.

## Tamaño frente al presupuesto documentado

Estimación a 3 caracteres por token, como el presupuesto de ESCENAS-DOS-ETAPAS; en esta Mac Qwen3-4B mide ≈ 3,2 caracteres por token en las llamadas reales.

| Prompt | Caracteres | ≈ tokens | Presupuesto documentado | Objetivo FI.2.4 |
|---|---:|---:|---|---|
| **director (lo que recibe el LLM)** = `criterio_visual` + `director_escena` | 15 273 | 5 091 | ≈ 1 000 de sistema | núcleo ≤ 600 + módulos condicionales |
| `director_escena` (solo su archivo) | 10 391 | 3 464 | — | — |
| `segmentador` | 7 319 | 2 440 | — | por decidir |
| `dibujante_escena` | 6 441 | 2 147 | — | fuera del alcance de A |
| `autor_escena_dos_etapas` | 5 131 | 1 710 | ≈ 900 de sistema | por decidir |
| `criterio_visual` | 4 880 | 1 627 | — | — |
| `autor_escena` (single) | 4 157 | 1 386 | — | — |
| `extractor_memoria` | 2 403 | 801 | — | por decidir |
| `critico_direccion` | 1 730 | 577 | — | — |

**I4 confirmado, y peor de lo que decía el plan:** `local_visual_prompt` (`stages/scenes.rs`) antepone `criterio_visual.md` al del director, así que el sistema que el LLM recibe mide 15 273 caracteres (la traza real de A3 lo confirma). Con el mensaje del plano, la entrada del director fue de **≈ 5 050 tokens reales (65 % de `num_ctx` 8192) frente al presupuesto de ≈ 2 100** (1 100 de usuario + 1 000 de sistema), el autor ≈ 2 990 frente a ≈ 2 600 y el ilustrador ≈ 2 430. El del autor pesa ≈ 1,9 veces lo documentado. El presupuesto de ≈ 1 000 y ≈ 900 de ESCENAS-DOS-ETAPAS describe un estado anterior; no se reescribe hasta que FI.2.4 decida el objetivo real.

## Contradicciones (I3)

Cada fila es un par de instrucciones en tensión dentro del mismo prompt, con su texto literal.

| # | Prompt | Instrucción A | Instrucción B | Efecto probable en un 4B | Corrección propuesta | Tarea |
|---|---|---|---|---|---|---|
| C1 | director | Bloque 5: «Catálogo cerrado: solo ids y atuendos del CATÁLOGO» | Bloque 4: «Nombra los rasgos visibles aunque el elemento no exista en el catálogo»; Bloque 5: «no inventes ids… Si falta un dibujo, otro paso puede crearlo»; sufijo `@dibujo` | Mezcla ids con sustantivos libres o se limita al catálogo y omite lo que no existe | Decirlo una vez y con dos listas: `cast` y `props` son cerradas (ids); `must_show` es vocabulario libre de sustantivos comunes | FI.2.4 |
| C2 | director | Bloque 5: «`props` … solo los objetos pertinentes al fotograma» | Bloque 2: «un objeto o personaje que [la idea abstracta] encarne» (metáfora) y ELIPSIS: «aprovecha un fondo pertinente» | No sabe si la metáfora es un prop | La metáfora va en `metaphor` y `must_show`, nunca en `props` | FI.2.4 |
| C3 | director | Bloque 3: «Cambia respecto de lo anterior… distinto plano, pose o lugar en cada beat»; PROHIBIDO «el mismo plano que el anterior» | El mensaje del director **no incluye** el plano anterior (`SceneBrief` solo trae el beat actual) | Obedece una regla que no puede cumplir; repite por azar | No se toca hasta FI.2.1; entonces la regla cita `previous` y `already_shown` | FI.2.1 + FI.2.4 |
| C4 | director | Bloque 3: «`place`: un fondo ambiental del catálogo (interior del cuerpo, biblioteca, hospital, ciudad, montaña, espacio)» | Bloque 4: «Respeta lugar, época…»; ELIPSIS: «Pon el lugar en place… una calle o un rincón con sombra» | Todo lugar nuevo (faro, acuario, taller) se fuerza a uno de seis o se pierde | `place` libre y Rust lo mapea al fondo más cercano | FI.2.3 |
| C5 | director | Bloque 5: «hasta 3 figuras, cada una justificada por la voz del plano» | MONTAJE: «Omite el conjunto y el reparto en ese detalle si la pieza basta» | Duda si el reparto es obligatorio | Dejar solo la regla del detalle como excepción explícita | FI.2.4 |
| C6 | autor (2 etapas) | RESTRICCIONES: «Solo ids … del CATÁLOGO; nada inventado» | HAZ LO QUE DICE LA DIRECCIÓN: «Cada elemento de “se dibuja con” que sea `prop ic-...` … es un símbolo válido aunque no esté en la lista del catálogo» | Rechaza o inventa ids `ic-*` | Mover la excepción de `ic-*` a las restricciones | FI.2.4 |
| C7 | autor (2 etapas) | «tú elige bien `expression` según la emoción… no dejes a todos en neutral» | Rust reemplaza `neutral` por la expresión de la emoción del beat (aviso `composition_imposed`: «expresión «neutral» por la emoción del beat»), visto en los planos de la línea base | Pide un campo que el código corrige igual cuando el modelo falla: coste en tokens sin efecto en el resultado | Decidirlo con B: o se quita la petición o se deja de imponer | FI.2.4 |
| C8 | autor (2 etapas) | «Usa `vignette: 0`, `marks: []` y `chip: null` en esos planos» | «esos planos» no remite a nada (resto de una versión anterior) | Instrucción huérfana: aplica a todos o a ninguno | Reescribir con su condición explícita o eliminar | FI.2.4 |
| C9 | segmentador | «`concepto`: máximo 8 palabras… DEBE nombrar ESE elemento» | «`descripcion` SIEMPRE en inglés» (mismo mensaje, mismo JSON) | El concepto sale en inglés o copia el inicio de la narración (ver línea base) | Decidir el idioma de cada campo por separado y probarlo (A/B) | FI.2.7 |
| C10 | segmentador y extractor | `symbol_id`: «el id del símbolo del catálogo que mejor representa al personaje»; extractor: «si ninguno encaja, usa "cuerpo"» | El catálogo solo tiene cinco símbolos humanos | Un pangolín, un leopardo o un camión se convierten en `defensa` o `cuerpo`: es la sustitución F1, **ordenada por el prompt** | Permitir «sin símbolo» o una clase (`animal`, `vehiculo`…) en vez de forzar un humano | F2.1 / F3 |
| C11 | escritor del guion (`casting_hint` en `script_prompts.rs`) | «Para el personaje principal sin nombre, elige Amalia si es mujer o Darío si es hombre, si encaja con el contexto» | La idea: «Un pangolín se enrolla como una bola cuando un leopardo se acerca» | El modelo da nombre y género de persona al pangolín: el guion dice «Amalia se queda inmóvil… se desenrolla». **El sujeto muere en el guion, antes de la segmentación**; el director y el dibujante ya no tienen pangolín que dibujar (traza A3, caso `pangolin`) | Decir que el nombre propio es solo para protagonistas humanos y que un animal, objeto o criatura de la idea se conserva como sujeto | F2.1 / FI.2.4 |
| C12 | segmentador | «`concepto`: máximo 8 palabras… la imagen mental del momento» (mensaje en español) | «`descripcion` SIEMPRE en inglés» | El `concepto` sale en inglés («leopard stops, sees only grass and dust, turns away confused»), lo que el director español recibe como «concepto» (traza A3) | A/B de idioma por campo | FI.2.7 |

## Estado de las correcciones (FI.2.4)

El **director** tiene una corrección implementada tras `FERIMENTY_SCENE_PROMPT_V2=1` (apagada por defecto, sin medir con un modelo real): `director_v2_nucleo.md` (≈ 780 tokens estimados; el objetivo del plan era 600 y no se alcanzó), seis ejemplos de temas distintos (`director_v2_ejemplos.md`) y seis módulos condicionales (`director_v2_mod_*.md`, ≈ 80 a 150 tokens cada uno) que `playbook::prompts::director_modules` inyecta solo si su disparador determinista del brief lo pide (plano partido, tipo `prop`, palabras de recorrido, de criatura o máquina, de relación física, o planos anteriores en el mensaje). Un director v2 típico (núcleo y ejemplos, sin módulos) mide ≈ 1 800 tokens estimados frente a los ≈ 5 100 del compuesto de siempre. Qué contradicciones resuelve: **C1** (dos listas dichas una vez: `cast` y `props` cerradas, `must_show` de vocabulario libre), **C2** (la metáfora va en `must_show`, no en `props`), **C3** (la regla de lo anterior es condicional a que el mensaje traiga «plano anterior»), **C4** (`place` libre, con los «lugares de la historia» si vienen), **C5** (la excepción del detalle vive en el módulo de montaje). Sigue sin resolver: C6 a C8 (autor), C9 y C12 (idioma del segmentador, FI.2.7), C10 (símbolo humano obligatorio en segmentador y extractor, F2/F3); C11 tiene su corrección propia tras `FERIMENTY_SCRIPT_KEEP_SUBJECT=1`. **Ejemplos (I5):** los seis v2 cubren un sujeto no humano sin símbolo, un lugar fuera del catálogo, una negación, un dato numérico, un diálogo y una continuación que cita el plano anterior.

## Ejemplos (I5)

- **Director:** de siete ejemplos, seis usan personajes del catálogo (doctor, defensa, sabio, enemigo, cuerpo) y lugares del catálogo (interior del cuerpo, hospital, biblioteca). Ninguno muestra un sujeto no humano, un lugar fuera del catálogo, una negación, un diálogo ni una continuación. Solo el 4 lleva un dato numérico. El modelo aprende de los ejemplos más que de las reglas: la línea base muestra sujetos nuevos convertidos en persona o en `defensa`.
- **Autor:** un único ejemplo, del «enemigo enorme y el doctor pequeño».
- **Dibujante:** las recetas (`quadruped`, `horn-base`, `appliance`, `obstructed-route`, `frontal-creature`…) nacieron de casos concretos (bocina, horno, recorrido). Es de B (dibujo), no se audita más aquí.
- **Corrección propuesta (FI.2.4):** al menos un ejemplo con sujeto no humano, uno con lugar fuera del catálogo, uno con negación («sin llave»), uno con dato numérico, uno de diálogo y uno de continuación que cite `previous`.

## Módulos que no deberían estar siempre

`director_escena.md` incluye siempre tres secciones largas que solo aplican a algunos planos: ELIPSIS VISUAL, MONTAJE Y DETALLE LOCAL (≈ 4 000 caracteres, un 40 % del prompt) y los recorridos y criaturas. FI.2.4 las convierte en módulos que se inyectan solo cuando un disparador determinista los pide (forma `elipsis`, «plano inicial del beat», `@dibujo`). El segmentador repite una variante del montaje de contexto y detalle (≈ 2 300 caracteres) que tampoco necesita cada vez.

## Línea base de información (FI.1.5)

Ver la [sección del registro de iteraciones](FIDELIDAD-PROTOCOLO-DE-ITERACION.md#11-registro-de-iteraciones) y la entrada de `docs/continuidad.md` «A3». Se completa con las trazas reales cuando terminan.
