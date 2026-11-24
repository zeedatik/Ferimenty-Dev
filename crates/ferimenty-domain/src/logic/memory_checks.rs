//! Verificación en código de la memoria enriquecida (contrato v8): límites de tamaño (recorte
//! determinista), consistencia con el texto fijo (nombres y lugares), exigencias por profundidad y
//! medida de completitud. Sin LLM.

use crate::logic::script_checks::{count_name, fold, name_in_text};
use crate::model::{MemoryDepth, StoryContinuity};

fn clamp(value: &mut String, max: usize) {
    let trimmed = value.trim();
    if trimmed.chars().count() <= max {
        *value = trimmed.to_string();
        return;
    }
    let cut: String = trimmed.chars().take(max).collect();
    // Corta en el último espacio para no partir una palabra.
    let cut = match cut.rfind(' ') {
        Some(i) if i > max / 2 => cut[..i].to_string(),
        _ => cut,
    };
    *value = cut.trim_end_matches([',', ';', ' ']).to_string();
}

fn clamp_list(list: &mut Vec<String>, count: usize, max: usize) {
    for item in list.iter_mut() {
        clamp(item, max);
    }
    list.retain(|s| !s.is_empty());
    list.truncate(count);
}

/// Aplica los límites del diseño (apartado 3.3): recorta textos y listas, deja una sola localización
/// `principal` y reasigna los ids `l1..l4`.
pub fn clamp_continuity(c: &mut StoryContinuity) {
    let p = &mut c.protagonist;
    clamp(&mut p.name, 32);
    clamp(&mut p.role, 60);
    clamp(&mut p.appearance, 160);
    clamp(&mut p.personality, 100);
    clamp(&mut p.goal, 100);
    clamp(&mut p.flaw, 80);
    clamp_list(&mut p.distinguishing_features, 4, 40);

    c.characters.retain(|x| !x.name.trim().is_empty());
    c.characters.truncate(5);
    for x in &mut c.characters {
        clamp(&mut x.name, 32);
        clamp(&mut x.role, 60);
        clamp(&mut x.appearance, 120);
        clamp(&mut x.personality, 80);
        clamp(&mut x.relation, 80);
        clamp_list(&mut x.distinguishing_features, 3, 40);
    }

    c.locations.retain(|x| !x.name.trim().is_empty());
    c.locations.truncate(4);
    let principal = c
        .locations
        .iter()
        .position(|l| fold(&l.kind) == "principal")
        .unwrap_or(0);
    for (i, l) in c.locations.iter_mut().enumerate() {
        l.id = format!("l{}", i + 1);
        l.kind = if i == principal {
            "principal"
        } else {
            "secundaria"
        }
        .into();
        clamp(&mut l.name, 48);
        clamp(&mut l.description, 160);
        clamp(&mut l.light, 60);
        clamp(&mut l.time_of_day, 30);
        clamp(&mut l.weather, 30);
        clamp_list(&mut l.colors, 4, 20);
        clamp_list(&mut l.objects, 5, 30);
    }
    if let Some(i) = c.locations.iter().position(|l| l.kind == "principal") {
        c.locations.swap(0, i);
        for (i, l) in c.locations.iter_mut().enumerate() {
            l.id = format!("l{}", i + 1);
        }
    }

    c.recurring_props.retain(|x| !x.name.trim().is_empty());
    c.recurring_props.truncate(4);
    for x in &mut c.recurring_props {
        clamp(&mut x.name, 32);
        clamp(&mut x.description, 80);
        clamp(&mut x.owner, 32);
    }
    clamp(&mut c.tone, 80);
    clamp_list(&mut c.motifs, 4, 40);
}

