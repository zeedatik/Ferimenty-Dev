//! Subtítulos: agrupación en 2-4 palabras y generación de `.ass` con la palabra activa en caja
//! (docs/02 E7; un evento por palabra activa, un grupo visible a la vez).

use ferimenty_domain::logic::input;
use ferimenty_domain::{AlignedWord, Aspect};

/// Separación mínima entre inicios de palabra (evita eventos de duración cero).
const MIN_STEP: f64 = 0.04;

#[derive(Clone, Debug, PartialEq)]
pub struct CaptionStyle {
    pub font: String,
    /// Máx. de palabras por grupo (2-4; 1 = estilo C, una palabra a la vez).
    pub max_words: usize,
    pub uppercase: bool,
    /// Color de la caja de la palabra activa en `RRGGBB`.
    pub active_rgb: String,
    /// Arriba (estilo B) en vez de abajo.
    pub top: bool,
}

impl Default for CaptionStyle {
    fn default() -> Self {
        Self {
            font: "Arial".into(),
            max_words: 4,
            uppercase: false,
            active_rgb: "E0405A".into(),
            top: false,
        }
    }
}

/// Grupo visible a la vez. Tiempos GLOBALES (segundos desde el inicio del video).
#[derive(Clone, Debug, PartialEq)]
pub struct CaptionGroup {
    pub words: Vec<AlignedWord>,
    pub start_s: f64,
    pub end_s: f64,
}

fn is_hard_stop(w: &str) -> bool {
    w.trim_end_matches(['"', '\'', ')', '»', '”'])
        .ends_with(['.', '!', '?', '…', ';', ':'])
}

/// Parte una secuencia en grupos de 2..=`max` palabras: corta tras puntuación fuerte, equilibra
/// los tamaños dentro de cada tramo y evita palabras huérfanas.
pub fn group_words(words: &[AlignedWord], max: usize) -> Vec<Vec<AlignedWord>> {
    let max = max.clamp(1, 4);
    // 1) tramos por puntuación fuerte
    let mut segs: Vec<Vec<&AlignedWord>> = vec![vec![]];
    for w in words {
        segs.last_mut().expect("tramo").push(w);
        if is_hard_stop(&w.texto) {
            segs.push(vec![]);
        }
    }
    segs.retain(|s| !s.is_empty());
    // 2) fusionar tramos de 1 palabra con el vecino si cabe
    let mut merged: Vec<Vec<&AlignedWord>> = vec![];
    for s in segs {
        match merged.last_mut() {
            Some(prev)
                if max > 1 && (s.len() == 1 || prev.len() == 1) && prev.len() + s.len() <= max =>
            {
                prev.extend(s)
            }
            _ => merged.push(s),
        }
    }
    // 3) equilibrar cada tramo
    let mut out = vec![];
    for s in merged {
        let n = s.len();
        let groups = n.div_ceil(max);
        let (base, extra) = (n / groups, n % groups);
        let mut it = s.into_iter();
        for g in 0..groups {
            let size = base + usize::from(g < extra);
            out.push(it.by_ref().take(size).cloned().collect());
        }
    }
    out
}

/// Palabras locales al beat -> saneadas (monótonas, dentro de `[0, dur]`, con paso mínimo).
fn sanitize(words: &[AlignedWord], dur: f64) -> Vec<(f64, f64, &AlignedWord)> {
    let n = words.len();
    let mut prev = 0.0f64;
    let mut v: Vec<(f64, f64, &AlignedWord)> = Vec::with_capacity(n);
    for (k, w) in words.iter().enumerate() {
        let max_start = (dur - MIN_STEP * (n - k) as f64).max(0.0);
        let s = f64::from(w.inicio_seg).clamp(prev, prev.max(max_start));
        let e = f64::from(w.fin_seg).max(s).min(dur);
        prev = s;
        v.push((s, e.max(s), w));
    }
    v
}

