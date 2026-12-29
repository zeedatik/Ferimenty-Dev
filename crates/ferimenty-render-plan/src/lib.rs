//! ferimenty-render-plan: lógica pura del ensamblado (docs/14 §2, §4.2 N2b, §6.3).
//!
//! Sin procesos, red ni reloj: calcula tiempos por beat (frames enteros), agrupa subtítulos,
//! genera el `.ass`, construye el `RenderPlan` y los argv de ffmpeg/ffprobe. El adaptador
//! `adapter-ffmpeg` solo los ejecuta.

pub mod actions;
pub mod argv;
pub mod captions;
pub mod continuity;
pub mod fx;
pub mod mix;
pub mod motion;
pub mod parts;
pub mod plan;
pub mod probe;
mod speech;
mod articulation;
pub use articulation::voice_curve_3d;
pub use speech::voice_curve;
pub mod timing;

pub use argv::{
    ClipJob, SecondClipJob, SubtitleFilter, assemble_argv, assemble_argv_with, clip_argv, concat_list_text,
    ffprobe_argv, silence_argv, subtitles_filter,
};
pub use captions::{
    CaptionGroup, CaptionStyle, TextCue, build_groups, count_events, generate_ass, group_words, slice_ass,
};
pub use fx::ClipFx;
pub use motion::{
    Emphasis, Entrance, MOTION_VERSION, MotionPlan, animate_html, motion_for_spec, motion_tag,
};
pub use parts::split_parts;
pub use plan::{BeatInput, BuiltPlan, CutInput, MotionInput, PlanInput, SecondImage, build_plan};
pub use probe::{count_black_intervals, parse_ffprobe};
pub use timing::{DEFAULT_FPS, frames_for, snap_frames, timing_warnings};
