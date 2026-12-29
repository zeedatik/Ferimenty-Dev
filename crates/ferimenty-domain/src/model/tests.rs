//! Round-trip serde de todos los tipos del contrato y de los JSON de ejemplo de docs/14.

use super::*;
use crate::{CONTRACT_VERSION, EventKind, FerimentyError, NewEvent, ProgressEvent};
use chrono::{DateTime, TimeZone, Utc};
use serde::{Serialize, de::DeserializeOwned};
use std::fmt::Debug;

fn ts() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 17, 20, 15, 3).unwrap()
}

/// valor -> JSON -> valor, e igualdad estructural.
fn rt<T: Serialize + DeserializeOwned + PartialEq + Debug>(v: &T) -> String {
    let s = serde_json::to_string(v).unwrap();
    let back: T = serde_json::from_str(&s).unwrap();
    assert_eq!(&back, v, "round-trip de valor falló: {s}");
    s
}

/// JSON de ejemplo -> tipo -> JSON; debe ser equivalente al original (sin perder ni inventar campos).
fn rt_json<T: Serialize + DeserializeOwned + PartialEq + Debug>(raw: &str) -> T {
    let original: serde_json::Value = serde_json::from_str(raw).unwrap();
    let typed: T = serde_json::from_str(raw).unwrap();
    let s = serde_json::to_string(&typed).unwrap();
    let again: serde_json::Value = serde_json::from_str(&s).unwrap();
    assert_eq!(
        again, original,
        "el JSON de ejemplo no sobrevive al round-trip"
    );
    let back: T = serde_json::from_str(&s).unwrap();
    assert_eq!(back, typed);
    typed
}

fn sample_spec() -> SceneSpec {
    rt_json(include_str!("fixtures/scene_spec_duo.json"))
}

fn sample_beat() -> Beat {
    Beat {
        id: BeatId::new("b07"),
        texto_narracion: "La primera vez que entra en contacto con un virus nuevo.".into(),
        concepto: "primer contacto".into(),
        tipo: BeatType::Duo,
        emocion: Emotion::Tension,
        fase: Phase::Mecanismo,
        personajes_presentes: vec!["cuerpo".into(), "defensa".into()],
        duracion_estimada_seg: 3.9,
        audio: Some(AudioArtifact {
            ruta: "audio/b07.wav".into(),
            duracion_real_seg: 4.1,
            sha256: "ab".repeat(32),
            input_hash: "cd".repeat(32),
            palabras: vec![AlignedWord {
                texto: "La".into(),
                inicio_seg: 0.0,
                fin_seg: 0.25,
            }],
        }),
        visual_split: None,
        voz: None,
        escena: Some(SceneState {
            direction: None,
            spec: sample_spec(),
            spec_hash: "ef".repeat(32),
            origen: SceneOrigin::ClienteMcp,
            intentos: 2,
            estado: SceneStatus::ConAdvertencias,
            informe: Some(sample_report()),
            png: Some(PngArtifact {
                ruta: "png/s07.png".into(),
                ancho: 1080,
                alto: 1920,
                sha256: "01".repeat(32),
                input_hash: "23".repeat(32),
            }),
            historial: Vec::new(),
        }),
    }
}

fn sample_issue() -> ValidationIssue {
    rt_json(include_str!("fixtures/validation_issue.json"))
}

fn sample_report() -> ValidationReport {
    ValidationReport {
        ok: false,
        errors: vec![sample_issue()],
        warnings: vec![ValidationIssue {
            code: "low_contrast".into(),
            path: "/bg/token".into(),
            message: "contraste bajo".into(),
            hint: None,
            fix: None,
        }],
        metrics: serde_json::json!({"overflow_px": 12, "ratio": 3.2}),
        auto_fixes: vec!["title.text recortado".into()],
    }
}

fn sample_project() -> Project {
    Project {
        id: ProjectId::new("3f2c0a64-0000-4000-8000-000000000001"),
        nombre: "Sistema inmune".into(),
        prompt_inicial: "Cómo defiende el cuerpo".into(),
        duracion_objetivo_seg: 60.0,
        estado: PipelineState::Segmentado,
        version: 12,
        ajustes: ProjectSettings::default(),
        guion: Script {
            versiones: vec![ScriptVersion {
                version: 1,
                story_memory: None,
                continuity: None,
                texto: "Hola.".into(),
                feedback: Some(CriticFeedback {
                    score: 8.5,
                    comentarios: "bien".into(),
                    aprobado: true,
                }),
                creado_en: ts(),
            }],
            aprobado_por_usuario: true,
            version_aprobada: Some(1),
        },
        personajes: vec![Character {
            nombre: "cuerpo".into(),
            descripcion: "bola amable".into(),
            symbol_id: "ball".into(),
        }],
        beats: vec![sample_beat()],
        siguiente_beat: 8,
        creado_en: ts(),
        actualizado_en: ts(),
    }
}

