//! Etapa `scenes` (docs/14 §2, docs/02 §6.5): por beat, el LLM escribe la `SceneSpec`; el código la
//! valida y autocorrige sin LLM (`autofix`); si siguen errores, el corrector recibe el hallazgo y
//! reintenta (acotado); agotado el presupuesto cae a `fallback_spec`. Después se compila y captura;
//! los errores que solo ve el capturador vuelven al corrector en rondas acotadas.
//!
//! El LLM y Chromium NUNCA están vivos a la vez: fase LLM (puerta `llm`, `unload` al terminar) ->
//! fase de captura (puerta `chromium`) -> (si hay correcciones) otra ronda.

#[path = "scenes_diffusion.rs"]
pub(crate) mod diffusion;
use super::scene_backdrop::{self as backdrop, Story};
use super::subject_llm;
use crate::core::{Ctx, Inner, Outcome};
use crate::llm::{Generation, system_prompt};
use crate::stages::{issue, validation};
use crate::tags;
use ferimenty_domain::logic::hash::{scene_input_hash, scene_png_is_stale};
use ferimenty_domain::logic::llm_text::extract_json;
use ferimenty_domain::{
    ActionSource, Beat, BeatId, EventKind, FerimentyError, MAX_SCENE_REVISIONS, PipelineState,
    PngArtifact, Project, SceneAuthoring, SceneBrief, SceneDirection, SceneOrigin, SceneRevision,
    SceneSpec, SceneState, SceneStatus, ShotKind, ShotSize, Stage, StyleConfig, ValidationIssue,
    ValidationReport, VisualAction,
};
use ferimenty_playbook::AssetCatalog;
use ferimenty_playbook::brief::{
    BriefInput, check_spec_against_direction, compose, impose_direction_title,
    parse_direction_pruning_props, prune_props_not_in_direction, render_author_input,
    render_director_input, resolve_slot_collisions,
};
use ferimenty_playbook::fidelity::{
    QueryVectors, action_prompt, catalog_gap, check_visual, coverage_hint, finish_action,
    finish_action_with, impose_camera, impose_missing_props, impose_visual_action,
    missing_drawables, query_key,
};
use ferimenty_playbook::icons::Library;
use ferimenty_ports::{CaptureLevel, CaptureRequest, LlmRole, RegenMode};
use ferimenty_scene::{
    COMPILER_VERSION, StyleTokens, autofix, compile_to_html_with_title, fallback_spec, spec_hash,
    validate_spec,
};
use serde_json::{Value, json};

/// Códigos que el capturador emite como aviso (no justifican otra vuelta del corrector).
const CAPTURE_WARNING_CODES: &[&str] = &[
    "font_missing",
    "accent_not_found",
    "template_mismatch",
    "aspect_mismatch",
];

pub(crate) fn style_error(msg: String) -> FerimentyError {
    validation(vec![issue(
        "unknown_style",
        "/ajustes/estilo",
        msg,
        Some("usa un preset y un acento del catálogo"),
    )])
}

pub(crate) fn tokens_for(style: &StyleConfig) -> Result<StyleTokens, FerimentyError> {
    StyleTokens::load(&style.preset, style.acento.as_deref()).map_err(style_error)
}

/// Un título con palabras que no están en la voz ni en la idea (mal concordadas, un nombre
/// alterado) se cambia por el comienzo de la voz, sin dejar la frase a medias.
fn spoken_title(title: &str, narration: &str, idea: &str) -> Option<String> {
    let words = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let mut said = words(narration);
    said.extend(words(idea));
    if words(title)
        .iter()
        .all(|w| said.contains(w) || w.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let clause = narration
        .split(['.', ',', ';', ':', '!', '?', '¡', '¿', '…'])
        .map(str::trim)
        .find(|c| !c.is_empty())?;
    let max = if clause.split_whitespace().count() > 7 || clause.chars().count() > 48 {
        5
    } else {
        7
    };
    let title =
        ferimenty_domain::logic::title::close_title(clause, max, |t| t.chars().count() <= 48);
    Some(title.to_uppercase())
}

pub(super) fn editorial_title(
    opening: bool,
    beat: &Beat,
    spec: &SceneSpec,
    direction: Option<&SceneDirection>,
    manually_authored: bool,
) -> bool {
    opening
        || manually_authored
        || direction.is_some_and(|d| {
            d.data_point.is_some()
                || d.visual_action
                    .as_ref()
                    .is_some_and(|a| a.source == ActionSource::User)
        })
        || matches!(
            beat.tipo,
            ferimenty_domain::BeatType::Stat | ferimenty_domain::BeatType::Quote
        )
        || (spec.hero == "title"
            && spec.cast.is_empty()
            && spec.props.is_empty()
            && spec.figures.is_none()
            && spec.panels.is_empty())
}

struct Work {
    idx: usize,
    after: bool,
    spec: Option<SceneSpec>,
    direction: Option<SceneDirection>,
    attempts: u32,
    /// Hallazgos pendientes de corregir (retroalimentación para el corrector).
    issues: Vec<ValidationIssue>,
    /// Última spec rechazada (la recibe el corrector).
    last_json: Option<Value>,
    origin: SceneOrigin,
    report: ValidationReport,
    fallback: bool,
    need_llm: bool,
    need_capture: bool,
    /// Hallazgos de la escena anterior al regenerarla (entran al brief de la etapa 1).
    prior: Vec<ValidationIssue>,
    /// Hallazgos de una dirección rechazada por la etapa 2 (se reescribe solo si ella es el origen).
    direction_feedback: Vec<ValidationIssue>,
    direction_reruns: u32,
    spec_failures: u32,
    /// Revisiones ya archivadas de la escena (contrato v9); se conservan al reemplazarla.
    history: Vec<SceneRevision>,
    /// La escena vigente antes de esta regeneración puntual, que pasa a `history` al guardar.
    snapshot: Option<SceneRevision>,
    /// La dirección la escribió el usuario: el autor la implementa tal cual y no se reescribe.
    fixed_direction: bool,
    /// Acción visual escrita por el usuario (`source: user`): una regeneración no la reescribe.
    user_action: Option<VisualAction>,
    /// Ya se hizo el único reintento por cobertura (contrato v13).
    coverage_retried: bool,
    /// Ya se hizo el único reintento por un hallazgo bloqueante de la guardia del sujeto.
    guard_retried: bool,
    /// Ya se hizo el único reintento por repetición de un plano anterior (B4).
    repeat_retried: bool,
}

impl Work {
    fn allows_visual_review(&self) -> bool {
        matches!(self.origin, SceneOrigin::Llm | SceneOrigin::Plantilla)
            && !self.fixed_direction
            && self.user_action.is_none()
            && self.direction.as_ref().is_none_or(|d| {
                d.user_note.is_none()
                    && d.visual_action
                        .as_ref()
                        .is_none_or(|a| a.source == ActionSource::Model)
                    && !ferimenty_playbook::fidelity::uses_visual_ellipsis(Some(d))
            })
    }

    /// Los planos que decidió una persona o una IA externa no se reescriben.
    fn follows_story(&self, spec: &SceneSpec) -> bool {
        !self.fixed_direction
            && self.user_action.is_none()
            && self.origin != SceneOrigin::Manual
            && spec.art.is_none()
            && spec.bg.assistance.is_none()
            && self.direction.as_ref().is_none_or(|d| {
                d.user_note.is_none()
                    && d.visual_action
                        .as_ref()
                        .is_none_or(|a| a.source == ActionSource::Model)
            })
    }

    fn new(idx: usize, after: bool) -> Self {
        Self {
            idx,
            after,
            spec: None,
            direction: None,
            attempts: 0,
            issues: Vec::new(),
            last_json: None,
            origin: SceneOrigin::Llm,
            report: ValidationReport::default(),
            fallback: false,
            need_llm: false,
            need_capture: false,
            prior: Vec::new(),
            direction_feedback: Vec::new(),
            direction_reruns: 0,
            spec_failures: 0,
            history: Vec::new(),
            snapshot: None,
            fixed_direction: false,
            user_action: None,
            coverage_retried: false,
            guard_retried: false,
            repeat_retried: false,
        }
    }

    /// Historial que se guarda con la escena: el previo más la versión que esta ejecución reemplaza.
    fn history_for(&self, spec_hash: &str, png: Option<&PngArtifact>) -> Vec<SceneRevision> {
        let mut history = self.history.clone();
        if let Some(snap) = &self.snapshot {
            let same_image = snap.spec_hash == spec_hash
                && snap.png.as_ref().map(|x| &x.sha256) == png.map(|x| &x.sha256);
            if !same_image {
                history.push(snap.clone());
            }
        }
        let extra = history.len().saturating_sub(MAX_SCENE_REVISIONS);
        history.drain(..extra);
        history
    }

    fn shot_kind(&self, beat: &Beat) -> ShotKind {
        match (self.after, beat.active_split().is_some()) {
            (true, _) => ShotKind::After,
            (false, true) => ShotKind::Before,
            (false, false) => ShotKind::Single,
        }
    }

    fn scene_slot<'a>(&self, beat: &'a mut Beat) -> &'a mut Option<SceneState> {
        if self.after {
            &mut beat
                .visual_split
                .as_mut()
                .expect("segundo plano asignado")
                .scene_after
        } else {
            &mut beat.escena
        }
    }

    fn shot_id(&self, beat: &Beat) -> String {
        let id = beat.id.scene_id();
        if self.after {
            format!("{id}-after")
        } else {
            id
        }
    }

    fn shot_beat(&self, original: &Beat) -> Beat {
        shot_beat(original, self.after)
    }
}

/// El beat tal como lo ve el plano: la narración, el concepto y la duración de su mitad si hay corte.
pub(crate) fn shot_beat(original: &Beat, after: bool) -> Beat {
    let mut beat = original.clone();
    if let Some((split, cut)) = original.active_split() {
        let mut words = original.texto_narracion.split_whitespace();
        let selected: Vec<_> = if after {
            beat.concepto.clone_from(&split.after);
            beat.duracion_estimada_seg = original.audio.as_ref().unwrap().duracion_real_seg - cut;
            words.skip(split.after_word).collect()
        } else {
            beat.concepto.clone_from(&split.before);
            beat.duracion_estimada_seg = cut;
            words.by_ref().take(split.after_word).collect()
        };
        beat.texto_narracion = selected.join(" ");
    }
    beat
}

/// Avisos informativos de fidelidad (contrato v10): se guardan en el informe de la escena pero no son
/// «hallazgos que evitar» al regenerar (no entran al brief ni a su hash).
const INFO_CODES: &[&str] = &[
    "diffusion_unavailable",
    "catalog_gap",
    "local_drawing",
    "local_drawing_unavailable",
    "visual_imposed",
    "coverage_partial",
    "action_not_shown",
    "repeats_previous",
    "too_similar",
    "coverage_imposed",
    "coverage_dropped",
    // La guardia del sujeto ya retiró ese icono: no queda nada que reintentar (acordado con B).
    "irrelevant_icon",
    // El lugar que escribió el director no tiene un fondo propio en el catálogo (FI.2.3): queda visible.
    "place_unmapped",
    // La guardia de repetición reencuadró la captura para no copiar un plano anterior (B4).
    "repeat_reframed",
];

/// Hallazgos bloqueantes (S0 del plan de fidelidad): a diferencia de [`INFO_CODES`], un plano con
/// uno de estos códigos no se da por bueno. Los emite el compilador de escenas (agente B) y la
/// política de qué hacer con ellos (reintento, marcador honesto, «requiere atención») es de A.
/// Con `AppConfig::subject_guard` encendida, `llm_loop` reintenta una vez al autor con estos hallazgos y,
/// si no mejoran, conserva el marcador honesto (F2.3). Apagada, nada los consulta.
///
/// - `subject_missing`: el sujeto principal no está en la spec (F2.2).
/// - `subject_sticker`: el sujeto narrado se dibuja por debajo del piso de tamaño (F1.4).
/// - `empty_frame`: tras componer solo queda el título (F1.5).
/// - `repetition_blocked`: el plano repite al anterior en la ventana de variedad (F5.2).
pub const BLOCKING_CODES: &[&str] = &[
    "subject_missing",
    "subject_sticker",
    "empty_frame",
    "repetition_blocked",
];

/// ¿Este código impide dar el plano por bueno?
#[must_use]
pub fn is_blocking(code: &str) -> bool {
    BLOCKING_CODES.contains(&code)
}

/// Los planos ya aprobados que preceden a `w` en el orden del video, hasta `limit` y del más antiguo
/// al más reciente. Incluye los que se conservan al regenerar un plano y nunca la escena vigente del
/// propio plano. Cada uno lleva si su título se dibuja de verdad (`editorial_title`).
fn previous_shots<'a>(p: &'a Project, w: &Work, limit: usize) -> Vec<(&'a SceneState, bool)> {
    let mut shots = Vec::new();
    for (i, beat) in p.beats.iter().enumerate().take(w.idx + 1) {
        let before_this = i < w.idx;
        let mut push = |scene: Option<&'a SceneState>, after: bool| {
            if let Some(scene) = scene {
                let title = editorial_title(
                    i == 0 && !after,
                    beat,
                    &scene.spec,
                    scene.direction.as_ref(),
                    scene.origen == SceneOrigin::Manual,
                );
                shots.push((scene, title));
            }
        };
        if before_this || w.after {
            push(beat.escena.as_ref(), false);
        }
        if before_this {
            push(
                beat.active_split()
                    .and_then(|(split, _)| split.scene_after.as_ref()),
                true,
            );
        }
    }
    let skip = shots.len().saturating_sub(limit);
    shots.split_off(skip)
}

/// ¿Una escena automática? Las ediciones del usuario no pasan por la guardia de repetición.
fn repeat_guard_applies(ctx: &Ctx, w: &Work) -> bool {
    ctx.inner.cfg.repeat_guard
        && w.origin != SceneOrigin::Manual
        && !w.fixed_direction
        && w.user_action.is_none()
}

/// Qué captura se conserva tras una recaptura reencuadrada: la alternativa solo gana si se pudo leer
/// (`Some`), no trae errores de captura y repite estrictamente menos planos anteriores que la
/// original; si no, se queda la original. Una alternativa ilegible nunca vale «cero duplicados».
fn keep_alternative(
    original_repeats: Option<u32>,
    alternative_repeats: Option<u32>,
    alternative_clean: bool,
) -> bool {
    match (original_repeats, alternative_repeats) {
        (Some(original), Some(alternative)) => alternative_clean && alternative < original,
        _ => false,
    }
}

/// El aviso informativo de un lugar libre que el catálogo no puede dibujar (FI.2.3).
fn place_unmapped(direction: Option<&SceneDirection>) -> Option<ValidationIssue> {
    let action = direction?.visual_action.as_ref()?;
    let place = action
        .place
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())?;
    if action
        .resolved
        .iter()
        .any(|r| r.kind.as_deref() == Some("bg"))
    {
        return None;
    }
    Some(issue(
        "place_unmapped",
        "/visual_action/place",
        format!(
            "El lugar «{place}» no tiene un fondo propio en el catálogo; la escena usa el fondo de la fase."
        ),
        Some("el fondo dibujado por lugar llega con la cascada de resolución"),
    ))
}

/// Los hallazgos bloqueantes de una lista de avisos, con la razón exacta que recibe el autor.
fn blocking_findings(warnings: &[ValidationIssue]) -> Vec<ValidationIssue> {
    warnings
        .iter()
        .filter(|w| is_blocking(&w.code))
        .cloned()
        .collect()
}

/// Hallazgos de la última captura o validación de una escena (errores y avisos no triviales).
pub(crate) fn prior_findings(scene: Option<&SceneState>) -> Vec<ValidationIssue> {
    let Some(report) = scene.and_then(|s| s.informe.as_ref()) else {
        return Vec::new();
    };
    report
        .errors
        .iter()
        .chain(report.warnings.iter().filter(|i| {
            !CAPTURE_WARNING_CODES.contains(&i.code.as_str())
                && !INFO_CODES.contains(&i.code.as_str())
        }))
        .take(4)
        .cloned()
        .collect()
}

struct Steps {
    step: u32,
    total: u32,
}

impl Steps {
    async fn next(&mut self, ctx: &Ctx, msg: String, beat: &BeatId) {
        self.step += 1;
        self.total = self.total.max(self.step);
        ctx.progress(Stage::Scenes, self.step, self.total, msg, Some(beat))
            .await;
    }
}

// ---------------------------------------------------------------- prompts

fn catalog_block(tokens: &StyleTokens, style: &StyleConfig) -> String {
    let cat = AssetCatalog::embedded();
    let vertical = style.aspecto != ferimenty_domain::Aspect::Horizontal;
    let mut s = format!(
        "ESTILO: {} (acento: {})\nCATALOGO\n",
        style.preset,
        style.acento.as_deref().unwrap_or("del fondo")
    );
    s.push_str("plantillas (id: slots de cast y props; límites obligatorios):\n");
    for (id, t) in &cat.templates {
        let lay = if vertical { &t.v } else { &t.h };
        let cast: Vec<&str> = lay.cast.keys().map(String::as_str).collect();
        let props: Vec<&str> = lay.props.keys().map(String::as_str).collect();
        s.push_str(&format!(
            "- {id}: cast[{}] props[{}] ({}–{} personajes; hasta {} props)\n",
            cast.join(","),
            props.join(","),
            t.cast_min,
            t.cast_max,
            t.props_max
        ));
    }
    let list = |v: Vec<&str>| v.join(", ");
    s.push_str(&format!(
        "personajes: {}\n",
        list(cat.cast.keys().map(String::as_str).collect())
    ));
    s.push_str(&format!(
        "poses: {}\n",
        list(cat.poses.iter().map(String::as_str).collect())
    ));
    s.push_str(&format!(
        "expresiones: {}\n",
        list(cat.expressions.iter().map(String::as_str).collect())
    ));
    s.push_str(&format!(
        "atuendos: {}\nfondos ambientales: {}\n",
        list(cat.outfits.keys().map(String::as_str).collect()),
        list(cat.backdrops.keys().map(String::as_str).collect())
    ));
    s.push_str(&format!(
        "props: {}\n",
        list(cat.props.keys().map(String::as_str).collect())
    ));
    s.push_str(&format!(
        "marcas: {}\n",
        list(cat.marks.keys().map(String::as_str).collect())
    ));
    s.push_str(&format!(
        "fondos: {}\n",
        list(tokens.bgs.keys().map(String::as_str).collect())
    ));
    let ph: Vec<String> = tokens
        .phase_bg
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    s.push_str(&format!("fondo de respaldo por fase: {}\n", ph.join(", ")));
    s
}

fn beat_block(b: &Beat, style: &StyleConfig) -> String {
    let (width, height) = style.size();
    format!(
        "beat_id: {}\ntipo: {}\nfase: {}\nemocion: {}\nconcepto: {}\ntexto_narracion: {}\nest_duracion: {:.1}\naspecto: {}\nresolucion: {width}×{height} px\npersonajes_presentes: {}\n",
        b.id,
        enum_str(json!(b.tipo)),
        enum_str(json!(b.fase)),
        enum_str(json!(b.emocion)),
        json!(b.concepto),
        json!(b.texto_narracion),
        b.duracion_estimada_seg.clamp(1.5, 8.0),
        style.aspecto.ratio(),
        b.personajes_presentes.join(", ")
    )
}

fn enum_str(v: Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_default()
}

fn author_context(brief: &SceneBrief) -> String {
    format!(
        "plano: {}\npaleta: {}\n{}",
        enum_str(json!(brief.beat.shot)),
        brief.style.palette.join(", "),
        ferimenty_playbook::brief::render_local_identities(brief)
    )
}

