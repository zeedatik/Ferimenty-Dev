//! Nombres para la copia de los videos terminados en la carpeta del usuario (`[delivery]`).
//! Solo reglas puras de nombres: la copia la hacen la app y el adaptador MCP.

/// Nombre de carpeta o archivo legible y seguro en macOS, Windows y Linux: sin separadores, sin
/// caracteres prohibidos en Windows ni de control, sin puntos ni espacios en los extremos y como
/// mucho 80 caracteres. Si no queda nada, `fallback`.
pub fn safe_name(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = collapsed.chars().take(80).collect();
    let name = short.trim_matches(|c: char| c == '.' || c.is_whitespace());
    // Nombres de dispositivo reservados en Windows.
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if name.is_empty() || reserved {
        fallback.to_owned()
    } else {
        name.to_owned()
    }
}

/// Nombre de la copia de un MP4 del proyecto: `video_v3.mp4` -> «Nombre v3.mp4» y
/// `export_1080x1920_xxx.mp4` -> «Nombre 1080x1920.mp4». Cualquier otro nombre se conserva tras el título.
pub fn friendly_file(project: &str, render: &str) -> String {
    let title = safe_name(project, "Video");
    let stem = render.strip_suffix(".mp4").unwrap_or(render);
    let tail = if let Some(n) = stem
        .strip_prefix("video_v")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        format!("v{n}")
    } else if let Some(rest) = stem.strip_prefix("export_") {
        let size = rest.split('_').next().unwrap_or(rest);
        if size.split('x').count() == 2
            && size
                .split('x')
                .all(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
        {
            size.to_owned()
        } else {
            safe_name(rest, "export")
        }
    } else {
        safe_name(stem, "video")
    };
    format!("{title} {tail}.mp4")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_on_every_platform() {
        assert_eq!(safe_name("Dani y el alien", "x"), "Dani y el alien");
        assert_eq!(
            safe_name("a/b\\c:d*e?f\"g<h>i|j", "x"),
            "a b c d e f g h i j"
        );
        assert_eq!(safe_name("  ..Mi video..  ", "x"), "Mi video");
        assert_eq!(safe_name("../../etc", "x"), "etc");
        assert_eq!(safe_name("CON", "x"), "x");
        assert_eq!(safe_name("com1.txt", "x"), "x");
        assert_eq!(safe_name("", "p1"), "p1");
        assert_eq!(safe_name("\u{0}\u{7}", "p1"), "p1");
        assert_eq!(safe_name(&"a".repeat(200), "x").chars().count(), 80);
        assert_eq!(safe_name("Año Ñandú", "x"), "Año Ñandú");
    }

    #[test]
    fn copies_get_readable_names() {
        assert_eq!(
            friendly_file("Dani y el alien", "video_v1.mp4"),
            "Dani y el alien v1.mp4"
        );
        assert_eq!(friendly_file("Dani", "video_v12.mp4"), "Dani v12.mp4");
        assert_eq!(
            friendly_file("Dani", "export_1080x1920_abc123.mp4"),
            "Dani 1080x1920.mp4"
        );
        assert_eq!(friendly_file("Dani", "otra-cosa.mp4"), "Dani otra-cosa.mp4");
        assert_eq!(friendly_file("///", "video_v2.mp4"), "Video v2.mp4");
        assert!(!friendly_file("a/b", "video_v1.mp4").contains('/'));
    }
}