/// Construye los grupos globales. Cada beat aporta `(offset_s, duración_s, palabras locales)`.
/// Garantiza `grupo[i].end_s <= grupo[i+1].start_s` y `start_s < end_s`.
pub fn build_groups(beats: &[(f64, f64, &[AlignedWord])], max: usize) -> Vec<CaptionGroup> {
    let mut groups: Vec<CaptionGroup> = vec![];
    for &(offset, dur, words) in beats {
        if words.is_empty() {
            continue;
        }
        let san = sanitize(words, dur);
        let fixed: Vec<AlignedWord> = san
            .iter()
            .map(|&(s, e, w)| AlignedWord {
                texto: w.texto.clone(),
                inicio_seg: (offset + s) as f32,
                fin_seg: (offset + e) as f32,
            })
            .collect();
        // los f64 exactos se recuperan por índice, no por el f32
        let mut idx = 0usize;
        for g in group_words(&fixed, max) {
            let first = idx;
            idx += g.len();
            let start = offset + san[first].0;
            let end_raw = offset + san[idx - 1].1;
            let end = end_raw.max(start + MIN_STEP).min(offset + dur);
            groups.push(CaptionGroup {
                words: g,
                start_s: start,
                end_s: end.max(start),
            });
        }
    }
    // sin solapes entre grupos consecutivos
    for i in 1..groups.len() {
        let next_start = groups[i].start_s;
        if groups[i - 1].end_s > next_start {
            groups[i - 1].end_s = next_start;
        }
    }
    groups
}

fn ass_time(t: f64) -> String {
    let cs = (t.max(0.0) * 100.0).round() as u64;
    format!(
        "{}:{:02}:{:02}.{:02}",
        cs / 360_000,
        cs / 6000 % 60,
        cs / 100 % 60,
        cs % 100
    )
}

fn escape_ass(s: &str, upper: bool) -> String {
    // ENT-3: sin controles ni marcas bidi; sin llaves ni barras invertidas (override tags de ASS).
    let s: String = input::sanitize_display(s)
        .chars()
        .map(|c| match c {
            '{' => '(',
            '}' => ')',
            '\\' | '\n' | '\r' => ' ',
            c => c,
        })
        .collect();
    if upper { s.to_uppercase() } else { s }
}

/// BGR de `RRGGBB` para ASS (`&HBBGGRR&`).
fn bgr(rgb: &str) -> String {
    let rgb = if rgb.len() == 6 && rgb.chars().all(|c| c.is_ascii_hexdigit()) {
        rgb
    } else {
        "E0405A"
    };
    format!("{}{}{}", &rgb[4..6], &rgb[2..4], &rgb[0..2])
}

