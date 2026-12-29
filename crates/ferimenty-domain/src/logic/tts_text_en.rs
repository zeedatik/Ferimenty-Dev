//! Lo mismo que `tts_text`, pero para narraciones en inglés: cifras, años, porcentajes, dólares y siglas se
//! escriben con palabras en inglés antes de llegar al motor de voz. Función pura; lo que no reconoce queda igual.

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const SCALES: [&str; 5] = ["", " thousand", " million", " billion", " trillion"];
/// Siglas que se dicen como una palabra y no deletreadas.
const AS_WORDS: &[&str] = &[
    "NASA", "NATO", "LASER", "RADAR", "SCUBA", "OPEC", "UNESCO", "UNICEF", "COVID", "AI", "OK",
    "FIFA", "WIFI", "LEGO", "PIN",
];

fn below_thousand(n: u64, out: &mut String) {
    let hundreds = n / 100;
    let rest = n % 100;
    if hundreds > 0 {
        out.push_str(ONES[hundreds as usize]);
        out.push_str(" hundred");
        if rest > 0 {
            out.push_str(" and ");
        }
    }
    match rest {
        0 => {}
        1..=19 => out.push_str(ONES[rest as usize]),
        _ => {
            out.push_str(TENS[(rest / 10) as usize]);
            if !rest.is_multiple_of(10) {
                out.push('-');
                out.push_str(ONES[(rest % 10) as usize]);
            }
        }
    }
}

/// `104` -> «one hundred and four»; hasta 999 999 999 999 999.
pub fn number_to_words(n: u64) -> String {
    if n == 0 {
        return "zero".into();
    }
    let mut parts: Vec<String> = Vec::new();
    let mut rest = n;
    let mut scale = 0;
    while rest > 0 && scale < SCALES.len() {
        let chunk = rest % 1000;
        if chunk > 0 {
            let mut s = String::new();
            below_thousand(chunk, &mut s);
            s.push_str(SCALES[scale]);
            parts.push(s);
        }
        rest /= 1000;
        scale += 1;
    }
    parts.reverse();
    // «one million and five» solo cuando lo que sigue es menor que cien.
    let joined = parts.join(" ");
    if n >= 1000 && n % 1000 < 100 && !n.is_multiple_of(1000) {
        return joined.replacen(
            &format!(" {}", number_to_words(n % 1000)),
            &format!(" and {}", number_to_words(n % 1000)),
            1,
        );
    }
    joined
}

/// Año de cuatro cifras como se dice: 1905 «nineteen oh five», 2026 «twenty twenty-six», 2005 «two thousand five».
fn year_to_words(y: u64) -> String {
    if (2000..=2009).contains(&y) {
        return if y == 2000 {
            "two thousand".into()
        } else {
            format!("two thousand {}", number_to_words(y - 2000))
        };
    }
    let (a, b) = (y / 100, y % 100);
    let tail = match b {
        0 => "hundred".to_string(),
        1..=9 => format!("oh {}", ONES[b as usize]),
        _ => number_to_words(b),
    };
    format!("{} {tail}", number_to_words(a))
}