/// Una referencia previa solo entra si su sujeto vuelve a aparecer en la voz del plano.
fn prop_reference(project: &Project, beat: &Beat) -> String {
    let normalized = |text: &str| {
        ferimenty_playbook::brief::fold(&text.to_lowercase())
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let narration = format!(" {} ", normalized(&beat.texto_narracion));
    let Some(index) = project.beats.iter().position(|b| b.id == beat.id) else {
        return String::new();
    };
    let reference = project.beats[..index].iter().rev().find_map(|b| {
        let scene = b.escena.as_ref()?;
        let action = scene.direction.as_ref()?.visual_action.as_ref()?;
        let subject = normalized(&action.subject);
        let slot = scene
            .spec
            .hero
            .strip_prefix("props.")?
            .parse::<usize>()
            .ok()?;
        let prop = scene.spec.props.get(slot)?;
        (subject.chars().count() >= 3
            && narration.contains(&format!(" {subject} "))
            && (AssetCatalog::embedded().props.contains_key(&prop.id)
                || Library::embedded().contains(&prop.id)))
        .then(|| json!({"sujeto": action.subject, "simbolo": prop.id}))
    });
    reference.map_or_else(String::new, |reference| {
        format!("\nREFERENCIA VISUAL ANTERIOR: {reference}\nSi es la misma entidad, reutiliza su símbolo. La voz decide qué cambia en este plano.\n")
    })
}

fn parse_author_reply(
    raw: Value,
    allow_legacy: bool,
) -> Result<(Value, Option<SceneDirection>), String> {
    let Some(object) = raw.as_object() else {
        return Err("la salida no es un objeto JSON".into());
    };
    if allow_legacy && !object.contains_key("spec") {
        return Ok((raw, None));
    }
    if object.len() != 2 || !raw["spec"].is_object() {
        return Err("devuelve únicamente direction y spec en el objeto JSON".into());
    }
    let mut direction = raw["direction"].clone();
    ferimenty_playbook::fidelity::fill_derived_fields(&mut direction);
    let direction: SceneDirection = serde_json::from_value(direction)
        .map_err(|_| "direction requiere action, focal_point y composition")?;
    if [
        &direction.action,
        &direction.focal_point,
        &direction.composition,
    ]
    .into_iter()
    .any(|text| text.chars().count() > 160 || !text.chars().any(char::is_alphanumeric))
    {
        return Err("cada campo de direction debe ser una frase breve y concreta".into());
    }
    Ok((raw["spec"].clone(), Some(direction)))
}

fn author_user(
    p: &Project,
    b: &Beat,
    brief: &SceneBrief,
    tokens: &StyleTokens,
    feedback: &[ValidationIssue],
) -> String {
    let style = &p.ajustes.estilo;
    let mut s = format!(
        "{}\n{}{}{}",
        beat_block(b, style),
        author_context(brief),
        catalog_block(tokens, style),
        prop_reference(p, b)
    );
    if !feedback.is_empty() {
        s.push_str(&format!(
            "\nTU RESPUESTA ANTERIOR FUE INVÁLIDA. Hallazgos: {}\nResponde de nuevo con direction y spec en el objeto JSON.\n",
            issues_json(feedback)
        ));
    }
    s
}

fn fixer_user(
    p: &Project,
    b: &Beat,
    brief: &SceneBrief,
    candidate: &Value,
    work: &Work,
    tokens: &StyleTokens,
) -> String {
    let style = &p.ajustes.estilo;
    format!(
        "{}\n{}\nCANDIDATO ACTUAL:\n{}\n\nHALLAZGOS:\n{}\n\n{}",
        beat_block(b, style),
        author_context(brief),
        json!({"direction": work.direction, "spec": candidate}),
        issues_json(&work.issues),
        catalog_block(tokens, style)
    )
}

fn issues_json(issues: &[ValidationIssue]) -> String {
    let v: Vec<Value> = issues
        .iter()
        .map(|i| json!({"code": i.code, "path": i.path, "message": i.message, "hint": i.hint, "fix": i.fix}))
        .collect();
    json!(v).to_string()
}

// ---------------------------------------------------------------- validación sin LLM

/// Una corrección automática que quitó un elemento desconocido se avisa como hueco del catálogo:
/// el usuario se entera de lo que no se pudo dibujar (antes se perdía en silencio).
fn catalog_gap_from_autofix(entry: &str) -> Option<ValidationIssue> {
    if !entry.contains("desconocid") {
        return None;
    }
    let what = entry
        .split('`')
        .nth(1)
        .filter(|w| !w.is_empty())
        .unwrap_or("un elemento");
    Some(catalog_gap(what))
}

/// Valida; si hay errores aplica `autofix` (sin LLM) y revalida. `Err` = (hallazgos, spec rechazada).
pub(crate) fn check_spec(
    v: &Value,
    style: &StyleConfig,
) -> Result<(SceneSpec, ValidationReport), (Vec<ValidationIssue>, Value)> {
    let report = validate_spec(v, style);
    let parsed = serde_json::from_value::<SceneSpec>(v.clone());
    match (report.ok, parsed) {
        (true, Ok(spec)) => Ok((spec, report)),
        (true, Err(e)) => Err((
            vec![issue(
                "schema",
                "",
                e.to_string(),
                Some("respeta el esquema"),
            )],
            v.clone(),
        )),
        (false, Ok(spec)) => {
            let (fixed, log) = autofix(spec, &report);
            let fv = json!(fixed);
            let mut r2 = validate_spec(&fv, style);
            if r2.ok {
                r2.warnings
                    .extend(log.iter().filter_map(|l| catalog_gap_from_autofix(l)));
                r2.auto_fixes = log;
                Ok((fixed, r2))
            } else {
                Err((r2.errors, fv))
            }
        }
        (false, Err(_)) => Err((report.errors, v.clone())),
    }
}

/// Campos de identidad que no necesitan al LLM: se imponen antes de validar.
pub(crate) fn normalize_identity(v: &mut Value, b: &Beat, style: &StyleConfig) {
    if let Some(o) = v.as_object_mut() {
        if let Some(bg) = o.get_mut("bg").and_then(Value::as_object_mut) {
            bg.remove("assistance");
            bg.remove("local_png");
        }
        o.insert("beat_id".into(), json!(b.id));
        o.insert("scene_id".into(), json!(b.id.scene_id()));
        o.insert("aspect".into(), json!(style.aspecto));
        o.insert("style_ref".into(), json!(style.preset));
    }
}

fn do_fallback(inner: &Inner, w: &mut Work, b: &Beat, style: &StyleConfig) {
    let _ = inner;
    let mut spec = fallback_spec(b, style);
    spec.scene_id = w.shot_id(b);
    w.report = validate_spec(&json!(spec), style);
    // Aun la plantilla segura usa el motor de composición (plano, cuerpo entero, suelo).
    if let Ok(tokens) = StyleTokens::load(&style.preset, style.acento.as_deref()) {
        let (cw, ch) = style.size();
        let mut composed = spec.clone();
        ferimenty_scene::composition::compose(
            &mut composed,
            &tokens,
            &ferimenty_scene::composition::ComposeContext {
                shot_hint: None,
                previous: None,
                emotion: Some(b.emocion),
                narration: &b.texto_narracion,
                form: None,
                data_point: None,
            },
            cw as f32,
            ch as f32,
        );
        let r = validate_spec(&json!(composed), style);
        if r.ok {
            spec = composed;
            w.report = r;
        }
    }
    w.spec = Some(spec);
    w.direction = None;
    w.origin = SceneOrigin::Plantilla;
    w.need_llm = false;
    w.need_capture = true;
}

/// Respaldo que ilustra el sujeto principal de la narración (contrato v12): el personaje que actúa,
/// su atuendo, su pose y los objetos que la narración nombra, compuestos con el mismo motor de
/// planos. Si no valida, se queda la plantilla genérica.
fn illustrate_fallback(
    p: &Project,
    tokens: &StyleTokens,
    w: &mut Work,
    beat: &Beat,
    direction: Option<SceneDirection>,
) {
    use ferimenty_domain::{CastMember, PropRef, Template};
    use ferimenty_playbook::fidelity::{expectations, informative_nouns, resolve_element};
    let Some(mut spec) = w.spec.clone() else {
        return;
    };
    let style = &p.ajustes.estilo;
    let brief = brief_for(p, beat, w.shot_kind(&p.beats[w.idx]), tokens, &[]);
    let cat = AssetCatalog::embedded();
    let ex = expectations(&brief, direction.as_ref());
    let mut ids: Vec<String> = Vec::new();
    let (mut outfit, mut pose): (Option<String>, Option<String>) = (None, None);
    let mut props: Vec<String> = Vec::new();
    let mut bg: Option<String> = None;
    let mut seen_cast: Vec<String> = Vec::new();
    let known_prop = |id: &str| cat.props.contains_key(id) || Library::embedded().contains(id);
    for e in &ex {
        let pick = e
            .any
            .iter()
            .find(|a| !a.starts_with("cast:"))
            .or_else(|| e.any.first());
        for a in e.any.iter().filter(|a| a.starts_with("cast:")) {
            seen_cast.push(a[5..].to_string());
        }
        let Some((kind, id)) = pick.and_then(|a| a.split_once(':')) else {
            continue;
        };
        match kind {
            "outfit" if outfit.is_none() => outfit = Some(id.to_string()),
            "pose" if pose.is_none() => pose = Some(id.to_string()),
            "prop" if props.len() < 2 && known_prop(id) && !props.iter().any(|x| x == id) => {
                props.push(id.to_string())
            }
            "bg" if bg.is_none() => bg = Some(id.to_string()),
            _ => {}
        }
    }
    if let Some(va) = direction.as_ref().and_then(|d| d.visual_action.as_ref()) {
        let r = resolve_element(&va.subject, &brief);
        if let (Some("cast"), Some(id)) = (r.kind.as_deref(), r.id) {
            ids.push(id);
        }
    }
    let isolated = direction.as_ref().is_some_and(|d| {
        d.cast.is_empty() && ferimenty_playbook::fidelity::uses_visual_ellipsis(Some(d))
    });
    if !isolated {
        if brief.cast.is_empty() {
            ids.extend(beat.personajes_presentes.iter().cloned());
            ids.extend(seen_cast);
        } else {
            ids.extend(brief.cast.iter().map(|figure| figure.symbol_id.clone()));
        }
    }
    ids.retain(|i| cat.cast.contains_key(i));
    let mut uniq: Vec<String> = Vec::new();
    for i in ids {
        if !uniq.contains(&i) {
            uniq.push(i);
        }
    }
    uniq.truncate(3);
    if uniq.is_empty() && props.is_empty() {
        props.extend(
            informative_nouns(&brief)
                .into_iter()
                .map(|(_, id)| id)
                .take(2),
        );
    }
    if uniq.is_empty() && props.is_empty() {
        if !tokens.scene_bg.is_empty()
            && direction
                .as_ref()
                .and_then(|d| d.visual_action.as_ref())
                .is_none_or(|a| a.source == ActionSource::Model)
        {
            spec.bg.scene = bg.filter(|id| cat.backdrops.contains_key(id));
            let previous = previous_spec(p, w);
            apply_narrative_palette(&mut spec, tokens, &brief, previous.as_ref());
            let report = validate_spec(&json!(spec), style);
            if report.ok {
                w.spec = Some(spec);
                w.report = report;
            }
        }
        w.direction = direction;
        return;
    }
    let (template, slots): (Template, &[&str]) = match uniq.len() {
        0 => (Template::PropFocus, &[]),
        1 => (Template::SoloReaction, &["center"]),
        2 => (Template::DuoDialogue, &["left", "right"]),
        _ => (Template::TrioGroup, &["center", "left", "right"]),
    };
    spec.template = template;
    spec.cast = uniq
        .iter()
        .zip(slots)
        .enumerate()
        .map(|(i, (id, slot))| CastMember {
            id: id.clone(),
            pose: pose.clone().unwrap_or_else(|| "front".into()),
            expression: "neutral".into(),
            slot: (*slot).into(),
            scale: if i == 0 { 1.0 } else { 0.8 },
            outfit: outfit.clone(),
            body: None,
            look: None,
        })
        .collect();
    let prop_slots = if uniq.is_empty() {
        ["center", "above-left"]
    } else {
        ["above-right", "above-left"]
    };
    spec.props = props
        .iter()
        .zip(prop_slots)
        .map(|(id, slot)| PropRef {
            id: id.clone(),
            slot: slot.into(),
            tint: None,
            count: None,
            size: None,
            faces: None,
        })
        .collect();
    spec.hero = if uniq.is_empty() { "props.0" } else { "cast.0" }.into();
    spec.marks.clear();
    spec.bg.scene = bg.filter(|b| cat.backdrops.contains_key(b));
    let report = validate_spec(&json!(spec), style);
    let previous = previous_spec(p, w);
    let basic = SceneDirection::basic("", "", "");
    let (spec, report, notes) = compose_final(
        spec,
        report,
        style,
        tokens,
        (&brief, direction.as_ref().unwrap_or(&basic)),
        (previous.as_ref(), &story_for(p, w, &brief)),
    );
    w.direction = direction;
    if report.ok {
        accept_spec(w, spec, report, notes);
        w.origin = SceneOrigin::Plantilla;
        w.need_capture = true;
    }
}

/// Autoría de una escena según el modo del proyecto. Deja la spec aceptada en `w` (o el respaldo).
async fn author(
    ctx: &Ctx,
    p: &Project,
    tokens: &StyleTokens,
    w: &mut Work,
) -> Result<(), FerimentyError> {
    if (p.ajustes.scene_authoring == SceneAuthoring::TwoStage || w.fixed_direction)
        && author_two_stage(ctx, p, tokens, w).await? == TwoStage::Done
    {
        return Ok(());
    }
    author_single(ctx, p, tokens, w).await
}

fn single_scene_schema() -> Value {
    let mut scene: Value = serde_json::from_str(
        ferimenty_playbook::asset_str("schemas/scene.schema.json")
            .expect("schema de escena embebido"),
    )
    .expect("schema de escena válido");
    // El modelo solo selecciona el escenario. Los píxeles los proporciona el motor local.
    if let Some(bg) = scene
        .pointer_mut("/properties/bg/properties")
        .and_then(Value::as_object_mut)
    {
        bg.remove("assistance");
        bg.remove("local_png");
    }
    if let Some(properties) = scene
        .pointer_mut("/properties")
        .and_then(Value::as_object_mut)
    {
        properties.remove("hide_labels");
    }
    // Cantidad, tamaño y orientación los lee Rust de la frase.
    if let Some(prop) = scene
        .pointer_mut("/$defs/prop/properties")
        .and_then(Value::as_object_mut)
    {
        for key in ["count", "size", "faces"] {
            prop.remove(key);
        }
    }
    let definitions = scene.as_object_mut().and_then(|s| s.remove("$defs"));
    let mut schema = json!({
        "type":"object", "additionalProperties":false, "required":["direction","spec"],
        "properties":{
            "direction":{
                "type":"object", "additionalProperties":true, "required":["visual_action","title","cast"],
                "properties":{
                    "visual_action":{
                        "type":"object", "additionalProperties":true, "required":["subject","verb","must_show"],
                        "properties":{
                            "subject":{"type":"string"}, "verb":{"type":"string"},
                            "must_show":{"type":"array","minItems":1,"maxItems":4,"items":{"type":"string"}},
                            "subject_kind":{"type":["string","null"],"enum":["persona","animal","cosa","lugar",null]},
                            "acciones":{"type":"array","maxItems":ferimenty_domain::MAX_ACCIONES,"items":{
                                "type":"object","additionalProperties":false,"required":["tipo","cita"],
                                "properties":{
                                    "tipo":{"enum":["trasladar","entregar","cruzar","meter","sacar","juntar","separar","cambiar","aparecer","crecer"]},
                                    "quien":{"type":["integer","null"]},"que":{"type":["integer","null"]},
                                    "desde":{"type":["integer","null"]},"hacia":{"type":["integer","null"]},
                                    "con":{"type":["integer","null"]},"cita":{"type":"string"}
                                }}},
                            "hora":{"type":["string","null"],"enum":["amanecer","dia","atardecer","noche",null]},
                            "clima":{"type":["string","null"],"enum":["despejado","nublado","lluvia","nieve","niebla","viento",null]},
                            "sin":{"type":"array","items":{"type":"string"}},
                            "en":{"type":"array","items":{"type":"string"}},
                            "movement":{"type":["string","null"],"enum":["caer","avanzar","chocar","rebotar","alejarse","encoger","crecer","girar","balancear","derretir","sonar","desinflarse","recoger","brillar","empujar","encontrar",null]}
                        }
                    },
                    "title":{"type":"string"},"cast":{"type":"array","maxItems":3,"items":{"type":"object","additionalProperties":true}}
                }
            },
            "spec":scene
        }
    });
    if let Some(definitions) = definitions {
        schema["$defs"] = definitions;
    }
    schema
}

/// Bucle de autocorrección de una escena en una sola llamada por intento (dirección + spec).
async fn author_single(
    ctx: &Ctx,
    p: &Project,
    tokens: &StyleTokens,
    w: &mut Work,
) -> Result<(), FerimentyError> {
    let inner = &ctx.inner;
    let beat = w.shot_beat(&p.beats[w.idx]);
    let style = &p.ajustes.estilo;
    let sys_a = local_visual_prompt("autor_escena");
    let sys_f = system_prompt("corrector");
    let allow_legacy = inner.d.llm.describe().adapter == "fake";
    let brief = brief_for(p, &beat, w.shot_kind(&p.beats[w.idx]), tokens, &[]);
    let schema = (!allow_legacy).then(single_scene_schema);
    loop {
        if w.attempts >= inner.cfg.scene_max_attempts {
            let reason = w
                .issues
                .iter()
                .map(|i| format!("[{}] {}", i.code, i.path))
                .collect::<Vec<_>>()
                .join("; ");
            let dir = w.direction.clone();
            do_fallback(inner, w, &beat, style);
            illustrate_fallback(p, tokens, w, &beat, dir);
            w.fallback = true;
            ctx.emit(EventKind::SceneFallback {
                beat_id: beat.id.clone(),
                reason: if reason.is_empty() {
                    "intentos agotados".into()
                } else {
                    reason
                },
            })
            .await;
            return Ok(());
        }
        let (role, sys, user) = match &w.last_json {
            Some(js) => (
                LlmRole::SceneFixer,
                &sys_f,
                fixer_user(p, &beat, &brief, js, w, tokens),
            ),
            None => (
                LlmRole::SceneAuthor,
                &sys_a,
                author_user(p, &beat, &brief, tokens, &w.issues),
            ),
        };
        let resp = inner
            .chat_with_schema(
                &ctx.cancel,
                Generation::fast(role, 2048, 0.3),
                sys,
                user,
                schema.clone(),
            )
            .await?;
        w.attempts += 1;
        let parsed = if resp.truncated {
            Err("la respuesta se cortó por el tope de tokens".to_string())
        } else {
            extract_json(&resp.content, "autor de escena")
                .map_err(|e| e.to_string())
                .and_then(|v| parse_author_reply(v, allow_legacy))
        };
        let (mut v, mut direction) = match parsed {
            Ok(v) => v,
            Err(msg) => {
                if w.attempts == 1
                    && !allow_legacy
                    && p.ajustes.scene_authoring == SceneAuthoring::Single
                    && !w.fixed_direction
                    && author_two_stage(ctx, p, tokens, w).await? == TwoStage::Done
                {
                    return Ok(());
                }
                w.issues = vec![issue(
                    "schema",
                    "",
                    msg,
                    Some("responde solo con el objeto JSON direction + spec"),
                )];
                continue;
            }
        };
        if !allow_legacy {
            let Some(proposed) = direction.as_mut().filter(|d| d.visual_action.is_some()) else {
                w.issues = vec![issue(
                    "visual_action_missing",
                    "/direction/visual_action",
                    "falta el plan visual de este plano",
                    Some(
                        "elige un sujeto y describe en must_show lo imprescindible que debe verse",
                    ),
                )];
                w.last_json = None;
                continue;
            };
            let raw = json!(proposed);
            match parse_direction_pruning_props(&raw, &brief) {
                Ok((accepted, _)) => *proposed = accepted,
                Err(issues) => {
                    w.direction = direction;
                    w.issues = issues;
                    w.last_json = Some(v);
                    continue;
                }
            }
            complete_local_direction(proposed, &brief, &story_for(p, w, &brief));
            frame_informative_subject(p, proposed, &brief);
            refine_resolution(ctx, &brief, proposed).await;
        }
        w.direction = direction.or(w.direction.take());
        normalize_identity(&mut v, &beat, style);
        v["scene_id"] = json!(w.shot_id(&beat));
        let directed = w.direction.as_ref().filter(|d| d.visual_action.is_some());
        let mut notes =
            directed.map_or_else(Vec::new, |d| prepare_directed_spec(&mut v, &brief, d));
        match check_spec(&v, style) {
            Ok((spec, report)) => {
                let template = AssetCatalog::embedded().template(spec.template);
                if !allow_legacy && spec.cast.len() < template.cast_min {
                    w.issues = vec![issue(
                        "missing_cast",
                        "/cast",
                        format!(
                            "{} requiere al menos {} personajes",
                            template.id, template.cast_min
                        ),
                        Some(
                            "elige el reparto pertinente o una plantilla que admita una escena sin personajes",
                        ),
                    )];
                    w.last_json = Some(json!(spec));
                    continue;
                }
                let (spec, report) = if let Some(d) = directed {
                    notes.extend(check_spec_against_direction(&brief, d, &spec));
                    let (spec, report) =
                        impose_coverage(spec, report, &brief, d, style, &mut notes);
                    let previous = previous_spec(p, w);
                    let (spec, report, composition) = compose_final(
                        spec,
                        report,
                        style,
                        tokens,
                        (&brief, d),
                        (previous.as_ref(), &story_for(p, w, &brief)),
                    );
                    notes.extend(composition);
                    (spec, report)
                } else {
                    (spec, report)
                };
                accept_spec(w, spec, report, notes);
                return Ok(());
            }
            Err((issues, cur)) => {
                w.issues = issues;
                w.last_json = Some(cur);
            }
        }
    }
}

// ---------------------------------------------------------------- dos etapas (contrato v7)

#[derive(PartialEq, Eq, Debug)]
enum TwoStage {
    Done,
    /// La etapa 1 no logró una dirección válida: la escena sigue por el modo `single`.
    Degraded,
}

/// Una dirección es del origen del fallo si todos los hallazgos de la spec tocan el título, que la
/// dirección decide y Rust impone.
fn direction_is_origin(issues: &[ValidationIssue]) -> bool {
    !issues.is_empty() && issues.iter().all(|i| i.path.starts_with("/title"))
}

fn brief_for(
    p: &Project,
    beat: &Beat,
    shot: ShotKind,
    tokens: &StyleTokens,
    findings: &[ValidationIssue],
) -> SceneBrief {
    let mut grounded;
    let beat = if informative(p) {
        grounded = beat.clone();
        grounded.personajes_presentes.retain(|name| {
            p.personajes.iter().any(|c| {
                c.nombre.eq_ignore_ascii_case(name) && !c.nombre.eq_ignore_ascii_case(&c.symbol_id)
            })
        });
        &grounded
    } else {
        beat
    };
    let mut brief = compose(&BriefInput {
        project: p,
        beat,
        shot,
        tokens,
        findings,
    });
    keep_beings(p, &mut brief.cast);
    brief
}

/// Las señales de persona y de movimiento solo tienen léxico en español.
fn spanish(p: &Project) -> bool {
    let story: Vec<&str> = p.beats.iter().map(|b| b.texto_narracion.as_str()).collect();
    ferimenty_domain::logic::lang::effective(&p.ajustes.idioma, &story.join(" ")).starts_with("es")
}

/// Saca del reparto las cosas descritas como personaje y, sin nadie en la historia, el relleno.
fn keep_beings(p: &Project, cast: &mut Vec<ferimenty_domain::BriefCast>) {
    use ferimenty_playbook::protagonist::{has_person, is_thing_character};
    let story: Vec<&str> = p.beats.iter().map(|b| b.texto_narracion.as_str()).collect();
    let story = story.join(" ");
    let people = has_person(&story);
    // Una criatura con dibujo propio no es del reparto: se dibuja ella.
    cast.retain(|c| ferimenty_playbook::objects::creature(&c.name).is_none());
    if !spanish(p) {
        return;
    }
    cast.retain(|c| {
        !is_thing_character(&story, &c.name, &c.anchor) && (people || c.name != c.symbol_id)
    });
}

/// Un video breve enseña junto, en todas sus tomas, lo que participa.
fn brief_video(p: &Project) -> bool {
    p.duracion_objetivo_seg < ferimenty_domain::logic::timeline::BRIEF_BELOW_SEG
}

/// Las personas nombradas en toda la historia y si alguien queda al menos aludido.
fn people_in_story(p: &Project, current: Option<&SceneDirection>) -> (Vec<String>, bool) {
    use ferimenty_playbook::protagonist::{
        Lead, alludes, animal_leads, has_person, lead, people_named,
    };
    let texts: Vec<&str> = std::iter::once(p.prompt_inicial.as_str())
        .chain(p.beats.iter().map(|b| b.texto_narracion.as_str()))
        .collect();
    let memory = p
        .guion
        .approved_version()
        .and_then(|v| v.story_memory.as_ref());
    // Los de relleno se llaman como su símbolo y las cosas descritas como personaje no cuentan.
    let story = texts.join(" ");
    // Los nombres propios que el director dice que son personas cuentan como reparto conocido.
    let directed: Vec<&str> = p
        .beats
        .iter()
        .filter_map(|b| b.escena.as_ref()?.direction.as_ref())
        .chain(current)
        .filter_map(|d| d.visual_action.as_ref())
        .flat_map(|a| {
            std::iter::once(a.subject.as_str())
                .chain(a.must_show.iter().map(String::as_str))
                .zip(&a.en)
        })
        .filter(|(name, en)| {
            ferimenty_playbook::protagonist::english_person(en)
                && texts
                    .iter()
                    .any(|t| ferimenty_playbook::protagonist::written_as_name(t, name))
        })
        .map(|(name, _)| name)
        .collect();
    let known: Vec<&str> = p
        .personajes
        .iter()
        .filter(|c| c.nombre != c.symbol_id)
        .map(|c| (c.nombre.as_str(), c.descripcion.as_str()))
        .chain(directed.into_iter().map(|name| (name, "")))
        .chain(memory.into_iter().flat_map(|m| {
            m.cast
                .iter()
                .filter(|c| c.name != c.symbol_id)
                .map(|c| (c.name.as_str(), c.anchor.as_str()))
        }))
        .filter(|(name, description)| {
            !ferimenty_playbook::protagonist::is_thing_character(&story, name, description)
        })
        .map(|(name, _)| name)
        .collect();
    let subjects: Vec<&str> = p
        .beats
        .iter()
        .filter_map(|b| b.escena.as_ref()?.direction.as_ref())
        .chain(current)
        .filter_map(|d| d.visual_action.as_ref())
        .filter(|a| a.subject_kind == Some(ferimenty_domain::SubjectKind::Persona))
        .map(|a| a.subject.as_str())
        .collect();
    let named = people_named(&texts, &known, &subjects);
    // Un sujeto callado solo es alguien si la idea tampoco hablaba de una cosa.
    let animals = animal_leads(&texts);
    // Si el director solo ve cosas, una mayúscula al empezar no es alguien.
    let kinds: Vec<_> = p
        .beats
        .iter()
        .filter_map(|b| b.escena.as_ref()?.direction.as_ref())
        .chain(current)
        .filter_map(|d| d.visual_action.as_ref()?.subject_kind)
        .collect();
    let things = !kinds.is_empty() && !kinds.contains(&ferimenty_domain::SubjectKind::Persona);
    let silent = !animals
        && !things
        && matches!(lead(&p.prompt_inicial), Lead::Silent | Lead::Person)
        && texts.get(1).is_some_and(|t| has_person(t));
    let anyone = !named.is_empty() || silent || texts.iter().any(|t| alludes(t, !animals));
    (named, anyone)
}

fn about_a_thing(direction: Option<&SceneDirection>, narration: &str) -> bool {
    use ferimenty_domain::SubjectKind;
    use ferimenty_playbook::protagonist::{Lead, lead, someone_in};
    let kind = direction
        .and_then(|d| d.visual_action.as_ref())
        .and_then(|a| a.subject_kind);
    matches!(kind, Some(SubjectKind::Cosa | SubjectKind::Lugar))
        && lead(narration) == Lead::Thing
        && !someone_in(narration)
}

fn story_cues(p: &Project, earlier: &[&str], verb: &str) -> ferimenty_playbook::protagonist::Cues {
    let memory = p
        .guion
        .approved_version()
        .and_then(|v| v.story_memory.as_ref());
    // Los de relleno se llaman como su símbolo y no nombran a nadie.
    let cast = p
        .personajes
        .iter()
        .filter(|c| c.nombre != c.symbol_id)
        .map(|c| (c.nombre.as_str(), c.descripcion.as_str()))
        .chain(memory.into_iter().flat_map(|m| {
            m.cast
                .iter()
                .filter(|c| c.name != c.symbol_id)
                .map(|c| (c.name.as_str(), c.anchor.as_str()))
        }));
    let story: Vec<&str> = std::iter::once(p.prompt_inicial.as_str())
        .chain(p.beats.iter().map(|b| b.texto_narracion.as_str()))
        .collect();
    ferimenty_playbook::protagonist::Cues::new(cast, earlier, &story, verb)
}

/// Entre tomas el protagonista no cambia si la voz no nombra a otro: una toma que calla su sujeto
/// conserva la cosa anterior tal como se dibujó, o la misma persona.
fn carry_over<'a>(
    spec: &mut SceneSpec,
    previous: &[&SceneSpec],
    earlier: impl Iterator<Item = &'a str>,
    narration: &str,
    direction: Option<&mut SceneDirection>,
    cues: &ferimenty_playbook::protagonist::Cues,
    patient: Option<&ferimenty_playbook::protagonist::Patient>,
) {
    use ferimenty_playbook::protagonist::{Lead, inherited_with, lead_with, names_someone};
    let human = |m: &ferimenty_domain::CastMember| m.look.is_none_or(|l| l.species.is_none());
    if let Some(patient) = patient {
        if patient.person {
            // De dos personas en la toma anterior, quien sufre es la que se nombró después.
            if let Some(before) = previous.last()
                && before.cast.iter().filter(|m| human(m)).count() > 1
                && let Some(member) = before.cast.iter().rev().find(|m| human(m))
            {
                spec.cast.retain(|m| !human(m));
                spec.cast.push(member.clone());
            }
        } else if let Some((source, hero)) = previous.iter().rev().find_map(|s| {
            s.props
                .iter()
                .find(|p| prop_named(&p.id, &patient.noun))
                .map(|p| (s, p))
        }) {
            keep_thing(spec, source, hero, narration, direction);
        }
        return;
    }
    let antecedent = inherited_with(earlier, narration, cues);
    let thing_shot = |s: &&&SceneSpec| !s.cast.iter().any(human) && s.hero.starts_with("props.");
    let thing = match antecedent {
        Some(Lead::Thing) => previous.iter().rev().find(thing_shot),
        // Sin catálogo para el nombre, decide cómo quedó la toma anterior.
        Some(Lead::Other) => previous.last().filter(thing_shot),
        _ => None,
    };
    if let Some(source) = thing
        && let Some(hero) = source
            .hero
            .strip_prefix("props.")
            .and_then(|i| i.parse::<usize>().ok())
            .and_then(|i| source.props.get(i))
    {
        keep_thing(spec, source, hero, narration, direction);
        return;
    }
    // Un sujeto dicho que no está en las listas (un oficio raro) puede ser otra persona.
    if names_someone(narration, cues) || lead_with(narration, cues) == Lead::Other {
        return;
    }
    let Some(before) = previous
        .iter()
        .rev()
        .find(|s| s.cast.iter().any(human))
        .filter(|s| s.cast.iter().filter(|m| human(m)).count() == 1)
        .and_then(|s| s.cast.iter().find(|m| human(m)))
    else {
        return;
    };
    let mut humans = spec.cast.iter_mut().filter(|m| human(m));
    if let Some(member) = humans.next()
        && humans.next().is_none()
    {
        member.id.clone_from(&before.id);
        member.outfit.clone_from(&before.outfit);
        member.look = before.look;
    }
}

