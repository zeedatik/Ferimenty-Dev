//! Extractor de memoria (arquitectura B, contrato v8): un LLM instruct lee el texto FIJO del guion y
//! entrega la ficha de continuidad sin modificarlo. El código la normaliza (límites, catálogo),
//! la verifica contra el texto (nombres y lugares) y, si falla, la repara o degrada sin tocar la
//! historia. Invalidación por hash: una versión cuyo `continuity.meta.text_sha256` no coincide con su
//! texto se vuelve a extraer.

use crate::core::{Ctx, Inner, Outcome};
use crate::llm::Generation;
use crate::script_prompts::{extractor_system, extractor_user};
use crate::tags;
use ferimenty_domain::logic::effort::EffortPolicy;
use ferimenty_domain::logic::hash::script_text_hash;
use ferimenty_domain::logic::llm_text::extract_json;
use ferimenty_domain::logic::memory_checks::{
    MemoryFindings, clamp_continuity, continuity_findings, drop_unverifiable, shrink_to_budget,
};
use ferimenty_domain::logic::script_checks::{fold, name_in_text};
use ferimenty_domain::{
    CancelToken, CastAnchor, ContinuityCharacter, ContinuityLocation, ContinuityMeta,
    ContinuityProp, ContinuityProtagonist, EventKind, FerimentyError, JobId, MemoryDepth, Project,
    Stage, StoryContinuity, StoryMemory, StorySetting, StoryStyle,
};
use ferimenty_playbook::protagonist::{has_person, is_thing_character};
use ferimenty_playbook::{AssetCatalog, StyleTokens};
use ferimenty_ports::LlmRole;
use serde_json::{Value, json};

/// Intentos del extractor: el primero y un reintento con los hallazgos.
const ATTEMPTS: u32 = 2;

#[derive(Clone)]
pub(crate) struct Extracted {
    pub memory: StoryMemory,
    pub continuity: StoryContinuity,
}

struct Parsed {
    extracted: Extracted,
    findings: MemoryFindings,
}

fn clamp_str(value: &str, max: usize) -> String {
    let mut s = value.trim().to_string();
    if s.chars().count() > max {
        s = s
            .chars()
            .take(max)
            .collect::<String>()
            .trim_end()
            .to_string();
    }
    s
}

fn useful(value: &str) -> bool {
    value.chars().any(char::is_alphanumeric)
}

/// Quita claves nulas y desconocidas para que un modelo que añade un campo no tumbe la ficha.
fn sanitize(value: &Value, keys: &[&str]) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    Value::Object(
        object
            .iter()
            .filter(|(k, v)| keys.contains(&k.as_str()) && !v.is_null())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
}

const PROTAGONIST_KEYS: [&str; 8] = [
    "name",
    "role",
    "appearance",
    "personality",
    "goal",
    "flaw",
    "distinguishing_features",
    "inferred",
];
const CHARACTER_KEYS: [&str; 7] = [
    "name",
    "role",
    "appearance",
    "personality",
    "relation",
    "distinguishing_features",
    "inferred",
];
const LOCATION_KEYS: [&str; 10] = [
    "id",
    "name",
    "kind",
    "description",
    "light",
    "time_of_day",
    "weather",
    "colors",
    "objects",
    "inferred",
];
const PROP_KEYS: [&str; 4] = ["name", "description", "owner", "accessory_id"];

/// Lista de objetos saneados; asigna `id` a las localizaciones.
fn items(value: Option<&Value>, keys: &[&str]) -> Vec<Value> {
    let with_id = keys.contains(&"id");
    let Some(Value::Array(list)) = value else {
        return Vec::new();
    };
    list.iter()
        .enumerate()
        .map(|(i, v)| {
            let mut v = sanitize(v, keys);
            if let Some(o) = v.as_object_mut().filter(|_| with_id) {
                o.entry("id")
                    .or_insert_with(|| json!(format!("l{}", i + 1)));
            }
            v
        })
        .collect()
}

