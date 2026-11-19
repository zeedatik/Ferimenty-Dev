//! Máquina de estados (docs/14 §3.2). Los 8 estados del original más los retrocesos de `reopen_from`.

use crate::error::FerimentyError;
use crate::model::{PipelineState, Project, Stage, StaleMark};

use PipelineState::*;

/// Todos los estados, en orden de avance del pipeline.
pub const ALL_STATES: [PipelineState; 8] = [
    Borrador,
    GuionGenerado,
    GuionAprobado,
    Segmentado,
    AudioListo,
    ImagenesListas,
    Ensamblado,
    Editado,
];

/// Todas las etapas, en orden de ejecución.
pub const ALL_STAGES: [Stage; 5] = [
    Stage::Script,
    Stage::Segment,
    Stage::Voice,
    Stage::Scenes,
    Stage::Assemble,
];

/// Estados permitidos desde `from` (tabla de docs/14 §3.2).
pub fn allowed_transitions(from: PipelineState) -> &'static [PipelineState] {
    match from {
        Borrador => &[GuionGenerado],
        GuionGenerado => &[GuionGenerado, GuionAprobado],
        GuionAprobado => &[Segmentado, GuionGenerado],
        Segmentado => &[AudioListo, GuionAprobado],
        AudioListo => &[ImagenesListas, Segmentado],
        ImagenesListas => &[Ensamblado, AudioListo],
        Ensamblado => &[Editado, Ensamblado],
        Editado => &[Editado, Ensamblado],
    }
}

pub fn validate_transition(from: PipelineState, to: PipelineState) -> Result<(), FerimentyError> {
    if allowed_transitions(from).contains(&to) {
        Ok(())
    } else {
        Err(FerimentyError::InvalidTransition { from, to })
    }
}

/// Estados desde los que se puede lanzar la etapa.
pub fn required_state_for(stage: Stage) -> &'static [PipelineState] {
    match stage {
        Stage::Script => &[Borrador, GuionGenerado],
        Stage::Segment => &[GuionAprobado],
        Stage::Voice => &[Segmentado],
        Stage::Scenes => &[AudioListo],
        Stage::Assemble => &[ImagenesListas, Ensamblado, Editado],
    }
}

/// Estado al que llega la etapa al terminar bien. `Assemble` devuelve `Ensamblado`; el paso a
/// `Editado` lo decide [`state_after_assemble`] según haya ediciones.
pub fn target_state_of(stage: Stage) -> PipelineState {
    match stage {
        Stage::Script => GuionGenerado,
        Stage::Segment => Segmentado,
        Stage::Voice => AudioListo,
        Stage::Scenes => ImagenesListas,
        Stage::Assemble => Ensamblado,
    }
}

/// Orden de avance (0 = BORRADOR ... 7 = EDITADO) para comparar "más adelante que".
pub fn rank(s: PipelineState) -> u8 {
    ALL_STATES.iter().position(|x| *x == s).unwrap_or(0) as u8
}

/// Estado al que retrocede `reopen_from(stage)`. `None` para `Assemble` (reensamblar no retrocede:
/// `ENSAMBLADO/EDITADO -> ENSAMBLADO` ya está permitido).
pub fn reopen_target(stage: Stage) -> Option<PipelineState> {
    match stage {
        Stage::Script => Some(GuionGenerado),
        Stage::Segment => Some(GuionAprobado),
        Stage::Voice => Some(Segmentado),
        Stage::Scenes => Some(AudioListo),
        Stage::Assemble => None,
    }
}

fn mark(stage: Stage, beat: Option<&str>, artifact: &str) -> StaleMark {
    StaleMark {
        stage,
        beat_id: beat.map(str::to_string),
        artifact: artifact.to_string(),
    }
}

