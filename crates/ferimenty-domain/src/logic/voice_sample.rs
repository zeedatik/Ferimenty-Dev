//! Validación pura de la subida de una muestra de voz (contrato v14, ENT-1 y VOZ-01/VOZ-11).
//!
//! Aquí no se decodifica audio: solo se decide, por el CONTENIDO (no por la extensión ni el
//! `Content-Type`), si los primeros bytes parecen un formato admitido, y se validan los
//! metadatos y las declaraciones del consentimiento. La decodificación real la hace FFmpeg en el
//! adaptador, sin shell y forzando el demuxer que aquí se detectó.

#![allow(clippy::result_large_err)]

use crate::logic::input::{TextKind, clean_text};
use crate::model::{
    ATTESTATION_ITEMS_ES, ATTESTATION_VERSION, SAMPLE_MAX_UPLOAD_BYTES, SAMPLE_NAME_MAX_CHARS,
    SAMPLE_REF_TEXT_MAX_CHARS, ValidationIssue, attestation_sha256,
};

/// Contenedor de audio admitido, detectado por firma.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SampleKind {
    Wav,
    Mp3,
    Ogg,
    Flac,
    /// MP4 / M4A (`ftyp`).
    Mp4,
    /// WebM / Matroska (EBML).
    Webm,
}

impl SampleKind {
    /// Nombre del demuxer de FFmpeg que se fuerza con `-f` (así no se auto-detecta otro).
    pub fn ffmpeg_format(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::Ogg => "ogg",
            Self::Flac => "flac",
            Self::Mp4 => "mov",
            Self::Webm => "matroska",
        }
    }
}

/// Detecta el contenedor por los primeros bytes. `None` = formato no admitido (ejecutables,
/// scripts, listas de reproducción, imágenes, texto, archivos vacíos...).
pub fn sniff(head: &[u8]) -> Option<SampleKind> {
    if head.len() < 12 {
        return None;
    }
    if &head[0..4] == b"RIFF" && &head[8..12] == b"WAVE" {
        return Some(SampleKind::Wav);
    }
    if &head[0..4] == b"OggS" {
        return Some(SampleKind::Ogg);
    }
    if &head[0..4] == b"fLaC" {
        return Some(SampleKind::Flac);
    }
    if &head[4..8] == b"ftyp" {
        return Some(SampleKind::Mp4);
    }
    if head[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return Some(SampleKind::Webm);
    }
    if &head[0..3] == b"ID3" || (head[0] == 0xFF && head[1] & 0xE0 == 0xE0 && head[1] & 0x06 != 0) {
        return Some(SampleKind::Mp3);
    }
    None
}

fn issue(code: &str, path: &str, message: impl Into<String>, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message: message.into(),
        hint: Some(hint.into()),
        fix: None,
    }
}

/// Comprueba el tamaño y la firma de la subida. Devuelve el contenedor detectado.
pub fn check_upload(
    bytes_len: u64,
    head: &[u8],
    max_bytes: u64,
) -> Result<SampleKind, ValidationIssue> {
    if bytes_len == 0 {
        return Err(issue(
            "sample_empty",
            "/muestra",
            "la muestra está vacía",
            "graba o elige un audio con voz de 3 a 60 segundos",
        ));
    }
    if bytes_len > max_bytes.min(SAMPLE_MAX_UPLOAD_BYTES) {
        return Err(issue(
            "sample_too_large",
            "/muestra",
            format!(
                "la muestra pesa {bytes_len} bytes; el máximo es {} bytes",
                max_bytes.min(SAMPLE_MAX_UPLOAD_BYTES)
            ),
            "usa un audio más corto (unos 30 segundos bastan)",
        ));
    }
    sniff(head).ok_or_else(|| {
        issue(
            "sample_format",
            "/muestra",
            "el archivo no es un audio admitido (WAV, MP3, OGG, FLAC, M4A o WebM)",
            "exporta la grabación como WAV o MP3; se mira el contenido, no la extensión",
        )
    })
}

/// Metadatos y declaraciones de una subida, ya limpios.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CleanCloneMeta {
    pub name: String,
    pub ref_text: Option<String>,
    pub declarations: Vec<u8>,
}

