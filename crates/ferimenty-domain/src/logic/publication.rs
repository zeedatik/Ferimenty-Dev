//! Kit de publicación de un video terminado: título, hashtags y portada. Reglas puras: los límites de cada
//! red, cuántos hashtags caben en todas y cómo se valida lo que propone la IA.
//!
//! Los límites de las redes cambian seguido y las fuentes a veces se contradicen, por eso cada fila lleva
//! la fecha de la última revisión y su fuente. Para ajustar una cifra basta editar `NETWORKS`.

use crate::{ValidationIssue, ValidationReport};
use serde::{Deserialize, Serialize};

/// Hashtags que se proponen cuando todas las redes los admiten: 3 del tema y 1 de gancho.
pub const TARGET_HASHTAGS: usize = 4;
/// De esos, los que hablan del video; el último es el gancho viral.
pub const TOPIC_HASHTAGS: usize = 3;
const MAX_TAG_CHARS: usize = 30;
/// Deja sitio para el título y los hashtags dentro de los 2200 de las redes más estrictas.
pub const DESCRIPTION_CAP: usize = 1800;

/// Límites de publicación de una red. `None`: no se conoce un tope fiable.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Network {
    pub id: &'static str,
    pub name: &'static str,
    /// Máximo de hashtags por publicación.
    pub max_hashtags: Option<usize>,
    /// Máximo de caracteres del título (donde la red tiene título).
    pub max_title: Option<usize>,
    /// Última revisión de las cifras (AAAA-MM-DD).
    pub checked: &'static str,
    pub source: &'static str,
}

pub const NETWORKS: &[Network] = &[
    Network {
        id: "tiktok",
        name: "TikTok",
        max_hashtags: Some(5),
        max_title: None,
        checked: "2026-12-19",
        source: "https://dailydot.com/tiktok-hashtag-limit (aviso «Maximum 5 hashtags»; otras guías dicen 30; sin confirmar en la ayuda de TikTok)",
    },
    Network {
        id: "instagram",
        name: "Instagram",
        max_hashtags: Some(5),
        max_title: None,
        checked: "2026-12-19",
        source: "https://www.socialmediatoday.com/news/instagrams-implementing-new-limits-on-hashtag-use/808309/ (recorte de 30 a 5 desde dic. 2025; algunas fuentes dicen 3 y otras que la ayuda oficial aún dice 30)",
    },
    Network {
        id: "youtube",
        name: "YouTube y Shorts",
        max_hashtags: Some(15),
        max_title: Some(100),
        checked: "2026-12-19",
        source: "https://support.google.com/youtube/answer/6390658 (muestra 3 sobre el título; el tope de 15 viene de guías de terceros)",
    },
];

/// Cuántos hashtags caben en TODAS las redes: el menor tope conocido (el de la red más estricta).
pub fn network_cap() -> usize {
    NETWORKS
        .iter()
        .filter_map(|n| n.max_hashtags)
        .min()
        .unwrap_or(TARGET_HASHTAGS)
}

/// Cuántos hashtags se proponen: el objetivo, sin pasar del tope común.
pub fn hashtag_budget() -> usize {
    TARGET_HASHTAGS.min(network_cap()).max(1)
}

/// Largo máximo del título: el menor entre las redes que tienen título.
pub fn title_cap() -> usize {
    NETWORKS
        .iter()
        .filter_map(|n| n.max_title)
        .min()
        .unwrap_or(100)
}

/// Lo que entrega quien propone la publicación.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct KitInput {
    pub title: String,
    /// Hashtags del tema, sin contar el gancho.
    pub hashtags: Vec<String>,
    /// Hashtag de gancho viral.
    pub hook: String,
}

/// Kit ya validado y normalizado.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Kit {
    pub title: String,
    pub hashtags: Vec<String>,
    pub hook: String,
}

impl Kit {
    /// Todos los hashtags en el orden de publicación: los del tema y, al final, el gancho.
    pub fn all_hashtags(&self) -> Vec<String> {
        let mut all = self.hashtags.clone();
        all.push(self.hook.clone());
        all
    }

    /// Texto listo para pegar en una red: título y, debajo, los hashtags.
    pub fn caption(&self) -> String {
        self.caption_with(None)
    }