/// Lo que recibió la acción anterior, si esta frase calla su sujeto y cuenta algo sufrido. Manda el
/// papel «qué» de la acción del director; sin acciones, el complemento de la voz.
fn affected(
    p: &Project,
    w: &Work,
    narration: &str,
) -> Option<ferimenty_playbook::protagonist::Patient> {
    use ferimenty_playbook::protagonist::{object_of, patient, undergoes};
    if !undergoes(narration) {
        return None;
    }
    let told = super::story_state::history(p, w.idx, w.after);
    let last = told.last()?;
    if !undergoes(last)
        && let Some(action) = previous_shots(p, w, 1)
            .first()
            .and_then(|(scene, _)| scene.direction.as_ref()?.visual_action.as_ref())
        && let Some(noun) = action.acciones.iter().find_map(|a| {
            let what = usize::from(a.que?);
            (what > 0 && a.quien != a.que)
                .then(|| action.must_show.get(what - 1))
                .flatten()
        })
    {
        return Some(patient(noun));
    }
    // «Lanza la gorra. Sale volando. Cae.»: se busca la frase que la puso en marcha.
    told.iter()
        .rev()
        .find(|t| !undergoes(t))
        .and_then(|t| object_of(t))
}

/// Mismo dibujo, color, cantidad y tamaño; el movimiento es el de esta toma.
fn keep_thing(
    spec: &mut SceneSpec,
    source: &SceneSpec,
    hero: &ferimenty_domain::PropRef,
    narration: &str,
    direction: Option<&mut SceneDirection>,
) {
    use ferimenty_domain::Movement;
    let action = direction.and_then(|d| d.visual_action.as_mut());
    // Si la voz cuenta un estado, el movimiento propuesto no tiene respaldo.
    let movement = Movement::from_text(narration).or_else(|| {
        action
            .as_ref()
            .filter(|_| !Movement::states(narration))
            .and_then(|a| a.movement.or_else(|| Movement::from_text(&a.verb)))
    });
    if let Some(action) = action {
        action.movement = movement;
    }
    let mut kept = hero.clone();
    kept.slot = "center".into();
    // La marca de comparación o apoyo es la que diga esta frase, no la de la toma anterior.
    kept.faces = spec
        .props
        .iter()
        .find(|p| p.id == kept.id && p.tint == kept.tint)
        .and_then(|p| p.faces.clone())
        .or_else(|| {
            kept.faces
                .take()
                // Las cuerdas y los apoyos siguen; una comparación, no.
                .filter(|f| !matches!(f.as_str(), "bigger" | "smaller"))
        });
    if matches!(
        movement,
        Some(Movement::Avanzar | Movement::Alejarse | Movement::Chocar)
    ) {
        kept.faces = Some("right".into());
    }
    // Solo acompañan las otras cosas que esta frase nombra.
    let others: Vec<_> = spec
        .props
        .iter()
        .filter(|p| {
            (p.id != kept.id || p.tint != kept.tint) && p.id != ferimenty_scene::DRAWN_PROP_ID
        })
        .filter(|p| prop_named(&p.id, narration))
        .take(1)
        .cloned()
        .collect();
    if kept.id == ferimenty_scene::DRAWN_PROP_ID {
        spec.fragment.clone_from(&source.fragment);
    } else {
        spec.fragment = None;
    }
    spec.cast
        .retain(|m| m.look.is_some_and(|l| l.species.is_some()));
    spec.props = std::iter::once(kept).chain(others).collect();
    if let Some(other) = spec.props.get_mut(1) {
        other.slot = "below-right".into();
    }
    if spec.cast.is_empty() {
        spec.template = ferimenty_domain::Template::PropFocus;
        spec.hero = "props.0".into();
        if let Some(composition) = spec.composition.as_mut() {
            composition.staging = None;
        }
        spec.motion = None;
    }
}

fn prop_named(id: &str, narration: &str) -> bool {
    use ferimenty_playbook::icons::{Library, mentions_term};
    Library::embedded().has_primary_term(id, narration)
        || ferimenty_playbook::objects::sheet(id)
            .is_some_and(|s| s.es.iter().any(|g| mentions_term(g, narration)))
        || AssetCatalog::embedded()
            .props
            .get(id)
            .is_some_and(|def| mentions_term(&def.label, narration))
}

/// Criatura con dibujo propio de la que habla la toma: su sujeto o, si lo calla, el heredado.
fn shot_creature(subject: &str, earlier: &[&str], narration: &str) -> Option<&'static str> {
    use ferimenty_playbook::objects::creature;
    use ferimenty_playbook::protagonist::{Lead, lead};
    creature(subject).or_else(|| {
        if lead(narration) != Lead::Silent {
            return None;
        }
        creature(earlier.iter().rev().find(|t| lead(t) != Lead::Silent)?)
    })
}

/// La criatura se dibuja ella, como héroe y sin figura humana que la represente.
fn draw_creature(spec: &mut SceneSpec, id: &str, narration: &str) {
    use ferimenty_playbook::protagonist::{Cues, names_someone};
    // La figura de un oficio es la persona nombrada: la humana sobra.
    let alone = !names_someone(narration, &Cues::default())
        || ferimenty_playbook::objects::sheet(id).is_some_and(|s| s.persona);
    if ferimenty_playbook::objects::sheet(id).is_some_and(|s| s.persona) {
        spec.cast.clear();
    }
    spec.cast
        .retain(|m| !alone && m.look.is_none_or(|l| l.species.is_none()));
    spec.props.retain(|p| p.id != id);
    spec.props.truncate(2);
    spec.props.insert(
        0,
        ferimenty_domain::PropRef {
            id: id.into(),
            slot: "center".into(),
            tint: None,
            count: None,
            size: None,
            faces: None,
        },
    );
    spec.hero = "props.0".into();
    spec.template = if spec.cast.is_empty() {
        ferimenty_domain::Template::PropFocus
    } else {
        ferimenty_domain::Template::SoloReaction
    };
    let slots: &[&str] = if spec.cast.is_empty() {
        &["center", "below-left", "below-right"]
    } else {
        &["below-right", "below-left", "above-right"]
    };
    for (prop, slot) in spec.props.iter_mut().zip(slots) {
        prop.slot = (*slot).into();
    }
    for member in spec.cast.iter_mut().take(1) {
        member.slot = "left".into();
    }
    spec.cast.truncate(1);
    if let Some(composition) = &mut spec.composition {
        composition.staging = None;
    }
    spec.motion = None;
}

/// El choque es contra el otro objeto que nombre la frase; un sujeto plural choca entre sí.
fn pair_for_crash(spec: &mut SceneSpec, narration: &str, plural: bool) {
    if let Some(other) = (1..spec.props.len()).find(|&i| prop_named(&spec.props[i].id, narration)) {
        spec.props.swap(1, other);
    } else if plural && let Some(hero) = spec.props.first_mut() {
        hero.count = hero.count.or(Some(2));
    }
}

/// Un plano de una cosa queda sin reparto humano y con la cosa como héroe, centrada.
fn frame_thing(
    spec: &mut SceneSpec,
    narration: &str,
    direction: Option<&mut SceneDirection>,
    people: bool,
) {
    use ferimenty_playbook::protagonist::{Protagonist, classify};
    let action = direction.and_then(|d| d.visual_action.as_mut());
    let subject = action.as_ref().map_or("", |a| a.subject.as_str());
    let kind = action.as_ref().and_then(|a| a.subject_kind);
    let thing = classify(narration, subject, kind) == Protagonist::Thing
        || (!people && classify(narration, subject, None) == Protagonist::Thing);
    let plural = subject
        .split_whitespace()
        .find(|w| {
            !matches!(
                *w,
                "el" | "la" | "los" | "las" | "un" | "una" | "unos" | "unas"
            )
        })
        .is_some_and(|w| w.ends_with('s'));
    let crashes = action.as_ref().is_some_and(|a| {
        a.movement
            .or_else(|| ferimenty_domain::Movement::from_text(&a.verb))
            .or_else(|| ferimenty_domain::Movement::from_text(narration))
            == Some(ferimenty_domain::Movement::Chocar)
    });
    // Sin nadie, una plantilla que exige reparto tampoco sirve.
    let empty_but_required = spec.cast.is_empty()
        && AssetCatalog::embedded().template(spec.template).cast_min > 0
        && !ferimenty_playbook::protagonist::has_person(narration);
    if !thing && !empty_but_required {
        return;
    }
    if thing {
        spec.cast
            .retain(|m| m.look.is_some_and(|l| l.species.is_some()));
        if let Some(action) = action
            && action.source == ActionSource::Model
            && action.movement.is_none()
        {
            action.movement = ferimenty_domain::Movement::from_text(narration);
        }
    }
    if thing && crashes {
        pair_for_crash(spec, narration, plural);
    }
    if !spec.cast.is_empty() {
        return;
    }
    spec.template = ferimenty_domain::Template::PropFocus;
    if let Some(composition) = spec.composition.as_mut() {
        composition.staging = None;
    }
    spec.motion = None;
    spec.hero = if spec.props.is_empty() {
        "title".into()
    } else {
        "props.0".into()
    };
    if let Some(hero) = spec.props.first_mut() {
        hero.slot = "center".into();
    }
    for (prop, slot) in spec
        .props
        .iter_mut()
        .skip(1)
        .zip(["below-right", "below-left"])
    {
        prop.slot = slot.into();
    }
}

/// Un único intento de lectura del director: `Err` lleva los hallazgos para el reintento.
fn parse_direction_reply(
    content: &str,
    truncated: bool,
    brief: &SceneBrief,
) -> Result<SceneDirection, Vec<ValidationIssue>> {
    if truncated {
        return Err(vec![issue(
            "direction_schema",
            "",
            "la respuesta se cortó por el tope de tokens",
            Some("responde más corto: frases breves"),
        )]);
    }
    let raw = extract_json(content, "director de escena").map_err(|e| {
        vec![issue(
            "direction_schema",
            "",
            e.to_string(),
            Some("responde solo con el objeto JSON de la dirección"),
        )]
    })?;
    let (direction, _) = parse_direction_pruning_props(&raw, brief)?;
    if direction.visual_action.is_none() {
        return Err(vec![issue(
            "visual_action_missing",
            "/visual_action",
            "falta visual_action: sujeto, verbo y lo que debe verse",
            Some("incluye visual_action con subject, verb y must_show (1 a 4 elementos cortos)"),
        )]);
    }
    Ok(direction)
}

/// Pasada de crítica: el mismo modelo revisa el guion visual contra la narración. Si su respuesta no
/// es válida se conserva la dirección original (nunca empeora el resultado).
async fn review_direction(
    ctx: &Ctx,
    brief: &SceneBrief,
    direction: SceneDirection,
    goal: Option<&str>,
) -> Result<SceneDirection, FerimentyError> {
    let proposed = json!({
        "visual_action": direction.visual_action,
        "title": direction.title,
        "emphasis": direction.emphasis,
        "cast": direction.cast,
        "props": direction.props,
        "data_point": direction.data_point,
    });
    let user = if let Some(goal) = goal {
        format!(
            "{}OBJETIVO EXPLÍCITO EN LA VOZ: {}\nDiseña el cuadro a partir de ese objetivo. Elige una silueta que represente lo que está en juego y nómbrala primero en must_show. Si lo que está en juego es un objeto o lugar, hazlo el subject. La emoción puede verse en la cara. Escribe emphasis enlazando el objetivo con la silueta.\n",
            render_director_input(brief),
            json!(goal)
        )
    } else {
        format!(
            "{}GUION VISUAL PROPUESTO:\n{proposed}\n",
            render_director_input(brief)
        )
    };
    let resp = ctx
        .inner
        .chat(
            &ctx.cancel,
            Generation::fast(LlmRole::SceneDirector, 640, 0.2),
            &if goal.is_some() {
                local_visual_prompt("director_escena")
            } else {
                system_prompt("critico_direccion")
            },
            user,
        )
        .await?;
    Ok(parse_direction_reply(&resp.content, resp.truncated, brief).unwrap_or(direction))
}

/// Marca un objetivo expreso cuando el director se quedó en la reacción del personaje.
fn omitted_visual_goal<'a>(brief: &'a SceneBrief, direction: &SceneDirection) -> Option<&'a str> {
    let action = direction.visual_action.as_ref()?;
    if action.source != ActionSource::Model
        || direction.cast.is_empty()
        || !action
            .resolved
            .iter()
            .any(|r| r.kind.as_deref() == Some("prop") && r.text.split_whitespace().count() >= 3)
    {
        return None;
    }
    let markers = [
        "tratando de ",
        "trataba de ",
        "trató de ",
        "trata de ",
        "intentaba ",
        "intenta ",
        "intentó ",
        "quería ",
        "quiere ",
        "buscaba ",
        "busca ",
        "su objetivo era ",
        "su objetivo es ",
    ];
    let narration = &brief.beat.narration;
    let (index, marker) = markers
        .iter()
        .filter_map(|marker| {
            narration.match_indices(marker).find_map(|(index, _)| {
                narration[..index]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !c.is_alphanumeric())
                    .then_some((index, *marker))
            })
        })
        .min_by_key(|(index, _)| *index)?;
    let goal = narration[index + marker.len()..]
        .split([',', '.', ';', '!', '?', '…'])
        .next()?
        .trim();
    let first = goal.split_whitespace().next()?;
    if goal.split_whitespace().count() < 2 || !["ar", "er", "ir"].iter().any(|s| first.ends_with(s))
    {
        return None;
    }
    let target = &goal[first.len()..];
    let has_thing = ferimenty_playbook::fidelity::narration_nouns(brief)
        .into_iter()
        .any(|(word, element)| {
            target
                .split(|c: char| !c.is_alphanumeric())
                .any(|part| part.eq_ignore_ascii_case(&word))
                && !action.resolved.iter().any(|r| {
                    r.id.as_deref()
                        .is_some_and(|id| element.strip_prefix("prop:") == Some(id))
                })
                && !direction.emphasis.as_deref().is_some_and(|reason| {
                    reason
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|part| part.eq_ignore_ascii_case(&word))
                })
        });
    has_thing.then_some(goal)
}

/// Vectores de consulta para los `must_show` que el catálogo propio y la búsqueda léxica no resolvieron
/// (contrato v13). Una sola llamada corta por escena y solo si hay algo sin resolver; si Ollama no
/// responde o no tiene el modelo, queda vacío y se usa el respaldo léxico determinista.
async fn embed_unresolved(ctx: &Ctx, va: &VisualAction) -> QueryVectors {
    let mut out = QueryVectors::new();
    if std::env::var("FERIMENTY_SYMBOL_EMBEDDINGS").as_deref() != Ok("1") {
        return out;
    }
    let Some((_, prefix, _)) = Library::embedded().embedding_info() else {
        return out;
    };
    let texts: Vec<String> = va
        .resolved
        .iter()
        .filter(|r| r.kind.is_none())
        .map(|r| query_key(&r.text))
        .filter(|t| !t.is_empty())
        .collect();
    if texts.is_empty() {
        return out;
    }
    let inputs: Vec<String> = texts.iter().map(|t| format!("{prefix}{t}")).collect();
    if let Ok(vectors) = ctx.inner.d.llm.embed(&inputs, &ctx.cancel).await
        && vectors.len() == texts.len()
    {
        out.extend(texts.into_iter().zip(vectors));
    }
    out
}

/// Resuelve de nuevo con embedding lo que la búsqueda léxica dejó sin símbolo.
async fn refine_resolution(ctx: &Ctx, brief: &SceneBrief, direction: &mut SceneDirection) {
    let Some(va) = direction.visual_action.as_mut() else {
        return;
    };
    let vecs = embed_unresolved(ctx, va).await;
    if !vecs.is_empty() {
        finish_action_with(va, brief, &vecs);
    }
}

/// Un estado físico decisivo requiere una silueta que lo muestre.
fn request_visible_state(action: &mut VisualAction, brief: &SceneBrief) -> bool {
    use ferimenty_playbook::brief::fold;
    use ferimenty_playbook::fidelity::{
        MUST_SHOW_CHARS, physical_state, resolve_element, split_pin,
    };
    let Some(primary) = action.must_show.first_mut() else {
        return false;
    };
    let (label, pin) = split_pin(primary);
    let subject = fold(&action.subject.to_lowercase());
    let label_key = fold(&label.to_lowercase());
    if subject.is_empty()
        || !label_key
            .strip_prefix(&subject)
            .is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_alphanumeric()))
    {
        return false;
    }
    if pin.is_some_and(|id| id != "dibujo") {
        return false;
    }
    let requested = pin == Some("dibujo");
    let resolved = resolve_element(label, brief);
    if !matches!(resolved.kind.as_deref(), None | Some("prop")) {
        return false;
    }
    let Some((modifier, glyph_states)) =
        physical_state(label).or_else(|| physical_state(&action.verb))
    else {
        if !requested && super::scene_drawing_shapes::handled_head(&action.subject).is_some() {
            *primary = format!("{label} @dibujo");
            return true;
        }
        return requested;
    };
    let description = if label.split_whitespace().any(|word| word == modifier) {
        label.to_owned()
    } else {
        format!("{} {modifier}", action.subject)
    };
    if description.chars().count() > MUST_SHOW_CHARS {
        return requested;
    }
    if resolve_element(&description, brief)
        .id
        .is_some_and(|id| id.split('-').any(|word| glyph_states.contains(&word)))
    {
        if *primary != description {
            *primary = description;
            finish_action(action, brief);
        }
        return false;
    }
    *primary = format!("{description} @dibujo");
    true
}

/// Ajusta el detalle local antes de entregar el plan al compositor.
fn complete_local_direction(direction: &mut SceneDirection, brief: &SceneBrief, story: &Story) {
    use ferimenty_playbook::brief::fold;
    let Some(action) = &mut direction.visual_action else {
        return;
    };
    if action.source != ActionSource::Model {
        return;
    }
    // Conservar en el prompt editable el mismo lugar que se llevará al PNG.
    if direction.user_note.is_none() {
        let proposed = action.place.as_deref().and_then(|place| {
            let found = ferimenty_playbook::fidelity::resolve_element(place, brief);
            (found.kind.as_deref() == Some("bg"))
                .then_some(found.id)
                .flatten()
        });
        let found = backdrop::resolve(story, &brief.beat.narration, None, proposed.as_deref());
        // Un lugar escrito que el catálogo no dibuja solo cede ante la voz.
        let replace = match &found.id {
            Some(id) => {
                action.place.as_ref() != Some(id)
                    && (action.place.is_none()
                        || proposed.is_some()
                        || backdrop::infer(&brief.beat.narration).as_ref() == Some(id))
            }
            None => proposed.is_some(),
        };
        if replace {
            action.place = found.id;
            finish_action(action, brief);
            direction.action = action_prompt(action).chars().take(160).collect();
        }
    }
    // El director puede asignar al lugar un símbolo de actor. Solo descartamos
    // ese rol cuando coincide con el fondo y hay un protagonista confirmado.
    if direction.user_note.is_none()
        && direction.data_point.is_none()
        && let [actor] = brief.cast.as_slice()
        && !actor.name.trim().is_empty()
    {
        let subject = fold(
            &action
                .subject
                .split('[')
                .next()
                .unwrap_or_default()
                .trim()
                .to_lowercase(),
        );
        let named =
            subject == fold(&actor.name.trim().to_lowercase()) || subject == actor.symbol_id;
        if named {
            // Las indicaciones de actuación no son objetos del catálogo. Mantener
            // etiquetas fijadas por el usuario y cualquier objeto literal.
            let cue = |label: &str| {
                matches!(
                    fold(&label.trim().to_lowercase()).as_str(),
                    "miedo"
                        | "con miedo"
                        | "izquierda"
                        | "derecha"
                        | "hacia la izquierda"
                        | "hacia la derecha"
                )
            };
            if action.must_show.iter().any(|label| cue(label)) {
                action.must_show.retain(|label| !cue(label));
                if action.must_show.is_empty() {
                    action.must_show.push(actor.name.clone());
                }
                finish_action(action, brief);
                direction.action = action_prompt(action).chars().take(160).collect();
            }
            let setting = |f: &ferimenty_domain::DirectedFigure| {
                f.role.as_deref().is_some_and(|role| {
                    let label = fold(&role.trim().to_lowercase());
                    action
                        .place
                        .as_deref()
                        .is_some_and(|place| fold(&place.trim().to_lowercase()) == label)
                        || ferimenty_playbook::fidelity::resolve_element(role, brief)
                            .kind
                            .as_deref()
                            == Some("bg")
                })
            };
            direction.cast.retain(|figure| !setting(figure));
            // El director también puede nombrar al sujeto y omitir el reparto.
            // Restauramos la ficha solo si la acción la exige de forma explícita.
            let required = action.resolved.iter().any(|entry| {
                entry.kind.as_deref() == Some("cast")
                    && entry.id.as_deref() == Some(actor.symbol_id.as_str())
            });
            if direction.cast.is_empty() && required {
                direction.cast.push(ferimenty_domain::DirectedFigure {
                    who: actor.name.clone(),
                    role: None,
                    outfit: None,
                    intent: if action.verb.is_empty() {
                        "de frente".into()
                    } else {
                        action.verb.chars().take(80).collect()
                    },
                    size: ferimenty_domain::FigureSize::Large,
                });
            }
        }
    }
    // En un plano cuyo sujeto es una cosa o criatura, el dibujo hereda el papel de héroe.
    // Un rol libre del director no puede convertir su silueta en la de un humano del catálogo.
    if brief.beat.kind == ferimenty_domain::BeatType::Prop && brief.cast.is_empty() {
        use ferimenty_playbook::fidelity::{MUST_SHOW_CHARS, resolve_element, split_pin};
        let subject = fold(&action.subject.to_lowercase());
        let label = action
            .must_show
            .iter()
            .find_map(|label| {
                let (plain, pin) = split_pin(label);
                let normalized = fold(&plain.to_lowercase());
                normalized
                    .strip_prefix(&subject)
                    .filter(|suffix| suffix.chars().next().is_none_or(|c| !c.is_alphanumeric()))
                    .filter(|_| pin.is_none() || pin == Some("dibujo"))
                    .map(|_| plain.to_owned())
            })
            .unwrap_or_else(|| action.subject.clone());
        let symbol = resolve_element(&action.subject, brief);
        let cast_substitution = direction.cast.iter().any(|figure| {
            figure
                .role
                .as_ref()
                .is_some_and(|role| fold(&role.to_lowercase()) == subject)
        });
        if !subject.is_empty()
            && label.chars().count() <= MUST_SHOW_CHARS
            && (cast_substitution
                || symbol.kind.is_none()
                || (symbol.kind.as_deref() == Some("prop")
                    // Un objeto ilustrado ya está dibujado: no se pide al modelo que lo rehaga.
                    && !symbol
                        .id
                        .as_deref()
                        .is_some_and(ferimenty_playbook::objects::is_drawn)
                    && fold(&label.to_lowercase()) != subject))
        {
            action.must_show = vec![format!("{label} @dibujo")];
            action.form = Some("elipsis".into());
            action.shot = Some(ShotSize::Detalle);
            direction.cast.clear();
            direction.props = symbol
                .id
                .filter(|_| symbol.kind.as_deref() == Some("prop"))
                .into_iter()
                .collect();
            direction.composition = "sujeto grande en su entorno, sin figuras sustitutas".into();
            finish_action(action, brief);
            direction.action = action_prompt(action).chars().take(160).collect();
            return;
        }
    }
    let before = action.must_show.len();
    let subject_key = fold(&action.subject.to_lowercase());
    if action
        .resolved
        .iter()
        .any(|item| item.kind.as_deref() == Some("prop"))
    {
        action.must_show.retain(|label| {
            let (label, pin) = ferimenty_playbook::fidelity::split_pin(label);
            let text = fold(&label.to_lowercase());
            let noun = text
                .split(|c: char| !c.is_alphanumeric())
                .find(|word| !matches!(*word, "" | "el" | "la" | "un" | "una"));
            pin.is_some()
                || text == subject_key
                || !matches!(
                    noun,
                    Some(
                        "ruido"
                            | "ruidos"
                            | "golpe"
                            | "golpes"
                            | "voz"
                            | "voces"
                            | "susurro"
                            | "murmullo"
                            | "zumbido"
                            | "sonido"
                            | "silencio"
                    )
                )
        });
    }
    let removed_sound = before != action.must_show.len();
    if action.must_show.is_empty() {
        action.must_show.push(action.subject.clone());
    }
    let drawn_state = request_visible_state(action, brief);
    if drawn_state
        && (action.shot == Some(ShotSize::Detalle)
            || (action.shot.is_none() && action.form.as_deref() == Some("elipsis"))
            || (action.shot == Some(ShotSize::Medio)
                && brief.cast.is_empty()
                && direction.cast.iter().all(|figure| figure.role.is_none())))
    {
        action.form = Some("elipsis".into());
        action.shot = Some(ShotSize::Detalle);
    }
    if action.form.as_deref() != Some("elipsis") {
        if drawn_state || removed_sound {
            finish_action(action, brief);
            direction.action = action_prompt(action).chars().take(160).collect();
        }
        return;
    }
    let subject = fold(&action.subject);
    action.must_show.retain(|label| {
        let term = fold(label);
        let duplicate_cast = !direction.cast.is_empty()
            && matches!(term.as_str(), "persona" | "alguien" | "protagonista");
        !duplicate_cast
            && (term == subject || !matches!(term.as_str(), "suelo" | "sombra" | "luz tenue"))
    });
    if action.must_show.is_empty() {
        let visible = direction
            .cast
            .first()
            .map_or(&action.subject, |figure| &figure.who);
        action.must_show.push(visible.clone());
    }
    finish_action(action, brief);
    let simple_object = action.must_show.len() == 1
        && action.resolved.first().is_some_and(|item| {
            item.kind.as_deref() == Some("prop") || item.via.as_deref() == Some("drawing")
        });
    let detail = action.shot == Some(ShotSize::Detalle)
        || (action.shot.is_none() && (brief.beat.shot == ShotKind::After || simple_object));
    if detail
        && !subject.is_empty()
        && !action
            .resolved
            .iter()
            .any(|item| matches!(item.kind.as_deref(), Some("cast" | "pose" | "outfit")))
        && !matches!(
            ferimenty_playbook::fidelity::resolve_element(&action.subject, brief)
                .kind
                .as_deref(),
            Some("cast")
        )
    {
        action.shot = Some(ShotSize::Detalle);
        direction.cast.clear();
        if drawn_state {
            action.must_show.truncate(1);
            direction.props.clear();
            finish_action(action, brief);
        }
        direction.composition = "detalle en el centro, sin personajes".into();
        // Si la pista está nombrada en la voz, el título puede usar esa frase literalmente.
        let words = |text: &str| {
            fold(&text.to_lowercase())
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let narration = format!(" {} ", words(&brief.beat.narration));
        if let Some(label) = action.must_show.first().filter(|label| {
            label.split_whitespace().count() >= 2
                && narration.contains(&format!(" {} ", words(label)))
        }) {
            direction.title = Some(label.to_uppercase());
        }
    }
    direction.action = action_prompt(action).chars().take(160).collect();
}

/// Respeta el reparto vacío de un plano de detalle incluso si el autor copió el del beat.
fn frame_local_detail(spec: &mut Value, direction: &SceneDirection) {
    let Some(action) = &direction.visual_action else {
        return;
    };
    if action.source != ActionSource::Model
        || action.form.as_deref() != Some("elipsis")
        || action.shot != Some(ShotSize::Detalle)
        || !direction.cast.is_empty()
    {
        return;
    }
    let mut props = action
        .resolved
        .iter()
        .filter(|item| item.kind.as_deref() == Some("prop"))
        .filter_map(|item| item.id.as_deref())
        .chain(direction.props.iter().map(String::as_str))
        .collect::<Vec<_>>();
    let mut seen = std::collections::HashSet::new();
    props.retain(|id| seen.insert(*id));
    spec["template"] = json!("prop-focus");
    spec["cast"] = json!([]);
    spec["props"] = json!(
        props
            .iter()
            .zip(["center", "above-left", "above-right"])
            .map(|(id, slot)| json!({"id": id, "slot": slot}))
            .collect::<Vec<_>>()
    );
    spec["hero"] = json!(if props.is_empty() { "title" } else { "props.0" });
    spec["marks"] = json!([]);
    spec["framing"] = Value::Null;
}

fn prepare_directed_spec(
    spec: &mut Value,
    brief: &SceneBrief,
    direction: &SceneDirection,
) -> Vec<ValidationIssue> {
    impose_direction_title(spec, direction);
    prune_props_not_in_direction(spec, brief, direction);
    frame_local_detail(spec, direction);
    if direction
        .visual_action
        .as_ref()
        .is_some_and(|a| a.source == ActionSource::Model)
    {
        reconcile_directed_cast(spec, brief, direction);
    }
    resolve_slot_collisions(spec, brief);
    let notes = impose_visual_action(spec, brief, direction);
    if let Some(cast) = spec["cast"].as_array_mut() {
        for figure in &direction.cast {
            if let Some(symbol) = ferimenty_playbook::brief::directed_symbol(brief, figure)
                && let Some(member) = cast.iter_mut().find(|member| member["id"] == symbol)
            {
                if let Some(outfit) = figure
                    .outfit
                    .as_ref()
                    .filter(|id| AssetCatalog::embedded().outfits.contains_key(*id))
                {
                    member["outfit"] = json!(outfit);
                }
                if let Some(action) = direction
                    .visual_action
                    .as_ref()
                    .filter(|a| a.source == ActionSource::Model)
                {
                    let mut gesture =
                        ferimenty_playbook::fidelity::resolve_element(&figure.intent, brief);
                    if gesture.kind.as_deref() != Some("pose")
                        && (direction.cast.len() == 1
                            || [Some(figure.who.as_str()), figure.role.as_deref()]
                                .into_iter()
                                .flatten()
                                .any(|name| name.eq_ignore_ascii_case(&action.subject)))
                    {
                        gesture =
                            ferimenty_playbook::fidelity::resolve_element(&action.verb, brief);
                    }
                    if gesture.kind.as_deref() == Some("pose") {
                        member["pose"] = json!(gesture.id);
                    }
                    if figure
                        .intent
                        .to_lowercase()
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|word| matches!(word, "aliviado" | "aliviada" | "relieved"))
                    {
                        member["expression"] = json!("relieved");
                    }
                }
            }
        }
    }
    prefill_info(
        spec,
        &brief.beat.narration,
        direction.data_point.as_deref(),
        direction
            .visual_action
            .as_ref()
            .is_some_and(|a| a.source == ActionSource::Model),
    );
    notes
}

