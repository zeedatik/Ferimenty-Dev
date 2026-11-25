//! Codificación `application/x-www-form-urlencoded` mínima (reqwest sin la característica `form`).

fn push_encoded(out: &mut String, s: &str) {
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
}

/// `k1=v1&k2=v2` con claves y valores escapados (las claves de Stripe llevan corchetes).
pub(crate) fn encode(pairs: &[(&str, &str)]) -> String {
    let mut out = String::new();
    for (i, (k, v)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push('&');
        }
        push_encoded(&mut out, k);
        out.push('=');
        push_encoded(&mut out, v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn escapes_brackets_spaces_and_unicode() {
        assert_eq!(
            encode(&[("line_items[0][price]", "price_1"), ("a", "b c&d=é")]),
            "line_items%5B0%5D%5Bprice%5D=price_1&a=b%20c%26d%3D%C3%A9"
        );
    }
}
