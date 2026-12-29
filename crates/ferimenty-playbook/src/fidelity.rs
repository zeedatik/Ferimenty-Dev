//! Fidelidad escena-narración (contrato v10, `docs/contratos/ESCENAS-FIDELIDAD.md`): acción visual
//! (el prompt de la imagen), su resolución contra el catálogo, la cobertura narración -> spec y las
//! comprobaciones baratas entre escenas. Todo es puro y determinista; no llama al LLM.

use crate::brief::{fold, issue, stem, words_of};
use crate::{AssetCatalog, asset_str};
use ferimenty_domain::{
    ActionSource, ResolvedElement, SceneBrief, SceneDirection, SceneSpec, ValidationIssue,
    VisualAction,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// Formas de la información y la plantilla que mejor las muestra.
pub const FORMS: &[(&str, &str)] = &[
    ("accion", "solo-reaction"),
    ("numero", "title-infographic"),
    ("mito", "quote-card"),
    ("antes-despues", "scale-compare"),
    ("comparacion", "scale-compare"),
    ("convergen", "title-infographic"),
    ("pasos", "flow-steps"),
    ("cita", "quote-card"),
    ("capitulo", "title-infographic"),
    ("metafora", "prop-focus"),
];

/// Plantilla recomendada por la forma de la información de una acción visual.
pub fn template_for_form(form: &str) -> Option<&'static str> {
    FORMS.iter().find(|(f, _)| *f == form).map(|(_, t)| *t)
}

pub const SUBJECT_MAX: usize = 40;
pub const VERB_MAX: usize = 32;
pub const METAPHOR_MAX: usize = 40;
pub const MUST_SHOW_MAX: usize = 4;
pub const MUST_SHOW_CHARS: usize = 24;
/// Poses del catálogo v1; el resto son poses de acción (v10).
const BASE_POSES: &[&str] = &["front", "side", "peek", "jump", "slump"];
/// Cobertura por debajo de la cual la spec se rechaza (con al menos `MIN_EXPECTED` conceptos).
pub const LOW_COVERAGE: f32 = 0.5;
pub const PARTIAL_COVERAGE: f32 = 0.8;
pub const MIN_EXPECTED: usize = 2;
/// Similitud de rasgos (Jaccard) desde la que se avisa de que una escena casi repite a la anterior.
pub const SIMILARITY_WARN: f32 = 0.75;

// ------------------------------------------------------------------ léxico

#[derive(Deserialize)]
struct RawConcept {
    id: String,
    lemas: Vec<String>,
    cualquiera: Vec<String>,
}

#[derive(Deserialize)]
struct RawGap {
    lemas: Vec<String>,
    texto: String,
}

#[derive(Deserialize)]
struct RawLexicon {
    conceptos: Vec<RawConcept>,
    huecos: Vec<RawGap>,
}

fn lexicon() -> &'static RawLexicon {
    static LEX: OnceLock<RawLexicon> = OnceLock::new();
    LEX.get_or_init(|| {
        serde_json::from_str(asset_str("vocab/semantica.json").expect("falta semantica.json"))
            .expect("semantica.json inválido")
    })
}

fn folded_words(text: &str) -> Vec<String> {
    words_of(text).iter().map(|w| fold(w)).collect()
}

fn has_lemma(words: &[String], lemmas: &[String]) -> bool {
    words.iter().any(|w| {
        lemmas.iter().any(|l| match l.as_str() {
            "salud" => w == "salud" || w.starts_with("saludabl"),
            _ => w.starts_with(l.as_str()),
        })
    })
}

fn tokens(text: &str) -> Vec<String> {
    words_of(text).iter().map(|w| stem(&fold(w))).collect()
}

fn contains_phrase(hay: &[String], needle: &[String]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

/// Lo que el catálogo todavía no puede dibujar y la narración nombra (`catalog_gap`).
pub fn narration_gaps(text: &str) -> Vec<String> {
    let words = folded_words(text);
    let lib = crate::icons::Library::embedded();
    lexicon()
        .huecos
        .iter()
        .filter(|g| has_lemma(&words, &g.lemas))
        // contrato v13: si la biblioteca ya sabe dibujarlo, deja de ser un hueco
        .filter(|g| lib.resolve(&g.texto, None).is_none())
        .map(|g| g.texto.clone())
        .collect()
}

// ------------------------------------------------------------------ acción visual: texto

fn cut(text: &str, max: usize) -> String {
    text.trim()
        .chars()
        .take(max)
        .collect::<String>()
        .trim_end()
        .to_string()
}

fn upper_first(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or_else(String::new, |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// El prompt de la imagen como una sola línea: «Sujeto: verbo. Como: metáfora. Mostrar: a, b.»
pub fn action_prompt(va: &VisualAction) -> String {
    let mut s = String::new();
    match (va.subject.trim(), va.verb.trim()) {
        ("", "") => {}
        (subject, "") => s.push_str(&format!("{}.", upper_first(subject))),
        ("", verb) => s.push_str(&format!("{}.", upper_first(verb))),
        (subject, verb) => s.push_str(&format!("{}: {verb}.", upper_first(subject))),
    }
    if let Some(m) = va
        .metaphor
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        s.push_str(&format!(" Como: {m}."));
    }
    if let Some(f) = va.form.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
        s.push_str(&format!(" Forma: {f}."));
    }
    if let Some(p) = va.place.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        s.push_str(&format!(" Lugar: {p}."));
    }
    if let Some(m) = va
        .moment
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        s.push_str(&format!(" Momento: {m}."));
    }
    let shown: Vec<&str> = va
        .must_show
        .iter()
        .map(|m| m.trim())
        .filter(|m| !m.is_empty())
        .collect();
    if !shown.is_empty() {
        s.push_str(&format!(" Mostrar: {}.", shown.join(", ")));
    }
    s.trim().to_string()
}

const MARKERS: [&str; 5] = ["como:", "forma:", "lugar:", "momento:", "mostrar:"];

