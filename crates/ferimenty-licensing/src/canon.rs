//! JSON canonico determinista.
//!
//! Decision: subconjunto estricto de RFC 8785 (JCS). Mismas reglas de JCS para claves ordenadas por
//! unidades UTF-16, sin espacios y escapes minimos; **solo enteros** con |n| <= 2^53-1 (JCS exige
//! serializar doubles con el algoritmo de ECMAScript, fuente clasica de divergencias entre
//! implementaciones; los documentos de licencias no necesitan decimales: tiempos en segundos,
//! creditos en medios creditos). Un numero no entero o fuera de rango se rechaza al firmar y al
//! verificar. Se prefiere sobre CBOR determinista porque el servidor (Node/Mongo), la web y las
//! pruebas leen JSON sin dependencias, y los vectores quedan legibles.

use crate::error::VerifyError;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Mayor entero representable sin perdida en un double IEEE-754.
pub const MAX_SAFE_INT: i64 = 9_007_199_254_740_991;

/// Serializa a bytes canonicos.
pub fn to_vec(v: &Value) -> Result<Vec<u8>, VerifyError> {
    let mut out = Vec::with_capacity(256);
    write(v, &mut out)?;
    Ok(out)
}

/// Serializa a `String` canonica.
pub fn to_string(v: &Value) -> Result<String, VerifyError> {
    // Los bytes canonicos son UTF-8 por construccion.
    Ok(String::from_utf8(to_vec(v)?).expect("utf8"))
}

/// Interpreta `bytes` y exige que ya esten en forma canonica (anti-maleabilidad).
pub fn from_canonical(bytes: &[u8]) -> Result<Value, VerifyError> {
    let v: Value =
        serde_json::from_slice(bytes).map_err(|e| VerifyError::Malformed(format!("json: {e}")))?;
    if to_vec(&v)? != bytes {
        return Err(VerifyError::NonCanonical);
    }
    Ok(v)
}

/// SHA-256 en hexadecimal minuscula.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn write(v: &Value, out: &mut Vec<u8>) -> Result<(), VerifyError> {
    match v {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Number(n) => {
            let i = if let Some(i) = n.as_i64() {
                i
            } else if let Some(u) = n.as_u64() {
                i64::try_from(u).map_err(|_| range_err())?
            } else {
                return Err(VerifyError::Malformed(
                    "numero no entero: no permitido en documentos firmados".into(),
                ));
            };
            if !(-MAX_SAFE_INT..=MAX_SAFE_INT).contains(&i) {
                return Err(range_err());
            }
            out.extend_from_slice(i.to_string().as_bytes());
        }
        Value::String(s) => write_str(s, out),
        Value::Array(a) => {
            out.push(b'[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write(x, out)?;
            }
            out.push(b']');
        }
        Value::Object(m) => {
            let mut entries: Vec<(&String, &Value)> = m.iter().collect();
            entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            out.push(b'{');
            for (i, (k, x)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_str(k, out);
                out.push(b':');
                write(x, out)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

fn range_err() -> VerifyError {
    VerifyError::Malformed("entero fuera de |n| <= 2^53-1".into())
}

fn write_str(s: &str, out: &mut Vec<u8>) {
    out.push(b'"');
    for c in s.chars() {
        match c {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\u{8}' => out.extend_from_slice(b"\\b"),
            '\t' => out.extend_from_slice(b"\\t"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\u{c}' => out.extend_from_slice(b"\\f"),
            '\r' => out.extend_from_slice(b"\\r"),
            c if (c as u32) < 0x20 => {
                out.extend_from_slice(format!("\\u{:04x}", c as u32).as_bytes());
            }
            c => {
                let mut buf = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
    out.push(b'"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sorts_keys_and_strips_whitespace() {
        let v = json!({"b": 1, "a": [true, null, "x\ny"], "\u{1F600}": 2, "\u{e000}": 3});
        // U+E000 (BMP) ordena antes que U+1F600 (par subrogado D83D..) en UTF-16: JCS, no UTF-8.
        assert_eq!(
            to_string(&v).unwrap(),
            "{\"a\":[true,null,\"x\\ny\"],\"b\":1,\"\u{1F600}\":2,\"\u{e000}\":3}"
        );
    }

    #[test]
    fn rejects_floats_and_huge_ints() {
        assert!(to_vec(&json!({"x": 1.5})).is_err());
        assert!(to_vec(&json!({"x": 1.0})).is_err());
        assert!(to_vec(&json!({"x": 9_007_199_254_740_992_i64})).is_err());
        assert!(to_vec(&json!({"x": -9_007_199_254_740_991_i64})).is_ok());
    }

    #[test]
    fn rejects_non_canonical_input() {
        assert_eq!(
            from_canonical(b"{\"a\": 1}"),
            Err(VerifyError::NonCanonical)
        );
        assert_eq!(
            from_canonical(b"{\"b\":1,\"a\":2}"),
            Err(VerifyError::NonCanonical)
        );
        assert_eq!(
            from_canonical(b"{\"a\":1,\"a\":1}"),
            Err(VerifyError::NonCanonical)
        );
        assert!(from_canonical(b"{\"a\":1,\"b\":2}").is_ok());
    }
}
