//! Manifiesto fijado del motor de voz local: pesos con tamaño y SHA-256, herramienta `uv` con su
//! SHA-256, versión de Python y dependencias con hashes. Todo se descarga solo de las fuentes
//! indicadas aquí y solo se acepta si el hash coincide. Fuente de verdad:
//! `tools/tts-sidecar/qwen-manifest.json` (se regenera con `make_manifest.py`).

use ferimenty_domain::FerimentyError;
use serde_json::Value;

pub const MANIFEST_JSON: &str = include_str!("../../../tools/tts-sidecar/qwen-manifest.json");
pub const REQUIREMENTS_LOCK: &str =
    include_str!("../../../tools/tts-sidecar/requirements-mlx.lock");
pub const SIDECAR_PY: &str = include_str!("../../../tools/tts-sidecar/qwen_server.py");
pub const VOICES_CATALOG: &str = include_str!("../../../tools/tts-sidecar/voices/catalog.json");
pub const VOICE_QWEN_ES_F: &[u8] =
    include_bytes!("../../../tools/tts-sidecar/voices/qwen-es-f.wav");
pub const VOICE_QWEN_ES_M: &[u8] =
    include_bytes!("../../../tools/tts-sidecar/voices/qwen-es-m.wav");

pub const VOICE_QWEN_EN_RYAN: &[u8] =
    include_bytes!("../../../tools/tts-sidecar/voices/qwen-en-ryan.wav");
pub const VOICE_QWEN_EN_AIDEN: &[u8] =
    include_bytes!("../../../tools/tts-sidecar/voices/qwen-en-aiden.wav");

pub const VOICE_QWEN_EN_SERENA: &[u8] =
    include_bytes!("../../../tools/tts-sidecar/voices/qwen-en-serena.wav");

/// Servidores desde los que se acepta descargar (y redirecciones). Todo `https`.
pub const ALLOWED_HOST_SUFFIXES: [&str; 4] = [
    "huggingface.co",
    "hf.co",
    "github.com",
    "githubusercontent.com",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub model_id: String,
    pub label: String,
    pub repo: String,
    pub revision: String,
    pub license: String,
    pub files: Vec<ModelFile>,
    pub uv_version: String,
    pub uv_url: String,
    pub uv_sha256: String,
    pub uv_size: u64,
    pub python: String,
    pub mlx_audio: String,
}

fn bad(m: &str) -> FerimentyError {
    FerimentyError::Internal(format!("manifiesto de voz inválido: {m}"))
}

impl Manifest {
    pub fn embedded() -> Self {
        Self::parse(MANIFEST_JSON).expect("manifiesto embebido")
    }

    pub fn parse(json: &str) -> Result<Self, FerimentyError> {
        let v: Value = serde_json::from_str(json).map_err(|e| bad(&e.to_string()))?;
        let s = |p: &Value, k: &str| {
            p[k].as_str()
                .map(str::to_owned)
                .ok_or_else(|| bad(&format!("falta {k}")))
        };
        let model = &v["modelo"];
        let mut files = Vec::new();
        for f in model["files"].as_array().ok_or_else(|| bad("files"))? {
            let m = ModelFile {
                path: s(f, "path")?,
                size: f["size"].as_u64().ok_or_else(|| bad("size"))?,
                sha256: s(f, "sha256")?,
            };
            // Rutas relativas simples: nada de `..` ni absolutas (se concatenan al disco).
            if m.path.starts_with('/')
                || m.path.contains("..")
                || m.path.contains('\\')
                || m.sha256.len() != 64
            {
                return Err(bad(&format!("archivo {}", m.path)));
            }
            files.push(m);
        }
        Ok(Self {
            model_id: s(model, "id")?,
            label: s(model, "etiqueta")?,
            repo: s(model, "repo")?,
            revision: s(model, "revision")?,
            license: s(model, "licencia")?,
            files,
            uv_version: s(&v["uv"], "version")?,
            uv_url: s(&v["uv"], "url")?,
            uv_sha256: s(&v["uv"], "sha256")?,
            uv_size: v["uv"]["size"].as_u64().ok_or_else(|| bad("uv.size"))?,
            python: s(&v, "python")?,
            mlx_audio: s(&v, "mlx_audio")?,
        })
    }

    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn file_url(&self, f: &ModelFile) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, f.path
        )
    }
}

/// `true` si `url` es https y su servidor está en la lista permitida.
pub fn host_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    ALLOWED_HOST_SUFFIXES
        .iter()
        .any(|s| host == *s || host.ends_with(&format!(".{s}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_manifest_is_pinned_and_sane() {
        let m = Manifest::embedded();
        assert_eq!(m.revision.len(), 40);
        assert!(m.files.len() >= 10);
        assert!(m.total_bytes() > 1_000_000_000);
        assert!(m.files.iter().all(|f| f.sha256.len() == 64 && f.size > 0));
        assert!(host_allowed(&m.uv_url));
        assert!(host_allowed(&m.file_url(&m.files[0])));
        assert_eq!(m.license, "Apache-2.0");
        // Dependencias con hash obligatorio.
        assert!(REQUIREMENTS_LOCK.contains("mlx-audio==0.6.5"));
        assert!(REQUIREMENTS_LOCK.matches("--hash=sha256:").count() > 100);
    }

    #[test]
    fn only_https_known_hosts() {
        assert!(host_allowed("https://huggingface.co/x"));
        assert!(host_allowed("https://cas-bridge.xethub.hf.co/x?y=1"));
        assert!(host_allowed(
            "https://release-assets.githubusercontent.com/a"
        ));
        for bad in [
            "http://huggingface.co/x",
            "https://evil.example/huggingface.co",
            "https://huggingface.co.evil.example/x",
            "https://user@evil.example/x",
            "https://nothf.co/x",
            "file:///etc/passwd",
        ] {
            assert!(!host_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn rejects_path_traversal_in_manifest() {
        let j = MANIFEST_JSON.replace("\"config.json\"", "\"../config.json\"");
        assert!(Manifest::parse(&j).is_err());
    }
}
