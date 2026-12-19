//! ferimenty-adapter-tts-say: puerto `SpeechSynthesizer` con el comando `say` de macOS
//! (docs/14 §6.4, capa 1).
//!
//! `say -v <voz> -o x.aiff -f -` (el texto entra por stdin: nada del texto llega al argv) y
//! `afconvert -f WAVE -d LEI16@24000 -c 1` (viene con macOS; no hace falta ffmpeg) a un WAV PCM
//! 16 bit mono. La duración devuelta se **mide** en el WAV final (cabecera RIFF), no se estima.
//! Texto vacío: silencio de 1.5 s (regla del puerto). Cancelable y con tiempo tope.

use async_trait::async_trait;
use ferimenty_domain::{CancelToken, FerimentyError, VoiceInfo, VoiceRef};
use ferimenty_ports::{SpeechRequest, SpeechResult, SpeechSynthesizer};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

pub const SAMPLE_RATE: u32 = 24_000;
pub const SILENCE_S: f32 = 1.5;
pub const ADAPTER_VERSION: &str = "tts-say/1";
/// Orden de preferencia para la voz por defecto del español.
const PREFERRED: [&str; 4] = ["Paulina", "Mónica", "Monica", "Eddy"];
const INCLUDED: [(&str, &str); 7] = [
    ("Paulina", "es"),
    ("Mónica", "es"),
    ("Eddy", "es"),
    ("Reed", "es"),
    ("Shelley", "es"),
    ("Samantha", "en"),
    ("Daniel", "en"),
];

fn voice_named(voice: &VoiceInfo, name: &str, language: &str) -> bool {
    voice.idioma.split('-').next() == Some(language)
        && voice.nombre.split(" (").next().is_some_and(|candidate| {
            candidate == name || (name == "Mónica" && candidate == "Monica")
        })
}

#[derive(Clone, Debug)]
pub struct SayConfig {
    pub say: PathBuf,
    pub afconvert: PathBuf,
    /// Tope base; se suma 1 s por cada 12 caracteres.
    pub base_timeout: Duration,
}

impl Default for SayConfig {
    fn default() -> Self {
        Self {
            say: "/usr/bin/say".into(),
            afconvert: "/usr/bin/afconvert".into(),
            base_timeout: Duration::from_secs(30),
        }
    }
}

#[derive(Default)]
pub struct SayTts {
    cfg: SayConfig,
}

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(e.to_string())
}

fn external(message: impl Into<String>) -> FerimentyError {
    FerimentyError::External {
        service: "say".into(),
        message: message.into(),
        retryable: false,
    }
}

impl SayTts {
    pub fn new(cfg: SayConfig) -> Self {
        Self { cfg }
    }

    async fn raw_voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError> {
        let out = Command::new(&self.cfg.say)
            .args(["-v", "?"])
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|e| FerimentyError::ToolMissing(format!("say: {e}")))?;
        Ok(parse_voices(&String::from_utf8_lossy(&out.stdout)))
    }

    /// Voz concreta para la petición; `default` o desconocida -> la preferida del idioma.
    async fn pick_voice(&self, voice: &VoiceRef, lang: &str) -> Result<String, FerimentyError> {
        let all = self.raw_voices().await?;
        let want = match voice {
            VoiceRef::Builtin(n) if n != "default" && !n.is_empty() => Some(n.as_str()),
            VoiceRef::Builtin(_) => None,
            VoiceRef::Sample(_) => {
                return Err(external("`say` no clona voces: usa una voz builtin"));
            }
        };
        if let Some(n) = want
            && let Some(v) = all.iter().find(|v| {
                (v.id == n || v.nombre == n)
                    && INCLUDED
                        .iter()
                        .any(|(name, language)| voice_named(v, name, language))
            })
        {
            return Ok(v.id.clone());
        }
        let lang = lang.split(['-', '_']).next().unwrap_or("es");
        let in_lang: Vec<&VoiceInfo> = all.iter().filter(|v| v.idioma.starts_with(lang)).collect();
        for p in PREFERRED {
            if let Some(v) = in_lang.iter().find(|v| v.nombre.starts_with(p)) {
                return Ok(v.id.clone());
            }
        }
        in_lang
            .first()
            .map(|v| v.id.clone())
            .ok_or_else(|| FerimentyError::ToolMissing(format!("sin voz `say` para `{lang}`")))
    }
}

