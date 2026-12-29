//! Quién está en cada plano, deducido de las narraciones sin guardar nada. Por defecto se
//! respeta el reparto propuesto y la duda conserva la figura. Solo se quita a quien salió
//! físicamente y no ha vuelto a actuar, o a quien nunca estuvo y ahora solo se pregunta por
//! él o se recuerda. Solo se añade a un actor no humano que la voz nombra como sujeto.

use ferimenty_domain::{
    BriefCast, CastMember, Project, SceneBrief, SceneDirection, SceneSpec, ShotKind, Species,
    Template,
};
use ferimenty_playbook::AssetCatalog;
use ferimenty_playbook::brief::{directed_symbol, fold};
use ferimenty_playbook::species::{
    is_object, name_key, same_name, species_of, species_word, spoken_forms,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub(super) struct Actor {
    pub name: String,
    pub key: String,
    pub symbol: Option<String>,
    pub species: Option<Species>,
    pub appearance: String,
    /// La cámara sigue al protagonista: sus traslados no lo sacan de la historia.
    pub protagonist: bool,
}

/// Lo que la narración actual dice de un actor.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Said {
    /// Nombrado sin negación, pregunta ni recuerdo.
    pub plain: bool,
    pub recalled: bool,
    /// Sujeto que actúa.
    pub subject: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct StoryState {
    seen: BTreeSet<String>,
    gone: BTreeSet<String>,
    // El siguiente agente añade aquí `owners: BTreeMap<objeto, actor>`.
}

fn add(actors: &mut Vec<Actor>, name: &str, symbol: Option<&str>, description: &str) {
    let key = name_key(name);
    if key.is_empty() {
        return;
    }
    let species = species_of(name, description);
    if let Some(actor) = actors.iter_mut().find(|a| a.key == key) {
        actor.species = actor.species.or(species);
        if actor.symbol.is_none() {
            actor.symbol = symbol.map(str::to_owned);
        }
        if actor.appearance.is_empty() {
            actor.appearance = description.to_owned();
        }
        return;
    }
    actors.push(Actor {
        name: name.trim().to_owned(),
        key,
        symbol: symbol.map(str::to_owned),
        species,
        appearance: description.to_owned(),
        protagonist: false,
    });
}

/// La identidad exacta o, si es la única que encaja, la que coincide sin artículo o título.
fn find<'a>(actors: &'a [Actor], name: &str) -> Option<&'a Actor> {
    let key = name_key(name);
    actors.iter().find(|a| a.key == key).or_else(|| {
        let mut same = actors.iter().filter(|a| same_name(&a.name, name));
        same.next().filter(|_| same.next().is_none())
    })
}

/// Personajes de la memoria aprobada y del reparto, más el visitante o el robot que la voz
/// nombra sin ficha.
pub(super) fn actors<'a>(p: &Project, narrations: impl Iterator<Item = &'a str>) -> Vec<Actor> {
    let mut found = Vec::new();
    if let Some(version) = p.guion.approved_version() {
        if let Some(memory) = &version.story_memory {
            for a in memory.cast.iter().filter(|a| a.name != a.symbol_id) {
                add(&mut found, &a.name, Some(&a.symbol_id), &a.anchor);
            }
        }
        if let Some(memory) = &version.continuity {
            let hero = &memory.protagonist;
            add(
                &mut found,
                &hero.name,
                None,
                &format!("{}. {}", hero.appearance, hero.role),
            );
            let key = name_key(&hero.name);
            if let Some(actor) = found.iter_mut().find(|a| a.key == key) {
                actor.protagonist = true;
            }
            for c in &memory.characters {
                add(
                    &mut found,
                    &c.name,
                    None,
                    &format!("{}. {}", c.appearance, c.role),
                );
            }
        }
    }
    for c in p.personajes.iter().filter(|c| c.nombre != c.symbol_id) {
        add(&mut found, &c.nombre, Some(&c.symbol_id), &c.descripcion);
    }
    for c in &p.ajustes.ia.visual_cast {
        add(&mut found, &c.name, None, &c.appearance);
    }
    for narration in narrations {
        let words = tokens(narration);
        if is_object(&words) {
            continue;
        }
        for word in &words {
            let implicit = match species_word(word) {
                Some(Species::Alien) => ("alien", Species::Alien),
                Some(Species::Robot) => ("robot", Species::Robot),
                _ => continue,
            };
            if !found.iter().any(|a| a.species == Some(implicit.1)) {
                add(&mut found, implicit.0, None, implicit.0);
            }
        }
    }
    found
}

