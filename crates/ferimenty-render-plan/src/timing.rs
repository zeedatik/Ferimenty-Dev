//! Tiempos por beat. Un beat dura lo que su audio, redondeado a frames enteros con redondeo
//! ACUMULADO (el error del total nunca pasa de medio frame, no crece con el número de beats).

pub const DEFAULT_FPS: u32 = 30;

/// Frames de una duración suelta (mínimo 1).
pub fn frames_for(seconds: f32, fps: u32) -> u32 {
    ((f64::from(seconds.max(0.0)) * f64::from(fps)).round() as u32).max(1)
}

/// Frames por beat a partir de las duraciones reales de sus audios.
pub fn snap_frames(audio_secs: &[f32], fps: u32) -> Vec<u32> {
    let mut cum = 0.0f64;
    let mut emitted: i64 = 0;
    audio_secs
        .iter()
        .map(|&s| {
            cum += f64::from(s.max(0.0));
            let boundary = (cum * f64::from(fps)).round() as i64;
            let f = (boundary - emitted).max(1);
            emitted += f;
            f as u32
        })
        .collect()
}

/// Avisos de ritmo (docs/02 E7): beats < 1.5 s o > 8 s.
pub fn timing_warnings(ids: &[String], secs: &[f32]) -> Vec<String> {
    ids.iter()
        .zip(secs)
        .filter_map(|(id, &s)| {
            if s < 1.5 {
                Some(format!("beat {id}: dura {s:.2}s (< 1.5s)"))
            } else if s > 8.0 {
                Some(format!("beat {id}: dura {s:.2}s (> 8s)"))
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cumulative_rounding_keeps_total_within_one_frame() {
        let secs = vec![1.016f32; 40];
        let frames = snap_frames(&secs, 30);
        let total: u32 = frames.iter().sum();
        let exact = 1.016f64 * 40.0 * 30.0;
        assert!(
            (f64::from(total) - exact).abs() <= 1.0,
            "{total} vs {exact}"
        );
    }

    #[test]
    fn never_zero_frames() {
        assert!(snap_frames(&[0.0, 0.001, 2.0], 30).iter().all(|&f| f >= 1));
        assert_eq!(frames_for(0.0, 30), 1);
    }

    #[test]
    fn warns_on_short_and_long() {
        let w = timing_warnings(&["a".into(), "b".into(), "c".into()], &[1.0, 3.0, 9.0]);
        assert_eq!(w.len(), 2);
    }
}
