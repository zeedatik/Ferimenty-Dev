# Fidelidad de imagen: contratos de interfaz S0

Estado: **implementado en la rama `plan/info-s0`** (WP0 del [plan de fidelidad](PLAN-FIDELIDAD-IMAGEN-LLM-LOCAL.md), §8.2). Un solo commit, solo aditivo: ningún campo existente cambia, `CONTRACT_VERSION` sigue en 15 y los proyectos v14 y v15 abren y se serializan igual (los campos nuevos usan `serde(default, skip_serializing_if)`, así que mientras nadie los rellene el JSON y el `hash` del brief no cambian).

Este documento fija qué campos existen, quién los produce y quién los consume, para que los agentes A (información) y B (salida y dibujo) trabajen sin pisarse.

| Contrato | Dónde | Productor | Consumidor |
|---|---|---|---|
| `SceneBrief.sequence` (`BriefSequence`: `position`, `premise`, `previous`, `next`, `already_shown`) | `ferimenty-domain/src/model/brief.rs` | A (FI.2.1) | director, autor, dibujante (B) |
| `SceneBrief.facts` y `SceneDirection.facts` (`FactSheet`: `subject`, `action`, `objects`, `attributes`, `place`, `absent`, `changes`) | `brief.rs`, `beat.rs` | A (FI.2.2) | B (marcador, verificación) |
| `SceneDirection.subject` (`DirectionSubject`: `name`, `entity_id`, `class`, `verb`, `place`) | `beat.rs` | A (F2.1) | B (marcador honesto, plantillas) |
| `SceneSpec.resolution` (`SceneResolution`: `resolved_by`, `placeholder`) | `scene.rs`, `scene.schema.json` | **B decide el valor** | A (reintentos de F2.3) |
| `MetricsReport` | `model/metrics.rs`, `bench/fidelidad/metrics-report.schema.json` | A (spec e información), B (imagen) | ambos, informe final |
| `BLOCKING_CODES` y `is_blocking` | `ferimenty-app/src/stages/scenes.rs` | A define la política | B emite los códigos |

## Reglas

- **`resolution` lo escribe el compilador de escenas, no el LLM.** El esquema de escena lo admite para que una spec con `resolution` valide; quien lea la spec de un LLM debe descartar lo que traiga (lo hará A al conectar F2.3). Niveles: `catalog`, `symbol`, `template`, `free`, `placeholder`; `placeholder` lleva `subject` y `reason`.
- **`SceneDirection.subject` es opcional en el tipo** (compatibilidad); pasa a «obligatorio» en F2.1 como validación tras una bandera, no como cambio de esquema.
- **`MetricsReport`**: las claves de spec e información (`subject_present`, `irrelevant_icon_rate`, `fact_survival` por etapa `concept`/`direction`/`spec`/`image`, `negation_violations`, `attribute_match`, `place_fidelity`, `prompt_tokens`, `context_utilization`, `first_try_valid`…) son de A; las de imagen (`subject_area`, `sticker`, `frame_novelty`, `dup_in_window`, `entity_sha256`) son de B. Una clave sin medir se omite. Una prueba comprueba que la estructura Rust y el esquema JSON nombran las mismas claves.
- **`BLOCKING_CODES`**: `subject_missing`, `subject_sticker`, `empty_frame`, `repetition_blocked`. Son códigos **nuevos**: no cambian el comportamiento de los avisos actuales (`catalog_gap`, `repeats_previous`, `too_similar`… siguen en `INFO_CODES`). `irrelevant_icon` es **informativo** (acordado con B el 2026-12-05): la guardia del sujeto ya retira ese icono y no queda nada que reintentar. Con `AppConfig::subject_guard` encendida (`FERIMENTY_SCENE_SUBJECT_GUARD=1`), `llm_loop` reintenta **una vez** al autor con los hallazgos bloqueantes y, si no mejoran o no quedan intentos, conserva el marcador honesto y su `resolution`. Apagada, nada los consulta.
- Cualquier cambio posterior a estos contratos lo anuncia en el tablero y lo fusiona solo quien lo definió.

## Pruebas

`cargo test --locked -p ferimenty-domain` (`direction_without_s0_fields_reads_and_writes_identically`, `spec_without_resolution_is_unchanged_and_with_it_round_trips`, `scene_schema_declares_resolution_with_the_same_levels`, `brief_sequence_and_facts_are_optional_and_do_not_change_old_json`, `metrics_report_keys_match_the_json_schema`), `cargo test --locked -p ferimenty-playbook --test brief` y `cargo test --locked -p ferimenty-app blocking_and_info_codes_are_disjoint_and_known`.
