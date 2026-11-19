//! Hashes de obsolescencia (docs/14 §3.1): sha256 de un JSON canónico (claves ordenadas, sin espacios).
//!
//! SHA-256 con la crate `sha2` (verificado con vectores NIST en `tests/hash.rs`).

use crate::model::{Beat, ProjectSettings, SceneState};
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
    let mut v = json!({
        "tag": SCENE_TAG,
        "spec_hash": spec_hash,
        "preset": s.estilo.preset,
        "aspecto": serde_json::to_value(s.estilo.aspecto).unwrap_or(Value::Null),
        "compiler": compiler_version,
    });
    if let Some(resolution) = s.estilo.resolucion {
        v["resolucion"] = json!(resolution);
    }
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
        .iter()
        .chain(
            b.active_split()
                .and_then(|(split, _)| split.scene_after.as_ref()),
        )
        .any(|scene| scene_png_is_stale(scene, s, compiler_version))
}

pub fn scene_png_is_stale(scene: &SceneState, s: &ProjectSettings, compiler_version: &str) -> bool {
    scene.png.as_ref().is_some_and(|png| {
        png.input_hash != scene_input_hash(&scene.spec_hash, s, compiler_version)
    })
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

/// SHA-256 en hexadecimal minúscula (crate `sha2`).
pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(data))
}
