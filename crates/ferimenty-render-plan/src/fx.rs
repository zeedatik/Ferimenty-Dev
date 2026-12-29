//! Efectos por clip: cámara, transición de entrada y foco (`framing.focus`).
//!
//! Desde el contrato v2, `PlanClip` lleva `camera_move`, `camera_amount`, `transition` y `focus`
//! (ver `docs/contratos/CAMBIO-1.md`).

use ferimenty_domain::{Camera, CameraMove, Framing, PlanClip, PlanShot, TransitionKind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipFx {
    pub movement: CameraMove,
    pub amount: u8,
    pub transition: TransitionKind,
    /// `framing.focus` (0..1): punto que el zoom no debe sacar del cuadro.
    pub focus: (f32, f32),
}

impl Default for ClipFx {
    fn default() -> Self {
        Self {
            movement: CameraMove::None,
            amount: 1,
            transition: TransitionKind::Cut,
            focus: (0.5, 0.5),
        }
    }
}

fn move_name(m: CameraMove) -> &'static str {
    match m {
        CameraMove::None => "none",
        CameraMove::PushIn => "push-in",
        CameraMove::PullOut => "pull-out",
        CameraMove::PanLeft => "pan-left",
        CameraMove::PanRight => "pan-right",
        CameraMove::DriftUp => "drift-up",
        CameraMove::DriftDown => "drift-down",
        CameraMove::ShakeSoft => "shake-soft",
    }
}

fn parse_move(s: &str) -> CameraMove {
    match s {
        "push-in" => CameraMove::PushIn,
        "pull-out" => CameraMove::PullOut,
        "pan-left" => CameraMove::PanLeft,
        "pan-right" => CameraMove::PanRight,
        "drift-up" => CameraMove::DriftUp,
        "drift-down" => CameraMove::DriftDown,
        "shake-soft" => CameraMove::ShakeSoft,
        _ => CameraMove::None,
    }
}

fn trans_name(t: TransitionKind) -> &'static str {
    match t {
        TransitionKind::Cut => "cut",
        TransitionKind::Fade => "fade",
        TransitionKind::Dip => "dip",
        TransitionKind::Whip => "whip",
    }
}

fn parse_trans(s: &str) -> TransitionKind {
    match s {
        "fade" => TransitionKind::Fade,
        "dip" => TransitionKind::Dip,
        "whip" => TransitionKind::Whip,
        _ => TransitionKind::Cut,
    }
}

impl ClipFx {
    pub fn from_scene(
        camera: &Camera,
        transition: TransitionKind,
        framing: Option<&Framing>,
    ) -> Self {
        Self {
            movement: camera.movement,
            amount: camera.amount.clamp(1, 3),
            transition,
            focus: framing.map_or((0.5, 0.5), |f| (f.focus.x, f.focus.y)),
        }
    }

    /// Valor de `PlanClip.camera_move` (kebab-case).
    pub fn camera_move(&self) -> String {
        move_name(self.movement).to_string()
    }

    /// Valor de `PlanClip.transition`.
    pub fn transition_name(&self) -> String {
        trans_name(self.transition).to_string()
    }

    /// Valor de `PlanClip.focus`: `None` si es el centro (por defecto).
    pub fn focus_field(&self) -> Option<(f32, f32)> {
        (self.focus != (0.5, 0.5)).then_some(self.focus)
    }

    /// Etiqueta legible y estable de los efectos, para la clave de caché de clips.
    pub fn cache_tag(&self) -> String {
        let mut s = move_name(self.movement).to_string();
        if self.transition != TransitionKind::Cut {
            s.push_str(&format!("-{}", trans_name(self.transition)));
        }
        if self.focus != (0.5, 0.5) {
            s.push_str(&format!("-{:.2}_{:.2}", self.focus.0, self.focus.1));
        }
        s
    }

    /// Lee los efectos de un `PlanClip` (contrato v2); tolerante con valores desconocidos.
    pub fn from_clip(clip: &PlanClip) -> Self {
        Self {
            movement: parse_move(&clip.camera_move),
            amount: clip.camera_amount.clamp(1, 3),
            transition: parse_trans(&clip.transition),
            focus: clip
                .focus
                .map_or((0.5, 0.5), |(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))),
        }
    }

    pub fn from_shot(shot: &PlanShot) -> Self {
        Self {
            movement: parse_move(&shot.camera_move),
            amount: shot.camera_amount.clamp(1, 3),
            focus: shot
                .focus
                .map_or((0.5, 0.5), |(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))),
            transition: TransitionKind::Cut,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_fields_roundtrip() {
        let fx = ClipFx {
            movement: CameraMove::PushIn,
            amount: 2,
            transition: TransitionKind::Fade,
            focus: (0.4, 0.6),
        };
        let clip = PlanClip {
            tempo: None,
            beat_id: "b".into(),
            png: "a.png".into(),
            wav: "a.wav".into(),
            duration_s: 1.0,
            camera_move: fx.camera_move(),
            camera_amount: fx.amount,
            transition: fx.transition_name(),
            focus: fx.focus_field(),
            cache_key: "k".into(),
            second: None,
            frames_dir: None,
            cut: None,
        };
        assert_eq!(clip.camera_move, "push-in");
        assert_eq!(clip.transition, "fade");
        assert_eq!(clip.focus, Some((0.4, 0.6)));
        assert_eq!(ClipFx::from_clip(&clip), fx);
        assert_eq!(ClipFx::default().focus_field(), None);
        let junk = PlanClip {
            tempo: None,
            camera_move: "garbage".into(),
            camera_amount: 9,
            transition: String::new(),
            focus: None,
            ..clip
        };
        let d = ClipFx::from_clip(&junk);
        assert_eq!(
            (d.amount, d.transition, d.movement),
            (3, TransitionKind::Cut, CameraMove::None)
        );
    }
}
