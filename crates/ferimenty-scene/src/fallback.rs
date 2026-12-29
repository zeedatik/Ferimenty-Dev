//! `fallback_spec`: plantilla semilla con textos truncados (degradación elegante, docs/02 §6.5).

use crate::layout;
use ferimenty_domain::{
    Aspect, Background, Beat, BeatType, Camera, CameraAnchor, CameraMove, CastMember, Emotion,
    Phase, PropRef, SceneSpec, StyleConfig, Template, Title, TransitionIn, TransitionKind,
};
use ferimenty_playbook::{AssetCatalog, StyleTokens};
use std::collections::BTreeMap;

pub(crate) fn phase_key(p: Phase) -> &'static str {
    match p {
        Phase::Gancho => "gancho",
        Phase::Concepto => "concepto",
        Phase::Mecanismo => "mecanismo",
        Phase::Ejemplo => "ejemplo",
        Phase::Peligro => "peligro",
        Phase::Cierre => "cierre",
    }
}

fn template_for(t: BeatType) -> Template {
    match t {
        BeatType::Title | BeatType::List => Template::TitleInfographic,
        BeatType::Solo => Template::SoloReaction,
        BeatType::Duo => Template::DuoDialogue,
        BeatType::Prop => Template::PropFocus,
        BeatType::Compare => Template::ScaleCompare,
        BeatType::Thought => Template::ThoughtMemory,
        BeatType::Alert => Template::AlertScene,
        BeatType::Stat | BeatType::Quote => Template::QuoteCard,
        BeatType::Cta => Template::CtaEnd,
    }
}

fn pick(map: &BTreeMap<String, [f32; 3]>, prefs: &[&str], taken: &[String]) -> Option<String> {
    prefs
        .iter()
        .filter(|p| map.contains_key(**p))
        .map(|p| (*p).to_string())
        .chain(map.keys().cloned())
        .find(|s| !taken.contains(s))
}

/// Título corto en mayúsculas que cabe con el tamaño mínimo legible.
pub(crate) fn fit_title(
    text: &str,
    st: &StyleTokens,
    tb: &ferimenty_playbook::TitleBox,
    aspect: Aspect,
) -> String {
    let (w, h) = aspect.size();
    let vert = layout::is_vertical(aspect);
    let clean: String = text
        .chars()
        .filter(|c| !matches!(c, '*' | '#' | '"' | '[' | ']'))
        .collect();
    let words: Vec<String> = clean
        .split_whitespace()
        .map(|x| x.chars().take(20).collect())
        .collect();
    let mut t = ferimenty_domain::logic::title::close_title(&words.join(" "), 7, |joined| {
        let tl = layout::layout_title(joined, w as f32, h as f32, vert, st, tb);
        !tl.overflow && !tl.unreadable && joined.chars().count() <= 64
    })
    .to_uppercase();
    if t.chars().count() > 64 {
        t = t.chars().take(64).collect();
    }
    t
}