/// Inversa de `action_prompt`. Lo que no cabe en el formato se guarda como un único `must_show`
/// libre (degradación definida en §2.1 del diseño). Siempre devuelve `source: user`.
pub fn parse_action_prompt(text: &str) -> VisualAction {
    let text = text.trim();
    let lower = text.to_lowercase();
    let mut found: Vec<(usize, &str)> = MARKERS
        .iter()
        .filter_map(|m| lower.find(m).map(|i| (i, *m)))
        .collect();
    found.sort();
    let head_end = found.first().map_or(text.len(), |(i, _)| *i);
    let head = text[..head_end].trim().trim_end_matches('.').trim();
    let part = |marker: &str| -> Option<String> {
        let at = found.iter().position(|(_, m)| *m == marker)?;
        let from = found[at].0 + marker.len();
        let to = found.get(at + 1).map_or(text.len(), |(i, _)| *i);
        (from <= to).then(|| {
            text[from..to]
                .trim()
                .trim_end_matches('.')
                .trim()
                .to_string()
        })
    };
    let must_show: Vec<String> = part("mostrar:")
        .map(|t| {
            t.split(',')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let (subject, verb) = match head.split_once(':') {
        Some((s, v)) => (s.trim().to_string(), v.trim().to_string()),
        None => (String::new(), head.to_string()),
    };
    let structured = head.contains(':') || !found.is_empty();
    let mut va = if structured {
        VisualAction {
            subject,
            verb,
            metaphor: part("como:").filter(|m| !m.is_empty()),
            form: part("forma:").filter(|m| !m.is_empty()),
            place: part("lugar:").filter(|m| !m.is_empty()),
            moment: part("momento:").filter(|m| !m.is_empty()),
            must_show,
            ..VisualAction::default()
        }
    } else {
        VisualAction {
            must_show: vec![text.to_string()],
            ..VisualAction::default()
        }
    };
    va.source = ActionSource::User;
    clamp_action(&mut va);
    va
}

/// Recorta a los límites del contrato (un modelo de 4B se pasa de largo: Rust corrige sin reintentar).
pub fn clamp_action(va: &mut VisualAction) {
    va.subject = cut(&va.subject, SUBJECT_MAX);
    va.verb = cut(&va.verb, VERB_MAX);
    va.metaphor = va
        .metaphor
        .take()
        .map(|m| cut(&m, METAPHOR_MAX))
        .filter(|m| !m.is_empty());
    va.form = va
        .form
        .take()
        .map(|f| f.trim().to_lowercase())
        .filter(|f| f == "elipsis" || FORMS.iter().any(|(k, _)| k == f));
    for field in [&mut va.place, &mut va.moment] {
        *field = field
            .take()
            .map(|t| cut(&t, METAPHOR_MAX))
            .filter(|t| !t.is_empty());
    }
    va.must_show = va
        .must_show
        .iter()
        .map(|m| {
            // el símbolo fijado por el usuario («balón @ic-ball-football») no cuenta en el límite
            let (label, pin) = split_pin(m);
            let label = cut(label, MUST_SHOW_CHARS);
            match pin {
                Some(id) if !label.is_empty() => format!("{label} @{}", id.trim_start_matches('@')),
                _ => label,
            }
        })
        .filter(|m| !m.is_empty())
        .take(MUST_SHOW_MAX)
        .collect();
}

/// Errores de contenido de la acción (vacíos). Los límites de longitud ya los corrigió `clamp_action`.
pub fn validate_action(va: &VisualAction) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    if va.verb.trim().is_empty() {
        out.push(issue(
            "visual_action_verb",
            "/visual_action/verb",
            "falta el verbo de la acción visual".into(),
            "un infinitivo que resuma lo que ocurre: «prepararse para combatir»",
        ));
    }
    if va.must_show.is_empty() {
        out.push(issue(
            "visual_action_must_show",
            "/visual_action/must_show",
            "must_show debe listar de 1 a 4 elementos que se vean".into(),
            "elementos cortos: «casco militar», «formación»",
        ));
    }
    out
}

// ------------------------------------------------------------------ resolución contra el catálogo

fn names_of(id: &str, label: &str, aliases: &[String]) -> Vec<Vec<String>> {
    std::iter::once(id.replace('-', " "))
        .chain(std::iter::once(label.to_string()))
        .chain(aliases.iter().cloned())
        .map(|n| tokens(&n))
        .filter(|t| !t.is_empty())
        .collect()
}

/// Primer elemento de un concepto que sirve para dibujarlo en este brief: un personaje del reparto
/// si lo hay, si no el primero que no sea personaje.
fn pick_element(brief: &SceneBrief, any: &[String]) -> Option<String> {
    any.iter()
        .find(|a| {
            a.strip_prefix("cast:")
                .is_some_and(|id| brief.cast.iter().any(|c| c.symbol_id == id))
        })
        .or_else(|| any.iter().find(|a| !a.starts_with("cast:")))
        .cloned()
}

/// Vectores de consulta ya calculados (embedding) por texto normalizado. Vacío = solo búsqueda léxica.
pub type QueryVectors = std::collections::HashMap<String, Vec<f32>>;

/// Clave de `QueryVectors`: el texto de la consulta sin el símbolo fijado, en minúsculas.
pub fn query_key(text: &str) -> String {
    split_pin(text).0.trim().to_lowercase()
}

/// Separa la etiqueta de una petición explícita de símbolo o dibujo.
pub fn split_pin(text: &str) -> (&str, Option<&str>) {
    match text.rsplit_once('@') {
        Some((label, "dibujo")) if !label.trim().is_empty() => (label.trim_end(), Some("dibujo")),
        Some((label, id))
            if crate::icons::is_library_id(id)
                && id.len() <= 51
                && id[3..]
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') =>
        {
            (label.trim_end(), Some(id))
        }
        _ => (text, None),
    }
}

/// Estados que cambian la silueta y sufijos usados por sus variantes en la biblioteca.
pub fn physical_state(text: &str) -> Option<(&str, &'static [&'static str])> {
    let states = [
        (
            &["caid", "derribad", "tumbad", "volcad"][..],
            &["fallen", "down"][..],
        ),
        (
            &["rot", "partid", "agrietad"],
            &["broken", "crack", "cracked"],
        ),
        (&["doblad", "torcid", "plegad"], &["bent", "folded", "fold"]),
        (&["invertid", "voltead"], &["flipped", "inverted", "flip"]),
        (&["abiert"], &["open", "opened", "unlock"]),
    ];
    text.split(|c: char| !c.is_alphanumeric()).find_map(|word| {
        let key = fold(&word.to_lowercase());
        let stem = key.trim_end_matches('s').strip_suffix(['a', 'o'])?;
        states
            .iter()
            .find(|(stems, _)| stems.contains(&stem))
            .map(|(_, variants)| (word, *variants))
    })
}

/// Resuelve un `must_show` al elemento del catálogo que lo dibuja (o `None`: hueco del catálogo).
pub fn resolve_element(text: &str, brief: &SceneBrief) -> ResolvedElement {
    resolve_element_with(text, brief, &QueryVectors::new())
}