#[test]
fn project_settings_without_script_mode_default_to_fast() {
    let mut stored = serde_json::to_value(ProjectSettings::default()).unwrap();
    stored.as_object_mut().unwrap().remove("modo_guion");
    let legacy: ProjectSettings = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(legacy.modo_guion, ScriptMode::Fast);

    stored["modo_guion"] = serde_json::json!("thinking");
    let opted_in: ProjectSettings = serde_json::from_value(stored).unwrap();
    assert_eq!(opted_in.modo_guion, ScriptMode::Thinking);
}

#[test]
fn project_settings_without_scene_authoring_stay_single() {
    let mut stored = serde_json::to_value(ProjectSettings::default()).unwrap();
    stored.as_object_mut().unwrap().remove("scene_authoring");
    let legacy: ProjectSettings = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(legacy.scene_authoring, SceneAuthoring::Single);
    stored["scene_authoring"] = serde_json::json!("two_stage");
    let opted_in: ProjectSettings = serde_json::from_value(stored).unwrap();
    assert_eq!(opted_in.scene_authoring, SceneAuthoring::TwoStage);
}

#[test]
fn v6_direction_reads_and_round_trips_without_new_fields() {
    let v6 = serde_json::json!({"action":"a","focal_point":"b","composition":"c"});
    let direction: SceneDirection = serde_json::from_value(v6.clone()).unwrap();
    assert_eq!(direction, SceneDirection::basic("a", "b", "c"));
    assert_eq!(serde_json::to_value(&direction).unwrap(), v6);
}

#[test]
fn project_settings_without_render_engine_stay_static_png() {
    let mut stored = serde_json::to_value(ProjectSettings::default()).unwrap();
    assert_eq!(stored["render_engine"], "static_png");
    stored.as_object_mut().unwrap().remove("render_engine");
    let legacy: ProjectSettings = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(legacy.render_engine, RenderEngine::StaticPng);
    stored["render_engine"] = serde_json::json!("animated_html");
    let animated: ProjectSettings = serde_json::from_value(stored).unwrap();
    assert_eq!(animated.render_engine, RenderEngine::AnimatedHtml);
}

#[test]
fn contract_version_is_one() {
    assert_eq!(CONTRACT_VERSION, 15);
}

#[test]
fn ids_and_scene_id() {
    assert_eq!(BeatId::new("b07").scene_id(), "s07");
    assert_eq!(BeatId::from_counter(7).as_str(), "b07");
    assert_eq!(rt(&ProjectId::new("x")), "\"x\"");
    rt(&JobId::new("j"));
}

#[test]
fn pipeline_state_names_are_exact() {
    use PipelineState::*;
    let all = [
        (Borrador, "BORRADOR"),
        (GuionGenerado, "GUION_GENERADO"),
        (GuionAprobado, "GUION_APROBADO"),
        (Segmentado, "SEGMENTADO"),
        (AudioListo, "AUDIO_LISTO"),
        (ImagenesListas, "IMAGENES_LISTAS"),
        (Ensamblado, "ENSAMBLADO"),
        (Editado, "EDITADO"),
    ];
    for (st, name) in all {
        assert_eq!(rt(&st), format!("\"{name}\""));
    }
    for (st, name) in [
        (Stage::Script, "script"),
        (Stage::Segment, "segment"),
        (Stage::Voice, "voice"),
        (Stage::Scenes, "scenes"),
        (Stage::Assemble, "assemble"),
    ] {
        assert_eq!(rt(&st), format!("\"{name}\""));
    }
}