fn reconcile_directed_cast(spec: &mut Value, brief: &SceneBrief, direction: &SceneDirection) {
    let wanted: Vec<_> = direction
        .cast
        .iter()
        .filter_map(|figure| {
            Some((
                ferimenty_playbook::brief::directed_symbol(brief, figure)?,
                figure.size,
            ))
        })
        .collect();
    let Some(current) = spec["cast"].as_array() else {
        return;
    };
    let staffed = spec["template"]
        .as_str()
        .and_then(|id| serde_json::from_value(json!(id)).ok())
        .is_none_or(|t| AssetCatalog::embedded().template(t).cast_min <= wanted.len());
    if staffed
        && current.len() == wanted.len()
        && wanted
            .iter()
            .all(|(id, _)| current.iter().any(|member| member["id"] == *id))
    {
        return;
    }
    let (template, slots): (&str, &[&str]) = match wanted.len() {
        0 => ("prop-focus", &[]),
        1 => ("solo-reaction", &["center"]),
        2 => ("duo-dialogue", &["left", "right"]),
        _ => ("trio-group", &["center", "left", "right"]),
    };
    let cast: Vec<_> = wanted
        .iter()
        .zip(slots)
        .map(|((id, size), slot)| {
            let scale = match size {
                ferimenty_domain::FigureSize::Large => 1.0,
                ferimenty_domain::FigureSize::Medium => 0.8,
                ferimenty_domain::FigureSize::Small => 0.6,
            };
            let mut member = current
                .iter()
                .find(|member| member["id"] == *id)
                .cloned()
                .unwrap_or_else(
                    || json!({"id":id,"pose":"front","expression":"neutral","scale":scale}),
                );
            member["slot"] = json!(slot);
            member
        })
        .collect();
    spec["template"] = json!(template);
    spec["cast"] = json!(cast);
    spec["hero"] = json!(if !wanted.is_empty() {
        "cast.0"
    } else if spec["props"].as_array().is_some_and(|p| !p.is_empty()) {
        "props.0"
    } else {
        "title"
    });
}

fn local_visual_prompt(name: &str) -> String {
    format!(
        "{}\n\n{}",
        system_prompt("criterio_visual"),
        system_prompt(name)
    )
}

fn informative(project: &Project) -> bool {
    use crate::script_prompts::{Editorial, editorial};
    matches!(
        editorial(&project.prompt_inicial),
        Editorial::Documentary | Editorial::Explainer
    )
}

/// Cuando la voz explica una cosa sin reparto confirmado, conserva el sujeto visible y sus piezas.
fn frame_informative_subject(
    project: &Project,
    direction: &mut SceneDirection,
    brief: &SceneBrief,
) {
    use ferimenty_playbook::fidelity::{informative_nouns, resolve_element, split_pin};
    if !informative(project) || !brief.cast.is_empty() || direction.data_point.is_some() {
        return;
    }
    let Some(action) = direction
        .visual_action
        .as_mut()
        .filter(|a| a.source == ActionSource::Model)
    else {
        return;
    };
    if action
        .must_show
        .first()
        .is_some_and(|label| split_pin(label).1 == Some("dibujo"))
    {
        direction.cast.clear();
        return;
    }
    let voice = ferimenty_playbook::brief::fold(&brief.beat.narration.to_lowercase());
    let words = |text: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let voice = words(&voice);
    let focal = direction.focal_point.trim();
    let normalized = ferimenty_playbook::brief::fold(&focal.to_lowercase());
    let cue = words(&normalized);
    let focal = focal
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    let grounded_focal = (2..=cue.len().min(focal.len())).rev().find_map(|length| {
        let label = focal[..length].join(" ");
        (label.chars().count() <= ferimenty_playbook::fidelity::MUST_SHOW_CHARS
            && voice.windows(length).any(|span| span == &cue[..length])
            && resolve_element(&label, brief).kind.is_none())
        .then_some(label)
    });
    if let Some(label) = grounded_focal {
        action.subject.clone_from(&label);
        action.must_show = vec![format!("{label} @dibujo")];
        action.form = Some("elipsis".into());
        action.shot = Some(ShotSize::Detalle);
        direction.props.clear();
        direction.cast.clear();
        direction.composition = "detalle de la pieza que explica la narración".into();
        finish_action(action, brief);
        direction.action = action_prompt(action).chars().take(160).collect();
        return;
    }
    let positioned = action.moment.as_ref().is_some_and(|moment| {
        let moment = ferimenty_playbook::brief::fold(&moment.to_lowercase());
        moment.split_whitespace().any(|word| {
            matches!(
                word,
                "entre" | "sobre" | "debajo" | "dentro" | "cruzado" | "cruzada"
            )
        })
    });
    if positioned
        && super::scene_drawing_shapes::obstructed_action(&action.verb)
        && !action.subject.is_empty()
    {
        action.must_show = vec![format!("{} @dibujo", action.subject)];
        action.form = Some("elipsis".into());
        action.shot = Some(ShotSize::Detalle);
        direction.props.clear();
        direction.cast.clear();
        direction.composition = "superficie y obstáculo en el mismo encuadre".into();
        finish_action(action, brief);
        direction.action = action_prompt(action).chars().take(160).collect();
        return;
    }
    let resolved = resolve_element(&action.subject, brief);
    let from_voice = informative_nouns(brief);
    let subject = resolved
        .id
        .and_then(|id| from_voice.iter().find(|(_, spoken)| *spoken == id))
        .or_else(|| from_voice.first())
        .cloned();
    let Some((label, primary)) = subject else {
        return;
    };
    action.subject = label.clone();
    let mut elements = vec![(label, primary)];
    for (label, id) in from_voice {
        if elements.len() < 3 && !elements.iter().any(|(_, current)| *current == id) {
            elements.push((label, id));
        }
    }
    action.must_show = elements
        .iter()
        .map(|(label, id)| {
            let label = split_pin(label).0;
            if ferimenty_playbook::icons::is_library_id(id) {
                format!("{label} @{id}")
            } else {
                label.to_string()
            }
        })
        .collect();
    action.form = Some("elipsis".into());
    action.shot = Some(ShotSize::Detalle);
    direction.props = elements.into_iter().map(|(_, id)| id).collect();
    direction.cast.clear();
    direction.composition = "sujeto principal grande al centro y sus piezas a los lados".into();
    finish_action(action, brief);
    direction.action = action_prompt(action).chars().take(160).collect();
}

/// Etapa 1: el LLM escribe la dirección; Rust la valida y reintenta con los hallazgos.
async fn direct(
    ctx: &Ctx,
    p: &Project,
    beat: &Beat,
    shot: ShotKind,
    tokens: &StyleTokens,
    w: &mut Work,
    base_hash: &str,
) -> Result<Option<SceneDirection>, FerimentyError> {
    let inner = &ctx.inner;
    // FI.2.4: con `FERIMENTY_SCENE_PROMPT_V2=1` el director usa el núcleo estable, los ejemplos y solo
    // los módulos que su brief pide; los módulos no dependen de los hallazgos, así que se calcula una vez.
    let mut system = if ferimenty_playbook::prompts::v2_enabled() {
        ferimenty_playbook::prompts::director_system_v2(&brief_for(p, beat, shot, tokens, &[]))
    } else {
        local_visual_prompt("director_escena")
    };
    if informative(p) {
        system.push_str("\nEn una pieza informativa, el objeto o mecanismo puede protagonizar el plano. Usa las piezas, señales, mapas y cambios visibles que menciona la voz. Dibuja personas cuando su presencia o su acción aporten información al plano. No conviertas objetos en roles humanos.");
    }
    let reference = prop_reference(p, beat);
    let mut findings: Vec<ValidationIssue> = w
        .prior
        .iter()
        .chain(&w.direction_feedback)
        .cloned()
        .collect();
    for run in 0..inner.cfg.scene_direction_attempts.max(1) {
        let brief = brief_for(p, beat, shot, tokens, &findings);
        if run > 0 {
            w.attempts += 1;
        }
        let resp = inner
            .chat(
                &ctx.cancel,
                Generation::fast(LlmRole::SceneDirector, 640, 0.3),
                &system,
                format!("{}{reference}", render_director_input(&brief)),
            )
            .await?;
        match parse_direction_reply(&resp.content, resp.truncated, &brief) {
            Ok(mut direction) => {
                if w.user_action.is_none() && inner.d.llm.describe().adapter != "fake" {
                    let goal = omitted_visual_goal(&brief, &direction);
                    if inner.cfg.scene_direction_review || goal.is_some() {
                        direction = review_direction(ctx, &brief, direction, goal).await?;
                    }
                }
                direction.brief_hash = Some(base_hash.to_string());
                if let Some(user) = &w.user_action {
                    // Lo que el usuario escribió prevalece sobre lo que el director propone.
                    let mut va = user.clone();
                    finish_action(&mut va, &brief);
                    direction.action = action_prompt(&va).chars().take(160).collect();
                    direction.visual_action = Some(va);
                }
                subject_llm::classify_subject(ctx, &mut direction, &brief.beat.narration).await?;
                subject_llm::carry_story_subject(ctx, p, &mut direction).await;
                subject_llm::describe_features(ctx, &direction, &brief.beat.narration).await;
                complete_local_direction(&mut direction, &brief, &story_for(p, w, &brief));
                frame_informative_subject(p, &mut direction, &brief);
                refine_resolution(ctx, &brief, &mut direction).await;
                return Ok(Some(direction));
            }
            Err(issues) => {
                findings = w.prior.iter().cloned().chain(issues).collect();
            }
        }
    }
    w.direction_feedback = findings.into_iter().skip(w.prior.len()).collect();
    Ok(None)
}

/// Texto que se agrega a la entrada del autor cuando corrige un candidato o una respuesta rota.
fn author_feedback(w: &Work) -> String {
    match &w.last_json {
        Some(candidate) => format!(
            "\nCANDIDATO ACTUAL (corrige solo lo señalado y copia el resto idéntico):\n{candidate}\nHALLAZGOS:\n{}\n",
            issues_json(&w.issues)
        ),
        None if !w.issues.is_empty() => format!(
            "\nTU RESPUESTA ANTERIOR FUE INVÁLIDA. Hallazgos: {}\nResponde de nuevo solo con el objeto JSON de la spec.\n",
            issues_json(&w.issues)
        ),
        None => String::new(),
    }
}

/// Acepta una spec válida; recuerda los avisos de coherencia con la dirección si quedaron.
/// Una plantilla de información sin sus datos (`panels`, `figures`) los recibe de la narración; si no
/// se pueden derivar, la escena pasa a `solo-reaction` en lugar de fallar (contrato v12).
fn prefill_info(v: &mut Value, narration: &str, data_point: Option<&str>, model: bool) {
    use ferimenty_scene::composition::{parse_n_of_m, parse_steps};
    let template = v["template"].as_str().unwrap_or("").to_string();
    let have = |k: &str| v.get(k).is_some_and(|x| !x.is_null() && x != &json!([]));
    match template.as_str() {
        "flow-steps" if !have("panels") => {
            let steps = parse_steps(narration);
            if steps.is_empty() {
                v["template"] = json!("solo-reaction");
            } else {
                v["panels"] = json!(steps);
            }
        }
        "data-figures" if !have("figures") => {
            let text = format!("{} {narration}", data_point.unwrap_or(""));
            match parse_n_of_m(&text) {
                Some((n, m)) => {
                    let icon = v["cast"][0]["id"].as_str().unwrap_or("cuerpo").to_string();
                    v["figures"] = json!({"total": m, "highlighted": n, "icon": icon});
                }
                None => v["template"] = json!("solo-reaction"),
            }
        }
        "compare-split" if !have("panels") || (model && !narrated_comparison(v, narration)) => {
            let cast = v["cast"].as_array().map_or(0, Vec::len);
            v["template"] = json!(match cast {
                0 => "prop-focus",
                1 => "solo-reaction",
                _ => "duo-dialogue",
            });
            v["panels"] = json!([]);
            if cast == 0 {
                v["hero"] = json!("title");
            }
        }
        _ => {}
    }
    if v["template"] == json!("solo-reaction")
        && v["cast"].as_array().is_some_and(|c| c.len() == 1)
        && let Some(c) = v["cast"][0].as_object_mut()
    {
        c.insert("slot".into(), json!("center"));
    }
}

/// Los paneles locales requieren un contraste que pueda leerse en la voz.
fn narrated_comparison(spec: &Value, narration: &str) -> bool {
    let text = ferimenty_playbook::brief::fold(&narration.to_lowercase());
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let contains = |word| words.contains(&word);
    let contrast = (contains("antes") && contains("despues"))
        || text.contains(" en cambio")
        || text.contains(" a diferencia de ")
        || text.contains(" frente a ")
        || ((contains("mas") || contains("menos")) && contains("que"));
    contrast
        && spec["panels"].as_array().is_some_and(|panels| {
            panels.len() == 2
                && panels[0]["label"] != panels[1]["label"]
                && panels.iter().all(|panel| {
                    panel["label"].as_str().is_some_and(|label| {
                        let label = ferimenty_playbook::brief::fold(&label.to_lowercase());
                        let label: Vec<_> = label
                            .split(|c: char| !c.is_alphanumeric())
                            .filter(|w| !w.is_empty())
                            .collect();
                        !label.is_empty() && words.windows(label.len()).any(|span| span == label)
                    })
                })
        })
}

