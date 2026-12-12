//! Identidad de la instalación: `install_id` aleatorio (128 bits) y clave Ed25519 del dispositivo.
//! No es una huella de hardware. Se guarda en `<data_dir>/cuenta/identidad.json` con permisos 0600.
//! MEJORA PENDIENTE: moverla al almacén seguro del sistema (Llavero de macOS, Credential Manager de Windows).

use crate::files::{ensure_private_dir, random_bytes, write_private};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use ed25519_dalek::{SigningKey, VerifyingKey};
use serde_json::{Value, json};
use std::path::Path;

pub struct Identity {
    pub install_id: String,
    signing: SigningKey,
}

impl std::fmt::Debug for Identity {
    // Nunca se imprime la clave privada.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity")
            .field("install_id", &self.install_id)
            .finish_non_exhaustive()
    }
}

impl Identity {
    pub fn from_seed(install_id: String, seed: [u8; 32]) -> Self {
        Self {
            install_id,
            signing: SigningKey::from_bytes(&seed),
        }
    }

    pub fn signing(&self) -> &SigningKey {
        &self.signing
    }

    pub fn verifying(&self) -> VerifyingKey {
        self.signing.verifying_key()
    }

    /// `claves` del contrato de Cloud. La clave de cifrado es la forma Montgomery de la misma clave, porque el
    /// sellado de la llave premium (P-9) aún no existe; ahí se separará con una clave X25519 propia.
    pub fn public_keys(&self) -> Value {
        json!({
            "firma_ed25519": B64.encode(self.verifying().as_bytes()),
            "cifrado_x25519": B64.encode(self.verifying().to_montgomery().to_bytes()),
        })
    }

    /// Lee la identidad o la crea. `Err` si el archivo existe pero está dañado: no se reemplaza en silencio
    /// (se perdería la instalación registrada).
    pub fn load_or_create(dir: &Path) -> std::io::Result<Self> {
        let path = dir.join("identidad.json");
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let v: Value = serde_json::from_str(&text).map_err(std::io::Error::other)?;
                let id = v["install_id"].as_str().unwrap_or_default().to_owned();
                let seed = v["semilla_ed25519"]
                    .as_str()
                    .and_then(|s| hex::decode(s).ok())
                    .and_then(|b| <[u8; 32]>::try_from(b).ok());
                match seed {
                    Some(seed) if id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) => {
                        Ok(Self::from_seed(id, seed))
                    }
                    _ => Err(std::io::Error::other(format!(
                        "la identidad de {} está dañada",
                        path.display()
                    ))),
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                ensure_private_dir(dir)?;
                let me = Self::from_seed(hex::encode(random_bytes::<16>()), random_bytes::<32>());
                let doc = json!({
                    "install_id": me.install_id,
                    "semilla_ed25519": hex::encode(me.signing.to_bytes()),
                });
                write_private(&path, doc.to_string().as_bytes())?;
                Ok(me)
            }
            Err(e) => Err(e),
        }
    }
}