#[test]
fn settings_defaults_and_enums() {
    let s = ProjectSettings::default();
    assert_eq!(s.nodos_objetivo, 20);
    assert_eq!(s.umbral_aprobacion_guion, 8.0);
    assert_eq!(s.max_iteraciones_guion, 5);
    assert!(s.incluir_subtitulos);
    assert_eq!(s.partes_video, 1);
    assert_eq!(s.estilo.preset, "simple-eficaz");
    rt(&s);
    assert_eq!(rt(&Aspect::Vertical), "\"9:16\"");
    assert_eq!(rt(&Aspect::Horizontal), "\"16:9\"");
    assert_eq!(Aspect::Vertical.size(), (1080, 1920));
    assert_eq!(
        rt(&VoiceRef::Builtin("Monica".into())),
        "{\"builtin\":\"Monica\"}"
    );
    rt(&VoiceRef::Sample("voces/a.wav".into()));
    for m in [
        ImageMode::Spec,
        ImageMode::SpecConFragmentoSvg,
        ImageMode::HtmlExperimental,
    ] {
        rt(&m);
    }
}

#[test]
fn project_roundtrip() {
    rt(&sample_project());
    rt(&ProjectSummary {
        id: ProjectId::new("p"),
        nombre: "n".into(),
        estado: PipelineState::Borrador,
        actualizado_en: ts(),
    });
}

#[test]
fn beat_enums_roundtrip() {
    for t in [
        BeatType::Title,
        BeatType::Solo,
        BeatType::Duo,
        BeatType::Prop,
        BeatType::Compare,
        BeatType::Thought,
        BeatType::Alert,
        BeatType::Stat,
        BeatType::Quote,
        BeatType::List,
        BeatType::Cta,
    ] {
        rt(&t);
    }
    for e in [
        Emotion::Neutral,
        Emotion::Tension,
        Emotion::Humor,
        Emotion::Revelation,
        Emotion::Calm,
    ] {
        rt(&e);
    }
    for p in [
        Phase::Gancho,
        Phase::Concepto,
        Phase::Mecanismo,
        Phase::Ejemplo,
        Phase::Peligro,
        Phase::Cierre,
    ] {
        rt(&p);
    }
    assert_eq!(rt(&SceneOrigin::ClienteMcp), "\"cliente_mcp\"");
    assert_eq!(rt(&SceneStatus::ConAdvertencias), "\"con_advertencias\"");
    rt(&sample_beat());
}

#[test]
fn scene_spec_examples_roundtrip() {
    let duo = sample_spec();
    assert_eq!(duo.template, Template::DuoDialogue);
    assert_eq!(duo.camera.movement, CameraMove::PushIn);
    assert!(duo.fragment.is_none());
    let frag: SceneSpec = rt_json(include_str!("fixtures/scene_spec_fragment.json"));
    assert_eq!(frag.fragment.as_ref().unwrap().slot, "prop-1");
}

#[test]
fn scene_spec_rejects_unknown_fields() {
    let mut v: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/scene_spec_duo.json")).unwrap();
    v["sfx"] = serde_json::json!([]);
    assert!(serde_json::from_value::<SceneSpec>(v).is_err());
}

#[test]
fn scene_enums_roundtrip() {
    for t in [
        Template::TitleInfographic,
        Template::SoloReaction,
        Template::DuoDialogue,
        Template::PropFocus,
        Template::ScaleCompare,
        Template::ThoughtMemory,
        Template::AlertScene,
        Template::QuoteCard,
        Template::CtaEnd,
        Template::SceneVector,
        Template::FlowSteps,
        Template::DataFigures,
        Template::CompareSplit,
        Template::TrioGroup,
    ] {
        rt(&t);
    }
    assert_eq!(rt(&Template::TitleInfographic), "\"title-infographic\"");
    for m in [
        CameraMove::None,
        CameraMove::PushIn,
        CameraMove::PullOut,
        CameraMove::PanLeft,
        CameraMove::PanRight,
        CameraMove::DriftUp,
        CameraMove::DriftDown,
        CameraMove::ShakeSoft,
    ] {
        rt(&m);
    }
    for a in [
        CameraAnchor::Center,
        CameraAnchor::Focus,
        CameraAnchor::Top,
        CameraAnchor::Bottom,
    ] {
        rt(&a);
    }
    for k in [
        TransitionKind::Cut,
        TransitionKind::Fade,
        TransitionKind::Dip,
        TransitionKind::Whip,
    ] {
        rt(&k);
    }
}

