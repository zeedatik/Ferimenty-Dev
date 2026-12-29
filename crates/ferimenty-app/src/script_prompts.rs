//! Prompts y mensajes de usuario del guion por esfuerzo (contrato v8): escritor en tres niveles,
//! crítico con rúbrica y extractor de memoria. Los marcadores `{{...}}` los rellena el código; el
//! modelo nunca los ve sin sustituir. El rango de palabras viene de `words_band` (una sola
//! constante de ritmo en el dominio).

use crate::llm::system_prompt;
use ferimenty_domain::logic::catalog;
use ferimenty_domain::logic::effort::{EffortPolicy, ThinkingPlan};
use ferimenty_domain::logic::idea_fidelity::has_proper_name;
use ferimenty_domain::logic::rubric::CriticCriteria;
use ferimenty_domain::logic::script_checks::{
    NameCandidate, ScriptFindings, fold, project_words_band,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Editorial {
    Story,
    Documentary,
    Explainer,
    Auto,
}

pub(crate) fn editorial(idea: &str) -> Editorial {
    let text = fold(idea);
    let words = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let starts = |prefixes: &[&str]| {
        prefixes.iter().any(|p| {
            words == *p
                || words
                    .strip_prefix(p)
                    .is_some_and(|tail| tail.starts_with(' '))
        })
    };
    if starts(&[
        "documental",
        "mini documental",
        "microdocumental",
        "reportaje",
        "haz un documental",
        "un documental",
        "video documental",
    ]) {
        Editorial::Documentary
    } else if starts(&[
        "explica",
        "explicame",
        "explicacion",
        "video explicativo",
        "un video explicando",
        "haz un video explicando",
        "como funciona",
        "como funcionan",
        "que ocurre cuando",
        "que pasa cuando",
        "que le pasa",
        "por que ocurre",
        "tutorial",
    ]) {
        Editorial::Explainer
    } else if starts(&[
        "cuento",
        "un cuento",
        "escribe un cuento",
        "relato",
        "una historia",
        "historia ficticia",
        "imagina que",
        "cuenta una historia",
    ]) || suggested_protagonist(idea).is_some()
    {
        Editorial::Story
    } else {
        Editorial::Auto
    }
}

impl Editorial {
    pub(crate) fn guide(self) -> &'static str {
        match self {
            Self::Story => {
                "Historia. Abre con un cambio concreto. Sigue una decisión, su consecuencia y el desenlace."
            }
            Self::Documentary => {
                "Documental. Abre con un contraste verificable. Ubica el caso si la idea da lugar o época, explica qué ocurrió y cierra con su consecuencia. Distingue hechos de hipótesis. Las cifras, años, causas y citas deben venir de la IDEA ORIGINAL. Si faltan datos, explica el contraste en palabras sin suplirlos con estimaciones ni con información recordada. Usa mapas, escalas o comparaciones si aclaran hechos aportados."
            }
            Self::Explainer => {
                "Explicativo. Abre con la pregunta o el efecto que se quiere entender. Presenta las piezas necesarias y encadena causa, mecanismo y resultado. Usa un ejemplo, una vista de conjunto o un corte esquemático cuando ayuden. Cierra contestando la pregunta inicial. Conserva el grado de certeza de la evidencia."
            }
            Self::Auto => {
                "Deduce el propósito de la idea y adapta la estructura. Un relato sigue decisiones y consecuencias. Un documental ubica hechos y explica su importancia. Una explicación ordena las partes o pasos de un mecanismo. Abre con el hecho, la pregunta o el cambio que interese y cierra cumpliendo esa promesa."
            }
        }
    }
}

pub(crate) fn unprovided_documentary_numbers(idea: &str, script: &str) -> Vec<String> {
    let numbers = |text: &str| -> std::collections::BTreeSet<String> {
        text.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')))
            .map(|part| part.trim_matches(['.', ',']).replace(',', "."))
            .filter(|part| !part.is_empty())
            .collect()
    };
    let allowed = numbers(idea);
    numbers(script)
        .difference(&allowed)
        .take(8)
        .cloned()
        .collect()
}

