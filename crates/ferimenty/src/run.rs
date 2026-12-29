//! Subcomando `run`: crea un proyecto y lo ejecuta de punta a punta (`run_all`), mostrando el
//! progreso por stderr. Equivale a `ejecutar_hasta_ensamblado` del original.

use crate::compose::Built;
use ferimenty_domain::{
    EventKind, FerimentyError, PipelineState, ProjectId, RenderEngine, SceneAuthoring,
    SceneDensity, ScriptEffort, ScriptMode, StoryDepth, VoiceRef,
};
use ferimenty_ports::{ArtifactStore, CreateProject, EventQuery, PipelineService, ProjectService};
use std::path::PathBuf;
use std::time::Duration;

pub struct RunOptions {
    pub prompt: String,
    pub seconds: f32,
    pub speed: f32,
    pub force_approve: bool,
    /// Alias heredado: `fast` = low, `thinking` = medium. Se ignora si hay `effort`.
    pub script_mode: Option<ScriptMode>,
    /// Esfuerzo del guion; `None` = el predeterminado de los proyectos nuevos (bajo).
    pub effort: Option<ScriptEffort>,
    pub story_depth: Option<StoryDepth>,
    /// `None` = el predeterminado de los proyectos nuevos.
    pub scene_authoring: Option<SceneAuthoring>,
    /// `None` = el predeterminado de los proyectos nuevos (`static_png`).
    pub render_engine: Option<RenderEngine>,
    /// Cantidad EXACTA de imágenes; `None` = según la duración (~1 por cada 3 s, de 3 a 200).
    pub nodes: Option<u32>,
    /// Una imagen cada tantos segundos (contrato v15); excluye `nodes`.
    pub rhythm: Option<f32>,
    /// El segmentador decide entre un mínimo y un máximo (contrato v15).
    pub auto_scenes: bool,
}

pub struct RunReport {
    pub project: ProjectId,
    pub state: PipelineState,
    /// Último MP4 de `renders/`, si hay.
    pub mp4: Option<PathBuf>,
}

fn name_from(prompt: &str) -> String {
    let n: String = prompt.chars().take(60).collect();
    if n.trim().is_empty() {
        "Proyecto".into()
    } else {
        n
    }
}

pub async fn run(b: &Built, opts: RunOptions) -> Result<RunReport, FerimentyError> {
    let app = &b.app;
    let mut req = CreateProject {
        nombre: name_from(&opts.prompt),
        prompt_inicial: opts.prompt,
        duracion_objetivo_seg: opts.seconds,
        ajustes: Default::default(),
    };
    if let Some(effort) = opts.effort {
        req.ajustes.esfuerzo = Some(effort);
    } else if let Some(mode) = opts.script_mode {
        // Alias heredado: sin esfuerzo explícito, `modo_guion` decide (fast = bajo, thinking = medio).
        req.ajustes.esfuerzo = Some(ScriptEffort::from_mode(mode));
    }
    req.ajustes.sync_legacy_mode();
    req.ajustes.ritmo_video = Some(opts.speed);
    req.ajustes.profundidad_historia = opts.story_depth;
    if let Some(mode) = opts.scene_authoring {
        req.ajustes.scene_authoring = mode;
    }
    if let Some(engine) = opts.render_engine {
        req.ajustes.render_engine = engine;
    }
    req.ajustes.nodos_objetivo = opts
        .nodes
        .unwrap_or(((opts.seconds / 3.0).round() as u32).clamp(3, 60));
    req.ajustes.densidad = Some(if opts.auto_scenes {
        SceneDensity::Automatico
    } else if let Some(segundos) = opts.rhythm {
        SceneDensity::Ritmo { segundos }
    } else {
        SceneDensity::Cantidad
    });
    if let Some(v) = &b.config.tts.voice {
        req.ajustes.voz = VoiceRef::Builtin(v.clone());
    }
    let id = app.create(req).await?.id;
    eprintln!("proyecto {id}");
    let job = app.run_all(&id, opts.force_approve).await?;

    // Muestra los eventos mientras el job corre.
    let printer = {
        let app = app.clone();
        let id = id.clone();
        tokio::spawn(async move {
            let mut seq = 0;
            loop {
                if let Ok(evs) = EventQuery::since(&app, &id, seq).await {
                    for e in evs {
                        seq = e.seq;
                        match &e.kind {
                            EventKind::Progress { .. } => {}
                            k => eprintln!("  [{}] {k:?}", e.seq),
                        }
                    }
                }
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
        })
    };
    let done = app.wait_job(&job).await;
    printer.abort();
    let done = done?;
    if let Some(e) = done.error {
        return Err(FerimentyError::Internal(format!("job fallido: {e:?}")));
    }
    let state = app.get(&id).await?.estado;
    let mp4 = match b
        .artifacts
        .list_renders(&id)
        .await?
        .into_iter()
        .find(|render| render.nombre.starts_with("video_v"))
    {
        Some(r) => Some(
            b.artifacts
                .resolve(&id, &format!("renders/{}", r.nombre))
                .await?,
        ),
        None => None,
    };
    Ok(RunReport {
        project: id,
        state,
        mp4,
    })
}