#[test]
fn errors_roundtrip_and_codes() {
    let all = vec![
        (FerimentyError::NotFound("p".into()), "NOT_FOUND"),
        (
            FerimentyError::InvalidTransition {
                from: PipelineState::Borrador,
                to: PipelineState::Ensamblado,
            },
            "INVALID_TRANSITION",
        ),
        (FerimentyError::StageRunning("p".into()), "STAGE_RUNNING"),
        (
            FerimentyError::Conflict {
                expected: 1,
                actual: 2,
            },
            "CONFLICT",
        ),
        (
            FerimentyError::Validation(sample_report()),
            "SCHEMA_INVALID",
        ),
        (FerimentyError::ResourceBusy("llm".into()), "RESOURCE_BUSY"),
        (FerimentyError::Cancelled, "CANCELLED"),
        (
            FerimentyError::External {
                service: "ollama".into(),
                message: "x".into(),
                retryable: true,
            },
            "EXTERNAL",
        ),
        (FerimentyError::LlmOutput("json".into()), "LLM_OUTPUT"),
        (FerimentyError::ToolMissing("ffmpeg".into()), "TOOL_MISSING"),
        (FerimentyError::PathDenied("../x".into()), "PATH_DENIED"),
        (FerimentyError::Internal("bug".into()), "INTERNAL"),
    ];
    for (e, code) in all {
        assert_eq!(e.code(), code);
        assert!(!e.to_string().is_empty());
        rt(&e);
    }
}

#[test]
fn report_and_issue_roundtrip() {
    rt(&sample_report());
    rt(&ValidationReport::default());
}

#[test]
fn progress_event_example_roundtrip() {
    let ev: ProgressEvent = rt_json(include_str!("fixtures/progress_event.json"));
    assert_eq!(ev.seq, 42);
    assert!(matches!(
        ev.kind,
        EventKind::Progress {
            step: 7,
            total: 20,
            ..
        }
    ));
}

#[test]
fn every_event_kind_roundtrips() {
    let b = BeatId::new("b07");
    let kinds = vec![
        EventKind::StageQueued {
            stage: Stage::Voice,
        },
        EventKind::StageStarted {
            stage: Stage::Voice,
        },
        EventKind::Progress {
            stage: Stage::Scenes,
            step: 1,
            total: 2,
            percent: 0.0,
            message: "m".into(),
            beat_id: Some(b.clone()),
            tok_s: Some(12.5),
        },
        EventKind::Warning {
            stage: Stage::Voice,
            code: "duration_drift".into(),
            message: "m".into(),
        },
        EventKind::SceneReady {
            beat_id: b.clone(),
            spec_hash: "h".into(),
            origin: SceneOrigin::Llm,
            attempts: 1,
        },
        EventKind::SceneFallback {
            beat_id: b.clone(),
            reason: "r".into(),
        },
        EventKind::SceneStale { beat_id: b.clone() },
        EventKind::SceneEdited {
            beat_id: b,
            action: "prompt".into(),
        },
        EventKind::ScriptVersion {
            version: 2,
            score: Some(8.0),
        },
        EventKind::StageCompleted {
            stage: Stage::Assemble,
        },
        EventKind::StageFailed {
            stage: Stage::Assemble,
            code: "EXTERNAL".into(),
            message: "m".into(),
        },
        EventKind::StageCanceled {
            stage: Stage::Script,
        },
        EventKind::StateChanged {
            from: PipelineState::Borrador,
            to: PipelineState::GuionGenerado,
        },
    ];
    for kind in kinds {
        let ev = ProgressEvent {
            seq: 1,
            project_id: ProjectId::new("p"),
            ts: ts(),
            job_id: None,
            kind: kind.clone(),
        };
        rt(&ev);
        rt(&kind);
        rt(&NewEvent {
            project_id: ProjectId::new("p"),
            job_id: Some(JobId::new("j")),
            kind,
        });
    }
}

#[test]
fn pipeline_status_example_roundtrip() {
    let st: PipelineStatus = rt_json(include_str!("fixtures/pipeline_status.json"));
    assert_eq!(st.estado, PipelineState::Segmentado);
    assert_eq!(st.etapas.len(), 5);
    assert_eq!(st.etapas[2].estado, StageRunState::EnCurso);
    rt(&StaleMark {
        stage: Stage::Voice,
        beat_id: Some("b01".into()),
        artifact: "audio".into(),
    });
}

