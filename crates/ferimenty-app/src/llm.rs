//! Roles del LLM interno (escritor, crítico, segmentador): prompts del playbook, parseo estricto y
//! reintento con el error como feedback (docs/14 §2). Las escenas tienen su propio bucle
//! (`stages::scenes`).

use crate::core::{Ctx, Inner};
use crate::segmenter::SegmentProposal;
use ferimenty_domain::logic::catalog;
use ferimenty_domain::logic::llm_text::{clean_script_text, extract_json, strip_sound_annotations};
use ferimenty_domain::logic::timeline::{count_words, estimate_duration_seg};
use ferimenty_domain::logic::validate::validate_segmentation;
use ferimenty_domain::{
    Beat, BeatId, BeatType, CancelToken, CastAnchor, Character, CriticFeedback, Emotion,
    FerimentyError, MIN_SHOT_SECONDS, Phase, Project, Stage, StoryMemory, VisualSplit,
};
use ferimenty_playbook::{AssetCatalog, StyleTokens, asset_str};
use ferimenty_ports::{ChatRequest, ChatResponse, LlmRole, Thinking};
use serde_json::json;
use std::collections::BTreeSet;

/// Texto del prompt de sistema embebido (`assets/prompts/<name>.md`).
pub(crate) fn system_prompt(name: &str) -> String {
    asset_str(&format!("prompts/{name}.md"))
        .unwrap_or_default()
        .to_string()
}

pub(crate) fn writer_user(p: &Project) -> String {
    let mut s = format!(
        "IDEA: {}\nduracion_objetivo: {}\n",
        p.prompt_inicial.trim(),
        p.duracion_objetivo_seg.round() as u32
    );
    let tones = catalog::tones_description(&p.ajustes.tonos_guion);
    if !tones.is_empty() {
        s.push_str(&format!("tono: {tones}\n"));
    }
    let cons = catalog::combined_constraints(&p.ajustes);
    if !cons.is_empty() {
        s.push_str(&format!("restricciones: {cons}\n"));
    }
    let catalog = AssetCatalog::embedded();
    let style = &p.ajustes.estilo;
    let palette = StyleTokens::load(&style.preset, style.acento.as_deref())
        .map(|tokens| tokens.colors.into_keys().collect::<Vec<_>>())
        .unwrap_or_default();
    s.push_str(&format!(
        "idioma: {}\nCATÁLOGO PARA MEMORIA: {}\n",
        p.ajustes.idioma,
        json!({
            "preset":style.preset, "palette":palette,
            "symbols":catalog.cast.keys().collect::<Vec<_>>(),
            "accessories":catalog.props.keys().collect::<Vec<_>>(),
        })
    ));
    s
}

pub(crate) fn rewrite_user(p: &Project, prev: &str, fb: &CriticFeedback) -> String {
    let mut prompt = format!(
        "{}\nGUION ANTERIOR:\n{prev}\n\nFEEDBACK DEL CRÍTICO (score {}):\n{}\n",
        writer_user(p),
        fb.score,
        fb.comentarios
    );
    if let Some(memory) = p
        .guion
        .versiones
        .last()
        .and_then(|version| version.story_memory.as_ref())
    {
        prompt.push_str(&format!(
            "MEMORIA DEL BORRADOR ANTERIOR (actualízala para esta versión): {}\n",
            json!(memory)
        ));
    }
    prompt.push_str("Entrega el guion nuevo completo y su memoria actualizada.");
    prompt
}

pub(crate) fn critic_user(p: &Project, text: &str) -> String {
    format!(
        "IDEA ORIGINAL: {}\nduracion_objetivo: {}\n\nGUION A EVALUAR:\n{text}",
        p.prompt_inicial.trim(),
        p.duracion_objetivo_seg.round() as u32
    )
}