fn apply_backdrop_color(
    spec: &mut SceneSpec,
    tokens: &StyleTokens,
    brief: &SceneBrief,
    previous: Option<&SceneSpec>,
) {
    use ferimenty_domain::Emotion;
    use ferimenty_playbook::brief::fold;
    let narration = fold(&brief.beat.narration.to_lowercase());
    let narration = format!(
        " {} ",
        narration
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let lighting = [
        ("unlit", &["a oscuras", "en penumbra", "sin luz"][..]),
        ("dawn", &["al amanecer", "al atardecer", "al anochecer"]),
        ("night", &["de noche", "a medianoche", "por la noche"]),
        (
            "rain",
            &["bajo la lluvia", "llovia", "llovizna", "cielo nublado"],
        ),
        ("fog", &["entre la niebla", "bruma espesa", "con neblina"]),
        (
            "day",
            &["a plena luz del dia", "al mediodia", "por la manana"],
        ),
    ];
    let mood = match brief.beat.emotion {
        Emotion::Neutral => "neutral",
        Emotion::Tension => "tension",
        Emotion::Humor => "humor",
        Emotion::Revelation => "revelation",
        Emotion::Calm => "calm",
    };
    let color = |key: &str| {
        tokens
            .scene_bg
            .get(key)
            .filter(|id| tokens.bgs.contains_key(*id))
    };
    let light = lighting
        .iter()
        .find(|(_, phrases)| {
            phrases
                .iter()
                .any(|p| narration.contains(&format!(" {p} ")))
        })
        .and_then(|(name, _)| color(name));
    let carried = previous
        .filter(|p| {
            spec.bg.scene.is_some() && p.bg.scene == spec.bg.scene && p.style_ref == spec.style_ref
        })
        .map(|p| &p.bg.token)
        .filter(|id| tokens.bgs.contains_key(*id));
    if let Some(token) = light
        .or(carried)
        .or_else(|| spec.bg.scene.as_deref().and_then(color))
        .or_else(|| color(mood))
    {
        spec.bg.token.clone_from(token);
    }
}

fn apply_narrative_palette(
    spec: &mut SceneSpec,
    tokens: &StyleTokens,
    brief: &SceneBrief,
    previous: Option<&SceneSpec>,
) {
    apply_backdrop_color(spec, tokens, brief, previous);
    if let Some((background, accent)) = tokens.color(&spec.bg.token).zip(
        tokens
            .accent_token(&spec.bg.token)
            .and_then(|id| tokens.color(id)),
    ) && ferimenty_playbook::contrast(background, accent) < 3.0
    {
        spec.title.accent_word = None;
    }
    spec.bg.vignette = 0;
    spec.chip = None;
    spec.marks.clear();
}

/// La voz da cantidades (en cifra o en letra) o enumera («pan, leche y huevos»).
fn counts_or_lists(narration: &str) -> bool {
    let text = ferimenty_playbook::brief::fold(&narration.to_lowercase());
    let quantity = text.split(|c: char| !c.is_alphanumeric()).any(|w| {
        matches!(
            w,
            "dos"
                | "tres"
                | "cuatro"
                | "cinco"
                | "seis"
                | "siete"
                | "ocho"
                | "nueve"
                | "diez"
                | "veinte"
                | "cien"
                | "mil"
                | "millones"
                | "mitad"
                | "doble"
                | "triple"
                | "primero"
                | "segundo"
                | "tercero"
        ) || w.chars().any(|c| c.is_ascii_digit())
    });
    let parts: Vec<Vec<&str>> = text
        .split(',')
        .map(|part| part.split_whitespace().collect())
        .collect();
    quantity
        || text.contains(':')
        || parts
            .windows(2)
            .any(|pair| pair[0].len() <= 3 && pair[1].len() <= 4 && pair[1].contains(&"y"))
}

/// `title-infographic` rotula con nombres del catálogo lo que dibuja. En un relato, sin lista ni
/// cifra, esos rótulos son internos.
fn hides_labels(
    spec: &SceneSpec,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
    narrative: bool,
) -> bool {
    use ferimenty_domain::{BeatType, Template};
    narrative
        && spec.template == Template::TitleInfographic
        && spec.art.is_none()
        && spec.figures.is_none()
        && spec.panels.is_empty()
        && !backdrop::deliberate(direction)
        && direction.is_none_or(|d| d.data_point.is_none())
        && !matches!(brief.beat.kind, BeatType::Stat | BeatType::List)
        && !counts_or_lists(&brief.beat.narration)
}

/// Composición determinista (contrato v12): plano, cuerpo entero, suelo, plantilla de información y
/// expresión por la emoción. Si la spec compuesta no valida, se conserva la del autor.
fn compose_final(
    spec: SceneSpec,
    mut report: ValidationReport,
    style: &StyleConfig,
    tokens: &StyleTokens,
    (brief, direction): (&SceneBrief, &SceneDirection),
    (previous, story): (Option<&SceneSpec>, &Story),
) -> (SceneSpec, ValidationReport, Vec<ValidationIssue>) {
    use ferimenty_scene::composition::{self as comp, ComposeContext};
    let (cw, ch) = style.size();
    let (wf, hf) = (cw as f32, ch as f32);
    let va = direction.visual_action.as_ref();
    let hint = va.and_then(|v| v.shot).map(|s| match s {
        ferimenty_domain::ShotSize::General => ferimenty_domain::ShotScale::General,
        ferimenty_domain::ShotSize::Medio => ferimenty_domain::ShotScale::Medio,
        ferimenty_domain::ShotSize::Detalle => ferimenty_domain::ShotScale::PrimerPlano,
    });
    let mut composed = spec.clone();
    if let Some(action) = va.filter(|a| a.source == ActionSource::Model)
        && comp::is_composable(composed.template)
        && composed.hero != "title"
    {
        let subject = action.subject.trim().to_lowercase();
        if let Some(index) = action
            .resolved
            .iter()
            .find(|item| {
                item.kind.as_deref() == Some("prop")
                    && !subject.is_empty()
                    && ferimenty_playbook::fidelity::split_pin(&item.text)
                        .0
                        .to_lowercase()
                        .strip_prefix(&subject)
                        .is_some_and(|tail| {
                            tail.chars().next().is_none_or(|c| !c.is_alphanumeric())
                        })
            })
            .and_then(|item| {
                composed
                    .props
                    .iter()
                    .position(|prop| item.id.as_ref() == Some(&prop.id))
            })
        {
            composed.hero = format!("props.{index}");
        }
    }
    if brief.beat.shot == ShotKind::Before && composed.cast.len() == 1 {
        let catalog = AssetCatalog::embedded();
        let template = catalog.template(composed.template);
        let layout = match composed.aspect {
            ferimenty_domain::Aspect::Horizontal => &template.h,
            _ => &template.v,
        };
        if let Some(index) = composed.props.iter().position(|prop| {
            prop.slot.starts_with("above") && catalog.grounded_props.contains_key(&prop.id)
        }) {
            let free = ["below-right", "below-left"].into_iter().find(|slot| {
                layout.props.contains_key(*slot)
                    && !composed.props.iter().any(|prop| prop.slot == *slot)
                    && composed.cast[0].slot != *slot
            });
            if let Some(slot) = free {
                composed.props[index].slot = slot.into();
            }
        }
    }
    let narrative_palette =
        !tokens.scene_bg.is_empty() && va.is_none_or(|action| action.source == ActionSource::Model);
    if !backdrop::deliberate(Some(direction))
        && (composed.bg.scene.is_some()
            || (narrative_palette && comp::is_composable(composed.template)))
    {
        composed.bg.scene = backdrop::resolve(
            story,
            &brief.beat.narration,
            Some(direction),
            composed.bg.scene.as_deref(),
        )
        .id;
    }
    if narrative_palette {
        apply_narrative_palette(&mut composed, tokens, brief, previous);
    }
    let mut notes = comp::compose(
        &mut composed,
        tokens,
        &ComposeContext {
            shot_hint: hint,
            previous,
            emotion: Some(brief.beat.emotion),
            narration: &brief.beat.narration,
            form: va.and_then(|v| v.form.as_deref()),
            data_point: direction.data_point.as_deref(),
        },
        wf,
        hf,
    );
    let mut r2 = validate_spec(&json!(composed), style);
    let (spec, mut report) = if r2.ok {
        r2.auto_fixes = report.auto_fixes.clone();
        // los avisos de composición del autor ya no valen: se recalcularon sobre la spec compuesta
        r2.warnings.extend(
            report
                .warnings
                .iter()
                .filter(|w| {
                    !matches!(
                        w.code.as_str(),
                        "hero_too_small"
                            | "empty_quadrant"
                            | "composition_repeats"
                            | "template_mismatch"
                    )
                })
                .cloned(),
        );
        (composed, r2)
    } else {
        notes.clear();
        let why = r2
            .errors
            .first()
            .map_or_else(String::new, |e| format!("[{}] {}", e.code, e.path));
        report.warnings.push(issue(
            "composition_skipped",
            "/composition",
            format!("la composición automática no validó ({why}); se conserva la spec del autor"),
            Some("revisa plantilla, slots y props"),
        ));
        (spec, report)
    };
    let (_, warnings) = comp::check(&spec, previous, tokens, AssetCatalog::embedded(), wf, hf);
    // el aviso de variedad solo existe con la escena anterior: se añade aquí
    for w in warnings
        .into_iter()
        .filter(|w| w.code == "composition_repeats")
    {
        report.warnings.push(w);
    }
    (spec, report, notes)
}

/// Compone de forma determinista lo dibujable que sigue faltando (tras el reintento puntual o al agotar
/// intentos) y deja una nota por cada cambio. Si la spec compuesta no valida se conserva la anterior.
fn impose_coverage(
    spec: SceneSpec,
    report: ValidationReport,
    brief: &SceneBrief,
    direction: &SceneDirection,
    style: &StyleConfig,
    notes: &mut Vec<ValidationIssue>,
) -> (SceneSpec, ValidationReport) {
    let missing = missing_drawables(brief, Some(direction), &spec);
    if missing.is_empty() {
        return (spec, report);
    }
    let mut v = json!(spec);
    let added = impose_missing_props(&mut v, &missing);
    match check_spec(&v, style) {
        Ok((spec2, report2)) => {
            notes.extend(added);
            (spec2, report2)
        }
        Err(_) => {
            notes.extend(added.into_iter().filter(|n| n.code == "coverage_dropped"));
            (spec, report)
        }
    }
}

fn accept_spec(
    w: &mut Work,
    spec: SceneSpec,
    mut report: ValidationReport,
    notes: Vec<ValidationIssue>,
) {
    report.warnings.extend(notes);
    w.spec = Some(spec);
    w.report = report;
    w.issues.clear();
    w.last_json = None;
    w.need_llm = false;
    w.need_capture = true;
}

/// Lugar del que viene el plano `w`: todos los anteriores del video y la memoria de la historia.
fn story_for(p: &Project, w: &Work, brief: &SceneBrief) -> Story {
    let previous = p
        .beats
        .iter()
        .enumerate()
        .take(w.idx + 1)
        .flat_map(|(i, beat)| {
            let second = beat.active_split().filter(|_| i < w.idx || w.after);
            let first = (i < w.idx || w.after).then_some((false, beat.escena.as_ref()));
            let second = second
                .filter(|_| i < w.idx)
                .map(|(split, _)| (true, split.scene_after.as_ref()));
            first.into_iter().chain(second).map(move |(after, scene)| {
                (
                    shot_beat(beat, after).texto_narracion,
                    // El fondo neutro no es un lugar de la historia.
                    scene
                        .and_then(|s| s.spec.bg.scene.as_deref())
                        .filter(|id| !id.starts_with("neutro-")),
                )
            })
        });
    // El lugar que propone el modelo no basta: solo valen la voz y la idea.
    let mut story = Story::new(None, previous, !informative(p));
    story.memory = backdrop::idea_places(&p.prompt_inicial);
    // Sin lugar dicho, el que deja claro el conjunto de lo que se cuenta.
    if story.memory.is_empty() {
        let told: Vec<&str> = std::iter::once(p.prompt_inicial.as_str())
            .chain(p.beats.iter().map(|b| b.texto_narracion.as_str()))
            .collect();
        story.memory = ferimenty_playbook::objects::natural_place(&told)
            .map(str::to_owned)
            .into_iter()
            .collect();
    }
    story
}

/// Categorías de cosas que viven bajo techo.
const INDOOR: [&str; 5] = [
    "casa",
    "cocina_y_aseo",
    "escuela",
    "herramientas",
    "juguetes",
];

/// El fondo cuando la historia no confirmó ninguno: el lugar natural de lo que se ve; si no, el que
/// propuso el director (nunca uno que exige evidencia); si no, un cuarto liso para cosas de casa y un
/// horizonte para el resto.
fn unknown_place(
    spec: &SceneSpec,
    brief: &SceneBrief,
    proposed: Option<&str>,
    informative: bool,
) -> String {
    use ferimenty_playbook::objects;
    let sheets = || spec.props.iter().filter_map(|p| objects::sheet(&p.id));
    let known = |id: &str| AssetCatalog::embedded().backdrops.contains_key(id);
    if let Some(natural) = sheets()
        .filter_map(|s| s.lugar_natural.as_deref())
        .find(|id| known(id) && !backdrop::needs_evidence(id))
    {
        return natural.to_owned();
    }
    let proposed = proposed
        .filter(|_| !informative)
        .map(|place| ferimenty_playbook::fidelity::resolve_element(place, brief))
        .filter(|r| r.kind.as_deref() == Some("bg"))
        .and_then(|r| r.id)
        .filter(|id| known(id) && !backdrop::needs_evidence(id));
    if let Some(id) = proposed {
        return id;
    }
    let indoors =
        sheets().next().is_some() && sheets().all(|s| INDOOR.contains(&s.categoria.as_str()));
    if indoors {
        "neutro-interior".into()
    } else {
        "neutro-exterior".into()
    }
}

/// Avisa de los actores sin dibujo propio, que se muestran con la figura neutra.
fn report_generic_beings(report: &mut ValidationReport, spec: &SceneSpec, brief: &SceneBrief) {
    for member in &spec.cast {
        if member.look.and_then(|l| l.species) != Some(ferimenty_domain::Species::Creature) {
            continue;
        }
        let name = brief
            .cast
            .iter()
            .find(|c| c.symbol_id == member.id)
            .map_or(member.id.as_str(), |c| c.name.as_str());
        report.warnings.push(issue(
            "species_generic",
            "/cast",
            format!(
                "Todavía no hay un dibujo propio para «{name}»: se muestra como una criatura neutra"
            ),
            None,
        ));
    }
}

/// Spec de la escena anterior del video (la última que se vio antes de este plano).
fn previous_spec(p: &Project, w: &Work) -> Option<SceneSpec> {
    let prev_beat = |i: usize| -> Option<SceneSpec> {
        let b = p.beats.get(i)?;
        b.active_split()
            .and_then(|(split, _)| split.scene_after.as_ref())
            .or(b.escena.as_ref())
            .map(|s| s.spec.clone())
    };
    if w.after {
        return p.beats.get(w.idx)?.escena.as_ref().map(|s| s.spec.clone());
    }
    w.idx.checked_sub(1).and_then(prev_beat)
}

/// Etapa 1 (dirección) y etapa 2 (spec) con el mismo modelo, dentro de la misma carga.
async fn author_two_stage(
    ctx: &Ctx,
    p: &Project,
    tokens: &StyleTokens,
    w: &mut Work,
) -> Result<TwoStage, FerimentyError> {
    let inner = &ctx.inner;
    let beat = w.shot_beat(&p.beats[w.idx]);
    let style = &p.ajustes.estilo;
    let shot = w.shot_kind(&p.beats[w.idx]);
    let base = brief_for(p, &beat, shot, tokens, &[]);
    let system = system_prompt("autor_escena_dos_etapas");
    // El perfil fake acepta escenas históricas sin el reparto mínimo (igual que `single`).
    let allow_legacy = inner.d.llm.describe().adapter == "fake";
    // Mejor spec válida que aún no refleja del todo la dirección (se acepta al agotar intentos).
    let mut best: Option<(SceneSpec, ValidationReport, Vec<ValidationIssue>)> = None;
    loop {
        if w.direction.as_ref().is_none_or(|d| d.title.is_none()) {
            match direct(ctx, p, &beat, shot, tokens, w, &base.hash).await? {
                Some(direction) => {
                    w.direction = Some(direction);
                    w.direction_feedback.clear();
                }
                None => {
                    let reason = w
                        .direction_feedback
                        .iter()
                        .map(|i| format!("[{}] {}", i.code, i.path))
                        .collect::<Vec<_>>()
                        .join("; ");
                    ctx.warn(
                        Stage::Scenes,
                        "direction_degraded",
                        &format!(
                            "La dirección de {} no fue válida ({reason}); la escena sigue en un solo paso.",
                            beat.id
                        ),
                    )
                    .await;
                    w.direction = None;
                    w.last_json = None;
                    return Ok(TwoStage::Degraded);
                }
            }
            w.spec_failures = 0;
        }
        let direction = w.direction.clone().expect("etapa 1 deja una dirección");
        if ctx.cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if w.attempts >= inner.cfg.scene_max_attempts {
            if let Some((spec, report, mut notes)) = best.take() {
                let previous = previous_spec(p, w);
                let (spec, report) =
                    impose_coverage(spec, report, &base, &direction, style, &mut notes);
                let (spec, report, extra) = compose_final(
                    spec,
                    report,
                    style,
                    tokens,
                    (&base, &direction),
                    (previous.as_ref(), &story_for(p, w, &base)),
                );
                accept_spec(w, spec, report, notes.into_iter().chain(extra).collect());
                return Ok(TwoStage::Done);
            }
            let reason = w
                .issues
                .iter()
                .map(|i| format!("[{}] {}", i.code, i.path))
                .collect::<Vec<_>>()
                .join("; ");
            let dir = w.direction.clone();
            do_fallback(inner, w, &beat, style);
            illustrate_fallback(p, tokens, w, &beat, dir);
            w.fallback = true;
            ctx.emit(EventKind::SceneFallback {
                beat_id: beat.id.clone(),
                reason: if reason.is_empty() {
                    "intentos agotados".into()
                } else {
                    reason
                },
            })
            .await;
            return Ok(TwoStage::Done);
        }
        let brief = brief_for(p, &beat, shot, tokens, &w.prior);
        let role = if w.last_json.is_some() {
            LlmRole::SceneFixer
        } else {
            LlmRole::SceneAuthor
        };
        let user = format!(
            "{}{}",
            render_author_input(&brief, &direction),
            author_feedback(w)
        );
        let resp = inner
            .chat(
                &ctx.cancel,
                Generation::fast(role, 2048, 0.3),
                &system,
                user,
            )
            .await?;
        w.attempts += 1;
        let parsed = if resp.truncated {
            Err("la respuesta se cortó por el tope de tokens".to_string())
        } else {
            extract_json(&resp.content, "autor de escena")
                .map_err(|e| e.to_string())
                .map(|v| match v.get("spec") {
                    Some(spec) if spec.is_object() => spec.clone(),
                    _ => v,
                })
        };
        let mut v = match parsed {
            Ok(v) => v,
            Err(msg) => {
                w.issues = vec![issue(
                    "schema",
                    "",
                    msg,
                    Some("responde solo con el objeto JSON de la spec"),
                )];
                w.last_json = None;
                w.spec_failures += 1;
                continue;
            }
        };
        normalize_identity(&mut v, &beat, style);
        v["scene_id"] = json!(w.shot_id(&beat));
        let imposed = prepare_directed_spec(&mut v, &brief, &direction);
        // Campos que el beat ya decide: fase y duración se imponen, no se piden al modelo.
        v["phase"] = json!(brief.beat.phase);
        v["est_duration"] = json!(brief.beat.est_duration);
        // El tono por fase sigue disponible en presets sin paleta narrativa.
        if tokens.scene_bg.is_empty()
            && let Some(token) = &brief.style.phase_background
        {
            v["bg"]["token"] = json!(token);
        }
        // Cámara por la intención de la escena (plano) y variada respecto de la anterior; si el
        // movimiento no pasa la validación (zona segura), se conserva el del autor.
        let previous = previous_spec(p, w);
        let mut with_camera = v.clone();
        impose_camera(&mut with_camera, &direction, previous.as_ref());
        if check_spec(&with_camera, style).is_ok() {
            v = with_camera;
        }
        match check_spec(&v, style) {
            Ok((spec, report)) => {
                // El autofix puede reasignar slots inválidos y dejar dos elementos en uno.
                let (spec, report) = {
                    let before = json!(spec);
                    let mut moved = before.clone();
                    resolve_slot_collisions(&mut moved, &brief);
                    if moved == before {
                        (spec, report)
                    } else {
                        check_spec(&moved, style).unwrap_or((spec, report))
                    }
                };
                let template = AssetCatalog::embedded().template(spec.template);
                let mut found = check_spec_against_direction(&brief, &direction, &spec);
                let visual = check_visual(&brief, &direction, &spec, previous.as_ref());
                // La cobertura (contrato v13) la gobierna `missing_drawables`: un reintento puntual y,
                // si sigue faltando, composición determinista; ya no es un error que repita la spec.
                found.extend(
                    visual
                        .errors
                        .into_iter()
                        .filter(|e| e.code != "low_coverage"),
                );
                let mut notes: Vec<ValidationIssue> =
                    imposed.into_iter().chain(visual.warnings).collect();
                let (spec, report) = if found.is_empty() {
                    let missing = missing_drawables(&brief, Some(&direction), &spec);
                    // Solo lo que pidió el director justifica otra llamada al modelo; los sustantivos
                    // de la narración se componen directamente (cuesta microsegundos, no 25 s).
                    if missing.iter().any(|m| m.origin == "accion")
                        && !w.coverage_retried
                        && w.attempts < inner.cfg.scene_max_attempts
                    {
                        w.coverage_retried = true;
                        found.push(issue(
                            "coverage_missing",
                            "/props",
                            coverage_hint(&missing),
                            Some("añade esos props en slots libres y copia el resto idéntico"),
                        ));
                        (spec, report)
                    } else {
                        impose_coverage(spec, report, &brief, &direction, style, &mut notes)
                    }
                } else {
                    (spec, report)
                };
                if !allow_legacy && spec.cast.len() < template.cast_min {
                    found.insert(
                        0,
                        issue(
                            "missing_cast",
                            "/cast",
                            format!(
                                "{} requiere al menos {} personajes",
                                template.id, template.cast_min
                            ),
                            Some("elige el reparto de la dirección o una plantilla que admita una escena sin personajes"),
                        ),
                    );
                }
                if found.is_empty() {
                    let (spec, report, extra) = compose_final(
                        spec,
                        report,
                        style,
                        tokens,
                        (&brief, &direction),
                        (previous.as_ref(), &story_for(p, w, &brief)),
                    );
                    accept_spec(w, spec, report, notes.into_iter().chain(extra).collect());
                    return Ok(TwoStage::Done);
                }
                if !found.iter().any(|i| i.code == "missing_cast") {
                    best = Some((
                        spec.clone(),
                        report,
                        notes
                            .into_iter()
                            .chain(
                                found
                                    .iter()
                                    .filter(|i| i.code != "coverage_missing")
                                    .cloned(),
                            )
                            .collect(),
                    ));
                }
                w.issues = found;
                w.last_json = Some(json!(spec));
            }
            Err((issues, current)) => {
                w.issues = issues;
                w.last_json = Some(current);
            }
        }
        w.spec_failures += 1;
        if w.spec_failures >= 2
            && !w.fixed_direction
            && w.direction_reruns < 1
            && direction_is_origin(&w.issues)
            && w.attempts < inner.cfg.scene_max_attempts
        {
            w.direction_feedback = std::mem::take(&mut w.issues);
            w.direction_reruns += 1;
            w.direction = None;
            best = None;
        }
    }
}

/// Validación previa de `ApplySpec` (para devolver 400 antes de lanzar el job).
pub(crate) fn precheck_apply(
    spec: &Value,
    beat: &Beat,
    style: &StyleConfig,
) -> Result<(), FerimentyError> {
    let mut v = spec.clone();
    normalize_identity(&mut v, beat, style);
    check_spec(&v, style)
        .map(|_| ())
        .map_err(|(i, _)| validation(i))
}

// ---------------------------------------------------------------- etapa

fn scene_state(
    w: &Work,
    spec: &SceneSpec,
    png: Option<PngArtifact>,
    estado: SceneStatus,
    informe: Option<ValidationReport>,
) -> SceneState {
    SceneState {
        spec: spec.clone(),
        direction: w.direction.clone(),
        spec_hash: spec_hash(spec),
        origen: w.origin,
        intentos: w.attempts,
        estado,
        informe,
        historial: w.history_for(&spec_hash(spec), png.as_ref()),
        png,
    }
}

/// `reason`: motivo con el que se archiva la escena que reemplaza una regeneración puntual.
pub(crate) async fn run(
    ctx: &Ctx,
    p: &mut Project,
    only: Option<(BeatId, RegenMode)>,
    reason: Option<&str>,
) -> Result<Outcome, FerimentyError> {
    let inner = &ctx.inner;
    if p.beats.is_empty() {
        return Err(validation(vec![issue(
            "no_beats",
            "/beats",
            "el proyecto no tiene beats",
            None,
        )]));
    }
    let style = p.ajustes.estilo.clone();
    let tokens = tokens_for(&style)?;
    let single = only.is_some();

    // ---- preparar el trabajo
    let mut works: Vec<Work> = Vec::new();
    let mut skipped = 0u32;
    match &only {
        None => {
            for (i, b) in p.beats.iter().enumerate() {
                let second = b.active_split();
                let slots = std::iter::once((false, b.escena.as_ref()))
                    .chain(second.map(|(split, _)| (true, split.scene_after.as_ref())));
                for (after, scene) in slots {
                    let mut w = Work::new(i, after);
                    w.history = scene.map(|s| s.historial.clone()).unwrap_or_default();
                    match scene {
                        Some(sc)
                            if sc.png.is_some()
                                && !scene_png_is_stale(sc, &p.ajustes, COMPILER_VERSION) =>
                        {
                            skipped += 1;
                            continue;
                        }
                        Some(sc)
                            if !matches!(
                                sc.estado,
                                SceneStatus::Pendiente | SceneStatus::Fallida
                            ) =>
                        {
                            w.spec = Some(sc.spec.clone());
                            w.direction = sc.direction.clone();
                            w.origin = sc.origen;
                            w.attempts = sc.intentos;
                            w.fallback = sc.estado == SceneStatus::Respaldo;
                            w.report = sc.informe.clone().unwrap_or_default();
                            w.need_capture = true;
                        }
                        _ => w.need_llm = true,
                    }
                    works.push(w);
                }
            }
        }
        Some((id, mode)) => {
            let i = p
                .beats
                .iter()
                .position(|b| &b.id == id)
                .ok_or_else(|| FerimentyError::NotFound(format!("beat {id}")))?;
            let mut w = Work::new(i, false);
            // La escena que se reemplaza se archiva (nunca se pierde); una escena aún sin spec no.
            if let Some(prev) = p.beats[i].escena.as_ref() {
                w.history = prev.historial.clone();
                let n = prev.next_revision();
                let motivo = reason.unwrap_or(match mode {
                    RegenMode::Llm => "regenerada",
                    RegenMode::Template => "plantilla",
                    RegenMode::ApplySpec(_) => "spec_manual",
                    RegenMode::ApplyDirection(_) => "prompt_editado",
                });
                w.snapshot = Some(prev.to_revision(n, motivo, inner.d.clock.now()));
            }
            match mode {
                RegenMode::Llm => {
                    w.need_llm = true;
                    w.prior = prior_findings(w.scene_slot(&mut p.beats[i]).as_ref());
                    w.user_action = p.beats[i]
                        .escena
                        .as_ref()
                        .and_then(|s| s.direction.as_ref())
                        .and_then(|d| d.visual_action.clone())
                        .filter(|va| va.source == ActionSource::User);
                }
                RegenMode::ApplyDirection(direction) => {
                    w.need_llm = true;
                    w.fixed_direction = true;
                    w.direction = Some((**direction).clone());
                    w.prior = prior_findings(w.scene_slot(&mut p.beats[i]).as_ref());
                }
                RegenMode::Template => {
                    do_fallback(inner, &mut w, &p.beats[i], &style);
                    if let Some(spec) = &mut w.spec {
                        let (named, anyone) = people_in_story(p, None);
                        let mut staffed = spec.clone();
                        // La plantilla no conoce la historia: quien la protagoniza entra aquí,
                        // y sin nadie en ella no queda ninguna figura.
                        super::scene_ensemble::cast_people(
                            &mut staffed,
                            &named,
                            anyone,
                            None,
                            &|name| super::scene_look::for_name(p, name),
                        );
                        if validate_spec(&json!(staffed), &style).ok {
                            *spec = staffed;
                        }
                    }
                    let brief = brief_for(p, &p.beats[i], ShotKind::Single, &tokens, &[]);
                    if let Some(spec) = &mut w.spec {
                        spec.hide_labels = hides_labels(spec, &brief, None, !informative(p));
                    }
                }
                RegenMode::ApplySpec(v) => {
                    let mut v = v.clone();
                    normalize_identity(&mut v, &p.beats[i], &style);
                    // Una edición del reparto conserva únicamente el fondo ya validado
                    // por el proyecto. Nunca se incorpora un PNG enviado por el editor.
                    if let Some(prev) = p.beats[i].escena.as_ref()
                        && prev.spec.style_ref == style.preset
                        && prev.spec.aspect == style.aspecto
                        && let Some(place) = prev.spec.bg.scene.as_deref()
                        && v.pointer("/bg/scene").and_then(Value::as_str) == Some(place)
                    {
                        if let Some(png) = &prev.spec.bg.local_png {
                            v["bg"]["local_png"] = json!(png);
                        }
                        if let Some(help) = &prev.spec.bg.assistance
                            && v.get("art").is_some_and(|art| !art.is_null())
                        {
                            v["bg"]["assistance"] = json!(help);
                        }
                    }
                    match check_spec(&v, &style) {
                        Ok((spec, report)) => {
                            w.spec = Some(spec);
                            w.report = report;
                            w.origin = SceneOrigin::Manual;
                            w.need_capture = true;
                        }
                        Err((issues, _)) => return Err(validation(issues)),
                    }
                }
            }
            if matches!(mode, RegenMode::Template) {
                // Plantilla pedida por el usuario: no es un "respaldo" por fallo del LLM.
                w.fallback = false;
            }
            works.push(w);
        }
    }

    let mut steps = Steps {
        step: 0,
        total: works
            .iter()
            .map(|w| u32::from(w.need_llm) + u32::from(w.need_capture || w.need_llm))
            .sum(),
    };
    let mut canceled = false;
    let mut backgrounds = diffusion::Backgrounds::default();
    let mut round = 0u32;
    loop {
        if llm_phase(ctx, p, &tokens, &mut works, &mut steps).await? {
            canceled = true;
            break;
        }
        if backgrounds.apply(ctx, p, &mut works, &mut steps).await?
            || capture_phase(ctx, p, &tokens, &mut works, &mut steps, round).await?
        {
            canceled = true;
            break;
        }
        if works.iter().any(|w| w.need_llm) {
            round += 1;
            continue;
        }
        break;
    }
    if canceled {
        return Ok(Outcome::canceled());
    }
    let llm_beats = works
        .iter()
        .filter(|w| w.origin == SceneOrigin::Llm || w.fallback)
        .count();
    let first_try = works
        .iter()
        .filter(|w| w.origin == SceneOrigin::Llm && !w.fallback && w.attempts <= 1)
        .count();
    let fallbacks = works.iter().filter(|w| w.fallback).count();
    // Variedad y continuidad entre escenas consecutivas (contrato v13): solo avisa; la variedad de plano
    // ya la impone `compose` escena a escena.
    {
        let mut ordered: Vec<&Work> = works.iter().filter(|w| w.spec.is_some()).collect();
        ordered.sort_by_key(|w| (w.idx, w.after));
        let specs: Vec<&SceneSpec> = ordered.iter().filter_map(|w| w.spec.as_ref()).collect();
        let found = ferimenty_scene::continuity::check_sequence(&specs, &[]);
        if !found.is_empty() {
            let resumen = found
                .iter()
                .take(4)
                .map(|f| format!("{} ({})", f.code, f.path))
                .collect::<Vec<_>>()
                .join("; ");
            ctx.warn(
                Stage::Scenes,
                "sequence_variety",
                &format!(
                    "{} aviso(s) de variedad entre escenas: {resumen}",
                    found.len()
                ),
            )
            .await;
        }
    }
    if !single || (p.estado == PipelineState::AudioListo && crate::edit_svc::scenes_ready(p)) {
        ctx.change_state(p, PipelineState::ImagenesListas).await?;
        inner
            .save_work(p, |ours, fresh| fresh.estado = ours.estado)
            .await?;
    }
    Ok(Outcome::done(json!({
        "scenes": works.len() as u32 + skipped,
        "skipped": skipped,
        "fallbacks": fallbacks,
        "scene_first_try_rate": if llm_beats == 0 { Value::Null } else { json!(first_try as f32 / llm_beats as f32) },
    })))
}

/// Reaplica sobre el proyecto recargado las escenas que este trabajo acaba de producir. Si mientras tanto
/// cambió la narración, manda la edición.
fn keep_scenes(ours: &Project, fresh: &mut Project, indexes: &[usize]) {
    for &i in indexes {
        let (from, to) = (&ours.beats[i], &mut fresh.beats[i]);
        if from.texto_narracion == to.texto_narracion {
            to.escena.clone_from(&from.escena);
            to.visual_split.clone_from(&from.visual_split);
        }
    }
}

/// Fase LLM: toma la puerta `llm`, autora/corrige las specs pendientes y descarga el modelo.
async fn llm_phase(
    ctx: &Ctx,
    p: &mut Project,
    tokens: &StyleTokens,
    works: &mut [Work],
    steps: &mut Steps,
) -> Result<bool, FerimentyError> {
    if !works.iter().any(|w| w.need_llm) {
        return Ok(false);
    }
    let inner = &ctx.inner;
    let guard = inner.gate(tags::LLM).await?;
    let r = llm_loop(ctx, p, tokens, works, steps).await;
    inner.unload_llm().await?;
    drop(guard);
    match r {
        Err(FerimentyError::Cancelled) => Ok(true),
        other => other,
    }
}

fn refresh_camera_report(
    report: &mut ValidationReport,
    checked: ValidationReport,
    scene: &SceneSpec,
) {
    let obsolete = |code: &str| {
        matches!(
            code,
            "hero_too_small" | "empty_quadrant" | "composition_repeats"
        )
    };
    report.warnings.retain(|w| {
        !(obsolete(&w.code) || (w.code == "composition_imposed" && w.path == "/composition"))
    });
    report
        .warnings
        .extend(checked.warnings.into_iter().filter(|w| obsolete(&w.code)));
    if let Some(c) = &scene.composition {
        report.warnings.push(issue(
            "composition_imposed",
            "/composition",
            format!(
                "plano {:?}, anclaje {:?}, suelo {}, cámara {:?} de intensidad {}",
                c.shot, c.anchor, c.floor, scene.camera.movement, scene.camera.amount
            ),
            None,
        ));
    }
    report.metrics = checked.metrics;
}

/// Última escritura del fondo de un plano: resuelve lo que propusieron el autor, la puesta en
/// escena y el dibujante, y deja el informe y la dirección automática de acuerdo con el resultado.
fn settle_backdrop(
    spec: &mut SceneSpec,
    report: &mut ValidationReport,
    mut direction: Option<&mut SceneDirection>,
    (story, brief): (&Story, &SceneBrief),
    (style, tokens, previous): (&StyleConfig, &StyleTokens, &[&SceneSpec]),
    (locked, may_add): (bool, bool),
) {
    let found = if locked {
        backdrop::Place {
            id: spec.bg.scene.clone(),
            reason: "lo decidió el usuario",
        }
    } else {
        backdrop::resolve(
            story,
            &brief.beat.narration,
            direction.as_deref(),
            spec.bg.scene.as_deref(),
        )
    };
    let mut reason = found.reason.to_string();
    // Un lugar que la voz nombra y el catálogo dibuja no se queda en color liso.
    let named =
        found.reason == backdrop::NAMED && spec.resolution.is_none() && !tokens.scene_bg.is_empty();
    let changed = found.id != spec.bg.scene && (spec.bg.scene.is_some() || may_add || named);
    if changed {
        let mut candidate = spec.clone();
        candidate.bg.scene.clone_from(&found.id);
        candidate.bg.local_png = None;
        // El suelo dibujado sustituye al fondo cuando no lo hay.
        if let Some(composition) = &mut candidate.composition
            && composition.staging.is_none()
            && composition.shot != ferimenty_domain::ShotScale::PrimerPlano
        {
            composition.floor = candidate.bg.scene.is_none();
        }
        if !tokens.scene_bg.is_empty() {
            let same = previous
                .iter()
                .rev()
                .find(|s| s.bg.scene == candidate.bg.scene)
                .copied();
            apply_backdrop_color(&mut candidate, tokens, brief, same);
        }
        let checked = validate_spec(&json!(candidate), style);
        if checked.ok {
            report.metrics = checked.metrics;
            *spec = candidate;
        } else {
            reason = "el cambio de fondo no validó y se conserva el anterior".into();
        }
    }
    // Entre tomas del mismo lugar el color del fondo no cambia; sin fondo, es uno en todo el video.
    let same = if spec.bg.scene.is_some() {
        previous.iter().rev().find(|s| s.bg.scene == spec.bg.scene)
    } else {
        previous.iter().find(|s| s.bg.scene.is_none())
    };
    if !locked
        && let Some(same) = same
        && same.bg.token != spec.bg.token
    {
        let mut candidate = spec.clone();
        candidate.bg.token.clone_from(&same.bg.token);
        let checked = validate_spec(&json!(candidate), style);
        if checked.ok {
            report.metrics = checked.metrics;
            *spec = candidate;
        }
    }
    let noted = report.warnings.len();
    report
        .warnings
        .retain(|w| !(w.code == "visual_imposed" && w.path == "/bg/scene"));
    let noted = noted != report.warnings.len();
    let departed = found.reason == backdrop::UNKNOWN_DESTINATION;
    if changed || noted || departed || spec.bg.scene.is_some() {
        let what = spec.bg.scene.as_ref().map_or_else(
            || "Plano sin fondo".to_string(),
            |id| format!("Fondo «{id}»"),
        );
        report.warnings.push(issue(
            "visual_imposed",
            "/bg/scene",
            format!("{what}: {reason}"),
            None,
        ));
    }
    if !locked
        && let Some(direction) = direction.as_mut()
        && !backdrop::deliberate(Some(direction))
        && let Some(action) = &mut direction.visual_action
        && action.place != spec.bg.scene
    {
        let drawable = |text: &str| {
            ferimenty_playbook::fidelity::resolve_element(text, brief)
                .kind
                .as_deref()
                == Some("bg")
        };
        // Un lugar libre que el catálogo no dibuja se conserva si no hay fondo que lo contradiga.
        if spec.bg.scene.is_some() || action.place.as_deref().is_some_and(drawable) {
            action.place.clone_from(&spec.bg.scene);
            action.resolved.retain(|r| r.kind.as_deref() != Some("bg"));
            if let Some(id) = &spec.bg.scene {
                action
                    .resolved
                    .push(ferimenty_playbook::fidelity::resolve_element(id, brief));
            }
            direction.action = action_prompt(action).chars().take(160).collect();
        }
    }
}

async fn llm_loop(
    ctx: &Ctx,
    p: &mut Project,
    tokens: &StyleTokens,
    works: &mut [Work],
    steps: &mut Steps,
) -> Result<bool, FerimentyError> {
    for w in works.iter_mut().filter(|w| w.need_llm) {
        // Los reintentos terminan antes de pasar al plano siguiente: este hereda su lugar.
        loop {
            if ctx.cancelled() {
                return Ok(true);
            }
            let bid = p.beats[w.idx].id.clone();
            let verb = if w.last_json.is_some() {
                "corrigiendo"
            } else {
                "escribiendo"
            };
            let what = if w.fixed_direction {
                "la spec con la dirección editada"
            } else if p.ajustes.scene_authoring == SceneAuthoring::TwoStage {
                "la dirección y la spec en dos etapas"
            } else {
                "la spec"
            };
            steps
                .next(ctx, format!("escena {bid}: {verb} {what} con el LLM"), &bid)
                .await;
            crate::llm_trace::with_trace_scope(bid.to_string(), author(ctx, p, tokens, w)).await?;
            // Se guarda la spec ya aceptada: si se cancela, no se pierde.
            let mut spec = w.spec.take().expect("author deja una spec");
            let beat = w.shot_beat(&p.beats[w.idx]);
            let mut brief = brief_for(p, &beat, w.shot_kind(&p.beats[w.idx]), tokens, &[]);
            // El motor no ve la narración: una acción sin cita literal no se guarda.
            if let Some(action) = w
                .direction
                .as_mut()
                .and_then(|d| d.visual_action.as_mut())
                .filter(|a| a.source == ActionSource::Model)
            {
                action
                    .acciones
                    .retain(|a| super::scene_check::cited(&a.cita, &brief.beat.narration));
            }
            // Si la voz calla el sujeto y cuenta algo sufrido, se mueve lo que recibió la acción.
            let patient = (!w.fixed_direction && w.user_action.is_none() && spanish(p))
                .then(|| affected(p, w, &brief.beat.narration))
                .flatten();
            if let Some(patient) = &patient
                && let Some(direction) = w.direction.as_mut()
                && let Some(action) = direction
                    .visual_action
                    .as_mut()
                    .filter(|a| a.source == ActionSource::Model)
            {
                use ferimenty_domain::SubjectKind;
                action.subject.clone_from(&patient.noun);
                action.subject_kind = Some(if patient.person {
                    SubjectKind::Persona
                } else {
                    SubjectKind::Cosa
                });
                if !patient.person {
                    direction.cast.clear();
                }
            }
            // A quien la frase nombra se le ve: el mecanismo dibujado no lo sustituye.
            let mechanism = brief.cast.is_empty()
                && ferimenty_playbook::protagonist::people_named(
                    &[beat.texto_narracion.as_str()],
                    &[],
                    &[],
                )
                .is_empty()
                && !w.fixed_direction
                && w.user_action.is_none()
                && w.direction.as_ref().is_none_or(|d| {
                    d.user_note.is_none() && d.data_point.is_none() && d.cast.is_empty()
                });
            let mut mechanism_applied = false;
            if mechanism
                && let Some(fragment) = super::scene_mechanism::closure_illustration(
                    &beat.texto_narracion,
                    &p.beats[w.idx].texto_narracion,
                )
            {
                let mut composed = spec.clone();
                composed.template = ferimenty_domain::Template::PropFocus;
                composed.cast.clear();
                composed.marks.clear();
                composed.panels.clear();
                composed.figures = None;
                composed.chip = None;
                composed.bg.scene = None;
                if let Some(neutral) = tokens.scene_bg.get("neutral") {
                    composed.bg.token.clone_from(neutral);
                }
                composed.framing = None;
                composed.camera.movement = ferimenty_domain::CameraMove::None;
                composed.camera.anchor = ferimenty_domain::CameraAnchor::Center;
                composed.motion = None;
                composed.composition = Some(ferimenty_domain::Composition {
                    shot: ferimenty_domain::ShotScale::PrimerPlano,
                    anchor: ferimenty_domain::Anchor::Center,
                    floor: false,
                    staging: None,
                    rider_look: None,
                    note_number: None,
                });
                composed.fragment = Some(fragment);
                composed.props = vec![ferimenty_domain::PropRef {
                    id: ferimenty_scene::DRAWN_PROP_ID.into(),
                    slot: "center".into(),
                    tint: None,
                    count: None,
                    size: None,
                    faces: None,
                }];
                composed.hero = "props.0".into();
                let report = validate_spec(&json!(composed), &p.ajustes.estilo);
                if report.ok {
                    spec = composed;
                    w.report = report;
                    mechanism_applied = true;
                }
            }
            let authored = w.direction.as_ref().and_then(|d| d.visual_action.as_ref());
            if authored.is_none_or(|a| a.source == ActionSource::Model)
                && w.direction.as_ref().is_none_or(|d| d.data_point.is_none())
            {
                spec.title.accent_word = None;
            }
            // Quién está en la toma se decide antes de ponerla en escena.
            if !mechanism_applied && w.follows_story(&spec) {
                let mut present = spec.clone();
                let mut cards = brief.clone();
                let shot = (w.idx, w.shot_kind(&p.beats[w.idx]));
                if super::story_state::apply_at(
                    &mut present,
                    &mut cards,
                    w.direction.as_ref(),
                    p,
                    shot,
                    !informative(p),
                ) && (spanish(p) || present.cast.len() >= spec.cast.len())
                {
                    let checked = validate_spec(&json!(present), &p.ajustes.estilo);
                    if checked.ok {
                        w.report.metrics = checked.metrics;
                        w.report
                            .auto_fixes
                            .push("Reparto ajustado a quién está presente".into());
                        spec = present;
                        brief = cards;
                    }
                } else {
                    brief = cards;
                }
            }
            if !w.fixed_direction
                && w.user_action.is_none()
                && let Some(direction) = &mut w.direction
            {
                let history = super::story_state::history(p, w.idx, w.after);
                let said: Vec<&str> = [brief.beat.narration.as_str(), p.prompt_inicial.as_str()]
                    .into_iter()
                    .chain(history.iter().map(String::as_str))
                    .collect();
                super::scene_staging::repair_terms(direction, &brief, &said);
            }
            let mut staged = spec.clone();
            if !mechanism_applied
                && super::scene_staging::apply(&mut staged, &brief, w.direction.as_ref())
            {
                let checked = validate_spec(&json!(staged), &p.ajustes.estilo);
                if checked.ok {
                    if spec.title.text != staged.title.text
                        && let Some(direction) = &mut w.direction
                    {
                        direction.title = Some(staged.title.text.clone());
                    }
                    if staged
                        .composition
                        .as_ref()
                        .is_some_and(|c| c.staging.is_some())
                    {
                        w.report.warnings.retain(|warning| {
                            !matches!(
                                warning.code.as_str(),
                                "hero_too_small"
                                    | "empty_quadrant"
                                    | "composition_imposed"
                                    | "coverage_imposed"
                            )
                        });
                    }
                    w.report.metrics = checked.metrics;
                    spec = staged;
                } else if let Some(problem) = checked.errors.first() {
                    w.report.warnings.push(issue(
                        "staging_unavailable",
                        &problem.path,
                        format!(
                            "La relación física todavía no se pudo componer: {}",
                            problem.message
                        ),
                        None,
                    ));
                }
            }
            if !mechanism_applied && w.follows_story(&spec) {
                let mut framed = spec.clone();
                let narration = brief.beat.narration.clone();
                use ferimenty_playbook::protagonist::{Lead, lead_with};
                let cues = story_cues(p, &[], "");
                // Un nombre del reparto manda aunque también sea un objeto.
                if spanish(p) && lead_with(&narration, &cues) != Lead::Person {
                    frame_thing(&mut framed, &narration, w.direction.as_mut(), cues.people);
                }
                if framed != spec {
                    let checked = validate_spec(&json!(framed), &p.ajustes.estilo);
                    if checked.ok {
                        w.report.metrics = checked.metrics;
                        spec = framed;
                    }
                }
            }
            if !mechanism_applied && w.follows_story(&spec) {
                let history = super::story_state::history(p, w.idx, w.after);
                let earlier: Vec<&str> = std::iter::once(p.prompt_inicial.as_str())
                    .chain(history.iter().map(String::as_str))
                    .collect();
                let subject = w
                    .direction
                    .as_ref()
                    .and_then(|d| d.visual_action.as_ref())
                    .map_or("", |a| a.subject.as_str());
                if let Some(id) = shot_creature(subject, &earlier, &brief.beat.narration) {
                    let mut drawn = spec.clone();
                    draw_creature(&mut drawn, id, &brief.beat.narration);
                    let checked = validate_spec(&json!(drawn), &p.ajustes.estilo);
                    if checked.ok {
                        w.report.metrics = checked.metrics;
                        spec = drawn;
                    }
                }
            }
            let authored_spec = spec.clone();
            let warnings_before = w.report.warnings.len();
            super::scene_drawing::fill_gap(
                ctx,
                &brief,
                &p.ajustes.estilo,
                tokens,
                w.direction.as_ref(),
                &mut spec,
                &mut w.report,
            )
            .await?;
            // Un hallazgo bloqueante de la guardia (sujeto ausente, diminuto o cuadro vacío) provoca UN
            // reintento del autor con la razón exacta. Si no mejora o ya no quedan intentos, se conserva
            // el marcador honesto con su `resolution` (nunca una persona ni un icono ajeno).
            let blocking = blocking_findings(&w.report.warnings[warnings_before..]);
            if !blocking.is_empty()
                && !w.guard_retried
                && w.origin == SceneOrigin::Llm
                && !w.fallback
                && w.attempts < ctx.inner.cfg.scene_max_attempts
            {
                w.guard_retried = true;
                w.issues = blocking;
                w.last_json = Some(json!(authored_spec));
                w.need_llm = true;
                w.need_capture = false;
                w.report.warnings.truncate(warnings_before);
                continue;
            }
            let locked = w.fixed_direction
                || w.user_action.is_some()
                || w.origin == SceneOrigin::Manual
                || backdrop::deliberate(w.direction.as_ref())
                || spec.art.is_some()
                || spec.bg.assistance.is_some();
            if !locked
                && !informative(p)
                && super::scene_motifs::apply(
                    &mut spec,
                    &brief.beat.narration,
                    &p.prompt_inicial,
                    w.direction
                        .as_ref()
                        .and_then(|d| d.visual_action.as_ref())
                        .map(|a| a.subject.as_str()),
                    &p.ajustes.estilo,
                    previous_spec(p, w).as_ref(),
                )
            {
                w.report.metrics = validate_spec(&json!(spec), &p.ajustes.estilo).metrics;
                w.report
                    .auto_fixes
                    .push("Se recuperó el motivo de la narración".into());
            }
            spec.hide_labels =
                !locked && hides_labels(&spec, &brief, w.direction.as_ref(), !informative(p));
            // Un plano visto desde arriba, un mecanismo aislado o el marcador no llevan escenario.
            // Una infografía de relato sí lo conserva: sin él se pierde dónde está la historia.
            let may_add = !mechanism_applied
                && spec.resolution.is_none()
                && !tokens.scene_bg.is_empty()
                && (spec.hide_labels || ferimenty_scene::composition::is_composable(spec.template))
                && !spec.composition.as_ref().is_some_and(|c| {
                    matches!(c.staging, Some(ferimenty_domain::Staging::OnSurface { .. }))
                });
            let story = story_for(p, w, &brief);
            let previous: Vec<_> = previous_shots(p, w, usize::MAX)
                .iter()
                .map(|(scene, _)| &scene.spec)
                .collect();
            // El fondo reescribe `place`: lo que propuso el director se guarda antes. Tras marcharse sin
            // destino reconocible la propuesta no devuelve el plano a un lugar.
            let departed = matches!(story.sequence, backdrop::Sequence::Left(_))
                || backdrop::resolve(&story, &brief.beat.narration, None, None).reason
                    == backdrop::UNKNOWN_DESTINATION;
            let proposed_place = w
                .direction
                .as_ref()
                .and_then(|d| d.visual_action.as_ref())
                .filter(|a| a.source == ActionSource::Model && !departed)
                .and_then(|a| a.place.clone());
            settle_backdrop(
                &mut spec,
                &mut w.report,
                w.direction.as_mut(),
                (&story, &brief),
                (&p.ajustes.estilo, tokens, &previous),
                (locked, may_add),
            );
            super::scene_look::apply(&mut spec, p, &brief, w.direction.as_ref());
            if !locked && !mechanism_applied && spanish(p) && w.follows_story(&spec) {
                let history = super::story_state::history(p, w.idx, w.after);
                let earlier: Vec<&str> = std::iter::once(p.prompt_inicial.as_str())
                    .chain(history.iter().map(String::as_str))
                    .collect();
                let cues = story_cues(
                    p,
                    &earlier,
                    w.direction
                        .as_ref()
                        .and_then(|d| d.visual_action.as_ref())
                        .map_or("", |a| a.verb.as_str()),
                );
                let mut continued = spec.clone();
                carry_over(
                    &mut continued,
                    &previous,
                    earlier.iter().copied(),
                    &brief.beat.narration,
                    w.direction.as_mut(),
                    &cues,
                    patient.as_ref(),
                );
                if continued != spec {
                    let checked = validate_spec(&json!(continued), &p.ajustes.estilo);
                    if checked.ok {
                        w.report.metrics = checked.metrics;
                        w.report
                            .auto_fixes
                            .push("Se mantuvo el protagonista de la toma anterior".into());
                        spec = continued;
                    }
                }
            }
            if !locked && !mechanism_applied && w.follows_story(&spec) {
                let said: Vec<&str> = p.beats.iter().map(|b| b.texto_narracion.as_str()).collect();
                super::scene_ensemble::main_action(
                    w.direction.as_mut(),
                    &p.prompt_inicial,
                    &brief.beat.narration,
                    &said,
                    spanish(p),
                );
            }
            // Los objetos se leen con el protagonista ya heredado.
            if !locked {
                let others: Vec<&str> =
                    p.beats.iter().map(|b| b.texto_narracion.as_str()).collect();
                let history = super::story_state::history(p, w.idx, w.after);
                let earlier: Vec<&str> = std::iter::once(p.prompt_inicial.as_str())
                    .chain(history.iter().map(String::as_str))
                    .collect();
                let verb = w
                    .direction
                    .as_ref()
                    .and_then(|d| d.visual_action.as_ref())
                    .map_or("", |a| a.verb.as_str());
                let antecedent = ferimenty_playbook::protagonist::inherited_with(
                    earlier.iter().copied(),
                    &brief.beat.narration,
                    &story_cues(p, &earlier, verb),
                );
                let dropped = super::scene_staging::object_attributes(
                    &mut spec,
                    &brief,
                    w.direction.as_ref(),
                    &previous,
                    (&p.prompt_inicial, &others, antecedent),
                );
                if !dropped.is_empty() {
                    w.report.warnings.push(issue(
                        "object_not_said",
                        "/props",
                        format!(
                            "No se dibuja (la voz no lo dice o no hay dibujo): {}",
                            dropped.join(", ")
                        ),
                        None,
                    ));
                }
            }
            // El conjunto se junta al final, con los objetos ya leídos.
            if !locked && !mechanism_applied && w.follows_story(&spec) {
                let history = super::story_state::history(p, w.idx, w.after);
                let history: Vec<&str> = history.iter().map(String::as_str).collect();
                let mut together = spec.clone();
                let moved = previous_shots(p, w, 1).first().and_then(|(scene, _)| {
                    let action = scene.direction.as_ref()?.visual_action.as_ref()?;
                    action.movement
                });
                let now = w
                    .direction
                    .as_ref()
                    .and_then(|d| d.visual_action.as_ref())
                    .and_then(|a| a.movement);
                super::scene_ensemble::apply(
                    &mut together,
                    &previous,
                    &history,
                    &brief.beat.narration,
                    (moved, now),
                    brief_video(p),
                );
                let barefoot = std::iter::once(p.prompt_inicial.as_str())
                    .chain(history.iter().copied())
                    .chain(std::iter::once(brief.beat.narration.as_str()))
                    .any(super::scene_look::says_barefoot);
                if barefoot
                    && together.cast.len() == 1
                    && let Some(look) = together.cast[0].look.as_mut()
                {
                    look.barefoot = true;
                }
                if together != spec {
                    let checked = validate_spec(&json!(together), &p.ajustes.estilo);
                    if checked.ok {
                        w.report.metrics = checked.metrics;
                        w.report
                            .auto_fixes
                            .push("Se mostró junto lo que participa en la escena".into());
                        spec = together;
                    }
                }
            }
            // Lo que sigue en el mismo lugar ya está puesto al empezar la toma.
            if !locked {
                let before = previous_shots(p, w, 1);
                spec.present = before
                    .first()
                    .filter(|(scene, _)| scene.spec.bg.scene == spec.bg.scene)
                    .map(|(scene, _)| {
                        spec.props
                            .iter()
                            .filter(|p| scene.spec.props.iter().any(|b| b.id == p.id))
                            .map(|p| p.id.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                let surface = |names: &[&str]| {
                    [brief.beat.narration.as_str(), p.prompt_inicial.as_str()]
                        .iter()
                        .find_map(|t| ferimenty_playbook::objects::surface_color(t, names))
                        .map(str::to_owned)
                };
                // «Hasta la cama»: el recorrido termina junto a ella, sin atravesarla.
                let target = (0..spec.props.len()).find(|i| {
                    spec.hero != format!("props.{i}")
                        && ferimenty_playbook::objects::ends_at(
                            &brief.beat.narration,
                            &spec.props[*i].id,
                        )
                });
                if let Some(i) = target {
                    spec.props[i].faces = Some("stop".into());
                }
                spec.floor_color = surface(&["suelo", "piso"]);
                spec.sky_color = surface(&["cielo"]);
                if spanish(p)
                    && w.direction.as_ref().is_none_or(|d| d.data_point.is_none())
                    // Solo la primera toma presenta la idea; después el título sigue a la voz.
                    && let Some(text) = spoken_title(
                        &spec.title.text,
                        &brief.beat.narration,
                        if previous.is_empty() {
                            &p.prompt_inicial
                        } else {
                            ""
                        },
                    )
                {
                    spec.title.accent_word = None;
                    spec.title.text.clone_from(&text);
                    if let Some(direction) = &mut w.direction {
                        direction.title = Some(text);
                    }
                }
            }
            // Quien la idea o la voz nombran se ve siempre; sin nadie, ninguna persona.
            if !locked && !mechanism_applied && spanish(p) && w.follows_story(&spec) {
                let mut cast = spec.clone();
                let (mut named, mut anyone) = people_in_story(p, w.direction.as_ref());
                // La figura de un oficio ya es esa persona: no se pone otra encima.
                use ferimenty_playbook::objects;
                // Tampoco en las tomas que ya no lo nombran: otra figura sería otra persona.
                let figures: Vec<&objects::Sheet> = previous
                    .iter()
                    .copied()
                    .chain(std::iter::once(&cast))
                    .flat_map(|s| &s.props)
                    .filter_map(|p| objects::sheet(&p.id))
                    .filter(|s| s.persona)
                    .collect();
                if !figures.is_empty() {
                    named.retain(|n| {
                        objects::creature(n).is_none()
                            && !figures.iter().any(|s| objects::mentions(n, &s.es))
                    });
                    anyone = anyone && !named.is_empty();
                }
                // En un video largo manda la puesta en escena; solo se cubre la toma que nombra a
                // alguien y se quedó sin nadie.
                if !brief_video(p) {
                    let staffed = cast
                        .cast
                        .iter()
                        .any(|m| m.look.is_none_or(|l| l.species.is_none()));
                    named = if staffed {
                        Vec::new()
                    } else {
                        let shot = brief.beat.narration.as_str();
                        let mut here =
                            ferimenty_playbook::protagonist::people_named(&[shot], &[], &[]);
                        // «Amigo» ya se juzgó con la historia entera.
                        here.retain(|n| {
                            !ferimenty_playbook::protagonist::is_relational(n) || named.contains(n)
                        });
                        // Un nombre propio solo vale con respaldo, y ese lo da la historia entera.
                        let said: Vec<String> = shot
                            .split(|c: char| !c.is_alphanumeric())
                            .map(|w| ferimenty_playbook::brief::fold(&w.to_lowercase()))
                            .collect();
                        for name in named {
                            if said.contains(&name) && !here.contains(&name) && here.len() < 2 {
                                here.push(name);
                            }
                        }
                        here
                    };
                }
                // Una toma que cuenta lo que le pasa a una cosa la enseña a ella.
                if !brief_video(p) && about_a_thing(w.direction.as_ref(), &brief.beat.narration) {
                    named.clear();
                    anyone = false;
                }
                let mut before = previous.last().copied();
                if let Some(patient) = &patient {
                    named = Vec::new();
                    anyone = patient.person;
                    if patient.person {
                        named.push(patient.noun.clone());
                        // Si en la toma anterior solo salía quien actuaba, no es esta persona.
                        before = before.filter(|s| {
                            s.cast
                                .iter()
                                .filter(|m| m.look.is_none_or(|l| l.species.is_none()))
                                .count()
                                > 1
                        });
                    }
                }
                super::scene_ensemble::cast_people(&mut cast, &named, anyone, before, &|name| {
                    super::scene_look::for_name(p, name)
                });
                super::scene_ensemble::hold(&mut cast, &brief.beat.narration);
                super::scene_ensemble::peers(&mut cast);
                let told = super::story_state::history(p, w.idx, w.after);
                let barefoot = std::iter::once(p.prompt_inicial.as_str())
                    .chain(told.iter().map(String::as_str))
                    .chain(std::iter::once(brief.beat.narration.as_str()))
                    .any(super::scene_look::says_barefoot);
                super::scene_staging::as_told(&mut cast, &brief.beat.narration, barefoot);
                if cast != spec {
                    let checked = validate_spec(&json!(cast), &p.ajustes.estilo);
                    if checked.ok {
                        w.report.metrics = checked.metrics;
                        w.report
                            .auto_fixes
                            .push("Reparto según quién se nombra".into());
                        spec = cast;
                    }
                }
            }
            // Con roca, barco o gente de mar se está en la superficie, salvo que se diga lo hondo.
            if !locked && spec.bg.scene.as_deref() == Some("bajo-agua") && spanish(p) {
                let told: Vec<&str> = std::iter::once(p.prompt_inicial.as_str())
                    .chain(p.beats.iter().map(|b| b.texto_narracion.as_str()))
                    .collect();
                if super::scene_backdrop::at_the_surface(&told) {
                    let mut placed = spec.clone();
                    placed.bg.scene = Some("mar-orilla".into());
                    if validate_spec(&json!(placed), &p.ajustes.estilo).ok {
                        spec = placed;
                    }
                }
            }
            // Un vehículo de calle sin otro sitio va en la calle.
            let on_road = spec.props.iter().any(|p| {
                ferimenty_playbook::objects::sheet(&p.id)
                    .is_some_and(|s| s.lugar_natural.as_deref() == Some("calle"))
            });
            // Sin pista de lugar, un horizonte suave con suelo en vez del color liso.
            if !locked
                && !mechanism_applied
                && spanish(p)
                && w.follows_story(&spec)
                && spec.bg.scene.is_none()
                && spec.bg.local_png.is_none()
                && ferimenty_scene::composition::is_composable(spec.template)
            {
                let mut placed = spec.clone();
                let scene = if on_road {
                    "calle".to_owned()
                } else {
                    unknown_place(&spec, &brief, proposed_place.as_deref(), informative(p))
                };
                placed.bg.scene = Some(scene);
                if validate_spec(&json!(placed), &p.ajustes.estilo).ok {
                    spec = placed;
                }
            }
            report_generic_beings(&mut w.report, &spec, &brief);
            // Una decisión de cámara no debe invalidar la puesta en escena ya resuelta.
            if !w.fixed_direction
                && w.user_action.is_none()
                && w.origin != SceneOrigin::Manual
                && w.direction.as_ref().is_none_or(|d| {
                    d.user_note.is_none()
                        && d.data_point.is_none()
                        && d.visual_action
                            .as_ref()
                            .is_none_or(|a| a.source == ActionSource::Model)
                })
                && let Some(candidate) = ferimenty_scene::composition::cinematic_shot(
                    &spec,
                    brief.beat.emotion,
                    previous_spec(p, w).as_ref(),
                    tokens,
                    p.ajustes.estilo.size(),
                )
                && let checked = validate_spec(&json!(candidate), &p.ajustes.estilo)
                && checked.ok
            {
                refresh_camera_report(&mut w.report, checked, &candidate);
                spec = candidate;
            }
            // La primera toma del conjunto lo enseña entero; acercarse viene después.
            if !locked && !mechanism_applied && w.follows_story(&spec) {
                let moving = w
                    .direction
                    .as_ref()
                    .and_then(|d| d.visual_action.as_ref())
                    .is_some_and(|a| a.movement.is_some());
                let mut framed = spec.clone();
                super::scene_ensemble::frame(&mut framed, previous.last().copied(), moving);
                if framed != spec {
                    let checked = validate_spec(&json!(framed), &p.ajustes.estilo);
                    if checked.ok {
                        w.report.metrics = checked.metrics;
                        spec = framed;
                    }
                }
            }
            if w.allows_visual_review()
                && let Some(corrected) = ferimenty_scene::review::corrected_gesture(
                    &spec,
                    &brief.beat.narration,
                    &p.ajustes.estilo,
                )
            {
                w.report.auto_fixes.push(format!(
                    "Gesto revisado en /cast/0/pose de {} a {}",
                    spec.cast[0].pose, corrected.cast[0].pose
                ));
                spec = corrected;
                w.report
                    .warnings
                    .retain(|warning| warning.code != "action_not_shown");
            }
            // Lo último antes de capturar: que lo pedido y respaldado esté en la escena.
            if !locked && !mechanism_applied && w.follows_story(&spec) {
                super::scene_check::run(
                    &mut spec,
                    &mut w.report,
                    w.direction.as_ref(),
                    (&brief, &p.prompt_inicial),
                    previous.last().copied(),
                    (&p.ajustes.estilo, tokens),
                );
            }
            // FI.2.3: nada se pierde en silencio. Si el director escribió un lugar que el catálogo no puede
            // dibujar, queda anotado (el fondo propio por lugar llega con F4.4/F5.5).
            if ferimenty_playbook::brief::free_place_enabled()
                && spec.bg.scene.is_none()
                && let Some(finding) = place_unmapped(w.direction.as_ref())
            {
                w.report.warnings.push(finding);
            }
            // B4: la spec candidata no puede copiar los cuatro planos anteriores. Un único reintento del
            // autor con la razón exacta; si persiste, queda como advertencia y la escena sigue.
            if repeat_guard_applies(ctx, w) {
                let previous = previous_shots(p, w, 4);
                let frames: Vec<_> = previous
                    .iter()
                    .map(
                        |(scene, title)| ferimenty_scene::continuity::SequenceFrame {
                            spec: &scene.spec,
                            show_title: *title,
                        },
                    )
                    .collect();
                let candidate = ferimenty_scene::continuity::SequenceFrame {
                    spec: &spec,
                    show_title: editorial_title(
                        w.idx == 0 && !w.after,
                        &p.beats[w.idx],
                        &spec,
                        w.direction.as_ref(),
                        false,
                    ),
                };
                let found = ferimenty_scene::continuity::repeat_findings(&frames, candidate);
                if !found.is_empty() {
                    if !w.repeat_retried
                        && w.origin == SceneOrigin::Llm
                        && !w.fallback
                        && w.attempts < ctx.inner.cfg.scene_max_attempts
                    {
                        w.repeat_retried = true;
                        w.issues = found;
                        w.last_json = Some(json!(spec));
                        w.need_llm = true;
                        w.need_capture = false;
                        continue;
                    }
                    w.report.warnings.extend(found);
                }
            }
            w.spec = Some(spec.clone());
            let slot = w.scene_slot(&mut p.beats[w.idx]);
            let prev_png = slot.as_ref().and_then(|s| s.png.clone());
            let estado = if w.fallback {
                SceneStatus::Respaldo
            } else {
                SceneStatus::Valida
            };
            *slot = Some(scene_state(
                w,
                &spec,
                prev_png,
                estado,
                Some(w.report.clone()),
            ));
            let done = [w.idx];
            ctx.inner
                .save_work(p, |ours, fresh| keep_scenes(ours, fresh, &done))
                .await?;
            break;
        }
    }
    Ok(false)
}

fn is_capture_error(i: &ValidationIssue) -> bool {
    !CAPTURE_WARNING_CODES.contains(&i.code.as_str())
}

/// Fase de captura: toma la puerta `chromium`, compila y captura cada escena pendiente.
async fn capture_phase(
    ctx: &Ctx,
    p: &mut Project,
    tokens: &StyleTokens,
    works: &mut [Work],
    steps: &mut Steps,
    round: u32,
) -> Result<bool, FerimentyError> {
    if !works.iter().any(|w| w.need_capture) {
        return Ok(false);
    }
    let inner = &ctx.inner;
    let guard = inner.gate(tags::CHROMIUM).await?;
    let assets_dir = inner.path(&p.id, "assets").await?;
    let _ = tokio::fs::create_dir_all(&assets_dir).await;
    let catalog = AssetCatalog::embedded();
    let mut out = Ok(false);
    for w in works.iter_mut().filter(|w| w.need_capture) {
        if ctx.cancelled() {
            out = Ok(true);
            break;
        }
        let bid = p.beats[w.idx].id.clone();
        steps
            .next(ctx, format!("escena {bid}: capturando PNG"), &bid)
            .await;
        let mut spec = w.spec.clone().expect("hay spec que capturar");
        let show_title = editorial_title(
            w.idx == 0 && !w.after,
            &p.beats[w.idx],
            &spec,
            w.direction.as_ref(),
            w.fixed_direction || w.origin == SceneOrigin::Manual,
        );
        let (width, height) = p.ajustes.estilo.size();
        let capture = |scene: &SceneSpec, path: &std::path::Path| {
            let compiled =
                compile_to_html_with_title(scene, tokens, catalog, (width, height), show_title);
            inner.d.capturer.capture(
                CaptureRequest {
                    html: compiled.html,
                    assets_dir: assets_dir.clone(),
                    width,
                    height,
                    scale: 1,
                    out_png: path.to_owned(),
                    level: CaptureLevel::DomAndPixels,
                },
                &ctx.cancel,
            )
        };
        let mut rel = format!("png/{}.png", spec.scene_id);
        // Un PNG que la escena vigente o una revisión archivada ya referencia no se sobrescribe.
        let in_use = |png: Option<&PngArtifact>| png.is_some_and(|x| x.ruta == rel);
        let taken = in_use(
            w.scene_slot(&mut p.beats[w.idx])
                .as_ref()
                .and_then(|s| s.png.as_ref()),
        ) || w
            .history
            .iter()
            .chain(&w.snapshot)
            .any(|r| in_use(r.png.as_ref()));
        if taken {
            rel = format!("png/{}-{}.png", spec.scene_id, inner.d.ids.new_id());
        }
        let mut out_png = match inner.path(&p.id, &rel).await {
            Ok(x) => x,
            Err(e) => {
                out = Err(e);
                break;
            }
        };
        let res = capture(&spec, &out_png).await;
        let mut cap = match res {
            Ok(c) => c,
            Err(FerimentyError::Cancelled) => {
                out = Ok(true);
                break;
            }
            Err(e) => {
                out = Err(e);
                break;
            }
        };
        // Chromium mide la silueta dibujada. Probar un encuadre más amplio antes de
        // llamar de nuevo al modelo. Nunca sobrescribir el PNG original al probarlo.
        let mut reframed = false;
        if w.allows_visual_review()
            && cap
                .issues
                .iter()
                .any(|e| e.code == "clipped_edges" && e.path.starts_with("/cast/"))
            && cap
                .issues
                .iter()
                .filter(|e| is_capture_error(e))
                .all(|e| e.code == "clipped_edges" && e.path.starts_with("/cast/"))
            && let Some(candidate) = ferimenty_scene::review::wider_frame(&spec, &p.ajustes.estilo)
        {
            let alt_rel = format!("png/{}-{}.png", spec.scene_id, inner.d.ids.new_id());
            let alt_path = inner.path(&p.id, &alt_rel).await?;
            let result = capture(&candidate, &alt_path).await;
            if matches!(result, Err(FerimentyError::Cancelled)) {
                let _ = tokio::fs::remove_file(&alt_path).await;
                return Ok(true);
            }
            if let Ok(second) = result
                && !second.issues.iter().any(is_capture_error)
                && second.dom_metrics["elements"]
                    .as_array()
                    .is_some_and(|elements| {
                        elements
                            .iter()
                            .filter(|m| {
                                m["kind"] == "actor"
                                    && m["w"].as_f64().unwrap_or_default() > 0.
                                    && m["h"].as_f64().unwrap_or_default() > 0.
                            })
                            .count()
                            == candidate.cast.len()
                    })
                && let Ok(bytes) = tokio::fs::read(&alt_path).await
                && ferimenty_scene::image_metrics::valid_dimensions(&bytes, width, height)
            {
                let _ = tokio::fs::remove_file(&out_png).await;
                rel = alt_rel;
                out_png = alt_path;
                spec = candidate;
                cap = second;
                reframed = true;
                w.report.metrics = validate_spec(&json!(spec), &p.ajustes.estilo).metrics;
                w.report
                    .auto_fixes
                    .push("Se centró y amplió el encuadre para incluir la figura completa.".into());
            } else {
                let _ = tokio::fs::remove_file(&alt_path).await;
            }
        }
        let (errors, mut notes): (Vec<_>, Vec<_>) =
            cap.issues.iter().cloned().partition(is_capture_error);
        let can_retry = !errors.is_empty()
            && w.origin == SceneOrigin::Llm
            && (w.allows_visual_review() || errors.iter().any(|e| !e.path.starts_with("/cast/")))
            && !w.fallback
            && w.attempts < inner.cfg.scene_max_attempts
            && round < inner.cfg.scene_capture_rounds;
        if can_retry {
            // El corrector de texto nunca recibe el contenido binario del fondo.
            spec.bg.local_png = None;
            w.issues = errors;
            w.last_json = Some(json!(spec));
            w.need_llm = true;
            w.need_capture = false;
            continue;
        }
        // B4: la captura no puede ser casi idéntica a una de los cuatro planos anteriores. Una única
        // recaptura con otro anclaje (sin tocar arte, hechos ni texto); gana la que repite menos y,
        // si el duplicado persiste, queda como advertencia.
        let mut repeat_notes: Vec<ValidationIssue> = Vec::new();
        if repeat_guard_applies(ctx, w) && errors.is_empty() {
            let mut sequence = ferimenty_scene::image_metrics::ImageSequence::default();
            for (scene, _) in previous_shots(p, w, 4) {
                let Some(png) = scene.png.as_ref() else {
                    continue;
                };
                if let Ok(path) = inner.path(&p.id, &png.ruta).await
                    && let Ok(bytes) = tokio::fs::read(path).await
                {
                    let _ = sequence.measure(
                        &bytes,
                        ferimenty_scene::image_metrics::PngReferences::default(),
                        None,
                    );
                }
            }
            let original = tokio::fs::read(&out_png).await.unwrap_or_default();
            // `None` = la captura no se pudo leer o decodificar: nunca cuenta como «cero duplicados».
            let repeats = |bytes: &[u8]| {
                sequence
                    .preview_novelty(bytes)
                    .ok()
                    .map(|m| m.dup_in_window.unwrap_or(0))
            };
            if let Ok(Some(duplicate)) =
                ferimenty_scene::continuity::png_repeat_finding(&sequence, &original)
            {
                let mut remaining = Some(duplicate);
                if !reframed
                    && let Some(alternative) =
                        ferimenty_scene::continuity::reframe_repeat(&spec, &p.ajustes.estilo)
                {
                    let alt_rel = format!("png/{}-{}.png", spec.scene_id, inner.d.ids.new_id());
                    let alt_png = match inner.path(&p.id, &alt_rel).await {
                        Ok(x) => x,
                        Err(e) => {
                            out = Err(e);
                            break;
                        }
                    };
                    let again = capture(&alternative, &alt_png).await;
                    match again {
                        Err(FerimentyError::Cancelled) => {
                            out = Ok(true);
                            break;
                        }
                        Ok(second) => {
                            let bytes = tokio::fs::read(&alt_png).await.ok();
                            let clean = !second.issues.iter().any(is_capture_error);
                            let alt_repeats = bytes.as_deref().and_then(repeats);
                            if keep_alternative(repeats(&original), alt_repeats, clean) {
                                let _ = tokio::fs::remove_file(&out_png).await;
                                remaining = ferimenty_scene::continuity::png_repeat_finding(
                                    &sequence,
                                    bytes.as_deref().unwrap_or_default(),
                                )
                                .ok()
                                .flatten();
                                spec = alternative;
                                cap = second;
                                rel = alt_rel;
                                // Los hallazgos de captura son los de la alternativa, no los de la original.
                                notes = cap
                                    .issues
                                    .iter()
                                    .filter(|i| !is_capture_error(i))
                                    .cloned()
                                    .collect();
                                repeat_notes.push(issue(
                                    "repeat_reframed",
                                    "/composition/anchor",
                                    "Se reencuadró la captura para no copiar un plano anterior.",
                                    Some("el arte, los hechos y el texto no cambian"),
                                ));
                            } else {
                                let _ = tokio::fs::remove_file(&alt_png).await;
                            }
                        }
                        // Una recaptura fallida no tumba la escena: se conserva la original.
                        Err(_) => {
                            let _ = tokio::fs::remove_file(&alt_png).await;
                        }
                    }
                }
                repeat_notes.extend(remaining);
            }
        }
        // Definitiva: los hallazgos de captura que sobran quedan como advertencias.
        let mut report = w.report.clone();
        report.warnings.extend(errors.iter().cloned());
        report.warnings.extend(notes);
        report.warnings.extend(repeat_notes);
        if inner.vision_for(&p.ajustes).is_some() && errors.is_empty() {
            steps.total += 1;
            steps
                .next(
                    ctx,
                    format!("escena {bid}: revisando la imagen con visión local"),
                    &bid,
                )
                .await;
            if let Ok(path) = inner.path(&p.id, &rel).await {
                crate::vision::review(inner, &p.ajustes, &spec, &path, &mut report, &ctx.cancel)
                    .await;
            }
            if ctx.cancelled() {
                out = Ok(true);
                break;
            }
        }
        let estado = if w.fallback {
            SceneStatus::Respaldo
        } else if report.warnings.is_empty() {
            SceneStatus::Capturada
        } else {
            SceneStatus::ConAdvertencias
        };
        let sh = spec_hash(&spec);
        let png = PngArtifact {
            ruta: rel,
            ancho: cap.width,
            alto: cap.height,
            sha256: cap.sha256,
            input_hash: scene_input_hash(&sh, &p.ajustes, COMPILER_VERSION),
        };
        *w.scene_slot(&mut p.beats[w.idx]) =
            Some(scene_state(w, &spec, Some(png), estado, Some(report)));
        w.need_capture = false;
        let done = [w.idx];
        if let Err(e) = inner
            .save_work(p, |ours, fresh| keep_scenes(ours, fresh, &done))
            .await
        {
            out = Err(e);
            break;
        }
        ctx.emit(EventKind::SceneReady {
            beat_id: bid,
            spec_hash: sh,
            origin: w.origin,
            attempts: w.attempts,
        })
        .await;
    }
    drop(guard);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn camera_report_describes_only_the_final_shot() {
        let mut scene: SceneSpec = serde_json::from_str(include_str!(
            "../../../../bench/fidelidad/iluminacion/P01.json"
        ))
        .unwrap();
        scene.composition.as_mut().unwrap().shot = ferimenty_domain::ShotScale::PrimerPlano;
        let mut report = ValidationReport::default();
        report.warnings.push(issue(
            "composition_imposed",
            "/composition",
            "plano Medio",
            None,
        ));
        report.warnings.push(issue(
            "composition_imposed",
            "/cast/0/expression",
            "miedo",
            None,
        ));
        report
            .warnings
            .push(issue("empty_quadrant", "/composition", "vacío", None));
        refresh_camera_report(&mut report, ValidationReport::default(), &scene);
        assert_eq!(report.warnings.len(), 2);
        assert_eq!(report.warnings[0].message, "miedo");
        assert!(report.warnings[1].message.contains("PrimerPlano"));
    }

    #[test]
    fn automatic_review_respects_author_choices() {
        let mut work = Work::new(0, false);
        assert!(work.allows_visual_review());
        work.fixed_direction = true;
        assert!(!work.allows_visual_review());
        work.fixed_direction = false;
        let mut direction = SceneDirection::basic("saluda", "Inés", "centro");
        direction.user_note = Some("Con las manos abajo".into());
        work.direction = Some(direction);
        assert!(!work.allows_visual_review());
        work.direction = None;
        work.origin = SceneOrigin::Manual;
        assert!(!work.allows_visual_review());
    }

    #[test]
    fn blocking_and_info_codes_are_disjoint_and_known() {
        for code in BLOCKING_CODES {
            assert!(
                !INFO_CODES.contains(code),
                "{code} no puede ser a la vez bloqueante e informativo"
            );
            assert!(is_blocking(code));
        }
        assert!(!is_blocking("catalog_gap"));
    }

    use super::*;

    #[test]
    fn a_place_the_catalog_cannot_draw_is_reported_and_a_mapped_one_is_not() {
        let mut direction = SceneDirection::basic("a", "f", "c");
        assert!(
            place_unmapped(Some(&direction)).is_none(),
            "sin acción visual"
        );
        direction.visual_action = Some(VisualAction {
            place: Some("acuario de museo".into()),
            ..VisualAction::default()
        });
        let finding = place_unmapped(Some(&direction)).expect("lugar sin fondo");
        assert_eq!(finding.code, "place_unmapped");
        assert!(finding.message.contains("acuario de museo"));
        assert!(!is_blocking(&finding.code) && INFO_CODES.contains(&finding.code.as_str()));
        direction.visual_action.as_mut().unwrap().resolved =
            vec![ferimenty_domain::ResolvedElement {
                text: "acuario de museo".into(),
                kind: Some("bg".into()),
                id: Some("interior-cuerpo".into()),
                ..ferimenty_domain::ResolvedElement::default()
            }];
        assert!(place_unmapped(Some(&direction)).is_none(), "ya tiene fondo");
        let action = direction.visual_action.as_mut().unwrap();
        action.place = Some("  ".into());
        action.resolved.clear();
        assert!(place_unmapped(Some(&direction)).is_none(), "lugar vacío");
        assert!(place_unmapped(None).is_none());
    }

    #[test]
    fn a_reframed_capture_wins_only_if_it_is_clean_and_repeats_strictly_less() {
        assert!(keep_alternative(Some(2), Some(1), true));
        assert!(keep_alternative(Some(1), Some(0), true));
        assert!(
            !keep_alternative(Some(1), Some(1), true),
            "empate: se queda la original"
        );
        assert!(!keep_alternative(Some(1), Some(2), true));
        assert!(
            !keep_alternative(Some(3), Some(0), false),
            "con errores de captura no se usa"
        );
        assert!(
            !keep_alternative(Some(3), None, true),
            "ilegible no es cero duplicados"
        );
        assert!(!keep_alternative(None, Some(0), true));
    }

    #[test]
    fn named_solo_actor_has_priority_over_a_setting_mistaken_for_cast() {
        let mut p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Bosque",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let mut beat = crate::segmenter::RuleSegmenter::segment("Inés se gira en el bosque.", 1)
            .beats
            .remove(0);
        p.personajes = serde_json::from_value(
            json!([{"nombre":"Inés","symbol_id":"cuerpo","descripcion":"gafas"}]),
        )
        .unwrap();
        beat.personajes_presentes = vec!["Inés".into()];
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let brief = brief_for(&p, &beat, ShotKind::Single, &tokens, &[]);
        let mut d = SceneDirection::basic("girar", "Inés", "centro");
        d.visual_action = Some(VisualAction {
            subject: "Inés [símbolo cuerpo]".into(),
            verb: "gira".into(),
            must_show: vec!["Inés".into(), "miedo".into(), "bosque".into()],
            source: ActionSource::Model,
            ..Default::default()
        });
        d.cast = serde_json::from_value(
            json!([{"who":"defensa","role":"bosque","intent":"fondo","size":"large"}]),
        )
        .unwrap();
        finish_action(d.visual_action.as_mut().unwrap(), &brief);
        let mut empty = d.clone();
        empty.cast.clear();
        complete_local_direction(&mut empty, &brief, &Story::default());
        assert_eq!(empty.cast.len(), 1);
        let action = empty.visual_action.as_ref().unwrap();
        assert_eq!(action.must_show, ["Inés", "bosque"]);
        assert!(
            !action
                .resolved
                .iter()
                .any(|r| r.id.as_deref() == Some("ic-ghost"))
        );
        assert_eq!(empty.cast[0].who, "Inés");
        let mut manual = d.clone();
        manual.user_note = Some("usar una figura distinta".into());
        complete_local_direction(&mut manual, &brief, &Story::default());
        assert_eq!(manual.cast[0].who, "defensa");
        complete_local_direction(&mut d, &brief, &Story::default());
        assert_eq!(d.cast[0].who, "Inés");
        assert!(d.cast[0].role.is_none());
        assert_eq!(
            ferimenty_playbook::brief::directed_symbol(&brief, &d.cast[0]),
            Some("cuerpo")
        );
        d.visual_action.as_mut().unwrap().subject = "cuerpo".into();
        let mut forest = manual.cast[0].clone();
        d.cast.push(forest.clone());
        complete_local_direction(&mut d, &brief, &Story::default());
        assert_eq!(d.cast.len(), 1);
        assert_eq!(d.cast[0].who, "Inés");
        forest.role = Some("guía".into());
        d.cast.push(forest);
        complete_local_direction(&mut d, &brief, &Story::default());
        assert_eq!(d.cast.len(), 2);
    }

    #[test]
    fn a_prop_subject_can_replace_an_unrelated_catalog_figure() {
        let project = ferimenty_testkit::builders::sample_project(
            "p1",
            "Órbita",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let mut beat = crate::segmenter::RuleSegmenter::segment(
            "El satélite triangular apareció sobre las nubes.",
            1,
        )
        .beats
        .remove(0);
        beat.tipo = ferimenty_domain::BeatType::Prop;
        beat.personajes_presentes.clear();
        let tokens = StyleTokens::load(&project.ajustes.estilo.preset, None).unwrap();
        let brief = brief_for(&project, &beat, ShotKind::Single, &tokens, &[]);
        let mut direction = SceneDirection::basic("mostrar", "órbita", "centro");
        direction.visual_action = Some(VisualAction {
            subject: "satélite".into(),
            must_show: vec!["satélite triangular".into()],
            source: ActionSource::Model,
            ..VisualAction::default()
        });
        complete_local_direction(&mut direction, &brief, &Story::default());
        let action = direction.visual_action.unwrap();
        // El satélite ya tiene dibujo: no se pide dibujarlo de nuevo.
        assert_eq!(action.must_show, ["satélite triangular"]);
        assert!(direction.cast.is_empty());
    }

    #[test]
    fn narrative_palette_follows_the_place_and_explicit_light() {
        let mut p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Taller",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        for preset in ferimenty_domain::logic::catalog::CORE_STYLE_PRESETS {
            p.ajustes.estilo.preset = (*preset).into();
            let mut beat =
                crate::segmenter::RuleSegmenter::segment("En el taller esperó en silencio.", 1)
                    .beats
                    .remove(0);
            let tokens = StyleTokens::load(preset, None).unwrap();
            assert_ne!(
                tokens.scene_bg["taller"], tokens.scene_bg["night"],
                "{preset}"
            );
            let mut spec = fallback_spec(&beat, &p.ajustes.estilo);
            spec.bg.scene = Some("taller".into());
            spec.bg.vignette = 3;
            spec.chip = Some("ruido".into());
            spec.marks = vec!["spark".into()];
            let brief = brief_for(&p, &beat, ShotKind::Single, &tokens, &[]);
            apply_narrative_palette(&mut spec, &tokens, &brief, None);
            assert_eq!(spec.bg.token, tokens.scene_bg["taller"]);
            assert_eq!(spec.bg.vignette, 0);
            assert!(spec.chip.is_none() && spec.marks.is_empty());

            beat.texto_narracion = "De noche, volvió a abrir la puerta del taller.".into();
            let brief = brief_for(&p, &beat, ShotKind::Single, &tokens, &[]);
            let previous = spec.clone();
            apply_narrative_palette(&mut spec, &tokens, &brief, Some(&previous));
            assert_eq!(spec.bg.token, tokens.scene_bg["night"]);

            beat.texto_narracion = "Siguieron hablando mientras esperaban la lluvia.".into();
            let brief = brief_for(&p, &beat, ShotKind::Single, &tokens, &[]);
            let previous = spec.clone();
            apply_narrative_palette(&mut spec, &tokens, &brief, Some(&previous));
            assert_eq!(spec.bg.token, tokens.scene_bg["night"]);
            spec.bg.scene = Some("calle".into());
            apply_narrative_palette(&mut spec, &tokens, &brief, Some(&previous));
            assert_eq!(spec.bg.token, tokens.scene_bg["calle"]);
        }
    }

    #[test]
    fn a_physical_change_can_request_a_distinct_silhouette() {
        let p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Taller",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let beat = crate::segmenter::RuleSegmenter::segment(
            "El plato quedó partido. Sobre la mesa se veían los dos pedazos.",
            1,
        )
        .beats
        .remove(0);
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let brief = brief_for(&p, &beat, ShotKind::Single, &tokens, &[]);
        let mut action = VisualAction {
            subject: "plato".into(),
            verb: "queda partido".into(),
            must_show: vec!["plato".into()],
            ..VisualAction::default()
        };
        assert!(request_visible_state(&mut action, &brief));
        assert_eq!(action.must_show, ["plato partido @dibujo"]);

        action.must_show = vec!["plato @ic-plate".into()];
        assert!(!request_visible_state(&mut action, &brief));
        assert_eq!(action.must_show, ["plato @ic-plate"]);

        action.subject = "candado".into();
        action.verb = "quedó abierto".into();
        action.must_show = vec!["candado abierto @dibujo".into()];
        assert!(!request_visible_state(&mut action, &brief));
        finish_action(&mut action, &brief);
        assert_eq!(action.resolved[0].id.as_deref(), Some("ic-lock-open"));
    }

    #[test]
    fn an_unlisted_focal_object_stays_in_an_informative_scene() {
        let mut p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Óptica",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        p.prompt_inicial = "Explica el funcionamiento de un instrumento de ficción.".into();
        p.beats = crate::segmenter::RuleSegmenter::segment(
            "La lámina zafril se mueve delante de la cámara.",
            1,
        )
        .beats;
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let brief = brief_for(&p, &p.beats[0], ShotKind::Single, &tokens, &[]);
        let mut direction = SceneDirection::basic("se mueve", "lámina zafril en movimiento", "");
        direction.visual_action = Some(VisualAction {
            subject: "cámara".into(),
            verb: "recibe luz".into(),
            must_show: vec!["cámara".into()],
            ..VisualAction::default()
        });
        frame_informative_subject(&p, &mut direction, &brief);
        let action = direction.visual_action.unwrap();
        assert_eq!(action.subject, "lámina zafril");
        assert_eq!(action.must_show, ["lámina zafril @dibujo"]);
    }

    #[test]
    fn narrated_surface_corrects_underwater_direction_only_for_automatic_shots() {
        let p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Océano",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let beat = crate::segmenter::RuleSegmenter::segment("La ballena sube a la superficie.", 1)
            .beats
            .remove(0);
        let tokens = StyleTokens::load(&p.ajustes.estilo.preset, None).unwrap();
        let brief = brief_for(&p, &beat, ShotKind::Single, &tokens, &[]);
        for (source, expected) in [
            (ActionSource::Model, "mar-abierto"),
            (ActionSource::User, "bajo-agua"),
        ] {
            let mut direction = SceneDirection::basic("nada", "ballena", "centro");
            direction.visual_action = Some(VisualAction {
                subject: "ballena".into(),
                place: Some("bajo-agua".into()),
                must_show: vec!["ballena".into()],
                source,
                ..VisualAction::default()
            });
            complete_local_direction(&mut direction, &brief, &Story::default());
            let action = direction.visual_action.unwrap();
            assert_eq!(action.place.as_deref(), Some(expected));
            if source == ActionSource::Model {
                assert!(
                    action
                        .resolved
                        .iter()
                        .any(|item| item.id.as_deref() == Some(expected))
                );
            }
        }
    }

    #[test]
    fn the_local_direction_takes_the_place_of_the_sequence() {
        let p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Taller",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let beat = crate::segmenter::RuleSegmenter::segment("Siguió con su tarea.", 1)
            .beats
            .remove(0);
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let brief = brief_for(&p, &beat, ShotKind::Single, &tokens, &[]);
        let story = Story {
            sequence: backdrop::Sequence::At("taller".into()),
            memory: Vec::new(),
            narrative: true,
        };
        let mut direction = SceneDirection::basic("seguir", "mesa", "centro");
        direction.visual_action = Some(VisualAction {
            subject: "mesa".into(),
            place: Some("biblioteca".into()),
            ..VisualAction::default()
        });
        complete_local_direction(&mut direction, &brief, &story);
        assert_eq!(
            direction.visual_action.unwrap().place.as_deref(),
            Some("taller")
        );
    }

    #[test]
    fn counted_or_listed_voices_keep_their_labels() {
        for voice in ["Quedan tres días.", "Compró pan, leche y huevos.", "Son 4."] {
            assert!(counts_or_lists(voice), "{voice}");
        }
        for voice in ["Esa noche, Dani no duerme.", "Una luz y nada más."] {
            assert!(!counts_or_lists(voice), "{voice}");
        }
    }

    #[test]
    fn generic_figure_ids_do_not_confirm_a_backdrop() {
        let p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Interior",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let beat = crate::segmenter::RuleSegmenter::segment("Entró al interior de la bodega.", 1)
            .beats
            .remove(0);
        let mut spec = fallback_spec(&beat, &p.ajustes.estilo);
        let story = Story {
            narrative: true,
            ..Story::default()
        };
        let body = Some("interior-cuerpo");
        let bodega = backdrop::resolve(&story, "Entró al interior de la bodega.", None, body);
        assert!(bodega.id.is_none());
        spec.bg.scene = backdrop::resolve(
            &story,
            "Estas células viajan por el torrente sanguíneo.",
            None,
            body,
        )
        .id;
        assert_eq!(spec.bg.scene.as_deref(), body);
    }

    #[test]
    fn fallback_resolves_the_named_cast_from_the_brief() {
        let mut p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Encuentro",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        p.beats = crate::segmenter::RuleSegmenter::segment("Ariadna y Siro conversan.", 1).beats;
        p.personajes = serde_json::from_value(json!([
            {"nombre":"Ariadna", "symbol_id":"cuerpo", "descripcion":"mujer con gafas"},
            {"nombre":"Siro", "symbol_id":"sabio", "descripcion":"hombre con chaleco"}
        ]))
        .unwrap();
        p.beats[0].personajes_presentes = vec!["ariadna".into(), "siro".into()];
        let beat = &p.beats[0];
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let mut work = Work::new(0, false);
        work.spec = Some(fallback_spec(beat, &p.ajustes.estilo));
        illustrate_fallback(&p, &tokens, &mut work, beat, None);
        let spec = work.spec.unwrap();
        assert_eq!(
            spec.cast
                .iter()
                .map(|member| member.id.as_str())
                .collect::<Vec<_>>(),
            ["cuerpo", "sabio"]
        );
        assert!(work.report.ok);
    }

    #[test]
    fn fallback_retains_the_planned_object_without_inventing_cast() {
        let mut p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Cámara",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        p.beats =
            crate::segmenter::RuleSegmenter::segment("La cámara estaba sobre la mesa.", 1).beats;
        let beat = &p.beats[0];
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let brief = brief_for(&p, beat, ShotKind::Single, &tokens, &[]);
        let mut action = VisualAction {
            subject: "cámara".into(),
            must_show: vec!["cámara @ic-camera".into()],
            ..VisualAction::default()
        };
        finish_action(&mut action, &brief);
        let mut direction = SceneDirection::basic("cámara", "cámara", "detalle");
        direction.visual_action = Some(action);
        let mut work = Work::new(0, false);
        work.spec = Some(fallback_spec(beat, &p.ajustes.estilo));
        illustrate_fallback(&p, &tokens, &mut work, beat, Some(direction));
        let spec = work.spec.unwrap();
        assert!(spec.cast.is_empty());
        assert_eq!(spec.hero, "props.0");
        assert_eq!(spec.props[0].id, "ic-camera");
        assert!(work.direction.is_some());
        assert!(work.report.ok);
    }

    #[test]
    fn visual_reference_follows_a_recurring_subject_in_the_voice() {
        let mut p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Valle",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        p.beats = crate::segmenter::RuleSegmenter::segment(
            "Vio el refugio en la ladera. El refugio volvió a abrir al día siguiente.",
            2,
        )
        .beats;
        let mut spec = fallback_spec(&p.beats[0], &p.ajustes.estilo);
        spec.props = vec![ferimenty_domain::PropRef {
            id: "ic-building".into(),
            slot: "center".into(),
            tint: None,
            count: None,
            size: None,
            faces: None,
        }];
        spec.hero = "props.0".into();
        let mut direction = SceneDirection::basic("mostrar el refugio", "refugio", "centro");
        direction.visual_action = Some(VisualAction {
            subject: "refugio".into(),
            ..VisualAction::default()
        });
        let mut work = Work::new(0, false);
        work.direction = Some(direction);
        p.beats[0].escena = Some(scene_state(&work, &spec, None, SceneStatus::Valida, None));
        assert!(prop_reference(&p, &p.beats[1]).contains("ic-building"));
        let mut unrelated = p.beats[1].clone();
        unrelated.texto_narracion = "El río volvió a crecer.".into();
        assert!(prop_reference(&p, &unrelated).is_empty());
    }

    #[test]
    fn panel_layout_needs_narrated_contrast_with_grounded_labels() {
        let mut draft = json!({
            "template":"compare-split", "hero":"cast.0",
            "cast":[{"id":"cuerpo","slot":"left"},{"id":"defensa","slot":"right"}],
            "panels":[{"label":"CUERPO"},{"label":"DEFENSA"}]
        });
        prefill_info(&mut draft, "El vecino miró a su hermana.", None, true);
        assert_eq!(draft["template"], "duo-dialogue");
        assert_eq!(draft["panels"], json!([]));
        assert_eq!(draft["cast"].as_array().unwrap().len(), 2);

        draft["template"] = json!("compare-split");
        draft["panels"] = json!([{"label":"ANTES"},{"label":"DESPUÉS"}]);
        prefill_info(
            &mut draft,
            "Antes abría al amanecer, después al anochecer.",
            None,
            true,
        );
        assert_eq!(draft["template"], "compare-split");
    }

    #[test]
    fn local_review_finds_an_explicit_goal_behind_a_secondary_image() {
        let p = ferimenty_testkit::builders::sample_project(
            "p1",
            "Valle",
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let beat = crate::segmenter::RuleSegmenter::segment(
            "Marta intentaba reparar el puente, y se aferró al reloj hasta que llegó la ayuda.",
            1,
        )
        .beats
        .remove(0);
        let tokens = StyleTokens::load("simple-eficaz", None).unwrap();
        let brief = brief_for(&p, &beat, ShotKind::Single, &tokens, &[]);
        let mut plan: SceneDirection = serde_json::from_value(json!({
            "action":"mirar el reloj","focal_point":"reloj","composition":"una figura",
            "cast":[{"who":"cuerpo","intent":"preocupada","size":"large"}],
            "visual_action":{"subject":"Marta","verb":"mirar","must_show":["reloj en la mano"]}
        }))
        .unwrap();
        let action = plan.visual_action.as_mut().unwrap();
        finish_action(action, &brief);
        assert_eq!(
            omitted_visual_goal(&brief, &plan),
            Some("reparar el puente")
        );
        plan.emphasis = Some("El puente ocupa el fondo porque explica qué está en juego.".into());
        assert_eq!(omitted_visual_goal(&brief, &plan), None);
    }

    fn at(path: &str) -> ValidationIssue {
        issue("text_overflow", path, "x", None)
    }

    #[test]
    fn only_title_findings_point_back_to_the_direction() {
        assert!(direction_is_origin(&[at("/title/text")]));
        assert!(direction_is_origin(&[
            at("/title/text"),
            at("/title/accent_word")
        ]));
        assert!(!direction_is_origin(&[
            at("/title/text"),
            at("/cast/0/scale")
        ]));
        assert!(!direction_is_origin(&[]));
    }

    #[test]
    fn an_isolated_detail_replaces_cast_and_centers_the_directed_object() {
        let mut direction: SceneDirection = serde_json::from_value(json!({
            "action":"mostrar un sello roto", "focal_point":"sello", "composition":"detalle",
            "visual_action":{"form":"elipsis","shot":"detalle",
                "resolved":[{"text":"sello","kind":"prop","id":"ic-seal"}]}
        }))
        .unwrap();
        let draft = json!({
            "template":"solo-reaction", "hero":"cast.0",
            "cast":[{"id":"sabio"}], "props":[{"id":"ic-envelope","slot":"above-right"}]
        });
        let mut spec = draft.clone();
        frame_local_detail(&mut spec, &direction);
        assert_eq!(spec["template"], "prop-focus");
        assert_eq!(spec["cast"], json!([]));
        assert_eq!(spec["props"], json!([{"id":"ic-seal","slot":"center"}]));
        assert_eq!(spec["hero"], "props.0");

        direction.visual_action.as_mut().unwrap().source = ActionSource::User;
        let mut spec = draft.clone();
        frame_local_detail(&mut spec, &direction);
        assert_eq!(spec, draft);
    }

    #[test]
    fn autofix_that_drops_an_unknown_prop_leaves_a_visible_catalog_gap() {
        // F0: la «pizarra» que el catálogo no tiene ya no desaparece en silencio.
        let style = StyleConfig::default();
        let mut v = json!({
            "schema_version":1,"scene_id":"s01","beat_id":"b01","est_duration":3.0,"duration":null,"aspect":"9:16",
            "template":"solo-reaction","style_ref":"simple-eficaz","phase":"gancho","bg":{"token":"blanco","vignette":0},
            "title":{"text":"EL SABIO ABRE UN LIBRO","accent_word":null},"chip":null,
            "cast":[{"id":"sabio","pose":"front","expression":"happy","slot":"center","scale":1.0}],
            "props":[{"id":"pizarra","slot":"above-right"}],"marks":[],"hero":"cast.0","framing":null,
            "camera":{"move":"none","amount":1,"anchor":"center"},"transition_in":{"kind":"cut"},"fragment":null,"seed":1
        });
        v["aspect"] = json!(style.aspecto);
        let (spec, report) = check_spec(&v, &style).expect("el autofix lo repara");
        assert!(spec.props.is_empty());
        assert!(report.auto_fixes.iter().any(|f| f.contains("pizarra")));
        let gap = report
            .warnings
            .iter()
            .find(|w| w.code == "catalog_gap")
            .expect("hueco visible");
        assert!(gap.message.contains("pizarra"), "{}", gap.message);
    }
}

#[cfg(test)]
#[test]
#[ignore = "proyecto local exportado en FERIMENTY_REPLAY_DIR"]
fn replay_saved_scenes() {
    let dir = std::path::PathBuf::from(std::env::var_os("FERIMENTY_REPLAY_DIR").unwrap());
    let p: Project =
        serde_json::from_slice(&std::fs::read(dir.join("local.json")).unwrap()).unwrap();
    let tokens = StyleTokens::load(&p.ajustes.estilo.preset, None).unwrap();
    let mut prev: Option<SceneSpec> = None;
    for b in &p.beats {
        let state = b.escena.as_ref().unwrap();
        let mut spec = state.spec.clone();
        let brief = brief_for(&p, b, ShotKind::Single, &tokens, &[]);
        super::scene_motifs::apply(
            &mut spec,
            &b.texto_narracion,
            &p.prompt_inicial,
            None,
            &p.ajustes.estilo,
            prev.as_ref(),
        );
        let story = Story::new(
            brief.setting.as_ref().map(|s| s.place.as_str()),
            prev.iter().map(|s| (String::new(), s.bg.scene.as_deref())),
            true,
        );
        let mut checked = ValidationReport::default();
        settle_backdrop(
            &mut spec,
            &mut checked,
            None,
            (&story, &brief),
            (&p.ajustes.estilo, &tokens, &[]),
            (false, true),
        );
        super::scene_look::apply(&mut spec, &p, &brief, state.direction.as_ref());
        let report = validate_spec(&json!(spec), &p.ajustes.estilo);
        assert!(report.ok, "{} {:?}", b.id, report.errors);
        println!(
            "{} {:?} {:?} {:?}",
            b.id,
            spec.bg.scene,
            spec.cast
                .iter()
                .map(|a| a.look.map(|l| l.variant))
                .collect::<Vec<_>>(),
            spec.fragment.as_ref().map(|f| f.svg.len())
        );
        let html = ferimenty_scene::compile_to_html(
            &spec,
            &tokens,
            ferimenty_scene::AssetCatalog::embedded(),
        )
        .html;
        std::fs::write(dir.join(format!("{}.html", b.id)), html).unwrap();
        prev = Some(spec);
    }
}

#[cfg(test)]
mod thing_tests {
    use super::*;

    #[test]
    fn a_thing_takes_the_centre_and_a_person_stays() {
        let beat = crate::segmenter::RuleSegmenter::segment("Teresa mira.", 1)
            .beats
            .remove(0);
        let mut proposed = fallback_spec(&beat, &StyleConfig::default());
        proposed.template = ferimenty_domain::Template::SoloReaction;
        proposed.cast = serde_json::from_value(json!([
            {"id":"cuerpo","slot":"center","pose":"front","expression":"neutral","scale":1.0}
        ]))
        .unwrap();
        proposed.props =
            serde_json::from_value(json!([{"id":"campana","slot":"above-right"}])).unwrap();
        let mut thing = proposed.clone();
        // Sin sujeto del director no se decide: se conserva lo propuesto.
        frame_thing(&mut thing, "Una cometa sube sobre el puerto.", None, false);
        assert_eq!(thing, proposed);
        let mut direction = SceneDirection::basic("", "", "");
        direction.visual_action = Some(ferimenty_domain::VisualAction {
            subject: "cometa".into(),
            subject_kind: Some(ferimenty_domain::SubjectKind::Cosa),
            ..Default::default()
        });
        frame_thing(
            &mut thing,
            "Una cometa sube sobre el puerto.",
            Some(&mut direction),
            false,
        );
        assert!(thing.cast.is_empty());
        assert_eq!(thing.hero, "props.0");
        assert_eq!(thing.props[0].slot, "center");
        assert_eq!(
            direction.visual_action.as_ref().unwrap().movement,
            Some(ferimenty_domain::Movement::Alejarse)
        );
        let mut person = proposed.clone();
        frame_thing(
            &mut person,
            "Teresa suelta la cometa.",
            Some(&mut direction),
            true,
        );
        assert_eq!(person, proposed);
    }

    #[test]
    fn a_shot_without_subject_keeps_the_thing_and_the_person() {
        let beat = crate::segmenter::RuleSegmenter::segment("Teresa mira.", 1)
            .beats
            .remove(0);
        let mut first = fallback_spec(&beat, &StyleConfig::default());
        first.template = ferimenty_domain::Template::PropFocus;
        first.cast.clear();
        first.hero = "props.0".into();
        first.props = serde_json::from_value(json!([
            {"id":"fe-balloon","slot":"center","count":2,"size":"big"}
        ]))
        .unwrap();
        let mut next = first.clone();
        next.template = ferimenty_domain::Template::SoloReaction;
        next.hero = "cast.0".into();
        next.props.clear();
        next.cast = serde_json::from_value(json!([
            {"id":"cuerpo","slot":"center","pose":"corre","expression":"neutral","scale":1.0}
        ]))
        .unwrap();
        let mut shot = next.clone();
        carry_over(
            &mut shot,
            &[&first],
            ["Un globo se suelta."].into_iter(),
            "Baja girando.",
            None,
            &Default::default(),
            None,
        );
        assert!(shot.cast.is_empty());
        assert_eq!(shot.props, first.props);
        // La misma persona cuando la voz no nombra a otra.
        let mut before = next.clone();
        before.cast[0].id = "sabio".into();
        let mut shot = next.clone();
        carry_over(
            &mut shot,
            &[&before],
            ["Teresa llega."].into_iter(),
            "Entra despacio.",
            None,
            &Default::default(),
            None,
        );
        assert_eq!(shot.cast[0].id, "sabio");
        assert_eq!(shot.cast[0].pose, "corre");
    }

    #[test]
    fn a_drawn_creature_replaces_the_human_figure() {
        let beat = crate::segmenter::RuleSegmenter::segment("Teresa mira.", 1)
            .beats
            .remove(0);
        let mut spec = fallback_spec(&beat, &StyleConfig::default());
        spec.cast = serde_json::from_value(json!([
            {"id":"cuerpo","slot":"center","pose":"neutral","expression":"neutral","scale":1.0}
        ]))
        .unwrap();
        draw_creature(&mut spec, "fm-sirena", "La sirena canta.");
        assert!(spec.cast.is_empty());
        assert_eq!(spec.props[0].id, "fm-sirena");
        assert_eq!(spec.hero, "props.0");
    }
}
