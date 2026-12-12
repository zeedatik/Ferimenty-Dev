//! Estado persistente de la cuenta en `<data_dir>/cuenta/estado.json` (0600): decisión de la persona, licencia
//! firmada, tokens del vínculo, desfase con la hora del servidor y libro de la cuota local.

use crate::files::{ensure_private_dir, write_private};
use ferimenty_licensing::quota::Ledger;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Saved {
    /// La persona ya eligió entre vincular su cuenta y seguir sin ella.
    pub decidido: bool,
    /// `true` si la instalación ya está dada de alta en Cloud.
    pub registrada: bool,
    /// `true` mientras el vínculo con una cuenta esté activo.
    pub vinculada: bool,
    /// Licencia FRL1 firmada.
    pub licencia: Option<String>,
    pub usuario: Option<String>,
    pub token_actualizacion: Option<String>,
    pub token_acceso: Option<String>,
    pub token_acceso_expira: Option<i64>,
    /// Hora del servidor menos hora local, de la última respuesta verificada.
    pub desfase: Option<i64>,
    /// Mayor instante visto (para detectar un reloj retrocedido).
    pub ultimo_visto: Option<i64>,
    pub libro: Ledger,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join("cuenta"),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn file(&self) -> PathBuf {
        self.dir.join("estado.json")
    }

    /// Ausente o corrupto = estado limpio (la identidad vive aparte y no se toca).
    pub fn load(&self) -> Saved {
        std::fs::read_to_string(self.file())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, state: &Saved) -> std::io::Result<()> {
        ensure_private_dir(&self.dir)?;
        let text = serde_json::to_vec_pretty(state).map_err(std::io::Error::other)?;
        write_private(&self.file(), &text)
    }

    /// Conjunto de claves de servicio (FKS1) guardado, público.
    pub fn load_keyset(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.join("claves.fks1"))
            .ok()
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
    }

    pub fn save_keyset(&self, token: &str) -> std::io::Result<()> {
        ensure_private_dir(&self.dir)?;
        write_private(&self.dir.join("claves.fks1"), token.as_bytes())
    }
}