#[test]
fn job_and_media_roundtrip() {
    rt(&Job {
        id: JobId::new("j"),
        project_id: ProjectId::new("p"),
        stage: Some(Stage::Voice),
        status: JobStatus::Succeeded,
        percent: 100.0,
        message: "ok".into(),
        result: Some(serde_json::json!({"x": 1})),
        error: Some(JobError {
            code: "EXTERNAL".into(),
            message: "m".into(),
        }),
        creado_en: ts(),
        iniciado_en: Some(ts()),
        terminado_en: None,
    });
    for s in [
        JobStatus::Queued,
        JobStatus::Running,
        JobStatus::Failed,
        JobStatus::Canceled,
        JobStatus::Interrupted,
    ] {
        rt(&s);
    }
    rt(&BackendInfo {
        adapter: "ollama".into(),
        model: "qwen3".into(),
        license: "Apache-2.0".into(),
    });
    rt(&VoiceInfo::new("Monica", "Mónica", "es", "builtin"));
    rt(&MediaInfo {
        duration_s: 1.5,
        has_audio: true,
        has_video: true,
        width: Some(1080),
        height: Some(1920),
        video: None,
    });
    rt(&RenderFile {
        nombre: "video_v1.mp4".into(),
        url: "/media/x".into(),
        bytes: 10,
        creado_en: ts(),
    });
    rt(&RenderPlan {
        resolution: None,
        aspect: Aspect::Vertical,
        fps: 30,
        clips: vec![PlanClip {
            tempo: None,
            beat_id: "b01".into(),
            png: "/a/s01.png".into(),
            wav: "/a/b01.wav".into(),
            duration_s: 3.0,
            camera_move: "none".into(),
            camera_amount: 1,
            transition: "cut".into(),
            focus: None,
            cache_key: "k".into(),
            second: None,
            frames_dir: None,
            cut: None,
        }],
        ass_path: Some("/a/captions.ass".into()),
        fonts_dir: None,
        clip_ass: Vec::new(),
        parts: vec![vec![0]],
        soundtrack: None,
    });
}

#[test]
fn cancel_token_clones_share_state() {
    let t = CancelToken::new();
    let u = t.clone();
    assert!(!u.is_cancelled());
    t.cancel();
    assert!(u.is_cancelled());
}

// ---- S0 del plan de fidelidad: contratos aditivos (los proyectos v14 y v15 abren sin cambios)

fn schema_keys(schema: &serde_json::Value, def: &str) -> std::collections::BTreeSet<String> {
    schema["$defs"][def]["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("$defs/{def}/properties"))
        .keys()
        .cloned()
        .collect()
}

#[test]
fn direction_without_s0_fields_reads_and_writes_identically() {
    let raw = r#"{"action":"a","focal_point":"f","composition":"c","title":"T","props":["libro"]}"#;
    let d: SceneDirection = serde_json::from_str(raw).unwrap();
    assert!(d.subject.is_none() && d.facts.is_none());
    let again: serde_json::Value = serde_json::from_str(&rt(&d)).unwrap();
    assert_eq!(
        again,
        serde_json::from_str::<serde_json::Value>(raw).unwrap()
    );
}

#[test]
fn direction_with_subject_and_facts_round_trips() {
    let raw = r#"{"action":"a","focal_point":"f","composition":"c",
        "subject":{"name":"pulpo","class":"animal","verb":"tocar el piano","place":"escenario"},
        "facts":{"subject":"pulpo","objects":["piano"],"absent":["llave"],
          "attributes":[{"of":"piano","kind":"color","value":"negro"}],"changes":"entra el pulpo"}}"#;
    let d: SceneDirection = serde_json::from_str(raw).unwrap();
    assert_eq!(d.subject.as_ref().unwrap().name, "pulpo");
    assert_eq!(d.facts.as_ref().unwrap().absent, ["llave"]);
    rt(&d);
}

#[test]
fn spec_without_resolution_is_unchanged_and_with_it_round_trips() {
    let spec = sample_spec();
    assert!(spec.resolution.is_none());
    let value = serde_json::to_value(&spec).unwrap();
    assert!(value.get("resolution").is_none(), "no se serializa vacío");
    let mut with = spec;
    with.resolution = Some(SceneResolution {
        resolved_by: ResolvedBy::Placeholder,
        placeholder: Some(Placeholder {
            subject: "pulpo".into(),
            reason: "sin plantilla de cefalópodo".into(),
        }),
    });
    assert!(rt(&with).contains(r#""resolved_by":"placeholder""#));
}

#[test]
fn scene_schema_declares_resolution_with_the_same_levels() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../ferimenty-playbook/assets/schemas/scene.schema.json"
    ))
    .unwrap();
    let levels = &schema["properties"]["resolution"]["properties"]["resolved_by"]["enum"];
    let declared: Vec<&str> = levels
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let rust: Vec<String> = [
        ResolvedBy::Catalog,
        ResolvedBy::Symbol,
        ResolvedBy::Template,
        ResolvedBy::Free,
        ResolvedBy::Placeholder,
    ]
    .iter()
    .map(|r| {
        serde_json::to_value(r)
            .unwrap()
            .as_str()
            .unwrap()
            .to_string()
    })
    .collect();
    assert_eq!(declared, rust);
}