    /// Título, descripción si la hay y hashtags.
    pub fn caption_with(&self, description: Option<&str>) -> String {
        let tags = self.all_hashtags().join(" ");
        match description {
            Some(text) => format!("{}\n\n{text}\n\n{tags}", self.title),
            None => format!("{}\n\n{tags}", self.title),
        }
    }
}

/// `"#Hacking Ético"` -> `Some("#HackingÉtico")`. Letras, números y guion bajo; sin espacios ni signos.
pub fn normalize_hashtag(raw: &str) -> Option<String> {
    let body: String = raw
        .trim()
        .trim_start_matches('#')
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let valid = !body.is_empty()
        && body.chars().count() <= MAX_TAG_CHARS
        && body.chars().all(|c| c.is_alphanumeric() || c == '_')
        // Solo números no se reconoce como hashtag en las redes.
        && body.chars().any(|c| c.is_alphabetic());
    valid.then(|| format!("#{body}"))
}

/// Descripción opcional: párrafos sin espacios sobrantes. TikTok e Instagram cortan hacia los 2200 caracteres.
pub fn description(raw: Option<&str>) -> Result<Option<String>, ValidationReport> {
    let text = raw
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned();
    if text.chars().count() > DESCRIPTION_CAP {
        return Err(ValidationReport {
            ok: false,
            errors: vec![issue(
                "/description",
                "description_too_long",
                format!("La descripción pasa de {DESCRIPTION_CAP} caracteres."),
                "Acórtala: con los hashtags tiene que caber en todas las redes.",
            )],
            warnings: Vec::new(),
            metrics: serde_json::Value::Null,
            auto_fixes: Vec::new(),
        });
    }
    Ok((!text.is_empty()).then_some(text))
}

fn issue(path: &str, code: &str, message: String, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message,
        hint: Some(hint.into()),
        fix: None,
    }
}

