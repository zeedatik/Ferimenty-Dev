//! Descarga bajo demanda del motor de voz: pesos con hash (reanudable, con progreso) y entorno de
//! Python aislado y versionado, gestionado por la app (nada global del sistema).
//!
//! Cadena de suministro: URLs y hashes salen del manifiesto fijado; solo `https` y servidores de
//! la lista; cada archivo se verifica por SHA-256 antes de usarse; el entorno se instala con
//! `uv pip install --require-hashes --no-deps --only-binary :all:` (sin compilar ni ejecutar
//! `setup.py`); ningún código remoto se ejecuta al descargar.

use crate::manifest::{Manifest, REQUIREMENTS_LOCK, host_allowed};
use ferimenty_domain::FerimentyError;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

fn ext(m: impl Into<String>) -> FerimentyError {
    FerimentyError::External {
        service: "tts-qwen".into(),
        message: m.into(),
        retryable: false,
    }
}

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

/// Carpetas del motor (todas bajo la carpeta de datos de la app).
#[derive(Clone, Debug)]
pub struct Paths {
    /// `…/Ferimenty/models`
    pub models_dir: PathBuf,
    /// `…/Ferimenty/voice-runtime`
    pub runtime_dir: PathBuf,
}

impl Paths {
    pub fn model_dir(&self, m: &Manifest) -> PathBuf {
        self.models_dir.join(&m.model_id)
    }
    pub fn venv(&self) -> PathBuf {
        self.runtime_dir.join("venv")
    }
    pub fn venv_python(&self) -> PathBuf {
        if cfg!(windows) {
            self.venv().join("Scripts").join("python.exe")
        } else {
            self.venv().join("bin").join("python")
        }
    }
    pub fn uv_dir(&self, m: &Manifest) -> PathBuf {
        self.runtime_dir.join(format!("uv-{}", m.uv_version))
    }
    pub fn uv_bin(&self, m: &Manifest) -> PathBuf {
        self.uv_dir(m)
            .join("uv-aarch64-apple-darwin")
            .join(if cfg!(windows) { "uv.exe" } else { "uv" })
    }
    pub fn sidecar_dir(&self) -> PathBuf {
        self.runtime_dir.join("sidecar")
    }
    fn weights_marker(&self, m: &Manifest) -> PathBuf {
        self.model_dir(m).join(".verified")
    }
    fn runtime_marker(&self) -> PathBuf {
        self.runtime_dir.join("runtime.json")
    }
}