#[test]
fn brief_sequence_and_facts_are_optional_and_do_not_change_old_json() {
    let seq = BriefSequence {
        position: Some(BriefPosition {
            index: 3,
            total: 12,
            phase: Some(Phase::Mecanismo),
        }),
        premise: Some("cómo el cuerpo reconoce un virus".into()),
        previous: vec![BriefPrevious {
            beat_id: "b02".into(),
            narration: "Entra un virus.".into(),
            shown: vec!["virus".into()],
            ..Default::default()
        }],
        next: Some("las defensas responden".into()),
        already_shown: Some(AlreadyShown {
            subjects: vec!["virus".into()],
            ..Default::default()
        }),
    };
    rt(&seq);
    // Un `BriefSequence` vacío no escribe nada: la parte de brief sin contexto conserva su hash.
    assert_eq!(
        serde_json::to_string(&BriefSequence::default()).unwrap(),
        "{}"
    );
    assert_eq!(serde_json::to_string(&FactSheet::default()).unwrap(), "{}");
}

#[test]
fn metrics_report_keys_match_the_json_schema() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../bench/fidelidad/metrics-report.schema.json"
    ))
    .unwrap();
    let keys = |v: serde_json::Value| -> std::collections::BTreeSet<String> {
        v.as_object().unwrap().keys().cloned().collect()
    };
    let shot = ShotMetrics {
        subject_present: Some(true),
        irrelevant_icon_rate: Some(0.0),
        empty_frame: Some(false),
        gap: Some(false),
        drawing_unavailable: Some(false),
        fallback_honest: Some(true),
        fact_survival: [("spec".to_string(), 0.8)].into(),
        negation_violations: Some(0),
        attribute_match: Some(1.0),
        place_fidelity: Some(1.0),
        prompt_tokens: [("director".to_string(), [900, 700, 300])].into(),
        context_utilization: Some(0.5),
        first_try_valid: Some(true),
        subject_area: Some(0.3),
        sticker: Some(false),
        frame_novelty: Some(12.0),
        dup_in_window: Some(0),
        entity_sha256: Some("a".repeat(64)),
    };
    assert_eq!(
        keys(serde_json::to_value(&shot).unwrap()),
        schema_keys(&schema, "shot")
    );
    let totals = RunMetrics {
        subject_present: Some(0.5),
        sticker_rate: Some(0.0),
        irrelevant_icon_rate: Some(0.0),
        empty_frame_rate: Some(0.0),
        gap_rate: Some(0.1),
        drawing_unavailable_rate: Some(0.1),
        fallback_honest: Some(1.0),
        fact_survival: [("direction".to_string(), 0.7)].into(),
        negation_violations: Some(0),
        attribute_match: Some(0.8),
        place_fidelity: Some(0.6),
        dup_in_window: Some(0),
        frame_novelty_min: Some(8.0),
        first_try_valid: Some(0.9),
        context_utilization: Some(0.4),
        prompt_tokens: [("autor".to_string(), [800, 1300, 500])].into(),
    };
    assert_eq!(
        keys(serde_json::to_value(&totals).unwrap()),
        schema_keys(&schema, "totals")
    );
    let report = MetricsReport {
        metrics_version: METRICS_VERSION,
        run: RunInfo {
            case_set: "comprobacion-nueva".into(),
            model: "qwen3:4b".into(),
            run: 1,
            ..Default::default()
        },
        shots: [("b01".to_string(), shot)].into(),
        totals,
    };
    rt(&report);
    for stage in FACT_STAGES {
        let allowed = schema["$defs"]["fact_survival"]["propertyNames"]["enum"]
            .as_array()
            .unwrap();
        assert!(allowed.iter().any(|a| a == stage));
    }
}

// ---- Modos de IA (plan de modos y conexiones): contrato aditivo

