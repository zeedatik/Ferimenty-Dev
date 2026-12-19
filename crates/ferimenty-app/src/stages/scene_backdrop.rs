//! Elección local del escenario a partir de la voz de la toma actual.
use ferimenty_domain::SceneSpec;
use ferimenty_scene::AssetCatalog;

fn place_words(text: &str) -> String {
    let folded = ferimenty_playbook::brief::fold(&text.to_lowercase());
    let words = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    format!(" {} ", words.join(" "))
}

/// El agua por sí sola no sitúa la escena. Distinguir las pistas de inmersión de
/// las de superficie antes de aceptar el escenario sugerido por el director.
fn natural_backdrop(words: &str) -> Option<&'static str> {
    let has = |terms: &[&str]| {
        terms
            .iter()
            .any(|term| words.contains(&format!(" {term} ")))
    };
    if has(&[
        "acuario",
        "pecera",
        "piscina",
        "pantalla",
        "fotografia",
        "cartel",
        "dibujo de",
        "maqueta",
        "mar de dudas",
        "mar de gente",
        "bosque de edificios",
        "no hay bosque",
        "no es un bosque",
        "no esta en el mar",
        "no esta bajo el agua",
        "no se sumerge",
        "nivel del mar",
    ]) {
        return None;
    }
    let swimmer = has(&[
        "delfin",
        "delfines",
        "ballena",
        "ballenas",
        "tiburon",
        "tiburones",
        "orca",
        "orcas",
        "pulpo",
        "pulpos",
        "buzo",
        "buceador",
        "tortuga marina",
    ]);
    let sea = has(&[
        "mar abierto",
        "alta mar",
        "en el mar",
        "sobre el mar",
        "superficie del mar",
        "oceano",
        "costa marina",
    ]);
    let surface = has(&[
        "sale a la superficie",
        "sube a la superficie",
        "emerge",
        "asoma",
        "sobre el agua",
        "salta fuera del agua",
    ]);
    let deep = has(&[
        "fondo marino",
        "fondo del mar",
        "arrecife",
        "profundidades del oceano",
        "bajo la superficie del mar",
    ]);
    let underwater = has(&[
        "bajo el agua",
        "se sumerge",
        "sumergido",
        "sumergida",
        "bucea",
    ]);
    let forest = has(&["bosque", "bosques", "pinar", "arboleda"]);
    let marine = if surface && (swimmer || sea) {
        Some("mar-abierto")
    } else if deep || (underwater && (swimmer || sea)) {
        Some("bajo-agua")
    } else if sea {
        Some("mar-abierto")
    } else {
        None
    };
    match (forest, marine) {
        (true, None) => Some("bosque"),
        (true, Some(_)) => None,
        (false, scene) => scene,
    }
}

/// Los fondos automáticos requieren evidencia en la narración del plano.
pub(super) fn justify_backdrop(spec: &mut SceneSpec, narration: &str) {
    let words = place_words(narration);
    if let Some(id) = spec.bg.scene.as_deref() {
        let Some(def) = AssetCatalog::embedded().backdrops.get(id) else {
            return;
        };
        if !matches!(id, "mar-abierto" | "bajo-agua" | "bosque")
            && std::iter::once(&def.label)
                .chain(&def.aliases)
                .any(|alias| words.contains(&place_words(alias)))
        {
            return;
        }
    }
    spec.bg.scene = infer_words(&words);
}

pub(super) fn infer(narration: &str) -> Option<String> {
    infer_words(&place_words(narration))
}

fn infer_words(words: &str) -> Option<String> {
    // Un complemento de lugar inequívoco puede recuperar un escenario omitido.
    // Evitar alias ambiguos como «estudio», «campo» o «cuarto».
    let mut locations = AssetCatalog::embedded()
        .backdrops
        .iter()
        .filter(|(id, def)| {
            if matches!(id.as_str(), "mar-abierto" | "bajo-agua" | "bosque") {
                return false;
            }
            let label = place_words(&def.label);
            [
                "en el",
                "en la",
                "en un",
                "en una",
                "dentro del",
                "dentro de la",
            ]
            .iter()
            .any(|prefix| words.contains(&format!(" {prefix}{label}")))
        });
    let first = locations.next();
    if locations.next().is_some() {
        return None;
    }
    first
        .map(|(id, _)| id.clone())
        .or_else(|| natural_backdrop(words).map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_environment_of_the_current_shot() {
        for (voice, scene) in [
            (
                "Un delfín nada de perfil. Su aleta asoma sobre el agua.",
                "mar-abierto",
            ),
            (
                "La ballena azul sube a la superficie y expulsa un chorro.",
                "mar-abierto",
            ),
            ("El buzo se sumerge en el océano.", "bajo-agua"),
            ("Hay corales en el fondo del mar.", "bajo-agua"),
            ("En el pinar caen las primeras hojas.", "bosque"),
            ("En la biblioteca hojeó un libro del océano.", "biblioteca"),
            ("En un taller reparan la rueda.", "taller"),
        ] {
            assert_eq!(infer(voice).as_deref(), Some(scene), "{voice}");
        }
    }

    #[test]
    fn ambiguous_water_objects_and_place_names_are_not_scenery() {
        for voice in [
            "Llenó el vaso de agua.",
            "La ballena de peluche cayó al suelo.",
            "El delfín asoma en una fotografía.",
            "El buzo se sumerge en la piscina.",
            "Una maqueta del bosque.",
            "Marcos mira el marcador.",
            "Un mar de dudas.",
            "Un bosque de edificios.",
            "En el taller y en la cocina.",
            "El nivel del mar aumentó.",
            "La cabaña no está en el mar.",
        ] {
            assert_eq!(infer(voice), None, "{voice}");
        }
    }
}
