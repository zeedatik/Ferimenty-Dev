//! Vista de estado del pipeline (docs/14 §3.8).

use crate::core::App;
use ferimenty_domain::logic::hash::{audio_is_stale, png_is_stale};
use ferimenty_domain::logic::state::{ALL_STAGES, rank, target_state_of};
use ferimenty_domain::{
    BeatStatus, FerimentyError, Job, JobStatus, PipelineState, PipelineStatus, ProjectId, Stage,
    StageProgress, StageRunState, StageStatus,
};
use ferimenty_scene::COMPILER_VERSION;
use serde_json::json;

fn job_stage(j: &Job) -> Option<Stage> {
    j.stage.or_else(|| {
        j.result
            .as_ref()
            .and_then(|r| serde_json::from_value::<Stage>(r.get("stage")?.clone()).ok())
    })
}

fn snake(v: serde_json::Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

impl App {
    pub(crate) async fn build_status(
        &self,
        id: &ProjectId,
    ) -> Result<PipelineStatus, FerimentyError> {
        let inner = &self.inner;
        let p = inner.load(id).await?;
        let run = inner.running_of(id);
        let jobs = inner
            .d
            .jobs
            .list_by_project(id, 30)
            .await
            .unwrap_or_default();
        let assembled = inner.last_assembled_version(id).await;
        let imported = self.imported_render(id).await;
        let montage = crate::montage_svc::has_montage(inner, id).await;
        let tts_v = inner.d.tts.version();
        let stale_audio = p
            .beats
            .iter()
            .any(|b| audio_is_stale(b, &p.ajustes, &tts_v));
        let stale_png = p
            .beats
            .iter()
            .any(|b| png_is_stale(b, &p.ajustes, COMPILER_VERSION));
        let active_stage = run.as_ref().map(|r| r.active.lock().unwrap().etapa);

        let mut etapas = Vec::new();
        for stage in ALL_STAGES {
            let done = rank(p.estado) >= rank(target_state_of(stage));
            let running = active_stage == Some(stage);
            let last = jobs.iter().find(|j| job_stage(j) == Some(stage));
            let estado = if running {
                StageRunState::EnCurso
            } else if done {
                StageRunState::Hecha
            } else {
                match last.map(|j| j.status) {
                    Some(JobStatus::Failed) => StageRunState::Fallida,
                    Some(JobStatus::Canceled) => StageRunState::Cancelada,
                    _ if stage == Stage::Segment && p.estado == PipelineState::GuionGenerado => {
                        StageRunState::Bloqueada
                    }
                    _ => StageRunState::Pendiente,
                }
            };
            let obsoleta = match stage {
                Stage::Voice => stale_audio && done,
                Stage::Scenes => stale_png && done,
                Stage::Assemble => {
                    done && (stale_audio || stale_png || assembled.is_some_and(|v| p.version > v))
                }
                _ => false,
            };
            let n_audio = p.beats.iter().filter(|b| b.audio.is_some()).count();
            let n_scene: usize = p
                .beats
                .iter()
                .map(|b| {
                    let first = b.escena.as_ref().and_then(|e| e.png.as_ref());
                    let second = b
                        .active_split()
                        .and_then(|(split, _)| split.scene_after.as_ref()?.png.as_ref());
                    usize::from(first.is_some()) + usize::from(second.is_some())
                })
                .sum();
            let detalle = match stage {
                Stage::Script if done => Some(format!("{} versiones", p.guion.versiones.len())),
                Stage::Segment if done => Some(format!("{} nodos", p.beats.len())),
                Stage::Voice if n_audio > 0 => Some(format!("{n_audio}/{} audios", p.beats.len())),
                Stage::Scenes if n_scene > 0 => Some(match p.ajustes.densidad {
                    Some(ferimenty_domain::SceneDensity::Automatico) | None => {
                        format!("{n_scene} PNG · máximo {}", p.ajustes.nodos_objetivo)
                    }
                    Some(_) => format!("{n_scene} de {} PNG", p.ajustes.nodos_objetivo),
                }),
                Stage::Scenes | Stage::Assemble if done && imported => {
                    Some("video importado".into())
                }
                Stage::Scenes | Stage::Assemble if montage => Some("montaje propio".into()),
                _ => None,
            };
            let progreso = if running {
                run.as_ref()
                    .and_then(|r| *r.progress.lock().unwrap())
                    .map(|(paso, total)| StageProgress { paso, total })
            } else {
                None
            };
            etapas.push(StageStatus {
                etapa: stage,
                estado,
                obsoleta,
                detalle,
                progreso,
            });
        }

        // Con 3D vigente mandan sus escenas: lo que diga la imagen 2D no es un aviso para la persona.
        let covered = crate::scene3d::covered(inner, &p).await;
        let nodos = p
            .beats
            .iter()
            .map(|b| {
                let a_stale = audio_is_stale(b, &p.ajustes, &tts_v);
                let s_stale = png_is_stale(b, &p.ajustes, COMPILER_VERSION);
                let three_d = covered.contains(&b.id.to_string()) && b.escena.is_some();
                BeatStatus {
                    id: b.id.to_string(),
                    audio: match (&b.audio, a_stale) {
                        (None, _) => "pendiente",
                        (Some(_), true) => "obsoleta",
                        _ => "lista",
                    }
                    .into(),
                    escena: b.escena.as_ref().map_or("pendiente".into(), |e| {
                        if three_d {
                            "capturada".into()
                        } else {
                            snake(json!(e.estado))
                        }
                    }),
                    obsoleto: a_stale || s_stale,
                    errores: b
                        .escena
                        .as_ref()
                        .filter(|_| !three_d)
                        .and_then(|e| e.informe.as_ref())
                        .map_or(0, |r| r.errors.len() as u32),
                }
            })
            .collect();

        let job_activo = run.as_ref().map(|r| r.active.lock().unwrap().clone());
        let siguientes_pasos = if let Some(s) = active_stage {
            vec![format!(
                "Esperar a que termine la etapa {}",
                snake(json!(s))
            )]
        } else {
            match p.estado {
                PipelineState::Borrador => vec![
                    "POST /etapas/guion para generar el guion".into(),
                    "o enviar el guion propio (submit_script)".into(),
                ],
                PipelineState::GuionGenerado => {
                    vec!["Revisar el guion y aprobar una versión (POST /guion/aprobar)".into()]
                }
                PipelineState::GuionAprobado => vec!["POST /etapas/segmentar".into()],
                PipelineState::Segmentado => vec!["POST /etapas/audio".into()],
                PipelineState::AudioListo
                    if p.ajustes.animacion == Some(ferimenty_domain::Animation::ThreeD) =>
                {
                    vec!["Entregar y aprobar las escenas 3D (tu IA de pago); después, ensamblar".into()]
                }
                PipelineState::AudioListo => vec!["POST /etapas/imagenes".into()],
                PipelineState::ImagenesListas => vec!["POST /etapas/ensamblar".into()],
                PipelineState::Ensamblado | PipelineState::Editado => vec![
                    "Ver el video en /renders".into(),
                    "Editar beats y volver a POST /etapas/ensamblar".into(),
                ],
            }
        };
        Ok(PipelineStatus {
            estado: p.estado,
            version: p.version,
            etapas,
            nodos,
            job_activo,
            siguientes_pasos,
        })
    }
}
