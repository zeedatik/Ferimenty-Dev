//! Prompts y mensajes de usuario del guion por esfuerzo (contrato v8): escritor en tres niveles,
//! crítico con rúbrica y extractor de memoria. Los marcadores `{{...}}` los rellena el código; el
//! modelo nunca los ve sin sustituir. El rango de palabras viene de `words_band` (una sola
//! constante de ritmo en el dominio).

use crate::llm::system_prompt;
use ferimenty_domain::logic::catalog;
use ferimenty_domain::logic::effort::{EffortPolicy, ThinkingPlan};
use ferimenty_domain::logic::rubric::CriticCriteria;
use ferimenty_domain::logic::script_checks::{
    NameCandidate, ScriptFindings, fold, story_words_band,
};
use ferimenty_domain::{CriticFeedback, MemoryDepth, Project, StoryDepth};
use ferimenty_playbook::{AssetCatalog, StyleTokens};
use serde_json::json;

fn language_name(code: &str) -> &'static str {
    match code {
        "en" => "inglés",
        "pt" => "portugués",
        "fr" => "francés",
        _ => "español",
    }
}

/// Un nombre que da la propia idea («una niña llamada Lía»).
pub(crate) fn suggested_protagonist(idea: &str) -> Option<String> {
    let words: Vec<&str> = idea
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    words.windows(2).find_map(|w| {
        let key = fold(w[0]);
        let next = w[1];
        (matches!(key.as_str(), "llamado" | "llamada" | "llama" | "apodado")
            && next.chars().next().is_some_and(char::is_uppercase))
        .then(|| next.to_string())
    })
}

pub(crate) fn writer_system(policy: &EffortPolicy, p: &Project) -> String {
    let band = story_words_band(p.duracion_objetivo_seg, p.ajustes.profundidad_historia);
    let paragraphs = (band.target as f32 / 45.0).round().max(3.0) as u32;
    system_prompt(policy.writer_prompt)
        .replace("{{idioma}}", language_name(&p.ajustes.idioma))
        .replace("{{palabras_min}}", &band.min.to_string())
        .replace("{{palabras_max}}", &band.max.to_string())
        .replace("{{palabras_objetivo}}", &band.target.to_string())
        .replace("{{parrafos_aprox}}", &paragraphs.to_string())
}

fn story_depth_guide(p: &Project) -> &'static str {
    match p.ajustes.profundidad_historia {
        Some(StoryDepth::Low) => {
            "Breve. Cuenta el hecho central con un objetivo, una acción y su resultado. Usa detalles concretos solo cuando expliquen una decisión o ayuden a imaginar el momento."
        }
        Some(StoryDepth::Medium) => {
            "Equilibrada. Establece qué quiere el protagonista y qué se lo impide. Encadena la decisión principal con su consecuencia e incluye uno o dos detalles que sitúen la escena."
        }
        Some(StoryDepth::High) => {
            "A fondo. Desarrolla la motivación, el obstáculo, una decisión con un costo y una consecuencia que cambie la situación. Incluye detalles concretos que expliquen un cambio o preparen el desenlace. Da espacio a los momentos decisivos y evita subtramas de relleno."
        }
        None => "",
    }
}

pub(crate) fn writer_user(p: &Project) -> String {
    let band = story_words_band(p.duracion_objetivo_seg, p.ajustes.profundidad_historia);
    let mut s = format!(
        "IDEA: {}\nduracion_objetivo: {} s\npalabras: {}-{} (objetivo {})\n",
        p.prompt_inicial.trim(),
        p.duracion_objetivo_seg.round() as u32,
        band.min,
        band.max,
        band.target
    );
    if p.ajustes.profundidad_historia.is_some() {
        s.push_str(&format!(
            "profundidad_historia: {}\nDistribuye las palabras entre planteamiento, desarrollo y cierre. Dedica la mayor parte al desarrollo y cuenta lo que ocurre después de la decisión principal.\n",
            story_depth_guide(p)
        ));
    }
    let tones = catalog::tones_description(&p.ajustes.tonos_guion);
    if !tones.is_empty() {
        s.push_str(&format!("tono: {tones}\n"));
    }
    let cons = catalog::combined_constraints(&p.ajustes);
    if !cons.is_empty() {
        s.push_str(&format!("restricciones: {cons}\n"));
    }
    if let Some(name) = suggested_protagonist(&p.prompt_inicial) {
        s.push_str(&format!("protagonista_sugerido: {name}\n"));
    }
    s
}

