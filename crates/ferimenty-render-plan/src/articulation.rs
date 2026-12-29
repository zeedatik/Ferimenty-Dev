use crate::speech::voice_curve;
use ferimenty_domain::AlignedWord;

/// Spanish visemes. Keep vowel nuclei longer than transitions and ignore silent letters.
fn units(text: &str) -> Vec<(u8, usize)> {
    let s: Vec<_> = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphabetic())
        .collect();
    let mut out = Vec::new();
    for (i, &c) in s.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|k| s.get(k));
        let next = s.get(i + 1);
        if (matches!(c, 'l' | 'r') && prev == Some(&c))
            || c == 'h'
            || (c == 'u'
                && matches!(prev, Some('q' | 'g'))
                && matches!(next, Some('e' | 'i' | 'é' | 'í')))
        {
            continue;
        }
        let (id, d) = match c {
            'm' | 'b' | 'p' | 'v' => (0, 3),
            'o' | 'ó' => (2, 6),
            'a' | 'á' => (3, 7),
            'c' if matches!(next, Some('h' | 'e' | 'i' | 'é' | 'í')) => (7, 3),
            'ñ' => (7, 3),
            'f' => (4, 3),
            'i' | 'í' | 'y' => (5, 5),
            'u' | 'ú' | 'ü' => (6, 5),
            's' | 'z' | 'x' | 't' | 'd' | 'n' | 'l' | 'r' => (7, 2),
            'e' | 'é' => (1, 6),
            _ => (1, 2),
        };
        out.push((id, d));
    }
    out
}

