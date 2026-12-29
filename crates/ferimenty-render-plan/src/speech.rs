//! Curva local de voz a 40 Hz. Sólo se envían números al navegador.
use crate::MotionPlan;
use ferimenty_domain::{AlignedWord, Emotion};

const HZ: usize = 40;

// RIFF puede contener metadatos y relleno entre fmt y data.
pub(super) fn pcm16(bytes: &[u8]) -> Option<(&[u8], usize, usize)> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut rest = bytes.get(12..)?;
    let mut format = None;
    let mut pcm = None;
    while rest.len() >= 8 {
        let len = u32::from_le_bytes(rest[4..8].try_into().ok()?) as usize;
        let block = rest.get(8..8 + len)?;
        match &rest[..4] {
            b"fmt " if len >= 16 => format = Some(block),
            b"data" => {
                pcm = Some(block);
                break;
            }
            _ => {}
        }
        rest = rest.get(8 + len + len % 2..)?;
    }
    let fmt = format?;
    let channels = u16::from_le_bytes([fmt[2], fmt[3]]) as usize;
    let rate = u32::from_le_bytes(fmt[4..8].try_into().ok()?) as usize;
    if fmt[..2] != [1, 0]
        || fmt[14..16] != [16, 0]
        || !(1..=2).contains(&channels)
        || !(8000..=192000).contains(&rate)
    {
        return None;
    }
    Some((pcm?, rate, channels))
}
fn levels(bytes: &[u8], count: usize) -> Option<Vec<f32>> {
    let (pcm, rate, channels) = pcm16(bytes)?;
    let mut energy = vec![0.; count];
    for (i, e) in energy.iter_mut().enumerate() {
        let start = i * rate / HZ * channels * 2;
        let end = ((i + 1) * rate / HZ * channels * 2).min(pcm.len());
        if start >= end {
            break;
        }
        let sum = pcm[start..end]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|v| f32::from(i16::from_le_bytes(*v)).powi(2))
            .sum::<f32>();
        *e = (sum * 2. / (end - start) as f32).sqrt();
    }
    let mut sorted = energy.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let reference = sorted[count * 95 / 100].max(400.);
    for e in &mut energy {
        *e = ((*e / reference - 0.04).max(0.) * 1.1).sqrt().min(1.);
    }
    Some(energy)
}

/// PCM16 energy and estimated lip shapes at 40 Hz, with an interior turn point.
pub fn voice_curve(
    duration_s: f32,
    wav: &[u8],
    words: &[AlignedWord],
) -> Option<(Vec<[u8; 2]>, f32)> {
    if !duration_s.is_finite() || duration_s <= 0. {
        return None;
    }
    let count = (duration_s * HZ as f32).ceil().clamp(1., 2400.) as usize;
    let energy = levels(wav, count);
    if energy.is_none() && words.is_empty() {
        return None;
    }
    let mut shape = vec![1u8; count];
    let mut timed = vec![0.; count];
    let mut turn = 0.5;
    let mut best = 0.;
    let mut prev = 0.;
    for w in words {
        let start = w.inicio_seg;
        let end = w.fin_seg;
        if !start.is_finite() || !end.is_finite() || end <= start || start < 0. {
            continue;
        }
        let mid = (start + prev) * 0.5 / duration_s;
        let score = (start - prev).min(0.6) - (mid - 0.5).abs() * 0.4;
        if prev > 0. && (0.28..0.72).contains(&mid) && score > best {
            best = score;
            turn = mid;
        }
        prev = end;
        let letters: Vec<_> = w
            .texto
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphabetic())
            .collect();
        let from = (start * HZ as f32) as usize;
        let to = ((end * HZ as f32).ceil() as usize).min(count);
        for i in from..to {
            let u = (i - from) as f32 / (to - from) as f32;
            shape[i] = match letters.get((u * letters.len() as f32) as usize) {
                Some('o' | 'ó' | 'u' | 'ú' | 'ü') => 2,
                Some('m' | 'b' | 'p') => 0,
                Some('a' | 'á') => 3,
                _ => 1,
            };
            timed[i] = (u * std::f32::consts::PI).sin().sqrt();
        }
    }
    // Si la alineación no marca pausas, buscar un silencio interior en la señal.
    if best == 0.
        && let Some(samples) = &energy
    {
        let mut start = 0;
        for (i, &level) in samples.iter().enumerate() {
            if level < 0.04 {
                continue;
            }
            let mid = (i + start) as f32 * 0.5 / count as f32;
            let score = (i - start) as f32 / HZ as f32 - (mid - 0.5).abs() * 0.4;
            if start > 0 && i - start >= 3 && (0.28..0.72).contains(&mid) && score > best {
                turn = mid;
                best = score;
            }
            start = i + 1;
        }
    }
    let curve: Vec<[u8; 2]> = energy
        .unwrap_or(timed)
        .into_iter()
        .zip(shape)
        .map(|(amp, s)| [(amp * 100.).round() as u8, s])
        .collect();
    Some((curve, turn))
}

impl MotionPlan {
    pub fn sync_voice(&mut self, wav: &[u8], words: &[AlignedWord], emotion: Emotion) {
        let Some((curve, turn)) = voice_curve(self.duration_s, wav, words) else {
            self.voice = None;
            return;
        };
        let intensity = match emotion {
            Emotion::Calm => 0.55,
            Emotion::Neutral => 1.,
            Emotion::Tension => 1.25,
            Emotion::Humor | Emotion::Revelation => 1.45,
        };
        let brow = match emotion {
            Emotion::Tension => 1.4,
            Emotion::Revelation => -2.8,
            Emotion::Humor => -1.8,
            _ => -0.8,
        };
        self.voice = Some(
            serde_json::json!({"hz":HZ,"curve":curve,"turn":turn,"intensity":intensity,"brow":brow}),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcm_silence_and_voice_are_distinct() {
        let mut wav =
            b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data"
                .to_vec();
        wav.extend(800u32.to_le_bytes());
        wav.extend([0; 400]);
        wav.extend([16; 400]);
        assert_eq!(levels(&wav, 3).unwrap(), [0., 1., 0.]);
        for i in 0..wav.len() {
            assert!(levels(&wav[..i], 3).is_none());
        }
    }
}