fn text_of(v: Option<&Value>, key: &str) -> String {
    v.and_then(|v| v.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

#[derive(Default)]
struct CastRaw {
    name: String,
    symbol_id: String,
    anchor: String,
    accessories: Vec<String>,
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn build_cast(
    raw: Vec<CastRaw>,
    protagonist: &ContinuityProtagonist,
    catalog: &AssetCatalog,
) -> Vec<CastAnchor> {
    let mut used_symbols: Vec<String> = Vec::new();
    let mut cast: Vec<CastAnchor> = Vec::new();
    let mut entries = raw;
    // El protagonista va primero y siempre está en el reparto.
    if !protagonist.name.trim().is_empty()
        && !entries
            .iter()
            .any(|c| fold(&c.name) == fold(&protagonist.name))
    {
        entries.insert(
            0,
            CastRaw {
                name: protagonist.name.clone(),
                anchor: protagonist.appearance.clone(),
                ..Default::default()
            },
        );
    }
    if let Some(i) = entries
        .iter()
        .position(|c| fold(&c.name) == fold(&protagonist.name))
    {
        let first = entries.remove(i);
        entries.insert(0, first);
    }
    for entry in entries {
        let name = clamp_str(&entry.name, 64);
        if !useful(&name) || cast.iter().any(|c| fold(&c.name) == fold(&name)) || cast.len() == 4 {
            continue;
        }
        let symbol = if catalog.cast.contains_key(&entry.symbol_id)
            && !used_symbols.contains(&entry.symbol_id)
        {
            entry.symbol_id.clone()
        } else {
            let preferred = (cast.is_empty()).then(|| "cuerpo".to_string());
            preferred
                .filter(|s| catalog.cast.contains_key(s) && !used_symbols.contains(s))
                .or_else(|| {
                    catalog
                        .cast
                        .keys()
                        .find(|k| !used_symbols.contains(k))
                        .cloned()
                })
                .unwrap_or_else(|| "cuerpo".into())
        };
        used_symbols.push(symbol.clone());
        let mut accessories: Vec<String> = Vec::new();
        for id in entry.accessories {
            if catalog.props.contains_key(&id)
                && !accessories.contains(&id)
                && accessories.len() < 3
            {
                accessories.push(id);
            }
        }
        let anchor = clamp_str(&entry.anchor, 160);
        cast.push(CastAnchor {
            name,
            symbol_id: symbol,
            anchor: if useful(&anchor) {
                anchor
            } else {
                "personaje del relato".into()
            },
            accessories,
        });
    }
    cast
}

fn parse_extraction(
    content: &str,
    style: &StyleTokens,
    text: &str,
    meta: &ContinuityMeta,
    max_chars: usize,
) -> Result<Parsed, String> {
    parse_extraction_with(content, style, text, meta, max_chars, false)
}

/// `name_optional`: video breve sin ningún nombre propio; pedir otra vez el protagonista solo
/// repite la llamada.
fn parse_extraction_with(
    content: &str,
    style: &StyleTokens,
    text: &str,
    meta: &ContinuityMeta,
    max_chars: usize,
    name_optional: bool,
) -> Result<Parsed, String> {
    let v = extract_json(content, "extractor de memoria").map_err(|e| e.to_string())?;
    let object = v
        .as_object()
        .ok_or("responde un objeto JSON con el esquema pedido")?;
    let mut protagonist: ContinuityProtagonist = serde_json::from_value(sanitize(
        object.get("protagonist").unwrap_or(&Value::Null),
        &PROTAGONIST_KEYS,
    ))
    .map_err(|e| format!("protagonist tiene un formato inválido ({e})"))?;
    let people = has_person(text);
    if people && !name_optional && protagonist.name.trim().is_empty() {
        return Err("falta protagonist.name con el nombre del protagonista".into());
    }
    // Sin personas en la historia, una cosa o un lugar no encabeza el reparto; en un breve sin
    // nombres tampoco un nombre que el guion no dice.
    if (!people && is_thing_character(text, &protagonist.name, &protagonist.appearance))
        || (name_optional && !name_in_text(text, &protagonist.name))
    {
        protagonist = serde_json::from_value(json!({"name": ""}))
            .map_err(|e| format!("protagonist tiene un formato inválido ({e})"))?;
    }
    let characters: Vec<ContinuityCharacter> = items(object.get("characters"), &CHARACTER_KEYS)
        .into_iter()
        .enumerate()
        .map(|(i, v)| {
            serde_json::from_value(v)
                .map_err(|e| format!("characters[{i}] tiene un formato inválido ({e})"))
        })
        .collect::<Result<_, _>>()?;
    let locations: Vec<ContinuityLocation> = items(object.get("locations"), &LOCATION_KEYS)
        .into_iter()
        .enumerate()
        .map(|(i, v)| {
            serde_json::from_value(v)
                .map_err(|e| format!("locations[{i}] tiene un formato inválido ({e})"))
        })
        .collect::<Result<_, _>>()?;
    let recurring_props: Vec<ContinuityProp> = items(object.get("recurring_props"), &PROP_KEYS)
        .into_iter()
        .enumerate()
        .map(|(i, v)| {
            serde_json::from_value(v)
                .map_err(|e| format!("recurring_props[{i}] tiene un formato inválido ({e})"))
        })
        .collect::<Result<_, _>>()?;
    let cast_raw: Vec<CastRaw> = object
        .get("cast")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|c| CastRaw {
                    name: text_of(Some(c), "name"),
                    symbol_id: text_of(Some(c), "symbol_id"),
                    anchor: text_of(Some(c), "anchor"),
                    accessories: strings(c.get("accessories")),
                })
                .collect()
        })
        .unwrap_or_default();
    let setting_value = object.get("setting");
    let setting_raw = (
        text_of(setting_value, "place"),
        text_of(setting_value, "era"),
        text_of(setting_value, "backdrop"),
    );
    let style_palette = strings(object.get("style").and_then(|s| s.get("palette")));
    let tone = object
        .get("tone")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let motifs = strings(object.get("motifs"));

    let mut continuity = StoryContinuity {
        protagonist,
        characters,
        locations,
        recurring_props,
        tone,
        motifs,
        meta: meta.clone(),
    };
    clamp_continuity(&mut continuity);

    let catalog = AssetCatalog::embedded();
    let mut cast = build_cast(cast_raw, &continuity.protagonist, catalog);
    cast.retain(|c| !is_thing_character(text, &c.name, &c.anchor));
    // Lo que la propia memoria da como lugar no es del reparto.
    let folded = |s: &str| ferimenty_playbook::brief::fold(&s.trim().to_lowercase());
    cast.retain(|c| {
        let name = folded(&c.name);
        folded(&setting_raw.0) != name
            && !continuity.locations.iter().any(|l| folded(&l.name) == name)
    });
    if !people {
        continuity
            .characters
            .retain(|c| !is_thing_character(text, &c.name, &c.appearance));
    }
    let main = continuity.locations.first();
    let place = clamp_str(&setting_raw.0, 160);
    let era = clamp_str(&setting_raw.1, 160);
    let backdrop = clamp_str(&setting_raw.2, 160);
    let setting = StorySetting {
        place: if useful(&place) {
            place
        } else {
            main.map_or_else(|| "no especificado".into(), |l| clamp_str(&l.name, 160))
        },
        era: if useful(&era) {
            era
        } else {
            "no especificado".into()
        },
        backdrop: if useful(&backdrop) {
            backdrop
        } else {
            main.map(|l| clamp_str(&l.description, 160))
                .filter(|d| useful(d))
                .unwrap_or_else(|| "no especificado".into())
        },
    };
    let mut palette: Vec<String> = Vec::new();
    for token in style_palette {
        if style.colors.contains_key(&token) && !palette.contains(&token) && palette.len() < 6 {
            palette.push(token);
        }
    }
    if palette.is_empty() {
        palette = style.colors.keys().take(3).cloned().collect();
    }
    let memory = StoryMemory {
        setting,
        cast,
        style: StoryStyle {
            preset: style.id.clone(),
            palette,
        },
    };
    let depth = meta.depth;
    let cast_names: Vec<String> = memory.cast.iter().map(|c| c.name.clone()).collect();
    let mut findings = continuity_findings(text, &continuity, &cast_names, depth);
    excuse_absent_protagonist(text, &continuity, &mut findings, name_optional);
    let extra = serde_json::to_string(&memory).map_or(0, |s| s.chars().count());
    shrink_to_budget(&mut continuity, extra, max_chars);
    Ok(Parsed {
        extracted: Extracted { memory, continuity },
        findings,
    })
}