pub(crate) fn segmenter_user(p: &Project, script: &str) -> String {
    let chars: Vec<&String> = AssetCatalog::embedded().cast.keys().collect();
    let approved_cast = p
        .guion
        .approved_version()
        .and_then(|version| version.story_memory.as_ref())
        .map(|memory| {
            let identities: Vec<_> = memory
                .cast
                .iter()
                .map(|anchor| json!({"nombre":anchor.name,"symbol_id":anchor.symbol_id}))
                .collect();
            format!(
                "REPARTO APROBADO (conserva estos nombres e identificadores si aparecen): {}\n",
                json!(identities)
            )
        })
        .unwrap_or_default();
    format!(
        "SIMBOLOS DE PERSONAJE DISPONIBLES: {}\nduracion_objetivo: {}\nnodos_objetivo: {}\n{approved_cast}\nGUION:\n{script}",
        chars
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        p.duracion_objetivo_seg.round() as u32,
        p.ajustes.nodos_objetivo
    )
}

pub(crate) fn parse_script(content: &str) -> Result<String, String> {
    let t = clean_script_text(content);
    if count_words(&t) < 20 {
        return Err("el guion es demasiado corto o está vacío (mínimo 20 palabras)".into());
    }
    Ok(t)
}

pub(crate) struct ScriptDraft {
    pub text: String,
    pub memory: Option<StoryMemory>,
}

fn short_text(value: &str, max: usize) -> bool {
    value.chars().count() <= max && value.chars().any(char::is_alphanumeric)
}

pub(crate) fn parse_script_draft(
    content: &str,
    style: &StyleTokens,
    allow_plain: bool,
) -> Result<ScriptDraft, String> {
    let raw = match extract_json(content, "guionista") {
        Ok(raw) => raw,
        Err(_) if allow_plain => {
            return Ok(ScriptDraft {
                text: parse_script(content)?,
                memory: None,
            });
        }
        Err(_) => return Err("devuelve un objeto JSON con text y story_memory".into()),
    };
    if raw.as_object().is_none_or(|object| object.len() != 2) {
        return Err("el guion debe incluir únicamente text y story_memory".into());
    }
    let text = raw["text"]
        .as_str()
        .ok_or("text debe contener el guion narrado")?;
    let text = parse_script(text)?;
    let memory: StoryMemory = serde_json::from_value(raw["story_memory"].clone())
        .map_err(|_| "story_memory debe incluir setting, cast y style según el formato pedido")?;
    let setting = &memory.setting;
    if [&setting.place, &setting.era, &setting.backdrop]
        .into_iter()
        .any(|text| !short_text(text, 160))
    {
        return Err("setting requiere place, era y backdrop breves y con texto útil".into());
    }
    let catalog = AssetCatalog::embedded();
    let mut names = BTreeSet::new();
    let mut symbols = BTreeSet::new();
    if memory.cast.len() > 4
        || memory.cast.iter().any(|anchor| {
            !short_text(&anchor.name, 64)
                || !short_text(&anchor.anchor, 160)
                || !names.insert(anchor.name.trim().to_lowercase())
                || !symbols.insert(&anchor.symbol_id)
                || !catalog.cast.contains_key(&anchor.symbol_id)
                || anchor.accessories.len() > 3
                || anchor
                    .accessories
                    .iter()
                    .any(|id| !catalog.props.contains_key(id))
        })
    {
        return Err("cast requiere hasta cuatro nombres y símbolos únicos del catálogo, anchor breve y hasta tres accesorios válidos por personaje".into());
    }
    let mut colors = BTreeSet::new();
    if memory.style.preset != style.id
        || !(1..=6).contains(&memory.style.palette.len())
        || memory
            .style
            .palette
            .iter()
            .any(|token| !style.colors.contains_key(token) || !colors.insert(token))
    {
        return Err("style debe conservar el preset del proyecto y elegir de uno a seis tokens de paleta distintos del catálogo".into());
    }
    Ok(ScriptDraft {
        text,
        memory: Some(memory),
    })
}