/// Reabre el pipeline desde `stage`: marca obsoleto (NUNCA borra) lo que dependía de esa etapa y
/// mueve `estado` hacia atrás si el proyecto estaba más adelante. Si el proyecto estaba en o antes
/// del destino, el estado no cambia (reabrir no avanza jamás). Los retrocesos de varios pasos
/// (p.ej. `ENSAMBLADO` -> `SEGMENTADO`) están permitidos aquí aunque la tabla de
/// [`validate_transition`] solo cubra pasos unitarios.
///
/// Obsolescencia: se invalida `input_hash` (queda `""`, distinto de cualquier hash recalculado) en
/// el audio y/o PNG; los archivos y metadatos siguen ahí. Marcas devueltas:
/// - `Script`: aprobación del guion, `beats`, `audio`, `png`, `video`.
/// - `Segment`: `beats`, `audio`, `png`, `video`.
/// - `Voice`: `audio`, `video`.   - `Scenes`: `png`, `video`.   - `Assemble`: `video`.
pub fn reopen_from(p: &mut Project, stage: Stage) -> Vec<StaleMark> {
    let mut marks = Vec::new();
    let from_script = stage == Stage::Script;
    let content_changes = matches!(stage, Stage::Script | Stage::Segment);

    if from_script && (p.guion.aprobado_por_usuario || p.guion.version_aprobada.is_some()) {
        p.guion.aprobado_por_usuario = false;
        p.guion.version_aprobada = None;
        marks.push(mark(Stage::Script, None, "approval"));
    }
    // Un proyecto sin avanzar (p.ej. BORRADOR) no tiene nada que reabrir ni marcar.
    let advanced = match reopen_target(stage) {
        Some(t) => rank(p.estado) > rank(t),
        None => rank(p.estado) >= rank(Ensamblado),
    };

    if advanced {
        if content_changes && !p.beats.is_empty() {
            marks.push(mark(Stage::Segment, None, "beats"));
        }
        let touch_audio = content_changes || stage == Stage::Voice;
        let touch_png = content_changes || stage == Stage::Scenes;
        for b in &mut p.beats {
            let id = b.id.as_str().to_string();
            if touch_audio && let Some(a) = b.audio.as_mut() {
                a.input_hash.clear();
                marks.push(mark(Stage::Voice, Some(&id), "audio"));
            }
            if touch_png {
                let scenes = b.escena.iter_mut().chain(
                    b.visual_split
                        .as_mut()
                        .and_then(|split| split.scene_after.as_mut()),
                );
                for png in scenes.filter_map(|scene| scene.png.as_mut()) {
                    png.input_hash.clear();
                    marks.push(mark(Stage::Scenes, Some(&id), "png"));
                }
            }
        }
        if rank(p.estado) >= rank(ImagenesListas) {
            marks.push(mark(Stage::Assemble, None, "video"));
        }
    }

    if let Some(t) = reopen_target(stage)
        && rank(p.estado) > rank(t)
    {
        p.estado = t;
    }
    marks
}

/// Edición de `texto_narracion` de un beat: audio y escena (PNG) quedan obsoletos (docs/14 §3.2).
/// No cambia `estado`; devuelve qué se marcó.
pub fn invalidate_for_narration_edit(p: &mut Project, beat_id: &str) -> Vec<StaleMark> {
    let mut marks = Vec::new();
    if let Some(b) = p.beats.iter_mut().find(|b| b.id.as_str() == beat_id) {
        if let Some(a) = b.audio.as_mut() {
            a.input_hash.clear();
            marks.push(mark(Stage::Voice, Some(beat_id), "audio"));
        }
        if b.visual_split.take().is_some()
            && let Some(scene) = b.escena.as_mut()
        {
            scene.estado = crate::SceneStatus::Pendiente;
        }
        if let Some(png) = b.escena.as_mut().and_then(|e| e.png.as_mut()) {
            png.input_hash.clear();
            marks.push(mark(Stage::Scenes, Some(beat_id), "png"));
        }
    }
    marks
}

/// Edición de la spec de un beat: solo el PNG queda obsoleto.
pub fn invalidate_for_spec_edit(p: &mut Project, beat_id: &str) -> Vec<StaleMark> {
    let mut marks = Vec::new();
    if let Some(b) = p.beats.iter_mut().find(|b| b.id.as_str() == beat_id) {
        let scenes = b.escena.iter_mut().chain(
            b.visual_split
                .as_mut()
                .and_then(|split| split.scene_after.as_mut()),
        );
        for png in scenes.filter_map(|scene| scene.png.as_mut()) {
            png.input_hash.clear();
            marks.push(mark(Stage::Scenes, Some(beat_id), "png"));
        }
    }
    marks
}

/// Estado tras reensamblar: `EDITADO` si hubo ediciones desde el último MP4, si no `ENSAMBLADO`
/// (docs/14 §3.2: "ninguna edición cambia `estado` salvo el re-ensamblado").
pub fn state_after_assemble(edited_since_last_render: bool) -> PipelineState {
    if edited_since_last_render {
        Editado
    } else {
        Ensamblado
    }
}

/// ¿Puede la etapa ejecutarse en el estado actual del proyecto?
pub fn can_run(p: &Project, stage: Stage) -> bool {
    required_state_for(stage).contains(&p.estado)
}

/// Como [`can_run`] pero con el error de contrato (`InvalidTransition` hacia el estado objetivo).
pub fn ensure_can_run(p: &Project, stage: Stage) -> Result<(), FerimentyError> {
    if can_run(p, stage) {
        Ok(())
    } else {
        Err(FerimentyError::InvalidTransition {
            from: p.estado,
            to: target_state_of(stage),
        })
    }
}