/// Valida y normaliza la propuesta. Exige exactamente `hashtag_budget() - 1` hashtags del tema más el gancho
/// (o menos del tema si el tope común es menor), sin repetidos, y un título dentro del límite.
pub fn validate(input: &KitInput) -> Result<Kit, ValidationReport> {
    let mut errors = Vec::new();
    let title = input.title.split_whitespace().collect::<Vec<_>>().join(" ");
    let cap = title_cap();
    if title.is_empty() {
        errors.push(issue(
            "/title",
            "title_empty",
            "El título está vacío.".into(),
            "Escribe un título atractivo y fiel al video.",
        ));
    } else if title.chars().count() > cap {
        errors.push(issue(
            "/title",
            "title_too_long",
            format!(
                "El título tiene {} caracteres y el máximo común es {cap}.",
                title.chars().count()
            ),
            "Acórtalo: las redes lo cortan o lo rechazan.",
        ));
    }
    let budget = hashtag_budget();
    let topic = budget
        .saturating_sub(1)
        .min(TOPIC_HASHTAGS)
        .max(usize::from(budget == 1));
    let mut tags = Vec::new();
    for (i, raw) in input.hashtags.iter().enumerate() {
        match normalize_hashtag(raw) {
            Some(tag) => tags.push(tag),
            None => errors.push(issue(
                &format!("/hashtags/{i}"),
                "hashtag_invalid",
                format!("«{raw}» no es un hashtag válido."),
                "Solo letras, números y guion bajo, sin espacios, de hasta 30 caracteres y con al menos una letra.",
            )),
        }
    }
    let hook = normalize_hashtag(&input.hook);
    if hook.is_none() {
        errors.push(issue(
            "/hook",
            "hook_invalid",
            format!("El gancho «{}» no es un hashtag válido.", input.hook),
            "Elige un hashtag corto y real, de los que usan los videos virales de ese tema.",
        ));
    }
    if input.hashtags.len() != topic {
        errors.push(issue(
            "/hashtags",
            "hashtag_count",
            format!("Hacen falta {topic} hashtags del tema y llegaron {}. Con el gancho son {budget}, el tope que aceptan todas las redes.", input.hashtags.len()),
            "Propón exactamente esa cantidad: más no cabe en la red más estricta.",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for tag in tags.iter().chain(hook.iter()) {
        if !seen.insert(tag.to_lowercase()) {
            errors.push(issue(
                "/hashtags",
                "hashtag_duplicate",
                format!("{tag} está repetido."),
                "Cada hashtag debe ser distinto.",
            ));
        }
    }
    match (errors.is_empty(), hook) {
        (true, Some(hook)) => Ok(Kit {
            title,
            hashtags: tags,
            hook,
        }),
        _ => Err(ValidationReport {
            ok: false,
            errors,
            warnings: Vec::new(),
            metrics: serde_json::Value::Null,
            auto_fixes: Vec::new(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(tags: &[&str], hook: &str) -> KitInput {
        KitInput {
            title: "El robot que aprendió a hackear".into(),
            hashtags: tags.iter().map(|s| s.to_string()).collect(),
            hook: hook.into(),
        }
    }

    #[test]
    fn the_budget_follows_the_strictest_network() {
        assert_eq!(network_cap(), 5);
        assert_eq!(hashtag_budget(), 4, "3 del tema y 1 de gancho");
        assert_eq!(title_cap(), 100);
        assert!(
            NETWORKS
                .iter()
                .all(|n| !n.source.is_empty() && n.checked.len() == 10)
        );
    }

    #[test]
    fn hashtags_are_normalized() {
        assert_eq!(normalize_hashtag("ia").as_deref(), Some("#ia"));
        assert_eq!(
            normalize_hashtag("#Hacking Ético").as_deref(),
            Some("#HackingÉtico")
        );
        assert_eq!(
            normalize_hashtag("  #robots_2026 ").as_deref(),
            Some("#robots_2026")
        );
        assert_eq!(normalize_hashtag("#"), None);
        assert_eq!(normalize_hashtag("#2026"), None);
        assert_eq!(normalize_hashtag("#hola!"), None);
        assert_eq!(normalize_hashtag(&"a".repeat(31)), None);
    }

    #[test]
    fn a_good_kit_passes_and_reads_well() {
        let kit = validate(&input(&["IA", "#Robots", "hacking"], "fyp")).unwrap();
        assert_eq!(kit.all_hashtags(), ["#IA", "#Robots", "#hacking", "#fyp"]);
        assert_eq!(
            kit.caption(),
            "El robot que aprendió a hackear\n\n#IA #Robots #hacking #fyp"
        );
    }

    #[test]
    fn the_description_goes_between_title_and_hashtags() {
        let kit = validate(&input(&["IA", "Robots", "hacking"], "fyp")).unwrap();
        let text = description(Some("  Dos frases.  \n\n Fin ")).unwrap();
        assert_eq!(
            kit.caption_with(text.as_deref()),
            "El robot que aprendió a hackear\n\nDos frases.\n\nFin\n\n#IA #Robots #hacking #fyp"
        );
        assert_eq!(description(Some(" ")).unwrap(), None);
        assert!(description(Some(&"a".repeat(1801))).is_err());
    }

    #[test]
    fn too_many_few_repeated_or_malformed_are_rejected_with_the_reason() {
        let codes = |r: Result<Kit, ValidationReport>| {
            r.unwrap_err()
                .errors
                .into_iter()
                .map(|e| e.code)
                .collect::<Vec<_>>()
        };
        assert!(
            codes(validate(&input(&["a1", "b2", "c3", "d4"], "x")))
                .contains(&"hashtag_count".to_string())
        );
        assert!(codes(validate(&input(&["a1", "b2"], "x"))).contains(&"hashtag_count".to_string()));
        assert!(
            codes(validate(&input(&["ia", "IA", "robots"], "fyp")))
                .contains(&"hashtag_duplicate".to_string())
        );
        assert!(
            codes(validate(&input(&["ia", "robots", "a b!"], "fyp")))
                .contains(&"hashtag_invalid".to_string())
        );
        assert!(
            codes(validate(&input(&["ia", "robots", "hacking"], "###")))
                .contains(&"hook_invalid".to_string())
        );
        let mut long = input(&["ia", "robots", "hacking"], "fyp");
        long.title = "x".repeat(101);
        assert!(codes(validate(&long)).contains(&"title_too_long".to_string()));
        long.title = "  ".into();
        assert!(codes(validate(&long)).contains(&"title_empty".to_string()));
    }
}