/// Spec válida y sin LLM para un beat: plantilla según su tipo, texto truncado, reparto por defecto.
pub fn fallback_spec(beat: &Beat, style: &StyleConfig) -> SceneSpec {
    let cat = AssetCatalog::embedded();
    let st = StyleTokens::load(&style.preset, style.acento.as_deref())
        .or_else(|_| StyleTokens::load("simple-eficaz", None))
        .expect("simple-eficaz embebido");
    let people = ferimenty_playbook::protagonist::has_person(&beat.texto_narracion);
    let wanted: Vec<&String> = beat
        .personajes_presentes
        .iter()
        .filter(|p| people && cat.cast.contains_key(*p))
        .collect();
    // Sin nadie que actúe en la frase no se pone una figura genérica: se muestra lo que pasa.
    let narration = beat.texto_narracion.to_lowercase();
    let acted = !wanted.is_empty()
        || ferimenty_playbook::protagonist::someone_in(&beat.texto_narracion)
        || beat.personajes_presentes.iter().any(|n| {
            // Con el sujeto callado, quien el proyecto puso en la toma es quien actúa.
            !cat.cast.contains_key(n)
                && (narration.contains(&n.to_lowercase())
                    || ferimenty_playbook::protagonist::lead(&beat.texto_narracion)
                        == ferimenty_playbook::protagonist::Lead::Silent)
        });
    let people = people && acted;
    let mut template = template_for(beat.tipo);
    // Sin señal de persona no se rellena: también el título y el cierre van sin reparto.
    if !people && cat.template(template).cast_min > 0 {
        template = Template::PropFocus;
    }
    let tpl = cat.template(template);
    let lay = if layout::is_vertical(style.aspecto) {
        &tpl.v
    } else {
        &tpl.h
    };
    let bg = st
        .phase_bg
        .get(phase_key(beat.fase))
        .or_else(|| st.bgs.keys().next())
        .cloned()
        .unwrap_or_default();
    let base = if beat.concepto.trim().is_empty() {
        &beat.texto_narracion
    } else {
        &beat.concepto
    };
    let title = fit_title(base, &st, &lay.title, style.aspecto);
    let expression = match (beat.tipo, beat.emocion) {
        (BeatType::Alert, _) => "surprised",
        (_, Emotion::Tension) => "worried",
        (_, Emotion::Humor) => "happy",
        (_, Emotion::Revelation) => "surprised",
        (_, Emotion::Calm) => "calm",
        _ => "neutral",
    };
    let n_cast = match tpl.cast_max {
        0 => 0,
        _ if !people => 0,
        m => wanted.len().clamp(1, m.min(2)),
    };
    let default_ids = ["cuerpo", "defensa"];
    let mut taken: Vec<String> = Vec::new();
    let prefs: [&[&str]; 2] = [
        &["center", "left", "grid-1", "below-left"],
        &["right", "grid-2", "below-right"],
    ];
    let mut cast = Vec::new();
    for i in 0..n_cast {
        let Some(slot) = pick(&lay.cast, prefs[i.min(1)], &taken) else {
            break;
        };
        taken.push(slot.clone());
        cast.push(CastMember {
            id: wanted
                .get(i)
                .map_or(default_ids[i.min(1)], |s| s.as_str())
                .to_string(),
            pose: "front".into(),
            expression: if i == 0 { expression } else { "neutral" }.into(),
            slot,
            scale: if i == 1 && matches!(template, Template::DuoDialogue | Template::ScaleCompare) {
                0.6
            } else {
                1.0
            },
            outfit: None,
            body: None,
            look: None,
        });
    }
    let (prop_id, prop_prefs): (Option<&str>, &[&str]) = match beat.tipo {
        BeatType::Alert => (Some("campana"), &["above-right"]),
        BeatType::Prop => (Some("lupa"), &["center"]),
        BeatType::Thought => (Some("bombilla"), &["bubble"]),
        BeatType::Cta => (Some("play"), &["right"]),
        BeatType::Stat | BeatType::Quote => (Some("bombilla"), &["center"]),
        BeatType::Title | BeatType::List => (Some("alerta"), &["grid-2", "grid-3"]),
        _ => (None, &[]),
    };
    let props: Vec<PropRef> = prop_id
        .and_then(|id| {
            let mut t: Vec<String> = Vec::new();
            if template == Template::TitleInfographic {
                t = taken.clone();
            }
            pick(&lay.props, prop_prefs, &t).map(|slot| PropRef {
                id: id.into(),
                slot,
                tint: None,
                count: None,
                size: None,
                faces: None,
            })
        })
        .into_iter()
        .collect();
    let marks = match beat.emocion {
        Emotion::Tension if !cast.is_empty() => vec!["sweat".to_string()],
        Emotion::Revelation if !cast.is_empty() => vec!["spark".to_string()],
        _ => Vec::new(),
    };
    let digits: u64 = beat
        .id
        .as_str()
        .bytes()
        .filter(u8::is_ascii_digit)
        .fold(0, |a, d| a * 10 + u64::from(d - b'0'));
    let hero = if !cast.is_empty() {
        "cast.0"
    } else if !props.is_empty() && template != Template::QuoteCard {
        "props.0"
    } else {
        "title"
    };
    SceneSpec {
        viewpoint: None,
        elevation: None,
        atmosphere: vec![],
        schema_version: 1,
        scene_id: beat.id.scene_id(),
        beat_id: beat.id.as_str().to_string(),
        est_duration: beat.duracion_estimada_seg.clamp(1.5, 8.0),
        duration: None,
        aspect: style.aspecto,
        template,
        style_ref: style.preset.clone(),
        phase: beat.fase,
        bg: Background {
            assistance: None,
            local_png: None,
            scene: None,
            token: bg,
            vignette: 1,
        },
        title: Title {
            text: title,
            accent_word: None,
        },
        chip: None,
        cast,
        props,
        marks,
        hero: hero.into(),
        framing: None,
        camera: Camera {
            movement: CameraMove::None,
            amount: 1,
            anchor: CameraAnchor::Center,
        },
        transition_in: TransitionIn {
            kind: TransitionKind::Cut,
        },
        fragment: None,
        seed: digits % 1000,
        html: None,
        composition: None,
        motion: None,
        panels: Vec::new(),
        figures: None,
        resolution: None,
        hide_labels: false,
        peers: false,
        settled: None,
        then_movement: None,
        present: Vec::new(),
        floor_color: None,
        sky_color: None,
        art: None,
    }
}

#[cfg(test)]
mod person_tests {
    use super::*;
    use ferimenty_domain::BeatId;

    fn beat(text: &str, tipo: BeatType) -> Beat {
        serde_json::from_value(serde_json::json!({
            "id": BeatId::new("b01"), "texto_narracion": text, "concepto": "la toma",
            "tipo": tipo, "emocion": "neutral", "fase": "gancho",
            "duracion_estimada_seg": 4.0, "personajes_presentes": []
        }))
        .unwrap()
    }

    #[test]
    fn a_title_or_closing_shot_about_a_thing_has_no_cast() {
        let style = StyleConfig::default();
        for tipo in [BeatType::Title, BeatType::Cta, BeatType::Solo] {
            let spec = fallback_spec(&beat("Una cometa sube sobre el puerto.", tipo), &style);
            assert!(spec.cast.is_empty(), "{tipo:?}");
        }
        let spec = fallback_spec(&beat("Teresa abre el paraguas.", BeatType::Solo), &style);
        assert_eq!(spec.cast.len(), 1);
    }
}