fn lock_fingerprint_for(m: &Manifest, lock: &str) -> String {
    let mut h = Sha256::new();
    h.update(lock.as_bytes());
    h.update(m.python.as_bytes());
    h.update(m.uv_version.as_bytes());
    hex(&h.finalize())
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Pesos completos y verificados (marca escrita tras verificar todos los hashes) con el tamaño
/// esperado en disco. Es barato: no vuelve a calcular hashes.
pub fn weights_ready(p: &Paths, m: &Manifest) -> bool {
    let Ok(mark) = std::fs::read_to_string(p.weights_marker(m)) else {
        return false;
    };
    mark.trim() == m.revision
        && m.files.iter().all(|f| {
            std::fs::metadata(p.model_dir(m).join(&f.path)).is_ok_and(|md| md.len() == f.size)
        })
}

/// Entorno de Python instalado con las dependencias de este manifiesto.
pub fn runtime_ready(p: &Paths, m: &Manifest) -> bool {
    runtime_ready_with(p, m, REQUIREMENTS_LOCK)
}

/// Como `runtime_ready`, con las dependencias fijadas de otro motor (la difusión local).
pub fn runtime_ready_with(p: &Paths, m: &Manifest, lock: &str) -> bool {
    std::fs::read_to_string(p.runtime_marker())
        .is_ok_and(|s| s.trim() == lock_fingerprint_for(m, lock))
        && p.venv_python().is_file()
}

/// Cliente de descargas: https, redirecciones solo hacia servidores permitidos.
fn http_client() -> Result<reqwest::Client, FerimentyError> {
    let policy = reqwest::redirect::Policy::custom(|a| {
        if a.previous().len() >= 8 {
            a.error("demasiadas redirecciones")
        } else if host_allowed(a.url().as_str()) {
            a.follow()
        } else {
            a.error("redirección a un servidor no permitido")
        }
    });
    reqwest::Client::builder()
        .redirect(policy)
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .user_agent("ferimenty-voice-installer")
        .build()
        .map_err(|e| ext(e.to_string()))
}

/// Contador de progreso compartido con el estado.
pub trait Progress: Send + Sync {
    fn add(&self, bytes: u64);
    fn set_file(&self, name: &str);
    fn set_phase(&self, phase: &str);
}

/// Descarga `url` a `dest` con reanudación (`.part` + `Range`), hash y tamaño verificados. Si el
/// archivo ya está completo y su hash coincide, no vuelve a descargarlo (cuenta su tamaño como hecho).
pub async fn download_verified(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    size: u64,
    sha256: &str,
    progress: &dyn Progress,
    cancel: &AtomicBool,
    allow_loopback: bool,
) -> Result<(), FerimentyError> {
    // `allow_loopback` solo lo activan las pruebas, con un servidor local que imita al origen.
    if !(host_allowed(url) || (allow_loopback && url.starts_with("http://127.0.0.1"))) {
        return Err(ext(format!("URL no permitida: {url}")));
    }
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(io)?;
    }
    // 1. ¿Ya está y es válido?
    if let Ok(md) = tokio::fs::metadata(dest).await
        && md.len() == size
        && file_sha256(dest).await? == sha256
    {
        progress.add(size);
        return Ok(());
    }
    let part = PathBuf::from(format!("{}.part", dest.display()));
    let mut hasher = Sha256::new();
    let mut have = 0u64;
    // 2. Reanudar: se vuelve a hashear lo ya descargado.
    if let Ok(md) = tokio::fs::metadata(&part).await {
        if md.len() > size {
            let _ = tokio::fs::remove_file(&part).await;
        } else {
            let mut f = tokio::fs::File::open(&part).await.map_err(io)?;
            let mut buf = vec![0u8; 1 << 20];
            loop {
                let n = f.read(&mut buf).await.map_err(io)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                have += n as u64;
            }
        }
    }
    if have > 0 {
        progress.add(have);
    }
    if have < size {
        let mut req = client.get(url);
        if have > 0 {
            req = req.header("Range", format!("bytes={have}-"));
        }
        let mut resp = req.send().await.map_err(|e| ext(e.to_string()))?;
        let status = resp.status();
        if status.as_u16() == 200 && have > 0 {
            // El servidor ignoró Range: se empieza de cero.
            progress.add(0);
            have = 0;
            hasher = Sha256::new();
            let _ = tokio::fs::remove_file(&part).await;
        } else if !(status.is_success()) {
            return Err(ext(format!("{url}: HTTP {status}")));
        }
        let mut out = tokio::fs::OpenOptions::new()
            .create(true)
            .append(have > 0)
            .write(true)
            .truncate(have == 0)
            .open(&part)
            .await
            .map_err(io)?;
        let mut written = have;
        while let Some(chunk) = resp.chunk().await.map_err(|e| ext(e.to_string()))? {
            if cancel.load(Ordering::SeqCst) {
                out.flush().await.map_err(io)?;
                return Err(FerimentyError::Cancelled);
            }
            written += chunk.len() as u64;
            if written > size {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(ext(format!(
                    "{url}: el servidor envía más bytes de los esperados"
                )));
            }
            hasher.update(&chunk);
            out.write_all(&chunk).await.map_err(io)?;
            progress.add(chunk.len() as u64);
        }
        out.flush().await.map_err(io)?;
        have = written;
    }
    if have != size || hex(&hasher.finalize()) != sha256 {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(ext(format!(
            "{}: tamaño o SHA-256 distinto del fijado; se descartó la descarga",
            dest.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("archivo")
        )));
    }
    tokio::fs::rename(&part, dest).await.map_err(io)
}

pub async fn file_sha256(path: &Path) -> Result<String, FerimentyError> {
    let mut f = tokio::fs::File::open(path).await.map_err(io)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).await.map_err(io)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// Descarga y verifica los pesos. Escribe la marca solo si todos coinciden.
pub async fn install_weights(
    p: &Paths,
    m: &Manifest,
    base_url: Option<&str>,
    progress: &dyn Progress,
    cancel: &AtomicBool,
) -> Result<(), FerimentyError> {
    let client = http_client()?;
    let dir = p.model_dir(m);
    let _ = tokio::fs::remove_file(p.weights_marker(m)).await;
    for f in &m.files {
        progress.set_file(&f.path);
        let url = match base_url {
            // Solo pruebas: servidor local que imita a Hugging Face.
            Some(b) => format!("{b}/{}/resolve/{}/{}", m.repo, m.revision, f.path),
            None => m.file_url(f),
        };
        let dest = dir.join(&f.path);
        let local = base_url.is_some();
        download_verified(
            &client, &url, &dest, f.size, &f.sha256, progress, cancel, local,
        )
        .await?;
    }
    tokio::fs::write(p.weights_marker(m), &m.revision)
        .await
        .map_err(io)
}

