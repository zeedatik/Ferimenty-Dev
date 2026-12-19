//! Réplica de voz con consentimiento (contrato v14): validación de la subida, normalización con
//! FFmpeg, registro del consentimiento y baja. Es la única puerta hacia
//! `SpeechSynthesizer::clone_voice`; HTTP y MCP solo construyen un [`VoiceCloneUpload`].

use crate::core::App;
use ferimenty_domain::logic::hash::sha256_hex;
use ferimenty_domain::logic::voice_sample::{
    check_meta, check_upload, clone_voice_id, is_clone_id,
};
use ferimenty_domain::{
    ConsentRecord, FerimentyError, ProjectId, SAMPLE_KEEP_SECONDS, SAMPLE_MAX_OWN_VOICES,
    SAMPLE_MAX_SECONDS, SAMPLE_MAX_UPLOAD_BYTES, SAMPLE_MIN_SECONDS, VoiceInfo,
};
use ferimenty_ports::{CloneVoiceRequest, VoiceCloneUpload};

/// Carpeta reservada del almacén de artefactos (no es un proyecto) para los temporales.
const TMP_STORE: &str = "_voces";

/// El entorno solo puede BAJAR el tope de bytes (ENT-1).
fn max_upload_bytes() -> u64 {
    std::env::var("FERIMENTY_LIMIT_SAMPLE_BYTES")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map_or(SAMPLE_MAX_UPLOAD_BYTES, |v| v.min(SAMPLE_MAX_UPLOAD_BYTES))
}

pub(crate) async fn clone_voice(
    app: &App,
    up: VoiceCloneUpload,
) -> Result<VoiceInfo, FerimentyError> {
    let d = &app.inner.d;
    let status = d.tts.engine_status().await;
    if status.estado == "no_aplica" || !status.clonacion {
        return Err(FerimentyError::NotFound("réplica de voz".into()));
    }
    if status.estado != "listo" {
        return Err(FerimentyError::invalid(
            "voice_engine_not_ready",
            "/motor",
            "el modelo de voz todavía no está descargado",
            "descarga el modelo de voz desde el selector de voz y vuelve a intentarlo",
        ));
    }
    // 1. Consentimiento y metadatos: el servidor comprueba aunque el front ya lo haya hecho.
    let meta = check_meta(
        &up.name,
        up.ref_text.as_deref(),
        &up.attestation_version,
        &up.attestation_sha256,
        &up.declarations,
        up.adult,
    )
    .map_err(FerimentyError::from_issues)?;
    // 2. Tamaño y firma por contenido (no por extensión ni Content-Type).
    let head = &up.data[..up.data.len().min(64)];
    let kind = check_upload(up.data.len() as u64, head, max_upload_bytes())
        .map_err(|i| FerimentyError::from_issues(vec![i]))?;
    // Serializa las altas y bajas del almacén, también entre HTTP y MCP.
    let _guard = app.inner.gate(crate::tags::TTS).await?;
    // 3. Tope de voces propias.
    let existing: Vec<VoiceInfo> = d
        .tts
        .list_voices()
        .await?
        .into_iter()
        .filter(|v| v.tipo == "sample")
        .collect();
    // 4. Decodificación segura a WAV mono. Los temporales se borran pase lo que pase.
    let store = ProjectId::new(TMP_STORE);
    let tmp = d.ids.new_id();
    let (rel_in, rel_wav) = (format!("tmp/{tmp}.in"), format!("tmp/{tmp}.wav"));
    let result = async {
        d.artifacts.put_bytes(&store, &rel_in, &up.data).await?;
        let input = d.artifacts.resolve(&store, &rel_in).await?;
        let wav = d.artifacts.resolve(&store, &rel_wav).await?;
        let info = d
            .assembler
            .normalize_voice_sample(
                &input,
                kind.ffmpeg_format(),
                &wav,
                SAMPLE_MIN_SECONDS,
                SAMPLE_MAX_SECONDS,
                SAMPLE_KEEP_SECONDS,
            )
            .await?;
        let bytes = tokio::fs::read(&wav)
            .await
            .map_err(|e| FerimentyError::Internal(format!("leer la muestra normalizada: {e}")))?;
        let sha = sha256_hex(&bytes);
        let id = clone_voice_id(&sha);
        if let Some(same) = existing.iter().find(|v| v.id == id) {
            return Ok(same.clone()); // misma muestra: no se duplica
        }
        if existing.len() >= SAMPLE_MAX_OWN_VOICES {
            return Err(FerimentyError::invalid(
                "voice_limit",
                "/nombre",
                format!(
                    "ya tienes {} voces propias (el máximo es {SAMPLE_MAX_OWN_VOICES})",
                    existing.len()
                ),
                "olvida una voz propia antes de añadir otra",
            ));
        }
        let consent = ConsentRecord {
            atestacion_version: up.attestation_version.clone(),
            atestacion_sha256: up.attestation_sha256.clone(),
            idioma: up.language.clone(),
            fecha_utc: d.clock.now().to_rfc3339(),
            declaraciones: meta.declarations.clone(),
            mayor_de_edad: true,
            muestra_sha256: sha,
        };
        d.tts
            .clone_voice(CloneVoiceRequest {
                id,
                name: meta.name.clone(),
                language: up.language.clone(),
                sample_wav: wav,
                duration_s: info.duration_s,
                ref_text: meta.ref_text.clone(),
                consent,
            })
            .await
    }
    .await;
    for rel in [&rel_in, &rel_wav] {
        if let Ok(p) = d.artifacts.resolve(&store, rel).await {
            let _ = tokio::fs::remove_file(p).await;
        }
    }
    result
}

pub(crate) async fn forget_voice(app: &App, id: &str) -> Result<(), FerimentyError> {
    if !is_clone_id(id) {
        // Las voces incluidas no se borran; cualquier otro id no existe como voz propia.
        return Err(FerimentyError::NotFound(format!("voz propia {id}")));
    }
    let _guard = app.inner.gate(crate::tags::TTS).await?;
    app.inner.d.tts.delete_voice(id).await
}
