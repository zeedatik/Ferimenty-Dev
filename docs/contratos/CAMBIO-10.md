# Contrato v10. Fidelidad de las escenas a la narración (F0 a F3)

Cambio aditivo (proceso de docs/14 §4.4). `CONTRACT_VERSION` pasa de 9 a 10. Pedido del dueño: que lo que se ve en cada escena refleje lo que se narra (caso: «las células del cuerpo se preparan para combatir» debe dar células con casco en pose de acción y no la célula inicial). Diseño y plan completos: [ESCENAS-FIDELIDAD](ESCENAS-FIDELIDAD.md). Este contrato cubre las rebanadas F0 a F3. No cambia el modelo (Qwen3-4B instruct) ni su selección.

## Decisiones

- `visual_action` es el **prompt de la imagen**: sujeto, verbo, metáfora y 1 a 4 elementos que el espectador debe ver. El director lo escribe (campos cortos), Rust lo recorta y lo resuelve contra el catálogo, el autor recibe lo resuelto y el editor por escena (v9) lo muestra y lo edita como una línea de texto.
- Lo que el catálogo no puede dibujar se **dice** (`catalog_gap`), no se borra en silencio: el `autofix` sigue quitándolo del dibujo, pero queda como aviso en el informe de la escena.
- Rust **impone** a la spec los atuendos y poses de acción que la acción visual (o la narración, por el léxico) piden y el autor no puso, y lo deja anotado (`visual_imposed`). Un 4B no coloca bien lo que no conoce; la nota permite medir cuánto lo hizo el modelo.
- La validación semántica es barata y determinista (sin LLM): cobertura narración → spec con un léxico, `action_not_shown`, `catalog_gap`, `repeats_previous` y `too_similar`.
- Desviación del diseño: `repeats_previous` y `too_similar` son **avisos** (no errores que provoquen reintento) para no empeorar el tiempo por escena; `low_coverage` es error solo con 3 o más conceptos esperados y cobertura menor de 0,5 (el diseño proponía 2; se calibra en F10).

## Dominio

| Tipo | Cambio |
| --- | --- |
| `SceneDirection.visual_action: Option<VisualAction>` | `serde(default, skip_serializing_if = "Option::is_none")`. `VisualAction {subject ≤ 40, verb ≤ 32, metaphor? ≤ 40, must_show 1..=4 de ≤ 24, shot? (general, medio, detalle), source (model, user, template), resolved[], prompt?}`. `resolved` lo calcula Rust (`{text, kind?, id?}`; sin `kind` es un hueco del catálogo). `prompt` es solo de entrada: la línea editada, que Rust convierte en campos (`source: user`). |
| `CastMember.outfit: Option<String>` | Atuendo del catálogo (`casco-militar`, `gorro-militar`, `gafas`, `bata`, `capa`, `corona`, `banda`). Sin él, el personaje conserva su aspecto (el casco de `defensa`, las gafas de `sabio`). El esquema JSON de la spec lo admite; `schema_version` sigue en 1. |
| `BriefCatalog.outfits` | Lista de atuendos del catálogo; faltante en un brief anterior. El `hash` del brief cambia (el catálogo creció): las direcciones guardadas quedan `direction_stale`, como ya ocurre al cambiar el contexto. |
| `ScenePromptView.image_prompt`, `DirectionCheck.image_prompt` | Línea derivada de `direction.visual_action` (`«Sujeto: verbo. Como: ... Mostrar: a, b.»`). |

## Catálogo y compilador (`ferimenty-playbook`, `ferimenty-scene`)

