//! Adaptador SQLite: `ProjectRepository`, `JobRepository` y `EventStore` (docs/14 §3.5, N2c).
//!
//! - `PRAGMA user_version` + migraciones incrementales ([`MIGRATIONS`]).
//! - WAL y `busy_timeout`; las escrituras usan `BEGIN IMMEDIATE`, así varias conexiones al mismo
//!   archivo se serializan sin perder actualizaciones.
//! - Los documentos (proyecto, job, evento) se guardan como JSON en una columna `doc`; las columnas
//!   escalares (`version`, `estado`, `status`, tiempos en microsegundos) sirven para filtrar y ordenar.
//! - `seq` de eventos: contador por proyecto desde 1, asignado dentro de la transacción.

use async_trait::async_trait;
use ferimenty_domain::{
    Clock, FerimentyError, Job, JobId, NewEvent, ProgressEvent, Project, ProjectId, ProjectSummary,
};
use ferimenty_ports::{EventStore, JobRepository, ProjectRepository};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Migraciones en orden; `user_version = índice + 1` tras aplicarlas. Nunca se editan, solo se añaden.
pub const MIGRATIONS: &[&str] = &["
CREATE TABLE projects (
    id            TEXT PRIMARY KEY,
    version       INTEGER NOT NULL,
    nombre        TEXT NOT NULL,
    estado        TEXT NOT NULL,
    actualizado_us INTEGER NOT NULL,
    doc           TEXT NOT NULL
);
CREATE INDEX idx_projects_updated ON projects(actualizado_us DESC);
CREATE TABLE jobs (
    id         TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    status     TEXT NOT NULL,
    creado_us  INTEGER NOT NULL,
    doc        TEXT NOT NULL
);
CREATE INDEX idx_jobs_project ON jobs(project_id, creado_us DESC);
CREATE TABLE events (
    project_id TEXT NOT NULL,
    seq        INTEGER NOT NULL,
    ts_us      INTEGER NOT NULL,
    doc        TEXT NOT NULL,
    PRIMARY KEY (project_id, seq)
) WITHOUT ROWID;
"];

fn internal(e: impl std::fmt::Display) -> FerimentyError {
    FerimentyError::Internal(format!("sqlite: {e}"))
}

// `serde` no está permitido como dependencia directa (tabla 1.1): helpers como macros sobre `serde_json`.
macro_rules! to_json {
    ($v:expr) => {
        serde_json::to_string($v).map_err(internal)
    };
}

macro_rules! from_json {
    ($s:expr) => {
        serde_json::from_str($s).map_err(internal)
    };
}

/// Nombre estable de una variante enum serializada como string (`"borrador"`, `"running"`...).
macro_rules! enum_name {
    ($v:expr) => {
        serde_json::to_value($v).map_err(internal).map(|v| match v {
            serde_json::Value::String(s) => s,
            other => other.to_string(),
        })
    };
}

/// Repositorio SQLite compartible (`Arc<SqliteRepository>`).
pub struct SqliteRepository {
    conn: Arc<Mutex<Connection>>,
    clock: Arc<dyn Clock>,
}

impl SqliteRepository {
    /// Abre (o crea) la base en `path`, activa WAL y migra.
    pub fn open(path: impl AsRef<Path>, clock: Arc<dyn Clock>) -> Result<Self, FerimentyError> {
        let path = path.as_ref();
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(internal)?;
        }
        Self::init(Connection::open(path).map_err(internal)?, clock)
    }

    /// Base en memoria (una sola conexión); pensada para pruebas.
    pub fn open_in_memory(clock: Arc<dyn Clock>) -> Result<Self, FerimentyError> {
        Self::init(Connection::open_in_memory().map_err(internal)?, clock)
    }

    fn init(mut conn: Connection, clock: Arc<dyn Clock>) -> Result<Self, FerimentyError> {
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(internal)?;
        // En memoria devuelve "memory"; en archivo "wal". El valor no importa.
        conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))
            .map_err(internal)?;
        conn.execute_batch("PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")
            .map_err(internal)?;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            clock,
        })
    }

    /// Versión del esquema (`PRAGMA user_version`).
    pub fn schema_version(&self) -> Result<u32, FerimentyError> {
        let c = self.conn.lock().map_err(internal)?;
        c.query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(internal)
    }

    /// Ejecuta `f` con la conexión en un hilo bloqueante.
    async fn run<T, F>(&self, f: F) -> Result<T, FerimentyError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, FerimentyError> + Send + 'static,
    {
        let conn = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let mut c = conn.lock().map_err(internal)?;
            f(&mut c)
        })
        .await
        .map_err(internal)?
    }
}

fn migrate(conn: &mut Connection) -> Result<(), FerimentyError> {
    let current: u32 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(internal)?;
    let latest = MIGRATIONS.len() as u32;
    if current > latest {
        return Err(FerimentyError::Internal(format!(
            "la base tiene esquema v{current}, más nuevo que el soportado (v{latest})"
        )));
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        // Otra conexión pudo migrar mientras esperábamos el bloqueo.
        let now: u32 = tx
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(internal)?;
        if now as usize > i {
            continue;
        }
        tx.execute_batch(sql).map_err(internal)?;
        tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))
            .map_err(internal)?;
        tx.commit().map_err(internal)?;
    }
    Ok(())
}