/// Genera el `.ass` completo. `canvas` = lienzo en píxeles (PlayRes).
pub fn generate_ass(
    groups: &[CaptionGroup],
    canvas: (u32, u32),
    aspect: Aspect,
    style: &CaptionStyle,
) -> String {
    let (w, h) = canvas;
    let (size_pct, margin_pct) = match (aspect, style.top) {
        (Aspect::Vertical, false) => (0.038, 0.24), // zona 70-76 % (docs/02)
        (Aspect::Vertical, true) => (0.038, 0.10),
        (Aspect::Square | Aspect::Portrait, false) => (0.045, 0.12),
        (Aspect::Square | Aspect::Portrait, true) => (0.045, 0.10),
        (Aspect::Horizontal, false) => (0.06, 0.10),
        (Aspect::Horizontal, true) => (0.06, 0.08),
    };
    let size = (f64::from(h) * size_pct).round() as u32;
    let margin_v = (f64::from(h) * margin_pct).round() as u32;
    let align = if style.top { 8 } else { 2 };
    let font: String = style
        .font
        .chars()
        .filter(|c| *c != ',' && !c.is_control())
        .collect();
    let mut out = format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: {w}\nPlayResY: {h}\nWrapStyle: 2\nScaledBorderAndShadow: yes\n\n\
[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
Style: Default,{font},{size},&H00FFFFFF,&H00FFFFFF,&H00101010,&H00000000,-1,0,0,0,100,100,0,0,1,4,0,{align},60,60,{margin_v},1\n\n\
[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
    );
    let box_color = bgr(&style.active_rgb);
    for g in groups {
        let n = g.words.len();
        for (k, _) in g.words.iter().enumerate() {
            let s = f64::from(g.words[k].inicio_seg).max(g.start_s);
            let s = if k == 0 { g.start_s } else { s };
            let e = if k + 1 < n {
                f64::from(g.words[k + 1].inicio_seg)
            } else {
                g.end_s
            };
            let e = e.min(g.end_s);
            if e <= s {
                continue;
            }
            let mut text = String::new();
            for (j, w) in g.words.iter().enumerate() {
                if j > 0 {
                    text.push(' ');
                }
                let t = escape_ass(&w.texto, style.uppercase);
                if j == k {
                    text.push_str(&format!("{{\\3c&H{box_color}&\\bord14}}{t}{{\\r}}"));
                } else {
                    text.push_str(&t);
                }
            }
            out.push_str(&format!(
                "Dialogue: 0,{},{},Default,,0,0,0,,{text}\n",
                ass_time(s),
                ass_time(e)
            ));
        }
    }
    out
}

/// Número de eventos `Dialogue` (uno por palabra activa).
pub fn count_events(ass: &str) -> usize {
    ass.lines()
        .filter(|l| l.starts_with("Dialogue: 0,"))
        .count()
}

/// Texto escrito a mano en un montaje, con tiempos locales al tramo.
#[derive(Clone, Debug, PartialEq)]
pub struct TextCue {
    pub text: String,
    pub start_s: f64,
    pub end_s: f64,
    /// `top`, `center` o `bottom`.
    pub place: String,
    /// Tamaño respecto al de los subtítulos.
    pub scale: f64,
    /// `RRGGBB`.
    pub color: String,
}

/// Añade los textos al ASS. Van en otra capa que los subtítulos de la voz y sin resaltado por palabra.
pub fn append_texts(ass: &mut String, (w, h): (u32, u32), texts: &[TextCue]) {
    use std::fmt::Write;
    let base = f64::from(w.min(h)) * 0.068;
    for t in texts.iter().filter(|t| t.end_s > t.start_s) {
        let (align, y) = match t.place.as_str() {
            "top" => (8, h * 12 / 100),
            "center" => (5, h / 2),
            _ => (2, h * 80 / 100),
        };
        let text = t
            .text
            .lines()
            .map(|l| escape_ass(l, false))
            .collect::<Vec<_>>()
            .join("\\N");
        let color = &t.color;
        let color = if color.len() == 6 && color.chars().all(|c| c.is_ascii_hexdigit()) {
            color.as_str()
        } else {
            "FFFFFF"
        };
        let _ = writeln!(
            ass,
            "Dialogue: 2,{},{},Default,,0,0,0,,{{\\an{align}\\pos({},{y})\\q0\\fs{}\\1c&H{}&}}{text}",
            ass_time(t.start_s),
            ass_time(t.end_s),
            w / 2,
            (base * t.scale.clamp(0.4, 4.)).round(),
            bgr(color),
        );
    }
}

pub(crate) fn append_brand_watermark(ass: &mut String, (w, h): (u32, u32), seconds: f64) {
    use std::fmt::Write;
    // Esquina inferior derecha, pequeña y translúcida: nunca encima de los personajes ni de los subtítulos (que van
    // abajo en el centro).
    let size = (w.min(h) / 28).max(10);
    let margin = (w.min(h) / 40).max(8);
    let end = ass_time(seconds + 0.025);
    let _ = writeln!(
        ass,
        "Dialogue: 1,0:00:00.00,{end},Default,,0,0,0,,{{\\an3\\pos({},{})\\fs{size}\\alpha&H80&\\bord1\\shad0}}Ferimenty",
        w - margin,
        h - margin
    );
}

fn parse_ass_time(t: &str) -> Option<f64> {
    let mut it = t.split(':');
    let h: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let s: f64 = it.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

/// Recorta un `.ass` al intervalo `[start_s, end_s)` y reubica los tiempos a 0 (para partes de
/// video). Los grupos nunca cruzan beats, así que no hay eventos a medias.
pub fn slice_ass(ass: &str, start_s: f64, end_s: f64) -> String {
    let mut out = String::new();
    for line in ass.lines() {
        if let Some(rest) = line.strip_prefix("Dialogue: ") {
            let f: Vec<&str> = rest.splitn(10, ',').collect();
            if f.len() == 10
                && let (Some(s), Some(e)) = (parse_ass_time(f[1]), parse_ass_time(f[2]))
            {
                if s + 0.005 >= start_s && e <= end_s + 0.005 {
                    let mut f = f;
                    let (ns, ne) = (ass_time(s - start_s), ass_time(e - start_s));
                    f[1] = &ns;
                    f[2] = &ne;
                    out.push_str(&format!("Dialogue: {}\n", f.join(",")));
                }
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(t: &str, s: f32, e: f32) -> AlignedWord {
        AlignedWord {
            texto: t.into(),
            inicio_seg: s,
            fin_seg: e,
        }
    }

    fn words(n: usize) -> Vec<AlignedWord> {
        (0..n)
            .map(|i| w(&format!("p{i}"), i as f32 * 0.4, i as f32 * 0.4 + 0.35))
            .collect()
    }

    #[test]
    fn group_sizes_between_2_and_4() {
        for n in 2..=30 {
            let g = group_words(&words(n), 4);
            assert!(
                g.iter().all(|x| (2..=4).contains(&x.len())),
                "n={n}: {:?}",
                g.iter().map(Vec::len).collect::<Vec<_>>()
            );
            assert_eq!(g.iter().map(Vec::len).sum::<usize>(), n);
        }
        assert_eq!(group_words(&words(1), 4).len(), 1);
        assert!(group_words(&[], 4).is_empty());
    }

    #[test]
    fn one_word_style() {
        assert!(group_words(&words(5), 1).iter().all(|g| g.len() == 1));
    }

    #[test]
    fn breaks_after_sentence_end() {
        let ws = vec![
            w("Hola", 0.0, 0.2),
            w("mundo.", 0.2, 0.5),
            w("Otra", 0.6, 0.8),
            w("frase", 0.8, 1.0),
        ];
        let g = group_words(&ws, 4);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0][1].texto, "mundo.");
    }

    #[test]
    fn groups_never_overlap_across_beats() {
        let a = words(7);
        let b = words(5);
        let groups = build_groups(&[(0.0, 3.0, &a), (3.0, 2.2, &b)], 4);
        for p in groups.windows(2) {
            assert!(p[0].end_s <= p[1].start_s + 1e-9, "{p:?}");
        }
        assert!(groups.iter().all(|g| g.start_s < g.end_s));
        assert!(groups.last().unwrap().end_s <= 5.2 + 1e-9);
    }

    #[test]
    fn every_word_in_ass_and_one_event_per_word() {
        let a = words(7);
        let groups = build_groups(&[(0.0, 3.0, &a)], 4);
        let ass = generate_ass(
            &groups,
            (1080, 1920),
            Aspect::Vertical,
            &CaptionStyle::default(),
        );
        for x in &a {
            assert!(ass.contains(&x.texto), "{} falta", x.texto);
        }
        assert_eq!(count_events(&ass), 7);
        assert!(ass.contains("PlayResY: 1920"));
        assert!(ass.contains(
            "Dialogue: 0,0:00:00.00,0:00:00.40,Default,,0,0,0,,{\\3c&H5A40E0&\\bord14}p0{\\r} p1"
        ));
    }

    #[test]
    fn escapes_ass_specials() {
        let ws = vec![w("{x}\\N", 0.0, 0.5), w("ok", 0.5, 1.0)];
        let g = build_groups(&[(0.0, 1.0, &ws)], 4);
        let ass = generate_ass(&g, (1080, 1920), Aspect::Vertical, &CaptionStyle::default());
        assert!(ass.contains("(x) N"));
    }

    /// ENT-3: ninguna palabra puede abrir un bloque de override propio ni terminar el evento.
    #[test]
    fn hostile_words_cannot_inject_ass_overrides_or_extra_lines() {
        let payloads = [
            "{\\an8\\fs500}",
            "{\\p1}m 0 0 l 9999 9999{\\p0}",
            "\\N\\n\\h",
            "a\nDialogue: 0,0:00:00.00,0:00:09.00,Default,,0,0,0,,PWNED",
            "a\r[Events]",
            "x\0y\u{1b}z",
            "\u{202E}evil\u{2066}",
            "a\u{2028}b\u{2029}c",
            "$(touch /tmp/x); rm -rf /",
            "file:///etc/passwd",
        ];
        for payload in payloads {
            let ws = vec![w(payload, 0.0, 0.5), w("ok", 0.5, 1.0)];
            let g = build_groups(&[(0.0, 1.0, &ws)], 4);
            let style = CaptionStyle {
                font: format!("Arial\n[Events],{payload}"),
                ..CaptionStyle::default()
            };
            let ass = generate_ass(&g, (1080, 1920), Aspect::Vertical, &style);
            // Una sola sección de eventos y una línea `Dialogue` por palabra activa.
            let sections: Vec<&str> = ass.lines().filter(|l| l.starts_with('[')).collect();
            assert_eq!(
                sections,
                ["[Script Info]", "[V4+ Styles]", "[Events]"],
                "{payload:?}"
            );
            assert_eq!(ass.lines().filter(|l| l.starts_with("Style:")).count(), 1);
            let events = ass.lines().filter(|l| l.starts_with("Dialogue:")).count();
            assert_eq!(events, 2, "{payload:?}");
            for line in ass.lines().filter(|l| l.starts_with("Dialogue:")) {
                let text = line.splitn(10, ',').nth(9).unwrap();
                // Todo bloque `{...}` es el resaltado propio; el resto del texto no trae `\` ni `{`.
                let mut rest = text;
                while let Some(i) = rest.find('{') {
                    let end = rest[i..].find('}').unwrap() + i;
                    let block = &rest[i..=end];
                    assert!(
                        block == "{\\r}"
                            || block.starts_with("{\\3c&H") && block.ends_with("\\bord14}"),
                        "{payload:?}: bloque ajeno {block:?}"
                    );
                    rest = &rest[end + 1..];
                }
                let plain = text
                    .replace("{\\r}", "")
                    .split('{')
                    .map(|part| part.split_once('}').map_or(part, |(_, t)| t))
                    .collect::<String>();
                assert!(
                    !plain.contains('\\') && !plain.chars().any(char::is_control),
                    "{payload:?}: {plain:?}"
                );
                assert!(
                    !plain
                        .chars()
                        .any(|c| "\u{202E}\u{2066}\u{2028}\u{2029}".contains(c))
                );
            }
        }
    }

    #[test]
    fn slice_rebases_times() {
        let a = words(4);
        let b = words(4);
        let groups = build_groups(&[(0.0, 2.0, &a), (2.0, 2.0, &b)], 4);
        let ass = generate_ass(
            &groups,
            (1080, 1920),
            Aspect::Vertical,
            &CaptionStyle::default(),
        );
        let part = slice_ass(&ass, 2.0, 4.0);
        assert_eq!(count_events(&part), 4);
        assert!(part.contains("Dialogue: 0,0:00:00.00,"));
        assert!(part.contains("[Events]"));
    }
}