/// Narraciones de los planos que se vieron antes de este.
pub(super) fn history(p: &Project, index: usize, after: bool) -> Vec<String> {
    let mut shots = Vec::new();
    for (i, beat) in p.beats.iter().enumerate().take(index + 1) {
        if i < index || after {
            shots.push(super::scenes::shot_beat(beat, false).texto_narracion);
        }
        if i < index && beat.active_split().is_some() {
            shots.push(super::scenes::shot_beat(beat, true).texto_narracion);
        }
    }
    shots
}

fn tokens(text: &str) -> Vec<String> {
    fold(&text.to_lowercase())
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Palabras de una frase; los signos quedan como marcas («,», «¿», «?»).
fn marked(sentence: &str) -> Vec<String> {
    let mut spaced = String::new();
    for c in sentence.chars() {
        match c {
            ',' | ':' | '«' | '»' | '"' | '—' => spaced.push_str(" , "),
            '¿' | '?' => {
                spaced.push(' ');
                spaced.push(c);
                spaced.push(' ');
            }
            _ => spaced.push(c),
        }
    }
    spaced
        .split_whitespace()
        .flat_map(|part| match part {
            "," | "¿" | "?" => vec![part.to_owned()],
            _ => tokens(part),
        })
        .collect()
}

fn determiner(word: &str) -> bool {
    matches!(
        word,
        "el" | "la" | "los" | "las" | "un" | "una" | "su" | "sus"
    )
}

/// Posición, final e índice de cada actor nombrado.
fn named(words: &[&str], actors: &[Actor]) -> Vec<(usize, usize, usize)> {
    let aliases: Vec<(Vec<String>, usize)> = actors
        .iter()
        .enumerate()
        .flat_map(|(i, actor)| {
            let mut names = spoken_forms(&actor.name);
            let only = actors.iter().filter(|a| a.species == actor.species).count() == 1;
            let synonyms: &[&str] = match actor.species {
                Some(Species::Alien) if only => &["alien", "alienigena", "extraterrestre"],
                Some(Species::Robot) if only => &["robot", "androide"],
                _ => &[],
            };
            names.extend(synonyms.iter().map(|word| vec![(*word).to_owned()]));
            names.into_iter().map(move |name| (name, i))
        })
        .collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let best = aliases
            .iter()
            .filter(|(name, _)| {
                words.len() - at >= name.len() && name.iter().zip(&words[at..]).all(|(a, b)| a == b)
            })
            .max_by_key(|(name, _)| name.len());
        if let Some((name, actor)) = best {
            out.push((at, at + name.len(), *actor));
            at += name.len();
        } else {
            at += 1;
        }
    }
    out
}

/// La palabra que precede al nombre y a su artículo.
fn before<'a>(words: &[&'a str], mut at: usize) -> Option<&'a str> {
    while at > 0 && determiner(words[at - 1]) {
        at -= 1;
    }
    at.checked_sub(1).map(|i| words[i])
}

/// Abre su cláusula o sigue a un verbo de aparición, y no es complemento de nada.
fn is_subject(words: &[&str], (at, end): (usize, usize)) -> bool {
    let opens = before(words, at).is_none_or(|word| {
        matches!(
            word,
            "," | "y"
                | "e"
                | "pero"
                | "mientras"
                | "cuando"
                | "que"
                | "entonces"
                | "luego"
                | "despues"
                | "pronto"
                | "finalmente"
                | "aparecio"
                | "aparece"
                | "llego"
                | "llega"
                | "entro"
                | "entra"
                | "volvio"
                | "regreso"
        )
    });
    let phrase: Vec<String> = words[at..words.len().min(end + 2)]
        .iter()
        .map(|w| (*w).to_owned())
        .collect();
    opens && !is_object(&phrase)
}

