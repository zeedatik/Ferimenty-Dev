//! `QwenTts` con servicio falso (Python de la biblioteca estándar) y servidor de descargas local:
//! catálogo, respaldo, descarga con hash y reanudación, clonación, borrado, normalización de
//! texto, descarga de la memoria y reinicio tras una caída.

use ferimenty_adapter_tts_http::installer::hex;
use ferimenty_adapter_tts_http::manifest::Manifest;
use ferimenty_adapter_tts_http::{LaunchOverride, QwenConfig, QwenTts};
use ferimenty_domain::{CancelToken, ConsentRecord, FerimentyError, VoiceRef};
use ferimenty_ports::{CloneVoiceRequest, SpeechRequest, SpeechSynthesizer};
use ferimenty_testkit::FakeTts;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const PY: &str = "/usr/bin/python3";

fn fixture(dir: &Path) -> PathBuf {
    let script = dir.join("fake_sidecar.py");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_sidecar.py"),
        &script,
    )
    .unwrap();
    script
}

/// Configuración con pesos «descargados» (archivos mínimos + marca) y el servicio falso.
fn ready_cfg(dir: &Path) -> QwenConfig {
    let mut c = QwenConfig::new(dir);
    let f = files();
    c.manifest = manifest_for(&f);
    let model = dir.join("models").join(&c.manifest.model_id);
    std::fs::create_dir_all(&model).unwrap();
    for (p, b) in &f {
        std::fs::write(model.join(p), b).unwrap();
    }
    std::fs::write(model.join(".verified"), &c.manifest.revision).unwrap();
    c.launch_override = Some(LaunchOverride {
        python: PY.into(),
        script: fixture(dir),
    });
    c.fallback = Some(Arc::new(FakeTts::new()));
    c
}

fn req(dir: &Path, text: &str, voice: &str) -> SpeechRequest {
    SpeechRequest {
        text: text.into(),
        voice: VoiceRef::Builtin(voice.into()),
        language: "es".into(),
        out_wav: dir.join("out/a.wav"),
    }
}

fn consent() -> ConsentRecord {
    ConsentRecord {
        atestacion_version: "voz-atestacion-2026-11-r1".into(),
        atestacion_sha256: "a".repeat(64),
        idioma: "es".into(),
        fecha_utc: "2026-11-24T00:00:00+00:00".into(),
        declaraciones: vec![1, 2, 3, 4],
        mayor_de_edad: true,
        muestra_sha256: "b".repeat(64),
    }
}

fn sample_wav(dir: &Path) -> PathBuf {
    let p = dir.join("m.wav");
    ferimenty_testkit::write_wav(&p, &vec![1000i16; 24_000 * 4], 24_000).unwrap();
    p
}

#[tokio::test]
async fn synthesizes_through_the_sidecar_with_normalized_text() {
    let d = tempfile::tempdir().unwrap();
    let tts = QwenTts::new(ready_cfg(d.path()));
    let r = tts
        .synthesize(
            req(d.path(), "El FBI vio 1.500 casos el 7%.", "qwen-es-f"),
            &CancelToken::default(),
        )
        .await
        .unwrap();
    assert!(r.duration_s > 1.0);
    assert_eq!(r.sample_rate, 24_000);
    let sent: serde_json::Value =
        serde_json::from_slice(&std::fs::read(d.path().join("last_request.json")).unwrap())
            .unwrap();
    let text = sent["text"].as_str().unwrap();
    assert!(text.contains("efe be i"), "{text}");
    assert!(text.contains("mil quinientos"), "{text}");
    assert!(text.contains("siete por ciento"), "{text}");
    assert!(!text.contains("1.500") && !text.contains('%'));
    tts.unload().await.unwrap();
}

#[tokio::test]
async fn unload_stops_the_service_and_the_next_call_restarts_it() {
    let d = tempfile::tempdir().unwrap();
    let tts = QwenTts::new(ready_cfg(d.path()));
    let go = |t: &str| {
        let tts = tts.clone();
        let r = req(d.path(), t, "default");
        async move { tts.synthesize(r, &CancelToken::default()).await }
    };
    go("uno dos").await.unwrap();
    tts.unload().await.unwrap();
    // Tras descargar, otra síntesis vuelve a lanzar el servicio.
    go("tres cuatro").await.unwrap();
    tts.unload().await.unwrap();
}

