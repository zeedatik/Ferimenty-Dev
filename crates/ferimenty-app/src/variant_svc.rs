//! El mismo video en otro idioma. La versión es un proyecto vinculado al original que REUTILIZA lo visual (en 2D
//! sus imágenes; en 3D sus documentos, modelos, escenarios, cámaras y animación, sin pedir imágenes 2D) y el
//! montaje, y rehace lo que depende del idioma: guion (traducción adaptada, hecha por la IA de pago o por el
//! modelo local), voz, subtítulos y los rótulos que se ven en pantalla. Los labios 3D solo si se pide `lip_sync`.

use crate::core::{App, Plan};
use crate::llm::Generation;
use crate::stages::{issue, validation};
use ferimenty_domain::logic::{lang, llm_text, timeline};
use ferimenty_domain::{
    Animation, CancelToken, FerimentyError, PipelineState, Project, ProjectId, Script,
    ScriptVersion, VoiceRef,
};
use ferimenty_ports::{
    BeatTranslation, CreateProject, LanguageVariantInput, LlmRole, ProjectService,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// En la carpeta del original: `{"en": "<id de la versión>"}`.
const LINKS: &str = "variantes.json";
/// En la carpeta de la versión: `{"origen": "<id>", "idioma": "en"}`.
const ORIGIN: &str = "variante-de.json";
const LANGUAGES: [&str; 2] = ["es", "en"];

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(format!("versión por idioma: {e}"))
}

fn language_name(code: &str) -> &'static str {
    match code {
        "es" => "español",
        "en" => "inglés",
        _ => "otro idioma",
    }
}

/// Copia un árbol de archivos con enlaces duros cuando se puede (mismo disco: no duplica los PNG) y copia si no.
/// Rechaza los enlaces simbólicos: el origen no debe poder sacar archivos de su carpeta.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_symlink() {
            return Err(std::io::Error::other("enlace simbólico en el proyecto"));
        } else if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".tmp") || name.ends_with(".part") {
                continue;
            }
            if std::fs::hard_link(entry.path(), &target).is_err() {
                std::fs::copy(entry.path(), &target)?;
            }
        }
    }
    Ok(())
}

/// Lo que se manda a traducir de cada escena.
fn source_items(p: &Project) -> Vec<Value> {
    p.beats
        .iter()
        .map(|b| {
            let (title, chip) = b.escena.as_ref().map_or((None, None), |s| {
                (
                    Some(s.spec.title.text.clone()).filter(|t| !t.trim().is_empty()),
                    s.spec.chip.clone().filter(|c| !c.trim().is_empty()),
                )
            });
            json!({"id": b.id.as_str(), "narration": b.texto_narracion, "title": title, "chip": chip})
        })
        .collect()
}

pub(crate) fn translation_system(from: &str, to: &str) -> String {
    format!(
        "Eres un adaptador de guiones para video. Recibes la narración de un video en {from} y la entregas en {to}, \
         lista para decirse en voz alta. ADAPTA, no traduzcas palabra por palabra: frases naturales y con ritmo oral, \
         el mismo tono, los mismos hechos y los nombres propios sin cambiar. No añadas ni quites información. Cada \
         escena debe durar casi lo mismo: conserva el número de palabras con un margen de ±15 %. Escribe las cifras \
         con dígitos normales. Si una escena trae `title` o `chip` (textos que se leen en pantalla), tradúcelos \
         cortos (el título, máximo 7 palabras y 64 caracteres). Responde SOLO con JSON: \
         {{\"beats\":[{{\"id\":\"...\",\"narration\":\"...\",\"title\":\"...\",\"chip\":\"...\"}}]}}, con TODAS las \
         escenas en el mismo orden y los mismos id."
    )
}

/// Interpreta la respuesta del modelo y la comprueba contra el original (mismos id, textos no vacíos, idioma).
pub(crate) fn parse_translations(
    content: &str,
    source: &Project,
    to: &str,
) -> Result<Vec<BeatTranslation>, String> {
    let v = llm_text::extract_json(content, "traductor").map_err(|e| e.to_string())?;
    let list = v["beats"].as_array().ok_or("falta la lista \"beats\"")?;
    let items: Vec<BeatTranslation> = serde_json::from_value(Value::Array(list.clone()))
        .map_err(|e| format!("formato de la traducción: {e}"))?;
    check_translations(&items, source, to)?;
    Ok(items)
}

