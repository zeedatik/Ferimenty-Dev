//! Shared Spanish phone track validation for the core and the external renderer.
pub fn viseme(phone: &str) -> Option<u8> {
    Some(match phone {
        "sil" | "sp" | "m" | "b" | "p" => 0,
        "e" | "ɛ" | "k" | "g" | "ɡ" | "x" | "ɣ" => 1,
        "o" | "ɔ" => 2,
        "a" | "ɑ" => 3,
        "f" | "v" | "β" | "β̞" => 4,
        "i" | "j" | "ʝ" => 5,
        "u" | "w" => 6,
        "s" | "z" | "θ" | "t" | "d" | "ð" | "ð̞" | "n" | "l" | "ɲ" | "ɾ" | "r" | "tʃ" | "ʃ"
        | "ŋ" | "ɟʝ" | "ʎ" => 7,
        _ => return None,
    })
}

pub fn valid(phones: &[(u32, u32, String)], duration: u32) -> bool {
    phones.len() <= 1024
        && phones.windows(2).all(|w| w[0].1 <= w[1].0)
        && phones
            .iter()
            .all(|(a, b, p)| a < b && *b <= duration && viseme(p).is_some())
}
