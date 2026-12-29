//! Idioma de un texto, por palabras funcionales. Sirve para no fiarse solo del ajuste del proyecto: si el guion
//! está en inglés pero el proyecto dice español, la voz y los números deben seguir el texto.

const ES: &[&str] = &[
    "el", "la", "los", "las", "de", "del", "que", "y", "en", "un", "una", "es", "por", "con",
    "para", "se", "no", "su", "al", "lo", "como", "más", "pero", "sus", "le", "ya", "o", "este",
    "sí", "porque", "esta", "entre", "cuando", "muy", "sin", "sobre", "también", "me", "hasta",
    "hay", "donde", "quien", "desde", "todo", "nos", "durante", "ser", "son",
];
const EN: &[&str] = &[
    "the", "of", "and", "to", "in", "is", "you", "that", "it", "he", "was", "for", "on", "are",
    "as", "with", "his", "they", "at", "be", "this", "have", "from", "or", "one", "had", "by",
    "but", "not", "what", "all", "were", "we", "when", "your", "can", "said", "there", "use", "an",
    "each", "which", "she", "do", "how", "their", "if", "will", "up", "about", "its",
];

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_alphabetic() || c == '\''))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
}

/// `Some("es")` o `Some("en")` si el texto es claramente de ese idioma; `None` si es corto o ambiguo.
pub fn detect(text: &str) -> Option<&'static str> {
    let (mut es, mut en, mut total) = (0usize, 0usize, 0usize);
    for w in words(text) {
        total += 1;
        es += usize::from(ES.contains(&w.as_str()));
        en += usize::from(EN.contains(&w.as_str()));
    }
    // Hacen falta unas cuantas palabras y una ventaja clara; un nombre propio o una cita no deben decidirlo.
    if total < 4 || es.max(en) < 2 {
        return None;
    }
    if en >= es * 2 && en > es {
        Some("en")
    } else if es >= en * 2 && es > en {
        Some("es")
    } else {
        None
    }
}

/// Idioma que debe seguir la voz para `text`: el detectado si hay uno claro y distinto del declarado.
/// `declared` puede ser `es`, `es-MX`, `en-US`...; el resultado es el código corto o el declarado sin cambios.
pub fn effective<'a>(declared: &'a str, text: &str) -> std::borrow::Cow<'a, str> {
    let short = declared
        .split(['-', '_'])
        .next()
        .unwrap_or(declared)
        .to_ascii_lowercase();
    match detect(text) {
        Some(found) if found != short && matches!(short.as_str(), "es" | "en") => found.into(),
        _ => declared.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_tells_spanish_from_english_and_stays_quiet_when_unsure() {
        assert_eq!(
            detect("Meet Byte, a tiny robot that lives in the data center and learns to hack."),
            Some("en")
        );
        assert_eq!(
            detect(
                "Conoce a Byte, un robot diminuto que vive en el centro de datos y aprende a hackear."
            ),
            Some("es")
        );
        assert_eq!(detect("GPT 5.6"), None);
        assert_eq!(detect("Byte"), None);
        assert_eq!(detect("Hola world"), None);
    }

    #[test]
    fn the_text_wins_over_a_wrong_project_setting() {
        let en =
            "One hundred and four of its one hundred and twenty minutes were spent on the task.";
        assert_eq!(effective("es", en), "en");
        assert_eq!(effective("es-MX", en), "en");
        assert_eq!(effective("en", en), "en");
        assert_eq!(effective("fr", en), "fr", "otros idiomas no se tocan");
        assert_eq!(
            effective("es", "El robot aprendió a abrir la puerta con una llave."),
            "es"
        );
        assert_eq!(
            effective("es", "GPT 5.6"),
            "es",
            "texto ambiguo: manda el proyecto"
        );
    }
}