/// Instrucción de voz cuando el proyecto pide un narrador: una sola voz que también cuenta lo que dicen los personajes.
const NARRATOR_VOICE: &str = "VOZ: una sola voz en off, como alguien que cuenta la historia o presenta el tema (un cuentacuentos, un presentador). Si los personajes hablan, el narrador cuenta lo que dicen («—Ven —dijo Inés—.») o lo resume. No uses marcas [voz …], no empieces líneas con el nombre de quien habla y no escribas dos voces.";

fn narrator_mode(p: &Project) -> bool {
    p.ajustes.modo_voz == Some(ferimenty_domain::VoiceMode::Narrator)
}

/// Hasta esta duración el guion debe contar exactamente la idea.
const FAITHFUL_UP_TO_SEG: f32 = 10.0;

/// Video muy breve, en español y de relato: se compara con la idea tras escribirlo.
pub(crate) fn must_match_idea(p: &Project) -> bool {
    p.duracion_objetivo_seg <= FAITHFUL_UP_TO_SEG
        && p.ajustes.idioma.starts_with("es")
        && matches!(
            editorial(&p.prompt_inicial),
            Editorial::Story | Editorial::Auto
        )
}

/// Frases que caben en un video breve (unas nueve palabras cada una; tres como mucho hasta 10 s).
fn brief_sentences(p: &Project, target: u32) -> u32 {
    let sentences = target.div_ceil(9).max(2);
    if p.duracion_objetivo_seg <= FAITHFUL_UP_TO_SEG {
        sentences.min(3)
    } else {
        sentences
    }
}

pub(crate) fn writer_system(policy: &EffortPolicy, p: &Project) -> String {
    let band = project_words_band(p);
    let paragraphs = (band.target as f32 / 45.0).round().max(3.0) as u32;
    let purpose = editorial(&p.prompt_inicial);
    if band.brief {
        let sentences = brief_sentences(p, band.target);
        let mut faithful = String::new();
        if must_match_idea(p) {
            faithful.push_str("CUENTA EXACTAMENTE LA IDEA: el mismo sujeto, la misma acción y todos sus elementos, cantidades, colores y lugar. No añadas objetos, personajes, lugares, colores, cifras ni daños. Cada frase cuenta la acción o su resultado directo. Usa frases completas y repite quién actúa cuando pueda haber duda. ");
            if !has_proper_name(&p.prompt_inicial) {
                faithful.push_str("La idea no nombra a nadie: no pongas nombres propios; si no dice quién actúa, usa «alguien» o la misma forma de la idea. ");
            }
        }
        let each = (band.target as f32 / sentences as f32).round() as u32;
        return format!(
            "Eres guionista de videos muy breves en {}. {} Narra UNA sola idea o una sola acción. MEDIDA: como máximo {sentences} frases y {} palabras en total; por ejemplo, {sentences} frases de unas {each} palabras, donde la primera dice quién hace qué y la última en qué queda. Di cada cosa una sola vez y termina cuando ya se entendió. {faithful}No hace falta planteamiento, nudo y desenlace ni un protagonista con nombre: empieza directamente en lo que se ve y termina en su resultado. Usa verbos visibles que se puedan mostrar en fases (antes, durante y después). Conserva los hechos y nombres de la idea sin inventar datos. Escribe entre {} y {} palabras (objetivo {}). Entrega solo el texto narrado. {}",
            language_name(&p.ajustes.idioma),
            // Sin propósito claro, pedir «decisiones y consecuencias» alarga el texto.
            if matches!(purpose, Editorial::Story | Editorial::Auto) {
                ""
            } else {
                purpose.guide()
            },
            band.max,
            band.min,
            band.max,
            band.target,
            if narrator_mode(p) {
                NARRATOR_VOICE
            } else {
                "Si hay diálogo directo, marca cada turno [voz femenina: NOMBRE] o [voz masculina: NOMBRE]."
            }
        );
    }
    if purpose != Editorial::Story {
        return format!(
            "Eres guionista de videos cortos en {}. {} Engancha en los primeros 3–6 segundos. Cada párrafo agrega información, una decisión o un paso relevante. Conserva los hechos y nombres de la idea. Evita inventar personas, citas o cifras para ilustrar información real. Escribe entre {} y {} palabras (objetivo {}) en párrafos separados por una línea en blanco. Entrega solo voz en off. {}",
            language_name(&p.ajustes.idioma),
            purpose.guide(),
            band.min,
            band.max,
            band.target,
            if narrator_mode(p) {
                NARRATOR_VOICE
            } else {
                "Si es ficción con diálogo directo, marca cada turno [voz femenina: NOMBRE] o [voz masculina: NOMBRE]."
            }
        );
    }
    system_prompt(policy.writer_prompt)
        .replace("{{idioma}}", language_name(&p.ajustes.idioma))
        .replace("{{palabras_min}}", &band.min.to_string())
        .replace("{{palabras_max}}", &band.max.to_string())
        .replace("{{palabras_objetivo}}", &band.target.to_string())
        .replace("{{parrafos_aprox}}", &paragraphs.to_string())
        + "\nRETENCIÓN: En 3–6 segundos abre una pregunta con un hecho concreto. Cada párrafo añade una pista, decisión o consecuencia. Cierra la pregunta con una imagen o acción.\n"
        + if narrator_mode(p) {
            NARRATOR_VOICE
        } else {
            "DIÁLOGO: Solo para conversaciones, separa las intervenciones en párrafos. Empieza cada uno con [voz femenina: NOMBRE] o [voz masculina: NOMBRE]. Conserva nombre y voz por personaje. La narración general va sin marca."
        }
}