/// Cómo se resuelve un elemento solicitado (contrato v13): primero el catálogo propio (atuendos, poses,
/// fondos, props y personajes, con sus alias y el léxico), después la biblioteca de símbolos por palabras
/// clave y embedding con umbral. Un símbolo fijado por el usuario (`@ic-nombre`) gana a todo. Solo si
/// nada supera el umbral queda como hueco (`catalog_gap`), con los mejores candidatos como alternativas.
pub fn resolve_element_with(
    text: &str,
    brief: &SceneBrief,
    vecs: &QueryVectors,
) -> ResolvedElement {
    use crate::icons::Library;
    let lib = Library::embedded();
    let (label, pin) = split_pin(text);
    if pin == Some("dibujo") {
        return ResolvedElement {
            text: text.to_string(),
            via: Some("drawing".into()),
            ..ResolvedElement::default()
        };
    }
    if let Some(id) = pin
        && lib.contains(id)
    {
        return ResolvedElement {
            text: text.to_string(),
            kind: Some("prop".into()),
            id: Some(id.into()),
            via: Some("user".into()),
            ..ResolvedElement::default()
        };
    }
    let prop = |id: String, how: &str| ResolvedElement {
        text: text.to_string(),
        kind: Some("prop".into()),
        id: Some(id),
        via: Some("library".into()),
        how: Some(how.into()),
        score: Some(100),
        ..ResolvedElement::default()
    };
    // «a Rosa» es alguien: ningún objeto de nombre parecido la representa.
    if crate::protagonist::is_proper_name(&brief.beat.narration, label) {
        return ResolvedElement {
            text: text.to_string(),
            ..ResolvedElement::default()
        };
    }
    let found = resolve_in_catalog(label, text, brief, Lexicon::WithoutProps);
    let object = crate::objects::find(label, &brief.beat.narration);
    // Un objeto reconocido por su núcleo gana a una pose que solo asoma en la frase.
    if found.kind.is_some()
        // Un color que el símbolo propio no puede mostrar lo decide el ilustrado.
        && !(found.kind.as_deref() == Some("prop")
            && matches!(object, crate::objects::Match::Found(_))
            && crate::objects::plain_words(label)
                .iter()
                .skip(1)
                .any(|w| crate::objects::color_word(w).is_some())
            && AssetCatalog::embedded()
                .symbol(&format!("draw-{}", found.id.as_deref().unwrap_or_default()))
                .is_none())
        && !(found.kind.as_deref() == Some("pose")
            && (matches!(object, crate::objects::Match::Found(_)) || pose_of_a_thing(label)))
    {
        return ResolvedElement {
            via: Some("catalog".into()),
            ..found
        };
    }
    let found = if found.kind.as_deref() == Some("pose") {
        ResolvedElement {
            text: text.to_string(),
            ..ResolvedElement::default()
        }
    } else {
        found
    };
    // El icono de trazo solo vale si la glosa es la frase entera, quitados color, cantidad y tamaño.
    let core = core_phrase(label);
    let qvec = vecs.get(&query_key(text)).map(Vec::as_slice);
    let hits = lib.search(&core, 4, qvec);
    let line = hits
        .iter()
        .find(|hit| {
            hit.via == "lexico"
                && hit.id.starts_with("ic-")
                && hit.score >= crate::icons::LEXICAL_MIN
                && tokens(&hit.matched) == tokens(&core)
        })
        .map(|hit| hit.id.clone());
    // «candado abierto»: el estado físico elige la variante del trazo, si existe.
    let state = physical_state(label).and_then(|(word, states)| {
        let base: Vec<_> = core
            .split_whitespace()
            .filter(|w| *w != fold(&word.to_lowercase()))
            .collect();
        let base = tokens(&base.join(" "));
        let base = lib
            .icons
            .iter()
            .filter(|icon| !crate::objects::is_drawn(&icon.id))
            .find(|icon| icon.es.iter().any(|gloss| tokens(gloss) == base))?
            .prop_id();
        states
            .iter()
            .map(|state| format!("{base}-{state}"))
            .find(|id| lib.contains(id))
    });
    if let Some(id) = state {
        return prop(id, "lexico");
    }
    // Un dibujo propio en color representa exactamente ese objeto y gana al resto.
    if let Some(id) = &line
        && AssetCatalog::embedded()
            .symbol(&format!("draw-{id}"))
            .is_some()
    {
        return prop(id.clone(), "lexico");
    }
    match object {
        crate::objects::Match::Found(id) => return prop(id.to_string(), "lexico"),
        crate::objects::Match::Ambiguous => return found,
        crate::objects::Match::None => {}
    }
    let alternatives = |skip: &str| -> Vec<String> {
        hits.iter()
            .filter(|h| h.id != skip && h.score >= 0.35)
            .take(3)
            .map(|h| h.id.clone())
            .collect()
    };
    let resolved = line.map(|id| (id, "lexico")).or_else(|| {
        lib.resolve(label, qvec)
            .filter(|hit| hit.via == "embedding")
            .map(|hit| (hit.id, "embedding"))
    });
    if let Some((id, how)) = resolved {
        return ResolvedElement {
            alternatives: alternatives(&id),
            ..prop(id, how)
        };
    }
    ResolvedElement {
        alternatives: alternatives(""),
        ..found
    }
}

/// «luz blanca entrando» describe una cosa que entra, no la pose de un personaje.
fn pose_of_a_thing(label: &str) -> bool {
    let words = crate::objects::plain_words(label);
    let Some(head) = words.get(crate::objects::head_index(&words)) else {
        return false;
    };
    words.len() > 1
        && crate::species::species_of(head, "").is_none()
        && crate::icons::Library::embedded()
            .search(head, 1, None)
            .first()
            .is_some_and(|hit| {
                hit.score >= crate::icons::LEXICAL_MIN && tokens(&hit.matched) == tokens(head)
            })
}