/// Misma comprobación para lo que entrega un cliente MCP.
pub(crate) fn check_translations(
    items: &[BeatTranslation],
    source: &Project,
    to: &str,
) -> Result<(), String> {
    if items.len() != source.beats.len() {
        return Err(format!(
            "hacen falta {} escenas y llegaron {}",
            source.beats.len(),
            items.len()
        ));
    }
    for (item, beat) in items.iter().zip(&source.beats) {
        // `s01` (list_scenes) y `b01` (guion) nombran la misma escena.
        if item.id != beat.id.as_str() && item.id != beat.id.scene_id() {
            return Err(format!(
                "la escena {} debe ir en el lugar de {}",
                item.id,
                beat.id.scene_id()
            ));
        }
        if item.narration.trim().is_empty() {
            return Err(format!("la escena {} no tiene narración", item.id));
        }
        // Si el texto sigue claramente en el idioma de origen, la traducción no se hizo.
        if let Some(found) = lang::detect(&item.narration)
            && found != to
        {
            return Err(format!(
                "la escena {} sigue en {}, no en {}",
                item.id,
                language_name(found),
                language_name(to)
            ));
        }
    }
    Ok(())
}

/// Lanza la creación de una versión en segundo plano. Es una función normal (no `async`) a propósito: así el
/// tipo del futuro no entra en el del ensamblado y se evita el ciclo ensamblar -> crear versión -> ensamblar.
fn spawn_translation(app: App, id: ProjectId, language: String, start: bool, lip_sync: bool) {
    tokio::spawn(async move {
        app.translate_and_finish(&id, &language, start, lip_sync).await;
    });
}

impl App {
    async fn read_json(&self, id: &ProjectId, rel: &str) -> Option<Value> {
        let path = self.inner.path(id, rel).await.ok()?;
        serde_json::from_slice(&tokio::fs::read(path).await.ok()?).ok()
    }

    async fn write_json(&self, id: &ProjectId, rel: &str, v: &Value) -> Result<(), FerimentyError> {
        let path = self.inner.path(id, rel).await?;
        if let Some(dir) = path.parent() {
            tokio::fs::create_dir_all(dir).await.map_err(io)?;
        }
        let bytes =
            serde_json::to_vec_pretty(v).map_err(|e| FerimentyError::Internal(e.to_string()))?;
        tokio::fs::write(path, bytes).await.map_err(io)
    }

    /// Voz de calidad alta del idioma pedido; si no hay, la predeterminada.
    async fn voice_for(&self, language: &str) -> VoiceRef {
        let voices = ferimenty_ports::CatalogService::voices(self)
            .await
            .unwrap_or_default();
        let found = voices
            .iter()
            .filter(|v| {
                v.idioma
                    .split(['-', '_'])
                    .next()
                    .is_some_and(|l| l.eq_ignore_ascii_case(language))
            })
            .min_by_key(|v| {
                (
                    v.calidad.as_deref() != Some("alta"),
                    v.requiere_modelo && v.calidad.as_deref() != Some("alta"),
                )
            });
        found.map_or_else(
            || VoiceRef::Builtin("default".into()),
            |v| VoiceRef::Builtin(v.id.clone()),
        )
    }

    /// La traducción adaptada con el modelo local, con reintentos que devuelven el error como feedback.
    async fn translate_with_llm(
        &self,
        source: &Project,
        to: &str,
        cancel: &CancelToken,
    ) -> Result<Vec<BeatTranslation>, FerimentyError> {
        let from = source
            .ajustes
            .idioma
            .split(['-', '_'])
            .next()
            .unwrap_or("es")
            .to_string();
        let system = translation_system(language_name(&from), language_name(to));
        let user = serde_json::to_string_pretty(&json!({"beats": source_items(source)}))
            .map_err(|e| FerimentyError::Internal(e.to_string()))?;
        let generation = Generation::fast(LlmRole::ScriptWriter, 6000, 0.3);
        let mut prompt = user.clone();
        let mut last = String::new();
        for _ in 0..self.inner.cfg.llm_max_retries.max(1) {
            let resp = self
                .inner
                .chat(cancel, generation, &system, prompt.clone())
                .await?;
            let parsed = if resp.truncated {
                Err("la respuesta se cortó; responde más corto".to_string())
            } else {
                parse_translations(&resp.content, source, to)
            };
            match parsed {
                Ok(items) => return Ok(items),
                Err(msg) => {
                    prompt = format!(
                        "{user}\n\nTU RESPUESTA ANTERIOR FUE INVÁLIDA: {msg}\nCorrígela y responde de nuevo con el mismo formato."
                    );
                    last = msg;
                }
            }
        }
        Err(FerimentyError::LlmOutput(last))
    }