fn story_depth_guide(p: &Project) -> &'static str {
    if editorial(&p.prompt_inicial) != Editorial::Story {
        return match p.ajustes.profundidad_historia {
            Some(StoryDepth::Low) => {
                "Breve. Presenta la idea central, el paso o hecho decisivo y su resultado."
            }
            Some(StoryDepth::Medium) => {
                "Equilibrada. Añade contexto y explica los pasos o hechos que cambian el resultado."
            }
            Some(StoryDepth::High) => {
                "A fondo. Explica cómo se conectan los pasos o los hechos, incorpora un ejemplo o comparación pertinente y desarrolla el resultado."
            }
            None => "",
        };
    }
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

/// Variable de entorno que activa la corrección del casting (C11 de la auditoría de prompts): el
/// escritor conserva un protagonista que no es una persona en vez de darle nombre y género humanos.
pub const KEEP_SUBJECT_FLAG: &str = "FERIMENTY_SCRIPT_KEEP_SUBJECT";

fn keep_subject_enabled() -> bool {
    std::env::var(KEEP_SUBJECT_FLAG).is_ok_and(|v| v == "1")
}

/// Palabras que indican que la idea habla de una persona (con ellas se sigue ofreciendo un nombre).
fn idea_mentions_a_person(idea: &str) -> bool {
    const CUES: [&str; 28] = [
        "persona",
        "hombre",
        "mujer",
        "niño",
        "niña",
        "nino",
        "nina",
        "chico",
        "chica",
        "joven",
        "anciano",
        "anciana",
        "abuelo",
        "abuela",
        "madre",
        "padre",
        "mamá",
        "papá",
        "doctor",
        "doctora",
        "maestro",
        "maestra",
        "estudiante",
        "vendedor",
        "vendedora",
        "se llama",
        "llamada",
        "llamado",
    ];
    let idea = idea.to_lowercase();
    idea.split(|c: char| !c.is_alphabetic() && c != ' ')
        .collect::<String>()
        .split_whitespace()
        .any(|word| CUES.iter().any(|cue| !cue.contains(' ') && *cue == word))
        || CUES
            .iter()
            .any(|cue| cue.contains(' ') && idea.contains(cue))
}

fn casting_hint(p: &Project) -> String {
    casting_hint_with(p, keep_subject_enabled())
}

