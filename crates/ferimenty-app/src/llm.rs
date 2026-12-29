//! Roles del LLM interno (escritor, crítico, segmentador): prompts del playbook, parseo estricto y
//! reintento con el error como feedback (docs/14 §2). Las escenas tienen su propio bucle
//! (`stages::scenes`).

use crate::core::{Ctx, Inner};
use crate::segmenter::SegmentProposal;
use ferimenty_domain::logic::density::{SegmentTarget, script_words_of, trim_splits};
use ferimenty_domain::logic::llm_text::{clean_script_text, extract_json, strip_sound_annotations};
use ferimenty_domain::logic::timeline::{BRIEF_BELOW_SEG, count_words, estimate_duration_seg};
use ferimenty_domain::logic::validate::validate_segmentation_target;
use ferimenty_domain::{
    Beat, BeatId, BeatType, CancelToken, CastAnchor, Character, Emotion, FerimentyError,
    MIN_SHOT_SECONDS, Phase, Project, Stage, VisualSplit,
};
use ferimenty_playbook::{AssetCatalog, asset_str};
use ferimenty_ports::{ChatRequest, ChatResponse, LlmRole, Thinking};
use serde_json::{Value, json};

/// Texto del prompt de sistema embebido (`assets/prompts/<name>.md`).
pub(crate) fn system_prompt(name: &str) -> String {
    asset_str(&format!("prompts/{name}.md"))
        .unwrap_or_default()
        .to_string()
}

pub(crate) fn segmenter_user(p: &Project, script: &str, target: &SegmentTarget) -> String {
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
    let words = script_words_of(script);
    let density = if target.range {
        format!(
            "modo_densidad: rango\nnodos_minimo: {}\nnodos_maximo: {}\nnodos_objetivo: {}\n",
            target.min, target.max, target.ideal
        )
    } else {
        format!(
            "modo_densidad: exacto\nnodos_objetivo: {} (EXACTAMENTE {} nodos; ni más ni menos)\npalabras_por_nodo: {}\n",
            target.ideal,
            target.ideal,
            (words as f32 / target.ideal.max(1) as f32).round() as u32
        )
    };
    let brief = if p.duracion_objetivo_seg < BRIEF_BELOW_SEG {
        "VIDEO BREVE: cuando una misma acción ocupa varios nodos, cada uno es una fase distinta (preparación, gesto, resultado) con un concepto que muestra la postura o el estado de ese momento, sin repetir la imagen. No hacen falta todas las fases narrativas.\n"
    } else {
        ""
    };
    let editorial = crate::script_prompts::editorial(&p.prompt_inicial).guide();
    format!(
        "SIMBOLOS DE PERSONAJE DISPONIBLES: {}\nduracion_objetivo: {}\n{density}{approved_cast}{brief}PROPÓSITO EDITORIAL: {editorial}\nGUION:\n{script}",
        chars
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        p.duracion_objetivo_seg.round() as u32
    )
}

/// Mínimo de palabras para dar por recibido un guion (un video breve tiene una o dos oraciones).
pub(crate) const fn script_floor_words(brief: bool) -> usize {
    if brief { 3 } else { 20 }
}

pub(crate) fn parse_script(content: &str, floor: usize) -> Result<String, String> {
    let mut t = clean_script_text(content);
    // Compatibilidad: un modelo que aún responde {"text": "..."} entrega el guion en `text`.
    if t.starts_with('{')
        && let Ok(serde_json::Value::Object(o)) = serde_json::from_str(&t)
        && let Some(text) = o.get("text").and_then(|v| v.as_str())
    {
        t = clean_script_text(text);
    }
    if count_words(&t) < floor {
        return Err(format!(
            "el guion es demasiado corto o está vacío (mínimo {floor} palabras)"
        ));
    }
    Ok(t)
}

fn short_text(value: &str, max: usize) -> bool {
    value.chars().count() <= max && value.chars().any(char::is_alphanumeric)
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
    target: &SegmentTarget,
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
    // Una cosa descrita como personaje no lleva símbolo humano; queda como objeto de la voz.
    personajes.retain(|c| {
        !ferimenty_playbook::protagonist::is_thing_character(script, &c.nombre, &c.descripcion)
    });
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
            .take(3)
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
            voz: None,
        });
    }
    trim_splits(&mut beats, target.max);
    // La cantidad la resuelve la etapa (reintento con feedback y ajuste determinista).
    let report = validate_segmentation_target(&beats, target, script, &names);
    if report.errors.iter().any(|e| e.code != "beat_count") {
        let msg: Vec<String> = report
            .errors
            .iter()
            .filter(|e| e.code != "beat_count")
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
        self.chat_with_schema(cancel, generation, system, user, None)
            .await
    }

    pub(crate) async fn chat_with_schema(
        &self,
        cancel: &CancelToken,
        generation: Generation,
        system: &str,
        user: String,
        json_schema: Option<Value>,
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
                    json_schema,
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

#[cfg(test)]
mod thing_tests {
    use super::*;

    #[test]
    fn a_thing_described_as_a_character_leaves_the_cast() {
        let script = "Teresa suelta un globo.";
        let reply = serde_json::json!({
            "personajes": [
                {"nombre":"teresa", "descripcion":"a woman in a green coat", "symbol_id":"cuerpo"},
                {"nombre":"globo", "descripcion":"a red balloon", "symbol_id":"cuerpo"}
            ],
            "nodos": [{
                "texto_narracion": script, "concepto": "globo", "tipo": "solo",
                "emocion": "neutral", "fase": "gancho",
                "personajes_presentes": ["teresa", "globo"]
            }]
        });
        let proposal =
            parse_segmentation(&reply.to_string(), &SegmentTarget::exact(1), script, &[]).unwrap();
        assert_eq!(proposal.personajes.len(), 1);
        assert_eq!(proposal.beats[0].personajes_presentes, ["teresa"]);
    }
}