/// Si el JSON serializado excede el tope del esfuerzo, retira primero lo menos importante
/// (motivos, props, localizaciones secundarias, personajes) hasta que quepa. Nunca el protagonista.
pub fn shrink_to_budget(c: &mut StoryContinuity, extra_chars: usize, max_chars: usize) {
    let size = |c: &StoryContinuity| {
        serde_json::to_string(c).map_or(0, |s| s.chars().count()) + extra_chars
    };
    while size(c) > max_chars {
        if !c.motifs.is_empty() {
            c.motifs.pop();
        } else if !c.recurring_props.is_empty() {
            c.recurring_props.pop();
        } else if c.locations.len() > 1 {
            c.locations.pop();
        } else if !c.characters.is_empty() {
            c.characters.pop();
        } else {
            break;
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MemoryFindings {
    /// Impiden aceptar la memoria (reintento con estos hallazgos).
    pub hard: Vec<String>,
    /// Campos que faltan para la profundidad pedida (también se piden en el reintento).
    pub soft: Vec<String>,
}

impl MemoryFindings {
    pub fn is_clean(&self) -> bool {
        self.hard.is_empty() && self.soft.is_empty()
    }
    pub fn lines(&self) -> Vec<String> {
        self.hard.iter().chain(&self.soft).cloned().collect()
    }
}

/// Consistencia con el texto y exigencias por profundidad. `cast_names` son los nombres del reparto
/// de `story_memory` (hermano de `continuity`).
pub fn continuity_findings(
    text: &str,
    c: &StoryContinuity,
    cast_names: &[String],
    depth: MemoryDepth,
) -> MemoryFindings {
    let mut f = MemoryFindings::default();
    let p = &c.protagonist;
    if p.name.trim().is_empty() {
        f.hard.push("protagonist.name está vacío".into());
    } else if count_name(text, &p.name) < 2 && !name_in_text(text, &p.name) {
        f.hard.push(format!(
            "el protagonista «{}» no aparece en el guion: usa el nombre exacto que escribe la narración",
            p.name
        ));
    } else if count_name(text, &p.name) == 0 {
        f.hard.push(format!(
            "el nombre del protagonista «{}» no coincide con el del guion",
            p.name
        ));
    }
    if !p.name.trim().is_empty()
        && !cast_names.is_empty()
        && !cast_names.iter().any(|n| fold(n) == fold(&p.name))
    {
        f.hard.push(format!(
            "el protagonista «{}» debe estar también en cast con ese mismo nombre",
            p.name
        ));
    }
    for name in cast_names {
        if !name_in_text(text, name) {
            f.hard.push(format!(
                "el personaje de cast «{name}» no aparece en el guion"
            ));
        }
    }
    for x in &c.characters {
        if !name_in_text(text, &x.name) {
            f.hard
                .push(format!("el personaje «{}» no aparece en el guion", x.name));
        }
    }
    for l in &c.locations {
        if !name_in_text(text, &l.name) {
            f.hard
                .push(format!("el lugar «{}» no aparece en el guion", l.name));
        }
    }
    for x in &c.recurring_props {
        if !name_in_text(text, &x.name) {
            f.hard
                .push(format!("el objeto «{}» no aparece en el guion", x.name));
        }
    }
    // Sin lugar verificable no se invalida toda la memoria: `drop_unverifiable` retira los lugares
    // que el guion no nombra y exigir uno obligaba al extractor a inventarlo (docs/continuidad.md,
    // corrida Docker del 2026-11-23). Es un aviso: las escenas siguen sin lugar nombrado.
    if c.locations.is_empty() {
        f.soft
            .push("falta la localización principal (el guion no nombra un lugar)".into());
    }
    for field in missing_required(depth, c) {
        f.soft.push(format!("falta {field}"));
    }
    f
}

/// Campos exigidos por la profundidad que están vacíos (nombres de campo legibles).
pub fn missing_required(depth: MemoryDepth, c: &StoryContinuity) -> Vec<String> {
    required_fields(depth, c)
        .into_iter()
        .filter(|(_, filled)| !filled)
        .map(|(name, _)| name)
        .collect()
}

fn required_fields(depth: MemoryDepth, c: &StoryContinuity) -> Vec<(String, bool)> {
    let filled = |s: &str| s.chars().any(char::is_alphanumeric);
    let p = &c.protagonist;
    let mut v = vec![
        ("protagonist.name".to_string(), filled(&p.name)),
        ("protagonist.role".into(), filled(&p.role)),
        ("protagonist.appearance".into(), filled(&p.appearance)),
        ("protagonist.goal".into(), filled(&p.goal)),
    ];
    let main = c.locations.first();
    v.push((
        "locations[0].name".into(),
        main.is_some_and(|l| filled(&l.name)),
    ));
    v.push((
        "locations[0].description".into(),
        main.is_some_and(|l| filled(&l.description)),
    ));
    if depth != MemoryDepth::Basica {
        for (i, x) in c.characters.iter().enumerate() {
            v.push((format!("characters[{i}].appearance"), filled(&x.appearance)));
        }
        v.push(("protagonist.personality".into(), filled(&p.personality)));
    }
    if depth == MemoryDepth::Profunda {
        v.push((
            "locations[0].light".into(),
            main.is_some_and(|l| filled(&l.light)),
        ));
        v.push((
            "locations[0].time_of_day".into(),
            main.is_some_and(|l| filled(&l.time_of_day)),
        ));
        v.push((
            "locations[0].colors".into(),
            main.is_some_and(|l| !l.colors.is_empty()),
        ));
        v.push((
            "locations[0].objects".into(),
            main.is_some_and(|l| !l.objects.is_empty()),
        ));
        v.push(("tone".into(), filled(&c.tone)));
    }
    v
}

/// Campos exigidos por la profundidad que quedaron con texto útil: `(llenos, exigidos)`.
pub fn completeness(depth: MemoryDepth, c: &StoryContinuity) -> (u32, u32) {
    let fields = required_fields(depth, c);
    (
        fields.iter().filter(|(_, ok)| *ok).count() as u32,
        fields.len() as u32,
    )
}

/// Nombres y lugares verificables: `(presentes en el texto, total)`. Incluye protagonista, reparto,
/// personajes, localizaciones y objetos.
pub fn name_consistency(text: &str, c: &StoryContinuity, cast_names: &[String]) -> (u32, u32) {
    let names: Vec<&str> = std::iter::once(c.protagonist.name.as_str())
        .chain(cast_names.iter().map(String::as_str))
        .chain(c.characters.iter().map(|x| x.name.as_str()))
        .chain(c.locations.iter().map(|x| x.name.as_str()))
        .chain(c.recurring_props.iter().map(|x| x.name.as_str()))
        .collect();
    (
        names.iter().filter(|n| name_in_text(text, n)).count() as u32,
        names.len() as u32,
    )
}

/// Retira de `continuity` las entradas no verificables en el texto (nunca el protagonista).
/// Devuelve los nombres retirados.
pub fn drop_unverifiable(text: &str, c: &mut StoryContinuity) -> Vec<String> {
    let mut dropped = Vec::new();
    c.characters.retain(|x| {
        let ok = name_in_text(text, &x.name);
        if !ok {
            dropped.push(x.name.clone());
        }
        ok
    });
    c.locations.retain(|x| {
        let ok = name_in_text(text, &x.name);
        if !ok {
            dropped.push(x.name.clone());
        }
        ok
    });
    c.recurring_props.retain(|x| {
        let ok = name_in_text(text, &x.name);
        if !ok {
            dropped.push(x.name.clone());
        }
        ok
    });
    clamp_continuity(c);
    dropped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        ContinuityCharacter, ContinuityLocation, ContinuityMeta, ContinuityProp,
        ContinuityProtagonist,
    };
    use chrono::{TimeZone, Utc};

    const TEXT: &str = "¿Quién encendió el faro? Marta subió la escalera. Marta tocó la linterna de latón. Tomás gritó desde el muelle y Marta bajó.";

    fn sample() -> StoryContinuity {
        StoryContinuity {
            protagonist: ContinuityProtagonist {
                name: "Marta".into(),
                role: "Farera".into(),
                appearance: "Chaqueta amarilla".into(),
                goal: "Encender el faro".into(),
                ..Default::default()
            },
            characters: vec![ContinuityCharacter {
                name: "Tomás".into(),
                appearance: "Barba gris".into(),
                ..Default::default()
            }],
            locations: vec![ContinuityLocation {
                id: "l1".into(),
                name: "Faro de la isla".into(),
                kind: "principal".into(),
                description: "Torre blanca".into(),
                ..Default::default()
            }],
            recurring_props: vec![ContinuityProp {
                name: "Linterna".into(),
                ..Default::default()
            }],
            tone: String::new(),
            motifs: vec![],
            meta: ContinuityMeta {
                text_sha256: "x".into(),
                depth: MemoryDepth::Basica,
                extractor: "m".into(),
                architecture: "B".into(),
                created_at: Utc.with_ymd_and_hms(2026, 11, 19, 0, 0, 0).unwrap(),
            },
        }
    }

    #[test]
    fn consistent_memory_has_no_hard_findings() {
        let c = sample();
        let f = continuity_findings(TEXT, &c, &["Marta".into()], MemoryDepth::Basica);
        assert!(f.hard.is_empty(), "{f:?}");
        assert_eq!(name_consistency(TEXT, &c, &["Marta".into()]), (5, 5));
    }

    #[test]
    fn names_missing_from_the_text_are_flagged_and_droppable() {
        let mut c = sample();
        c.characters.push(ContinuityCharacter {
            name: "Valeria".into(),
            ..Default::default()
        });
        c.locations.push(ContinuityLocation {
            id: "l2".into(),
            name: "Mercado".into(),
            kind: "secundaria".into(),
            ..Default::default()
        });
        let f = continuity_findings(
            TEXT,
            &c,
            &["Marta".into(), "Valeria".into()],
            MemoryDepth::Basica,
        );
        assert!(f.hard.iter().any(|m| m.contains("Valeria")));
        assert!(f.hard.iter().any(|m| m.contains("Mercado")));
        let dropped = drop_unverifiable(TEXT, &mut c);
        assert_eq!(dropped, vec!["Valeria", "Mercado"]);
        assert_eq!(c.locations.len(), 1);
    }

    #[test]
    fn dropping_the_only_location_does_not_invalidate_the_memory() {
        let mut c = sample();
        c.locations[0].name = "Casa".into();
        let text = TEXT.replace("casa", "morada").replace("Casa", "Morada");
        assert!(
            !name_in_text(&text, "Casa"),
            "el texto no debe nombrar el lugar"
        );
        let dropped = drop_unverifiable(&text, &mut c);
        assert!(dropped.contains(&"Casa".to_string()), "{dropped:?}");
        assert!(c.locations.is_empty());
        let f = continuity_findings(&text, &c, &["Marta".into()], MemoryDepth::Basica);
        assert!(f.hard.is_empty(), "{f:?}");
        assert!(f.soft.iter().any(|m| m.contains("localización principal")));
    }

    #[test]
    fn protagonist_must_be_in_cast_and_in_the_text() {
        let c = sample();
        let f = continuity_findings(TEXT, &c, &["Tomás".into()], MemoryDepth::Basica);
        assert!(f.hard.iter().any(|m| m.contains("cast")));
        let mut ghost = sample();
        ghost.protagonist.name = "Valeria".into();
        let f = continuity_findings(TEXT, &ghost, &[], MemoryDepth::Basica);
        assert!(f.hard.iter().any(|m| m.contains("Valeria")));
    }

    #[test]
    fn depth_changes_the_required_fields_and_the_completeness() {
        let c = sample();
        assert_eq!(completeness(MemoryDepth::Basica, &c), (6, 6));
        let (filled, required) = completeness(MemoryDepth::Profunda, &c);
        assert!(required > filled, "{filled}/{required}");
        assert!(
            missing_required(MemoryDepth::Profunda, &c)
                .iter()
                .any(|f| f == "tone")
        );
    }

    #[test]
    fn clamp_enforces_limits_and_one_principal_location() {
        let mut c = sample();
        c.protagonist.appearance = "x ".repeat(200);
        c.locations = (0..6)
            .map(|i| ContinuityLocation {
                name: format!("Lugar {i}"),
                kind: "principal".into(),
                ..Default::default()
            })
            .collect();
        c.motifs = vec!["a".into(); 9];
        clamp_continuity(&mut c);
        assert!(c.protagonist.appearance.chars().count() <= 160);
        assert_eq!(c.locations.len(), 4);
        assert_eq!(
            c.locations.iter().filter(|l| l.kind == "principal").count(),
            1
        );
        assert_eq!(c.locations[0].id, "l1");
        assert_eq!(c.motifs.len(), 4);
    }

    #[test]
    fn shrink_keeps_the_protagonist() {
        let mut c = sample();
        c.characters = (0..5)
            .map(|i| ContinuityCharacter {
                name: format!("Persona{i}"),
                appearance: "z".repeat(120),
                ..Default::default()
            })
            .collect();
        shrink_to_budget(&mut c, 0, 700);
        assert_eq!(c.protagonist.name, "Marta");
        assert!(serde_json::to_string(&c).unwrap().chars().count() <= 700);
    }
}
