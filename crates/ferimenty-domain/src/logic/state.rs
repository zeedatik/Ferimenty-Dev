//! Máquina de estados (docs/14 §3.2). Firmas congeladas en N0; el slice B las implementa en N1.

use crate::error::FerimentyError;
use crate::model::{PipelineState, Project, Stage, StaleMark};

pub fn validate_transition(_from: PipelineState, _to: PipelineState) -> Result<(), FerimentyError> {
    unimplemented!("N1 (slice B)")
}

pub fn required_state_for(_stage: Stage) -> &'static [PipelineState] {
    unimplemented!("N1 (slice B)")
}

pub fn reopen_from(_p: &mut Project, _stage: Stage) -> Vec<StaleMark> {
    unimplemented!("N1 (slice B)")
}
