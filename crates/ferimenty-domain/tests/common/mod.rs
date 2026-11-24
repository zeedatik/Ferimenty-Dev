#![allow(dead_code)]
use chrono::{TimeZone, Utc};
use ferimenty_domain::*;

pub fn spec() -> SceneSpec {
    serde_json::from_str(include_str!("../../src/model/fixtures/scene_spec_duo.json")).unwrap()
}

pub fn beat(id: &str, text: &str) -> Beat {
    Beat {
        id: BeatId::new(id),
        texto_narracion: text.into(),
        concepto: "concepto".into(),
        tipo: BeatType::Duo,
        emocion: Emotion::Neutral,
        fase: Phase::Concepto,
        personajes_presentes: vec![],
        duracion_estimada_seg: 2.0,
        audio: None,
        escena: None,
        visual_split: None,
        voz: None,
    }
}

pub fn with_audio(mut b: Beat, secs: f32, hash: &str) -> Beat {
    b.audio = Some(AudioArtifact {
        ruta: format!("audio/{}.wav", b.id),
        duracion_real_seg: secs,
        sha256: "00".repeat(32),
        input_hash: hash.into(),
        palabras: vec![],
    });
    b
}

pub fn with_scene(mut b: Beat, hash: &str) -> Beat {
    b.escena = Some(SceneState {
        direction: None,
        spec: spec(),
        spec_hash: "spechash".into(),
        origen: SceneOrigin::Llm,
        intentos: 1,
        estado: SceneStatus::Capturada,
        informe: None,
        png: Some(PngArtifact {
            ruta: format!("png/{}.png", b.id),
            ancho: 1080,
            alto: 1920,
            sha256: "11".repeat(32),
            input_hash: hash.into(),
        }),
            historial: Vec::new(),
    });
    b
}

pub fn project(estado: PipelineState, beats: Vec<Beat>) -> Project {
    let t = Utc.with_ymd_and_hms(2026, 11, 17, 20, 0, 0).unwrap();
    Project {
        id: ProjectId::new("p1"),
        nombre: "demo".into(),
        prompt_inicial: "idea".into(),
        duracion_objetivo_seg: 60.0,
        estado,
        version: 1,
        ajustes: ProjectSettings::default(),
        guion: Script {
            versiones: vec![],
            aprobado_por_usuario: true,
            version_aprobada: Some(1),
        },
        personajes: vec![],
        siguiente_beat: beats.len() as u32 + 1,
        beats,
        creado_en: t,
        actualizado_en: t,
    }
}
