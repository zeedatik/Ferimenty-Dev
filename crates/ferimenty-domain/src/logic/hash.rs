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
        "voz": serde_json::to_value(b.voz.as_ref().unwrap_or(&s.voz)).unwrap_or(Value::Null),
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

/// Huella de un contenido grande, por trozos.
pub fn sha256_read(mut from: impl std::io::Read) -> std::io::Result<String> {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    let mut buf = vec![0; 1 << 20];
    loop {
        match from.read(&mut buf)? {
            0 => return Ok(hex::encode(hash.finalize())),
            n => hash.update(&buf[..n]),
        }
    }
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
        // La v26 cambió figuras y fondos locales y la v27 los actores no humanos. El SVG
        // completo sin fondo asistido sigue la misma ruta de captura desde la v25.
        let same_external_renderer = compiler_version == "scene-compiler/27"
            && scene.spec.art.is_some()
            && scene.spec.bg.assistance.is_none()
            && scene.spec.bg.local_png.is_none();
        png.input_hash != scene_input_hash(&scene.spec_hash, s, compiler_version)
            && !(same_external_renderer
                && ["scene-compiler/25", "scene-compiler/26"]
                    .iter()
                    .any(|old| png.input_hash == scene_input_hash(&scene.spec_hash, s, old)))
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

/// Hash canónico del texto de un guion (invalidación de la memoria extraída): fin de línea LF,
/// espacios finales recortados y líneas en blanco consecutivas reducidas a una. Un cambio solo de
/// espacios o saltos de línea no altera el hash. (No normaliza Unicode a NFC: sin dependencia nueva.)
pub fn script_text_hash(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(&line);
        out.push('\n');
    }
    sha256_hex(format!("ferimenty.script.v1\n{}", out.trim()).as_bytes())
}

#[cfg(test)]
mod script_hash_tests {
    use super::script_text_hash;

    #[test]
    fn only_whitespace_changes_keep_the_hash() {
        let a = "Hola Marta.  \r\n\r\n\r\nAdiós.\n";
        let b = "Hola Marta.\n\nAdiós.";
        assert_eq!(script_text_hash(a), script_text_hash(b));
        assert_ne!(
            script_text_hash(a),
            script_text_hash("Hola Marta.\n\nAdiós!")
        );
    }
}