fn casting_hint_with(p: &Project, keep_subject: bool) -> String {
    const ES: [(&str, &str); 16] = [
        ("Amalia", "Darío"),
        ("Inés", "Nicolás"),
        ("Nuria", "Julián"),
        ("Clara", "Gael"),
        ("Vera", "Emilio"),
        ("Malena", "Rafael"),
        ("Elena", "Bruno"),
        ("Lía", "León"),
        ("Renata", "Felipe"),
        ("Ariadna", "Simón"),
        ("Rocío", "Iván"),
        ("Nadia", "Ramiro"),
        ("Julia", "Adrián"),
        ("Marina", "Samuel"),
        ("Alba", "Andrés"),
        ("Isabel", "Tadeo"),
    ];
    let hex = ferimenty_domain::logic::hash::sha256_hex(p.id.as_str().as_bytes());
    let index = u8::from_str_radix(&hex[..2], 16).unwrap_or(0) as usize % ES.len();
    let (f, m) = ES[index];
    if p.ajustes.idioma.split('-').next() == Some("es") {
        if keep_subject && !idea_mentions_a_person(&p.prompt_inicial) {
            // Sin ninguna persona en la idea, ofrecer «Amalia» o «Darío» hace que un modelo pequeño
            // convierta al animal o al objeto en una persona (jirafa → Amalia en la medición M1).
            return "REPARTO: Conserva los nombres aportados por el usuario. El protagonista de la IDEA no es una persona: conserva ese sujeto (animal, objeto, máquina o criatura) y llámalo por su nombre común, por ejemplo «la jirafa» o «el pulpo». No lo cambies por una persona, no le pongas nombre de persona y no añadas personajes humanos con nombre.\n".to_owned();
        }
        if keep_subject {
            return format!(
                "REPARTO: Conserva los nombres aportados por el usuario. Si el protagonista de la IDEA es una persona sin nombre, elige {f} si es mujer o {m} si es hombre. Si es un animal, un objeto o una criatura, conserva ese sujeto como protagonista: no lo cambies por una persona ni le pongas nombre de persona. Mantén la identidad y el género establecidos. No uses nombres de ejemplo de otras indicaciones.\n"
            );
        }
        format!(
            "REPARTO: Conserva los nombres aportados por el usuario. Para el personaje principal sin nombre, elige {f} si es mujer o {m} si es hombre, si encaja con el contexto. Mantén la identidad y el género establecidos. No uses nombres de ejemplo de otras indicaciones.\n"
        )
    } else {
        let keep = if keep_subject {
            " If the protagonist of the IDEA is an animal, an object or a creature, keep it as the protagonist; do not replace it with a person or give it a person's name."
        } else {
            ""
        };
        format!(
            "REPARTO: conserva los nombres aportados y usa nombres apropiados a la región y época para personajes sin nombre.{keep} La variante de reparto para este proyecto es {index}.\n"
        )
    }
}