/// Una historia sin personas puede no tener protagonista, y una cosa que lo sea no entra en el
/// reparto: ninguno de los dos casos se pide de nuevo.
fn excuse_absent_protagonist(
    text: &str,
    c: &StoryContinuity,
    findings: &mut MemoryFindings,
    name_optional: bool,
) {
    let p = &c.protagonist;
    if is_thing_character(text, &p.name, &p.appearance) {
        findings
            .hard
            .retain(|f| !f.contains("debe estar también en cast"));
    }
    if (has_person(text) && !name_optional) || !p.name.trim().is_empty() {
        return;
    }
    findings.hard.retain(|f| f != "protagonist.name está vacío");
    findings
        .soft
        .retain(|f| !f.starts_with("falta protagonist."));
}

/// Último recurso tras el reintento: retira lo no verificable en el texto (nunca el protagonista).
fn repair(
    text: &str,
    mut parsed: Parsed,
    depth: MemoryDepth,
    name_optional: bool,
) -> (Parsed, Vec<String>) {
    let mut dropped = drop_unverifiable(text, &mut parsed.extracted.continuity);
    let protagonist = parsed.extracted.continuity.protagonist.name.clone();
    parsed.extracted.memory.cast.retain(|c| {
        let keep = fold(&c.name) == fold(&protagonist) || name_in_text(text, &c.name);
        if !keep {
            dropped.push(c.name.clone());
        }
        keep
    });
    let names: Vec<String> = parsed
        .extracted
        .memory
        .cast
        .iter()
        .map(|c| c.name.clone())
        .collect();
    parsed.findings = continuity_findings(text, &parsed.extracted.continuity, &names, depth);
    // El protagonista ausente ya se trató al leer la respuesta; aquí no se añade un motivo nuevo.
    excuse_absent_protagonist(
        text,
        &parsed.extracted.continuity,
        &mut parsed.findings,
        name_optional,
    );
    (parsed, dropped)
}