#[test]
fn project_settings_without_ia_are_read_and_written_identically() {
    let settings = ProjectSettings::default();
    let value = serde_json::to_value(&settings).unwrap();
    assert!(
        value.get("ia").is_none(),
        "con valores por defecto no se serializa"
    );
    let back: ProjectSettings = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(back, settings);
    assert!(back.ia.is_default() && back.ia.mode == AiMode::Hibrido && back.ia.route.is_none());
    assert_eq!(
        serde_json::to_value(&back).unwrap(),
        value,
        "el JSON no cambia (ni el hash de entrada)"
    );
}

#[test]
fn ai_settings_round_trip_and_only_serialize_when_they_differ() {
    let ia = AiSettings {
        mode: AiMode::Optimizado,
        route: Some(ExternalRoute::Api),
        third_party_consent: true,
        marks: vec![
            SceneMark {
                beat_id: "b03".into(),
                reason: MarkReason::Placeholder,
                auto: true,
            },
            SceneMark {
                beat_id: "b08".into(),
                reason: MarkReason::Manual,
                auto: false,
            },
        ],
        ..AiSettings::default()
    };
    let settings = ProjectSettings {
        ia,
        ..ProjectSettings::default()
    };
    let json = rt(&settings);
    assert!(json.contains(r#""mode":"optimizado""#) && json.contains(r#""route":"api""#));
    assert!(json.contains(r#""reason":"placeholder""#));
}

#[test]
fn ai_modes_state_what_is_missing_and_never_touch_the_network() {
    let codes =
        |s: &AiSettings| -> Vec<String> { s.validate().into_iter().map(|i| i.code).collect() };
    // Híbrido sin nada externo es válido: no exige nada.
    assert!(AiSettings::default().validate().is_empty() && !AiSettings::default().needs_external());
    // Optimizado y detallado necesitan una IA externa vinculada.
    for mode in [AiMode::Optimizado, AiMode::Detallado] {
        let s = AiSettings {
            mode,
            ..AiSettings::default()
        };
        assert!(s.needs_external());
        assert_eq!(codes(&s), ["ai_external_missing"]);
    }
    // Cualquier vía externa exige el consentimiento de enviar el texto a un tercero.
    let api = AiSettings {
        mode: AiMode::Detallado,
        route: Some(ExternalRoute::Api),
        ..AiSettings::default()
    };
    assert_eq!(codes(&api), ["ai_provider_missing", "ai_consent_missing"]);
    let api = AiSettings {
        provider: Some("Claude".into()),
        ..api
    };
    assert_eq!(codes(&api), ["ai_consent_missing"]);
    assert!(
        AiSettings {
            third_party_consent: true,
            ..api.clone()
        }
        .validate()
        .is_empty()
    );
    // La vía CLI exige además el aviso de términos aceptado.
    let cli = AiSettings {
        route: Some(ExternalRoute::Cli),
        provider: Some("Codex".into()),
        third_party_consent: true,
        ..AiSettings::default()
    };
    assert_eq!(codes(&cli), ["ai_cli_terms_missing"]);
    assert!(
        AiSettings {
            cli_terms_acknowledged: true,
            ..cli
        }
        .validate()
        .is_empty()
    );
    // Proyectos antiguos con `token_budget` se leen sin error y el campo no se vuelve a escribir.
    let old: AiSettings = serde_json::from_str(r#"{"mode":"hibrido","token_budget":0}"#).unwrap();
    assert!(old.validate().is_empty());
    assert!(
        !serde_json::to_string(&old)
            .unwrap()
            .contains("token_budget")
    );
    // Un campo desconocido en `ia` se rechaza: el contrato es cerrado.
    assert!(serde_json::from_str::<AiSettings>(r#"{"mode":"hibrido","otro":1}"#).is_err());
}

fn style_reference(n: u8) -> StyleReference {
    StyleReference {
        id: format!("{:032x}", u128::from(n) + 1),
        mime: "image/png".into(),
        bytes: 1024,
        sha256: format!("{:064x}", u128::from(n) + 1),
        name: format!("referencia-{n}.png"),
    }
}

fn style_codes(s: &AiSettings) -> Vec<String> {
    s.validate_shape().into_iter().map(|i| i.code).collect()
}

#[test]
fn custom_style_is_additive_and_accepts_text_only_images_only_or_both() {
    // Los ajustes sin estilo se serializan igual que antes: el campo no aparece.
    let plain = AiSettings {
        mode: AiMode::Optimizado,
        ..AiSettings::default()
    };
    assert!(!serde_json::to_string(&plain).unwrap().contains("style"));
    let with = |style: StyleRequest| AiSettings {
        mode: AiMode::Optimizado,
        style: Some(style),
        ..AiSettings::default()
    };
    let text = StyleRequest {
        description: Some("acuarela suave, trazos finos, fondo crema".into()),
        references: vec![],
    };
    let images = StyleRequest {
        description: None,
        references: vec![style_reference(1), style_reference(2)],
    };
    let both = StyleRequest {
        description: Some("como la referencia pero más oscuro".into()),
        references: vec![style_reference(1)],
    };
    for style in [text, images, both] {
        let settings = with(style);
        assert!(style_codes(&settings).is_empty(), "{settings:?}");
        let again: AiSettings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(again, settings);
        assert!(!settings.is_default());
    }
    // Ninguna de las dos: vacío no es un estilo.
    for empty in [
        StyleRequest::default(),
        StyleRequest {
            description: Some("   ".into()),
            references: vec![],
        },
    ] {
        assert_eq!(style_codes(&with(empty)), ["ai_style_empty"]);
    }
    // Un campo desconocido dentro del estilo se rechaza.
    assert!(
        serde_json::from_str::<StyleRequest>(r#"{"description":"x","url":"http://x"}"#).is_err()
    );
}

#[test]
fn custom_style_needs_a_paid_ai_mode_and_respects_its_limits() {
    let style = StyleRequest {
        description: Some("trazo de tinta".into()),
        references: vec![],
    };
    // En modo híbrido (IA local) el estilo propio no se usa: se avisa en vez de ignorarlo.
    let hybrid = AiSettings {
        style: Some(style.clone()),
        ..AiSettings::default()
    };
    assert_eq!(style_codes(&hybrid), ["ai_style_needs_external"]);
    let detailed = AiSettings {
        mode: AiMode::Detallado,
        style: Some(style),
        ..AiSettings::default()
    };
    assert!(style_codes(&detailed).is_empty());
    let mut s = detailed.clone();
    s.style.as_mut().unwrap().description = Some("x".repeat(STYLE_DESCRIPTION_MAX + 1));
    assert_eq!(style_codes(&s), ["ai_style_too_long"]);
    let mut s = detailed.clone();
    s.style.as_mut().unwrap().references = (0..=STYLE_REFERENCES_MAX as u8)
        .map(style_reference)
        .collect();
    assert_eq!(style_codes(&s), ["ai_style_too_many_references"]);
    let bad = |edit: &dyn Fn(&mut StyleReference)| {
        let mut s = detailed.clone();
        let mut r = style_reference(1);
        edit(&mut r);
        s.style.as_mut().unwrap().references = vec![r];
        style_codes(&s)
    };
    assert_eq!(
        bad(&|r| r.mime = "image/svg+xml".into()),
        ["ai_style_reference_type"]
    );
    assert_eq!(
        bad(&|r| r.mime = "text/html".into()),
        ["ai_style_reference_type"]
    );
    assert_eq!(
        bad(&|r| r.bytes = STYLE_REFERENCE_MAX_BYTES + 1),
        ["ai_style_reference_size"]
    );
    assert_eq!(bad(&|r| r.bytes = 0), ["ai_style_reference_size"]);
    assert_eq!(
        bad(&|r| r.id = "../../etc/passwd".into()),
        ["ai_style_reference_invalid"]
    );
    assert_eq!(
        bad(&|r| r.name = "../secreto.png".into()),
        ["ai_style_reference_invalid"]
    );
    assert_eq!(
        bad(&|r| r.name = "a\nb.png".into()),
        ["ai_style_reference_invalid"]
    );
}

#[test]
fn saving_settings_validates_the_shape_of_the_style_but_not_the_link() {
    use crate::logic::validate::validate_settings;
    let mut settings = ProjectSettings::default();
    // Elegir un modo de pago sin IA vinculada todavía no impide guardar los ajustes: eso se exige al ilustrar.
    settings.ia.mode = AiMode::Optimizado;
    assert!(validate_settings(&settings, 60.0).ok);
    settings.ia.style = Some(StyleRequest::default());
    let report = validate_settings(&settings, 60.0);
    assert!(!report.ok && report.errors.iter().any(|e| e.code == "ai_style_empty"));
}