/// Salida física que empieza en `at`: posición siguiente y si el verbo está en plural.
fn exit(words: &[&str], at: usize) -> Option<(usize, bool)> {
    let next = |i: usize| words.get(at + i).copied();
    let (len, plural) = match (words[at], next(1)) {
        ("se", Some("fue" | "va" | "marcho" | "marcha" | "alejo" | "aleja")) => (2, false),
        ("se", Some("fueron" | "van" | "marcharon" | "alejaron")) => (2, true),
        ("desaparecio" | "partio", _) => (1, false),
        ("desaparecieron" | "partieron", _) => (1, true),
        ("volvio", Some("a")) if next(2) == Some("su") && next(3) == Some("planeta") => (4, false),
        ("subio", Some("a")) if matches!(next(2), Some("la" | "su")) && next(3) == Some("nave") => {
            (4, false)
        }
        _ => return None,
    };
    // «Se fue acercando» no se va; «partió el pan» tampoco.
    let gerund = next(len).is_some_and(|w| w.ends_with("ando") || w.ends_with("endo"));
    let object = words[at] == "partio"
        && next(len).is_some_and(|w| !matches!(w, "," | "hacia" | "para" | "a" | "sin"));
    (!gerund && !object).then_some((at + len, plural))
}

/// Sujetos claros de la salida: justo antes, justo después o el que abre la frase antes de «y».
fn movers(
    words: &[&str],
    found: &[(usize, usize, usize)],
    (at, after, plural): (usize, usize, bool),
) -> Vec<usize> {
    let complement = |start: usize| {
        before(words, start).is_some_and(|w| {
            matches!(
                w,
                "de" | "del"
                    | "a"
                    | "al"
                    | "con"
                    | "para"
                    | "ante"
                    | "por"
                    | "en"
                    | "sobre"
                    | "hacia"
                    | "contra"
                    | "entre"
                    | "sin"
            )
        })
    };
    let mut end = at;
    while end > 0 && matches!(words[end - 1], "ya" | "luego" | "entonces" | "tambien") {
        end -= 1;
    }
    let ending = |end: usize| found.iter().position(|f| f.1 == end && !complement(f.0));
    if let Some(i) = ending(end) {
        let mut out = vec![i];
        let mut start = found[i].0;
        while plural
            && start > 1
            && words[start - 1] == "y"
            && let Some(j) = ending(start - 1)
        {
            out.push(j);
            start = found[j].0;
        }
        return out;
    }
    if end > 0 && matches!(words[end - 1], "y" | "e") && !plural {
        let opening = found
            .iter()
            .position(|f| f.0 == usize::from(words.first().is_some_and(|w| determiner(w))));
        return opening.into_iter().collect();
    }
    let skip = usize::from(words.get(after).is_some_and(|w| determiner(w)));
    found
        .iter()
        .position(|f| f.0 == after + skip)
        .into_iter()
        .collect()
}

impl StoryState {
    pub fn departed(&self, key: &str) -> bool {
        self.gone.contains(key)
    }