/// La frase sin determinantes, cantidades, colores ni adjetivos de tamaño.
fn core_phrase(label: &str) -> String {
    let words = crate::objects::plain_words(label);
    let head = crate::objects::head_index(&words);
    words[head.min(words.len())..]
        .iter()
        .enumerate()
        .filter(|(i, word)| {
            *i == 0
                || (crate::objects::color_word(word).is_none()
                    && crate::objects::size_word(word).is_none())
        })
        .map(|(_, word)| word.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// El léxico de la narración asocia palabras a conceptos; no sirve para decidir qué objeto se pidió.
#[derive(Clone, Copy, PartialEq)]
enum Lexicon {
    All,
    WithoutProps,
}

fn resolve_in_catalog(
    label: &str,
    original: &str,
    brief: &SceneBrief,
    scope: Lexicon,
) -> ResolvedElement {
    let cat = AssetCatalog::embedded();
    let toks = tokens(label);
    let words = folded_words(label);
    // Un prop o un personaje deben ser el núcleo de lo pedido, no una palabra cualquiera.
    let headed =
        &toks[crate::objects::head_index(&crate::objects::plain_words(label)).min(toks.len())..];
    let done = |kind: &str, id: &str| ResolvedElement {
        text: original.to_string(),
        kind: Some(kind.into()),
        id: Some(id.into()),
        ..ResolvedElement::default()
    };
    for (id, def) in &cat.outfits {
        if names_of(id, &def.label, &def.aliases)
            .iter()
            .any(|n| contains_phrase(&toks, n))
        {
            return done("outfit", id);
        }
    }
    let mut best_pose = None;
    for (id, def) in &cat.pose_defs {
        let own = if BASE_POSES.contains(&id.as_str()) {
            ""
        } else {
            id.as_str()
        };
        let mut names = names_of(own, "", &def.aliases);
        names.retain(|n| !n.is_empty());
        if !BASE_POSES.contains(&id.as_str()) {
            for term in names {
                if contains_phrase(&toks, &term)
                    && best_pose.is_none_or(|(len, _)| term.len() > len)
                {
                    best_pose = Some((term.len(), id.as_str()));
                }
            }
        }
    }
    if let Some((_, id)) = best_pose {
        return done("pose", id);
    }
    // La hora y el tiempo no desplazan a un lugar («la playa de noche» es la playa): sus fondos
    // solo valen si la frase no nombra otro, y el más concreto va primero.
    const MOMENTS: [&str; 4] = ["noche-estrellada", "noche", "amanecer", "lluvia"];
    let places = cat
        .backdrops
        .iter()
        .filter(|(id, _)| !MOMENTS.contains(&id.as_str()));
    let moments = MOMENTS
        .iter()
        .filter_map(|m| cat.backdrops.get_key_value(*m));
    for (id, def) in places.chain(moments) {
        if names_of(id, &def.label, &def.aliases)
            .iter()
            .any(|n| contains_phrase(&toks, n))
        {
            return done("bg", id);
        }
    }
    for (id, def) in &cat.props {
        if names_of(id, &def.label, &def.aliases)
            .iter()
            .any(|n| headed.starts_with(n))
        {
            return done("prop", id);
        }
    }
    for (id, def) in &cat.cast {
        let named = brief
            .cast
            .iter()
            .filter(|c| c.symbol_id == *id)
            .flat_map(|c| tokens(&c.name))
            .collect::<Vec<_>>();
        if (names_of(id, &def.label, &[])
            .iter()
            .any(|n| headed.starts_with(n)))
            || (!named.is_empty() && contains_phrase(&toks, &named))
        {
            return done("cast", id);
        }
    }
    for concept in &lexicon().conceptos {
        let lemas: Vec<String> = concept.lemas.clone();
        if has_lemma(&words, &lemas)
            && let Some(el) = pick_element(brief, &concept.cualquiera)
            && let Some((kind, id)) = el.split_once(':')
            && (scope == Lexicon::All || kind != "prop")
        {
            return done(kind, id);
        }
    }
    ResolvedElement {
        text: original.to_string(),
        ..ResolvedElement::default()
    }
}

/// Deja la acción canónica: recortada, sin `prompt` de entrada y con `resolved` recalculado.
pub fn finish_action(va: &mut VisualAction, brief: &SceneBrief) {
    finish_action_with(va, brief, &QueryVectors::new());
}

/// Igual que `finish_action`, con los vectores de consulta que el que llama haya podido calcular.
pub fn finish_action_with(va: &mut VisualAction, brief: &SceneBrief, vecs: &QueryVectors) {
    clamp_action(va);
    va.prompt = None;
    va.resolved = va
        .must_show
        .iter()
        .map(|m| resolve_element_with(m, brief, vecs))
        .collect();
    if let Some(place) = va.place.as_deref() {
        let resolved = resolve_element_with(place, brief, vecs);
        if resolved.kind.as_deref() == Some("bg") {
            va.resolved.push(resolved);
        }
    }
}

/// Prompt de la imagen de una dirección (la línea que ve y edita el usuario).
pub fn image_prompt(d: &SceneDirection) -> Option<String> {
    d.visual_action
        .as_ref()
        .map(action_prompt)
        .filter(|p| !p.is_empty())
}

/// Rellena `action`, `focal_point` y `composition` en la respuesta del director si faltan: Rust los
/// deriva de `visual_action` y del reparto (la salida del modelo es más corta).
pub fn fill_derived_fields(raw: &mut Value) {
    crate::subject_class::absorb(raw);
    let Some(obj) = raw.as_object_mut() else {
        return;
    };
    let Some(va) = obj
        .get("visual_action")
        .and_then(|v| serde_json::from_value::<VisualAction>(v.clone()).ok())
    else {
        return;
    };
    let mut va = va;
    clamp_action(&mut va);
    if !obj.contains_key("action") {
        // Sin lugar ni momento: «interior del cuerpo» no debe leerse como un personaje nombrado.
        let mut brief_va = va.clone();
        brief_va.place = None;
        brief_va.moment = None;
        obj.insert("action".into(), json!(cut(&action_prompt(&brief_va), 160)));
    }
    if !obj.contains_key("focal_point") {
        let focal = va
            .must_show
            .first()
            .cloned()
            .unwrap_or_else(|| va.subject.clone());
        obj.insert("focal_point".into(), json!(focal));
    }
    if !obj.contains_key("composition") {
        let size = |s: &str| match s {
            "large" => "grande",
            "small" => "pequeño",
            _ => "mediano",
        };
        let parts: Vec<String> = obj
            .get("cast")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|c| {
                Some(format!(
                    "{} {}",
                    c.get("who")?.as_str()?,
                    size(c.get("size").and_then(Value::as_str).unwrap_or("medium"))
                ))
            })
            .collect();
        obj.insert(
            "composition".into(),
            json!(if parts.is_empty() {
                "sin personajes".to_string()
            } else {
                cut(&parts.join(", "), 160)
            }),
        );
    }
}

// ------------------------------------------------------------------ expectativas y cobertura

/// Algo que un espectador debería ver: basta uno de los elementos (`kind:id`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expectation {
    pub label: String,
    pub any: Vec<String>,
    /// Dura: la imagen no puede omitirla (la dirección la pidió, o es un personaje u objeto). Las
    /// poses y atuendos que solo deduce el léxico de la narración son orientativas: el actor puede
    /// no estar en el reparto de este plano.
    pub hard: bool,
}

fn narration_words(brief: &SceneBrief) -> Vec<String> {
    folded_words(&format!("{} {}", brief.beat.narration, brief.beat.concept))
}

/// El fotograma elegido deja parte de la acción a la narración.
pub fn uses_visual_ellipsis(direction: Option<&SceneDirection>) -> bool {
    direction
        .and_then(|d| d.visual_action.as_ref())
        .and_then(|a| a.form.as_deref())
        == Some("elipsis")
}

/// Conceptos esperados: los del léxico que la narración nombra más los `must_show` resueltos.
pub fn expectations(brief: &SceneBrief, direction: Option<&SceneDirection>) -> Vec<Expectation> {
    let words = narration_words(brief);
    let mut out: Vec<Expectation> = Vec::new();
    let mut push = |e: Expectation| match out.iter_mut().find(|o| o.any == e.any) {
        Some(existing) => existing.hard |= e.hard,
        None => out.push(e),
    };
    for c in &lexicon().conceptos {
        if !uses_visual_ellipsis(direction) && has_lemma(&words, &c.lemas) {
            push(Expectation {
                label: c.id.clone(),
                // Solo lo que la dirección pidió es duro: un léxico a mano da falsos positivos.
                hard: false,
                any: c.cualquiera.clone(),
            });
        }
    }
    if let Some(va) = direction.and_then(|d| d.visual_action.as_ref()) {
        for r in &va.resolved {
            if let (Some(k), Some(i)) = (&r.kind, &r.id) {
                push(Expectation {
                    label: r.text.clone(),
                    any: vec![format!("{k}:{i}")],
                    hard: true,
                });
            }
        }
    }
    out
}