pub(crate) fn rewrite_user(
    p: &Project,
    prev: &str,
    findings: &ScriptFindings,
    feedback: Option<&CriticFeedback>,
    include_warnings: bool,
) -> String {
    let mut prompt = format!("{}\nGUION ANTERIOR:\n{prev}\n", writer_user(p));
    let lines = findings.as_prompt_lines(include_warnings);
    if !lines.is_empty() {
        prompt.push_str(&format!(
            "\nHALLAZGOS DEL PROGRAMA (corrígelos todos):\n{}\n",
            lines.join("\n")
        ));
    }
    if let Some(fb) = feedback {
        prompt.push_str(&format!(
            "\nFEEDBACK DEL CRÍTICO (puntaje {}):\n{}\n",
            fb.score, fb.comentarios
        ));
    }
    prompt.push_str("\nEntrega el guion nuevo completo, solo el texto narrado.");
    prompt
}

pub(crate) fn critic_system(policy: &EffortPolicy) -> String {
    let mut s = system_prompt("critico_rubrica");
    if policy.critic_thinking != ThinkingPlan::Off {
        s.push('\n');
        s.push_str(&system_prompt("critico_rubrica_alto"));
    }
    s
}

pub(crate) fn critic_user(p: &Project, text: &str, findings: &ScriptFindings) -> String {
    let m = &findings.measured;
    let band = m.band.unwrap_or_else(|| {
        story_words_band(p.duracion_objetivo_seg, p.ajustes.profundidad_historia)
    });
    let protagonist = m.protagonist.as_ref().map_or_else(
        || "ninguno".to_string(),
        |c| format!("{} (apariciones={})", c.name, c.count),
    );
    format!(
        "IDEA ORIGINAL: {}\nduracion_objetivo: {} s\n{}DATOS MEDIDOS: palabras={} (banda {}-{}), protagonista_detectado={protagonist}, primera_frase_palabras={}\nGUION A EVALUAR:\n{text}",
        p.prompt_inicial.trim(),
        p.duracion_objetivo_seg.round() as u32,
        p.ajustes
            .profundidad_historia
            .map_or_else(String::new, |_| format!(
                "PROFUNDIDAD SOLICITADA: {} Aplica la rúbrica al nivel solicitado.\n",
                story_depth_guide(p)
            )),
        m.words,
        band.min,
        band.max,
        m.first_sentence_words
    )
}

pub(crate) struct CriticReply {
    pub score: f32,
    pub comentarios: String,
    pub veto: Option<String>,
}

/// Rúbrica nueva (`criterios`) o respuesta heredada (`score`).
pub(crate) fn parse_critic(content: &str) -> Result<CriticReply, String> {
    let v = ferimenty_domain::logic::llm_text::extract_json(content, "crítico")
        .map_err(|e| e.to_string())?;
    let comentarios = v["comentarios"].as_str().unwrap_or("").trim().to_string();
    if v.get("criterios").is_some() {
        let criteria = CriticCriteria::from_json(&v["criterios"])?;
        return Ok(CriticReply {
            score: criteria.score(),
            comentarios,
            veto: criteria.veto().map(str::to_string),
        });
    }
    let score = v["score"]
        .as_f64()
        .ok_or("falta \"criterios\" (o el campo numérico \"score\")")? as f32;
    if !(0.0..=10.0).contains(&score) {
        return Err(format!("score {score} fuera de 0..10"));
    }
    Ok(CriticReply {
        score,
        comentarios,
        veto: None,
    })
}

pub(crate) fn depth_name(depth: MemoryDepth) -> &'static str {
    match depth {
        MemoryDepth::Basica => "basica",
        MemoryDepth::Estandar => "estandar",
        MemoryDepth::Profunda => "profunda",
    }
}

