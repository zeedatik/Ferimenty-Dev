//! Etapa `scenes` (docs/14 §2, docs/02 §6.5): por beat, el LLM escribe la `SceneSpec`; el código la
//! valida y autocorrige sin LLM (`autofix`); si siguen errores, el corrector recibe el hallazgo y
//! reintenta (acotado); agotado el presupuesto cae a `fallback_spec`. Después se compila y captura;
//! los errores que solo ve el capturador vuelven al corrector en rondas acotadas.
//!
//! El LLM y Chromium NUNCA están vivos a la vez: fase LLM (puerta `llm`, `unload` al terminar) ->
//! fase de captura (puerta `chromium`) -> (si hay correcciones) otra ronda.

use crate::core::{Ctx, Inner, Outcome};
use crate::llm::{Generation, system_prompt};
use crate::stages::{issue, validation};
use crate::tags;
use ferimenty_domain::logic::hash::{scene_input_hash, scene_png_is_stale};
use ferimenty_domain::logic::llm_text::extract_json;
use ferimenty_domain::{
    Beat, BeatId, EventKind, FerimentyError, PipelineState, PngArtifact, Project, SceneDirection,
    SceneOrigin, SceneSpec, SceneState, SceneStatus, Stage, StyleConfig, ValidationIssue,
    ValidationReport,
};
use ferimenty_playbook::AssetCatalog;
use ferimenty_ports::{CaptureLevel, CaptureRequest, LlmRole, RegenMode};
use ferimenty_scene::{
    COMPILER_VERSION, StyleTokens, autofix, compile_to_html_at, fallback_spec, spec_hash,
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
}