/// Texto que se entrega a `say` por stdin. `say` interpreta `[[ ... ]]` como comandos de voz
/// embebidos (`rate`, `volm`, `inpt`...): el texto del usuario nunca debe poder usarlos. También se
/// quitan caracteres de control y marcas bidireccionales, que no se pronuncian.
pub fn spoken_text(text: &str) -> String {
    // Los saltos de línea se conservan (pausas entre párrafos); el resto de controles pasa a espacio.
    text.split('\n')
        .map(ferimenty_domain::logic::input::sanitize_display)
        .collect::<Vec<_>>()
        .join("\n")
        .replace("[[", "[ [")
        .replace("]]", "] ]")
}

/// Interpreta `say -v '?'`: `Nombre (con espacios)   es_ES    # ejemplo`.
pub fn parse_voices(text: &str) -> Vec<VoiceInfo> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some((head, _)) = line.split_once('#') else {
            continue;
        };
        let head = head.trim_end();
        let Some(idx) = head.rfind(char::is_whitespace) else {
            continue;
        };
        let (name, locale) = (head[..idx].trim(), head[idx..].trim());
        let ok = locale.len() >= 5
            && locale.as_bytes()[2] == b'_'
            && locale[..2].chars().all(|c| c.is_ascii_lowercase());
        if name.is_empty() || !ok {
            continue;
        }
        let mut v = VoiceInfo::new(name, name, locale.replace('_', "-"), "builtin");
        v.calidad = Some("baja".into());
        out.push(v);
    }
    out
}

/// Escribe un WAV PCM 16 bit mono de silencio.
pub fn write_silence_wav(path: &Path, seconds: f32) -> Result<(), FerimentyError> {
    let n = (seconds * SAMPLE_RATE as f32).round() as usize;
    let data_len = (n * 2) as u32;
    let mut b = Vec::with_capacity(44 + n * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    b.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    b.resize(44 + n * 2, 0);
    write_atomic(path, &b)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), FerimentyError> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(io)?;
    }
    let part = path.with_extension("wav.part");
    std::fs::write(&part, bytes).map_err(io)?;
    std::fs::rename(&part, path).map_err(io)
}

/// `(duración s, sample rate)` leyendo los chunks RIFF de un WAV PCM.
pub fn wav_info(path: &Path) -> Result<(f32, u32), FerimentyError> {
    let b = std::fs::read(path).map_err(io)?;
    let bad = || external(format!("WAV inválido: {}", path.display()));
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(bad());
    }
    let (mut pos, mut byte_rate, mut rate) = (12usize, 0u32, 0u32);
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let len = u32::from_le_bytes(b[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = pos + 8;
        if id == b"fmt " && body + 12 <= b.len() {
            rate = u32::from_le_bytes(b[body + 4..body + 8].try_into().unwrap());
            byte_rate = u32::from_le_bytes(b[body + 8..body + 12].try_into().unwrap());
        } else if id == b"data" {
            if byte_rate == 0 {
                return Err(bad());
            }
            let avail = b.len() - body;
            let len = if len == 0 || len > avail { avail } else { len };
            return Ok((len as f32 / byte_rate as f32, rate));
        }
        pos = body + len + (len & 1);
    }
    Err(bad())
}

enum Outcome {
    Done(std::process::ExitStatus),
    Cancelled,
    TimedOut,
}

/// Espera al hijo con cancelación y tiempo tope; lo mata si no termina.
async fn wait_child(
    child: &mut tokio::process::Child,
    cancel: &CancelToken,
    timeout: Duration,
) -> Result<Outcome, FerimentyError> {
    let started = tokio::time::Instant::now();
    loop {
        tokio::select! {
            st = child.wait() => return Ok(Outcome::Done(st.map_err(io)?)),
            _ = tokio::time::sleep(Duration::from_millis(30)) => {
                let stop = if cancel.is_cancelled() {
                    Some(Outcome::Cancelled)
                } else if started.elapsed() > timeout {
                    Some(Outcome::TimedOut)
                } else {
                    None
                };
                if let Some(o) = stop {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    return Ok(o);
                }
            }
        }
    }
}

