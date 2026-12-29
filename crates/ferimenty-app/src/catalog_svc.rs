//! `CatalogService`.

use crate::core::App;
use async_trait::async_trait;
use ferimenty_domain::logic::catalog::{CORE_STYLE_PRESETS, SCRIPT_CONSTRAINTS, SCRIPT_TONES};
use ferimenty_domain::logic::hash::sha256_hex;
use ferimenty_domain::{
    Aspect, BeatType, CancelToken, FerimentyError, ProjectId, VoiceEngineStatus, VoiceInfo,
    VoiceRef,
};
use ferimenty_playbook::{AssetCatalog, StyleTokens};
use ferimenty_ports::{
    CatalogService, HealthReport, SpeechRequest, StylePresetInfo, TemplateInfo, VoiceCloneUpload,
};
use serde_json::json;
use std::collections::BTreeMap;

/// Frase fija de la muestra de voz (~15 palabras, vocales y consonantes variadas).
pub const PREVIEW_TEXT: &str =
    "Hola, soy tu narrador. Con esta voz voy a contar tu historia, de principio a fin.";
const PREVIEW_EN: &str =
    "Hello. This is your narrator. Let's tell your story, one scene at a time.";
/// Carpeta reservada del almacén de artefactos para la caché de muestras (no es un proyecto).
const PREVIEW_STORE: &str = "_voces";

#[async_trait]
impl CatalogService for App {
    fn brand_watermark(&self) -> Option<bool> {
        Some(self.inner.cfg.brand_watermark)
    }

    async fn video_quota_status(&self) -> Option<serde_json::Value> {
        Some(self.video_quota()?.quota_status().await)
    }

    async fn styles(&self) -> Vec<StylePresetInfo> {
        let templates: Vec<String> = AssetCatalog::embedded().templates.keys().cloned().collect();
        CORE_STYLE_PRESETS
            .iter()
            .filter_map(|id| {
                let t = StyleTokens::load(id, None).ok()?;
                Some(StylePresetInfo {
                    id: (*id).to_string(),
                    nombre: t.name,
                    aspectos: Aspect::ALL.to_vec(),
                    plantillas: templates.clone(),
                })
            })
            .collect()
    }

    async fn library_search(
        &self,
        query: &str,
        limit: usize,
    ) -> Vec<ferimenty_ports::LibrarySymbolInfo> {
        let lib = ferimenty_playbook::icons::Library::embedded();
        lib.search(
            query.trim().chars().take(80).collect::<String>().as_str(),
            limit.clamp(1, 12),
            None,
        )
        .into_iter()
        .filter(|h| h.score >= 0.35)
        .map(|h| ferimenty_ports::LibrarySymbolInfo {
            label: lib.label(&h.id).unwrap_or_default().to_string(),
            score: (h.score.clamp(0.0, 1.0) * 100.0).round() as u8,
            id: h.id,
        })
        .collect()
    }

    async fn library_symbol_svg(&self, id: &str) -> Result<String, FerimentyError> {
        ferimenty_playbook::icons::Library::embedded()
            .get(id)
            .map(|i| ferimenty_playbook::icons::preview_svg(&i.symbol))
            .ok_or_else(|| FerimentyError::NotFound(format!("símbolo {id}")))
    }