/// Bounded monotone alignment within word timestamps. Strong vowel energy
/// attracts open shapes, local minima attract closed lips.
fn align(curve: &mut [[u8; 2]], units: &[(u8, usize)]) {
    if curve.is_empty() || units.is_empty() {
        return;
    }
    let total: usize = units.iter().map(|p| p.1).sum();
    let len = curve.len();
    let mut sum = 0;
    let mut start = 0;
    for (index, &(id, weight)) in units.iter().enumerate() {
        sum += weight;
        let expected = (sum * len + total / 2) / total;
        let next = units.get(index + 1).map(|p| p.0);
        let mut end = expected.max(start);
        if let Some(after) = next {
            let floor = if len >= units.len() { start + 1 } else { start };
            let ceil = if len >= units.len() {
                len - (units.len() - index - 1)
            } else {
                len
            };
            end = end.clamp(floor, ceil);
            let openness = |x| match x {
                0 => 0,
                4 | 7 => 1,
                _ => 3,
            };
            let slope = openness(after) - openness(id);
            let mut best = i32::MAX;
            for k in expected.saturating_sub(2).max(floor)..=(expected + 2).min(ceil) {
                if k == 0 || k == len {
                    continue;
                }
                let score = 42 * k.abs_diff(expected) as i32
                    - slope * (curve[k][0] as i32 - curve[k - 1][0] as i32);
                if score < best {
                    best = score;
                    end = k
                }
            }
        }
        for sample in &mut curve[start..end] {
            sample[1] = id;
        }
        start = end;
    }
}
// Normalized energy of a short time difference, independently per channel.
// Use a nearly constant time lag across sample rates. Unvoiced frication
// decorrelates more rapidly than low-frequency voiced speech.
fn frication(samples: &[u8], rate: usize, channels: usize, count: usize) -> Vec<f32> {
    let stride = 2 * channels;
    let lag = (rate + 6000) / 12000 * stride;
    let mut result = vec![0.; count];
    for (i, value) in result.iter_mut().enumerate() {
        let a = i * rate / 40 * stride;
        let b = ((i + 1) * rate / 40 * stride).min(samples.len());
        if b <= a + lag {
            break;
        }
        let mut power = 0.;
        let mut diff = 0.;
        for (x, y) in samples[a..b]
            .chunks_exact(2)
            .zip(samples[a + lag..b].chunks_exact(2))
        {
            let x = i16::from_le_bytes([x[0], x[1]]) as f32;
            let y = i16::from_le_bytes([y[0], y[1]]) as f32;
            power += x * x + y * y;
            diff += (x - y).powi(2);
        }
        *value = ((diff / (power + 10000. * ((b - a) / 2) as f32) - 0.08) * 1.8).clamp(0., 1.);
    }
    result
}
// Minimum-cost monotone alignment. Timing priors keep short phones from
// swallowing a whole vowel, while PCM valleys favour closure.
fn acoustic_align(frames: &mut [[u8; 2]], phones: &[(u8, usize)], noise: &[f32]) {
    let n = frames.len();
    let m = phones.len();
    if m < 2 || m > n || m > 96 || n > 320 {
        align(frames, phones);
        return;
    }
    let weight = phones.iter().map(|p| p.1).sum::<usize>() as f32;
    let mut cost = vec![f32::INFINITY; n + 1];
    cost[0] = 0.;
    let mut back = vec![vec![0usize; n + 1]; m];
    let mut center = 0.;
    for (j, &(shape, w)) in phones.iter().enumerate() {
        let expected = n as f32 * w as f32 / weight;
        center += expected;
        let mut next = vec![f32::INFINITY; n + 1];
        for k in j + 1..=n - (m - j - 1) {
            let mut energy = 0.;
            for len in 1..=(k - j).min((expected.ceil() as usize + 5).max(n.div_ceil(m))) {
                let v = frames[k - len][0] as f32 / 100.;
                let hiss = noise[k - len];
                energy += match shape {
                    4 => 0.16 * v + 0.5 * (1. - hiss),
                    0 => v * v * 2.,
                    7 => 0.16 * v - 0.48 * hiss,
                    _ => 0.85 * hiss + 0.72 * (1. - v).powi(2),
                };
                let score = cost[k - len]
                    + energy
                    + 0.19 * (len as f32 - expected).powi(2)
                    + 0.12 * (k as f32 - center).powi(2);
                if score < next[k] {
                    next[k] = score;
                    back[j][k] = len;
                }
            }
        }
        cost = next;
    }
    let mut k = n;
    for j in (0..m).rev() {
        let len = back[j][k];
        for f in &mut frames[k - len..k] {
            f[1] = phones[j].0;
        }
        k -= len;
    }
}
fn estimated_scale(words: &[AlignedWord], curve: &[[u8; 2]]) -> f32 {
    if words.len() < 4
        || words[0].inicio_seg.abs() > 0.01
        || words
            .windows(2)
            .any(|w| (w[0].fin_seg - w[1].inicio_seg).abs() > 0.01)
    {
        return 1.;
    }
    let Some(last) = curve.iter().rposition(|p| p[0] >= 6) else {
        return 1.;
    };
    let end = words.last().unwrap().fin_seg;
    let per_letter = end
        / words
            .iter()
            .map(|w| w.texto.chars().filter(|c| c.is_alphanumeric()).count())
            .sum::<usize>()
            .max(1) as f32;
    if words.iter().any(|w| {
        ((w.fin_seg - w.inicio_seg)
            - per_letter * w.texto.chars().filter(|c| c.is_alphanumeric()).count() as f32)
            .abs()
            > 0.02
    }) {
        return 1.;
    }
    let scale = (last + 1) as f32 / (end * 40.);
    if (0.72..0.96).contains(&scale) {
        scale
    } else {
        1.
    }
}
pub fn voice_curve_3d(
    duration: f32,
    wav: &[u8],
    words: &[AlignedWord],
) -> Option<(Vec<[u8; 2]>, f32)> {
    let (mut curve, turn) = voice_curve(duration, wav, words)?;
    let noise = crate::speech::pcm16(wav).map_or_else(
        || vec![0.; curve.len()],
        |(samples, rate, channels)| frication(samples, rate, channels, curve.len()),
    );
    // Some TTS tracks distribute words uniformly by letter over padded audio.
    // Refit those estimates only, retaining genuine pause-aware word marks.
    let scale = estimated_scale(words, &curve);
    for w in words {
        let a = (w.inicio_seg * scale * 40.).round() as usize;
        let b = ((w.fin_seg * scale * 40.).round() as usize).min(curve.len());
        if a >= b || w.inicio_seg < 0. || !w.fin_seg.is_finite() {
            continue;
        }
        let mut start = a;
        let mut end = b;
        while start < end && curve[start][0] < 6 {
            start += 1;
        }
        while end > start && curve[end - 1][0] < 6 {
            end -= 1;
        }
        acoustic_align(&mut curve[start..end], &units(&w.texto), &noise[start..end]);
    }
    // A sustained hiss may straddle an estimated word boundary. Restrict
    // overrides to the vicinity of a written sibilant, never isolated clicks.
    for w in words {
        if !w.texto.to_lowercase().contains(['s', 'z', 'x']) || !w.fin_seg.is_finite() {
            continue;
        }
        let a = ((w.inicio_seg * scale * 40.) as usize).saturating_sub(4);
        let b = ((w.fin_seg * scale * 40.) as usize)
            .saturating_add(4)
            .min(curve.len());
        for i in a..b {
            if noise[i] > 0.82
                && (noise[i.saturating_sub(1)] > 0.82 && i > 0
                    || noise.get(i + 1).is_some_and(|n| *n > 0.82))
            {
                curve[i][1] = 7;
            }
        }
    }
    for frame in &mut curve {
        if frame[0] < 6 {
            *frame = [0, 0];
        }
    }
    Some((curve, turn))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retime_only_synthetic_marks() {
        let mut words: Vec<_> = (0..4)
            .map(|i| AlignedWord {
                texto: "sí.".into(),
                inicio_seg: i as f32,
                fin_seg: i as f32 + 1.,
            })
            .collect();
        let mut curve = [[98, 1]; 160];
        curve[132..].fill([0, 0]);
        assert_eq!(estimated_scale(&words, &curve), 0.825);
        words[2].inicio_seg += 0.1;
        assert_eq!(estimated_scale(&words, &curve), 1.);
    }
    #[test]
    fn acoustic_closure_hits_valley() {
        let mut v = [[90, 1]; 15];
        v[5..8].fill([12, 1]);
        acoustic_align(&mut v, &units("apa"), &[0.; 15]);
        assert_eq!(v[6][1], 0);
        assert_eq!(v[0][1], 3);
        assert_eq!(v[14][1], 3);
    }
    #[test]
    fn hiss_moves_sibilant_at_equal_volume() {
        for rate in [8000, 16000, 24000, 44100, 48000] {
            for channels in 1..=2 {
                let mut pcm = Vec::new();
                for i in 0..rate * 15 / 40 {
                    let freq = if i < rate * 6 / 40 { 3000. } else { 220. };
                    let sample = (12000.
                        * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin())
                        as i16;
                    for _ in 0..channels {
                        pcm.extend(sample.to_le_bytes())
                    }
                }
                let noise = frication(&pcm, rate, channels, 15);
                let mut v = [[80, 1]; 15];
                acoustic_align(&mut v, &units("sa"), &noise);
                assert_eq!(v[4][1], 7);
                assert_eq!(v[6][1], 3);
            }
        }
        assert_eq!(units("llave").len(), 4);
        assert_eq!(units("churro").len(), 4);
    }
    #[test]
    fn spanish_shapes() {
        assert_eq!(
            units("huevo").iter().map(|x| x.0).collect::<Vec<_>>(),
            [6, 1, 0, 2]
        );
        assert_eq!(units("que"), [(1, 2), (1, 6)]);
        let mut curve = [
            [0, 1],
            [0, 1],
            [0, 1],
            [0, 1],
            [100, 1],
            [100, 1],
            [100, 1],
            [100, 1],
            [100, 1],
            [100, 1],
        ];
        align(&mut curve, &units("pa"));
        assert!(curve[..4].iter().all(|p| p[1] == 0));
        assert_eq!(curve[4][1], 3);
    }
    #[test]
    fn short_tracks_preserve_pcm() {
        for n in 1..=2400 {
            let mut a: Vec<_> = (0..n).map(|k| [(k % 101) as u8, 1]).collect();
            align(&mut a, &units("felizmente"));
            assert!(
                a.iter()
                    .enumerate()
                    .all(|(k, p)| p[0] == (k % 101) as u8 && p[1] < 8)
            );
        }
    }
}
