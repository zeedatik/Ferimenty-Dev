//! Normalización del texto antes de enviarlo a un motor de voz neuronal (contrato v13).
//!
//! Los motores neuronales leen mal las cifras, las siglas y los símbolos. Aquí se expanden a
//! palabras en español: números (hasta 999 999 999 999, con decimales y miles), porcentajes,
//! monedas, horas, abreviaturas comunes y siglas sin vocales o de uso deletreado. El resultado
//! solo se envía al motor: el texto del beat, su hash y los subtítulos no cambian.
//!
//! Función pura y determinista; no falla: lo que no reconoce queda tal cual.

use std::fmt::Write;

const UNITS: [&str; 30] = [
    "cero",
    "uno",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciséis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veinte",
    "veintiuno",
    "veintidós",
    "veintitrés",
    "veinticuatro",
    "veinticinco",
    "veintiséis",
    "veintisiete",
    "veintiocho",
    "veintinueve",
];
const TENS: [&str; 10] = [
    "",
    "",
    "",
    "treinta",
    "cuarenta",
    "cincuenta",
    "sesenta",
    "setenta",
    "ochenta",
    "noventa",
];
const HUNDREDS: [&str; 10] = [
    "",
    "ciento",
    "doscientos",
    "trescientos",
    "cuatrocientos",
    "quinientos",
    "seiscientos",
    "setecientos",
    "ochocientos",
    "novecientos",
];

fn below_thousand(n: u64, out: &mut String) {
    debug_assert!(n < 1000);
    if n == 100 {
        out.push_str("cien");
        return;
    }
    let (h, r) = ((n / 100) as usize, n % 100);
    if h > 0 {
        out.push_str(HUNDREDS[h]);
        if r > 0 {
            out.push(' ');
        }
    }
    if r == 0 {
        return;
    }
    if r < 30 {
        out.push_str(UNITS[r as usize]);
    } else {
        out.push_str(TENS[(r / 10) as usize]);
        if r % 10 > 0 {
            out.push_str(" y ");
            out.push_str(UNITS[(r % 10) as usize]);
        }
    }
}

/// Cardinal en español (`1_000_000` -> «un millón»). Más allá de 999 999 999 999 deletrea los dígitos.
pub fn number_to_words(n: u64) -> String {
    if n == 0 {
        return "cero".into();
    }
    if n >= 1_000_000_000_000 {
        return n
            .to_string()
            .bytes()
            .map(|d| UNITS[(d - b'0') as usize])
            .collect::<Vec<_>>()
            .join(" ");
    }
    let mut parts: Vec<String> = Vec::new();
    let groups = [
        (1_000_000_000u64, "mil millones", "mil millones"),
        (1_000_000, "millón", "millones"),
        (1_000, "mil", "mil"),
    ];
    let mut rest = n;
    for (size, one, many) in groups {
        let q = rest / size;
        rest %= size;
        if q == 0 {
            continue;
        }
        if size == 1_000_000_000 {
            // `mil millones` se compone con el cardinal del cociente.
            let mut s = String::new();
            if q > 1 {
                below_thousand(q, &mut s);
                s.push(' ');
            }
            s.push_str("mil millones");
            parts.push(s);
        } else if size == 1_000 {
            if q == 1 {
                parts.push("mil".into());
            } else {
                let mut s = String::new();
                below_thousand(q, &mut s);
                // «veintiún mil», «treinta y un mil»
                let s = apocope(&s);
                parts.push(format!("{s} mil"));
            }
        } else if q == 1 {
            parts.push(format!("un {one}"));
        } else {
            let mut s = String::new();
            below_thousand(q, &mut s);
            let s = apocope(&s);
            parts.push(format!("{s} {many}"));
        }
    }
    if rest > 0 {
        let mut s = String::new();
        below_thousand(rest, &mut s);
        parts.push(s);
    }
    parts.join(" ")
}

/// «uno» -> «un» y «veintiuno» -> «veintiún» al final de una cifra que precede a «mil»/«millones».
fn apocope(s: &str) -> String {
    if let Some(p) = s.strip_suffix("veintiuno") {
        return format!("{p}veintiún");
    }
    if let Some(p) = s.strip_suffix("uno") {
        return format!("{p}un");
    }
    s.to_string()
}