/// Los otros dibujos de la biblioteca con la misma glosa principal: el ilustrado y el de trazo.
fn twins(id: &str) -> Vec<String> {
    let lib = crate::icons::Library::embedded();
    let Some(label) = lib.label(id).filter(|_| crate::icons::is_library_id(id)) else {
        return Vec::new();
    };
    lib.icons
        .iter()
        .filter(|icon| icon.es.first().is_some_and(|first| first == label))
        .map(crate::icons::LibIcon::prop_id)
        .filter(|other| other != id)
        .collect()
}

/// Evidencia que una spec puede mostrar: `cast:`, `pose:`, `outfit:`, `prop:` y `template:`.
pub fn spec_evidence(spec: &SceneSpec) -> BTreeSet<String> {
    let mut ev = BTreeSet::new();
    for p in &spec.props {
        for twin in twins(&p.id) {
            ev.insert(format!("prop:{twin}"));
        }
    }
    for c in &spec.cast {
        ev.insert(format!("cast:{}", c.id));
        ev.insert(format!("pose:{}", c.pose));
        if c.pose == "senala-arriba" {
            ev.insert("pose:senala".into());
            ev.insert("pose:levanta-mano".into());
        }
        if let Some(o) = &c.outfit {
            ev.insert(format!("outfit:{o}"));
        }
    }
    for p in &spec.props {
        ev.insert(format!("prop:{}", p.id));
    }
    if let Some(scene) = &spec.bg.scene {
        ev.insert(format!("bg:{scene}"));
    }
    ev.insert(format!(
        "template:{}",
        serde_json::to_value(spec.template)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default()
    ));
    ev
}

#[derive(Clone, Debug)]
pub struct Coverage {
    pub expected: Vec<Expectation>,
    pub missing: Vec<Expectation>,
}

impl Coverage {
    /// Cobertura de lo que la imagen no puede omitir (1,0 si no hay nada duro que esperar).
    pub fn hard_ratio(&self) -> (usize, f32) {
        let total = self.expected.iter().filter(|e| e.hard).count();
        let missing = self.missing.iter().filter(|e| e.hard).count();
        (
            total,
            if total == 0 {
                1.0
            } else {
                (total - missing) as f32 / total as f32
            },
        )
    }

    pub fn ratio(&self) -> f32 {
        if self.expected.is_empty() {
            1.0
        } else {
            (self.expected.len() - self.missing.len()) as f32 / self.expected.len() as f32
        }
    }
}

pub fn coverage(
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
    spec: &SceneSpec,
) -> Coverage {
    let ev = spec_evidence(spec);
    let expected = expectations(brief, direction);
    let missing = expected
        .iter()
        .filter(|e| !e.any.iter().any(|a| ev.contains(a)))
        .cloned()
        .collect();
    Coverage { expected, missing }
}

// ------------------------------------------------------------------ imposición de Rust

const PLURAL_WORDS: &[&str] = &[
    "dos",
    "par",
    "ambos",
    "ambas",
    "varias",
    "varios",
    "todas",
    "todos",
    "grupo",
    "ejercito",
    "tropa",
    "formacion",
    "soldados",
    "celulas",
    "defensas",
];

fn is_action_pose(id: &str) -> bool {
    !BASE_POSES.contains(&id)
}

/// Qué personajes de la spec reciben el atuendo y la pose: los que el sujeto nombra, o todos si la
/// acción es colectiva o no nombra a nadie.
fn targets(spec: &Value, va: &VisualAction) -> Vec<usize> {
    let cast = spec["cast"].as_array().cloned().unwrap_or_default();
    let text = format!("{} {} {}", va.subject, va.verb, va.must_show.join(" "));
    let words = folded_words(&text);
    if words.iter().any(|w| PLURAL_WORDS.contains(&w.as_str())) {
        return (0..cast.len()).collect();
    }
    let named: Vec<usize> = cast
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c["id"]
                .as_str()
                .is_some_and(|id| words.iter().any(|w| w.starts_with(&fold(id))))
        })
        .map(|(i, _)| i)
        .collect();
    if named.is_empty() {
        (0..cast.len()).collect()
    } else {
        named
    }
}

