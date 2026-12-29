//! Mezcla de audio de un montaje propio. Funciones puras sobre muestras estéreo de 48 kHz: colocación en la
//! línea de tiempo, velocidad y tono que cambian durante la pista, volumen, fundidos, eco, filtros, atenuación
//! bajo la voz, limitador y detección de golpes para sincronizar la imagen con el sonido.

use std::f64::consts::PI;

pub const RATE: u32 = 48_000;
const SR: f64 = RATE as f64;

pub type Frame = [f32; 2];

/// Curva por tramos rectos: `(segundo, valor)` en orden. Fuera de los extremos mantiene el valor del borde.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve(pub Vec<(f64, f64)>);

impl Curve {
    pub fn flat(value: f64) -> Self {
        Self(vec![(0., value)])
    }

    pub fn at(&self, t: f64) -> f64 {
        let points = &self.0;
        let next = points.partition_point(|(x, _)| *x <= t);
        match (next.checked_sub(1).map(|i| points[i]), points.get(next)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0).max(1e-9),
            (Some(a), None) => a.1,
            (None, Some(b)) => b.1,
            (None, None) => 1.,
        }
    }

    /// Integral de 0 a `t`: con una curva de velocidad, cuánto material se ha consumido.
    pub fn area(&self, t: f64) -> f64 {
        let mut total = 0.;
        let mut from = 0.;
        for x in self
            .0
            .iter()
            .map(|(x, _)| *x)
            .filter(|x| *x > 0. && *x < t)
            .chain([t])
        {
            total += (self.at(from) + self.at(x)) / 2. * (x - from);
            from = x;
        }
        total
    }

    /// Instante de salida en el que se ha consumido `amount` de material (velocidad siempre positiva).
    pub fn inverse_area(&self, amount: f64) -> f64 {
        let slowest = self.0.iter().map(|(_, v)| *v).fold(f64::MAX, f64::min);
        let (mut lo, mut hi) = (0., amount.max(0.) / slowest.max(1e-3) + 1.);
        for _ in 0..60 {
            let mid = (lo + hi) / 2.;
            if self.area(mid) < amount {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + hi) / 2.
    }
}

