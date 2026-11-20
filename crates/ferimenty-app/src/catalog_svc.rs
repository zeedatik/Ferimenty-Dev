//! `CatalogService`.

use crate::core::App;
use async_trait::async_trait;
use ferimenty_domain::logic::catalog::{CORE_STYLE_PRESETS, SCRIPT_CONSTRAINTS, SCRIPT_TONES};
use ferimenty_domain::{Aspect, BeatType, FerimentyError, VoiceInfo};
use ferimenty_playbook::{AssetCatalog, StyleTokens};
use ferimenty_ports::{CatalogService, HealthReport, StylePresetInfo, TemplateInfo};
use serde_json::json;
use std::collections::BTreeMap;

#[async_trait]
impl CatalogService for App {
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
        }
    }
}
