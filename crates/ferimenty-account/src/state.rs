//! Estado persistente de la cuenta en `<data_dir>/cuenta/estado.json` (0600): decisión de la persona, licencia
//! firmada, tokens del vínculo, desfase con la hora del servidor y libro de la cuota local.

use crate::files::{ensure_private_dir, write_private};
use ferimenty_licensing::quota::Ledger;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    /// Videos con 3D por proyecto. Solo lo escriben las transacciones de [`Store::transaction`].
    pub tres_d: BTreeMap<String, Video3d>,
}

/// Un proyecto que reservó o terminó un video con 3D.
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Video3d {
    /// Día UTC de la reserva.
    pub dia: i64,
    /// Ya produjo un video: volver a ensamblarlo no cuenta.
    pub hecho: bool,
    /// Reservado con premium: no gasta el cupo gratis.
    #[serde(default)]
    pub premium: bool,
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

    /// Bloqueo entre procesos (la app y varios `mcp-stdio` comparten la carpeta). Se suelta al cerrar.
    fn lock(&self) -> std::io::Result<std::fs::File> {
        ensure_private_dir(&self.dir)?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join("estado.lock"))?;
        file.lock()?;
        Ok(file)
    }

    fn write(&self, state: &Saved) -> std::io::Result<()> {
        let text = serde_json::to_vec_pretty(state).map_err(std::io::Error::other)?;
        write_private(&self.file(), &text)
    }

    /// Guarda el estado en memoria sin pisar el cupo 3D que otro proceso haya anotado.
    pub fn save(&self, state: &Saved) -> std::io::Result<()> {
        let _lock = self.lock()?;
        let mut state = state.clone();
        if let Ok(disk) = std::fs::read_to_string(self.file())
            && let Ok(disk) = serde_json::from_str::<Saved>(&disk)
        {
            state.tres_d = disk.tres_d;
            state.ultimo_visto = state.ultimo_visto.max(disk.ultimo_visto);
        }
        self.write(&state)
    }

    /// Lee, modifica y escribe bajo el bloqueo: parte de lo que hay en disco (licencia, tokens y libro de
    /// otro proceso incluidos). `memory` solo se usa si aún no hay archivo; uno dañado es un error.
    pub fn transaction<R>(
        &self,
        memory: &Saved,
        change: impl FnOnce(&mut Saved) -> R,
    ) -> std::io::Result<R> {
        let _lock = self.lock()?;
        let mut state = match std::fs::read_to_string(self.file()) {
            Ok(text) => serde_json::from_str(&text).map_err(std::io::Error::other)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => memory.clone(),
            Err(e) => return Err(e),
        };
        let result = change(&mut state);
        self.write(&state)?;
        Ok(result)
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
