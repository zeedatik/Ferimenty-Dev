//! Un rótulo acortado no termina en una palabra que pide continuación.

/// Artículos, preposiciones, conjunciones, pronombres átonos y verbos que piden complemento.
const DANGLING: &[&str] = &[
    "a", "al", "ante", "bajo", "como", "con", "cuando", "da", "de", "del", "desde", "donde", "e",
    "el", "en", "entre", "era", "es", "esta", "está", "están", "este", "fue", "hace", "hacen",
    "hacia", "hasta", "hay", "la", "las", "le", "les", "lo", "los", "más", "mi", "mientras", "muy",
    "ni", "no", "o", "para", "parece", "parecen", "pero", "pone", "por", "porque", "puede",
    "pueden", "que", "queda", "quedan", "quiere", "quieren", "se", "según", "ser", "si", "siente",
    "sienten", "sin", "sobre", "son", "su", "sus", "tan", "tiene", "tienen", "tras", "tu", "u",
    "un", "una", "unas", "unos", "va", "van", "vuelve", "y",
];
/// Tras una de estas palabras suele venir lo que de verdad se ve.
const LINKS: &[&str] = &["como", "cuando", "es", "mientras", "porque", "que", "son"];

fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

pub fn is_dangling(word: &str) -> bool {
    DANGLING.contains(&bare(word).as_str())
}

/// Ajusta `text` a `max_words` y a `fits` sin dejarlo a medias: si no cabe entero se usa su núcleo
/// (lo que sigue a «como», «es», «cuando»…) y, si tampoco, el comienzo sin palabras colgantes.
pub fn close_title(text: &str, max_words: usize, fits: impl Fn(&str) -> bool) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let join = |w: &[&str]| w.join(" ").trim_end_matches([',', ';', ':']).to_string();
    let whole = |w: &[&str]| {
        w.len() <= max_words && w.last().is_some_and(|l| !is_dangling(l)) && fits(&join(w))
    };
    if whole(&words) {
        return join(&words);
    }
    if words.len() > max_words || !fits(&join(&words)) {
        let core = (0..words.len())
            .rev()
            .filter(|&i| LINKS.contains(&bare(words[i]).as_str()))
            .map(|i| &words[i + 1..])
            .find(|rest| rest.len() >= 2 && whole(rest));
        if let Some(core) = core {
            return join(core);
        }
    }
    let mut kept = &words[..words.len().min(max_words)];
    while kept.len() > 1 && !whole(kept) {
        kept = &kept[..kept.len() - 1];
    }
    join(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortened_title_is_never_left_hanging() {
        let fits = |_: &str| true;
        assert_eq!(
            close_title("Descansar es como flotar sobre agua tibia", 5, fits),
            "flotar sobre agua tibia"
        );
        assert_eq!(
            close_title("EL INVIERNO SE SIENTE COMO", 7, fits),
            "EL INVIERNO"
        );
        assert_eq!(
            close_title("La cometa sube hacia el", 5, fits),
            "La cometa sube"
        );
        assert_eq!(close_title("Pan recién hecho", 7, fits), "Pan recién hecho");
        assert_eq!(
            close_title("Un tren cruza el valle nevado", 7, |t| t.len() <= 16),
            "Un tren cruza"
        );
    }
}