pub(crate) fn writer_user(p: &Project) -> String {
    let band = project_words_band(p);
    let mut s = format!(
        "IDEA: {}\nduracion_objetivo: {} s\npalabras: {}-{} (objetivo {})\n",
        p.prompt_inicial.trim(),
        p.duracion_objetivo_seg.round() as u32,
        band.min,
        band.max,
        band.target
    );
    if band.brief {
        s.push_str(&format!(
            "frases: como máximo {}\n",
            brief_sentences(p, band.target)
        ));
    }
    if p.ajustes.profundidad_historia.is_some() && !band.brief {
        s.push_str(&format!(
            "profundidad_historia: {}\nDistribuye las palabras entre apertura, desarrollo y cierre.\n",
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
    if !band.brief
        && matches!(
            editorial(&p.prompt_inicial),
            Editorial::Story | Editorial::Auto
        )
    {
        if editorial(&p.prompt_inicial) == Editorial::Story {
            s.push_str(&casting_hint(p));
        } else {
            s.push_str("Usa reparto únicamente si corresponde a la intención narrativa. ");
            s.push_str(&casting_hint(p));
        }
        if let Some(name) = suggested_protagonist(&p.prompt_inicial) {
            s.push_str(&format!("protagonista_sugerido: {name}\n"));
        }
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
    let only_too_long =
        feedback.is_none() && findings.errors.len() == 1 && findings.has_code("script_length_long");
    prompt.push_str(if only_too_long {
        "\nCopia el guion anterior sin las frases que sobran; no reescribas ni añadas nada. Entrega solo el texto narrado."
    } else {
        "\nEntrega el guion nuevo completo, solo el texto narrado."
    });
    prompt
}

pub(crate) fn critic_system(policy: &EffortPolicy, purpose: Editorial) -> String {
    let mut s = if purpose == Editorial::Story {
        system_prompt("critico_rubrica")
    } else {
        format!(
            "Evalúa la narración según la idea original. {} Puntúa cada criterio con 0 si falla, 1 si cumple parcialmente y 2 si cumple con precisión. Gancho: interés concreto desde la primera frase. Protagonista: tema o sujeto central bien definido. Conflicto_apuestas: pregunta principal y por qué importa. Arco: progresión lógica de hechos, causas, pasos o decisiones. Cierre: cumple la promesa del inicio. Desarrollo: fidelidad, ejemplos pertinentes y ninguna afirmación inventada o presentada con certeza injustificada. Ritmo_claridad: se entiende al oído, cada párrafo hace avanzar el tema. Para ficción aplica estos criterios a personajes y decisiones. Señala de dos a cuatro ajustes con fragmentos del guion. Devuelve solo JSON {{\"criterios\":{{\"gancho\":0,\"protagonista\":0,\"conflicto_apuestas\":0,\"arco\":0,\"cierre\":0,\"desarrollo\":0,\"ritmo_claridad\":0}},\"comentarios\":\"...\"}}.",
            purpose.guide()
        )
    };
    if policy.critic_thinking != ThinkingPlan::Off && purpose == Editorial::Story {
        s.push('\n');
        s.push_str(&system_prompt("critico_rubrica_alto"));
    }
    s
}

/// Crítica de un video breve: los mismos siete criterios, medidos sobre una sola idea.
pub(crate) fn brief_critic_system() -> String {
    "Evalúas el texto de un video muy breve (una sola idea o acción, pocas oraciones). No pidas planteamiento, nudo y desenlace, ni más palabras, ni un nombre propio. Una sola frase puede cumplir los siete criterios: el cambio, las fases y el resultado se miden dentro de la acción, sin exigir frases aparte. Si las palabras medidas superan la banda, ritmo_claridad es 0 y los comentarios dicen qué frases quitar. Puntúa cada criterio con 0 si falla, 1 si cumple parcialmente y 2 si cumple. gancho: se entiende e interesa desde la primera frase. protagonista: está claro quién o qué hace la acción. conflicto_apuestas: se nota qué cambia. arco: las fases de la acción siguen un orden visible. cierre: termina en un resultado concreto. desarrollo: respeta la idea sin inventar datos. ritmo_claridad: se entiende al oído y cabe en la duración. Devuelve solo JSON {\"criterios\":{\"gancho\":0,\"protagonista\":0,\"conflicto_apuestas\":0,\"arco\":0,\"cierre\":0,\"desarrollo\":0,\"ritmo_claridad\":0},\"comentarios\":\"...\"}.".to_string()
}

pub(crate) fn critic_user(p: &Project, text: &str, findings: &ScriptFindings) -> String {
    let m = &findings.measured;
    let band = m.band.unwrap_or_else(|| project_words_band(p));
    let protagonist = m.protagonist.as_ref().map_or_else(
        || "ninguno".to_string(),
        |c| format!("{} (apariciones={})", c.name, c.count),
    );
    let purpose = editorial(&p.prompt_inicial);
    let guide = if purpose == Editorial::Story || (band.brief && purpose == Editorial::Auto) {
        String::new()
    } else {
        format!(
            "PROPÓSITO EDITORIAL: {} Para un documental o explicación, evalúa el tema central en protagonista, la pregunta relevante en conflicto_apuestas y la progresión de hechos o pasos en arco. Un tema concreto cumple protagonista sin un personaje humano.\n",
            purpose.guide()
        )
    };
    format!(
        "IDEA ORIGINAL: {}\nduracion_objetivo: {} s\n{guide}{}DATOS MEDIDOS: palabras={} (banda {}-{}), protagonista_detectado={protagonist}, primera_frase_palabras={}\nGUION A EVALUAR:\n{text}",
        p.prompt_inicial.trim(),
        p.duracion_objetivo_seg.round() as u32,
        p.ajustes
            .profundidad_historia
            .filter(|_| !band.brief)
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
        "CANDIDATOS DE PROTAGONISTA (calculados): {}\nCATÁLOGO: {}\nprofundidad: {}\nGUION APROBADO:\n{text}\nIDEA ORIGINAL (referencia visual): {}\n",
        json!(cands),
        json!({
            "preset": style.preset, "palette": palette,
            "symbols": catalog.cast.keys().collect::<Vec<_>>(),
            "accessories": catalog.props.keys().collect::<Vec<_>>(),
        }),
        depth_name(depth),
        json!(p.prompt_inicial)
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
    fn the_casting_hint_keeps_a_non_human_protagonist_only_with_the_flag() {
        let p = project(60.0);
        let off = casting_hint_with(&p, false);
        let on = casting_hint_with(&p, true);
        assert!(off.contains("Para el personaje principal sin nombre, elige"));
        assert!(!off.contains("animal"), "apagada: el texto de siempre");
        assert!(on.contains(
            "Si es un animal, un objeto o una criatura, conserva ese sujeto como protagonista"
        ));
        assert!(on.contains("no lo cambies por una persona ni le pongas nombre de persona"));
        // Los nombres aportados y la regla de no reutilizar ejemplos se conservan.
        assert!(on.starts_with("REPARTO: Conserva los nombres aportados por el usuario."));
        assert!(on.contains("No uses nombres de ejemplo de otras indicaciones."));
        let mut english = project(60.0);
        english.ajustes.idioma = "en".into();
        assert!(!casting_hint_with(&english, false).contains("animal"));
        assert!(casting_hint_with(&english, true).contains("keep it as the protagonist"));
    }

    #[test]
    fn without_a_person_in_the_idea_the_hint_offers_no_person_names() {
        let mut p = project(60.0);
        p.prompt_inicial = "Una jirafa alta estira el cuello hasta la copa de un árbol".into();
        let on = casting_hint_with(&p, true);
        assert!(on.contains("no es una persona") && on.contains("«la jirafa»"));
        for (f, m) in ["Amalia", "Darío", "Lía", "León", "Isabel", "Tadeo"].map(|n| (n, n)) {
            assert!(!on.contains(f) && !on.contains(m), "{f}");
        }
        // Con la bandera apagada el texto de siempre no cambia, y con una persona se siguen ofreciendo nombres.
        assert!(casting_hint_with(&p, false).contains("Para el personaje principal sin nombre"));
        p.prompt_inicial = "Una mujer encuentra un pulpo".into();
        assert!(casting_hint_with(&p, true).contains("elige"));
        assert!(idea_mentions_a_person("El abuelo, con su perro"));
        assert!(!idea_mentions_a_person("El piano de cola toca solo"));
    }

    #[test]
    fn invented_names_vary_by_project_while_named_characters_are_preserved() {
        let mut p = project(60.0);
        let mut choices = std::collections::BTreeSet::new();
        for id in 1..=24 {
            p.id = ferimenty_domain::ProjectId::new(format!("project-{id}"));
            let user = writer_user(&p);
            assert!(user.contains("protagonista_sugerido: Lía"));
            choices.insert(casting_hint(&p));
        }
        assert!(choices.len() >= 8);
    }

    #[test]
    fn the_writer_is_told_to_use_one_narrator_unless_the_project_asks_for_character_voices() {
        use ferimenty_domain::VoiceMode;
        let policy = EffortPolicy::for_effort(ScriptEffort::Low);
        for (idea, story) in [
            ("Una niña llamada Lía encuentra una llave", true),
            ("Una explicación breve de un taladro eléctrico", false),
        ] {
            let mut narrator = project(60.0);
            narrator.prompt_inicial = idea.into();
            assert_eq!(
                narrator.ajustes.modo_voz,
                Some(VoiceMode::Narrator),
                "los proyectos nuevos arrancan con un narrador"
            );
            let text = writer_system(&policy, &narrator);
            assert!(
                text.contains("una sola voz en off") && text.contains("cuenta lo que dicen"),
                "{idea}"
            );
            assert!(
                !text.contains("[voz femenina: NOMBRE]"),
                "con un narrador no se piden marcas: {idea} ({story})"
            );
            let mut characters = narrator.clone();
            characters.ajustes.modo_voz = Some(VoiceMode::Characters);
            assert!(
                writer_system(&policy, &characters).contains("[voz femenina: NOMBRE]"),
                "{idea}"
            );
            // Un proyecto anterior (sin el ajuste) conserva el prompt de siempre.
            let mut legacy = narrator.clone();
            legacy.ajustes.modo_voz = None;
            assert!(
                writer_system(&policy, &legacy).contains("[voz femenina: NOMBRE]"),
                "{idea}"
            );
        }
    }

    #[test]
    fn writer_prompts_carry_the_computed_range_in_every_effort() {
        for effort in ScriptEffort::ALL {
            let policy = EffortPolicy::for_effort(effort);
            let system = writer_system(&policy, &project(60.0));
            let band = project_words_band(&project(60.0));
            assert_eq!(band.target, (69.0 * WORDS_PER_SECOND).round() as u32);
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
    fn a_brief_video_asks_for_one_idea_without_story_structure() {
        let mut p = project(5.0);
        p.ajustes.profundidad_historia = Some(StoryDepth::High);
        for effort in ScriptEffort::ALL {
            let system = writer_system(&EffortPolicy::for_effort(effort), &p);
            assert!(system.contains("UNA sola idea") && system.contains("objetivo 16"));
            assert!(!system.contains("{{") && !system.contains("ARCO"));
        }
        let system = writer_system(&EffortPolicy::for_effort(ScriptEffort::Low), &p);
        assert!(
            system.contains("como máximo 2 frases y 20 palabras"),
            "{system}"
        );
        assert!(!system.contains("consecuencias"), "{system}");
        let user = writer_user(&p);
        assert!(user.contains("frases: como máximo 2"), "{user}");
        assert!(user.contains("palabras: 12-20 (objetivo 16)"), "{user}");
        assert!(!user.contains("profundidad_historia") && !user.contains("REPARTO"));
    }

    #[test]
    fn purpose_changes_the_writer_and_critic_without_requiring_a_cast() {
        let policy = EffortPolicy::for_effort(ScriptEffort::High);
        for (idea, expected, marker) in [
            (
                "Documental sobre un pueblo construido alrededor de un faro",
                Editorial::Documentary,
                "contraste verificable",
            ),
            (
                "¿Cómo funciona una brújula?",
                Editorial::Explainer,
                "causa, mecanismo y resultado",
            ),
            (
                "Una historia sobre un reloj que guarda recuerdos",
                Editorial::Story,
                "PROTAGONISTA CLARO Y NOMBRADO",
            ),
            (
                "La estación abandonada del desierto",
                Editorial::Auto,
                "Deduce el propósito",
            ),
        ] {
            let mut p = project(60.0);
            p.prompt_inicial = idea.into();
            assert_eq!(editorial(idea), expected);
            assert!(writer_system(&policy, &p).contains(marker));
            if matches!(expected, Editorial::Documentary | Editorial::Explainer) {
                assert!(!writer_user(&p).contains("REPARTO:"));
                assert!(critic_system(&policy, expected).contains("tema o sujeto central"));
            }
        }
    }

    #[test]
    fn documentary_numbers_must_come_from_the_idea() {
        assert_eq!(
            unprovided_documentary_numbers(
                "La longitud fue de 3,5 km.",
                "Se extendió 3.5 km en 2019 para 100.000 personas."
            ),
            ["100.000", "2019"]
        );
    }

    #[test]
    fn user_message_has_range_and_suggested_name() {
        let user = writer_user(&project(60.0));
        assert!(user.contains("palabras: 158-214 (objetivo 186)"), "{user}");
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
        let low = critic_system(
            &EffortPolicy::for_effort(ScriptEffort::Low),
            Editorial::Story,
        );
        let high = critic_system(
            &EffortPolicy::for_effort(ScriptEffort::High),
            Editorial::Story,
        );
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
