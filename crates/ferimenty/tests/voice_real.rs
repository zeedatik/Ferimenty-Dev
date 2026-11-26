//! Integración REAL con Qwen3-TTS en esta Mac (descarga con hash, voces incluidas, réplica de una
//! muestra y borrado). Pesada: carga el modelo de voz, así que no corre con Ollama activo.
//!
//!   FERIMENTY_IT_VOICE=1 FERIMENTY_VOICE_DATA=/ruta/datos FERIMENTY_VOICE_OUT=/ruta/salida \
//!     cargo test -p ferimenty --test voice_real -- --ignored --nocapture
//!
//! Escribe los WAV en FERIMENTY_VOICE_OUT y un JSON con tiempos para `bench/voz/analizar.py`.

use ferimenty::{build, load_profile};
use ferimenty_adapter_tts_http::{QwenConfig, QwenTts};
use ferimenty_domain::{ATTESTATION_VERSION, CancelToken, VoiceRef, attestation_sha256};
use ferimenty_ports::{CatalogService, SpeechRequest, SpeechSynthesizer, VoiceCloneUpload};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const TEXTO_30S: &str = "En 2026, el 7% de las personas empezó un hábito nuevo. Según el Dr. Pérez, \
la clave no es la fuerza de voluntad, sino el entorno. Si dejas la ropa de deporte lista, el primer \
paso cuesta menos. Después de 21 días, tu cerebro ya espera esa rutina. Y cuando falles un día, no \
pasa nada: lo importante es volver al siguiente. Pequeños pasos, repetidos con paciencia, construyen \
cambios que duran toda la vida.";

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).map(PathBuf::from)
}

fn probe(wav: &Path) -> serde_json::Value {
    let o = Command::new("/opt/homebrew/opt/ffmpeg-full/bin/ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name,sample_rate,channels:format=duration",
            "-of",
            "json",
        ])
        .arg(wav)
        .output()
        .unwrap();
    serde_json::from_slice(&o.stdout).unwrap()
}

