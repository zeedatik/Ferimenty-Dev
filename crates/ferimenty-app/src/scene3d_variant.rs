//! Una versión en otro idioma reutiliza las escenas 3D del original: geometría, reparto, escenarios, cámaras y
//! animación son los mismos documentos, con tiempos en fracciones de la toma, así que se ajustan solos a la voz
//! nueva. Cambian la voz y los subtítulos; los labios, solo si se pide `lip_sync`.
use super::*;

/// Clave de la aprobación heredada: vale para este documento, esta narración y este tamaño. Si cualquiera
/// cambia, la escena vuelve a pedir su propia vista previa.
pub(super) fn inherited(p: &Project, i: usize, data: &str) -> String {
    sha256_hex(
        json!([
            "variant-1",
            p.beats[i].texto_narracion,
            sha256_hex(data.as_bytes()),
            p.ajustes.estilo.size(),
            audit::blocks(p)
        ])
        .to_string()
        .as_bytes(),
    )
}

/// Tras copiar `assets/3d` a la versión nueva: ata cada documento a la narración traducida, conserva la
/// aprobación que ya tenía y quita lo que depende de la voz anterior. Devuelve qué se reutilizó.
pub(crate) async fn adopt(
    inner: &Inner,
    src: &Project,
    new: &Project,
    lip_sync: bool,
) -> Result<Value, FerimentyError> {
    let found = find(inner, src).await;
    let plans = audit::plans(inner, src).await?;
    let store = &inner.d.artifacts;
    let story = match &found.design {
        Some(design) => story_script(src).map(|mut script| {
            script["design"] = design.clone();
            script
        }),
        None => None,
    };
    // Una versión de otra versión no arrastra bocas heredadas que ya no corresponden.
    mouth::release(inner, new).await?;
    if !lip_sync {
        mouth::adopt_segments(inner, &new.id).await?;
    }
    let (mut reused, mut review, mut missing) = (Vec::new(), Vec::new(), Vec::new());
    for (i, beat) in src.beats.iter().enumerate() {
        let scene = beat.id.scene_id();
        // Articulación y vista previa son de la voz anterior.
        for rel in ["phones.json", "preview"] {
            store
                .remove_file(&new.id, &format!("assets/3d/{}.{rel}", beat.id))
                .await?;
        }
        let data = match &found.beats[i] {
            Some(Source::Scene(data)) => data,
            Some(Source::Story) => {
                if !lip_sync
                    && let (Some(script), Some(audio)) = (&story, &beat.audio)
                {
                    let wav = inner.path(&src.id, &audio.ruta).await?;
                    let (doc, _) = shot_document(inner, src, script, i, Some(&wav)).await?;
                    if let Ok(mut doc) = serde_json::from_str::<Value>(&doc) {
                        mouth::keep(inner, &new.id, &beat.id, &doc["speech"].take()).await?;
                    }
                }
                reused.push(scene);
                continue;
            }
            None => {
                missing.push(scene);
                continue;
            }
        };
        let mut value: Value =
            serde_json::from_str(data).map_err(|e| FerimentyError::Internal(e.to_string()))?;
        let approved = if value["performance"].is_array() {
            attach_voice(inner, src, i, &mut value).await?;
            if !lip_sync
                && let Some(track) = value["performance"]
                    .as_array()
                    .and_then(|t| t.iter().find(|t| t["dialogue"] == true))
            {
                mouth::keep(inner, &new.id, &beat.id, &track["speech"]).await?;
            }
            found.approved(src, i, data, &value, &plans[&scene])
        } else {
            true
        };
        // Las palabras clave del idioma anterior pasan a la fracción que ocupaban, para que la escena se
        // pueda seguir editando con `patch`.
        let mut authored = read_capped(inner, &src.id, &patch::path(&beat.id))
            .await
            .and_then(Result::ok);
        if let Some(text) = &mut authored
            && let Ok(mut doc) = serde_json::from_str::<Value>(text)
            && word_cues(&mut doc, beat).is_ok()
        {
            *text = doc.to_string();
            store
                .put_bytes(&new.id, &patch::path(&beat.id), text.as_bytes())
                .await?;
        }
        let library = read_capped(inner, &src.id, &source_path(&beat.id))
            .await
            .and_then(Result::ok)
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .map_or(Value::Null, |mut v| v["library"].take());
        let mut source = json!({
            "text_sha256": sha256_hex(new.beats[i].texto_narracion.as_bytes()),
            "library": library,
            "from": src.id,
        });
        if let Some(authored) = &authored {
            source["revision"] = json!(patch::revision(new, i, authored, data));
        }
        if approved {
            source["inherited"] = json!(inherited(new, i, data));
            reused.push(scene);
        } else {
            review.push(scene);
        }
        store
            .put_bytes(
                &new.id,
                &source_path(&beat.id),
                source.to_string().as_bytes(),
            )
            .await?;
    }
    if let Some(design) = &found.design {
        let story = json!({"fingerprint": fingerprint(new), "design": design});
        store
            .put_bytes(&new.id, STORY, story.to_string().as_bytes())
            .await?;
    }
    Ok(json!({"reutilizadas": reused, "por_revisar": review, "faltan": missing}))
}