fn tx(conn: &mut Connection) -> Result<rusqlite::Transaction<'_>, FerimentyError> {
    conn.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(internal)
}

#[async_trait]
impl ProjectRepository for SqliteRepository {
    async fn create(&self, p: &Project) -> Result<(), FerimentyError> {
        let (id, doc) = (p.id.to_string(), to_json!(p)?);
        let (nombre, estado) = (p.nombre.clone(), enum_name!(&p.estado)?);
        let (version, upd) = (p.version, p.actualizado_en.timestamp_micros());
        self.run(move |c| {
            let tx = tx(c)?;
            let old: Option<i64> = tx
                .query_row("SELECT version FROM projects WHERE id = ?1", [&id], |r| {
                    r.get(0)
                })
                .optional()
                .map_err(internal)?;
            if let Some(actual) = old {
                return Err(FerimentyError::Conflict {
                    expected: 0,
                    actual: actual as u64,
                });
            }
            tx.execute(
                "INSERT INTO projects (id, version, nombre, estado, actualizado_us, doc)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, version as i64, nombre, estado, upd, doc],
            )
            .map_err(internal)?;
            tx.commit().map_err(internal)
        })
        .await
    }

    async fn get(&self, id: &ProjectId) -> Result<Project, FerimentyError> {
        let id = id.to_string();
        self.run(move |c| {
            let row: Option<(String, i64)> = c
                .query_row(
                    "SELECT doc, version FROM projects WHERE id = ?1",
                    [&id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(internal)?;
            let (doc, version) = row.ok_or_else(|| FerimentyError::NotFound(id.clone()))?;
            let mut p: Project = from_json!(&doc)?;
            p.version = version as u64;
            Ok(p)
        })
        .await
    }

    async fn list(&self) -> Result<Vec<ProjectSummary>, FerimentyError> {
        self.run(|c| {
            let mut st = c
                .prepare("SELECT doc FROM projects ORDER BY actualizado_us DESC, id ASC")
                .map_err(internal)?;
            let docs: Vec<String> = st
                .query_map([], |r| r.get(0))
                .map_err(internal)?
                .collect::<Result<_, _>>()
                .map_err(internal)?;
            docs.iter()
                .map(|d| {
                    let p: Project = from_json!(d)?;
                    Ok(ProjectSummary {
                        id: p.id,
                        nombre: p.nombre,
                        estado: p.estado,
                        actualizado_en: p.actualizado_en,
                    })
                })
                .collect()
        })
        .await
    }

    async fn save(&self, p: &Project, expected_version: u64) -> Result<u64, FerimentyError> {
        let next = expected_version + 1;
        let mut stored = p.clone();
        stored.version = next;
        let doc = to_json!(&stored)?;
        let (id, nombre, estado) = (p.id.to_string(), p.nombre.clone(), enum_name!(&p.estado)?);
        let upd = p.actualizado_en.timestamp_micros();
        self.run(move |c| {
            let tx = tx(c)?;
            let n = tx
                .execute(
                    "UPDATE projects SET version = ?1, nombre = ?2, estado = ?3,
                            actualizado_us = ?4, doc = ?5
                     WHERE id = ?6 AND version = ?7",
                    params![
                        next as i64,
                        nombre,
                        estado,
                        upd,
                        doc,
                        id,
                        expected_version as i64
                    ],
                )
                .map_err(internal)?;
            if n == 0 {
                let actual: Option<i64> = tx
                    .query_row("SELECT version FROM projects WHERE id = ?1", [&id], |r| {
                        r.get(0)
                    })
                    .optional()
                    .map_err(internal)?;
                return Err(match actual {
                    None => FerimentyError::NotFound(id),
                    Some(a) => FerimentyError::Conflict {
                        expected: expected_version,
                        actual: a as u64,
                    },
                });
            }
            tx.commit().map_err(internal)?;
            Ok(next)
        })
        .await
    }

    async fn delete(&self, id: &ProjectId) -> Result<(), FerimentyError> {
        let id = id.to_string();
        self.run(move |c| {
            let tx = tx(c)?;
            let n = tx
                .execute("DELETE FROM projects WHERE id = ?1", [&id])
                .map_err(internal)?;
            if n == 0 {
                return Err(FerimentyError::NotFound(id));
            }
            tx.execute("DELETE FROM jobs WHERE project_id = ?1", [&id])
                .map_err(internal)?;
            tx.execute("DELETE FROM events WHERE project_id = ?1", [&id])
                .map_err(internal)?;
            tx.commit().map_err(internal)
        })
        .await
    }
}

#[async_trait]
impl JobRepository for SqliteRepository {
    async fn upsert(&self, j: &Job) -> Result<(), FerimentyError> {
        let (id, pid, doc) = (j.id.to_string(), j.project_id.to_string(), to_json!(j)?);
        let (status, creado) = (enum_name!(&j.status)?, j.creado_en.timestamp_micros());
        self.run(move |c| {
            c.execute(
                "INSERT INTO jobs (id, project_id, status, creado_us, doc)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET project_id = excluded.project_id,
                    status = excluded.status, creado_us = excluded.creado_us, doc = excluded.doc",
                params![id, pid, status, creado, doc],
            )
            .map_err(internal)?;
            Ok(())
        })
        .await
    }

    async fn get(&self, id: &JobId) -> Result<Job, FerimentyError> {
        let id = id.to_string();
        self.run(move |c| {
            let doc: Option<String> = c
                .query_row("SELECT doc FROM jobs WHERE id = ?1", [&id], |r| r.get(0))
                .optional()
                .map_err(internal)?;
            from_json!(&doc.ok_or(FerimentyError::NotFound(id))?)
        })
        .await
    }

    /// Más recientes primero (`creado_en` desc).
    async fn list_by_project(
        &self,
        id: &ProjectId,
        limit: u32,
    ) -> Result<Vec<Job>, FerimentyError> {
        let id = id.to_string();
        self.run(move |c| {
            let mut st = c
                .prepare(
                    "SELECT doc FROM jobs WHERE project_id = ?1
                     ORDER BY creado_us DESC, id ASC LIMIT ?2",
                )
                .map_err(internal)?;
            let docs: Vec<String> = st
                .query_map(params![id, limit], |r| r.get(0))
                .map_err(internal)?
                .collect::<Result<_, _>>()
                .map_err(internal)?;
            docs.iter().map(|d| from_json!(d)).collect()
        })
        .await
    }

    /// `Running` y `Queued` pasan a `Interrupted`.
    async fn mark_interrupted_on_boot(&self) -> Result<u32, FerimentyError> {
        let now = self.clock.now();
        self.run(move |c| {
            let tx = tx(c)?;
            let rows: Vec<(String, String)> = {
                let mut st = tx
                    .prepare("SELECT id, doc FROM jobs WHERE status IN ('running', 'queued')")
                    .map_err(internal)?;
                st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(internal)?
                    .collect::<Result<_, _>>()
                    .map_err(internal)?
            };
            let mut n = 0;
            for (id, doc) in rows {
                let mut j: Job = from_json!(&doc)?;
                j.status = ferimenty_domain::JobStatus::Interrupted;
                j.terminado_en = Some(now);
                tx.execute(
                    "UPDATE jobs SET status = ?1, doc = ?2 WHERE id = ?3",
                    params![enum_name!(&j.status)?, to_json!(&j)?, id],
                )
                .map_err(internal)?;
                n += 1;
            }
            tx.commit().map_err(internal)?;
            Ok(n)
        })
        .await
    }
}

#[async_trait]
impl EventStore for SqliteRepository {
    async fn append(&self, e: NewEvent) -> Result<u64, FerimentyError> {
        let ts = self.clock.now();
        self.run(move |c| {
            let tx = tx(c)?;
            let pid = e.project_id.to_string();
            let seq: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(seq), 0) + 1 FROM events WHERE project_id = ?1",
                    [&pid],
                    |r| r.get(0),
                )
                .map_err(internal)?;
            let ev = ProgressEvent {
                seq: seq as u64,
                project_id: e.project_id,
                ts,
                job_id: e.job_id,
                kind: e.kind,
            };
            tx.execute(
                "INSERT INTO events (project_id, seq, ts_us, doc) VALUES (?1, ?2, ?3, ?4)",
                params![pid, seq, ts.timestamp_micros(), to_json!(&ev)?],
            )
            .map_err(internal)?;
            tx.commit().map_err(internal)?;
            Ok(seq as u64)
        })
        .await
    }

    async fn since(
        &self,
        id: &ProjectId,
        after_seq: u64,
        limit: u32,
    ) -> Result<Vec<ProgressEvent>, FerimentyError> {
        let id = id.to_string();
        self.run(move |c| {
            let mut st = c
                .prepare(
                    "SELECT doc FROM events WHERE project_id = ?1 AND seq > ?2
                     ORDER BY seq ASC LIMIT ?3",
                )
                .map_err(internal)?;
            let docs: Vec<String> = st
                .query_map(params![id, after_seq as i64, limit], |r| r.get(0))
                .map_err(internal)?
                .collect::<Result<_, _>>()
                .map_err(internal)?;
            docs.iter().map(|d| from_json!(d)).collect()
        })
        .await
    }

    /// 0 si no hay eventos (o si la lectura falla).
    async fn last_seq(&self, id: &ProjectId) -> u64 {
        let id = id.to_string();
        self.run(move |c| {
            c.query_row(
                "SELECT COALESCE(MAX(seq), 0) FROM events WHERE project_id = ?1",
                [&id],
                |r| r.get::<_, i64>(0),
            )
            .map_err(internal)
        })
        .await
        .unwrap_or(0) as u64
    }
}
