//! Contexto de secuencia del brief (FI.2.1 del plan de fidelidad): lo que el director no sabía.
//!
//! Hasta aquí el director recibía un solo beat: no veía el plano anterior ni el siguiente, ni de qué
//! trata el video, ni lo que ya se mostró; el prompt le pedía «cambia respecto de lo anterior» sin
//! darle lo anterior. Este módulo arma ese contexto a partir del proyecto, de forma pura y
//! determinista, y lo dibuja como texto corto (≈ 150 a 250 tokens).
//!
//! Va detrás de `FERIMENTY_SCENE_SEQUENCE_CONTEXT=1` (apagada por defecto): con ella apagada el brief,
//! su `hash` y el mensaje del director son los de siempre. Solo describe hechos; no añade
//! instrucciones (una variable por vuelta: el prompt no cambia en la misma vuelta que el contexto).

use ferimenty_domain::{
    AlreadyShown, Beat, BriefPosition, BriefPrevious, BriefSequence, Project, SceneState, ShotKind,
};

/// Variable de entorno que activa el contexto de secuencia.
pub const SEQUENCE_FLAG: &str = "FERIMENTY_SCENE_SEQUENCE_CONTEXT";

const PREMISE_CHARS: usize = 200;
const PREVIOUS_NARRATION_CHARS: usize = 110;
const NEXT_CHARS: usize = 80;
const PREVIOUS_SHOTS: usize = 2;
const WINDOW_SHOTS: usize = 3;
const MAX_LISTED: usize = 4;
const MAX_OBJECTS: usize = 6;
/// Tope de caracteres de un sujeto o lugar y de un elemento mostrado: lo que escribió el LLM no manda.
const NAME_CHARS: usize = 30;
const ITEM_CHARS: usize = 20;

pub fn enabled() -> bool {
    std::env::var(SEQUENCE_FLAG).is_ok_and(|v| v == "1")
}

fn short(text: &str, max: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= max {
        text
    } else {
        let cut: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", cut.trim_end())
    }
}

/// Un plano de la línea de tiempo: cada beat aporta uno, o dos si tiene un segundo plano activo.
struct Shot<'a> {
    beat: &'a Beat,
    after: bool,
    narration: String,
    scene: Option<&'a SceneState>,
}

fn timeline(project: &Project) -> Vec<Shot<'_>> {
    let mut shots = Vec::new();
    for beat in &project.beats {
        match beat.active_split() {
            Some((split, _)) => {
                let words: Vec<&str> = beat.texto_narracion.split_whitespace().collect();
                let cut = split.after_word.min(words.len());
                shots.push(Shot {
                    beat,
                    after: false,
                    narration: words[..cut].join(" "),
                    scene: beat.escena.as_ref(),
                });
                shots.push(Shot {
                    beat,
                    after: true,
                    narration: words[cut..].join(" "),
                    scene: split.scene_after.as_ref(),
                });
            }
            None => shots.push(Shot {
                beat,
                after: false,
                narration: beat.texto_narracion.clone(),
                scene: beat.escena.as_ref(),
            }),
        }
    }
    shots
}

/// Lo que se vio de verdad: el marcador honesto, o los personajes y objetos que quedaron en la spec.
fn shown_of(scene: &SceneState) -> Vec<String> {
    let spec = &scene.spec;
    if let Some(marker) = spec
        .resolution
        .as_ref()
        .and_then(|r| r.placeholder.as_ref())
    {
        return vec![short(
            &format!("marcador «{}»", marker.subject),
            ITEM_CHARS + 10,
        )];
    }
    spec.cast
        .iter()
        .map(|c| c.id.clone())
        .chain(spec.props.iter().map(|p| {
            match crate::objects::sheet(&p.id).and_then(|sheet| sheet.es.first()) {
                Some(label) => label.clone(),
                None => p.id.strip_prefix("ic-").unwrap_or(&p.id).replace('-', " "),
            }
        }))
        .map(|item| short(&item, ITEM_CHARS))
        .take(5)
        .collect()
}

fn template_of(scene: &SceneState) -> Option<String> {
    serde_json::to_value(scene.spec.template)
        .ok()?
        .as_str()
        .map(str::to_string)
}

fn subject_place(scene: &SceneState) -> (Option<String>, Option<String>) {
    let action = scene
        .direction
        .as_ref()
        .and_then(|d| d.visual_action.as_ref());
    (
        action
            .map(|a| short(&a.subject, NAME_CHARS))
            .filter(|s| !s.is_empty()),
        action
            .and_then(|a| a.place.clone())
            .or_else(|| scene.spec.bg.scene.clone())
            .map(|place| short(&place, NAME_CHARS))
            .filter(|s| !s.is_empty()),
    )
}