/// Mayor RSS (KiB) de los procesos del sidecar mientras corre la prueba.
fn sample_rss(stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> std::thread::JoinHandle<u64> {
    std::thread::spawn(move || {
        let mut peak = 0u64;
        while !stop.load(std::sync::atomic::Ordering::SeqCst) {
            if let Ok(o) = Command::new("/bin/ps")
                .args(["-axo", "rss=,command="])
                .output()
            {
                for l in String::from_utf8_lossy(&o.stdout).lines() {
                    if l.contains("qwen_server.py")
                        && let Some(r) = l.split_whitespace().next().and_then(|v| v.parse().ok())
                    {
                        peak = peak.max(r);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        peak
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "FERIMENTY_IT_VOICE=1: descarga y carga Qwen3-TTS real"]
async fn real_qwen_download_included_voices_clone_and_forget() {
    if std::env::var("FERIMENTY_IT_VOICE").as_deref() != Ok("1") {
        return;
    }
    let data = env("FERIMENTY_VOICE_DATA").expect("FERIMENTY_VOICE_DATA");
    let out = env("FERIMENTY_VOICE_OUT").expect("FERIMENTY_VOICE_OUT");
    std::fs::create_dir_all(&out).unwrap();
    let b = build(&load_profile("media-voz").unwrap(), Some(&data)).unwrap();
    let app = b.app.clone();
    let mut report = serde_json::Map::new();

    // 1. Descarga con hash (reanudable) y entorno aislado.
    let t = Instant::now();
    let before = app.voice_engine_status().await;
    println!(
        "estado inicial: {} ({} bytes)",
        before.estado, before.bytes_total
    );
    app.voice_engine_install().await.unwrap();
    let mut last = String::new();
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let s = app.voice_engine_status().await;
        let line = format!(
            "{} {} {}/{} {}",
            s.estado, s.fase, s.bytes_hechos, s.bytes_total, s.archivo
        );
        if line != last && (s.bytes_hechos % 50_000_000 < 3_000_000 || s.estado != "instalando") {
            println!("{line}");
        }
        last = line;
        match s.estado.as_str() {
            "listo" => break,
            "error" => panic!("descarga fallida: {}", s.mensaje),
            _ => {}
        }
        assert!(
            t.elapsed() < Duration::from_secs(3600),
            "descarga demasiado larga"
        );
    }
    report.insert("descarga_s".into(), t.elapsed().as_secs_f64().into());
    assert!(app.voice_cloning_available());
    let voices = app.voices().await.unwrap();
    for id in ["qwen-es-f", "qwen-es-m"] {
        let v = voices.iter().find(|v| v.id == id).expect(id);
        assert!(!v.requiere_modelo && v.calidad.as_deref() == Some("alta"));
    }

    // 2. Locución de ~30 s con cada voz incluida (la misma instancia que usa la app).
    let tts = QwenTts::new(QwenConfig::new(&data));
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let rss = sample_rss(stop.clone());
    let synth = |voice: String, name: String| {
        let tts = tts.clone();
        let out = out.clone();
        async move {
            let wav = out.join(format!("{name}.wav"));
            let t = Instant::now();
            let r = tts
                .synthesize(
                    SpeechRequest {
                        text: TEXTO_30S.into(),
                        voice: VoiceRef::Builtin(voice),
                        language: "es".into(),
                        out_wav: wav.clone(),
                    },
                    &CancelToken::default(),
                )
                .await
                .unwrap();
            (wav, r.duration_s, t.elapsed().as_secs_f64())
        }
    };
    for id in ["qwen-es-f", "qwen-es-m"] {
        let (wav, dur, secs) = synth(id.into(), id.into()).await;
        let p = probe(&wav);
        println!(
            "{id}: {dur:.1} s de audio en {secs:.1} s (x{:.2}) {p}",
            secs / dur as f64
        );
        assert_eq!(p["streams"][0]["codec_name"], "pcm_s16le");
        assert_eq!(p["streams"][0]["channels"], 1);
        assert!(dur > 20.0 && dur < 45.0);
        report.insert(
            id.into(),
            serde_json::json!({"audio_s": dur, "tiempo_s": secs, "ffprobe": p}),
        );
    }

    // 3. Réplica: muestra de ~25 s sintetizada con `say` (solo entrada de prueba, sin voces reales).
    let work = tempfile::tempdir().unwrap();
    let aiff = work.path().join("m.aiff");
    let mut say = Command::new("/usr/bin/say")
        .args(["-v", "Paulina", "-o"])
        .arg(&aiff)
        .arg("-f")
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        say.stdin.take().unwrap().write_all(
            "Hoy quiero contarte algo sencillo: los hábitos pequeños, repetidos cada día, pesan más que los grandes planes. Empieza con dos minutos, sin prisa y sin exigirte demasiado. Cuando lo hagas sin pensar, añade un paso más. Con el tiempo, lo que antes costaba esfuerzo se vuelve parte de tu rutina.".as_bytes(),
        ).unwrap();
    }
    assert!(say.wait().unwrap().success());
    let sample = out.join("muestra-entrada.mp3"); // se sube como MP3 para ejercitar la decodificación
    assert!(
        Command::new("/opt/homebrew/opt/ffmpeg-full/bin/ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(&aiff)
            .args(["-c:a", "libmp3lame"])
            .arg(&sample)
            .status()
            .unwrap()
            .success()
    );
    let voice = app
        .clone_voice(VoiceCloneUpload {
            data: std::fs::read(&sample).unwrap(),
            name: "Voz de prueba".into(),
            language: "es".into(),
            ref_text: None,
            attestation_version: ATTESTATION_VERSION.into(),
            attestation_sha256: attestation_sha256(),
            declarations: vec![1, 2, 3, 4],
            adult: true,
        })
        .await
        .unwrap();
    println!("voz replicada: {}", voice.id);
    let voz_dir = data.join("voces").join(&voice.id);
    assert!(voz_dir.join("sample.wav").is_file() && voz_dir.join("meta.json").is_file());
    std::fs::copy(
        voz_dir.join("sample.wav"),
        out.join("muestra-normalizada.wav"),
    )
    .unwrap();
    let (wav, dur, secs) = synth(voice.id.clone(), "clon".into()).await;
    let p = probe(&wav);
    println!(
        "clon: {dur:.1} s de audio en {secs:.1} s (x{:.2}) {p}",
        secs / dur as f64
    );
    assert!(dur > 20.0 && dur < 45.0);
    report.insert(
        "clon".into(),
        serde_json::json!({"audio_s": dur, "tiempo_s": secs, "ffprobe": p, "id": voice.id}),
    );
    // Vista previa antes de usar la voz (no se guarda en caché).
    let prev = app.voice_preview(&voice.id).await.unwrap();
    assert_eq!(&prev[..4], b"RIFF");

    // 4. Olvidar: la muestra y el registro desaparecen y la voz ya no suena.
    app.forget_voice(&voice.id).await.unwrap();
    assert!(!voz_dir.exists());
    assert!(app.voice_preview(&voice.id).await.is_err());

    tts.unload().await.unwrap();
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    report.insert("rss_max_sidecar_kib".into(), rss.join().unwrap().into());
    std::fs::write(
        out.join("informe.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}