async fn run_tool(
    bin: &Path,
    args: &[&str],
    env: &[(&str, String)],
    cancel: &AtomicBool,
) -> Result<(), FerimentyError> {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", std::env::var("HOME").unwrap_or_default())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let child = cmd
        .spawn()
        .map_err(|e| ext(format!("{}: {e}", bin.display())))?;
    let mut wait = Box::pin(child.wait_with_output());
    let out = loop {
        tokio::select! {
            r = &mut wait => break r.map_err(io)?,
            _ = tokio::time::sleep(Duration::from_millis(200)) => {
                if cancel.load(Ordering::SeqCst) {
                    return Err(FerimentyError::Cancelled);
                }
            }
        }
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: String = err
            .chars()
            .rev()
            .take(600)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        return Err(ext(format!(
            "{} falló ({}): {tail}",
            bin.display(),
            out.status
        )));
    }
    Ok(())
}

/// Prepara `uv` (verificado por hash) y el entorno de Python con las dependencias fijadas.
pub async fn install_runtime(
    p: &Paths,
    m: &Manifest,
    progress: &dyn Progress,
    cancel: &AtomicBool,
) -> Result<(), FerimentyError> {
    install_runtime_with(
        p,
        m,
        REQUIREMENTS_LOCK,
        "Preparando el entorno de voz (Python aislado)",
        progress,
        cancel,
    )
    .await
}

/// Entorno aislado con las dependencias fijadas `lock` (cada una con hash). `label` describe la fase.
pub async fn install_runtime_with(
    p: &Paths,
    m: &Manifest,
    lock_text: &str,
    label: &str,
    progress: &dyn Progress,
    cancel: &AtomicBool,
) -> Result<(), FerimentyError> {
    tokio::fs::create_dir_all(&p.runtime_dir)
        .await
        .map_err(io)?;
    let _ = tokio::fs::remove_file(p.runtime_marker()).await;
    // 1. uv, con hash.
    let uv = p.uv_bin(m);
    if !uv.is_file() {
        progress.set_phase("Descargando la herramienta de entorno (uv)");
        let tgz = p.runtime_dir.join(format!("uv-{}.tar.gz", m.uv_version));
        let client = http_client()?;
        let silent = Quiet;
        download_verified(
            &client,
            &m.uv_url,
            &tgz,
            m.uv_size,
            &m.uv_sha256,
            &silent,
            cancel,
            false,
        )
        .await?;
        let dir = p.uv_dir(m);
        let _ = tokio::fs::remove_dir_all(&dir).await;
        tokio::fs::create_dir_all(&dir).await.map_err(io)?;
        run_tool(
            Path::new("/usr/bin/tar"),
            &[
                "-xzf",
                &tgz.display().to_string(),
                "-C",
                &dir.display().to_string(),
            ],
            &[],
            cancel,
        )
        .await?;
        let _ = tokio::fs::remove_file(&tgz).await;
    }
    // 2. Entorno aislado de Python (gestionado por uv, dentro de la carpeta de la app).
    progress.set_phase(label);
    let env = [
        (
            "UV_PYTHON_INSTALL_DIR",
            p.runtime_dir.join("python").display().to_string(),
        ),
        (
            "UV_CACHE_DIR",
            p.runtime_dir.join("cache").display().to_string(),
        ),
        ("UV_NO_CONFIG", "1".into()),
        ("UV_PYTHON_PREFERENCE", "only-managed".into()),
        ("UV_NO_PROGRESS", "1".into()),
    ];
    let venv = p.venv();
    let _ = tokio::fs::remove_dir_all(&venv).await;
    run_tool(
        &uv,
        &["venv", "--python", &m.python, &venv.display().to_string()],
        &env,
        cancel,
    )
    .await?;
    progress.set_phase("Instalando dependencias verificadas por hash");
    let lock = p.runtime_dir.join("requirements.lock");
    tokio::fs::write(&lock, lock_text).await.map_err(io)?;
    run_tool(
        &uv,
        &[
            "pip",
            "install",
            "--python",
            &p.venv_python().display().to_string(),
            "--require-hashes",
            "--no-deps",
            "--only-binary",
            ":all:",
            "-r",
            &lock.display().to_string(),
        ],
        &env,
        cancel,
    )
    .await?;
    tokio::fs::write(p.runtime_marker(), lock_fingerprint_for(m, lock_text))
        .await
        .map_err(io)
}

struct Quiet;
impl Progress for Quiet {
    fn add(&self, _: u64) {}
    fn set_file(&self, _: &str) {}
    fn set_phase(&self, _: &str) {}
}

/// Atajo para el estado compartido del adaptador.
pub type SharedCancel = Arc<AtomicBool>;