pub(crate) fn parse_critic(content: &str) -> Result<(f32, String), String> {
    let v = extract_json(content, "crítico").map_err(|e| e.to_string())?;
    let score = v["score"]
        .as_f64()
        .ok_or("falta el campo numérico \"score\"")? as f32;
    if !(0.0..=10.0).contains(&score) {
        return Err(format!("score {score} fuera de 0..10"));
    }
    let comentarios = v["comentarios"].as_str().unwrap_or("").trim().to_string();
    Ok((score, comentarios))
}

macro_rules! parse_enum {
    ($item:expr, $key:expr, $i:expr, $t:ty) => {
        serde_json::from_value::<$t>($item[$key].clone()).map_err(|_| {
            format!(
                "nodo {}: valor inválido en \"{}\": {}",
                $i, $key, $item[$key]
            )
        })?
    };
}

fn parse_visual_split(raw: Option<&serde_json::Value>, narration: &str) -> Option<VisualSplit> {
    let raw = raw?.as_object()?;
    if raw.len() != 3 {
        return None;
    }
    let after_word = usize::try_from(raw.get("after_word")?.as_u64()?).ok()?;
    let before = raw.get("before")?.as_str()?.trim();
    let after = raw.get("after")?.as_str()?.trim();
    let min_words =
        (MIN_SHOT_SECONDS * ferimenty_domain::logic::timeline::WORDS_PER_SECOND).ceil() as usize;
    if after_word < min_words
        || count_words(narration).checked_sub(after_word)? < min_words
        || !short_text(before, 160)
        || !short_text(after, 160)
        || before.to_lowercase() == after.to_lowercase()
    {
        return None;
    }
    Some(VisualSplit {
        after_word,
        before: before.into(),
        after: after.into(),
        scene_after: None,
    })
}