/// Cómo se trata el tono cuando cambia la velocidad.
#[derive(Clone, Debug, PartialEq)]
pub enum Pitch {
    /// Como una cinta o un disco: más rápido, más agudo.
    Follow,
    /// Semitonos sobre el original, sea cual sea la velocidad (`0` lo conserva).
    Semitones(Curve),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Echo {
    pub delay_s: f64,
    pub decay: f64,
    pub repeats: u32,
}

/// Una pista ya decodificada y lista para colocar.
#[derive(Clone, Debug)]
pub struct Track {
    /// Material desde el punto de entrada (`from` ya aplicado).
    pub source: Vec<Frame>,
    pub at_s: f64,
    /// Segundos que suena en la línea de tiempo.
    pub seconds: f64,
    pub speed: Curve,
    pub pitch: Pitch,
    pub gain_db: Curve,
    pub fade_in_s: f64,
    pub fade_out_s: f64,
    /// -1 izquierda, 1 derecha.
    pub pan: f64,
    pub reverse: bool,
    pub repeat: bool,
    pub normalize: bool,
    pub lowpass_hz: Option<f64>,
    pub highpass_hz: Option<f64>,
    pub echo: Option<Echo>,
    /// Decibelios que baja mientras suena una voz.
    pub duck_db: f64,
    pub voice: bool,
}

fn db(v: f64) -> f32 {
    10f64.powf(v / 20.) as f32
}

/// Muestra en una posición fraccionaria (Hermite de 4 puntos).
fn sample(source: &[Frame], position: f64, repeat: bool) -> Frame {
    if source.is_empty() || (!repeat && (position < 0. || position > (source.len() - 1) as f64)) {
        return [0., 0.];
    }
    let base = position.floor();
    let x = (position - base) as f32;
    let get = |offset: i64| -> Frame {
        let i = base as i64 + offset;
        let len = source.len() as i64;
        source[if repeat { i.rem_euclid(len) } else { i.clamp(0, len - 1) } as usize]
    };
    let (a, b, c, d) = (get(-1), get(0), get(1), get(2));
    std::array::from_fn(|k| {
        let (a, b, c, d) = (a[k], b[k], c[k], d[k]);
        let c1 = 0.5 * (c - a);
        let c2 = a - 2.5 * b + 2. * c - 0.5 * d;
        let c3 = 0.5 * (d - a) + 1.5 * (b - c);
        ((c3 * x + c2) * x + c1) * x + b
    })
}

/// Granos solapados: la velocidad decide por dónde va el material y el tono, a qué ritmo se lee cada grano.
/// Cada grano busca, cerca de su sitio, el punto que mejor continúa al anterior para no producir batidos.
fn granular(track: &Track, source: &[Frame], semitones: &Curve, out: &mut [Frame]) {
    const GRAIN: usize = 2880;
    const HOP: usize = GRAIN / 2;
    const SEEK: i64 = 480;
    let mut previous: Option<(f64, f64)> = None;
    let mut start = 0;
    while start < out.len() + HOP {
        let first = start as i64 - HOP as i64;
        let t = first.max(0) as f64 / SR;
        let step = 2f64.powf(semitones.at(t) / 12.);
        let ideal = track.speed.area(t) * SR + (first.min(0) as f64) * step;
        let mut position = ideal;
        if let Some((last, last_step)) = previous {
            let follow = last + HOP as f64 * last_step;
            let mut best = f32::MIN;
            for shift in (-SEEK..=SEEK).step_by(24) {
                let candidate = ideal + shift as f64;
                let (mut dot, mut energy) = (0f32, 1e-6f32);
                for k in (0..HOP).step_by(12) {
                    let a = sample(source, follow + k as f64 * step, track.repeat);
                    let b = sample(source, candidate + k as f64 * step, track.repeat);
                    let (a, b) = (a[0] + a[1], b[0] + b[1]);
                    dot += a * b;
                    energy += b * b;
                }
                let score = dot / energy.sqrt();
                if score > best + 1e-6 {
                    best = score;
                    position = candidate;
                }
            }
        }
        for k in 0..GRAIN {
            let i = first + k as i64;
            if i < 0 || i as usize >= out.len() {
                continue;
            }
            let window = (0.5 - 0.5 * (2. * PI * k as f64 / GRAIN as f64).cos()) as f32;
            let v = sample(source, position + k as f64 * step, track.repeat);
            out[i as usize][0] += v[0] * window;
            out[i as usize][1] += v[1] * window;
        }
        previous = Some((position, step));
        start += HOP;
    }
}

/// Filtro de un polo aplicado dos veces (12 dB por octava).
fn filter(samples: &mut [Frame], hz: f64, high: bool) {
    let k = (1. - (-2. * PI * hz.clamp(10., SR * 0.45) / SR).exp()) as f32;
    for _ in 0..2 {
        let mut low = [0f32; 2];
        for s in samples.iter_mut() {
            for c in 0..2 {
                low[c] += k * (s[c] - low[c]);
                s[c] = if high { s[c] - low[c] } else { low[c] };
            }
        }
    }
}

fn peak(samples: &[Frame]) -> f32 {
    samples
        .iter()
        .flatten()
        .fold(0f32, |m, v| if v.is_finite() { m.max(v.abs()) } else { m })
}

/// La pista procesada, sin colocar. Con eco es más larga que `seconds`.
pub fn render(track: &Track) -> Vec<Frame> {
    let len = (track.seconds.max(0.) * SR).round() as usize;
    let mut out = vec![[0f32; 2]; len];
    let reversed: Vec<Frame>;
    let source: &[Frame] = if track.reverse {
        reversed = track.source.iter().rev().copied().collect();
        &reversed
    } else {
        &track.source
    };
    if source.is_empty() || len == 0 {
        return out;
    }
    match &track.pitch {
        Pitch::Semitones(curve)
            if !(curve.0.iter().all(|p| p.1 == 0.) && track.speed.0.iter().all(|p| p.1 == 1.)) =>
        {
            granular(track, source, curve, &mut out);
        }
        _ => {
            let mut position = 0f64;
            for (i, o) in out.iter_mut().enumerate() {
                *o = sample(source, position, track.repeat);
                position += track.speed.at((i as f64 + 0.5) / SR);
            }
        }
    }
    if let Some(hz) = track.highpass_hz {
        filter(&mut out, hz, true);
    }
    if let Some(hz) = track.lowpass_hz {
        filter(&mut out, hz, false);
    }
    let level = if track.normalize {
        let top = peak(&out);
        if top > 1e-4 { 0.89 / top } else { 1. }
    } else {
        1.
    };
    let (left, right) = (
        (1. - track.pan.clamp(0., 1.)) as f32,
        (1. + track.pan.clamp(-1., 0.)) as f32,
    );
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f64 / SR;
        let mut g = level * db(track.gain_db.at(t));
        // Medio coseno: sin escalón al empezar ni al terminar. Sin fundido, 3 ms evitan el chasquido.
        let fade_in = track.fade_in_s.max(0.003);
        let fade_out = track.fade_out_s.max(0.003);
        for x in [t / fade_in, (track.seconds - t) / fade_out] {
            if x < 1. {
                g *= (0.5 - 0.5 * (PI * x.max(0.)).cos()) as f32;
            }
        }
        *o = [o[0] * g * left, o[1] * g * right];
    }
    if let Some(echo) = &track.echo {
        let gap = (echo.delay_s.clamp(0.01, 5.) * SR) as usize;
        let dry = out.clone();
        out.resize(len + gap * echo.repeats as usize, [0.; 2]);
        for n in 1..=echo.repeats as usize {
            let g = echo.decay.clamp(0., 0.95).powi(n as i32) as f32;
            for (i, s) in dry.iter().enumerate() {
                out[i + gap * n][0] += s[0] * g;
                out[i + gap * n][1] += s[1] * g;
            }
        }
    }
    out
}

