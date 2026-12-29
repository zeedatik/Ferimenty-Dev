//! `FakeLlm`: respuestas válidas y estables por `LlmRole`, con modos para forzar salidas
//! inválidas, truncadas, con `<think>` o errores (docs/14 §5.1).
//!
//! Convenciones del texto de entrada que el fake lee (lo mínimo, tolerante):
//! - Segmentador: busca `nodos_objetivo` seguido de un número (def. = nº de oraciones, mín. 6)
//!   y toma como oraciones las del `user` que tengan >= 4 palabras y no contengan `:{}[]"`.
//! - Autor/corrector de escena: busca un token `bNN` (def. `b01`), la palabra tras `tipo`
//!   (`title|solo|duo|prop|compare|thought|alert|stat|quote|list|cta`, def. `solo`) y `9:16`/`16:9`.

use async_trait::async_trait;
use ferimenty_domain::{BackendInfo, CancelToken, FerimentyError};
use ferimenty_ports::{ChatRequest, ChatResponse, LlmBackend, LlmRole};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Respuesta programada para una llamada (`Scripted`).
#[derive(Clone, Debug)]
pub enum Reply {
    /// Salida válida para el rol.
    Valid,
    /// Texto literal.
    Text(String),
    /// Salida válida cortada a la mitad con `truncated = true` (JSON truncado).
    Truncated,
    /// Basura que no cumple ningún formato.
    Invalid,
    /// Salida válida precedida de `<think>...</think>` en `content`.
    Think,
    /// Error del backend.
    Error(FerimentyError),
}

pub struct FakeLlm {
    script: Mutex<VecDeque<Reply>>,
    always_think: bool,
    calls: Mutex<Vec<ChatRequest>>,
    unloads: AtomicU32,
}

