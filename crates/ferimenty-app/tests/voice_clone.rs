//! Réplica de voz con consentimiento (contrato v14): servicio de la app con TTS y ensamblador falsos.
//! La decodificación real de FFmpeg y las muestras hostiles de verdad están en
//! `crates/ferimenty/tests/voice_media.rs` (con `FERIMENTY_IT_MEDIA=1`).

mod common;

use common::{Opts, advance_to, harness, new_project};
use ferimenty_domain::{
    ATTESTATION_VERSION, FerimentyError, PipelineState, attestation_sha256, attestation_text,
};
use ferimenty_ports::{CatalogService, VoiceCloneUpload};
use ferimenty_testkit::{FakeTts, write_wav};
use std::sync::Arc;

fn wav_bytes(seconds: f32, tone: f32) -> Vec<u8> {
    // Un archivo propio por llamada: las pruebas corren en paralelo dentro del mismo proceso y un nombre
    // compartido hacía que una truncara el archivo mientras otra lo leía («la muestra está vacía»).
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n_file = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!(
        "vc-{}-{n_file}-{seconds}-{tone}.wav",
        std::process::id()
    ));
    let n = (seconds * 24_000.0) as usize;
    let s: Vec<i16> = (0..n)
        .map(|i| ((i as f32 * tone).sin() * 9000.0) as i16)
        .collect();
    write_wav(&p, &s, 24_000).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    let _ = std::fs::remove_file(&p);
    bytes
}

fn upload(data: Vec<u8>) -> VoiceCloneUpload {
    VoiceCloneUpload {
        data,
        name: "Mi voz".into(),
        language: "es".into(),
        ref_text: None,
        attestation_version: ATTESTATION_VERSION.into(),
        attestation_sha256: attestation_sha256(),
        declarations: vec![1, 2, 3, 4],
        adult: true,
    }
}

type Mutation = Box<dyn Fn(&mut VoiceCloneUpload)>;

fn code(e: FerimentyError) -> String {
    match e {
        FerimentyError::Validation(r) => r.errors[0].code.clone(),
        other => format!("{other:?}"),
    }
}

fn cloning_harness() -> (common::Harness, Arc<FakeTts>) {
    let tts = Arc::new(FakeTts::with_cloning());
    let h = harness(Opts {
        tts: Some(tts.clone()),
        ..Opts::default()
    });
    (h, tts)
}

#[test]
fn attestation_text_matches_the_legal_policy_word_for_word() {
    // La política de voz §3 (ES) es la fuente: el servidor sirve el mismo texto al front.
    let doc = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/legal/politica-de-voz-clonada-y-consentimiento.md"),
    )
    .unwrap();
    let es = doc
        .split("**ES**")
        .nth(1)
        .unwrap()
        .split("**EN**")
        .next()
        .unwrap();
    let lines: Vec<String> = es
        .lines()
        .filter_map(|l| l.strip_prefix("> "))
        .map(|l| l.replace("**", ""))
        .collect();
    assert_eq!(lines.join("\n"), attestation_text());
    assert!(doc.contains(&format!("`{ATTESTATION_VERSION}`")));
}

#[tokio::test]
async fn without_a_cloning_engine_the_route_does_not_exist() {
    let h = harness(Opts::default());
    let e = h
        .app
        .clone_voice(upload(wav_bytes(5.0, 0.05)))
        .await
        .unwrap_err();
    assert!(matches!(e, FerimentyError::NotFound(_)), "{e:?}");
    assert!(!h.app.voice_cloning_available());
}

#[tokio::test]
async fn consent_is_recorded_without_ip_and_the_voice_is_listed() {
    let (h, tts) = cloning_harness();
    let v = h
        .app
        .clone_voice(upload(wav_bytes(5.0, 0.05)))
        .await
        .unwrap();
    assert!(v.id.starts_with("clon-") && v.tipo == "sample" && v.nombre == "Mi voz");
    let consent = &tts.consents()[0];
    assert_eq!(consent.atestacion_version, ATTESTATION_VERSION);
    assert_eq!(consent.atestacion_sha256, attestation_sha256());
    assert_eq!(consent.declaraciones, vec![1, 2, 3, 4]);
    assert!(consent.mayor_de_edad && consent.fecha_utc.contains('T'));
    assert_eq!(consent.muestra_sha256.len(), 64);
    // El registro solo trae estos campos: ni IP ni agente de usuario ni cuenta.
    let json = serde_json::to_value(consent).unwrap();
    let mut keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "atestacion_sha256",
            "atestacion_version",
            "declaraciones",
            "fecha_utc",
            "idioma",
            "mayor_de_edad",
            "muestra_sha256"
        ]
    );
    assert!(h.app.voices().await.unwrap().iter().any(|x| x.id == v.id));
    // Los temporales de la subida no quedan en el almacén.
    let tmp = h.artifacts.root().join("_voces/tmp");
    assert!(
        !tmp.exists() || tmp.read_dir().unwrap().next().is_none(),
        "temporales sin borrar"
    );
}

