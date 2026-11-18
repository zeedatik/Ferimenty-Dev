//! Hashes de obsolescencia (docs/14 §3.1): sha256 de un JSON canónico (claves ordenadas, sin espacios).
//!
//! SHA-256 propio (FIPS 180-4, verificado con vectores NIST en los tests) para no tocar el manifest del
//! crate (propiedad del slice A). Si A habilita `sha2` (ya permitido en docs/14 §1.1) puede sustituirse
//! `sha256_hex` sin cambiar nada más.

use crate::model::{Beat, ProjectSettings};
use serde_json::{Value, json};

/// Prefijos de dominio para que dos hashes de tipos distintos nunca colisionen.
const AUDIO_TAG: &str = "ferimenty.audio.v1";
const SCENE_TAG: &str = "ferimenty.scene.v1";

/// H(texto_narracion, voz, idioma, version_adaptador_tts)
pub fn audio_input_hash(b: &Beat, s: &ProjectSettings, tts_version: &str) -> String {
    let v = json!({
        "tag": AUDIO_TAG,
        "texto": b.texto_narracion.trim(),
        "voz": serde_json::to_value(&s.voz).unwrap_or(Value::Null),
        "idioma": s.idioma,
        "tts": tts_version,
    });
    hash_json(&v)
}

/// H(spec_hash, preset, aspecto, version_compilador)
pub fn scene_input_hash(spec_hash: &str, s: &ProjectSettings, compiler_version: &str) -> String {
    let v = json!({
        "tag": SCENE_TAG,
        "spec_hash": spec_hash,
        "preset": s.estilo.preset,
        "aspecto": serde_json::to_value(s.estilo.aspecto).unwrap_or(Value::Null),
        "compiler": compiler_version,
    });
    hash_json(&v)
}

/// ¿El audio del beat quedó obsoleto respecto a su texto/voz/idioma/adaptador actuales?
/// Sin audio no hay nada obsoleto (devuelve `false`).
pub fn audio_is_stale(b: &Beat, s: &ProjectSettings, tts_version: &str) -> bool {
    b.audio
        .as_ref()
        .is_some_and(|a| a.input_hash != audio_input_hash(b, s, tts_version))
}

/// ¿El PNG del beat quedó obsoleto? Sin PNG no hay nada obsoleto (devuelve `false`).
pub fn png_is_stale(b: &Beat, s: &ProjectSettings, compiler_version: &str) -> bool {
    b.escena
        .as_ref()
        .and_then(|e| e.png.as_ref().map(|p| (e, p)))
        .is_some_and(|(e, p)| p.input_hash != scene_input_hash(&e.spec_hash, s, compiler_version))
}

/// Hash (hex) del JSON canónico de `v`.
pub fn hash_json(v: &Value) -> String {
    sha256_hex(canonical_json(v).as_bytes())
}

/// JSON canónico: claves de objeto ordenadas lexicográficamente, sin espacios. Determinista.
pub fn canonical_json(v: &Value) -> String {
    let mut out = String::new();
    write_canonical(v, &mut out);
    out
}

fn write_canonical(v: &Value, out: &mut String) {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                write_canonical(&m[k], out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(x, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 en hexadecimal minúscula.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, b) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}