pub(crate) fn parse_segmentation(
    content: &str,
    nodos_objetivo: u32,
    script: &str,
    approved_cast: &[CastAnchor],
) -> Result<SegmentProposal, String> {
    let v = extract_json(content, "segmentador").map_err(|e| e.to_string())?;
    let nodos = v["nodos"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("falta la lista \"nodos\" (o está vacía)")?;
    let cat = AssetCatalog::embedded();
    let mut personajes: Vec<Character> = Vec::new();
    for c in v["personajes"].as_array().into_iter().flatten().take(4) {
        let nombre = c["nombre"].as_str().unwrap_or("").trim().to_lowercase();
        if nombre.is_empty() || personajes.iter().any(|x| x.nombre == nombre) {
            continue;
        }
        let wanted = c["symbol_id"].as_str().unwrap_or("");
        let anchor = approved_cast.iter().find(|anchor| {
            anchor.name.trim().to_lowercase() == nombre || anchor.symbol_id == nombre
        });
        let symbol_id = if let Some(anchor) = anchor {
            anchor.symbol_id.clone()
        } else if cat.cast.contains_key(wanted) {
            wanted.to_string()
        } else if cat.cast.contains_key(&nombre) {
            nombre.clone()
        } else {
            cat.cast
                .keys()
                .find(|k| !personajes.iter().any(|x| &x.symbol_id == *k))
                .cloned()
                .unwrap_or_else(|| "cuerpo".into())
        };
        personajes.push(Character {
            nombre,
            descripcion: c["descripcion"].as_str().unwrap_or("").to_string(),
            symbol_id,
        });
    }
    let names: Vec<String> = personajes.iter().map(|c| c.nombre.clone()).collect();
    let mut beats = Vec::with_capacity(nodos.len());
    for (i, n) in nodos.iter().enumerate() {
        let texto = strip_sound_annotations(n["texto_narracion"].as_str().unwrap_or(""));
        let tipo = parse_enum!(n, "tipo", i, BeatType);
        let emocion = parse_enum!(n, "emocion", i, Emotion);
        let fase = parse_enum!(n, "fase", i, Phase);
        let presentes: Vec<String> = n["personajes_presentes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(str::to_lowercase))
            .filter(|x| names.contains(x))
            .take(2)
            .collect();
        let visual_split = parse_visual_split(n.get("visual_split"), &texto);
        beats.push(Beat {
            id: BeatId::from_counter(i as u32 + 1),
            duracion_estimada_seg: estimate_duration_seg(&texto),
            texto_narracion: texto,
            concepto: n["concepto"].as_str().unwrap_or("").trim().to_string(),
            tipo,
            emocion,
            fase,
            personajes_presentes: presentes,
            audio: None,
            escena: None,
            visual_split,
        });
    }
    let mut spare = (nodos_objetivo as usize).saturating_sub(beats.len());
    for beat in &mut beats {
        if beat.visual_split.is_some() {
            if spare == 0 {
                beat.visual_split = None;
            } else {
                spare -= 1;
            }
        }
    }
    let report = validate_segmentation(&beats, nodos_objetivo, script, &names);
    if !report.ok {
        let msg: Vec<String> = report
            .errors
            .iter()
            .map(|e| {
                format!(
                    "[{}] {} {}{}",
                    e.code,
                    e.path,
                    e.message,
                    e.hint
                        .as_deref()
                        .map(|h| format!(" ({h})"))
                        .unwrap_or_default()
                )
            })
            .collect();
        return Err(msg.join("; "));
    }
    Ok(SegmentProposal { personajes, beats })
}

#[derive(Clone, Copy)]
pub(crate) struct Generation {
    pub role: LlmRole,
    pub max_tokens: u32,
    pub temperature: f32,
    pub thinking: Thinking,
}

impl Generation {
    pub(crate) fn fast(role: LlmRole, max_tokens: u32, temperature: f32) -> Self {
        Self {
            role,
            max_tokens,
            temperature,
            thinking: Thinking::Off,
        }
    }
}

impl Inner {
    pub(crate) async fn chat(
        &self,
        cancel: &CancelToken,
        generation: Generation,
        system: &str,
        user: String,
    ) -> Result<ChatResponse, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        self.d
            .llm
            .chat(
                ChatRequest {
                    role: generation.role,
                    system: system.to_string(),
                    user,
                    json_schema: None,
                    temperature: generation.temperature,
                    max_tokens: generation.max_tokens,
                    thinking: generation.thinking,
                    stream_to: None,
                },
                cancel,
            )
            .await
    }
}

impl Ctx {
    /// Pregunta al LLM y parsea la respuesta; si es inválida (o truncada) reintenta devolviéndole el
    /// error como feedback, hasta `llm_max_retries` veces. Devuelve `LlmOutput` al agotarse.
    pub(crate) async fn ask<T>(
        &self,
        cancel: &CancelToken,
        generation: Generation,
        system: &str,
        user: &str,
        parse: impl Fn(&str) -> Result<T, String>,
    ) -> Result<T, FerimentyError> {
        let mut prompt = user.to_string();
        let mut last = String::new();
        for attempt in 1..=self.inner.cfg.llm_max_retries.max(1) {
            let resp = self
                .inner
                .chat(cancel, generation, system, prompt.clone())
                .await?;
            if resp.thinking_truncated && matches!(generation.thinking, Thinking::Budget { .. }) {
                self.warn(Stage::Script, "thinking_budget_reached",
                    "Se alcanzó el tope de razonamiento. El mismo modelo continuó con la respuesta.").await;
            }
            let parsed = if resp.truncated {
                Err("la respuesta se cortó por el tope de tokens; responde más corto".to_string())
            } else {
                parse(&resp.content)
            };
            match parsed {
                Ok(t) => return Ok(t),
                Err(msg) => {
                    tracing::debug!(role = ?generation.role, attempt, %msg, "salida del LLM inválida; reintento con feedback");
                    prompt = format!(
                        "{user}\n\nTU RESPUESTA ANTERIOR FUE INVÁLIDA: {msg}\nCorrígela y responde de nuevo respetando exactamente el formato pedido."
                    );
                    last = msg;
                }
            }
        }
        Err(FerimentyError::LlmOutput(last))
    }
}