fn push_unique(list: &mut Vec<String>, value: String, max: usize) {
    if list.len() < max && !list.iter().any(|v| v.eq_ignore_ascii_case(&value)) {
        list.push(value);
    }
}

/// El contexto del plano `shot` del beat `beat_id`. `None` si el beat no está en el proyecto.
/// Solo mira los planos ANTERIORES: la escena vigente del propio plano (al regenerarlo) no cuenta.
pub fn context(project: &Project, beat_id: &str, shot: ShotKind) -> Option<BriefSequence> {
    let shots = timeline(project);
    let after = shot == ShotKind::After;
    let current = shots
        .iter()
        .position(|s| s.beat.id.as_str() == beat_id && s.after == after)?;
    let index = project
        .beats
        .iter()
        .position(|b| b.id.as_str() == beat_id)?;
    let before = &shots[..current];

    let previous = before
        .iter()
        .rev()
        .take(PREVIOUS_SHOTS)
        .map(|s| {
            let (subject, place) = s.scene.map(subject_place).unwrap_or_default();
            BriefPrevious {
                beat_id: s.beat.id.to_string(),
                narration: short(&s.narration, PREVIOUS_NARRATION_CHARS),
                shot: s.scene.and_then(template_of),
                subject,
                place,
                shown: s.scene.map(shown_of).unwrap_or_default(),
            }
        })
        .collect();

    let mut used = AlreadyShown::default();
    for s in before.iter().rev().take(WINDOW_SHOTS) {
        let Some(scene) = s.scene else { continue };
        let (subject, place) = subject_place(scene);
        if let Some(subject) = subject {
            push_unique(&mut used.subjects, subject, MAX_LISTED);
        }
        if let Some(place) = place {
            push_unique(&mut used.places, place, MAX_LISTED);
        }
        for object in shown_of(scene) {
            push_unique(&mut used.objects, object, MAX_OBJECTS);
        }
    }
    let already_shown =
        (!used.subjects.is_empty() || !used.places.is_empty() || !used.objects.is_empty())
            .then_some(used);

    let next = shots.get(current + 1).map(|s| {
        let concept = s.beat.concepto.trim();
        short(
            if concept.is_empty() {
                &s.narration
            } else {
                concept
            },
            NEXT_CHARS,
        )
    });
    let premise = project.prompt_inicial.trim();
    Some(BriefSequence {
        position: Some(BriefPosition {
            index: u32::try_from(index + 1).unwrap_or(u32::MAX),
            total: u32::try_from(project.beats.len()).unwrap_or(u32::MAX),
            phase: Some(project.beats[index].fase),
        }),
        premise: (!premise.is_empty()).then(|| short(premise, PREMISE_CHARS)),
        previous,
        next,
        already_shown,
    })
}

/// El texto que lee el director. Vacío si no hay nada que decir.
pub fn render(sequence: &BriefSequence) -> String {
    let mut s = String::new();
    if let Some(p) = &sequence.position {
        s.push_str(&format!("secuencia: plano {} de {}", p.index, p.total));
        if let Some(phase) = p.phase {
            let phase = serde_json::to_value(phase).ok();
            if let Some(name) = phase.as_ref().and_then(|v| v.as_str()) {
                s.push_str(&format!(" · fase {name}"));
            }
        }
        s.push('\n');
    }
    if let Some(premise) = &sequence.premise {
        s.push_str(&format!("idea del video: «{premise}»\n"));
    }
    for (n, p) in sequence.previous.iter().enumerate() {
        let label = if n == 0 { "plano anterior" } else { "antes" };
        s.push_str(&format!("{label} {}: «{}»", p.beat_id, p.narration));
        let mut seen = Vec::new();
        if let Some(subject) = &p.subject {
            seen.push(format!("sujeto {subject}"));
        }
        if let Some(place) = &p.place {
            seen.push(format!("lugar {place}"));
        }
        if !p.shown.is_empty() {
            seen.push(format!("elementos {}", p.shown.join(", ")));
        }
        if let Some(shot) = &p.shot {
            seen.push(format!("plantilla {shot}"));
        }
        if !seen.is_empty() {
            s.push_str(&format!(" · se vio: {}", seen.join("; ")));
        }
        s.push('\n');
    }
    if let Some(next) = &sequence.next {
        s.push_str(&format!("plano siguiente: «{next}»\n"));
    }
    if let Some(used) = &sequence.already_shown {
        let mut parts = Vec::new();
        for (name, list) in [
            ("sujetos", &used.subjects),
            ("lugares", &used.places),
            ("objetos", &used.objects),
        ] {
            if !list.is_empty() {
                parts.push(format!("{name} {}", list.join(", ")));
            }
        }
        s.push_str(&format!(
            "ya mostrado en los últimos planos: {}\n",
            parts.join("; ")
        ));
    }
    s
}
