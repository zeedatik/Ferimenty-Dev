//! Efectos por clip: cámara, transición de entrada y foco (`framing.focus`).
//!
//! `PlanClip` (contrato N0) solo lleva `camera_move` y `camera_amount`; la transición y el foco
//! viajan codificados como sufijos de `camera_move` (`"push-in|t=fade|f=0.50,0.55"`) hasta que se
//! apruebe `docs/contratos/CAMBIO-1.md`. Un `camera_move` sin sufijos sigue siendo válido.

use ferimenty_domain::{Camera, CameraMove, Framing, TransitionKind};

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

    /// Valor de `PlanClip.camera_move`.
    pub fn encode(&self) -> String {
        let mut s = move_name(self.movement).to_string();
        if self.transition != TransitionKind::Cut {
            s.push_str(&format!("|t={}", trans_name(self.transition)));
        }
        if self.focus != (0.5, 0.5) {
            s.push_str(&format!("|f={:.2},{:.2}", self.focus.0, self.focus.1));
        }
        s
    }

    /// Inversa de `encode`; tolerante (lo desconocido cae al valor por defecto).
    pub fn decode(camera_move: &str, amount: u8) -> Self {
        let mut parts = camera_move.split('|');
        let mut fx = Self {
            movement: parse_move(parts.next().unwrap_or("none")),
            amount: amount.clamp(1, 3),
            ..Self::default()
        };
        for p in parts {
            if let Some(v) = p.strip_prefix("t=") {
                fx.transition = parse_trans(v);
            } else if let Some(v) = p.strip_prefix("f=")
                && let Some((x, y)) = v.split_once(',')
                && let (Ok(x), Ok(y)) = (x.parse::<f32>(), y.parse::<f32>())
            {
                fx.focus = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
            }
        }
        fx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_roundtrip() {
        let fx = ClipFx {
            movement: CameraMove::PushIn,
            amount: 2,
            transition: TransitionKind::Fade,
            focus: (0.4, 0.6),
        };
        assert_eq!(fx.encode(), "push-in|t=fade|f=0.40,0.60");
        assert_eq!(ClipFx::decode(&fx.encode(), 2), fx);
        assert_eq!(ClipFx::default().encode(), "none");
        assert_eq!(ClipFx::decode("garbage", 9).amount, 3);
    }
}