#[tokio::test]
async fn catalog_marks_quality_and_falls_back_when_not_installed() {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = QwenConfig::new(d.path()); // sin pesos
    cfg.fallback = Some(Arc::new(FakeTts::new()));
    let tts = QwenTts::new(cfg);
    assert!(!tts.supports_cloning());
    let voices = tts.list_voices().await.unwrap();
    let qwen: Vec<_> = voices
        .iter()
        .filter(|v| v.id.starts_with("qwen-"))
        .collect();
    assert_eq!(qwen.len(), 5, "{voices:?}");
    assert!(
        qwen.iter()
            .all(|v| v.requiere_modelo && v.calidad.as_deref() == Some("alta"))
    );
    assert_eq!(
        qwen.iter().filter(|v| v.idioma.starts_with("en")).count(),
        3
    );
    assert!(qwen.iter().any(|v| v.genero.as_deref() == Some("f")));
    assert!(qwen.iter().any(|v| v.genero.as_deref() == Some("m")));
    let basic: Vec<_> = voices
        .iter()
        .filter(|v| !v.id.starts_with("qwen-"))
        .collect();
    assert!(!basic.is_empty());
    assert!(basic.iter().all(|v| v.calidad.as_deref() == Some("baja")));
    // `default` y las voces de respaldo siguen sonando con el motor básico.
    tts.synthesize(req(d.path(), "hola", "default"), &CancelToken::default())
        .await
        .unwrap();
    // Una voz de Qwen sin modelo explica qué falta.
    let e = tts
        .synthesize(req(d.path(), "hola", "qwen-es-m"), &CancelToken::default())
        .await
        .unwrap_err();
    assert!(e.to_string().contains("no está descargado"), "{e}");
    let st = tts.engine_status().await;
    assert_eq!(st.estado, "no_instalado");
    assert!(st.bytes_total > 1_000_000_000);
}

#[tokio::test]
async fn version_is_stable_whether_or_not_the_model_is_installed() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let not_ready = QwenTts::new(QwenConfig::new(a.path()));
    let ready = QwenTts::new(ready_cfg(b.path()));
    assert!(ready.supports_cloning() && !not_ready.supports_cloning());
    assert!(
        not_ready
            .version()
            .starts_with("tts-qwen/3 (Qwen3-TTS-12Hz-0.6B-Base-8bit@")
    );
    // El respaldo entra en la versión, el estado de la descarga no.
    assert_eq!(
        not_ready.version(),
        QwenTts::new(QwenConfig::new(b.path())).version()
    );
}

