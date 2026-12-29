//! Qué procesos de Ferimenty comparten una carpeta de datos (la app abierta y cada IA conectada por MCP son procesos
//! distintos). El sistema suelta el cerrojo aunque el proceso muera de golpe.

use std::fs::File;
use std::path::Path;

pub struct Presence {
    _held: Option<File>,
    /// Nadie más usaba la carpeta al empezar: los trabajos que siguen «en curso» son de procesos muertos.
    pub alone: bool,
}

impl Presence {
    pub fn announce(data_dir: &Path) -> Self {
        let open = || {
            File::options()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(data_dir.join("en-uso.lock"))
        };
        let Ok(file) = open() else {
            return Self {
                _held: None,
                alone: true,
            };
        };
        let alone = !matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock));
        let _ = file.unlock();
        let held = file.lock_shared().is_ok();
        Self {
            _held: held.then_some(file),
            alone,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Presence;

    #[test]
    fn only_the_first_process_is_alone() {
        let dir = tempfile::tempdir().unwrap();
        let first = Presence::announce(dir.path());
        assert!(first.alone);
        let second = Presence::announce(dir.path());
        assert!(!second.alone);
        drop((first, second));
        assert!(Presence::announce(dir.path()).alone);
    }
}