fn place(into: &mut [Frame], samples: &[Frame], at_s: f64, gain: impl Fn(usize) -> f32) {
    let at = (at_s * SR).round() as i64;
    for (i, s) in samples.iter().enumerate() {
        let k = at + i as i64;
        if k < 0 {
            continue;
        }
        let Some(o) = into.get_mut(k as usize) else {
            break;
        };
        let g = gain(k as usize);
        o[0] += s[0] * g;
        o[1] += s[1] * g;
    }
}

/// Dónde hay voz (0 a 1), en pasos de 10 ms, con entrada y salida suaves.
fn voice_presence(voice: &[Frame]) -> Vec<f32> {
    const STEP: usize = 480;
    let raw: Vec<f32> = voice
        .chunks(STEP)
        .map(|c| f32::from(u8::from(peak(c) > 0.012)))
        .collect();
    let n = raw.len();
    // Se adelanta 120 ms y aguanta 300 ms para no bombear entre palabras.
    let held: Vec<f32> = (0..n)
        .map(|i| {
            raw[i.saturating_sub(30)..(i + 12).min(n)]
                .iter()
                .fold(0f32, |m, v| m.max(*v))
        })
        .collect();
    let mut level = held.first().copied().unwrap_or(0.);
    held.iter()
        .map(|target| {
            level += (target - level) * 0.12;
            level
        })
        .collect()
}

pub struct Mixed {
    pub master: Vec<Frame>,
    /// Solo la voz, con la misma línea de tiempo: mueve los labios y no lleva música.
    pub voice: Vec<Frame>,
    /// Cuánto tuvo que bajar el limitador en el peor punto (0 = nada).
    pub limited_db: f32,
}

/// Coloca y suma las pistas. Nunca supera -0,7 dBFS.
pub fn mix(tracks: &[Track], seconds: f64, master_db: f64) -> Mixed {
    let len = (seconds.max(0.) * SR).round() as usize;
    let mut voice = vec![[0f32; 2]; len];
    for t in tracks.iter().filter(|t| t.voice) {
        place(&mut voice, &render(t), t.at_s, |_| 1.);
    }
    let presence = if tracks.iter().any(|t| t.duck_db > 0.) {
        voice_presence(&voice)
    } else {
        Vec::new()
    };
    let mut master = voice.clone();
    for t in tracks.iter().filter(|t| !t.voice) {
        let samples = render(t);
        if t.duck_db > 0. {
            place(&mut master, &samples, t.at_s, |k| {
                let p = presence.get(k / 480).copied().unwrap_or(0.);
                db(-t.duck_db * f64::from(p))
            });
        } else {
            place(&mut master, &samples, t.at_s, |_| 1.);
        }
    }
    let g = db(master_db);
    for s in &mut master {
        *s = s.map(|v| if v.is_finite() { v * g } else { 0. });
    }
    let limited_db = limit(&mut master, 0.92);
    Mixed {
        master,
        voice,
        limited_db,
    }
}