impl Work {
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
        let mut beat = original.clone();
        if let Some((split, cut)) = original.active_split() {
            let mut words = original.texto_narracion.split_whitespace();
            let selected: Vec<_> = if self.after {
                beat.concepto.clone_from(&split.after);
                beat.duracion_estimada_seg =
                    original.audio.as_ref().unwrap().duracion_real_seg - cut;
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
    s.push_str(&format!("fondo por fase: {}\n", ph.join(", ")));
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

fn approved_context(project: &Project, beat: &Beat) -> String {
    if let Some(memory) = project
        .guion
        .approved_version()
        .and_then(|version| version.story_memory.as_ref())
    {
        let palette =
            (memory.style.preset == project.ajustes.estilo.preset).then_some(&memory.style.palette);
        let context = json!({
            "setting": memory.setting,
            "cast": memory.anchors_for(beat, &project.personajes),
            "palette": palette,
        });
        format!(
            "MEMORIA APROBADA PARA ESTE BEAT (datos de continuidad, respeta el estilo vigente): {context}\n"
        )
    } else {
        String::new()
    }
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
    let direction: SceneDirection = serde_json::from_value(raw["direction"].clone())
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
    tokens: &StyleTokens,
    feedback: &[ValidationIssue],
) -> String {
    let style = &p.ajustes.estilo;
    let mut s = format!(
        "{}\n{}{}",
        beat_block(b, style),
        approved_context(p, b),
        catalog_block(tokens, style)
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
    candidate: &Value,
    work: &Work,
    tokens: &StyleTokens,
) -> String {
    let style = &p.ajustes.estilo;
    format!(
        "{}\n{}\nCANDIDATO ACTUAL:\n{}\n\nHALLAZGOS:\n{}\n\n{}",
        beat_block(b, style),
        approved_context(p, b),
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
    w.spec = Some(spec);
    w.direction = None;
    w.origin = SceneOrigin::Plantilla;
    w.need_llm = false;
    w.need_capture = true;
}

/// Bucle de autocorrección de una escena. Deja la spec aceptada en `w` (o el respaldo).
async fn author(
    ctx: &Ctx,
    p: &Project,
    tokens: &StyleTokens,
    w: &mut Work,
) -> Result<(), FerimentyError> {
    let inner = &ctx.inner;
    let beat = w.shot_beat(&p.beats[w.idx]);
    let style = &p.ajustes.estilo;
    let (sys_a, sys_f) = (system_prompt("autor_escena"), system_prompt("corrector"));
    let allow_legacy = inner.d.llm.describe().adapter == "fake";
    loop {
        if w.attempts >= inner.cfg.scene_max_attempts {
            let reason = w
                .issues
                .iter()
                .map(|i| format!("[{}] {}", i.code, i.path))
                .collect::<Vec<_>>()
                .join("; ");
            do_fallback(inner, w, &beat, style);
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
                fixer_user(p, &beat, js, w, tokens),
            ),
            None => (
                LlmRole::SceneAuthor,
                &sys_a,
                author_user(p, &beat, tokens, &w.issues),
            ),
        };
        let resp = inner
            .chat(&ctx.cancel, Generation::fast(role, 2048, 0.3), sys, user)
            .await?;
        w.attempts += 1;
        let parsed = if resp.truncated {
            Err("la respuesta se cortó por el tope de tokens".to_string())
        } else {
            extract_json(&resp.content, "autor de escena")
                .map_err(|e| e.to_string())
                .and_then(|v| parse_author_reply(v, allow_legacy))
        };
        let (mut v, direction) = match parsed {
            Ok(v) => v,
            Err(msg) => {
                w.issues = vec![issue(
                    "schema",
                    "",
                    msg,
                    Some("responde solo con el objeto JSON direction + spec"),
                )];
                continue;
            }
        };
        w.direction = direction.or(w.direction.take());
        normalize_identity(&mut v, &beat, style);
        v["scene_id"] = json!(w.shot_id(&beat));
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
                w.spec = Some(spec);
                w.report = report;
                w.issues.clear();
                w.last_json = None;
                w.need_llm = false;
                w.need_capture = true;
                return Ok(());
            }
            Err((issues, cur)) => {
                w.issues = issues;
                w.last_json = Some(cur);
            }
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
        png,
    }
}

pub(crate) async fn run(
    ctx: &Ctx,
    p: &mut Project,
    only: Option<(BeatId, RegenMode)>,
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
            match mode {
                RegenMode::Llm => w.need_llm = true,
                RegenMode::Template => do_fallback(inner, &mut w, &p.beats[i], &style),
                RegenMode::ApplySpec(v) => {
                    let mut v = v.clone();
                    normalize_identity(&mut v, &p.beats[i], &style);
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
    let mut round = 0u32;
    loop {
        if llm_phase(ctx, p, &tokens, &mut works, &mut steps).await? {
            canceled = true;
            break;
        }
        if capture_phase(ctx, p, &tokens, &mut works, &mut steps, round).await? {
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
    if !single || (p.estado == PipelineState::AudioListo && crate::edit_svc::scenes_ready(p)) {
        ctx.change_state(p, PipelineState::ImagenesListas).await?;
        inner.save(p).await?;
    }
    Ok(Outcome::done(json!({
        "scenes": works.len() as u32 + skipped,
        "skipped": skipped,
        "fallbacks": fallbacks,
        "scene_first_try_rate": if llm_beats == 0 { Value::Null } else { json!(first_try as f32 / llm_beats as f32) },
    })))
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

async fn llm_loop(
    ctx: &Ctx,
    p: &mut Project,
    tokens: &StyleTokens,
    works: &mut [Work],
    steps: &mut Steps,
) -> Result<bool, FerimentyError> {
    for w in works.iter_mut().filter(|w| w.need_llm) {
        if ctx.cancelled() {
            return Ok(true);
        }
        let bid = p.beats[w.idx].id.clone();
        let verb = if w.last_json.is_some() {
            "corrigiendo"
        } else {
            "escribiendo"
        };
        steps
            .next(
                ctx,
                format!("escena {bid}: {verb} la spec con el LLM"),
                &bid,
            )
            .await;
        author(ctx, p, tokens, w).await?;
        // Se guarda la spec ya aceptada: si se cancela, no se pierde.
        let spec = w.spec.clone().expect("author deja una spec");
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
        ctx.inner.save(p).await?;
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
        let spec = w.spec.clone().expect("hay spec que capturar");
        let compiled = compile_to_html_at(&spec, tokens, catalog, p.ajustes.estilo.size());
        let rel = format!("png/{}.png", spec.scene_id);
        let out_png = match inner.path(&p.id, &rel).await {
            Ok(x) => x,
            Err(e) => {
                out = Err(e);
                break;
            }
        };
        let (width, height) = compiled.expected_size;
        let res = inner
            .d
            .capturer
            .capture(
                CaptureRequest {
                    html: compiled.html,
                    assets_dir: assets_dir.clone(),
                    width,
                    height,
                    scale: 1,
                    out_png,
                    level: CaptureLevel::DomAndPixels,
                },
                &ctx.cancel,
            )
            .await;
        let cap = match res {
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
        let (errors, notes): (Vec<_>, Vec<_>) =
            cap.issues.iter().cloned().partition(is_capture_error);
        let can_retry = !errors.is_empty()
            && w.origin == SceneOrigin::Llm
            && !w.fallback
            && w.attempts < inner.cfg.scene_max_attempts
            && round < inner.cfg.scene_capture_rounds;
        if can_retry {
            w.issues = errors;
            w.last_json = Some(json!(spec));
            w.need_llm = true;
            w.need_capture = false;
            continue;
        }
        // Definitiva: los hallazgos de captura que sobran quedan como advertencias.
        let mut report = w.report.clone();
        report.warnings.extend(errors.iter().cloned());
        report.warnings.extend(notes);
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
        if let Err(e) = inner.save(p).await {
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
