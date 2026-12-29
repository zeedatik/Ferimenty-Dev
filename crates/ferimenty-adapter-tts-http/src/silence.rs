//! Recorte de silencios de la voz sintetizada (WAV PCM de 16 bits), antes de alinear las palabras.
//!
//! Qwen deja ~0,35 s al final de cada frase y pausas internas de 0,4 a 0,8 s. Se acortan el inicio,
//! el final y las pausas largas, sin tocar lo que suena: el umbral es relativo al nivel de la voz y
//! cada corte conserva margen a ambos lados y se une con un fundido corto.

/// Márgenes y topes, en segundos.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limits {
    pub lead_s: f32,
    pub tail_s: f32,
    pub max_pause_s: f32,
    /// Respiración que se conserva en unos puntos suspensivos.
    pub ellipsis_pause_s: f32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            lead_s: 0.08,
            tail_s: 0.15,
            max_pause_s: 0.30,
            ellipsis_pause_s: 0.40,
        }
    }
}

const FRAME_S: f32 = 0.01;
const FADE_S: f32 = 0.008;
/// Un tramo es silencio si queda esto por debajo del nivel de la voz (percentil 95 de la energía).
/// Las consonantes suaves (f, s, j) quedan entre 20 y 35 dB por debajo.
const BELOW_VOICE_DB: f32 = 42.0;
const FLOOR_DB: f32 = -65.0;
/// Un ruido aislado en medio de una pausa (respiración, siseo) que nunca llega a esto bajo la voz no
/// parte la pausa en dos.
const FAINT_DB: f32 = 32.0;

struct Pcm {
    rate: u32,
    channels: usize,
    samples: Vec<i16>,
}

fn parse(b: &[u8]) -> Option<Pcm> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let u16_at = |p: usize| u16::from_le_bytes([b[p], b[p + 1]]);
    let u32_at = |p: usize| u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]);
    let (mut pos, mut format) = (12usize, None);
    while pos + 8 <= b.len() {
        let len = u32_at(pos + 4) as usize;
        let body = pos + 8;
        if &b[pos..pos + 4] == b"fmt " && body + 16 <= b.len() {
            format = Some((
                u16_at(body),
                u16_at(body + 2),
                u32_at(body + 4),
                u16_at(body + 14),
            ));
        } else if &b[pos..pos + 4] == b"data" {
            let (kind, channels, rate, bits) = format?;
            if kind != 1 || bits != 16 || channels == 0 || rate == 0 {
                return None;
            }
            let avail = b.len() - body;
            let len = if len == 0 || len > avail { avail } else { len };
            let samples = b[body..body + len - len % (2 * channels as usize)]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&c| i16::from_le_bytes(c))
                .collect();
            return Some(Pcm {
                rate,
                channels: channels as usize,
                samples,
            });
        }
        pos = body + len + (len & 1);
    }
    None
}

