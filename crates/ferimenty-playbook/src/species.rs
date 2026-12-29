//! Nombres sin determinantes y tipo de los actores que no son personas. Funciones puras.

use crate::brief::fold;
use ferimenty_domain::Species;

const MASCULINE: &[&str] = &[
    "el", "los", "un", "unos", "al", "del", "este", "ese", "aquel", "nuestro",
];
const FEMININE: &[&str] = &[
    "la", "las", "una", "unas", "esta", "esa", "aquella", "nuestra",
];
const NEUTRAL: &[&str] = &["lo", "su", "sus", "mi", "mis", "tu", "tus"];
const TITLES: &[&str] = &[
    "doctor",
    "doctora",
    "senor",
    "senora",
    "don",
    "dona",
    "profesor",
    "profesora",
    "capitan",
    "capitana",
    "agente",
];
// Sustantivos cuyo género solo lo dice el artículo.
const EPICENE: &[&str] = &[
    "guardia",
    "guia",
    "policia",
    "espia",
    "cantante",
    "joven",
    "testigo",
    "piloto",
    "soldado",
    "modelo",
    "artista",
    "periodista",
];

pub(crate) fn is_determiner(word: &str) -> bool {
    MASCULINE.contains(&word) || FEMININE.contains(&word) || NEUTRAL.contains(&word)
}

