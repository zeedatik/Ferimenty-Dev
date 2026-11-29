//! Resuelve una identidad ilustrada estable a partir de la memoria aprobada y del reparto del plano.

use ferimenty_domain::{
    CharacterLook, HairShape, LookColor, Presentation, Project, SceneBrief, SceneDirection,
    SceneSpec, Staging,
};
use ferimenty_playbook::brief::{directed_symbol, fold};

fn words(text: &str) -> Vec<String> {
    fold(&text.to_lowercase())
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn presentation(label: &str, traits: &str) -> Presentation {
    let normalized = fold(&traits.to_lowercase());
    if normalized.contains("no binario") || normalized.contains("no binaria") {
        return Presentation::Unspecified;
    }
    let description = words(traits);
    let named = words(label);
    let female = [
        "mujer",
        "nina",
        "chica",
        "hermana",
        "madre",
        "abuela",
        "hija",
        "senora",
        "ella",
        "femenina",
        "jardinera",
        "doctora",
        "enfermera",
        "repartidora",
        "vecina",
    ];
    let male = [
        "hombre",
        "nino",
        "chico",
        "hermano",
        "padre",
        "abuelo",
        "hijo",
        "senor",
        "masculina",
        "masculino",
        "jardinero",
        "enfermero",
        "repartidor",
        "vecino",
    ];
    let includes =
        |data: &[String], cues: &[&str]| data.iter().any(|word| cues.contains(&word.as_str()));
    if includes(&description, &female) || includes(&named, &female) {
        Presentation::Feminine
    } else if includes(&description, &male) || includes(&named, &male) {
        Presentation::Masculine
    } else {
        match named.first().map(String::as_str) {
            Some(
                "ines" | "clara" | "marta" | "ana" | "eva" | "lucia" | "sofia" | "laura" | "lia"
                | "elena" | "paula",
            ) => Presentation::Feminine,
            Some(
                "mateo" | "juan" | "carlos" | "hugo" | "ivo" | "tomas" | "diego" | "martin"
                | "pablo" | "andres",
            ) => Presentation::Masculine,
            _ => Presentation::Unspecified,
        }
    }
}

fn look(label: &str, traits: &str, project: &str) -> CharacterLook {
    use HairShape::*;
    let variant = project
        .bytes()
        .chain([0])
        .chain(fold(&label.to_lowercase()).bytes())
        .fold(0x811c9dc5_u32, |n, byte| {
            (n ^ u32::from(byte)).wrapping_mul(0x01000193)
        });
    let appearance = fold(&traits.to_lowercase());
    let presentation = presentation(label, traits);
    let hair = if ["calvo", "calva", "rapado", "rapada", "sin pelo"]
        .iter()
        .any(|x| appearance.contains(x))
    {
        Shaved
    } else if ["coleta", "trenza", "mono", "pelo recogido"]
        .iter()
        .any(|x| appearance.contains(x))
    {
        Tied
    } else if ["rizado", "rizada", "rizos", "crespo"]
        .iter()
        .any(|x| appearance.contains(x))
    {
        Curly
    } else if appearance.contains("pelo largo") || appearance.contains("cabello largo") {
        Long
    } else if appearance.contains("pelo corto") || appearance.contains("cabello corto") {
        Short
    } else {
        let options = match presentation {
            Presentation::Feminine => [Bob, Long, Tied, Curly],
            Presentation::Masculine => [Short, Curly, Shaved, Short],
            Presentation::Unspecified => [Short, Bob, Tied, Curly],
        };
        options[(variant as usize) % options.len()]
    };
    CharacterLook {
        variant,
        hair,
        presentation,
        garment_color: described_color(
            traits,
            &[
                "ropa",
                "chaqueta",
                "abrigo",
                "camisa",
                "blusa",
                "sueter",
                "vestido",
                "camiseta",
                "impermeable",
            ],
        ),
        hair_color: described_color(traits, &["pelo", "cabello"]),
    }
}

fn described_color(traits: &str, subjects: &[&str]) -> Option<LookColor> {
    words(traits).windows(2).find_map(|span| {
        if !subjects.contains(&span[0].as_str()) {
            return None;
        }
        Some(match span[1].as_str() {
            "negro" | "negra" => LookColor::Black,
            "castano" | "castana" | "marron" | "cafe" => LookColor::Brown,
            "rubio" | "rubia" | "dorado" | "dorada" => LookColor::Blond,
            "gris" | "cano" | "cana" | "plateado" | "plateada" => LookColor::Gray,
            "blanco" | "blanca" => LookColor::White,
            "rojo" | "roja" | "pelirrojo" | "pelirroja" => LookColor::Red,
            "verde" => LookColor::Green,
            "azul" | "celeste" => LookColor::Blue,
            "amarillo" | "amarilla" => LookColor::Yellow,
            "morado" | "morada" | "violeta" => LookColor::Purple,
            _ => return None,
        })
    })
}

pub(super) fn apply(
    spec: &mut SceneSpec,
    p: &Project,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
) {
    let continuity = p
        .guion
        .approved_version()
        .and_then(|v| v.continuity.as_ref());
    let resolve = |name: &str, anchor: Option<&str>| {
        let key = fold(&name.to_lowercase());
        let mut traits = anchor.unwrap_or("").to_owned();
        if let Some(memory) = continuity {
            if fold(&memory.protagonist.name.to_lowercase()) == key {
                traits.push_str(&format!(
                    " {} {}",
                    memory.protagonist.role, memory.protagonist.appearance
                ));
            }
            if let Some(character) = memory
                .characters
                .iter()
                .find(|c| fold(&c.name.to_lowercase()) == key)
            {
                traits.push_str(&format!(
                    " {} {} {}",
                    character.role, character.appearance, character.relation
                ));
            }
        }
        look(name, &traits, p.id.as_str())
    };
    for member in &mut spec.cast {
        let anchor = brief.cast.iter().find(|a| a.symbol_id == member.id);
        let role = direction
            .and_then(|d| {
                d.cast
                    .iter()
                    .find(|f| directed_symbol(brief, f) == Some(member.id.as_str()))
            })
            .and_then(|f| f.role.as_deref());
        if let Some(name) = anchor.map(|a| a.name.as_str()).or(role) {
            member.look = Some(resolve(name, anchor.map(|a| a.anchor.as_str())));
        }
    }
    if let Some(composition) = spec.composition.as_mut()
        && composition.staging == Some(Staging::Riding)
    {
        let rider = brief
            .cast
            .iter()
            .find(|a| !spec.cast.iter().any(|c| c.id == a.symbol_id));
        composition.rider_look = rider.map(|a| resolve(&a.name, Some(a.anchor.as_str())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_uses_identity_and_respects_explicit_hair() {
        let first = look("Inés", "Mujer de pelo corto", "p01");
        assert_eq!(first, look("INES", "pelo corto", "p01"));
        assert_eq!(first.presentation, Presentation::Feminine);
        assert_eq!(first.hair, HairShape::Short);
        let other = look("Nuria", "Mujer de pelo rizado", "p01");
        assert_ne!(first.variant, other.variant);
        assert_eq!(other.hair, HairShape::Curly);
        let neutral = look("Alex", "Persona no binaria con el pelo largo", "p01");
        assert_eq!(neutral.presentation, Presentation::Unspecified);
        assert_eq!(neutral.hair, HairShape::Long);
    }
}
