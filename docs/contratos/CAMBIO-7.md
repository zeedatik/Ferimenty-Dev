# Contrato v7. Autoría de escenas en dos etapas y SceneBrief

Cambio aditivo (proceso de docs/14 §4.4; la integración Slice A la hace este cambio). `CONTRACT_VERSION` pasa de 6 a 7. Diseño completo, esquemas, presupuestos y resultados: [ESCENAS-DOS-ETAPAS](ESCENAS-DOS-ETAPAS.md).

## Qué cambia

| Capa | Cambio |
| --- | --- |
| Dominio | `ProjectSettings.scene_authoring` (`single` o `two_stage`). El campo falta en proyectos v6: serde lo lee como `single`. Los proyectos nuevos (`ProjectSettings::default()`) usan `two_stage`. |
| Dominio | `SceneDirection` conserva `action`, `focal_point` y `composition` y añade campos opcionales con `serde(default)`: `title`, `cast[{who,intent,size}]`, `props`, `emphasis`, `data_point`, `mood`, `brief_hash`. Una dirección v6 se lee y se reescribe sin cambios. |
| Dominio | Tipos `SceneBrief` (+ `ShotKind`, `MemorySource`, ...) y `catalog::tone_directive`. |
| Puertos | `LlmRole::SceneDirector` (mismo modelo y mismo `num_ctx` que `SceneAuthor`). `SceneEditService::scene_brief(id, beat, shot) -> SceneBriefView`. |
| HTTP | `GET /api/proyectos/{id}/escenas/{beat}/brief?shot=single|before|after` (solo lectura). `ajustes.scene_authoring` en alta y parche. |
| MCP | Recursos `ferimenty://projects/{id}/scenes/{scene_id}/brief` y `.../after-brief`. `create_project.scene_authoring`. Las 24 herramientas no cambian. |
| CLI | `ferimenty run --scene-authoring single|two-stage`. |
| Playbook | Módulo `brief` (compose, render, validate_direction), prompts `director_escena` y `autor_escena_dos_etapas`, vocabulario `vocab/es-comun.txt`. Sin dependencias externas nuevas (la tabla de `arch.rs` no cambia). |
| SQLite | Sin cambio de esquema: los documentos JSON admiten los campos nuevos. Prueba: `v6_project_without_scene_authoring_opens_as_single`. |

## Compatibilidad

Proyectos v6 abren con `single`, conservan su dirección de tres campos y siguen regenerándose igual. `single` mantiene los prompts `autor_escena` y `corrector` y el formato `{direction, spec}`. Un cliente MCP con `submit_scene_spec` no cambia.

## Verificación

```sh
cargo test -p ferimenty-playbook --test brief
cargo test -p ferimenty-app --test two_stage
cargo test -p ferimenty-adapter-sqlite v6_project
scripts/e2e.sh --profile fake                           # two_stage
scripts/e2e.sh --profile fake --scene-authoring single
```