    /// Estado de una versión en `variantes.json`: `{"proyecto": id, "estado": "listo"}`, `traduciendo` o `error`.
    async fn set_link(&self, id: &ProjectId, language: &str, state: Value) {
        let mut links = self.read_json(id, LINKS).await.unwrap_or_else(|| json!({}));
        links[language] = state;
        let _ = self.write_json(id, LINKS, &links).await;
    }

    pub(crate) async fn make_language_variant(
        &self,
        id: &ProjectId,
        input: LanguageVariantInput,
    ) -> Result<Value, FerimentyError> {
        let language = input.language.trim().to_ascii_lowercase();
        let src = self.inner.load(id).await?;
        let src_lang = src
            .ajustes
            .idioma
            .split(['-', '_'])
            .next()
            .unwrap_or("es")
            .to_ascii_lowercase();
        if !LANGUAGES.contains(&language.as_str()) {
            return Err(validation(vec![issue(
                "language_unsupported",
                "/language",
                "Por ahora hay versiones en español (es) e inglés (en).",
                None,
            )]));
        }
        if language == src_lang {
            return Err(validation(vec![issue(
                "same_language",
                "/language",
                "El video ya está en ese idioma.",
                Some("Elige el otro idioma."),
            )]));
        }
        // Ya existe (o se está traduciendo): se devuelve, no se duplica.
        if let Some(link) = self
            .read_json(id, LINKS)
            .await
            .map(|v| v[&language].clone())
        {
            let existing = link["proyecto"].as_str().map(str::to_owned);
            if let Some(existing) = existing
                && self
                    .inner
                    .load(&ProjectId::new(existing.clone()))
                    .await
                    .is_ok()
            {
                let mut out = json!({"proyecto": existing, "idioma": language, "ya_existia": true, "estado": "listo"});
                if input.lip_sync {
                    let version = self.inner.load(&ProjectId::new(existing)).await?;
                    if crate::scene3d::mouth::release(&self.inner, &version).await? {
                        out["labios"] = json!("Seguirán la voz nueva cuando vuelvas a ensamblar esa versión.");
                    }
                }
                return Ok(out);
            }
            if link["estado"] == "traduciendo" {
                return Ok(
                    json!({"idioma": language, "ya_existia": true, "estado": "traduciendo"}),
                );
            }
        }
        if src.beats.is_empty() {
            return Err(validation(vec![issue(
                "script_missing",
                "/proyecto",
                "El proyecto todavía no tiene escenas con narración que traducir.",
                Some("Aprueba el guion y divide las escenas antes de crear la versión."),
            )]));
        }
        // Solo el 2D necesita sus imágenes. Un proyecto 3D, o montado aparte, reutiliza sus documentos y fuentes.
        let without_images = src.ajustes.animacion == Some(Animation::ThreeD)
            || crate::montage_svc::has_montage(&self.inner, id).await
            || self.imported_render(id).await;
        if !without_images {
            let with_3d = crate::scene3d::beats_with_documents(&self.inner, &src).await;
            let missing: Vec<String> = src
                .beats
                .iter()
                .enumerate()
                .filter(|(i, b)| {
                    !with_3d.contains(i) && b.escena.as_ref().is_none_or(|s| s.png.is_none())
                })
                .map(|(_, b)| b.id.scene_id())
                .collect();
            if !missing.is_empty() {
                return Err(validation(vec![issue(
                    "images_missing",
                    "/proyecto",
                    format!(
                        "Este video es 2D y le falta la imagen de {}: la versión en otro idioma las reutiliza.",
                        missing.join(", ")
                    ),
                    Some("Termina las imágenes y vuelve a intentarlo."),
                )]));
            }
        }
        match input.translations {
            // La traduce quien llama (IA de pago): rápido, se hace aquí.
            Some(items) => {
                check_translations(&items, &src, &language).map_err(|m| {
                    validation(vec![issue("translation_invalid", "/translations", m, None)])
                })?;
                self.finish_variant(id, &src, &language, items, input.montage_texts, input.start, input.lip_sync)
                    .await
            }
            // La traduce el modelo local: tarda más que una petición, sigue en segundo plano.
            None => {
                self.set_link(id, &language, json!({"estado": "traduciendo"}))
                    .await;
                spawn_translation(self.clone(), id.clone(), language.clone(), input.start, input.lip_sync);
                Ok(json!({"idioma": language, "ya_existia": false, "estado": "traduciendo"}))
            }
        }
    }