/// Palabras tal como se escribieron.
fn raw(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

fn plain(word: &str) -> String {
    fold(&word.to_lowercase())
}

fn capitalized(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

struct Name {
    feminine: Option<bool>,
    core: Vec<String>,
    /// Sin el tratamiento, cuando detrás queda un nombre propio.
    untitled: Option<Vec<String>>,
}

fn parse(name: &str) -> Name {
    let all: Vec<&str> = raw(name).collect();
    let start = all
        .iter()
        .position(|word| !is_determiner(&plain(word)))
        .unwrap_or(0);
    let article = (start > 0).then(|| plain(all[0]));
    let feminine = article.and_then(|word| {
        if FEMININE.contains(&word.as_str()) {
            Some(true)
        } else {
            MASCULINE.contains(&word.as_str()).then_some(false)
        }
    });
    // «La Llorona» o «El Zorro»: el artículo es parte del nombre propio.
    let proper = start > 0 && capitalized(all[start]);
    let from = if proper { 0 } else { start };
    let core: Vec<String> = all[from..].iter().map(|word| plain(word)).collect();
    let untitled = (!proper
        && all.len() > start + 1
        && TITLES.contains(&plain(all[start]).as_str())
        && capitalized(all[start + 1]))
    .then(|| core[1..].to_vec());
    Name {
        feminine,
        core,
        untitled,
    }
}

/// Identidad estable: «el farero», «un farero» y «farero» coinciden; «el guardia» y
/// «la guardia», no.
pub fn name_key(name: &str) -> String {
    let parsed = parse(name);
    let key = parsed.core.join(" ");
    if parsed.feminine == Some(true) && EPICENE.contains(&key.as_str()) {
        format!("la {key}")
    } else {
        key
    }
}

/// Dos formas de nombrar que pueden ser la misma persona. Quien llama exige que sea única.
pub fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (parse(a), parse(b));
    if a.feminine.is_some() && b.feminine.is_some() && a.feminine != b.feminine {
        return false;
    }
    a.core == b.core || a.untitled.as_ref() == Some(&b.core) || b.untitled.as_ref() == Some(&a.core)
}

/// Formas, sin tildes, en que la voz puede decir el nombre.
pub fn spoken_forms(name: &str) -> Vec<Vec<String>> {
    let parsed = parse(name);
    let mut forms = vec![parsed.core];
    forms.extend(parsed.untitled);
    forms.retain(|form| !form.is_empty());
    forms
}

/// Especie que nombra una palabra suelta, ya sin tildes y en minúsculas.
pub fn species_word(word: &str) -> Option<Species> {
    Some(match word {
        "alien" | "aliens" | "alienigena" | "alienigenas" | "extraterrestre"
        | "extraterrestres" | "marciano" | "marciana" => Species::Alien,
        "robot" | "robots" | "androide" | "automata" => Species::Robot,
        "criatura" | "monstruo" | "fantasma" | "duende" | "gnomo" | "dragon" | "animal"
        | "mascota" | "perro" | "perra" | "perrito" | "perrita" | "gato" | "gata" | "gatito"
        | "gatita" | "zorro" | "zorra" | "oso" | "osa" | "lobo" | "loba" | "conejo" | "coneja"
        | "pajaro" | "ave" | "buho" | "raton" | "ratona" | "caballo" | "yegua" | "ciervo"
        | "pez" | "tortuga" | "rana" | "sapo" | "leon" | "leona" | "tigre" | "elefante"
        | "mono" | "ardilla" | "erizo" | "mapache" | "unicornio" => Species::Creature,
        _ => return None,
    })
}

/// «Un robot de cocina» o «un oso de peluche» son cosas, no actores.
pub fn is_object(words: &[String]) -> bool {
    words.windows(2).any(|pair| {
        species_word(&pair[0]).is_some() && matches!(pair[1].as_str(), "aspirador" | "aspiradora")
    }) || words.windows(3).any(|w| {
        species_word(&w[0]).is_some()
            && w[1] == "de"
            && matches!(w[2].as_str(), "cocina" | "limpieza" | "juguete" | "peluche")
    })
}

const PEOPLE: &[&str] = &[
    "persona", "humano", "humana", "hombre", "mujer", "nino", "nina", "chico", "chica", "anciano",
    "anciana", "senor", "senora",
];

// Lo único que puede preceder al sustantivo que decide la especie.
const QUALIFIERS: &[&str] = &[
    "es",
    "era",
    "ser",
    "tipo",
    "especie",
    "de",
    "pequeno",
    "pequena",
    "gran",
    "grande",
    "enorme",
    "joven",
    "viejo",
    "vieja",
    "extrano",
    "extrana",
    "curioso",
    "curiosa",
    "amable",
    "simpatico",
    "simpatica",
    "timido",
    "timida",
    "a",
    "an",
    "the",
    "young",
    "old",
    "small",
    "little",
    "big",
    "tiny",
    "friendly",
    "green",
    "blue",
    "red",
];

/// `Some` solo cuando consta que no es una persona; ante la duda, persona. Decide la primera
/// cláusula descriptiva. Del nombre solo se deduce si es un sustantivo común («el zorro») o,
/// sin descripción, si dice alien o robot.
pub fn species_of(name: &str, description: &str) -> Option<Species> {
    let clause = description.split([',', '.', ';', ':']).find(|clause| {
        raw(clause)
            .map(plain)
            .any(|word| !is_determiner(&word) && !QUALIFIERS.contains(&word.as_str()))
            || raw(clause).any(|word| species_word(&plain(word)).is_some())
    });
    if let Some(clause) = clause {
        for word in raw(clause).map(plain) {
            if let Some(species) = species_word(&word) {
                return Some(species);
            }
            if !is_determiner(&word)
                && !QUALIFIERS.contains(&word.as_str())
                && !PEOPLE.contains(&word.as_str())
            {
                break;
            }
        }
        if raw(clause).any(|word| PEOPLE.contains(&plain(word).as_str())) {
            return None;
        }
    }
    let all: Vec<&str> = raw(name).collect();
    let start = all.iter().position(|w| !is_determiner(&plain(w)))?;
    let noun = all[start];
    let species = species_word(&plain(noun))?;
    let common = !capitalized(noun) && (start > 0 || species != Species::Creature);
    let bare_kind = clause.is_none() && species != Species::Creature;
    (common || bare_kind).then_some(species)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn determiners_do_not_change_the_identity_but_gender_does() {
        assert!(same_name("El farero", "un farero"));
        assert_eq!(name_key("el farero"), name_key("Farero"));
        assert!(!same_name("el guardia", "la guardia"));
        assert_ne!(name_key("el guardia"), name_key("la guardia"));
        assert!(same_name("guardia", "la guardia"));
        assert!(same_name("doctora Ruiz", "Ruiz"));
        assert!(!same_name("doctora Ruiz", "doctor Ruiz"));
        assert!(!same_name("La Llorona", "llorona"));
        assert!(!same_name("El Zorro", "un zorro"));
    }

    #[test]
    fn in_doubt_someone_is_a_person() {
        for (name, description) in [
            ("Ana", "Maestra amable. Mascota: un gato"),
            ("El Zorro", "justiciero de capa"),
            ("Olga", "niña con un gato"),
            ("Olga", "dueña de un robot"),
            ("León", "hombre alto"),
            ("León", ""),
            ("El Zorro", ""),
        ] {
            assert_eq!(species_of(name, description), None, "{name} {description}");
        }
        for (name, description, species) in [
            ("Zuri", "Joven alienígena", Species::Alien),
            ("Zuri", "Ser extraterrestre azul", Species::Alien),
            ("Bolt", "niño robot", Species::Robot),
            ("Bolt", "a green robot", Species::Robot),
            ("Bolt", "pequeño robot de cobre", Species::Robot),
            ("Nube", "una gata negra", Species::Creature),
            ("el robot", "", Species::Robot),
            ("el zorro", "", Species::Creature),
        ] {
            assert_eq!(
                species_of(name, description),
                Some(species),
                "{name} {description}"
            );
        }
    }
}