#[tokio::test]
async fn clone_store_lists_deletes_and_leaves_no_sample_behind() {
    let d = tempfile::tempdir().unwrap();
    let tts = QwenTts::new(ready_cfg(d.path()));
    let id = "clon-0123456789ab";
    let v = tts
        .clone_voice(CloneVoiceRequest {
            id: id.into(),
            name: "Mi voz".into(),
            language: "es".into(),
            sample_wav: sample_wav(d.path()),
            duration_s: 4.0,
            ref_text: Some("hola".into()),
            consent: consent(),
        })
        .await
        .unwrap();
    assert_eq!((v.id.as_str(), v.tipo.as_str()), (id, "sample"));
    let dir = d.path().join("voces").join(id);
    let meta: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("meta.json")).unwrap()).unwrap();
    // Registro del consentimiento: versión, huella del texto, fecha, declaraciones y huella de la
    // muestra. Nada de IP ni de datos de la red.
    let c = &meta["consentimiento"];
    assert_eq!(c["atestacion_version"], "voz-atestacion-2026-11-r1");
    assert!(c["fecha_utc"].is_string() && c["muestra_sha256"].is_string());
    assert!(!meta.to_string().to_lowercase().contains("ip"));
    assert!(tts.list_voices().await.unwrap().iter().any(|x| x.id == id));
    // Ni el catálogo ni la síntesis dependen de la instancia que guardó la muestra.
    drop(tts);
    let tts = QwenTts::new(ready_cfg(d.path()));
    assert!(
        tts.list_voices()
            .await
            .unwrap()
            .iter()
            .any(|x| x.id == id && x.nombre == "Mi voz")
    );
    tts.synthesize(req(d.path(), "hola mundo", id), &CancelToken::default())
        .await
        .unwrap();
    // «Olvidar esta voz»: todo desaparece y usarla después falla con un mensaje claro.
    tts.delete_voice(id).await.unwrap();
    assert!(!dir.exists());
    assert!(!tts.list_voices().await.unwrap().iter().any(|x| x.id == id));
    let e = tts
        .synthesize(req(d.path(), "hola", id), &CancelToken::default())
        .await
        .unwrap_err();
    assert!(matches!(e, FerimentyError::NotFound(_)), "{e}");
    // Ids que no son de una voz propia nunca tocan el disco.
    for bad in ["../x", "clon-../../etc", "qwen-es-f", "Monica", ""] {
        assert!(tts.delete_voice(bad).await.is_err(), "{bad}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn clone_files_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let tts = QwenTts::new(ready_cfg(d.path()));
    tts.clone_voice(CloneVoiceRequest {
        id: "clon-aaaaaaaaaaaa".into(),
        name: "x".into(),
        language: "es".into(),
        sample_wav: sample_wav(d.path()),
        duration_s: 4.0,
        ref_text: None,
        consent: consent(),
    })
    .await
    .unwrap();
    let dir = d.path().join("voces/clon-aaaaaaaaaaaa");
    let mode = |p: PathBuf| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(dir.clone()), 0o700);
    assert_eq!(mode(dir.join("sample.wav")), 0o600);
    assert_eq!(mode(dir.join("meta.json")), 0o600);
}

// ---------------------------------------------------------------- descarga con hash y reanudación

fn manifest_for(files: &[(&str, Vec<u8>)]) -> Manifest {
    let entries: Vec<_> = files
        .iter()
        .map(|(p, b)| {
            serde_json::json!({
                "path": p, "size": b.len(),
                "sha256": hex(&Sha256::digest(b)),
            })
        })
        .collect();
    let mut doc: serde_json::Value =
        serde_json::from_str(ferimenty_adapter_tts_http::manifest::MANIFEST_JSON).unwrap();
    doc["modelo"]["files"] = entries.into();
    Manifest::parse(&doc.to_string()).unwrap()
}

/// Servidor mínimo que imita `…/resolve/<rev>/<ruta>` con soporte de `Range`. `corrupt` devuelve
/// bytes cambiados para el archivo indicado.
async fn serve(files: Vec<(String, Vec<u8>)>, corrupt: Option<String>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else {
                return;
            };
            let files = files.clone();
            let corrupt = corrupt.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
                let range = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("range: bytes=")
                            .map(str::to_owned)
                    })
                    .and_then(|r| r.trim_end_matches('-').parse::<usize>().ok());
                let Some((name, bytes)) = files.iter().find(|(p, _)| path.ends_with(p.as_str()))
                else {
                    let _ = s
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                        .await;
                    return;
                };
                let mut body = bytes.clone();
                if corrupt.as_deref() == Some(name.as_str()) {
                    body[0] ^= 0xFF;
                }
                let (status, slice) = match range {
                    Some(from) if from <= body.len() => {
                        ("206 Partial Content", body[from..].to_vec())
                    }
                    _ => ("200 OK", body),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    slice.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&slice).await;
            });
        }
    });
    url
}

async fn wait_install(tts: &QwenTts) -> ferimenty_domain::VoiceEngineStatus {
    for _ in 0..200 {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let st = tts.engine_status().await;
        if st.estado != "instalando" {
            return st;
        }
    }
    panic!("la descarga no terminó");
}

fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("config.json", b"{\"a\":1}".to_vec()),
        (
            "model.safetensors",
            (0..200_000u32).flat_map(|i| i.to_le_bytes()).collect(),
        ),
    ]
}