/// Limitador con anticipación de 5 ms: baja antes del pico y se recupera despacio, sin recortar la onda.
fn limit(samples: &mut [Frame], ceiling: f32) -> f32 {
    const BLOCK: usize = 48;
    let need: Vec<f32> = samples
        .chunks(BLOCK)
        .map(|c| (ceiling / peak(c).max(1e-9)).min(1.))
        .collect();
    let mut worst = 1f32;
    let mut gain = 1f32;
    let n = need.len();
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..n {
        // El mínimo de los próximos 5 ms y del bloque anterior manda; se recupera un 1 % por milisegundo.
        let ahead = need[i.saturating_sub(1)..(i + 6).min(n)]
            .iter()
            .fold(1f32, |m, v| m.min(*v));
        gain = if ahead < gain { ahead } else { gain + (ahead - gain) * 0.01 };
        worst = worst.min(gain);
        points.push(gain);
    }
    // Suaviza la bajada con la media de los 5 bloques vecinos sin pasar nunca de lo que hace falta.
    for (i, chunk) in samples.chunks_mut(BLOCK).enumerate() {
        let a = if i == 0 { points[0] } else { points[i - 1] };
        let b = points[i];
        let size = chunk.len() as f32;
        for (k, s) in chunk.iter_mut().enumerate() {
            let g = (a + (b - a) * (k as f32 / size)).min(need[i].max(b));
            *s = s.map(|v| (v * g).clamp(-ceiling, ceiling));
        }
    }
    -20. * worst.max(1e-6).log10()
}

/// Golpes de la pista: `(segundo, fuerza 0-1)`. Sirve para pulsos de música y para sonidos sueltos.
pub fn onsets(samples: &[Frame], most: usize) -> Vec<(f64, f32)> {
    const HOP: usize = 480;
    // Diferencias entre muestras: realza el ataque y quita el peso de los graves sostenidos.
    let energy: Vec<f32> = samples
        .chunks(HOP)
        .map(|c| {
            let (mut high, mut all) = (0f32, 0f32);
            for w in c.windows(2) {
                let (a, b) = (w[0][0] + w[0][1], w[1][0] + w[1][1]);
                high += (b - a).powi(2);
                all += b * b;
            }
            (1. + 400. * (high.sqrt() + 0.15 * all.sqrt())).ln()
        })
        .collect();
    let flux: Vec<f32> = (0..energy.len())
        .map(|i| {
            let before = energy[i.saturating_sub(3)..i]
                .iter()
                .fold(f32::MAX, |m, v| m.min(*v));
            if i == 0 { energy[0] } else { (energy[i] - before).max(0.) }
        })
        .collect();
    let top = flux.iter().fold(0f32, |m, v| m.max(*v));
    if top < 0.35 {
        return Vec::new();
    }
    let mut found: Vec<(f64, f32)> = Vec::new();
    for i in 0..flux.len() {
        let near = &flux[i.saturating_sub(4)..(i + 5).min(flux.len())];
        let wide = &flux[i.saturating_sub(25)..(i + 26).min(flux.len())];
        let mean = wide.iter().sum::<f32>() / wide.len() as f32;
        let is_peak = near.iter().all(|v| *v <= flux[i]);
        if !is_peak || flux[i] < 0.18 * top || flux[i] < 1.6 * mean {
            continue;
        }
        let t = i as f64 * HOP as f64 / SR;
        if found.last().is_none_or(|(last, _)| t - last >= 0.08) {
            found.push((t, flux[i] / top));
        }
    }
    if found.len() > most {
        let mut by_strength: Vec<f32> = found.iter().map(|f| f.1).collect();
        by_strength.sort_by(|a, b| b.total_cmp(a));
        let floor = by_strength[most - 1];
        found.retain(|f| f.1 >= floor);
        found.truncate(most);
    }
    found
}