#[async_trait]
impl SpeechSynthesizer for SayTts {
    async fn synthesize(
        &self,
        req: SpeechRequest,
        cancel: &CancelToken,
    ) -> Result<SpeechResult, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if req.text.trim().is_empty() {
            write_silence_wav(&req.out_wav, SILENCE_S)?;
            return Ok(SpeechResult {
                duration_s: SILENCE_S,
                sample_rate: SAMPLE_RATE,
            });
        }
        let voice = self.pick_voice(&req.voice, &req.language).await?;
        let timeout = self.cfg.base_timeout + Duration::from_secs((req.text.len() / 12) as u64);
        let work = tempfile::Builder::new()
            .prefix("ferimenty-say-")
            .tempdir()
            .map_err(io)?;
        let aiff = work.path().join("x.aiff");
        let wav = work.path().join("x.wav");

        let mut say = Command::new(&self.cfg.say)
            .args(["-v", &voice, "-o"])
            .arg(&aiff)
            .args(["-f", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| FerimentyError::ToolMissing(format!("say: {e}")))?;
        if let Some(mut si) = say.stdin.take() {
            si.write_all(spoken_text(&req.text).as_bytes())
                .await
                .map_err(io)?;
        }
        match wait_child(&mut say, cancel, timeout).await? {
            Outcome::Done(st) if st.success() => {}
            Outcome::Done(st) => return Err(external(format!("say terminó con {st}"))),
            Outcome::Cancelled => return Err(FerimentyError::Cancelled),
            Outcome::TimedOut => return Err(external("say: tiempo agotado")),
        }

        let mut conv = Command::new(&self.cfg.afconvert)
            .args([
                "-f",
                "WAVE",
                "-d",
                &format!("LEI16@{SAMPLE_RATE}"),
                "-c",
                "1",
            ])
            .arg(&aiff)
            .arg(&wav)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| FerimentyError::ToolMissing(format!("afconvert: {e}")))?;
        match wait_child(&mut conv, cancel, timeout).await? {
            Outcome::Done(st) if st.success() => {}
            Outcome::Done(st) => return Err(external(format!("afconvert terminó con {st}"))),
            Outcome::Cancelled => return Err(FerimentyError::Cancelled),
            Outcome::TimedOut => return Err(external("afconvert: tiempo agotado")),
        }

        let (duration_s, sample_rate) = wav_info(&wav)?;
        write_atomic(&req.out_wav, &std::fs::read(&wav).map_err(io)?)?;
        Ok(SpeechResult {
            duration_s,
            sample_rate,
        })
    }

    async fn list_voices(&self) -> Result<Vec<VoiceInfo>, FerimentyError> {
        let voices = self.raw_voices().await?;
        Ok(INCLUDED
            .iter()
            .filter_map(|(name, lang)| {
                voices
                    .iter()
                    .filter(|voice| voice_named(voice, name, lang))
                    .min_by_key(|voice| voice.idioma != "es-MX")
                    .cloned()
                    .map(|mut voice| {
                        voice.genero = Some(
                            if matches!(*name, "Paulina" | "Mónica" | "Shelley" | "Samantha") {
                                "f"
                            } else {
                                "m"
                            }
                            .into(),
                        );
                        voice
                    })
            })
            .collect())
    }

    fn version(&self) -> String {
        ADAPTER_VERSION.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_say_listing() {
        let t = "Eddy (Español (España)) es_ES    # ¡Hola! Me llamo Eddy.\n\
                 Paulina             es_MX    # ¡Hola! Me llamo Paulina.\n\
                 Albert              en_US    # Hello! My name is Albert.\n\
                 basura sin comentario\n";
        let v = parse_voices(t);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].id, "Eddy (Español (España))");
        assert_eq!(v[0].idioma, "es-ES");
        assert_eq!(v[1].nombre, "Paulina");
    }

    #[test]
    fn silence_wav_has_exact_duration() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a/s.wav");
        write_silence_wav(&p, 1.5).unwrap();
        let (dur, rate) = wav_info(&p).unwrap();
        assert!((dur - 1.5).abs() < 1e-3);
        assert_eq!(rate, SAMPLE_RATE);
    }
}