fn digits_words(d: &str) -> String {
    d.bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| UNITS[(b - b'0') as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

/// `("1.500", ",")` -> 1500; `("3,5")` -> parte entera y decimal. Devuelve palabras.
fn number_token(tok: &str) -> String {
    // Separador de miles: punto seguido de exactamente 3 dígitos (convención española).
    let thousands = tok.contains('.')
        && !tok.contains(',')
        && tok.split('.').skip(1).all(|g| g.len() == 3)
        && tok
            .split('.')
            .next()
            .is_some_and(|g| (1..=3).contains(&g.len()));
    let (int_part, frac) = if thousands {
        (tok.replace('.', ""), None)
    } else if let Some((a, b)) = tok.split_once([',', '.']) {
        (a.to_string(), Some(b.to_string()))
    } else {
        (tok.to_string(), None)
    };
    let int_part = int_part.replace(['.', ','], "");
    let mut out = match int_part.parse::<u64>() {
        Ok(n) => number_to_words(n),
        Err(_) => digits_words(&int_part),
    };
    if let Some(f) = frac.filter(|f| !f.is_empty()) {
        let _ = write!(out, " coma {}", digits_words(&f));
    }
    out
}

const ABBREVIATIONS: [(&str, &str); 26] = [
    ("Sr.", "señor"),
    ("Sra.", "señora"),
    ("Srta.", "señorita"),
    ("Dr.", "doctor"),
    ("Dra.", "doctora"),
    ("Lic.", "licenciado"),
    ("Ing.", "ingeniero"),
    ("Prof.", "profesor"),
    ("Profa.", "profesora"),
    ("Av.", "avenida"),
    ("Ud.", "usted"),
    ("Uds.", "ustedes"),
    ("etc.", "etcétera"),
    ("pág.", "página"),
    ("págs.", "páginas"),
    ("núm.", "número"),
    ("tel.", "teléfono"),
    ("aprox.", "aproximadamente"),
    ("EE. UU.", "Estados Unidos"),
    ("EE.UU.", "Estados Unidos"),
    ("p. ej.", "por ejemplo"),
    ("a. m.", "de la mañana"),
    ("a.m.", "de la mañana"),
    ("p. m.", "de la tarde"),
    ("p.m.", "de la tarde"),
    ("vs.", "contra"),
];

/// Siglas que se pronuncian letra a letra aunque tengan vocales.
const SPELLED: [&str; 20] = [
    "FBI", "CIA", "USA", "TV", "PDF", "URL", "GPS", "DNI", "ADN", "ARN", "PIB", "CEO", "IA", "UE",
    "ONG", "PC", "TDAH", "VIH", "OMS", "ATM",
];

fn letter_name(c: char) -> &'static str {
    match c.to_ascii_uppercase() {
        'A' => "a",
        'B' => "be",
        'C' => "ce",
        'D' => "de",
        'E' => "e",
        'F' => "efe",
        'G' => "ge",
        'H' => "hache",
        'I' => "i",
        'J' => "jota",
        'K' => "ka",
        'L' => "ele",
        'M' => "eme",
        'N' => "ene",
        'Ñ' => "eñe",
        'O' => "o",
        'P' => "pe",
        'Q' => "cu",
        'R' => "erre",
        'S' => "ese",
        'T' => "te",
        'U' => "u",
        'V' => "uve",
        'W' => "uve doble",
        'X' => "equis",
        'Y' => "ye",
        'Z' => "zeta",
        _ => "",
    }
}

fn is_vowel(c: char) -> bool {
    matches!(c, 'A' | 'E' | 'I' | 'O' | 'U' | 'Á' | 'É' | 'Í' | 'Ó' | 'Ú')
}

fn spell(word: &str) -> String {
    word.chars()
        .map(letter_name)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn should_spell(word: &str) -> bool {
    let n = word.chars().count();
    if !(2..=6).contains(&n) || !word.chars().all(|c| c.is_alphabetic() && c.is_uppercase()) {
        return false;
    }
    SPELLED.contains(&word) || !word.chars().any(is_vowel)
}

fn symbols(text: &str) -> String {
    let mut s = text.to_string();
    for (from, to) in [
        ("…", "..."),
        ("\u{a0}", " "),
        ("–", ", "),
        ("—", ", "),
        ("«", "\""),
        ("»", "\""),
        ("“", "\""),
        ("”", "\""),
        ("’", "'"),
        ("*", ""),
        ("_", " "),
        ("#", " "),
        ("~", ""),
        ("`", ""),
    ] {
        s = s.replace(from, to);
    }
    s
}

fn replace_abbreviations(text: &str) -> String {
    let mut s = text.to_string();
    for (abbr, full) in ABBREVIATIONS {
        let mut out = String::with_capacity(s.len());
        let mut rest = s.as_str();
        while let Some(i) = rest.find(abbr) {
            let before_ok = rest[..i]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            let after = &rest[i + abbr.len()..];
            // El punto de la abreviatura ya está en `abbr`; exige límite de palabra por delante.
            let after_ok = after.chars().next().is_none_or(|c| !c.is_alphanumeric());
            out.push_str(&rest[..i]);
            if before_ok && (after_ok || abbr.ends_with('.')) {
                out.push_str(full);
            } else {
                out.push_str(abbr);
            }
            rest = after;
        }
        out.push_str(rest);
        s = out;
    }
    s
}

/// Un token es una "palabra" de letras o dígitos con separadores internos (`1.500`, `3,5`).
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\''
}

/// Normaliza el texto de una narración para un motor de voz neuronal.
pub fn normalize_for_speech(text: &str) -> String {
    let t = replace_abbreviations(&symbols(text));
    let chars: Vec<char> = t.chars().collect();
    let mut out = String::with_capacity(t.len() + 32);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            // Número con separadores internos: dígitos (. o ,) dígitos...
            let mut j = i;
            while j < chars.len() {
                let d = chars[j];
                let internal = (d == '.' || d == ',')
                    && j + 1 < chars.len()
                    && chars[j + 1].is_ascii_digit()
                    && j > i;
                if d.is_ascii_digit() || internal {
                    j += 1;
                } else {
                    break;
                }
            }
            let tok: String = chars[i..j].iter().collect();
            // Hora «10:30».
            if j + 2 < chars.len()
                && chars[j] == ':'
                && chars[j + 1].is_ascii_digit()
                && chars[j + 2].is_ascii_digit()
                && !tok.contains(['.', ','])
            {
                let min: String = chars[j + 1..j + 3].iter().collect();
                let m: u64 = min.parse().unwrap_or(0);
                out.push_str(&number_token(&tok));
                if m > 0 {
                    out.push(' ');
                    out.push_str(&number_to_words(m));
                }
                i = j + 3;
                continue;
            }
            out.push_str(&number_token(&tok));
            // Unidad que sigue: % y monedas.
            let mut k = j;
            while k < chars.len() && chars[k] == ' ' {
                k += 1;
            }
            if k < chars.len() && chars[k] == '%' {
                out.push_str(" por ciento");
                i = k + 1;
                continue;
            }
            i = j;
            continue;
        }
        if matches!(c, '$' | '€') && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
            // «$5» -> «5 dólares»: se reordena leyendo el número y luego la moneda.
            let mut j = i + 1;
            while j < chars.len()
                && (chars[j].is_ascii_digit()
                    || ((chars[j] == '.' || chars[j] == ',')
                        && j + 1 < chars.len()
                        && chars[j + 1].is_ascii_digit()))
            {
                j += 1;
            }
            let tok: String = chars[i + 1..j].iter().collect();
            out.push_str(&number_token(&tok));
            out.push_str(if c == '$' { " dólares" } else { " euros" });
            i = j;
            continue;
        }
        if c == '%' {
            out.push_str(" por ciento");
            i += 1;
            continue;
        }
        if c == '&' {
            out.push_str(" y ");
            i += 1;
            continue;
        }
        if c.is_alphabetic() && c.is_uppercase() {
            let mut j = i;
            while j < chars.len() && is_word_char(chars[j]) {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            if should_spell(&word) {
                out.push_str(&spell(&word));
            } else {
                out.push_str(&word);
            }
            i = j;
            continue;
        }
        out.push(c);
        i += 1;
    }
    finish(&out)
}