    /// Recorre las frases en orden: una salida ausenta y cualquier actuación posterior devuelve.
    pub fn read(&mut self, actors: &[Actor], narration: &str) -> BTreeMap<String, Said> {
        let mut said: BTreeMap<String, Said> = BTreeMap::new();
        for sentence in narration.split_inclusive(['.', '!', ';', '…']) {
            let owned = marked(sentence);
            let words: Vec<&str> = owned.iter().map(String::as_str).collect();
            let found = named(&words, actors);
            let negated = |at: usize| {
                words[..at]
                    .iter()
                    .rev()
                    .take_while(|w| !matches!(**w, "," | "y" | "pero"))
                    .any(|w| matches!(*w, "no" | "nunca" | "jamas" | "tampoco"))
            };
            // Desde estas palabras la frase habla de lo que se recuerda o imagina.
            let memory = words
                .iter()
                .enumerate()
                .position(|(i, w)| match *w {
                    "recordo" | "recordaba" | "recuerda" | "recordando" | "penso" | "pensaba"
                    | "piensa" | "pensando" | "sono" | "sonaba" | "imagino" | "imaginaba"
                    | "extranaba" => true,
                    "pregunto" | "preguntaba" => words.get(i + 1) == Some(&"por"),
                    "hablo" | "hablaba" => words.get(i + 1) == Some(&"de"),
                    _ => false,
                })
                .unwrap_or(words.len());
            let recalled = |at: usize| {
                let asked = words[..at]
                    .iter()
                    .rev()
                    .find(|w| matches!(**w, "¿" | "?"))
                    .is_some_and(|w| *w == "¿");
                let pictured = before(&words, at).is_some_and(|w| matches!(w, "de" | "del"))
                    && words[..at]
                        .iter()
                        .rev()
                        .take(3)
                        .any(|w| matches!(*w, "foto" | "retrato" | "recuerdo"));
                asked || pictured || at > memory
            };
            let exits: Vec<(usize, Vec<usize>)> = (0..words.len())
                .filter(|&at| !negated(at) && !recalled(at))
                .filter_map(|at| {
                    let (after, plural) = exit(&words, at)?;
                    Some((at, movers(&words, &found, (at, after, plural))))
                })
                .collect();
            // «Zuri no volvió» niega después del nombre.
            let denied = |end: usize| {
                let end = end + usize::from(words.get(end) == Some(&"ya"));
                matches!(
                    words.get(end),
                    Some(&("no" | "nunca" | "jamas" | "tampoco"))
                )
            };
            let plain = |f: &(usize, usize, usize)| !negated(f.0) && !denied(f.1) && !recalled(f.0);
            for mention in &found {
                let (at, end, actor) = *mention;
                let key = &actors[actor].key;
                let entry = said.entry(key.clone()).or_default();
                entry.recalled |= recalled(at);
                if plain(mention) {
                    entry.plain = true;
                    entry.subject |= is_subject(&words, (at, end));
                    self.seen.insert(key.clone());
                    self.gone.remove(key);
                }
            }
            for (verb, who) in exits {
                for &mover in &who {
                    let actor = &actors[found[mover].2];
                    let acts_again = found.iter().enumerate().any(|(i, f)| {
                        f.2 == found[mover].2 && f.0 > verb && !who.contains(&i) && plain(f)
                    });
                    if !actor.protagonist && !acts_again {
                        self.gone.insert(actor.key.clone());
                    }
                }
            }
        }
        said
    }
}

fn identity(
    member: &CastMember,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
    actors: &[Actor],
) -> Option<String> {
    let role = direction.and_then(|d| {
        d.cast
            .iter()
            .find(|f| directed_symbol(brief, f) == Some(member.id.as_str()))
            .and_then(|f| f.role.as_deref())
    });
    let anchored = brief
        .cast
        .iter()
        .find(|c| c.symbol_id == member.id && c.name != c.symbol_id)
        .map(|c| c.name.as_str());
    if let Some(name) = anchored.or(role) {
        return find(actors, name).map(|a| a.key.clone());
    }
    let mut owners = actors
        .iter()
        .filter(|a| a.symbol.as_deref() == Some(member.id.as_str()));
    owners
        .next()
        .filter(|_| owners.next().is_none())
        .map(|a| a.key.clone())
}

