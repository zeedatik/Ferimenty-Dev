//! ENT-3 (destino: `say`). Con binarios falsos que registran su argv y su stdin se demuestra que el
//! texto del usuario solo viaja por stdin, que la voz solo puede ser una instalada y que ninguna
//! carga llega a un shell: `cargo test -p ferimenty-adapter-tts-say --test security`.
#![cfg(unix)]

use ferimenty_adapter_tts_say::{SayConfig, SayTts, write_silence_wav};
use ferimenty_domain::{CancelToken, VoiceRef};
use ferimenty_ports::{SpeechRequest, SpeechSynthesizer};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Fake {
    dir: tempfile::TempDir,
    tts: SayTts,
}

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        write_silence_wav(&d.join("silence.wav"), 0.5).unwrap();
        // `say -v ?` lista voces; con otro argv anota los argumentos y guarda el stdin.
        script(
            &d.join("say"),
            &format!(
                "if [ \"$1\" = \"-v\" ] && [ \"$2\" = \"?\" ]; then\n\
                 printf 'Paulina             es_MX    # hola\\nEddy                es_ES    # hola\\nAlbert              en_US    # hello\\n'; exit 0; fi\n\
                 printf '%s\\n' \"$@\" > '{0}/say.argv'\ncat > '{0}/say.stdin'\n: > \"$4\"",
                d.display()
            ),
        );
        script(
            &d.join("afconvert"),
            &format!(
                "printf '%s\\n' \"$@\" > '{0}/afconvert.argv'\neval \"cp '{0}/silence.wav' \\\"\\${{$#}}\\\"\"",
                d.display()
            ),
        );
        let tts = SayTts::new(SayConfig {
            say: d.join("say"),
            afconvert: d.join("afconvert"),
            base_timeout: Duration::from_secs(20),
        });
        Self { dir, tts }
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }

    async fn say(&self, text: &str, voice: &str) -> Result<(), ferimenty_domain::FerimentyError> {
        self.tts
            .synthesize(
                SpeechRequest {
                    text: text.into(),
                    voice: VoiceRef::Builtin(voice.into()),
                    language: "es".into(),
                    out_wav: self.dir.path().join("out/x.wav"),
                },
                &CancelToken::new(),
            )
            .await
            .map(|_| ())
    }
}

#[tokio::test]
async fn hostile_text_travels_only_on_stdin_and_never_in_argv() {
    let f = Fake::new();
    let marker = f.dir.path().join("pwned");
    let payloads = [
        format!("$(touch {})", marker.display()),
        format!("`touch {}`", marker.display()),
        format!("; touch {} #", marker.display()),
        format!("&& touch {}", marker.display()),
        "-v Albert -o /tmp/x".to_string(),
        "[[volm 0.0]] [[rate 900]] [[inpt TUNE]]".to_string(),
        "línea\nsegunda \u{202E}atrás\0nul".to_string(),
        "x".repeat(50_000),
    ];
    for text in payloads {
        f.say(&text, "default").await.unwrap();
        let argv = f.read("say.argv");
        assert!(
            !argv.contains("touch") && !argv.contains("-v Albert"),
            "{argv}"
        );
        let args: Vec<&str> = argv.lines().collect();
        // Siempre: -v <voz instalada> -o <aiff> -f -   (el texto no aparece).
        assert_eq!(args[0], "-v");
        assert_eq!(args[1], "Paulina");
        assert_eq!(args[2], "-o");
        assert_eq!(&args[4..], ["-f", "-"], "{args:?}");
        let stdin = f.read("say.stdin");
        assert!(
            !stdin.contains("[[") && !stdin.contains("]]"),
            "{stdin:.80}"
        );
        assert!(!stdin.contains('\u{202E}') && !stdin.contains('\0'));
        assert!(!marker.exists(), "se ejecutó una carga del texto");
        let conv = f.read("afconvert.argv");
        assert!(!conv.contains("touch"), "{conv}");
    }
}

#[tokio::test]
async fn a_hostile_voice_name_cannot_reach_argv_only_installed_voices_do() {
    let f = Fake::new();
    for voice in [
        "-o /tmp/x",
        "$(touch /tmp/x)",
        "Paulina; rm -rf /",
        "../../etc/passwd",
        "Albert\n-f /etc/passwd",
    ] {
        f.say("hola", voice).await.unwrap();
        let argv = f.read("say.argv");
        let args: Vec<&str> = argv.lines().collect();
        // Una voz desconocida cae a la preferida del idioma; el nombre pedido nunca viaja.
        assert_eq!(args[1], "Paulina", "{voice}");
        assert!(
            !argv.contains("rm -rf") && !argv.contains("passwd"),
            "{argv}"
        );
    }
    // Una voz instalada, incluida en la lista acotada y del idioma de la narración sí se respeta.
    f.say("hola", "Eddy").await.unwrap();
    assert_eq!(f.read("say.argv").lines().nth(1), Some("Eddy"));
    // Una voz instalada pero de otro idioma (o fuera de la lista acotada) cae a la preferida.
    f.say("hola", "Albert").await.unwrap();
    assert_eq!(f.read("say.argv").lines().nth(1), Some("Paulina"));
}

#[test]
fn embedded_speech_commands_are_neutralized() {
    let t = ferimenty_adapter_tts_say::spoken_text("a [[rate 1]] b\u{202E}\0c");
    assert_eq!(t, "a [ [rate 1] ] b c");
    assert_eq!(
        ferimenty_adapter_tts_say::spoken_text("uno\r\ndos\ntres"),
        "uno \ndos\ntres"
    );
}