impl Inner {
    pub(crate) fn warn_now(
        &self,
        p: &Project,
        job: Option<&JobId>,
        code: &str,
        message: String,
    ) -> impl std::future::Future<Output = ()> + '_ {
        let kind = EventKind::Warning {
            stage: Stage::Script,
            code: code.into(),
            message,
        };
        let id = p.id.clone();
        let job = job.cloned();
        async move {
            self.bus.emit(&id, job.as_ref(), kind).await;
        }
    }

    /// Extrae la memoria de `text` (no modifica nada del proyecto). El llamador sostiene la puerta
    /// del LLM. `Err(LlmOutput)` si no se logra una memoria coherente con el texto.
    pub(crate) async fn extract_memory(
        &self,
        cancel: &CancelToken,
        job: Option<&JobId>,
        p: &Project,
        text: &str,
    ) -> Result<Extracted, FerimentyError> {
        let policy = EffortPolicy::for_settings(&p.ajustes);
        let depth = policy.memory_depth;
        let style = crate::stages::scenes::tokens_for(&p.ajustes.estilo)?;
        let meta = ContinuityMeta {
            text_sha256: script_text_hash(text),
            depth,
            extractor: self.d.llm.describe().model,
            architecture: "B".into(),
            created_at: self.d.clock.now(),
        };
        let candidates = ferimenty_domain::logic::script_checks::name_candidates(text);
        let system = extractor_system(depth);
        let name_optional = p.duracion_objetivo_seg
            < ferimenty_domain::logic::timeline::BRIEF_BELOW_SEG
            && candidates.is_empty();
        let generation =
            Generation::fast(LlmRole::MemoryExtractor, policy.extractor_max_tokens, 0.2);
        let mut retry: Vec<String> = Vec::new();
        let mut best: Option<Parsed> = None;
        let mut last_error = String::from("no se obtuvo respuesta");
        for attempt in 1..=ATTEMPTS {
            let user = extractor_user(p, text, depth, &candidates, &retry);
            let resp = self.chat(cancel, generation, &system, user).await?;
            if resp.truncated {
                last_error = "la respuesta se cortó por el tope de tokens; sé más breve".into();
                self.warn_now(p, job, "memory_retry", last_error.clone())
                    .await;
                retry = vec![last_error.clone()];
                continue;
            }
            match parse_extraction_with(
                &resp.content,
                &style,
                text,
                &meta,
                policy.memory_max_chars,
                name_optional,
            ) {
                Ok(parsed) => {
                    // Faltantes de profundidad: solo se reintenta si son muchos (más de 3).
                    let clean = parsed.findings.hard.is_empty() && parsed.findings.soft.len() <= 3;
                    retry = parsed.findings.lines();
                    if !clean && attempt < ATTEMPTS {
                        self.warn_now(
                            p,
                            job,
                            "memory_retry",
                            format!("La memoria extraída necesita ajustes: {}", retry.join("; ")),
                        )
                        .await;
                    }
                    best = Some(parsed);
                    if clean {
                        break;
                    }
                }
                Err(message) => {
                    tracing::debug!(%message, attempt, "extractor de memoria inválido");
                    last_error = message.clone();
                    if attempt < ATTEMPTS {
                        self.warn_now(
                            p,
                            job,
                            "memory_retry",
                            format!("La respuesta del extractor no sirvió: {message}"),
                        )
                        .await;
                    }
                    retry = vec![message];
                }
            }
        }
        let Some(parsed) = best else {
            return Err(FerimentyError::LlmOutput(last_error));
        };
        let (parsed, dropped) = if parsed.findings.hard.is_empty() {
            (parsed, Vec::new())
        } else {
            repair(text, parsed, depth, name_optional)
        };
        if !dropped.is_empty() {
            self.warn_now(
                p,
                job,
                "memory_inconsistent",
                format!(
                    "Se retiraron de la memoria entradas que no aparecen en el guion: {}",
                    dropped.join(", ")
                ),
            )
            .await;
        }
        if !parsed.findings.hard.is_empty() {
            return Err(FerimentyError::LlmOutput(parsed.findings.hard.join("; ")));
        }
        Ok(parsed.extracted)
    }

    /// Extrae y guarda la memoria en la versión (en `p`, sin persistir). El llamador sostiene la
    /// puerta y guarda el proyecto.
    pub(crate) async fn extract_into(
        &self,
        cancel: &CancelToken,
        job: Option<&JobId>,
        p: &mut Project,
        version: u32,
    ) -> Result<(), FerimentyError> {
        let text = p
            .guion
            .versiones
            .iter()
            .find(|v| v.version == version)
            .map(|v| v.texto.clone())
            .ok_or_else(|| FerimentyError::NotFound(format!("versión {version} del guion")))?;
        let extracted = self.extract_memory(cancel, job, p, &text).await?;
        if let Some(v) = p.guion.versiones.iter_mut().find(|v| v.version == version) {
            v.story_memory = Some(extracted.memory);
            v.continuity = Some(extracted.continuity);
        }
        Ok(())
    }

    /// ¿La versión carece de memoria enriquecida o su hash no coincide con el texto actual?
    pub(crate) fn memory_is_stale(p: &Project, version: u32) -> bool {
        p.guion
            .versiones
            .iter()
            .find(|v| v.version == version)
            .is_some_and(|v| {
                v.continuity
                    .as_ref()
                    .is_none_or(|c| c.meta.text_sha256 != script_text_hash(&v.texto))
            })
    }

    /// Al aprobar (o empezar la segmentación): si la memoria falta o quedó obsoleta, se extrae en un
    /// turno corto. Un fallo NO tumba la aprobación: se avisa (`memory_fallback`) y el flujo sigue
    /// con la `story_memory` que hubiera.
    pub(crate) async fn ensure_continuity(
        &self,
        p: &mut Project,
        version: u32,
        job: Option<&JobId>,
        cancel: &CancelToken,
    ) {
        if !Self::memory_is_stale(p, version) {
            return;
        }
        let had_memory = p
            .guion
            .versiones
            .iter()
            .find(|v| v.version == version)
            .is_some_and(|v| v.continuity.is_some());
        self.warn_now(
            p,
            job,
            "memory_stale",
            if had_memory {
                format!("El texto de la versión {version} cambió: se vuelve a extraer la memoria.")
            } else {
                format!("La versión {version} no tiene memoria enriquecida: se extrae ahora.")
            },
        )
        .await;
        let guard = match self.gate(tags::LLM).await {
            Ok(g) => g,
            Err(e) => {
                self.warn_now(
                    p,
                    job,
                    "memory_fallback",
                    format!("No se pudo extraer la memoria: {e}"),
                )
                .await;
                return;
            }
        };
        let result = self.extract_into(cancel, job, p, version).await;
        let _ = self.unload_llm().await;
        drop(guard);
        match result {
            Ok(()) => {
                if let Err(e) = self.save(p).await {
                    self.warn_now(
                        p,
                        job,
                        "memory_fallback",
                        format!("No se pudo guardar la memoria: {e}"),
                    )
                    .await;
                }
            }
            Err(FerimentyError::Cancelled) => {}
            Err(e) => {
                self.warn_now(
                    p,
                    job,
                    "memory_fallback",
                    format!(
                        "No se pudo extraer la memoria; se conserva la anterior si existe: {e}"
                    ),
                )
                .await;
            }
        }
    }
}