/// Ajusta el reparto de un plano automático. Las piezas informativas solo añaden.
pub(super) fn apply(
    spec: &mut SceneSpec,
    brief: &mut SceneBrief,
    direction: Option<&SceneDirection>,
    history: &[String],
    actors: &[Actor],
    may_remove: bool,
) -> bool {
    if !ferimenty_scene::composition::is_composable(spec.template) {
        return false;
    }
    let mut state = StoryState::default();
    for narration in history {
        state.read(actors, narration);
    }
    let before = state.clone();
    let said = state.read(actors, &brief.beat.narration);
    let absent = |key: &str| {
        let now = said.get(key).copied().unwrap_or_default();
        may_remove
            && !now.plain
            && (before.departed(key) || now.recalled && !before.seen.contains(key))
    };
    let original = spec.cast.len();
    spec.cast.retain(|member| {
        !identity(member, brief, direction, actors).is_some_and(|key| absent(&key))
    });
    brief
        .cast
        .retain(|card| !find(actors, &card.name).is_some_and(|a| absent(&a.key)));
    let mut changed = spec.cast.len() != original;

    for actor in actors.iter().filter(|a| a.species.is_some()) {
        if !said.get(&actor.key).is_some_and(|s| s.subject)
            || spec.cast.len() >= 2
            || spec
                .cast
                .iter()
                .any(|m| identity(m, brief, direction, actors).as_ref() == Some(&actor.key))
        {
            continue;
        }
        let card = brief
            .cast
            .iter()
            .find(|c| find(actors, &c.name).is_some_and(|a| a.key == actor.key))
            .map(|c| c.symbol_id.clone());
        let free = |id: &str| {
            !spec.cast.iter().any(|m| m.id == id)
                && !brief.cast.iter().any(|c| c.symbol_id == id)
                && !actors
                    .iter()
                    .any(|a| a.key != actor.key && a.symbol.as_deref() == Some(id))
        };
        let symbol = card
            .clone()
            .filter(|id| !spec.cast.iter().any(|m| &m.id == id));
        let Some(symbol) = symbol
            .or_else(|| actor.symbol.clone().filter(|id| free(id)))
            .or_else(|| {
                let catalog = AssetCatalog::embedded();
                catalog.cast.keys().find(|id| free(id)).cloned()
            })
        else {
            continue;
        };
        if card.as_ref() != Some(&symbol) {
            brief
                .cast
                .retain(|c| !find(actors, &c.name).is_some_and(|a| a.key == actor.key));
            brief.cast.push(BriefCast {
                name: actor.name.clone(),
                symbol_id: symbol.clone(),
                anchor: actor.appearance.clone(),
                accessories: Vec::new(),
            });
        }
        spec.cast.push(CastMember {
            id: symbol,
            pose: "front".into(),
            expression: "neutral".into(),
            slot: String::new(),
            scale: 1.0,
            outfit: None,
            body: Some("parado".into()),
            look: None,
        });
        changed = true;
    }
    if changed {
        arrange(spec);
        settle(spec);
    }
    changed
}

/// Plantilla, posiciones y héroe acordes con el número de figuras que quedaron.
fn arrange(spec: &mut SceneSpec) {
    let (template, slots): (Template, &[&str]) = match spec.cast.len() {
        0 => (Template::PropFocus, &[]),
        1 => (Template::SoloReaction, &["center"]),
        2 => (Template::DuoDialogue, &["left", "right"]),
        _ => (Template::TrioGroup, &["left", "center", "right"]),
    };
    spec.template = template;
    for (member, slot) in spec.cast.iter_mut().zip(slots) {
        member.slot = (*slot).into();
    }
    let prop_hero = spec
        .hero
        .strip_prefix("props.")
        .and_then(|i| i.parse::<usize>().ok())
        .is_some_and(|i| i < spec.props.len());
    if !prop_hero {
        spec.hero = if !spec.cast.is_empty() {
            "cast.0"
        } else if !spec.props.is_empty() {
            "props.0"
        } else {
            "title"
        }
        .into();
    }
    // Los objetos conservan su identidad en los huecos de la nueva plantilla.
    let template = AssetCatalog::embedded().template(spec.template);
    let layout = if spec.aspect != ferimenty_domain::Aspect::Horizontal {
        &template.v
    } else {
        &template.h
    };
    spec.props.truncate(template.props_max);
    let mut used: Vec<String> = spec
        .props
        .iter()
        .filter(|p| layout.props.contains_key(&p.slot))
        .map(|p| p.slot.clone())
        .collect();
    for prop in &mut spec.props {
        if !layout.props.contains_key(&prop.slot)
            && let Some(slot) = layout.props.keys().find(|slot| !used.contains(slot))
        {
            prop.slot.clone_from(slot);
            used.push(slot.clone());
        }
    }
    if let Some(composition) = spec.composition.as_mut() {
        composition.staging = None;
    }
    spec.viewpoint = None;
    spec.motion = None;
    spec.framing = None;
}

/// Ajusta lo que la nueva disposición deje fuera de la zona segura.
fn settle(spec: &mut SceneSpec) {
    let style = ferimenty_domain::StyleConfig {
        preset: spec.style_ref.clone(),
        aspecto: spec.aspect,
        ..Default::default()
    };
    for _ in 0..3 {
        let report = ferimenty_scene::validate_spec(&serde_json::json!(spec), &style);
        if report.ok {
            break;
        }
        *spec = ferimenty_scene::autofix(spec.clone(), &report).0;
    }
}

