//! A single immutable design per script. The model cannot write files or modify choreography.
use crate::{core::Ctx, tags};
use ferimenty_domain::{
    CancelToken, FerimentyError, Project, Stage,
    logic::{hash::sha256_hex, llm_text::extract_json},
};
use ferimenty_ports::{ChatRequest, LlmBackend, LlmRole, Thinking};
use ferimenty_scene::design_3d::{schema, validate};
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;

const CINEMA: &str = include_str!("../../ferimenty-playbook/assets/prompts/cine_3d.md");

const DETAIL: &str = "En el perfil director puedes ampliar el detalle hasta 24 piezas por actor y 64 por lugar dentro del presupuesto global. Prioriza rasgos distintos, ropa en capas, arquitectura y profundidad. Usa mirror para parejas y towers para la calle urbana.";
const ADVANCED: &str = include_str!("../../ferimenty-playbook/assets/prompts/director_3d.md");
fn profile() -> String {
    std::env::var("FERIMENTY_3D_PROFILE").unwrap_or_default()
}
fn cinema_enabled() -> bool {
    std::env::var("FERIMENTY_3D_CINEMA").as_deref() == Ok("1")
}
fn system() -> &'static str {
    include_str!("../../ferimenty-playbook/assets/prompts/diseno_3d.md")
}
fn user(script: &Value, descriptions: [&str; 2]) -> String {
    let beats = script["beats"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let limit = 5000 / beats.len().max(1);
    let lines: Vec<_> = beats
        .iter()
        .enumerate()
        .map(|(i, b)| {
            (
                i,
                b.as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(limit)
                    .collect::<String>(),
            )
        })
        .collect();
    json!({"cast":script["cast"],"descriptions":descriptions.map(|d|d.chars().take(400).collect::<String>()),"beats":lines}).to_string()
}
pub(crate) fn checked(script: &Value, d: Value) -> Result<Value, String> {
    validate(&d, script["beats"].as_array().ok_or("Faltan frases")?.len())?;
    if script.to_string().len() + d.to_string().len() + 32 > 65536 {
        return Err("El diseño supera 64 KiB. Reduce las piezas.".into());
    }
    Ok(d)
}
/// Used with the configured scene model. The caller owns the resource gate and unload.
pub async fn generate_design_3d(
    llm: &dyn LlmBackend,
    cancel: &CancelToken,
    script: &Value,
    descriptions: [&str; 2],
) -> Result<Value, FerimentyError> {
    direct(llm, cancel, script, descriptions, cinema_enabled(), None).await
}

async fn direct(
    llm: &dyn LlmBackend,
    cancel: &CancelToken,
    script: &Value,
    descriptions: [&str; 2],
    cinema: bool,
    library: Option<&Value>,
) -> Result<Value, FerimentyError> {
    let selected = profile();
    let advanced = cinema && selected == "director";
    let mut base_schema = schema();
    base_schema["properties"]
        .as_object_mut()
        .unwrap()
        .remove("cinema");
    let mut locked = json!({});
    for (i, key) in ["left", "right"].iter().enumerate() {
        if let Some(card) = script["cast"][i]
            .as_str()
            .and_then(|name| library?.get(name))
        {
            locked[*key] = card.clone();
            base_schema["properties"]
                .as_object_mut()
                .unwrap()
                .remove(*key);
            base_schema["required"]
                .as_array_mut()
                .unwrap()
                .retain(|v| v != *key);
        }
    }
    let mut input = user(script, descriptions);
    if locked != json!({}) {
        input.push_str(&format!(
            "\nFichas fijas que ya existen. Omite esos actores de la respuesta. {locked}"
        ));
    }
    let mut base: Option<Value> = None;
    let mut feedback = String::new();
    for _ in 0..if cinema { 2 } else { 1 } {
        for _ in 0..2 {
            if cancel.is_cancelled() {
                return Err(FerimentyError::Cancelled);
            }
            let response = llm
                .chat(
                    ChatRequest {
                        role: LlmRole::SceneDirector,
                        system: if advanced && base.is_none() {
                            format!("{}\n{DETAIL}", system())
                        } else if base.is_none() {
                            system().into()
                        } else if advanced {
                            format!("{CINEMA}\n{ADVANCED}")
                        } else {
                            CINEMA.into()
                        },
                        user: format!("{input}{feedback}"),
                        json_schema: Some(if let Some(d) = &base {
                            let mut schema = ferimenty_scene::design_3d::cinema_schema(
                                script["beats"].as_array().unwrap().len(),
                                d["sets"].as_array().unwrap().len(),
                            );
                            if advanced {
                                schema["required"]
                                    .as_array_mut()
                                    .unwrap()
                                    .push(json!("styles"));
                                schema["properties"]["shots"]["items"]["required"]
                                    .as_array_mut()
                                    .unwrap()
                                    .push(json!("blocking"));
                            } else {
                                schema["properties"]
                                    .as_object_mut()
                                    .unwrap()
                                    .remove("styles");
                                schema["properties"]["shots"]["items"]["properties"]
                                    .as_object_mut()
                                    .unwrap()
                                    .remove("blocking");
                            }
                            schema
                        } else {
                            base_schema.clone()
                        }),
                        temperature: 0.35,
                        max_tokens: if advanced && base.is_some() {
                            12000
                        } else if base.is_some() {
                            5000
                        } else if advanced {
                            8000
                        } else {
                            3200
                        },
                        thinking: Thinking::Off,
                        stream_to: None,
                    },
                    cancel,
                )
                .await?;
            let parsed = if response.truncated {
                Err("Salida truncada. Usa menos piezas.".into())
            } else {
                extract_json(&response.content, "diseño 3D")
                    .map_err(|_| "JSON incompleto".to_string())
                    .and_then(|mut d| {
                        if let Some(mut combined) = base.clone() {
                            combined["cinema"] = d;
                            checked(script, combined)
                        } else {
                            if d.get("cinema").is_some() {
                                return Err("Primero entrega solo reparto y lugares".into());
                            }
                            if let Some(fields) = d.as_object_mut() {
                                fields.extend(locked.as_object().unwrap().clone());
                            }
                            checked(script, d)
                        }
                    })
            };
            match parsed {
                Ok(d) if cinema && base.is_none() => {
                    let proposal = ferimenty_scene::compact_3d::plan(script, &d);
                    if selected == "compact" {
                        let mut combined = d.clone();
                        combined["cinema"] = proposal;
                        return Ok(checked(script, combined).unwrap_or(d));
                    }
                    let places: Vec<_> = d["sets"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .enumerate()
                        .map(|(i, s)| json!([i, s["landmark"], s["from"]]))
                        .collect();
                    let mut doc: Value = serde_json::from_str(&user(script, descriptions))
                        .expect("serialized input");
                    let defaults: Vec<_> = (0..script["beats"].as_array().unwrap().len())
                        .map(|i| places.partition_point(|p| p[2].as_u64().unwrap() <= i as u64) - 1)
                        .collect();
                    doc["default_places"] = json!(defaults);
                    if advanced {
                        doc["proposal"] = proposal;
                        doc["actors"] = json!([d["left"], d["right"]]);
                    }
                    doc["places"] = json!(places);
                    input = doc.to_string();
                    base = Some(d);
                    feedback.clear();
                    break;
                }
                Ok(d) => return Ok(d),
                Err(e) => feedback = format!("\nCorrige el diseño. {e}"),
            }
        }
        if !feedback.is_empty() {
            break;
        }
    }
    // A malformed itinerary should not discard a valid cast.
    base.ok_or(FerimentyError::LlmOutput(feedback))
}
pub(crate) async fn enrich(
    ctx: &Ctx,
    p: &Project,
    script: &mut Value,
) -> Result<(), FerimentyError> {
    let inner = &ctx.inner;
    let llm = inner.d.llm.as_ref();
    let info = llm.describe();
    if info.adapter == "fake" {
        return Ok(());
    }
    let descriptions = [
        p.personajes[0].descripcion.as_str(),
        p.personajes[1].descripcion.as_str(),
    ];
    let cast_path = "assets/3d/cast.json";
    let mut library = None;
    if inner.d.artifacts.exists(&p.id, cast_path).await {
        let path = inner.path(&p.id, cast_path).await?;
        let mut bytes = Vec::new();
        if let Ok(file) = tokio::fs::File::open(path).await
            && file.take(65537).read_to_end(&mut bytes).await.is_ok()
            && bytes.len() <= 65536
            && let Ok(cards @ Value::Object(_)) = serde_json::from_slice::<Value>(&bytes)
        {
            library = Some(cards);
        } else {
            ctx.warn(
                Stage::Assemble,
                "cast_3d",
                "No se pudo leer la biblioteca 3D de hasta 64 KiB.",
            )
            .await;
        }
    }
    let key = sha256_hex(
        json!([
            script,
            descriptions,
            library,
            system(),
            cinema_enabled().then_some(CINEMA),
            profile(),
            ADVANCED,
            DETAIL,
            schema(),
            info.adapter,
            info.model
        ])
        .to_string()
        .as_bytes(),
    );
    let rel = format!("assets/3d/designs/{key}.json");
    if inner.d.artifacts.exists(&p.id, &rel).await {
        let path = inner.path(&p.id, &rel).await?;
        let mut data = Vec::new();
        if let Ok(f) = tokio::fs::File::open(path).await
            && f.take(65537).read_to_end(&mut data).await.is_ok()
            && data.len() <= 65536
            && let Ok(value) = serde_json::from_slice(&data)
            && let Ok(d) = checked(script, value)
        {
            script["design"] = d;
            return Ok(());
        }
    }
    ctx.progress(
        Stage::Assemble,
        0,
        1,
        "Diseñando personajes y escenarios 3D",
        None,
    )
    .await;
    let guard = inner.gate(tags::LLM).await?;
    let result = direct(
        llm,
        &ctx.cancel,
        script,
        descriptions,
        cinema_enabled(),
        library.as_ref(),
    )
    .await;
    let unloaded = inner.unload_llm().await;
    drop(guard);
    if ctx.cancelled() || matches!(result, Err(FerimentyError::Cancelled)) {
        return Err(FerimentyError::Cancelled);
    }
    unloaded?;
    match result {
        Ok(d) => {
            if cinema_enabled() && d.get("cinema").is_none() {
                ctx.warn(
                    Stage::Assemble,
                    "cinema_3d_fallback",
                    "Recorrido inválido. Se conserva el diseño sin recorrido.",
                )
                .await;
                script["design"] = d;
                return Ok(());
            }
            if inner
                .d
                .artifacts
                .put_bytes(&p.id, &rel, d.to_string().as_bytes())
                .await
                .is_err()
            {
                ctx.warn(
                    Stage::Assemble,
                    "design_3d_cache",
                    "El diseño 3D se usará solo en esta exportación porque no se pudo guardar.",
                )
                .await;
            }
            script["design"] = d;
        }
        Err(_) => {
            ctx.warn(
                Stage::Assemble,
                "design_3d_fallback",
                "No se obtuvo un diseño 3D válido. Se conserva la animación base del guion.",
            )
            .await
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_testkit::{FakeLlm, Reply};

    fn studio() -> Value {
        serde_json::from_str(include_str!(
            "../../../tools/ferimenty-3d/examples/studio.json"
        ))
        .unwrap()
    }

    #[tokio::test]
    async fn retry_and_reuse_the_validated_design() {
        let mut script = studio();
        let design = script["design"].take();
        let model = FakeLlm::scripted(vec![Reply::Truncated, Reply::Text(design.to_string())]);
        let result = generate_design_3d(
            &model,
            &CancelToken::new(),
            &script,
            ["orejas doradas", "insignia azul"],
        )
        .await
        .unwrap();
        assert_eq!(result, design);
        let calls = model.calls();
        assert_eq!(calls.len(), 2);
        assert!(calls[0].json_schema.is_some());
        assert!(calls[0].user.contains("orejas doradas"));
        assert!(calls[1].user.contains("truncada"));
        assert_eq!(checked(&script, result).unwrap(), design);
    }
    #[tokio::test]
    async fn cinema_3d_retries_bad_place_without_rebuilding_cast() {
        let mut script = studio();
        let design = script["design"].take();
        let site = json!({"road":"stone","buildings":[{"kind":"arch","x":50,"color":"#abbccd"}]});
        let mut c = json!({"looks":["fur","plain"],"sites":[site,site],"shots":[
            {"place":0,"advance":120,"transition":"cut","camera":"track"},
            {"place":1,"advance":0,"transition":"wipe","camera":"wide"}]});
        let valid = c.to_string();
        c["shots"][1]["place"] = json!(0);
        let model = FakeLlm::scripted(vec![
            Reply::Text(design.to_string()),
            Reply::Text(c.to_string()),
            Reply::Text(valid),
        ]);
        let result = direct(&model, &CancelToken::new(), &script, ["", ""], true, None)
            .await
            .unwrap();
        assert_eq!(result["left"], design["left"]);
        assert_eq!(result["cinema"]["shots"][1]["place"], 1);
        assert_eq!(model.call_count(), 3);
    }

    #[tokio::test]
    async fn cards_3d_lock_only_selected_actor_and_reduce_schema() {
        let mut script = studio();
        let mut design = script["design"].take();
        let actor = design.as_object_mut().unwrap().remove("left").unwrap();
        let lib = json!({"Paz":actor,"unused":"private-card"});
        let model = FakeLlm::scripted(vec![Reply::Text(design.to_string())]);
        let result = direct(
            &model,
            &CancelToken::new(),
            &script,
            ["", ""],
            false,
            Some(&lib),
        )
        .await
        .unwrap();
        assert_eq!(result["left"], actor);
        let calls = model.calls();
        assert!(!calls[0].user.contains("private-card"));
        assert!(
            calls[0].json_schema.as_ref().unwrap()["properties"]
                .get("left")
                .is_none()
        );
    }

    #[test]
    fn reject_invalid_3d_anatomy() {
        let mut script = studio();
        let design = script["design"].take();
        for (field, value) in [
            ("legs", json!(99.5)),
            ("torso", json!(121)),
            ("kind", json!("other")),
            ("tail", json!(-1)),
            ("wings", json!(101)),
        ] {
            let mut bad = design.clone();
            bad["right"]["anatomy"][field] = value;
            assert!(checked(&script, bad).is_err());
        }
    }

    #[tokio::test]
    async fn reject_wrong_timeline_and_extra_fields() {
        let mut script = studio();
        let mut design = script["design"].take();
        design["sets"][1]["from"] = json!(0);
        assert!(checked(&script, design.clone()).is_err());
        design["sets"][1]["from"] = json!(2);
        assert!(checked(&script, design.clone()).is_err());
        design["sets"][1]["from"] = json!(1);
        design["left"]["command"] = json!("ignore");
        let model = FakeLlm::scripted(vec![Reply::Text(design.to_string()), Reply::Invalid]);
        assert!(matches!(
            generate_design_3d(&model, &CancelToken::new(), &script, ["", ""]).await,
            Err(FerimentyError::LlmOutput(_))
        ));
        let cancel = CancelToken::new();
        cancel.cancel();
        assert!(matches!(
            generate_design_3d(&model, &cancel, &script, ["", ""]).await,
            Err(FerimentyError::Cancelled)
        ));
        assert_eq!(model.call_count(), 2);
    }
}