impl Default for FakeLlm {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeLlm {
    /// Siempre salida válida.
    pub fn new() -> Self {
        Self::scripted(Vec::new())
    }
    /// Consume una `Reply` por llamada; agotado el guion responde `Valid`.
    pub fn scripted(replies: Vec<Reply>) -> Self {
        Self {
            script: Mutex::new(replies.into()),
            always_think: false,
            calls: Mutex::new(Vec::new()),
            unloads: AtomicU32::new(0),
        }
    }
    /// Todas las respuestas válidas llevan `<think>` en el contenido.
    pub fn with_think(mut self) -> Self {
        self.always_think = true;
        self
    }
    pub fn calls(&self) -> Vec<ChatRequest> {
        self.calls.lock().unwrap().clone()
    }
    pub fn call_count(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
    pub fn unload_count(&self) -> u32 {
        self.unloads.load(Ordering::SeqCst)
    }

    /// Salida válida y estable para el rol (público para que los tests la comparen).
    pub fn valid_content(req: &ChatRequest) -> String {
        match req.role {
            // Traducción adaptada de las escenas para una versión en otro idioma (`variant_svc`).
            LlmRole::ScriptWriter if req.system.contains("adaptador de guiones") => translation_json(&req.user),
            LlmRole::ScriptWriter => script_text_for(&req.user),
            LlmRole::Critic => json!({
                "score": 8.5,
                "comentarios": "Gancho claro y ritmo constante; cierra con una llamada a la acción.",
                "aprobado": true
            })
            .to_string(),
            LlmRole::Segmenter if req.user.starts_with("REESCRITURA DE UN MOMENTO CLAVE") => {
                rewrite_json(&req.user)
            }
            LlmRole::Segmenter => segmenter_json(&req.user),
            LlmRole::SceneAuthor | LlmRole::SceneFixer => scene_json(&req.user),
            LlmRole::SceneIllustrator => r#"{"candidate":0,"recipe":"none","layers":[]}"#.into(),
            LlmRole::SceneDirector => direction_json(&req.user),
            LlmRole::MemoryExtractor => extractor_json(&req.user),
        }
    }
}

const SCRIPT: [&str; 3] = [
    "Imagina que cada mañana empieza con una decisión pequeña. Esa decisión parece inofensiva, pero se repite cientos de veces.",
    "Con el tiempo, el hábito dibuja el camino sin que lo notes. Por eso conviene mirarlo de frente y entender cómo funciona.",
    "Un cambio mínimo, sostenido, pesa más que un gran impulso. Empieza hoy con un solo paso y deja que el resto llegue.",
];

fn script_text() -> String {
    SCRIPT.join("\n\n")
}

/// Párrafos del guion simulado con protagonista (Marta), gancho y lugar (el faro); se repiten los del
/// medio hasta alcanzar el objetivo de palabras del mensaje (`objetivo N`).
const STORY_OPEN: &str = "¿Quién dejó encendida la linterna del faro vacío esta noche? Marta lo supo en cuanto subió la escalera, porque ella era la única guardiana de la isla y nadie más tenía llave.";
const STORY_MIDDLE: [&str; 4] = [
    "Marta tocó el cristal todavía caliente y sintió miedo, porque alguien había entrado en el faro mientras ella dormía junto al muelle. Tomás, el pescador, le había advertido que no subiera sola, pero Marta nunca pedía ayuda.",
    "En la cima encontró una carta sin firma y una puerta que daba al acantilado. Marta decidió abrirla despacio y el viento apagó la linterna que llevaba en la mano, dejando todo el faro a oscuras.",
    "Entonces oyó la voz de Tomás gritando desde el muelle y comprendió que el aviso era verdadero. Marta bajó los escalones de dos en dos, con el corazón golpeándole el pecho y la carta apretada en el puño.",
    "Abajo, el pescador le confesó que había sido él quien encendió la luz para llamarla antes de la tormenta. Marta lo escuchó en silencio, guardó la carta y entendió por fin lo que costaba aceptar una ayuda.",
];
const STORY_CLOSE: &str = "Esa noche Marta encendió el faro con Tomás a su lado, y ningún barco de la isla se perdió en la tormenta.";

fn script_text_for(user: &str) -> String {
    let Some(target) = first_number_after(user, "(objetivo ") else {
        return script_text();
    };
    // Video breve: una sola oración recortada a la banda pedida.
    if first_number_after(user, "duracion_objetivo:").is_some_and(|s| s < 30) {
        let story = format!("{STORY_OPEN} {}", STORY_MIDDLE.join(" "));
        let cut: Vec<_> = story.split_whitespace().take(target as usize).collect();
        let text = cut.join(" ");
        return format!("{}.", text.trim_end_matches(['.', ',', ';', ':', '?', '!']));
    }
    let mut paragraphs = vec![STORY_OPEN.to_string()];
    let mut i = 0;
    // Basta llegar al 95 %: exigir el objetivo exacto añadía un párrafo entero por una o dos palabras
    // y se salía de la banda.
    while words(&paragraphs.join(" ")) + words(STORY_CLOSE) < target as u32 * 19 / 20 {
        paragraphs.push(STORY_MIDDLE[i % STORY_MIDDLE.len()].to_string());
        i += 1;
    }
    paragraphs.push(STORY_CLOSE.to_string());
    paragraphs.join("\n\n")
}

/// Memoria válida para el guion simulado: toma el protagonista del primer candidato del mensaje.
fn extractor_json(user: &str) -> String {
    let name = user
        .split("\"name\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .filter(|n| !n.is_empty())
        .unwrap_or("Marta");
    json!({
        "setting": {"place": "Faro de la isla", "era": "Actual", "backdrop": "Faro blanco sobre el acantilado"},
        "protagonist": {
            "name": name, "role": "Guardiana del faro", "appearance": "Chaqueta amarilla y linterna",
            "personality": "Tenaz y callada", "goal": "Encender el faro antes de la tormenta",
            "flaw": "No pide ayuda", "distinguishing_features": ["chaqueta amarilla"], "inferred": true
        },
        "cast": [{"name": name, "symbol_id": "cuerpo", "anchor": "Chaqueta amarilla y linterna", "accessories": []}],
        "characters": [{"name": "Tomás", "role": "Pescador", "appearance": "Barba gris", "personality": "", "relation": "Vecino", "distinguishing_features": [], "inferred": true}],
        "locations": [{"id": "l1", "name": "Faro", "kind": "principal", "description": "Torre blanca de piedra", "light": "Luz de tormenta", "time_of_day": "Noche", "weather": "Viento", "colors": ["blanco"], "objects": ["linterna"], "inferred": true}],
        "recurring_props": [],
        "style": {"preset": "simple-eficaz", "palette": ["blanco", "marino"]},
        "tone": "Tenso y esperanzador", "motifs": []
    })
    .to_string()
}

fn words(s: &str) -> u32 {
    s.split_whitespace().count() as u32
}

fn sentences(user: &str) -> Vec<String> {
    let mut v = Vec::new();
    for line in user.lines() {
        for s in line.split_inclusive(['.', '!', '?']) {
            let s = s.trim();
            if words(s) >= 4 && !s.contains([':', '{', '}', '[', ']', '"']) {
                v.push(s.to_string());
            }
        }
    }
    if v.is_empty() {
        v = SCRIPT
            .iter()
            .flat_map(|p| p.split_inclusive('.'))
            .map(|s| s.trim().to_string())
            .collect();
    }
    v
}

fn first_number_after(text: &str, key: &str) -> Option<usize> {
    let rest = &text[text.find(key)? + key.len()..];
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn segmenter_json(user: &str) -> String {
    let script = user
        .split_once("\nGUION:\n")
        .map_or(user, |(_, script)| script);
    let sents = sentences(script);
    let n = first_number_after(user, "nodos_objetivo")
        .unwrap_or_else(|| sents.len().max(6))
        .clamp(1, 200);
    const MIDDLE: [(&str, &str); 9] = [
        ("solo", "neutral"),
        ("duo", "tension"),
        ("prop", "neutral"),
        ("compare", "revelation"),
        ("thought", "calm"),
        ("alert", "tension"),
        ("stat", "revelation"),
        ("quote", "calm"),
        ("list", "neutral"),
    ];
    let nodos: Vec<Value> = (0..n)
        .map(|i| {
            let (lo, hi) = (i * sents.len() / n, (i + 1) * sents.len() / n);
            let texto = if hi > lo {
                sents[lo..hi].join(" ")
            } else {
                sents[i % sents.len()].clone()
            };
            let (tipo, emocion, fase) = if i == 0 {
                ("title", "neutral", "gancho")
            } else if i == n - 1 && n > 1 {
                ("cta", "calm", "cierre")
            } else {
                let (t, e) = MIDDLE[(i - 1) % MIDDLE.len()];
                let f = match i * 4 / n {
                    0 => "concepto",
                    1 => "mecanismo",
                    2 => "ejemplo",
                    _ => "peligro",
                };
                (t, e, f)
            };
            let concepto: Vec<&str> = texto.split_whitespace().take(6).collect();
            let presentes: Vec<&str> = match tipo {
                "title" | "cta" | "stat" | "list" | "quote" | "prop" => vec![],
                "duo" | "compare" => vec!["cuerpo", "defensa"],
                _ => vec!["cuerpo"],
            };
            json!({
                "texto_narracion": texto,
                "concepto": concepto.join(" "),
                "tipo": tipo,
                "emocion": emocion,
                "fase": fase,
                "personajes_presentes": presentes,
            })
        })
        .collect();
    json!({
        "personajes": [
            {"nombre": "cuerpo", "descripcion": "a calm protagonist in a plain red shirt", "symbol_id": "cuerpo"},
            {"nombre": "defensa", "descripcion": "a small suspicious companion wearing a green cap", "symbol_id": "defensa"}
        ],
        "nodos": nodos
    })
    .to_string()
}

/// Reescritura simulada de la narración de un beat: antepone un giro al texto actual.
fn rewrite_json(user: &str) -> String {
    let current = user
        .lines()
        .find_map(|l| l.strip_prefix("narración actual: "))
        .and_then(|raw| serde_json::from_str::<String>(raw).ok())
        .unwrap_or_default();
    json!({"texto_narracion": format!("Dicho de otro modo, {current}")}).to_string()
}

fn scene_json(user: &str) -> String {
    let tokens: Vec<&str> = user
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
        .collect();
    let beat_id = tokens
        .iter()
        .find(|t| t.len() >= 2 && t.starts_with('b') && t[1..].chars().all(|c| c.is_ascii_digit()))
        .copied()
        .unwrap_or("b01");
    const TIPOS: [&str; 11] = [
        "title", "solo", "duo", "prop", "compare", "thought", "alert", "stat", "quote", "list",
        "cta",
    ];
    let tipo = tokens
        .iter()
        .position(|t| t.eq_ignore_ascii_case("tipo"))
        .and_then(|i| tokens.get(i + 1))
        .map(|t| t.to_lowercase())
        .filter(|t| TIPOS.contains(&t.as_str()))
        .unwrap_or_else(|| "solo".into());
    let aspect = if user.contains("16:9") {
        "16:9"
    } else {
        "9:16"
    };
    let num = &beat_id[1..];
    let (template, cast, props, hero): (&str, Vec<Value>, Vec<Value>, &str) = match tipo.as_str() {
        "title" | "stat" => ("title-infographic", vec![], vec![], "title"),
        "duo" => (
            "duo-dialogue",
            vec![
                json!({"id":"cuerpo","pose":"front","expression":"worried","slot":"left","scale":1.0}),
                json!({"id":"defensa","pose":"peek","expression":"suspicious","slot":"right","scale":0.6}),
            ],
            vec![],
            "cast.0",
        ),
        "prop" => (
            "prop-focus",
            vec![],
            vec![json!({"id":"flor","slot":"center"})],
            "props.0",
        ),
        "compare" => (
            "scale-compare",
            vec![
                json!({"id":"cuerpo","pose":"front","expression":"neutral","slot":"left","scale":1.0}),
                json!({"id":"defensa","pose":"front","expression":"neutral","slot":"right","scale":0.6}),
            ],
            vec![],
            "cast.0",
        ),
        "thought" => ("thought-memory", vec![solo_cast()], vec![], "cast.0"),
        "alert" => ("alert-scene", vec![solo_cast()], vec![], "cast.0"),
        "quote" => ("quote-card", vec![], vec![], "title"),
        "cta" => ("cta-end", vec![], vec![], "title"),
        "list" => ("scene-vector", vec![], vec![], "title"),
        _ => ("solo-reaction", vec![solo_cast()], vec![], "cast.0"),
    };
    json!({
        "schema_version": 1,
        "scene_id": format!("s{num}"),
        "beat_id": beat_id,
        "est_duration": 3.9,
        "duration": null,
        "aspect": aspect,
        "template": template,
        "style_ref": "simple-eficaz",
        "phase": "mecanismo",
        "bg": {"token": "granate", "vignette": 1},
        "title": {"text": format!("ESCENA {}", beat_id.to_uppercase()), "accent_word": null},
        "chip": null,
        "cast": cast,
        "props": props,
        "marks": [],
        "hero": hero,
        "framing": null,
        "camera": {"move": "push-in", "amount": 1, "anchor": "center"},
        "transition_in": {"kind": "cut"},
        "fragment": null,
        "seed": 7
    })
    .to_string()
}

/// Dirección válida para el brief del `user`: título de la narración, el reparto declarado en el
/// brief (primero grande, el resto pequeño) y ningún prop.
fn direction_json(user: &str) -> String {
    let narration = user
        .lines()
        .find_map(|l| l.strip_prefix("narración: "))
        .and_then(|raw| serde_json::from_str::<String>(raw).ok())
        .unwrap_or_default();
    let title: Vec<String> = narration
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.chars().count() > 2)
        .take(3)
        .map(str::to_uppercase)
        .collect();
    let title = if title.is_empty() {
        "ESCENA".to_string()
    } else {
        title.join(" ")
    };
    let cast: Vec<Value> = user
        .lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("- ")?;
            Some(rest[..rest.find(" [símbolo ")?].to_string())
        })
        .take(2)
        .enumerate()
        .map(|(i, who)| {
            json!({"who": who, "intent": "de frente, atento", "size": if i == 0 { "large" } else { "small" }})
        })
        .collect();
    let shown = cast
        .first()
        .and_then(|c| c["who"].as_str())
        .unwrap_or("título")
        .to_string();
    json!({
        "visual_action": {"subject": shown, "verb": "mostrar la escena", "must_show": [shown], "shot": "medio"},
        "action": "Se ve el momento que cuenta la narración",
        "focal_point": "La figura principal",
        "composition": "Figura principal centrada y el resto a un lado",
        "title": title,
        "cast": cast,
        "props": [],
        "emphasis": "1 el título, 2 la figura",
        "data_point": null,
        "mood": null
    })
    .to_string()
}

fn solo_cast() -> Value {
    json!({"id":"cuerpo","pose":"front","expression":"worried","slot":"center","scale":1.0})
}

#[async_trait]
impl LlmBackend for FakeLlm {
    async fn chat(
        &self,
        req: ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        self.calls.lock().unwrap().push(req.clone());
        let reply = self
            .script
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Reply::Valid);
        let valid = Self::valid_content(&req);
        let think = |c: &str| format!("<think>Voy a razonar el pedido con calma.</think>\n{c}");
        let (content, truncated) = match reply {
            Reply::Valid if self.always_think => (think(&valid), false),
            Reply::Valid => (valid, false),
            Reply::Text(t) => (t, false),
            Reply::Truncated => {
                let cut = valid
                    .char_indices()
                    .nth(valid.chars().count() / 2)
                    .map_or(0, |(i, _)| i);
                (valid[..cut].to_string(), true)
            }
            Reply::Invalid => ("Lo siento, no puedo ayudar con eso {".to_string(), false),
            Reply::Think => (think(&valid), false),
            Reply::Error(e) => return Err(e),
        };
        let tokens_out = words(&content);
        if let Some(sink) = &req.stream_to {
            sink.on_tokens(&content, tokens_out);
        }
        Ok(ChatResponse {
            content,
            thinking: None,
            tokens_in: words(&req.system) + words(&req.user),
            tokens_out,
            truncated,
            thinking_truncated: false,
            thinking_tokens: None,
        })
    }

