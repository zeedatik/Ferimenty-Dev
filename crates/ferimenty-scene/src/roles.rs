//! Qué elemento de la escena es cada papel de las acciones: 0 es el sujeto y `n` es
//! `must_show[n - 1]`.

use ferimenty_domain::{SceneSpec, SubjectKind, VisualAction};
use ferimenty_playbook::objects::{self, Match};

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
        .map(|w| w.strip_suffix('s').unwrap_or(w).to_string())
        .collect()
}

/// ¿El dibujo `id` es exactamente lo que se nombra?
fn is_exactly(id: &str, name: &str) -> bool {
    let said = words(name);
    objects::sheet(id).is_some_and(|s| s.es.iter().any(|g| words(g) == said))
}

/// ¿El dibujo `id` es lo que se nombra? Primero la búsqueda de siempre; si no, sus nombres en
/// español y el inglés que propuso el director.
fn is_named(id: &str, name: &str, english: &str) -> bool {
    if matches!(objects::find(name, name), Match::Found(found) if found == id) {
        return true;
    }
    let Some(sheet) = objects::sheet(id) else {
        let tail = id.strip_prefix("ic-").unwrap_or(id);
        return words(english).iter().any(|w| w == tail) || words(name).iter().any(|w| w == tail);
    };
    let (said, said_en) = (words(name), words(english));
    let among = |glosses: &[String], said: &[String]| {
        glosses
            .iter()
            .any(|g| words(g).last().is_some_and(|head| said.contains(head)))
    };
    among(&sheet.es, &said) || among(&sheet.en, &said_en)
}

/// Por papel, `(es_persona, índice en cast o en props)`. Las personas sin dibujo propio toman las
/// figuras del reparto en el orden en que se nombran.
pub fn element_items(spec: &SceneSpec, action: &VisualAction) -> Vec<Option<(bool, usize)>> {
    let names: Vec<&str> = std::iter::once(action.subject.as_str())
        .chain(action.must_show.iter().map(String::as_str))
        .map(|n| n.trim_end_matches("@dibujo").trim())
        .collect();
    let mut people: Vec<String> = Vec::new();
    names
        .iter()
        .enumerate()
        .map(|(n, name)| {
            let lower = name.to_lowercase();
            if let Some(i) = spec.cast.iter().position(|c| c.id == lower) {
                return Some((true, i));
            }
            let english = action.en.get(n).map_or("", String::as_str);
            // Primero el nombre entero: «vela apagada» no es la primera vela que haya.
            let exact = spec.props.iter().position(|p| is_exactly(&p.id, name));
            let found = exact.or_else(|| {
                spec.props
                    .iter()
                    .position(|p| is_named(&p.id, name, english))
            });
            // Quien el director llama persona no es un objeto de nombre parecido («Rosa»).
            let thing = |i: &usize| {
                !ferimenty_playbook::protagonist::english_person(english)
                    || objects::sheet(&spec.props[*i].id).is_some_and(|s| s.persona)
            };
            if let Some(i) = found.filter(thing) {
                return Some((false, i));
            }
            let person = (n == 0 && action.subject_kind == Some(SubjectKind::Persona))
                || ferimenty_playbook::protagonist::english_person(english)
                || name.chars().next().is_some_and(char::is_uppercase)
                || lower
                    .split_whitespace()
                    .any(ferimenty_playbook::protagonist::names_a_person);
            if !person {
                return None;
            }
            let at = people.iter().position(|p| *p == lower).unwrap_or_else(|| {
                people.push(lower.clone());
                people.len() - 1
            });
            (at < spec.cast.len()).then_some((true, at))
        })
        .collect()
}