#[tokio::test]
async fn download_verifies_hash_reports_progress_and_marks_ready() {
    let d = tempfile::tempdir().unwrap();
    let f = files();
    let mut cfg = QwenConfig::new(d.path());
    cfg.manifest = manifest_for(&f);
    cfg.launch_override = Some(LaunchOverride {
        python: PY.into(),
        script: fixture(d.path()),
    });
    let url = serve(
        f.iter().map(|(p, b)| ((*p).into(), b.clone())).collect(),
        None,
    )
    .await;
    cfg.download_base_url = Some(url);
    let total: u64 = f.iter().map(|(_, b)| b.len() as u64).sum();
    let tts = QwenTts::new(cfg.clone());
    tts.install_engine().await.unwrap();
    tts.install_engine().await.unwrap(); // idempotente
    let st = wait_install(&tts).await;
    assert_eq!(st.estado, "listo", "{st:?}");
    assert_eq!((st.bytes_hechos, st.bytes_total), (total, total));
    let dir = d.path().join("models").join(&cfg.manifest.model_id);
    assert_eq!(std::fs::read(dir.join("config.json")).unwrap(), f[0].1);
    assert!(dir.join(".verified").is_file());
    assert!(!dir.join("config.json.part").exists());
}

#[tokio::test]
async fn finishing_the_download_warms_up_the_service_in_the_background() {
    let d = tempfile::tempdir().unwrap();
    let f = files();
    let mut cfg = QwenConfig::new(d.path());
    cfg.manifest = manifest_for(&f);
    cfg.launch_override = Some(LaunchOverride {
        python: PY.into(),
        script: fixture(d.path()),
    });
    cfg.download_base_url = Some(
        serve(
            f.iter().map(|(p, b)| ((*p).into(), b.clone())).collect(),
            None,
        )
        .await,
    );
    let log = cfg.paths.runtime_dir.join("sidecar.log");
    let tts = QwenTts::new(cfg);
    assert!(!log.exists());
    tts.install_engine().await.unwrap();
    assert_eq!(wait_install(&tts).await.estado, "listo");
    // El calentamiento arranca el servicio sin que nadie pida una síntesis.
    for _ in 0..100 {
        if log.exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(log.exists(), "el servicio debió arrancar solo");
    tts.unload().await.unwrap();
}

#[tokio::test]
async fn corrupt_download_is_discarded_and_reported() {
    let d = tempfile::tempdir().unwrap();
    let f = files();
    let mut cfg = QwenConfig::new(d.path());
    cfg.manifest = manifest_for(&f);
    cfg.launch_override = Some(LaunchOverride {
        python: PY.into(),
        script: fixture(d.path()),
    });
    cfg.download_base_url = Some(
        serve(
            f.iter().map(|(p, b)| ((*p).into(), b.clone())).collect(),
            Some("model.safetensors".into()),
        )
        .await,
    );
    let tts = QwenTts::new(cfg.clone());
    tts.install_engine().await.unwrap();
    let st = wait_install(&tts).await;
    assert_eq!(st.estado, "error", "{st:?}");
    assert!(st.mensaje.contains("SHA-256"), "{}", st.mensaje);
    let dir = d.path().join("models").join(&cfg.manifest.model_id);
    assert!(!dir.join("model.safetensors").exists());
    assert!(!dir.join("model.safetensors.part").exists());
    assert!(!dir.join(".verified").exists());
}

#[tokio::test]
async fn interrupted_download_resumes_from_the_part_file() {
    let d = tempfile::tempdir().unwrap();
    let f = files();
    let mut cfg = QwenConfig::new(d.path());
    cfg.manifest = manifest_for(&f);
    cfg.launch_override = Some(LaunchOverride {
        python: PY.into(),
        script: fixture(d.path()),
    });
    cfg.download_base_url = Some(
        serve(
            f.iter().map(|(p, b)| ((*p).into(), b.clone())).collect(),
            None,
        )
        .await,
    );
    // Una descarga anterior dejó la mitad.
    let dir = d.path().join("models").join(&cfg.manifest.model_id);
    std::fs::create_dir_all(&dir).unwrap();
    let big = &f[1].1;
    std::fs::write(dir.join("model.safetensors.part"), &big[..big.len() / 2]).unwrap();
    let tts = QwenTts::new(cfg);
    tts.install_engine().await.unwrap();
    let st = wait_install(&tts).await;
    assert_eq!(st.estado, "listo", "{st:?}");
    assert_eq!(&std::fs::read(dir.join("model.safetensors")).unwrap(), big);
}