fn write(rate: u32, channels: usize, samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let block = (channels * 2) as u32;
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&(channels as u16).to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * block).to_le_bytes());
    b.extend_from_slice(&(block as u16).to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

/// Energía (dBFS) de cada tramo de 10 ms.
fn levels(pcm: &Pcm, frame: usize) -> Vec<f32> {
    pcm.samples
        .chunks(frame * pcm.channels)
        .map(|c| {
            let sum: f64 = c.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
            let rms = (sum / c.len() as f64).sqrt() / 32768.0;
            (20.0 * rms.max(1e-9).log10()) as f32
        })
        .collect()
}

fn ellipses(text: &str) -> (usize, bool) {
    let text = text.replace("...", "…");
    let trimmed = text.trim_end_matches(|c: char| c.is_whitespace() || "\"'»”)".contains(c));
    let trailing = trimmed.ends_with('…');
    let total = text.matches('…').count();
    (total - usize::from(trailing && total > 0), trailing)
}

/// WAV recortado, o `None` si no hay nada que quitar o el formato no es PCM de 16 bits.
pub fn trim(wav: &[u8], text: &str, limits: Limits) -> Option<Vec<u8>> {
    let pcm = parse(wav)?;
    let frame = ((pcm.rate as f32 * FRAME_S) as usize).max(1);
    let db = levels(&pcm, frame);
    let mut sorted = db.clone();
    sorted.sort_by(f32::total_cmp);
    let voice = *sorted.get(sorted.len().saturating_sub(1) * 95 / 100)?;
    let threshold = (voice - BELOW_VOICE_DB).max(FLOOR_DB);
    let first = db.iter().position(|&d| d > threshold)?;
    let last = db.iter().rposition(|&d| d > threshold)?;

    // Tramos sonoros con fuerza suficiente; las pausas internas son lo que queda entre ellos.
    let mut islands: Vec<(usize, usize, f32)> = Vec::new();
    for (i, &d) in db.iter().enumerate().take(last + 1).skip(first) {
        if d > threshold {
            match islands.last_mut() {
                Some(island) if island.1 == i => {
                    island.1 = i + 1;
                    island.2 = island.2.max(d);
                }
                _ => islands.push((i, i + 1, d)),
            }
        }
    }
    let count = islands.len();
    // El primero y el último marcan los bordes y se conservan siempre.
    let strong: Vec<(usize, usize)> = islands
        .iter()
        .enumerate()
        .filter(|&(i, x)| i == 0 || i + 1 == count || x.2 > voice - FAINT_DB)
        .map(|(_, x)| (x.0, x.1))
        .collect();
    let pauses: Vec<(usize, usize)> = strong.windows(2).map(|w| (w[0].1, w[1].0)).collect();
    let (inner_ellipses, final_ellipsis) = ellipses(text);
    // Los puntos suspensivos son las pausas más largas de la frase.
    let mut longest: Vec<usize> = (0..pauses.len()).collect();
    longest.sort_by_key(|&i| std::cmp::Reverse(pauses[i].1 - pauses[i].0));
    longest.truncate(inner_ellipses);

    let total = pcm.samples.len() / pcm.channels;
    let at = |seconds: f32| (seconds * pcm.rate as f32).round() as usize;
    let tail = if final_ellipsis {
        limits.ellipsis_pause_s - limits.lead_s
    } else {
        limits.tail_s
    };
    let begin = (first * frame).saturating_sub(at(limits.lead_s));
    let end = ((last + 1) * frame + at(tail)).min(total);
    // Segmentos que se conservan.
    let mut keep = Vec::new();
    let mut from = begin;
    for (i, &(a, b)) in pauses.iter().enumerate() {
        let max = at(if longest.contains(&i) {
            limits.ellipsis_pause_s
        } else {
            limits.max_pause_s
        });
        let (a, b) = (a * frame, b * frame);
        if b - a > max {
            keep.push((from, a + max / 2));
            from = b - (max - max / 2);
        }
    }
    keep.push((from, end));
    if keep.len() == 1 && begin == 0 && end == total {
        return None;
    }

    let fade = at(FADE_S).max(1);
    let ch = pcm.channels;
    let mut out: Vec<i16> = Vec::with_capacity(pcm.samples.len());
    for &(a, b) in &keep {
        let segment = &pcm.samples[a * ch..b * ch];
        let frames = b - a;
        for (i, s) in segment.iter().enumerate() {
            // Fundido de entrada y salida en cada borde cortado: sin chasquidos.
            let n = i / ch;
            let edge = n.min(frames - 1 - n);
            let gain = (edge as f32 / fade as f32).min(1.0);
            out.push((f32::from(*s) * gain).round() as i16);
        }
    }
    Some(write(pcm.rate, ch, &out))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 24_000;

    /// Alterna silencio y tono: `(segundos, amplitud)`.
    fn wav(parts: &[(f32, f32)]) -> Vec<u8> {
        let mut s = Vec::new();
        for &(seconds, amp) in parts {
            for i in 0..(seconds * RATE as f32) as usize {
                s.push((amp * (i as f32 * 0.07).sin()) as i16);
            }
        }
        write(RATE, 1, &s)
    }

    fn seconds(b: &[u8]) -> f32 {
        let p = parse(b).unwrap();
        p.samples.len() as f32 / p.rate as f32
    }

    #[test]
    fn trims_edges_and_long_pauses_but_keeps_soft_consonants() {
        // Consonante suave (-34 dB respecto a la vocal) al principio y al final.
        let soft = 200.0;
        let input = wav(&[
            (0.3, 0.0),
            (0.1, soft),
            (0.5, 10_000.0),
            (0.7, 0.0),
            (0.5, 10_000.0),
            (0.1, soft),
            (0.35, 0.0),
        ]);
        let out = trim(&input, "Hola. Adiós.", Limits::default()).unwrap();
        let expected = 0.08 + 0.1 + 0.5 + 0.30 + 0.5 + 0.1 + 0.15;
        assert!((seconds(&out) - expected).abs() < 0.03, "{}", seconds(&out));
        let p = parse(&out).unwrap();
        assert_eq!(p.samples.first(), Some(&0));
        assert_eq!(p.samples.last(), Some(&0));
        // Lo sonoro sigue entero: misma energía total salvo los fundidos (que caen en silencio).
        let energy = |p: &Pcm| p.samples.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>();
        assert!((energy(&p) / energy(&parse(&input).unwrap()) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_faint_noise_does_not_split_a_pause() {
        let speech = (0.5, 9_000.0);
        let input = wav(&[speech, (0.3, 0.0), (0.05, 130.0), (0.3, 0.0), speech]);
        let out = trim(&input, "Uno, dos", Limits::default()).unwrap();
        assert!((seconds(&out) - 1.30).abs() < 0.03, "{}", seconds(&out));
    }

    #[test]
    fn ellipses_keep_a_longer_breath() {
        let input = wav(&[(0.5, 9_000.0), (0.8, 0.0), (0.5, 9_000.0)]);
        let plain = seconds(&trim(&input, "Y entonces, nada", Limits::default()).unwrap());
        let breath = seconds(&trim(&input, "Y entonces... nada", Limits::default()).unwrap());
        assert!((breath - plain - 0.10).abs() < 0.001, "{plain} {breath}");
    }

    #[test]
    fn leaves_silence_and_tight_audio_alone() {
        assert!(trim(&wav(&[(1.5, 0.0)]), "", Limits::default()).is_none());
        assert!(trim(&wav(&[(0.5, 9_000.0)]), "Ya.", Limits::default()).is_none());
        assert!(trim(b"no es un wav", "x", Limits::default()).is_none());
    }
}