/// El plano `(beat, toma)` de un proyecto.
pub(super) fn apply_at(
    spec: &mut SceneSpec,
    brief: &mut SceneBrief,
    direction: Option<&SceneDirection>,
    p: &Project,
    (index, shot): (usize, ShotKind),
    may_remove: bool,
) -> bool {
    let history = history(p, index, shot == ShotKind::After);
    let narrations = history
        .iter()
        .map(String::as_str)
        .chain([brief.beat.narration.as_str()]);
    let actors = actors(p, narrations);
    apply(spec, brief, direction, &history, &actors, may_remove)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cast() -> Vec<Actor> {
        let mut found = Vec::new();
        add(&mut found, "Olga", Some("cuerpo"), "mujer");
        add(&mut found, "Zuri", Some("doctor"), "ser extraterrestre");
        found
    }

    /// Figuras que quedan al proponer `proposed` en el último plano de la historia.
    fn shown(story: &[&str], proposed: &[&str], may_remove: bool) -> Vec<String> {
        let actors = cast();
        let p = project(story);
        let history = history(&p, story.len() - 1, false);
        let tokens = ferimenty_playbook::StyleTokens::load("simple-eficaz", None).unwrap();
        let mut brief =
            ferimenty_playbook::brief::compose(&ferimenty_playbook::brief::BriefInput {
                project: &p,
                beat: &p.beats[story.len() - 1],
                shot: ShotKind::Single,
                tokens: &tokens,
                findings: &[],
            });
        let mut spec = ferimenty_scene::fallback_spec(&p.beats[0], &p.ajustes.estilo);
        spec.cast = proposed
            .iter()
            .map(|id| {
                serde_json::from_value(serde_json::json!(
                    {"id":id,"slot":"center","pose":"front","expression":"neutral","scale":1.0}
                ))
                .unwrap()
            })
            .collect();
        arrange(&mut spec);
        apply(&mut spec, &mut brief, None, &history, &actors, may_remove);
        spec.cast.into_iter().map(|m| m.id).collect()
    }

    fn project(story: &[&str]) -> Project {
        let mut p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Visita",
            "2026-12-22T00:00:00Z".parse().unwrap(),
        );
        p.personajes = serde_json::from_value(serde_json::json!([
            {"nombre":"Olga", "symbol_id":"cuerpo", "descripcion":"mujer de abrigo rojo"},
            {"nombre":"Zuri", "symbol_id":"doctor", "descripcion":"ser extraterrestre pequeño"}
        ]))
        .unwrap();
        p.beats = crate::segmenter::RuleSegmenter::segment("Olga mira el cielo.", 1).beats;
        let template = p.beats[0].clone();
        p.beats = story
            .iter()
            .enumerate()
            .map(|(i, text)| {
                let mut beat = template.clone();
                beat.id = ferimenty_domain::BeatId::new(format!("b{:02}", i + 1));
                beat.texto_narracion = (*text).to_owned();
                beat.personajes_presentes = vec![];
                beat.escena = None;
                beat
            })
            .collect();
        p
    }

    #[test]
    fn a_figure_is_only_removed_in_two_narrow_cases() {
        const BOTH: &[&str] = &["cuerpo", "doctor"];
        let gone = "Zuri se despidió y se fue.";
        for (story, expected) in [
            // Nadie sale.
            (vec!["La sonrisa de Zuri desapareció.", "Olga miró."], BOTH),
            (vec!["Zuri se fue acercando.", "Olga miró."], BOTH),
            (vec!["Olga salió de casa.", "Olga sonrió."], BOTH),
            (
                vec![
                    "Olga saludó a Zuri y sus padres se fueron.",
                    "Miró al cielo.",
                ],
                BOTH,
            ),
            // Primer plano: se respeta a quien propuso el modelo.
            (vec!["Esta es la historia de Zuri."], BOTH),
            (vec!["La voz de Zuri temblaba."], BOTH),
            (vec!["Zuri preguntó: «¿Jugamos?»"], BOTH),
            (vec!["Como si nada, Zuri saludó."], BOTH),
            // (a) salida física sin regreso ni actuación posterior.
            (vec![gone, "Olga miró el cielo."], &BOTH[..1]),
            (vec![gone, "¿Volverá Zuri?"], &BOTH[..1]),
            (vec![gone, "Zuri no volvió."], &BOTH[..1]),
            (vec![gone, "Olga recordaba a Zuri."], &BOTH[..1]),
            (vec!["Olga vio que se fue Zuri.", "Miró."], &BOTH[..1]),
            (vec![gone, "Zuri sonrió desde la puerta."], BOTH),
            (vec![gone, "Zuri regresó.", "Olga miró."], BOTH),
            // (b) solo se pregunta o se recuerda a quien no estaba.
            (
                vec!["Olga mira el cielo.", "¿Dónde estará Zuri?"],
                &BOTH[..1],
            ),
            (vec!["Olga miró la foto de Zuri."], &BOTH[..1]),
            (vec!["Zuri saludó.", "Olga pensó en Zuri."], BOTH),
        ] {
            assert_eq!(shown(&story, BOTH, true), expected, "{story:?}");
        }
    }

    #[test]
    fn only_a_named_subject_is_added_and_nobody_is_erased() {
        let olga = &["cuerpo"][..];
        let both = &["cuerpo", "doctor"][..];
        for (story, proposed, expected) in [
            ("De pronto, ante Olga apareció Zuri.", olga, both),
            ("Zuri sonríe.", olga, both),
            ("Olga saludó a Zuri.", olga, olga),
            ("La voz de Zuri temblaba.", olga, olga),
            // Sin ficha: la figura propuesta nunca se borra ni se añade un objeto.
            ("Su amigo abrazó al robot.", &["sabio"], &["sabio"]),
            ("Olga compró un robot de cocina.", olga, olga),
        ] {
            assert_eq!(shown(&[story], proposed, true), expected, "{story}");
        }
        let mut found = Vec::new();
        add(&mut found, "Zuri", None, "ser extraterrestre");
        let p = project(&[]);
        assert!(
            actors(&p, ["Olga compró un robot de cocina."].into_iter())
                .iter()
                .all(|a| a.species != Some(Species::Robot))
        );
    }

    #[test]
    fn an_informative_piece_adds_its_visitor_without_removing() {
        let actors = actors(&project(&[]), ["Un alien observa la Tierra."].into_iter());
        assert!(actors.iter().any(|a| a.species == Some(Species::Alien)));
        assert_eq!(
            shown(&["Un alien observa la Tierra."], &[], false),
            ["doctor"]
        );
    }

    #[test]
    fn a_visitor_acts_beside_a_person_in_three_styles() {
        for (style, art) in [
            ("flat-night", "graphic"),
            ("simple-eficaz", "human"),
            ("comic-warm", "comic"),
        ] {
            let p = project(&["Zuri saluda a Olga."]);
            let tokens = ferimenty_playbook::StyleTokens::load(style, None).unwrap();
            let mut brief =
                ferimenty_playbook::brief::compose(&ferimenty_playbook::brief::BriefInput {
                    project: &p,
                    beat: &p.beats[0],
                    shot: ShotKind::Single,
                    tokens: &tokens,
                    findings: &[],
                });
            let mut settings = p.ajustes.estilo.clone();
            settings.preset = style.into();
            let mut spec = ferimenty_scene::fallback_spec(&p.beats[0], &settings);
            spec.cast = vec![
                serde_json::from_value(serde_json::json!(
                    {"id":"cuerpo","slot":"center","pose":"front","expression":"neutral","scale":1.0}
                ))
                .unwrap(),
            ];
            arrange(&mut spec);
            apply_at(&mut spec, &mut brief, None, &p, (0, ShotKind::Single), true);
            super::super::scene_look::apply(&mut spec, &p, &brief, None);
            let report = ferimenty_scene::validate_spec(&serde_json::json!(spec), &settings);
            assert!(report.ok, "{:?}", report.errors);
            assert!(spec.fragment.is_none());
            let html =
                ferimenty_scene::compile_to_html(&spec, &tokens, AssetCatalog::embedded()).html;
            assert!(html.contains(&format!("data-character-art=\"{art}\"")));
            assert!(html.contains("data-character-art=\"alien\""), "{style}");
        }
    }

    #[test]
    fn an_old_card_keeps_its_serialized_form() {
        let old = serde_json::json!(
            {"variant":7,"hair":"short","presentation":"unspecified","garment":"coat"}
        );
        let look: ferimenty_domain::CharacterLook = serde_json::from_value(old.clone()).unwrap();
        // Sin clave nueva, el JSON canónico (y con él `spec_hash`) no cambia.
        assert_eq!(serde_json::json!(look), old);
    }
}