    /// Traduce con el modelo local y crea la versión; si algo falla, lo deja anotado para la pantalla.
    async fn translate_and_finish(&self, id: &ProjectId, language: &str, start: bool, lip_sync: bool) {
        let outcome = async {
            let src = self.inner.load(id).await?;
            let items = self
                .translate_with_llm(&src, language, &CancelToken::new())
                .await?;
            self.finish_variant(id, &src, language, items, None, start, lip_sync)
                .await
        }
        .await;
        if let Err(e) = outcome {
            tracing::warn!(error = %e, "no se pudo crear la versión por idioma");
            self.set_link(
                id,
                language,
                json!({"estado": "error", "mensaje": e.to_string()}),
            )
            .await;
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn finish_variant(
        &self,
        id: &ProjectId,
        src: &Project,
        language: &str,
        translations: Vec<BeatTranslation>,
        montage_texts: Option<Vec<String>>,
        start: bool,
        lip_sync: bool,
    ) -> Result<Value, FerimentyError> {
        // Proyecto nuevo con los mismos ajustes, en el otro idioma y con una voz de ese idioma.
        let mut settings = src.ajustes.clone();
        settings.idioma = language.to_string();
        settings.voz = self.voice_for(language).await;
        // Una versión no pide más versiones.
        settings.idiomas_extra.clear();
        let created = self
            .create(CreateProject {
                nombre: format!("{} ({})", src.nombre, language.to_uppercase()),
                prompt_inicial: src.prompt_inicial.clone(),
                duracion_objetivo_seg: src.duracion_objetivo_seg,
                ajustes: settings,
            })
            .await?;
        let new_id = created.id;
        let reused = match self
            .fill_variant(src, &new_id, language, &translations, montage_texts, lip_sync)
            .await
        {
            Ok(reused) => reused,
            Err(e) => {
                // No dejar un proyecto a medias: si algo falló, la versión no existe.
                let _ = ferimenty_ports::ProjectService::delete(self, &new_id).await;
                return Err(e);
            }
        };
        self.set_link(
            id,
            language,
            json!({"proyecto": new_id.to_string(), "estado": "listo"}),
        )
        .await;
        self.write_json(
            &new_id,
            ORIGIN,
            &json!({"origen": id.to_string(), "idioma": language}),
        )
        .await?;
        let job = if start {
            Some(
                self.launch(
                    &new_id,
                    Plan::All {
                        force_approve: true,
                    },
                )
                .await?
                .to_string(),
            )
        } else {
            None
        };
        Ok(
            json!({"proyecto": new_id.to_string(), "idioma": language, "ya_existia": false, "estado": "listo", "trabajo": job, "reutilizado": reused}),
        )
    }

    /// Rellena el proyecto nuevo con las escenas del original traducidas y sus imágenes.
    async fn fill_variant(
        &self,
        src: &Project,
        new_id: &ProjectId,
        language: &str,
        translations: &[BeatTranslation],
        montage_texts: Option<Vec<String>>,
        lip_sync: bool,
    ) -> Result<Value, FerimentyError> {
        let mut p = self.inner.load(new_id).await?;
        // La versión dura lo mismo que el original, aunque sea anterior al ritmo actual.
        p.ajustes.ritmo_video = src.ajustes.ritmo_video;
        let mut beats = src.beats.clone();
        let mut voices = std::collections::BTreeMap::new();
        for (beat, tr) in beats.iter_mut().zip(translations) {
            let old_words = timeline::count_words(&beat.texto_narracion).max(1);
            beat.texto_narracion = llm_text::strip_sound_annotations(tr.narration.trim());
            let new_words = timeline::count_words(&beat.texto_narracion).max(1);
            beat.duracion_estimada_seg = timeline::estimate_duration_seg(&beat.texto_narracion);
            beat.audio = None;
            // Un personaje con voz propia sigue teniendo la suya, ahora en el idioma nuevo.
            if let Some(old) = beat.voz.take() {
                let key = serde_json::to_string(&old).unwrap_or_default();
                if !voices.contains_key(&key) {
                    let used: Vec<VoiceRef> = voices.values().cloned().collect();
                    let voice = self.character_voice(language, &old, &p.ajustes.voz, &used).await;
                    voices.insert(key.clone(), voice);
                }
                beat.voz = voices.get(&key).cloned();
            }
            // El corte entre dos tomas cae en la misma proporción de la narración nueva.
            if let Some(split) = beat.visual_split.as_mut() {
                split.after_word = (split.after_word * new_words / old_words)
                    .clamp(1, new_words.saturating_sub(1).max(1));
            }
            // La imagen tomada del 3D no lleva rótulos: sigue valiendo tal cual.
            let from_3d = beat
                .escena
                .as_ref()
                .and_then(|s| s.png.as_ref())
                .is_some_and(|a| a.ruta.starts_with("png/shot3d-"));
            if let Some(scene) = beat.escena.as_mut().filter(|_| !from_3d) {
                let mut changed = false;
                if let Some(title) = tr.title.as_deref().map(str::trim).filter(|t| !t.is_empty())
                    && title != scene.spec.title.text
                {
                    scene.spec.title.text = title.chars().take(64).collect();
                    scene.spec.title.accent_word = scene
                        .spec
                        .title
                        .accent_word
                        .take()
                        .filter(|w| scene.spec.title.text.contains(w.as_str()));
                    changed = true;
                }
                if let Some(chip) = tr.chip.as_deref().map(str::trim).filter(|c| !c.is_empty())
                    && scene.spec.chip.as_deref() != Some(chip)
                {
                    scene.spec.chip = Some(chip.to_string());
                    changed = true;
                }
                if changed {
                    // El texto de pantalla cambió: la escena se vuelve a capturar con el nuevo rótulo.
                    scene.spec_hash = ferimenty_scene::spec_hash(&scene.spec);
                    scene.png = None;
                    scene.estado = ferimenty_domain::SceneStatus::Pendiente;
                    scene.informe = None;
                }
            }
        }
        let text = beats
            .iter()
            .map(|b| b.texto_narracion.clone())
            .collect::<Vec<_>>()
            .join("\n\n");
        p.beats = beats;
        p.personajes = src.personajes.clone();
        p.siguiente_beat = src.siguiente_beat;
        p.guion = Script {
            versiones: vec![ScriptVersion {
                version: 1,
                texto: text,
                feedback: None,
                story_memory: None,
                continuity: None,
                creado_en: self.inner.d.clock.now(),
            }],
            aprobado_por_usuario: true,
            version_aprobada: Some(1),
        };
        p.estado = PipelineState::Segmentado;
        self.inner.save(&mut p).await?;
        // Las imágenes y los recursos del original se comparten (enlaces duros: no duplican el disco).
        // `medios` son los sonidos y videos del montaje; `renders/.clips`, los tramos ya codificados: los que no
        // llevan voz ni texto salen idénticos y no se vuelven a renderizar.
        for dir in ["png", "assets", "estilo", "arte", "medios", "renders/.clips"] {
            let from = self.inner.path(&src.id, dir).await?;
            if from.is_dir() {
                let to = self.inner.path(new_id, dir).await?;
                let (a, b): (PathBuf, PathBuf) = (from, to);
                tokio::task::spawn_blocking(move || copy_tree(&a, &b))
                    .await
                    .map_err(|e| FerimentyError::Internal(e.to_string()))?
                    .map_err(io)?;
            }
        }
        let mut scenes = crate::scene3d::adopt(&self.inner, src, &p, lip_sync).await?;
        let montage = self.adopt_montage(src, new_id, montage_texts).await?;
        // Con montaje propio solo hacen falta las escenas que él usa.
        if let Some(doc) = crate::montage_svc::load(&self.inner, new_id).await?
            && let Some(missing) = scenes["faltan"].as_array_mut()
        {
            missing.retain(|m| doc.segments.iter().any(|s| s.scene.as_deref() == m.as_str()));
        }
        Ok(json!({"escenas_3d": scenes, "montaje": montage}))
    }

    /// Una voz del idioma nuevo para un personaje: del mismo género y distinta de las ya repartidas.
    async fn character_voice(
        &self,
        language: &str,
        old: &VoiceRef,
        main: &VoiceRef,
        used: &[VoiceRef],
    ) -> VoiceRef {
        let voices = ferimenty_ports::CatalogService::voices(self)
            .await
            .unwrap_or_default();
        let genre = match old {
            VoiceRef::Builtin(id) => voices
                .iter()
                .find(|v| v.id == *id)
                .and_then(|v| v.genero.clone()),
            // Una voz clonada de una muestra sirve para cualquier idioma.
            VoiceRef::Sample(_) => return old.clone(),
        };
        voices
            .iter()
            .filter(|v| {
                v.tipo == "builtin"
                    && v.idioma
                        .split(['-', '_'])
                        .next()
                        .is_some_and(|l| l.eq_ignore_ascii_case(language))
            })
            .min_by_key(|v| {
                let voice = VoiceRef::Builtin(v.id.clone());
                (
                    v.requiere_modelo && v.calidad.as_deref() != Some("alta"),
                    v.calidad.as_deref() != Some("alta"),
                    used.contains(&voice),
                    genre.is_some() && v.genero != genre,
                    voice == *main,
                )
            })
            .map_or_else(|| main.clone(), |v| VoiceRef::Builtin(v.id.clone()))
    }

    /// Al terminar el ensamblado: crea solas las versiones que el proyecto pidió, si trabaja solo con la IA local.
    /// Con IA de pago las crea la IA (traducción mejor); aquí solo se deja constancia en el resultado del trabajo.
    pub(crate) async fn start_requested_variants(&self, p: &Project) -> Value {
        let wanted: Vec<String> = p
            .ajustes
            .idiomas_extra
            .iter()
            .map(|l| l.to_ascii_lowercase())
            .filter(|l| LANGUAGES.contains(&l.as_str()))
            .collect();
        if wanted.is_empty() {
            return Value::Null;
        }
        if p.ajustes.ia.mode != ferimenty_domain::AiMode::Hibrido {
            return json!({"pendientes": wanted, "motivo": "las crea tu IA de pago con create_language_variant"});
        }
        for language in &wanted {
            self.set_link(&p.id, language, json!({"estado": "traduciendo"}))
                .await;
            spawn_translation(self.clone(), p.id.clone(), language.clone(), true, false);
        }
        json!({"iniciadas": wanted})
    }

    /// El original de esta versión por idioma.
    pub(crate) async fn origin_of(&self, id: &ProjectId) -> Option<ProjectId> {
        self.read_json(id, ORIGIN).await?["origen"]
            .as_str()
            .map(ProjectId::new)
    }

    pub(crate) async fn variant_links(&self, id: &ProjectId) -> Vec<(String, Value)> {
        match self.read_json(id, LINKS).await {
            Some(Value::Object(links)) => links.into_iter().collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) async fn variants_view(&self, id: &ProjectId) -> Result<Value, FerimentyError> {
        let p = self.inner.load(id).await?;
        let src_lang = p
            .ajustes
            .idioma
            .split(['-', '_'])
            .next()
            .unwrap_or("es")
            .to_ascii_lowercase();
        let mut versions = Vec::new();
        if let Some(Value::Object(links)) = self.read_json(id, LINKS).await {
            for (lang, link) in links {
                let state = link["estado"].as_str().unwrap_or("listo").to_string();
                let mut item = json!({"idioma": lang, "estado": state, "mensaje": link["mensaje"]});
                if let Some(vid) = link["proyecto"].as_str()
                    && let Ok(v) = self.inner.load(&ProjectId::new(vid)).await
                {
                    item["proyecto"] = json!(vid);
                    item["nombre"] = json!(v.nombre);
                    item["fase"] = json!(v.estado);
                } else if state == "listo" {
                    continue; // el proyecto ya no existe
                }
                versions.push(item);
            }
        }
        let origin = self.read_json(id, ORIGIN).await;
        let other: Vec<&str> = LANGUAGES
            .iter()
            .copied()
            .filter(|l| *l != src_lang)
            .collect();
        Ok(
            json!({"idioma": src_lang, "versiones": versions, "origen": origin, "disponibles": other, "idiomas": self.family(id).await?}),
        )
    }
}