#[tokio::test]
async fn the_server_refuses_without_every_declaration_even_if_the_front_is_tampered() {
    let (h, tts) = cloning_harness();
    let cases: Vec<(Mutation, &str)> = vec![
        (
            Box::new(|u| u.declarations = vec![1, 2, 3]),
            "consent_missing",
        ),
        (Box::new(|u| u.declarations = vec![]), "consent_missing"),
        (
            Box::new(|u| u.declarations = vec![1, 1, 1, 1]),
            "consent_missing",
        ),
        (Box::new(|u| u.adult = false), "adult_required"),
        (
            Box::new(|u| u.attestation_version = "voz-atestacion-2025-01-r0".into()),
            "attestation_outdated",
        ),
        (
            Box::new(|u| u.attestation_sha256 = "0".repeat(64)),
            "attestation_outdated",
        ),
        (Box::new(|u| u.name = "  ".into()), "empty"),
        (Box::new(|u| u.name = "a\0b".into()), "control_char"),
    ];
    for (mutate, want) in cases {
        let mut u = upload(wav_bytes(5.0, 0.05));
        mutate(&mut u);
        let e = h.app.clone_voice(u).await.unwrap_err();
        assert_eq!(code(e), want);
    }
    assert!(tts.consents().is_empty(), "nada se guardó");
}

#[tokio::test]
async fn hostile_uploads_are_rejected_before_and_after_decoding() {
    let (h, tts) = cloning_harness();
    let mut elf = b"\x7FELF\x02\x01\x01\x00".to_vec();
    elf.resize(4000, 0xAB);
    let mut control = b"RIFF\x00\x00\x00\x00WAVE".to_vec();
    control.extend(std::iter::repeat_n(0u8, 100));
    // WAV que dice 30 s en la cabecera pero trae medio segundo de datos.
    let mut truncated = wav_bytes(0.5, 0.05);
    truncated[40..44].copy_from_slice(&(24_000u32 * 2 * 30).to_le_bytes());
    let cases: Vec<(Vec<u8>, &str)> = vec![
        (elf, "sample_format"), // ejecutable renombrado a .wav
        (b"#!/bin/sh\nrm -rf /\n\n\n\n".to_vec(), "sample_format"), // script
        (b"<html><script>1</script></html>".to_vec(), "sample_format"),
        (vec![], "sample_empty"),                          // duración 0
        (vec![0u8; 26 * 1024 * 1024], "sample_too_large"), // tope de tamaño (nunca 10 GB en memoria)
        (control, "sample_malformed"),                     // firma WAV con cuerpo basura
        (truncated, "sample_too_short"),                   // truncado
        (wav_bytes(1.0, 0.05), "sample_too_short"),
        (wav_bytes(70.0, 0.05), "sample_too_long"),
    ];
    for (data, want) in cases {
        let e = h.app.clone_voice(upload(data)).await.unwrap_err();
        assert_eq!(code(e), want);
    }
    assert!(tts.consents().is_empty());
}

#[tokio::test]
async fn same_sample_is_not_duplicated_and_the_fourth_voice_is_refused() {
    let (h, tts) = cloning_harness();
    let a = h
        .app
        .clone_voice(upload(wav_bytes(5.0, 0.05)))
        .await
        .unwrap();
    let again = h
        .app
        .clone_voice(upload(wav_bytes(5.0, 0.05)))
        .await
        .unwrap();
    assert_eq!(a.id, again.id);
    assert_eq!(tts.consents().len(), 1);
    h.app
        .clone_voice(upload(wav_bytes(5.0, 0.07)))
        .await
        .unwrap();
    h.app
        .clone_voice(upload(wav_bytes(5.0, 0.09)))
        .await
        .unwrap();
    let e = h
        .app
        .clone_voice(upload(wav_bytes(5.0, 0.11)))
        .await
        .unwrap_err();
    assert_eq!(code(e), "voice_limit");
    assert_eq!(tts.consents().len(), 3);
}

#[tokio::test]
async fn forgetting_a_voice_removes_it_and_builtin_voices_cannot_be_forgotten() {
    let (h, _tts) = cloning_harness();
    let v = h
        .app
        .clone_voice(upload(wav_bytes(5.0, 0.05)))
        .await
        .unwrap();
    h.app.forget_voice(&v.id).await.unwrap();
    assert!(!h.app.voices().await.unwrap().iter().any(|x| x.id == v.id));
    for id in [v.id.as_str(), "default", "../x", "clon-../../etc"] {
        assert!(
            matches!(
                h.app.forget_voice(id).await,
                Err(FerimentyError::NotFound(_))
            ),
            "{id}"
        );
    }
}

#[tokio::test]
async fn cloned_voice_preview_is_never_cached_and_unloads_the_model() {
    let (h, tts) = cloning_harness();
    let v = h
        .app
        .clone_voice(upload(wav_bytes(5.0, 0.05)))
        .await
        .unwrap();
    let before = tts.unloads();
    let wav = h.app.voice_preview(&v.id).await.unwrap();
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(
        tts.unloads(),
        before + 1,
        "la vista previa descarga el modelo"
    );
    let cache = h.artifacts.root().join("_voces/preview");
    let n = cache.read_dir().map_or(0, std::iter::Iterator::count);
    assert_eq!(n, 0, "la muestra de una voz propia no se guarda en caché");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_voice_stage_unloads_the_model_before_releasing_the_turn() {
    let (h, tts) = cloning_harness();
    let id = new_project(&h.app, 8).await;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;
    assert!(tts.unloads() >= 1);
    assert!(h.gate.active().is_empty(), "el turno quedó libre");
}