/// Acción manual «Volver a extraer»: repite el extractor sobre la versión pedida (o la aprobada, o
/// la última) sin modificar el texto. Corre como job para poder cancelarse.
pub(crate) async fn run_refresh(
    ctx: &Ctx,
    p: &mut Project,
    version: Option<u32>,
) -> Result<Outcome, FerimentyError> {
    let version = version
        .or(p.guion.version_aprobada)
        .or_else(|| p.guion.versiones.last().map(|v| v.version))
        .ok_or_else(|| {
            FerimentyError::NotFound("el proyecto no tiene versiones del guion".into())
        })?;
    ctx.progress(
        Stage::Script,
        1,
        1,
        format!("Extrayendo la memoria de la versión {version}..."),
        None,
    )
    .await;
    let guard = ctx.inner.gate(tags::LLM).await?;
    let result = ctx
        .inner
        .extract_into(&ctx.cancel, Some(&ctx.job_id), p, version)
        .await;
    let _ = ctx.inner.unload_llm().await;
    drop(guard);
    match result {
        Ok(()) => {
            ctx.inner.save(p).await?;
            Ok(Outcome::done(
                json!({"version": version, "memory": "extracted"}),
            ))
        }
        Err(FerimentyError::Cancelled) => Ok(Outcome::canceled()),
        Err(e) => {
            ctx.warn(
                Stage::Script,
                "memory_fallback",
                format!("No se pudo extraer la memoria: {e}"),
            )
            .await;
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_ports::{ChatRequest, Thinking};
    use ferimenty_testkit::FakeLlm;

    #[test]
    fn a_story_without_people_needs_no_protagonist() {
        let style = StyleTokens::load("simple-eficaz", None).unwrap();
        let empty = r#"{"protagonist":{"name":""},"cast":[]}"#;
        let parse = |text: &str, reply: &str| {
            parse_extraction(reply, &style, text, &meta(MemoryDepth::Basica), 4000)
        };
        let parsed = parse("Una cometa sube sobre el puerto.", empty).unwrap();
        assert!(parsed.extracted.memory.cast.is_empty());
        assert!(parsed.findings.hard.is_empty());
        // Un lugar puesto como protagonista de un vehículo no se vuelve una persona.
        let place = r#"{"protagonist":{"name":"castillo"},"cast":[{"name":"castillo","symbol_id":"cuerpo"}]}"#;
        let parsed = parse("Un tranvía llega al castillo.", place).unwrap();
        assert!(parsed.extracted.memory.cast.is_empty());
        assert!(parse("Teresa abre el paraguas.", empty).is_err());
    }

    fn meta(depth: MemoryDepth) -> ContinuityMeta {
        ContinuityMeta {
            text_sha256: "h".into(),
            depth,
            extractor: "fake".into(),
            architecture: "B".into(),
            created_at: serde_json::from_value(json!("2026-11-19T00:00:00Z")).unwrap(),
        }
    }

    fn fake_story() -> String {
        FakeLlm::valid_content(&ChatRequest {
            role: LlmRole::ScriptWriter,
            system: String::new(),
            user: "IDEA: x\npalabras: 138-186 (objetivo 162)".into(),
            json_schema: None,
            temperature: 0.0,
            max_tokens: 100,
            thinking: Thinking::Off,
            stream_to: None,
        })
    }

    fn fake_memory(text: &str) -> String {
        FakeLlm::valid_content(&ChatRequest {
            role: LlmRole::MemoryExtractor,
            system: String::new(),
            user: format!(
                "CANDIDATOS DE PROTAGONISTA (calculados): [{{\"name\":\"Marta\"}}]\nGUION APROBADO:\n{text}"
            ),
            json_schema: None,
            temperature: 0.0,
            max_tokens: 100,
            thinking: Thinking::Off,
            stream_to: None,
        })
    }

    #[test]
    fn the_fake_extractor_output_is_a_consistent_memory_at_every_depth() {
        let text = fake_story();
        let style = StyleTokens::load("simple-eficaz", None).unwrap();
        for depth in [
            MemoryDepth::Basica,
            MemoryDepth::Estandar,
            MemoryDepth::Profunda,
        ] {
            let parsed = parse_extraction(&fake_memory(&text), &style, &text, &meta(depth), 6000)
                .unwrap_or_else(|e| panic!("{depth:?}: {e}"));
            assert!(
                parsed.findings.hard.is_empty(),
                "{depth:?}: {:?}",
                parsed.findings
            );
            assert_eq!(parsed.extracted.memory.cast[0].name, "Marta");
            assert_eq!(parsed.extracted.continuity.locations[0].id, "l1");
        }
    }

    #[test]
    fn unverifiable_names_are_repaired_without_touching_the_protagonist() {
        let text = fake_story();
        let style = StyleTokens::load("simple-eficaz", None).unwrap();
        let mut value: Value = serde_json::from_str(&fake_memory(&text)).unwrap();
        value["characters"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "Valeria"}));
        value["locations"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "Mercado", "kind": "secundaria"}));
        value["cast"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "Valeria", "symbol_id": "defensa"}));
        let parsed = parse_extraction(
            &value.to_string(),
            &style,
            &text,
            &meta(MemoryDepth::Estandar),
            6000,
        )
        .unwrap();
        assert!(!parsed.findings.hard.is_empty());
        let (fixed, dropped) = repair(&text, parsed, MemoryDepth::Estandar, false);
        assert!(fixed.findings.hard.is_empty(), "{:?}", fixed.findings);
        assert!(
            dropped.contains(&"Valeria".to_string()) && dropped.contains(&"Mercado".to_string())
        );
        assert_eq!(fixed.extracted.continuity.protagonist.name, "Marta");
        assert!(
            fixed
                .extracted
                .memory
                .cast
                .iter()
                .all(|c| c.name != "Valeria")
        );
    }

    #[test]
    fn a_protagonist_missing_from_the_text_is_not_repairable() {
        let text = fake_story();
        let style = StyleTokens::load("simple-eficaz", None).unwrap();
        let mut value: Value = serde_json::from_str(&fake_memory(&text)).unwrap();
        value["protagonist"]["name"] = json!("Valeria");
        let parsed = parse_extraction(
            &value.to_string(),
            &style,
            &text,
            &meta(MemoryDepth::Basica),
            6000,
        )
        .unwrap();
        let (fixed, _) = repair(&text, parsed, MemoryDepth::Basica, false);
        assert!(!fixed.findings.hard.is_empty());
    }

    #[test]
    fn invalid_json_and_a_missing_protagonist_name_are_retry_errors() {
        let style = StyleTokens::load("simple-eficaz", None).unwrap();
        let text = fake_story();
        assert!(
            parse_extraction(
                "no es json",
                &style,
                &text,
                &meta(MemoryDepth::Basica),
                6000
            )
            .is_err()
        );
        assert!(
            parse_extraction(
                r#"{"protagonist":{"name":""}}"#,
                &style,
                &text,
                &meta(MemoryDepth::Basica),
                6000
            )
            .is_err()
        );
    }
}