/// Valida nombre, transcripción opcional y consentimiento (VOZ-01, VOZ-11). Todas las
/// declaraciones deben estar marcadas, el texto debe ser el vigente y debe confirmarse la
/// mayoría de edad. El servidor repite esta comprobación aunque el front ya la haga.
pub fn check_meta(
    name: &str,
    ref_text: Option<&str>,
    attestation_version: &str,
    attestation_sha: &str,
    declarations: &[u8],
    adult: bool,
) -> Result<CleanCloneMeta, Vec<ValidationIssue>> {
    let mut issues = Vec::new();
    let name = match clean_text("/nombre", name, TextKind::Line, SAMPLE_NAME_MAX_CHARS, true) {
        Ok(c) => c.text,
        Err(e) => {
            issues.push(e);
            String::new()
        }
    };
    let ref_text = match ref_text.map(str::trim).filter(|t| !t.is_empty()) {
        None => None,
        Some(t) => match clean_text(
            "/texto_muestra",
            t,
            TextKind::Block,
            SAMPLE_REF_TEXT_MAX_CHARS,
            false,
        ) {
            Ok(c) => Some(c.text).filter(|t| !t.is_empty()),
            Err(e) => {
                issues.push(e);
                None
            }
        },
    };
    if attestation_version != ATTESTATION_VERSION || attestation_sha != attestation_sha256() {
        issues.push(issue(
            "attestation_outdated",
            "/atestacion_version",
            "el texto de la atestación que se mostró no es el vigente",
            "recarga la página y lee de nuevo el texto antes de continuar",
        ));
    }
    let mut marked: Vec<u8> = declarations.to_vec();
    marked.sort_unstable();
    marked.dedup();
    let want: Vec<u8> = (1..=ATTESTATION_ITEMS_ES.len() as u8).collect();
    if marked != want {
        issues.push(issue(
            "consent_missing",
            "/declaraciones",
            "faltan declaraciones por marcar",
            "marca las cuatro declaraciones de la atestación",
        ));
    }
    if !adult {
        issues.push(issue(
            "adult_required",
            "/mayor_de_edad",
            "hay que confirmar que eres mayor de edad",
            "solo personas mayores de edad pueden subir una voz",
        ));
    }
    if issues.is_empty() {
        Ok(CleanCloneMeta {
            name,
            ref_text,
            declarations: marked,
        })
    } else {
        Err(issues)
    }
}

/// Identificador estable de una voz propia: depende de la huella de la muestra normalizada.
pub fn clone_voice_id(sample_sha256: &str) -> String {
    format!("clon-{}", &sample_sha256[..sample_sha256.len().min(12)])
}