/// Esquema JSON que se pide según la profundidad: cuanto menos se pide, menos escribe el 4B (y menos
/// tarda); el análisis del código tolera las claves que falten.
fn extractor_schema(depth: MemoryDepth) -> &'static str {
    match depth {
        MemoryDepth::Basica => {
            r#"{"setting":{"place":"","era":"","backdrop":""},
 "protagonist":{"name":"","role":"","appearance":"","goal":""},
 "cast":[{"name":"","symbol_id":"","anchor":""}],
 "locations":[{"name":"","kind":"principal","description":""}],
 "style":{"palette":[]}}"#
        }
        MemoryDepth::Estandar => {
            r#"{"setting":{"place":"","era":"","backdrop":""},
 "protagonist":{"name":"","role":"","appearance":"","personality":"","goal":"","inferred":false},
 "cast":[{"name":"","symbol_id":"","anchor":"","accessories":[]}],
 "characters":[{"name":"","role":"","appearance":"","relation":"","inferred":false}],
 "locations":[{"name":"","kind":"principal","description":"","inferred":false}],
 "recurring_props":[{"name":"","description":"","owner":"","accessory_id":""}],
 "style":{"palette":[]}}"#
        }
        MemoryDepth::Profunda => {
            r#"{"setting":{"place":"","era":"","backdrop":""},
 "protagonist":{"name":"","role":"","appearance":"","personality":"","goal":"","flaw":"","distinguishing_features":[],"inferred":false},
 "cast":[{"name":"","symbol_id":"","anchor":"","accessories":[]}],
 "characters":[{"name":"","role":"","appearance":"","personality":"","relation":"","distinguishing_features":[],"inferred":false}],
 "locations":[{"id":"l1","name":"","kind":"principal","description":"","light":"","time_of_day":"","weather":"","colors":[],"objects":[],"inferred":false}],
 "recurring_props":[{"name":"","description":"","owner":"","accessory_id":""}],
 "style":{"palette":[]},
 "tone":"","motifs":[]}"#
        }
    }
}

pub(crate) fn extractor_system(depth: MemoryDepth) -> String {
    let detail = match depth {
        MemoryDepth::Basica => {
            "Básica: solo protagonista (name, role, appearance, goal), reparto, UNA localización con name y description, y paleta."
        }
        MemoryDepth::Estandar => {
            "Estándar: lo básico y además la personalidad del protagonista, los personajes secundarios que nombre el guion (appearance y relation), hasta 3 localizaciones y los objetos que se repitan."
        }
        MemoryDepth::Profunda => {
            "Profunda: todo lo estándar y además, en la localización principal, light, time_of_day, weather, colors (hasta 4) y objects (hasta 5), y tone (80 caracteres) y motifs (hasta 4)."
        }
    };
    system_prompt("extractor_memoria")
        .replace("{{profundidad}}", depth_name(depth))
        .replace("{{detalle_profundidad}}", detail)
        .replace("{{esquema}}", extractor_schema(depth))
}

