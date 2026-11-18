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
    Beat, BeatId, BeatType, CancelToken, Character, CriticFeedback, Emotion, FerimentyError, Phase,
    Project, Stage,
};
use ferimenty_playbook::{AssetCatalog, asset_str};
use ferimenty_ports::{ChatRequest, ChatResponse, LlmRole, Thinking};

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
    s.push_str(&format!("idioma: {}\n", p.ajustes.idioma));
    s
}

pub(crate) fn rewrite_user(p: &Project, prev: &str, fb: &CriticFeedback) -> String {
    format!(
        "{}\nGUION ANTERIOR:\n{prev}\n\nFEEDBACK DEL CRÍTICO (score {}):\n{}\n\nEntrega el guion nuevo completo.",
        writer_user(p),
        fb.score,
        fb.comentarios
    )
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
    format!(
        "SIMBOLOS DE PERSONAJE DISPONIBLES: {}\nduracion_objetivo: {}\nnodos_objetivo: {}\n\nGUION:\n{script}",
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

pub(crate) fn parse_segmentation(
    content: &str,
    nodos_objetivo: u32,
    script: &str,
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
        let symbol_id = if cat.cast.contains_key(wanted) {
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
        });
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