/// `true` si el id pertenece a una voz replicada (no incluida).
pub fn is_clone_id(id: &str) -> bool {
    id.strip_prefix("clon-")
        .is_some_and(|h| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::attestation_sha256;

    fn wav_head() -> Vec<u8> {
        let mut v = b"RIFF\x24\x00\x00\x00WAVEfmt ".to_vec();
        v.resize(64, 0);
        v
    }

    #[test]
    fn sniff_by_content_not_extension() {
        assert_eq!(sniff(&wav_head()), Some(SampleKind::Wav));
        assert_eq!(
            sniff(b"ID3\x04\x00\x00\x00\x00\x00\x00\x00\x00"),
            Some(SampleKind::Mp3)
        );
        assert_eq!(
            sniff(b"OggS\x00\x02\x00\x00\x00\x00\x00\x00"),
            Some(SampleKind::Ogg)
        );
        assert_eq!(
            sniff(b"fLaC\x00\x00\x00\x22\x10\x00\x10\x00"),
            Some(SampleKind::Flac)
        );
        assert_eq!(
            sniff(b"\x00\x00\x00\x20ftypM4A \x00\x00\x00\x00"),
            Some(SampleKind::Mp4)
        );
        // Hostiles renombrados a .wav: Mach-O, ELF, script, PE, HTML, lista HLS, imagen.
        let hostile: [&[u8]; 8] = [
            b"\xCF\xFA\xED\xFE\x0C\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00",
            b"\x7FELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00",
            b"#!/bin/sh\nrm -rf /\n\n\n\n",
            b"MZ\x90\x00\x03\x00\x00\x00\x04\x00\x00\x00\xFF\xFF",
            b"<html><script>alert(1)</script>",
            b"#EXTM3U\n#EXT-X-VERSION:3\nfile:///etc/passwd",
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR",
            b"ffconcat version 1.0\nfile '/etc/passwd'\n",
        ];
        for h in hostile {
            assert_eq!(sniff(h), None, "{:?}", String::from_utf8_lossy(h));
        }
        assert_eq!(sniff(b""), None);
        assert_eq!(sniff(&[0u8; 100]), None);
    }

    #[test]
    fn upload_limits() {
        let max = SAMPLE_MAX_UPLOAD_BYTES;
        assert_eq!(check_upload(100, &wav_head(), max), Ok(SampleKind::Wav));
        assert_eq!(
            check_upload(0, &wav_head(), max).unwrap_err().code,
            "sample_empty"
        );
        // 10 GB
        assert_eq!(
            check_upload(10 * 1024 * 1024 * 1024, &wav_head(), max)
                .unwrap_err()
                .code,
            "sample_too_large"
        );
        assert_eq!(
            check_upload(100, b"MZ", max).unwrap_err().code,
            "sample_format"
        );
        // Un límite menor del entorno manda.
        assert_eq!(
            check_upload(2000, &wav_head(), 1000).unwrap_err().code,
            "sample_too_large"
        );
    }

    fn meta(
        decl: &[u8],
        adult: bool,
        ver: &str,
        sha: &str,
    ) -> Result<CleanCloneMeta, Vec<ValidationIssue>> {
        check_meta("Mi voz", Some("hola mundo"), ver, sha, decl, adult)
    }

    #[test]
    fn consent_is_enforced() {
        let ok = meta(
            &[1, 2, 3, 4],
            true,
            ATTESTATION_VERSION,
            &attestation_sha256(),
        );
        assert_eq!(ok.unwrap().declarations, vec![1, 2, 3, 4]);
        let codes = |r: Result<CleanCloneMeta, Vec<ValidationIssue>>| {
            r.unwrap_err()
                .into_iter()
                .map(|i| i.code)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            codes(meta(
                &[1, 2, 3],
                true,
                ATTESTATION_VERSION,
                &attestation_sha256()
            )),
            ["consent_missing"]
        );
        assert_eq!(
            codes(meta(
                &[1, 2, 3, 4],
                false,
                ATTESTATION_VERSION,
                &attestation_sha256()
            )),
            ["adult_required"]
        );
        assert_eq!(
            codes(meta(
                &[1, 2, 3, 4],
                true,
                "voz-atestacion-2025-01-r0",
                &attestation_sha256()
            )),
            ["attestation_outdated"]
        );
        assert_eq!(
            codes(meta(
                &[1, 2, 3, 4],
                true,
                ATTESTATION_VERSION,
                &"0".repeat(64)
            )),
            ["attestation_outdated"]
        );
        // Declaraciones fuera de rango o repetidas no valen por las cuatro.
        assert!(
            meta(
                &[1, 1, 1, 1],
                true,
                ATTESTATION_VERSION,
                &attestation_sha256()
            )
            .is_err()
        );
        assert!(
            meta(
                &[1, 2, 3, 9],
                true,
                ATTESTATION_VERSION,
                &attestation_sha256()
            )
            .is_err()
        );
    }

    #[test]
    fn hostile_text_fields_are_rejected_or_cleaned() {
        let v = ATTESTATION_VERSION;
        let s = attestation_sha256();
        let d = [1, 2, 3, 4];
        // Bytes de control en el nombre: rechazo.
        assert!(check_meta("Mi\0voz", None, v, &s, &d, true).is_err());
        assert!(check_meta("a\u{7}b", None, v, &s, &d, true).is_err());
        // Nombre vacío o demasiado largo.
        assert!(check_meta("   ", None, v, &s, &d, true).is_err());
        assert!(check_meta(&"x".repeat(61), None, v, &s, &d, true).is_err());
        // Bidi eliminado, texto inerte conservado.
        let m = check_meta("Ana\u{202E}", Some("<script>x</script>"), v, &s, &d, true).unwrap();
        assert_eq!(m.name, "Ana");
        assert_eq!(m.ref_text.as_deref(), Some("<script>x</script>"));
        // Transcripción enorme.
        assert!(check_meta("Ana", Some(&"a".repeat(601)), v, &s, &d, true).is_err());
    }

    #[test]
    fn clone_ids() {
        let id = clone_voice_id(&"ab12".repeat(16));
        assert_eq!(id, "clon-ab12ab12ab12");
        assert!(is_clone_id(&id));
        for bad in [
            "clon-",
            "clon-xyz",
            "clon-../../etc/p",
            "Monica",
            "clon-ab12ab12ab12/x",
        ] {
            assert!(!is_clone_id(bad), "{bad}");
        }
    }
}