- `catalog.json`: `outfits` (7), `pose_defs` (12, con los parámetros de cada pose) y `poses` ampliada con las 7 de acción: `guardia`, `marcha`, `corre`, `senala`, `cubre-oidos`, `escribe`, `entrando`. Símbolos nuevos: `outfits.svg` (`o-<id>`) y siete brazos nuevos en `parts.svg` (`a-guard`, `a-march`, `a-run`, `a-point`, `a-cover`, `a-write`, `a-enter`).
- `cast_svg` ya no tiene un `match` de poses: lee `pose_defs` (las cinco poses de v1 conservan sus números). Con `outfit` explícito dibuja `o-<id>` en lugar de la superposición propia del personaje.
- `vocab/semantica.json`: 22 conceptos (lemas → elementos del catálogo) y 11 `huecos` (libro, dinero, puerta, escudo, bola de nieve, fondos...). Los lemas son prefijos de palabra sin tildes.
- `fidelity.rs` (playbook): `action_prompt`/`parse_action_prompt`, `clamp_action`, `resolve_element`, `fill_derived_fields` (Rust deriva `action`, `focal_point` y `composition` si el director no los escribe), `expectations`/`coverage`, `impose_visual_action`, `check_visual`.
- Validación: `unknown_asset` también para `outfit` (la lista de atuendos va en el `hint`); el `autofix` quita un atuendo desconocido.

## Prompts

- `director_escena.md` pide `visual_action` + `title` + `cast` + `props` + `data_point` (antes ocho textos de hasta 160 caracteres); con dos ejemplos (células y enemigo). Rust deriva los campos de texto antiguos.
- `autor_escena_dos_etapas.md`: regla de `outfit` y poses de acción; el mensaje del autor añade el bloque `ACCIÓN VISUAL` (la línea del prompt, «se dibuja con» y «sin catálogo») y las listas de atuendos y poses.

## Flujo de la etapa de escenas

1. Director: `visual_action` obligatoria (`visual_action_missing` provoca el reintento habitual). Límites de longitud: Rust recorta, no rechaza. Un `visual_action` con `source: user` de la escena anterior sobrevive a «rehacer»: se reinyecta tras la respuesta del director.
2. Autor: spec con `outfit` y poses. Rust impone lo que falte, valida (`autofix`), revisa coherencia con la dirección y llama a `check_visual`. Errores: `low_coverage`. Avisos que se guardan en el informe de la escena: `visual_imposed`, `coverage_partial`, `action_not_shown`, `catalog_gap`, `repeats_previous`, `too_similar`.
3. `autofix`: cada elemento desconocido que quita se añade al informe como `catalog_gap`.

## Edición (contrato v9)

`GET .../prompt` y `POST .../prompt/validar` devuelven `image_prompt`. El editor muestra el campo «Prompt de la imagen» y la lista «Lo que se dibujará» (cada `must_show` con el elemento al que se resolvió o el aviso de que no se puede dibujar todavía). Al validar o regenerar, una línea cambiada se convierte en campos (`source: user`); una acción distinta de la guardada también queda como `user` aunque llegue por MCP (`edit_scene_prompt` acepta `visual_action`). `RegenMode::ApplyDirection` ya omitía al director: el autor recibe la acción editada.

## Compatibilidad con v4 a v9

Sin migración: `visual_action` y `outfit` faltan en proyectos antiguos y serde los lee vacíos; no se escriben mientras estén vacíos. Una dirección v7 a v9 (sin `visual_action`) se lee, se valida y se edita igual; el director nuevo siempre la escribe. Un binario v9 ignora los campos nuevos al leer. Cambio de comportamiento: las escenas generadas con v10 pueden llevar `pose` de acción y `outfit`; el hash del brief de todo proyecto cambia (ver arriba).

## Verificación

Entornos y comandos en [continuidad](../continuidad.md) (entrada «Fidelidad de escenas: F0 a F3»).

```sh
cargo test -j2 -p ferimenty-playbook --test fidelity   # acción visual, resolución, imposición, cobertura
cargo test -j2 -p ferimenty-scene                      # poses y atuendos compilados, contraste, hash determinista
cargo test -j2 -p ferimenty-app --test two_stage       # flujo con fakes
python3 -I bench/fidelidad/cobertura.py --catalogo v1  # línea base: 18/36
python3 -I bench/fidelidad/cobertura.py --fixtures     # fixtures de N01
```

## Pendiente

- F4 en adelante (fondos, props, plantillas, metáforas, tokens con `json_schema`, cámara, capas, fragmento SVG): sin hacer.
- `Beat.accion` (sugerencia del segmentador) no se implementó: el director escribe la acción sin ayuda del segmentador.
- El léxico de cobertura es a mano y sesgado hacia los casos vistos; se calibra con el registro de `catalog_gap` (F10).
