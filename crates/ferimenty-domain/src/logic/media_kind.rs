//! Archivos de medios que la persona puede aportar (música, efectos, videos, imágenes). Solo por extensión: el
//! contenido lo comprueba después el decodificador, con el formato forzado.

use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaKind {
    Audio,
    Video,
    Image,
}

fn extension(path: &Path) -> Option<String> {
    Some(path.extension()?.to_str()?.to_ascii_lowercase())
}

pub fn kind(path: &Path) -> Option<MediaKind> {
    match extension(path)?.as_str() {
        "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" => Some(MediaKind::Audio),
        "mp4" | "mov" | "m4v" | "webm" | "mkv" => Some(MediaKind::Video),
        "png" | "jpg" | "jpeg" => Some(MediaKind::Image),
        _ => None,
    }
}

/// Demuxer de FFmpeg para un audio o video admitido.
pub fn demuxer(path: &Path) -> Option<&'static str> {
    match extension(path)?.as_str() {
        "wav" => Some("wav"),
        "mp3" => Some("mp3"),
        "aac" => Some("aac"),
        "flac" => Some("flac"),
        "ogg" | "opus" => Some("ogg"),
        "m4a" | "mp4" | "mov" | "m4v" => Some("mov"),
        "webm" | "mkv" => Some("matroska"),
        _ => None,
    }
}

#[test]
fn only_known_media_is_accepted() {
    assert_eq!(kind(Path::new("/a/Tema.MP3")), Some(MediaKind::Audio));
    assert_eq!(demuxer(Path::new("x.mov")), Some("mov"));
    assert_eq!(kind(Path::new("lista.m3u8")), None);
    assert_eq!(demuxer(Path::new("foto.png")), None);
    assert_eq!(kind(Path::new("sin_extension")), None);
}
