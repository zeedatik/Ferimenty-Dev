//! Interpretación de la salida de ffprobe / ffmpeg.

use ferimenty_domain::MediaInfo;

/// `ffprobe -print_format json -show_streams -show_format`.
pub fn parse_ffprobe(json: &str) -> Result<MediaInfo, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("ffprobe json: {e}"))?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let video = streams.iter().find(|s| s["codec_type"] == "video");
    let has_audio = streams.iter().any(|s| s["codec_type"] == "audio");
    let duration_s = v["format"]["duration"]
        .as_str()
        .and_then(|d| d.parse::<f32>().ok())
        .or_else(|| {
            streams
                .iter()
                .filter_map(|s| s["duration"].as_str()?.parse::<f32>().ok())
                .reduce(f32::max)
        })
        .ok_or("ffprobe: sin duración")?;
    Ok(MediaInfo {
        duration_s,
        has_audio,
        has_video: video.is_some(),
        width: video.and_then(|s| s["width"].as_u64()).map(|w| w as u32),
        height: video.and_then(|s| s["height"].as_u64()).map(|w| w as u32),
    })
}

/// Intervalos negros reportados por `blackdetect` (líneas `black_start`).
pub fn count_black_intervals(stderr: &str) -> usize {
    stderr
        .lines()
        .filter(|l| l.contains("black_start:"))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_video_and_audio() {
        let j = r#"{"streams":[{"codec_type":"video","width":1080,"height":1920},{"codec_type":"audio"}],"format":{"duration":"6.033000"}}"#;
        let m = parse_ffprobe(j).unwrap();
        assert!(m.has_audio && m.has_video);
        assert_eq!((m.width, m.height), (Some(1080), Some(1920)));
        assert!((m.duration_s - 6.033).abs() < 1e-3);
    }

    #[test]
    fn audio_only_and_errors() {
        let m =
            parse_ffprobe(r#"{"streams":[{"codec_type":"audio"}],"format":{"duration":"1.5"}}"#)
                .unwrap();
        assert!(!m.has_video);
        assert!(parse_ffprobe("nope").is_err());
        assert!(parse_ffprobe(r#"{"streams":[]}"#).is_err());
    }

    #[test]
    fn counts_black() {
        assert_eq!(
            count_black_intervals("[blackdetect @ x] black_start:0 black_end:1\nother"),
            1
        );
    }
}