/// Espacios, puntuación y cierre de frase: el motor respira donde hay coma y punto.
fn finish(s: &str) -> String {
    let mut t = String::with_capacity(s.len());
    let mut last_space = true;
    for c in s.chars() {
        let c = if c.is_control() { ' ' } else { c };
        if c.is_whitespace() {
            if !last_space {
                t.push(' ');
            }
            last_space = true;
        } else {
            t.push(c);
            last_space = false;
        }
    }
    let mut t = t
        .trim()
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace(" ;", ";")
        .replace(" :", ":")
        .replace(",,", ",")
        .replace("(", ", ")
        .replace(")", ", ")
        .replace(" ,", ",")
        .replace("  ", " ");
    // Cierra con punto si no termina en puntuación (el motor marca mejor la caída final).
    if let Some(last) = t.trim_end().chars().next_back()
        && !matches!(last, '.' | '!' | '?' | '…' | ';' | ':')
    {
        let trimmed = t.trim_end_matches([',', ' ']).to_string();
        t = format!("{trimmed}.");
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cardinals() {
        let cases = [
            (0, "cero"),
            (1, "uno"),
            (16, "dieciséis"),
            (21, "veintiuno"),
            (31, "treinta y uno"),
            (100, "cien"),
            (101, "ciento uno"),
            (999, "novecientos noventa y nueve"),
            (1000, "mil"),
            (1001, "mil uno"),
            (2026, "dos mil veintiséis"),
            (21_000, "veintiún mil"),
            (31_500, "treinta y un mil quinientos"),
            (1_000_000, "un millón"),
            (2_500_000, "dos millones quinientos mil"),
            (1_000_000_000, "mil millones"),
            (3_000_000_000, "tres mil millones"),
        ];
        for (n, w) in cases {
            assert_eq!(number_to_words(n), w, "{n}");
        }
    }

    #[test]
    fn numbers_percent_money_time() {
        assert_eq!(
            normalize_for_speech("Nacieron 1.500 personas en 2026."),
            "Nacieron mil quinientos personas en dos mil veintiséis."
        );
        assert_eq!(
            normalize_for_speech("El 7% sube"),
            "El siete por ciento sube."
        );
        assert_eq!(
            normalize_for_speech("Mide 3,5 metros"),
            "Mide tres coma cinco metros."
        );
        assert_eq!(
            normalize_for_speech("Cuesta $20."),
            "Cuesta veinte dólares."
        );
        assert_eq!(
            normalize_for_speech("A las 10:30 llega"),
            "A las diez treinta llega."
        );
    }

    #[test]
    fn acronyms_and_abbreviations() {
        assert_eq!(
            normalize_for_speech("El FBI y la ONU hablan"),
            "El efe be i y la ONU hablan."
        );
        assert_eq!(
            normalize_for_speech("El Dr. Pérez dijo etc."),
            "El doctor Pérez dijo etcétera."
        );
        assert_eq!(
            normalize_for_speech("La OMS y el PIB"),
            "La o eme ese y el pe i be."
        );
    }

    #[test]
    fn punctuation_and_symbols() {
        assert_eq!(
            normalize_for_speech("Hola   *mundo* — qué bien…"),
            "Hola mundo, qué bien..."
        );
        assert_eq!(normalize_for_speech("sin punto final"), "sin punto final.");
        assert_eq!(normalize_for_speech(""), "");
        // Entradas hostiles: no deben fallar ni dejar controles.
        let hostile = normalize_for_speech("\0\u{7}9999999999999999999999 %%% $$$ ###");
        assert!(!hostile.chars().any(char::is_control));
    }

    #[test]
    fn deterministic() {
        let a = normalize_for_speech("En 1990, el 12% de 3.000.000 de personas");
        assert_eq!(
            a,
            normalize_for_speech("En 1990, el 12% de 3.000.000 de personas")
        );
        assert!(a.contains("mil novecientos noventa"));
        assert!(a.contains("tres millones"));
    }
}