fn digits_to_words(digits: &str) -> String {
    digits
        .chars()
        .filter_map(|c| c.to_digit(10))
        .map(|d| ONES[d as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

/// Un número con separadores («1,200», «3.5», «2026») dicho en inglés.
fn token_to_words(tok: &str) -> Option<String> {
    let (int_part, dec_part) = match tok.rsplit_once('.') {
        Some((i, d)) if !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()) => (i, Some(d)),
        _ => (tok, None),
    };
    let groups_ok = int_part.contains(',')
        && int_part
            .split(',')
            .skip(1)
            .all(|g| g.len() == 3 && g.chars().all(|c| c.is_ascii_digit()));
    let plain: String = if groups_ok {
        int_part.replace(',', "")
    } else {
        int_part.to_string()
    };
    if plain.is_empty() || !plain.chars().all(|c| c.is_ascii_digit()) || plain.len() > 15 {
        return None;
    }
    let n: u64 = plain.parse().ok()?;
    let mut words =
        if dec_part.is_none() && !groups_ok && plain.len() == 4 && (1100..=2099).contains(&n) {
            year_to_words(n)
        } else if plain.len() > 1 && plain.starts_with('0') {
            digits_to_words(&plain)
        } else {
            number_to_words(n)
        };
    if let Some(d) = dec_part {
        words.push_str(" point ");
        words.push_str(&digits_to_words(d));
    }
    Some(words)
}

fn spell(word: &str) -> String {
    word.chars()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Normaliza una narración en inglés para el motor de voz.
pub fn normalize_for_speech(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 32);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // «$1,200» -> «one thousand two hundred dollars»
        if c == '$' && chars.get(i + 1).is_some_and(char::is_ascii_digit) {
            let mut j = i + 1;
            while j < chars.len()
                && (chars[j].is_ascii_digit()
                    || ((chars[j] == ',' || chars[j] == '.')
                        && chars.get(j + 1).is_some_and(char::is_ascii_digit)))
            {
                j += 1;
            }
            let tok: String = chars[i + 1..j].iter().collect();
            if let Some(w) = token_to_words(&tok) {
                out.push_str(&w);
                out.push_str(if tok == "1" { " dollar" } else { " dollars" });
                i = j;
                continue;
            }
        }
        if c.is_ascii_digit() {
            let mut j = i;
            while j < chars.len()
                && (chars[j].is_ascii_digit()
                    || ((chars[j] == ',' || chars[j] == '.')
                        && j > i
                        && chars.get(j + 1).is_some_and(char::is_ascii_digit)))
            {
                j += 1;
            }
            let tok: String = chars[i..j].iter().collect();
            if let Some(w) = token_to_words(&tok) {
                out.push_str(&w);
                i = j;
                if chars.get(i) == Some(&'%') {
                    out.push_str(" percent");
                    i += 1;
                }
                continue;
            }
        }
        // Siglas en mayúsculas: «GPT» -> «G P T»; las que se dicen como palabra se dejan.
        if c.is_ascii_uppercase() && (i == 0 || !chars[i - 1].is_alphanumeric()) {
            let mut j = i;
            while j < chars.len() && chars[j].is_ascii_uppercase() {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            let ends_word = chars.get(j).is_none_or(|n| !n.is_alphabetic());
            if (2..=5).contains(&word.len()) && ends_word && !AS_WORDS.contains(&word.as_str()) {
                out.push_str(&spell(&word));
                i = j;
                continue;
            }
        }
        match c {
            '&' => {
                // Con espacios alrededor basta «and»; pegado a letras («R&D») lleva sus propios espacios.
                if i > 0 && !chars[i - 1].is_whitespace() {
                    out.push(' ');
                }
                out.push_str("and");
                if chars.get(i + 1).is_some_and(|n| !n.is_whitespace()) {
                    out.push(' ');
                }
            }
            '%' => out.push_str(" percent"),
            // «GPT-5.6»: el guion entre sigla y cifra es una pausa, no «menos».
            '-' if chars.get(i + 1).is_some_and(|n| n.is_ascii_digit())
                && i > 0
                && chars[i - 1].is_alphabetic() =>
            {
                out.push(' ')
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_said_in_english() {
        assert_eq!(number_to_words(0), "zero");
        assert_eq!(number_to_words(104), "one hundred and four");
        assert_eq!(number_to_words(120), "one hundred and twenty");
        assert_eq!(number_to_words(21), "twenty-one");
        assert_eq!(number_to_words(1000), "one thousand");
        assert_eq!(number_to_words(1205), "one thousand two hundred and five");
        assert_eq!(
            number_to_words(2_500_000),
            "two million five hundred thousand"
        );
        assert_eq!(number_to_words(1_000_005), "one million and five");
    }

    #[test]
    fn the_case_codex_had_to_fix_by_hand_now_just_works() {
        assert_eq!(
            normalize_for_speech("It spent 104 of its 120 minutes."),
            "It spent one hundred and four of its one hundred and twenty minutes."
        );
        assert_eq!(
            normalize_for_speech("Then came GPT-5.6."),
            "Then came G P T five point six."
        );
    }

    #[test]
    fn years_decimals_money_and_percent() {
        assert_eq!(normalize_for_speech("In 2026"), "In twenty twenty-six");
        assert_eq!(normalize_for_speech("In 1905"), "In nineteen oh five");
        assert_eq!(normalize_for_speech("In 2005"), "In two thousand five");
        assert_eq!(
            normalize_for_speech("It is 3.5 meters"),
            "It is three point five meters"
        );
        assert_eq!(
            normalize_for_speech("It costs $1,200"),
            "It costs one thousand two hundred dollars"
        );
        assert_eq!(normalize_for_speech("Only $1"), "Only one dollar");
        assert_eq!(
            normalize_for_speech("About 15% of 1,500 users"),
            "About fifteen percent of one thousand five hundred users"
        );
        assert_eq!(normalize_for_speech("Rock & roll"), "Rock and roll");
    }

    #[test]
    fn acronyms_are_spelled_unless_they_are_words() {
        assert_eq!(
            normalize_for_speech("The CPU and the GPU"),
            "The C P U and the G P U"
        );
        assert_eq!(normalize_for_speech("NASA built it"), "NASA built it");
        assert_eq!(normalize_for_speech("I like AI"), "I like AI");
        assert_eq!(normalize_for_speech("Hello World"), "Hello World");
        assert_eq!(normalize_for_speech("A big dog"), "A big dog");
    }
}