/// Fondo ambiental: el de la dirección (`lugar` o `must_show`) y, si no hay, el del lugar estable de
/// la memoria de la historia (continuidad entre escenas). Un fondo inválido del autor se corrige.
fn impose_backdrop(
    spec: &mut Value,
    brief: &SceneBrief,
    wanted: &[(String, String)],
) -> Vec<ValidationIssue> {
    let cat = AssetCatalog::embedded();
    let current = spec["bg"]["scene"].as_str().map(String::from);
    match &current {
        Some(c) if !cat.backdrops.contains_key(c) => {
            let r = resolve_element(c, brief);
            spec["bg"]["scene"] = if r.kind.as_deref() == Some("bg") {
                json!(r.id)
            } else {
                Value::Null
            };
        }
        None => spec["bg"]["scene"] = Value::Null,
        _ => {}
    }
    if !spec["bg"]["scene"].is_null() {
        return Vec::new();
    }
    // La memoria fija el lugar de la historia, pero solo se impone a una escena cuyos personajes
    // pertenecen a ese lugar (contrato v12): un sabio abriendo un libro no va dentro del cuerpo.
    let cast_ids: Vec<String> = spec["cast"]
        .as_array()
        .map(|c| {
            c.iter()
                .filter_map(|m| m["id"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let from_setting = brief
        .setting
        .as_ref()
        .and_then(|g| {
            let r = resolve_element(&g.backdrop, brief);
            (r.kind.as_deref() == Some("bg")).then_some(r.id).flatten()
        })
        .filter(|id| {
            cat.backdrops
                .get(id)
                .is_some_and(|b| b.native_cast.iter().any(|n| cast_ids.contains(n)))
        });
    // Orden: lo que pidió la dirección, el lugar que nombra la narración y, al final, el lugar estable
    // de la historia (continuidad). Un lugar explícito de la narración gana a la memoria.
    let from_narration = expectations(brief, None)
        .iter()
        .flat_map(|e| e.any.iter())
        .find_map(|a| a.strip_prefix("bg:").map(String::from));
    let id = wanted
        .iter()
        .find(|(k, _)| k == "bg")
        .map(|(_, i)| i.clone())
        .or(from_narration)
        .or(from_setting);
    let Some(id) = id else {
        return Vec::new();
    };
    spec["bg"]["scene"] = json!(id);
    vec![issue(
        "visual_imposed",
        "/bg/scene",
        format!("Rust puso el fondo «{id}» por el lugar de la acción o de la historia"),
        "el lugar lo pide",
    )]
}

/// Cámara según el plano de la acción visual y variando respecto de la escena anterior. Solo
/// sustituye el movimiento por defecto del modelo (ninguno o empuje suave).
pub fn impose_camera(spec: &mut Value, direction: &SceneDirection, previous: Option<&SceneSpec>) {
    use ferimenty_domain::ShotSize;
    let shot = direction.visual_action.as_ref().and_then(|v| v.shot);
    let current = spec["camera"]["move"].as_str().unwrap_or("none");
    if !matches!(current, "none" | "push-in") {
        return;
    }
    let candidates: &[&str] = match shot {
        Some(ShotSize::General) => &["pull-out", "pan-left", "pan-right"],
        Some(ShotSize::Detalle) => &["push-in", "drift-down"],
        _ => &["push-in", "drift-up", "pan-right"],
    };
    let before = previous
        .and_then(|p| serde_json::to_value(p.camera.movement).ok())
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default();
    if let Some(m) = candidates.iter().find(|m| **m != before) {
        spec["camera"]["move"] = json!(m);
        spec["camera"]["amount"] = json!(1);
    }
}

/// El modelo a veces escribe `outfit` como objeto o con un nombre libre («military helmet»): lo
/// resuelve contra el catálogo o lo quita avisando del hueco, antes de validar.
fn sanitize_outfits(spec: &mut Value, brief: &SceneBrief) -> Vec<ValidationIssue> {
    let mut notes = Vec::new();
    let Some(cast) = spec["cast"].as_array_mut() else {
        return notes;
    };
    for (i, member) in cast.iter_mut().enumerate() {
        let Some(raw) = member.get("outfit").filter(|o| !o.is_null()).cloned() else {
            continue;
        };
        let known = raw
            .as_str()
            .filter(|id| AssetCatalog::embedded().outfits.contains_key(*id))
            .map(String::from);
        let fixed = known.or_else(|| {
            let text = raw.as_str().map_or_else(|| raw.to_string(), String::from);
            let r = resolve_element(&text, brief);
            (r.kind.as_deref() == Some("outfit")).then(|| r.id.unwrap_or_default())
        });
        match fixed {
            Some(id) => member["outfit"] = json!(id),
            None => {
                member["outfit"] = Value::Null;
                notes.push(catalog_gap(&format!("atuendo en /cast/{i}")));
            }
        }
    }
    notes
}

/// Aplica a la spec (JSON del autor) los atuendos y las poses de acción que la acción visual y la
/// narración piden y el modelo no puso. Devuelve una nota por cambio (aviso `visual_imposed`).
pub fn impose_visual_action(
    spec: &mut Value,
    brief: &SceneBrief,
    direction: &SceneDirection,
) -> Vec<ValidationIssue> {
    let mut notes = Vec::new();
    let default_va = VisualAction::default();
    let va = direction.visual_action.as_ref().unwrap_or(&default_va);
    notes.extend(sanitize_outfits(spec, brief));
    // Solo lo que la dirección pidió: lo que el léxico deduce de la narración puede referirse a un
    // personaje que no está en este plano (p. ej. «el sabio se tapa los oídos» con otro reparto).
    let wanted: Vec<(String, String)> = va
        .resolved
        .iter()
        .filter_map(|r| Some((r.kind.clone()?, r.id.clone()?)))
        .filter(|(k, _)| k == "outfit" || k == "pose" || k == "bg")
        .collect();
    notes.extend(impose_backdrop(spec, brief, &wanted));
    let idx = targets(spec, va);
    for (kind, id) in wanted.iter().filter(|(k, _)| k != "bg") {
        for &i in &idx {
            let Some(member) = spec["cast"].get_mut(i) else {
                continue;
            };
            let who = member["id"].as_str().unwrap_or("?").to_string();
            let has = |m: &Value| {
                let v = &m[if kind == "outfit" { "outfit" } else { "pose" }];
                if kind == "outfit" {
                    v.as_str().is_some()
                } else {
                    v.as_str().is_some_and(is_action_pose)
                }
            };
            if has(member) {
                continue;
            }
            if kind == "outfit" {
                member["outfit"] = json!(id);
            } else {
                member["pose"] = json!(id);
            }
            notes.push(issue(
                "visual_imposed",
                &format!(
                    "/cast/{i}/{}",
                    if kind == "outfit" { "outfit" } else { "pose" }
                ),
                format!(
                    "el autor no puso {kind} «{id}» a {who}; Rust lo aplicó por la acción visual"
                ),
                "la acción visual y la narración lo piden",
            ));
        }
    }
    notes
}

// ------------------------------------------------------------------ cobertura dibujable (contrato v13)

/// Una cosa dibujable que la narración o la acción visual piden y la spec todavía no muestra.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingDrawable {
    /// Palabra o texto de lo que se pide («balón»).
    pub label: String,
    /// `prop:<id>` del catálogo propio o de la biblioteca (`prop:ic-...`).
    pub element: String,
    /// `accion` (lo pidió el director) o `narracion` (la palabra está en el texto del beat).
    pub origin: &'static str,
}

/// Máximo de sustantivos de la narración que se exigen dibujados en una escena.
pub const MAX_NOUN_EXPECTATIONS: usize = 3;
const MIN_NOUN_LEN: usize = 4;

/// Ideas y medidas: dichas suelen ser una locución («al mismo tiempo», «de camino», «por amor»). No
/// exigen un objeto por sí solas; si hace falta uno, lo propone la dirección.
const ABSTRACT: &[&str] = &[
    "tiempo", "momento", "hora", "horas", "minuto", "minutos", "segundo", "segundos", "idea",
    "ideas", "amor", "muerte", "vida", "paz", "suerte", "peligro", "salud", "miedo", "sueño",
    "futuro", "pasado", "mundo", "camino", "prisa", "medio", "punto", "cuidado", "ganas", "aire",
];

/// ¿Es una idea o una medida, que nadie dibuja porque se la nombre?
pub fn is_abstract(word: &str) -> bool {
    ABSTRACT.contains(&word)
}

fn explicitly_absent(words: &[String], index: usize) -> bool {
    let mut preceding = words[..index].iter().rev().map(String::as_str);
    let before = preceding.next();
    let cue = match before {
        Some("el" | "la" | "los" | "las" | "un" | "una" | "unos" | "unas") => preceding.next(),
        other => other,
    };
    match cue {
        Some("sin" | "ningún" | "ningun" | "ninguno" | "ninguna") => true,
        Some("hay" | "tiene" | "llevaba") => preceding.next() == Some("no"),
        Some("usar" | "necesitar") => preceding.next() == Some("sin"),
        _ => false,
    }
}

/// Sustantivos de la narración que el programa sabe dibujar como prop (catálogo propio o biblioteca),
/// en orden de aparición y sin repetir símbolo. Solo coincidencias léxicas de una palabra: no se usa
/// el embedding para decidir qué exige la narración.
pub fn narration_nouns(brief: &SceneBrief) -> Vec<(String, String)> {
    use crate::icons::Library;
    let lib = Library::embedded();
    let mut out: Vec<(String, String)> = Vec::new();
    let words = words_of(&brief.beat.narration.to_lowercase().replace("wi-fi", "wifi"));
    let mut taken = 0;
    for (index, word) in words.iter().enumerate() {
        if index < taken || crate::objects::used_as_verb(&words, index) {
            continue;
        }
        if let Some((length, id)) = crate::objects::compound_at(&words, index)
            && out.len() < MAX_NOUN_EXPECTATIONS
            && !explicitly_absent(&words, index)
        {
            taken = index + length;
            let element = format!("prop:{id}");
            if !out.iter().any(|(_, o)| *o == element) {
                out.push((words[index..taken].join(" "), element));
            }
            continue;
        }
        // El léxico asocia miedo con fantasma e izquierda con flecha. En una
        // reacción son indicaciones de expresión y orientación, no objetos.
        if !brief.cast.is_empty()
            && (word == "miedo"
                || (matches!(word.as_str(), "izquierda" | "derecha")
                    && words[index.saturating_sub(6)..index].iter().any(|w| {
                        matches!(
                            w.as_str(),
                            "gira"
                                | "giró"
                                | "giro"
                                | "mira"
                                | "miró"
                                | "miro"
                                | "camina"
                                | "corre"
                                | "perfil"
                                | "voltea"
                        )
                    })))
        {
            continue;
        }
        // «sobre la mesa» sitúa; no pide un sobre.
        if word == "sobre"
            && words.get(index + 1).is_some_and(|w| {
                matches!(
                    w.as_str(),
                    "el" | "la" | "los" | "las" | "un" | "una" | "su"
                )
            })
        {
            continue;
        }
        if word.chars().count() < MIN_NOUN_LEN
            || ABSTRACT.contains(&word.as_str())
            // «a Rosa» es alguien, no una rosa.
            || crate::protagonist::is_proper_name(&brief.beat.narration, word)
            || out.len() >= MAX_NOUN_EXPECTATIONS
            || explicitly_absent(&words, index)
        {
            continue;
        }
        // «Lleno de monedas»: se pide el dibujo de contenido, no otro parecido.
        if index >= 2
            && words[index - 1] == "de"
            && words[index - 2].starts_with("llen")
            && let Some(id) = crate::objects::content_of(word)
        {
            out.push((word.clone(), format!("prop:{id}")));
            continue;
        }
        let r = resolve_in_catalog(word, word, brief, Lexicon::All);
        let element = match (r.kind.as_deref(), r.id.as_deref()) {
            (Some("prop"), Some(id)) => Some(format!("prop:{id}")),
            (Some(_), _) => None,
            _ => lib
                .search(word, 1, None)
                .into_iter()
                .next()
                .filter(|h| h.score >= crate::icons::LEXICAL_MIN)
                .map(|h| format!("prop:{}", h.id)),
        };
        if let Some(e) = element
            && !out.iter().any(|(_, o)| *o == e)
        {
            out.push((word.clone(), e));
        }
    }
    out
}

/// Recupera entidades por nombre literal para un plano informativo. Las palabras de apoyo y
/// los alias amplios de búsqueda carecen de peso para decidir los objetos que van a dibujarse.
pub fn informative_nouns(brief: &SceneBrief) -> Vec<(String, String)> {
    let lib = crate::icons::Library::embedded();
    let words = words_of(&brief.beat.narration.to_lowercase().replace("wi-fi", "wifi"));
    let mut counts: Vec<(String, String, usize)> = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let found = (1..=(words.len() - index).min(3)).rev().find_map(|width| {
            let label = words[index..index + width].join(" ");
            if label.chars().count() < MIN_NOUN_LEN || ABSTRACT.contains(&label.as_str()) {
                return None;
            }
            let id = (width == 1)
                .then(|| resolve_in_catalog(&label, &label, brief, Lexicon::All))
                .and_then(|resolved| {
                    (resolved.kind.as_deref() == Some("prop"))
                        .then_some(resolved.id)
                        .flatten()
                })
                .or_else(|| lib.literal_id(&label))?;
            Some((width, label, id))
        });
        if let Some((width, label, id)) = found {
            if !explicitly_absent(&words, index) {
                if let Some((_, _, count)) = counts.iter_mut().find(|(_, prop, _)| *prop == id) {
                    *count += 1;
                } else {
                    counts.push((label, id, 1));
                }
            }
            index += width;
        } else {
            index += 1;
        }
    }
    counts.sort_by_key(|(_, _, count)| std::cmp::Reverse(*count));
    counts
        .into_iter()
        .map(|(label, id, _)| (label, id))
        .collect()
}

/// Lo dibujable que falta en la spec: los props que pidió la acción visual (ya resueltos) y los
/// sustantivos dibujables de la narración. Vacío si la plantilla no admite props.
pub fn missing_drawables(
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
    spec: &SceneSpec,
) -> Vec<MissingDrawable> {
    if AssetCatalog::embedded().template(spec.template).props_max == 0 {
        return Vec::new();
    }
    let ev = spec_evidence(spec);
    let mut wanted: Vec<MissingDrawable> = Vec::new();
    if let Some(va) = direction.and_then(|d| d.visual_action.as_ref()) {
        for r in &va.resolved {
            if let (Some("prop"), Some(id)) = (r.kind.as_deref(), r.id.as_deref()) {
                wanted.push(MissingDrawable {
                    label: split_pin(&r.text).0.to_string(),
                    element: format!("prop:{id}"),
                    origin: "accion",
                });
            }
        }
    }
    if direction
        .and_then(|d| d.visual_action.as_ref())
        .is_none_or(|a| a.form.is_none())
    {
        for (word, element) in narration_nouns(brief) {
            if !wanted.iter().any(|w| w.element == element) {
                wanted.push(MissingDrawable {
                    label: word,
                    element,
                    origin: "narracion",
                });
            }
        }
    }
    wanted.retain(|w| !ev.contains(&w.element));
    wanted
}

/// Mensaje corto y accionable para el reintento del autor: «falta: reloj (prop reloj), balón (prop ic-...)».
pub fn coverage_hint(missing: &[MissingDrawable]) -> String {
    format!(
        "falta: {}",
        missing
            .iter()
            .map(|m| format!(
                "{} (prop {})",
                m.label,
                m.element.trim_start_matches("prop:")
            ))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Compone lo que falta de forma determinista: cada prop va a un slot libre de la plantilla; si no
/// quedan, la acción visual sustituye a un prop que nadie pidió. Devuelve una nota por cambio
/// (`coverage_imposed`) y un aviso `coverage_dropped` por lo que no cupo. Opera sobre el JSON de la
/// spec antes de validar.
pub fn impose_missing_props(spec: &mut Value, missing: &[MissingDrawable]) -> Vec<ValidationIssue> {
    let cat = AssetCatalog::embedded();
    let mut notes = Vec::new();
    let Some(template) = spec["template"].as_str().and_then(|t| cat.templates.get(t)) else {
        return notes;
    };
    let layout = if spec["aspect"].as_str() == Some("16:9") {
        &template.h
    } else {
        &template.v
    };
    let wanted: BTreeSet<&str> = missing
        .iter()
        .filter_map(|m| m.element.strip_prefix("prop:"))
        .collect();
    for m in missing {
        let Some(id) = m.element.strip_prefix("prop:") else {
            continue;
        };
        let used: BTreeSet<String> = spec["cast"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(spec["props"].as_array().into_iter().flatten())
            .filter_map(|e| e["slot"].as_str().map(String::from))
            .collect();
        let props = spec["props"].as_array().cloned().unwrap_or_default();
        if props.iter().any(|p| p["id"].as_str() == Some(id)) {
            continue;
        }
        let free = layout.props.keys().find(|k| !used.contains(*k)).cloned();
        match free {
            Some(slot) if props.len() < template.props_max => {
                if !spec["props"].is_array() {
                    spec["props"] = json!([]);
                }
                if let Some(list) = spec["props"].as_array_mut() {
                    list.push(json!({"id": id, "slot": slot}));
                }
                notes.push(issue(
                    "coverage_imposed",
                    "/props",
                    format!(
                        "Rust añadió «{}» (prop {id}): la narración lo pide y la spec no lo mostraba",
                        m.label
                    ),
                    "composición determinista por falta de cobertura",
                ));
            }
            _ => {
                let victim = props
                    .iter()
                    .position(|p| p["id"].as_str().is_some_and(|i| !wanted.contains(i)));
                match victim {
                    Some(i) if m.origin == "accion" => {
                        let slot = props[i]["slot"].clone();
                        let old = props[i]["id"].as_str().unwrap_or("?").to_string();
                        spec["props"][i] = json!({"id": id, "slot": slot});
                        notes.push(issue(
                            "coverage_imposed",
                            &format!("/props/{i}"),
                            format!(
                                "Rust cambió el prop «{old}» por «{}» (prop {id}) que pide la acción visual",
                                m.label
                            ),
                            "composición determinista por falta de cobertura",
                        ));
                    }
                    _ => notes.push(issue(
                        "coverage_dropped",
                        "/props",
                        format!(
                            "«{}» (prop {id}) no cupo en la plantilla (sin slots libres)",
                            m.label
                        ),
                        "quitar otro objeto o usar otra plantilla",
                    )),
                }
            }
        }
    }
    notes
}

// ------------------------------------------------------------------ comprobaciones de la spec

#[derive(Default, Debug)]
pub struct VisualFindings {
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
}

fn features(spec: &SceneSpec) -> BTreeSet<String> {
    let mut f = spec_evidence(spec);
    for c in &spec.cast {
        f.insert(format!(
            "figura:{}:{}:{}",
            c.id,
            c.pose,
            c.outfit.as_deref().unwrap_or("-")
        ));
    }
    f
}

/// Similitud de rasgos (Jaccard) entre dos escenas.
pub fn similarity(a: &SceneSpec, b: &SceneSpec) -> f32 {
    let (fa, fb) = (features(a), features(b));
    let union = fa.union(&fb).count();
    if union == 0 {
        return 0.0;
    }
    fa.intersection(&fb).count() as f32 / union as f32
}

fn signature(spec: &SceneSpec) -> String {
    let cast: Vec<String> = spec
        .cast
        .iter()
        .map(|c| format!("{}/{}/{}", c.id, c.pose, c.outfit.as_deref().unwrap_or("-")))
        .collect();
    let props: Vec<&str> = spec.props.iter().map(|p| p.id.as_str()).collect();
    format!(
        "{:?}|{}|{}|{}",
        spec.template,
        cast.join(","),
        props.join(","),
        spec.bg.token
    )
}

/// Cobertura, `action_not_shown`, `catalog_gap` y no repetición de una spec ya válida.
pub fn check_visual(
    brief: &SceneBrief,
    direction: &SceneDirection,
    spec: &SceneSpec,
    previous: Option<&SceneSpec>,
) -> VisualFindings {
    let mut out = VisualFindings::default();
    let cov = coverage(brief, Some(direction), spec);
    let ratio = cov.ratio();
    let missing: Vec<String> = cov
        .missing
        .iter()
        .map(|e| format!("{} ({})", e.label, e.any.join(" o ")))
        .collect();
    let (hard_total, hard_ratio) = cov.hard_ratio();
    if hard_total >= MIN_EXPECTED && hard_ratio < LOW_COVERAGE {
        out.errors.push(issue(
            "low_coverage",
            "/",
            format!(
                "la spec muestra {} de {} cosas que la narración pide; faltan: {}",
                hard_total - cov.missing.iter().filter(|e| e.hard).count(),
                hard_total,
                missing.join("; ")
            ),
            "añade personajes, atuendos, poses o props del catálogo que representen lo que falta",
        ));
    } else if cov.expected.len() >= 2 && ratio < PARTIAL_COVERAGE {
        out.warnings.push(issue(
            "coverage_partial",
            "/",
            format!(
                "cobertura {:.0} %: faltan {}",
                ratio * 100.0,
                missing.join("; ")
            ),
            "revisa si la imagen refleja la narración",
        ));
    }
    let all_base = !spec.cast.is_empty() && spec.cast.iter().all(|c| !is_action_pose(&c.pose));
    if all_base
        && let Some(pose) = cov
            .missing
            .iter()
            .flat_map(|e| e.any.iter())
            .find_map(|a| a.strip_prefix("pose:"))
    {
        out.warnings.push(issue(
            "action_not_shown",
            "/cast",
            format!("la narración pide una acción y todos los personajes están en pose base; pose sugerida «{pose}»"),
            "usa una pose de acción del catálogo",
        ));
    }
    let mut gaps = BTreeSet::new();
    if !uses_visual_ellipsis(Some(direction)) {
        gaps.extend(narration_gaps(&format!(
            "{} {}",
            brief.beat.narration, brief.beat.concept
        )));
    }
    if let Some(va) = &direction.visual_action {
        gaps.extend(
            va.resolved
                .iter()
                .filter(|r| r.kind.is_none() && r.via.as_deref() != Some("drawing"))
                .map(|r| r.text.clone()),
        );
    }
    for g in gaps {
        out.warnings.push(catalog_gap(&g));
    }
    if let Some(prev) = previous {
        if signature(prev) == signature(spec) {
            out.warnings.push(issue(
                "repeats_previous",
                "/",
                "esta escena es igual a la anterior (misma plantilla, personajes, poses y props)"
                    .into(),
                "cambia pose, atuendo o fondo",
            ));
        } else if similarity(prev, spec) >= SIMILARITY_WARN {
            out.warnings.push(issue(
                "too_similar",
                "/",
                format!(
                    "esta escena se parece un {:.0} % a la anterior",
                    similarity(prev, spec) * 100.0
                ),
                "cambia pose, atuendo o fondo",
            ));
        }
    }
    out
}

/// Aviso de un elemento que el catálogo no puede dibujar todavía.
pub fn catalog_gap(what: &str) -> ValidationIssue {
    issue(
        "catalog_gap",
        "/",
        format!("«{what}» no se puede dibujar todavía con el catálogo"),
        "se muestra sin ese elemento; queda anotado para ampliar el catálogo",
    )
}