pub(crate) fn extractor_user(
    p: &Project,
    text: &str,
    depth: MemoryDepth,
    candidates: &[NameCandidate],
    retry: &[String],
) -> String {
    let catalog = AssetCatalog::embedded();
    let style = &p.ajustes.estilo;
    let palette = StyleTokens::load(&style.preset, style.acento.as_deref())
        .map(|tokens| tokens.colors.into_keys().collect::<Vec<_>>())
        .unwrap_or_default();
    let cands: Vec<_> = candidates
        .iter()
        .take(5)
        .map(|c| json!({"name": c.name, "apariciones": c.count}))
        .collect();
    let mut s = format!(
        "CANDIDATOS DE PROTAGONISTA (calculados): {}\nCATÁLOGO: {}\nprofundidad: {}\nGUION APROBADO:\n{text}\n",
        json!(cands),
        json!({
            "preset": style.preset, "palette": palette,
            "symbols": catalog.cast.keys().collect::<Vec<_>>(),
            "accessories": catalog.props.keys().collect::<Vec<_>>(),
        }),
        depth_name(depth)
    );
    if !retry.is_empty() {
        s.push_str(&format!(
            "\nHALLAZGOS DEL PROGRAMA sobre tu respuesta anterior (corrígelos):\n{}\n",
            retry
                .iter()
                .map(|l| format!("- {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_domain::logic::timeline::WORDS_PER_SECOND;
    use ferimenty_domain::{Project, ScriptEffort};

    fn project(seconds: f32) -> Project {
        serde_json::from_value(json!({
            "id": "p", "nombre": "n", "prompt_inicial": "Una niña llamada Lía encuentra una llave",
            "duracion_objetivo_seg": seconds, "estado": "BORRADOR", "version": 1,
            "ajustes": serde_json::to_value(ferimenty_domain::ProjectSettings::default()).unwrap(),
            "guion": {"versiones": [], "aprobado_por_usuario": false, "version_aprobada": null},
            "personajes": [], "beats": [], "siguiente_beat": 1,
            "creado_en": "2026-11-19T00:00:00Z", "actualizado_en": "2026-11-19T00:00:00Z"
        }))
        .unwrap()
    }

    #[test]
    fn writer_prompts_carry_the_computed_range_in_every_effort() {
        for effort in ScriptEffort::ALL {
            let policy = EffortPolicy::for_effort(effort);
            let system = writer_system(&policy, &project(60.0));
            let band = story_words_band(60.0, None);
            assert_eq!(band.target, (60.0 * WORDS_PER_SECOND).round() as u32);
            assert!(
                system.contains(&format!("entre {} y {} palabras", band.min, band.max)),
                "{effort:?}"
            );
            assert!(system.contains(&format!("objetivo {}", band.target)));
            assert!(!system.contains("{{"), "{effort:?}: marcador sin sustituir");
            let lower = system.to_lowercase();
            assert!(
                !lower.contains("palabras por segundo") && !lower.contains("2.0 palabras"),
                "{effort:?}: cifra de ritmo en el prompt"
            );
            let words = system.split_whitespace().count();
            let (lo, hi) = match effort {
                ScriptEffort::Low => (200, 400),
                ScriptEffort::Medium => (400, 700),
                ScriptEffort::High => (500, 1100),
            };
            assert!((lo..=hi).contains(&words), "{effort:?}: {words} palabras");
        }
    }

    #[test]
    fn user_message_has_range_and_suggested_name() {
        let user = writer_user(&project(60.0));
        assert!(user.contains("palabras: 138-186 (objetivo 162)"), "{user}");
        assert!(user.contains("protagonista_sugerido: Lía"));
        assert!(
            !writer_user(&{
                let mut p = project(60.0);
                p.prompt_inicial = "Un faro y una tormenta".into();
                p
            })
            .contains("protagonista_sugerido")
        );
    }

    #[test]
    fn critic_and_extractor_prompts_are_complete() {
        let low = critic_system(&EffortPolicy::for_effort(ScriptEffort::Low));
        let high = critic_system(&EffortPolicy::for_effort(ScriptEffort::High));
        assert!(low.contains("conflicto_apuestas") && !low.contains("Antes de puntuar, razona"));
        assert!(high.contains("Antes de puntuar, razona"));
        for depth in [
            MemoryDepth::Basica,
            MemoryDepth::Estandar,
            MemoryDepth::Profunda,
        ] {
            let s = extractor_system(depth);
            assert!(!s.contains("{{") && s.contains("\"protagonist\""));
            assert_eq!(s.contains("recurring_props"), depth != MemoryDepth::Basica);
        }
    }

    #[test]
    fn critic_parser_accepts_rubric_and_legacy() {
        let r = parse_critic(
            r#"{"criterios":{"gancho":2,"protagonista":0,"conflicto_apuestas":2,"arco":2,"cierre":2,"desarrollo":2,"ritmo_claridad":2},"comentarios":"x"}"#,
        )
        .unwrap();
        assert!(r.veto.is_some() && r.score >= 8.0);
        let legacy = parse_critic(r#"{"score":8.5,"comentarios":"ok","aprobado":true}"#).unwrap();
        assert_eq!(legacy.score, 8.5);
        assert!(legacy.veto.is_none());
        assert!(parse_critic(r#"{"comentarios":"sin nada"}"#).is_err());
    }
}
