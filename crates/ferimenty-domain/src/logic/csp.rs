//! ENT-2: política de seguridad de contenido (CSP) del HTML que se captura con Chromium.
//!
//! Las escenas se compilan a un HTML autocontenido: sin red, sin recursos externos y con a lo sumo
//! unos scripts constantes (métricas del DOM y, en el motor animado, el runtime de movimiento). La
//! política los autoriza **por hash** (`'sha256-...'`), de modo que cualquier otro `<script>` o
//! manejador `on*` que llegara al DOM (por un escape que faltara) no se ejecuta.

use sha2::{Digest, Sha256};

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(B64[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Fuente CSP (`'sha256-<base64>'`) de un script en línea; `js` debe ser el texto exacto entre
/// `<script>` y `</script>`.
pub fn script_hash_source(js: &str) -> String {
    format!("'sha256-{}'", base64(&Sha256::digest(js.as_bytes())))
}

/// Marcador que sigue a `script-src ` en la meta de la escena.
const SCRIPT_SRC: &str = "script-src ";

/// `<meta>` con la política de la escena. `script_hashes`: fuentes de [`script_hash_source`].
pub fn scene_meta(script_hashes: &[String]) -> String {
    format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; \
{SCRIPT_SRC}{}; style-src 'unsafe-inline'; img-src 'none'; font-src 'none'; connect-src 'none'; \
media-src 'none'; object-src 'none'; frame-src 'none'; worker-src 'none'; base-uri 'none'; \
form-action 'none'\">",
        script_hashes.join(" ")
    )
}

/// Añade hashes a la política de un HTML ya compilado (motor animado). Si el HTML no trae la meta,
/// lo devuelve igual.
pub fn allow_scripts(html: &str, extra_hashes: &[String]) -> String {
    match html.find(SCRIPT_SRC) {
        Some(i) => {
            let at = i + SCRIPT_SRC.len();
            format!("{}{} {}", &html[..at], extra_hashes.join(" "), &html[at..])
        }
        None => html.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_known_vectors() {
        assert_eq!(
            script_hash_source(""),
            "'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='"
        );
        assert_eq!(
            script_hash_source("abc"),
            "'sha256-ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0='"
        );
    }

    #[test]
    fn policy_is_closed_by_default_and_extensible() {
        let m = scene_meta(&[script_hash_source("a")]);
        for needle in [
            "default-src 'none'",
            "connect-src 'none'",
            "base-uri 'none'",
            "form-action 'none'",
            "img-src 'none'",
        ] {
            assert!(m.contains(needle), "{needle}");
        }
        assert!(!m.contains("unsafe-eval"));
        let more = allow_scripts(&m, &[script_hash_source("b")]);
        assert!(more.contains(&format!(
            "script-src {} {}",
            script_hash_source("b"),
            script_hash_source("a")
        )));
    }
}