    async fn unload(&self) -> Result<(), FerimentyError> {
        self.unloads.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn describe(&self) -> BackendInfo {
        BackendInfo {
            adapter: "fake".into(),
            model: "fake-llm".into(),
            license: "n/a".into(),
        }
    }
}

/// Devuelve la lista de escenas del `user` con una narración en inglés por cada una (y título/chip si venían).
fn translation_json(user: &str) -> String {
    let doc: Value = serde_json::from_str(
        user.split("\n\nTU RESPUESTA ANTERIOR")
            .next()
            .unwrap_or(user),
    )
    .unwrap_or(Value::Null);
    let beats: Vec<Value> = doc["beats"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, b)| {
            let mut out = json!({
                "id": b["id"],
                "narration": format!("This is the English narration of scene {} and it was adapted by the model.", i + 1),
            });
            if b["title"].is_string() {
                out["title"] = json!(format!("Scene {} title", i + 1));
            }
            if b["chip"].is_string() {
                out["chip"] = json!(format!("Tag {}", i + 1));
            }
            out
        })
        .collect();
    json!({"beats": beats}).to_string()
}

#[cfg(test)]
mod script_tests {
    use super::*;
    use ferimenty_domain::logic::script_checks::{check_script, words_band};

    #[test]
    fn fake_story_passes_the_script_validators_for_every_duration() {
        for seconds in [
            5.0_f32, 8.0, 10.0, 20.0, 30.0, 60.0, 90.0, 120.0, 240.0, 600.0,
        ] {
            let band = words_band(seconds);
            let user = format!(
                "IDEA: algo\nduracion_objetivo: {seconds} s\npalabras: {}-{} (objetivo {})\n",
                band.min, band.max, band.target
            );
            let text = script_text_for(&user);
            let findings = check_script(&text, seconds, None);
            assert!(
                findings.errors.is_empty() && findings.warnings.is_empty(),
                "{seconds}: {findings:?}"
            );
        }
    }
}