    async fn tones(&self) -> BTreeMap<String, String> {
        SCRIPT_TONES
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    async fn restrictions(&self) -> BTreeMap<String, String> {
        SCRIPT_CONSTRAINTS
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    async fn templates(&self, preset: Option<&str>) -> Vec<TemplateInfo> {
        if let Some(p) = preset
            && StyleTokens::load(p, None).is_err()
        {
            return Vec::new();
        }
        AssetCatalog::embedded()
            .templates
            .values()
            .map(|t| {
                let mut slots: Vec<String> =
                    t.v.cast.keys().chain(t.v.props.keys()).cloned().collect();
                slots.sort();
                slots.dedup();
                TemplateInfo {
                    id: t.id.clone(),
                    for_types: serde_json::from_value::<BeatType>(json!(t.kind))
                        .map(|b| vec![b])
                        .unwrap_or_default(),
                    slots,
                    limits: json!({
                        "cast_min": t.cast_min,
                        "cast_max": t.cast_max,
                        "props_max": t.props_max,
                        "requires_fragment": t.requires_fragment,
                        "title_max_words": 7,
                        "title_max_chars": 64,
                    }),
                }
            })
            .collect()
    }

    async fn voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError> {
        self.inner.d.tts.list_voices().await
    }

    async fn voice_preview(&self, id: &str) -> Result<Vec<u8>, FerimentyError> {
        let d = &self.inner.d;
        let voice = d
            .tts
            .list_voices()
            .await?
            .into_iter()
            .find(|v| v.id == id)
            .ok_or_else(|| FerimentyError::NotFound(format!("voz {id}")))?;
        let preview = if voice.idioma.split(['-', '_']).next() == Some("en") {
            PREVIEW_EN
        } else {
            PREVIEW_TEXT
        };
        let key = sha256_hex(
            format!(
                "{}\n{}\n{}\n{}",
                d.tts.version(),
                voice.id,
                voice.idioma,
                preview
            )
            .as_bytes(),
        );
        let store = ProjectId::new(PREVIEW_STORE);
        let rel = format!("preview/{key}.wav");
        // La muestra de una voz propia no se guarda en caché: «olvidar» debe borrar todo.
        let cacheable = voice.tipo != "sample";
        if cacheable
            && d.artifacts.exists(&store, &rel).await
            && let Ok(bytes) = tokio::fs::read(d.artifacts.resolve(&store, &rel).await?).await
        {
            return Ok(bytes);
        }
        // `synthesize` escribe en una ruta: se usa una temporal por llamada y se publica con
        // `put_bytes` (atómico), de modo que dos peticiones simultáneas no se pisan.
        let tmp = d
            .artifacts
            .resolve(&store, &format!("preview/{key}.{}.tmp.wav", d.ids.new_id()))
            .await?;
        // La síntesis carga el modelo de voz: un solo recurso pesado a la vez (turno local).
        let guard = self.inner.gate(crate::tags::TTS).await?;
        let result = d
            .tts
            .synthesize(
                SpeechRequest {
                    text: preview.into(),
                    voice: VoiceRef::Builtin(voice.id.clone()),
                    language: voice.idioma.clone(),
                    out_wav: tmp.clone(),
                },
                &CancelToken::default(),
            )
            .await;
        let _ = d.tts.unload().await;
        drop(guard);
        let bytes = tokio::fs::read(&tmp).await;
        let _ = tokio::fs::remove_file(&tmp).await;
        result?;
        let bytes = bytes.map_err(|e| FerimentyError::Internal(format!("muestra de voz: {e}")))?;
        if cacheable {
            d.artifacts.put_bytes(&store, &rel, &bytes).await?;
        }
        Ok(bytes)
    }

    fn voice_cloning_available(&self) -> bool {
        self.inner.d.tts.supports_cloning()
    }

    async fn voice_engine_status(&self) -> VoiceEngineStatus {
        self.inner.d.tts.engine_status().await
    }

    async fn voice_engine_install(&self) -> Result<VoiceEngineStatus, FerimentyError> {
        self.inner.d.tts.install_engine().await?;
        Ok(self.inner.d.tts.engine_status().await)
    }

    async fn voice_engine_cancel(&self) {
        self.inner.d.tts.cancel_install().await;
    }

    async fn clone_voice(&self, upload: VoiceCloneUpload) -> Result<VoiceInfo, FerimentyError> {
        crate::voice_svc::clone_voice(self, upload).await
    }

    async fn forget_voice(&self, id: &str) -> Result<(), FerimentyError> {
        crate::voice_svc::forget_voice(self, id).await
    }

    async fn llm_diagnostics(&self) -> Option<ferimenty_ports::LlmDiagnostics> {
        self.inner.d.llm.diagnostics().await
    }

    async fn health(&self) -> HealthReport {
        let d = &self.inner.d;
        let c = &self.inner.cfg;
        let b = d.llm.describe();
        let label = |k: &str, default: &str| {
            c.labels
                .get(k)
                .cloned()
                .unwrap_or_else(|| default.to_string())
        };
        let mut adapters = BTreeMap::new();
        adapters.insert("llm".into(), format!("{}:{}", b.adapter, b.model));
        adapters.insert("tts".into(), d.tts.version());
        adapters.insert("capture".into(), d.capturer.version());
        adapters.insert("align".into(), label("align", "aligner"));
        adapters.insert("assembler".into(), label("assembler", "assembler"));
        HealthReport {
            status: "ok".into(),
            version: c.version.clone(),
            adapters,
            tools: c.tools.clone(),
            esfuerzos_disponibles: if c.script_thinking_budget_tokens.is_some_and(|n| n > 0) {
                ferimenty_domain::ScriptEffort::ALL.to_vec()
            } else {
                vec![ferimenty_domain::ScriptEffort::Low]
            },
            vision_local_disponible: d.vision.is_some()
                && c.tools.get("ollama").copied().unwrap_or(true),
            carpeta_entrega: c.delivery_dir.as_ref().map(|d| d.display().to_string()),
            difusion_local_disponible: d.illustrator.as_ref().is_some_and(|e| e.ready()),
        }
    }
}