/// PCM float32 entrelazado (lo que entrega FFmpeg) a muestras.
pub fn from_f32le(bytes: &[u8]) -> Vec<Frame> {
    let v = |b: &[u8]| {
        let x = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if x.is_finite() { x } else { 0. }
    };
    bytes
        .chunks_exact(8)
        .map(|b| [v(&b[..4]), v(&b[4..])])
        .collect()
}

/// WAV PCM de 16 bits. `mono` suma los canales (la voz que mueve los labios).
pub fn wav16(samples: &[Frame], mono: bool) -> Vec<u8> {
    let channels: u16 = if mono { 1 } else { 2 };
    let size = samples.len() as u32 * u32::from(channels) * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * u32::from(channels) * 2).to_le_bytes());
    out.extend((channels * 2).to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    let mut put = |v: f32| out.extend(((v.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes());
    for s in samples {
        if mono {
            put((s[0] + s[1]) / 2.);
        } else {
            put(s[0]);
            put(s[1]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, seconds: f64, amp: f32) -> Vec<Frame> {
        (0..(seconds * SR) as usize)
            .map(|i| {
                let v = (2. * PI * hz * i as f64 / SR).sin() as f32 * amp;
                [v, v]
            })
            .collect()
    }

    fn track(source: Vec<Frame>, seconds: f64) -> Track {
        Track {
            source,
            at_s: 0.,
            seconds,
            speed: Curve::flat(1.),
            pitch: Pitch::Follow,
            gain_db: Curve::flat(0.),
            fade_in_s: 0.,
            fade_out_s: 0.,
            pan: 0.,
            reverse: false,
            repeat: false,
            normalize: false,
            lowpass_hz: None,
            highpass_hz: None,
            echo: None,
            duck_db: 0.,
            voice: false,
        }
    }

    /// Frecuencia por cruces por cero.
    fn pitch_of(s: &[Frame]) -> f64 {
        let n = s.windows(2).filter(|w| w[0][0] <= 0. && w[1][0] > 0.).count();
        n as f64 * SR / s.len() as f64
    }

    fn slice(s: &[Frame], a: f64, b: f64) -> &[Frame] {
        &s[(a * SR) as usize..(b * SR) as usize]
    }

    #[test]
    fn a_speed_curve_consumes_its_area_and_can_be_inverted() {
        let c = Curve(vec![(0., 1.), (2., 3.), (4., 1.)]);
        assert!((c.at(1.) - 2.).abs() < 1e-9);
        assert!((c.area(4.) - 8.).abs() < 1e-9);
        assert!((c.area(5.) - 9.).abs() < 1e-9);
        assert!((c.inverse_area(8.) - 4.).abs() < 1e-6);
    }

    #[test]
    fn following_the_speed_raises_the_pitch_progressively() {
        let mut t = track(tone(440., 8., 0.5), 4.);
        t.speed = Curve(vec![(0., 1.), (4., 2.)]);
        let out = render(&t);
        assert_eq!(out.len(), 4 * RATE as usize);
        assert!((pitch_of(slice(&out, 0., 0.4)) - 462.).abs() < 12.);
        assert!((pitch_of(slice(&out, 3.6, 4.)) - 858.).abs() < 15.);
    }

    #[test]
    fn speed_and_pitch_are_independent() {
        let mut t = track(tone(440., 8., 0.5), 4.);
        t.speed = Curve::flat(1.6);
        t.pitch = Pitch::Semitones(Curve::flat(0.));
        let kept = render(&t);
        assert!((pitch_of(slice(&kept, 0.5, 3.5)) - 440.).abs() < 12., "{}", pitch_of(slice(&kept, 0.5, 3.5)));
        // Sin batidos: el nivel se mantiene parejo.
        let level: Vec<f32> = slice(&kept, 0.5, 3.5).chunks(4800).map(peak).collect();
        assert!(level.iter().all(|v| (0.4..0.62).contains(v)), "{level:?}");
        t.speed = Curve::flat(1.);
        t.pitch = Pitch::Semitones(Curve::flat(12.));
        assert!((pitch_of(slice(&render(&t), 0.5, 3.5)) - 880.).abs() < 20.);
    }

    #[test]
    fn tracks_are_placed_faded_and_never_clip() {
        let mut a = track(tone(200., 3., 0.9), 2.);
        a.at_s = 1.;
        a.fade_in_s = 0.5;
        let b = Track { at_s: 1.5, ..track(tone(210., 3., 0.9), 1.) };
        let m = mix(&[a, b], 4., 0.);
        assert_eq!(m.master.len(), 4 * RATE as usize);
        assert_eq!(peak(slice(&m.master, 0., 0.99)), 0.);
        assert!(peak(slice(&m.master, 1., 1.05)) < 0.1);
        let top = peak(&m.master);
        assert!(top <= 0.92 && top > 0.7, "{top}");
        assert!(m.limited_db > 3.);
        assert_eq!(peak(slice(&m.master, 3.01, 4.)), 0.);
    }

    #[test]
    fn music_ducks_under_the_voice_and_the_voice_stem_is_clean() {
        let voice = Track { at_s: 2., voice: true, ..track(tone(300., 1., 0.3), 1.) };
        let music = Track { duck_db: 12., ..track(tone(90., 5., 0.4), 5.) };
        let m = mix(&[voice, music], 5., 0.);
        assert_eq!(peak(slice(&m.voice, 0., 1.9)), 0.);
        assert!(peak(slice(&m.master, 0.2, 1.5)) > 0.38);
        // Bajo la voz quedan 0,3 de voz y 0,1 de música.
        assert!(peak(slice(&m.master, 2.3, 2.9)) < 0.45);
        assert!(peak(slice(&m.master, 4.3, 4.9)) > 0.35);
    }

    #[test]
    fn echo_reverse_and_filters() {
        let mut click = vec![[0f32; 2]; 4800];
        click[0] = [0.8, 0.8];
        click[1] = [0.8, 0.8];
        let mut t = track(click, 0.1);
        t.reverse = true;
        let r = render(&t);
        assert!(peak(&r[..2000]) < 1e-6);
        let mut t = track(tone(1000., 1., 0.5), 0.2);
        t.echo = Some(Echo { delay_s: 0.5, decay: 0.5, repeats: 2 });
        let e = render(&t);
        assert_eq!(e.len(), (1.2 * SR) as usize);
        assert!((peak(slice(&e, 0.55, 0.65)) - 0.25).abs() < 0.02);
        let mut low = track(tone(5000., 1., 0.5), 1.);
        low.lowpass_hz = Some(300.);
        assert!(peak(slice(&render(&low), 0.2, 0.9)) < 0.02);
        low.lowpass_hz = None;
        low.highpass_hz = Some(300.);
        assert!(peak(slice(&render(&low), 0.2, 0.9)) > 0.4);
    }

    #[test]
    fn hits_are_found_where_they_sound() {
        let mut s = tone(110., 4., 0.05);
        for at in [0.5, 1.25, 2.75] {
            let start = (at * SR) as usize;
            for k in 0..4800 {
                let v = ((k as f64 * 0.9).sin() * (-(k as f64) / 900.).exp()) as f32 * 0.7;
                s[start + k][0] += v;
                s[start + k][1] += v;
            }
        }
        let hits: Vec<f64> = onsets(&s, 32).into_iter().filter(|h| h.1 > 0.4 && h.0 > 0.05).map(|h| h.0).collect();
        assert_eq!(hits.len(), 3, "{hits:?}");
        for (a, b) in hits.iter().zip([0.5, 1.25, 2.75]) {
            assert!((a - b).abs() < 0.021, "{hits:?}");
        }
        assert!(onsets(&vec![[0.; 2]; 48000], 32).is_empty());
    }

    #[test]
    fn the_wav_has_a_valid_header() {
        let w = wav16(&[[0.5, -0.5], [1., 1.]], false);
        assert_eq!(w.len(), 52);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(i16::from_le_bytes([w[44], w[45]]), 16384);
        assert_eq!(wav16(&[[0.5, -0.5]], true)[44..46], [0, 0]);
    }
}
