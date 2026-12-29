//! B3 through the production image stage, with a scripted test provider.

mod common;

use common::{Opts, advance_to, create_req, harness, run_stage_ok};
use ferimenty_domain::{
    BeatType, PipelineState, Project, ResolvedBy, SceneAuthoring, SceneSpec, ShotKind, Stage,
};
use ferimenty_playbook::{
    StyleTokens,
    brief::{BriefInput, compose},
};
use ferimenty_ports::{ProjectRepository, ProjectService};
use ferimenty_scene::subject_guard;
use ferimenty_testkit::{FakeLlm, Reply};
use serde_json::{Value, json};
use std::{fs, path::Path};

#[tokio::test]
async fn subject_guard_flag_controls_the_persisted_scene() {
    for (guard, templates) in [(false, false), (true, false), (false, true), (true, true)] {
        check_persisted_scene(guard, templates, "nautilo").await;
    }
}

#[tokio::test]
#[ignore = "requiere las banderas de clase y director v2 en el proceso"]
async fn director_class_reaches_template_for_a_named_animal() {
    assert!(ferimenty_playbook::subject_class::enabled());
    assert!(ferimenty_playbook::prompts::v2_enabled());
    check_persisted_scene(false, true, "Nadia").await;
}

async fn check_persisted_scene(enabled: bool, templates: bool, subject: &str) {
    let mut replies = vec![Reply::Valid; 4]; // Guion, crítico y segmentador.
    let mut direction = json!({
        "title":subject.to_uppercase(),
        "action":format!("{subject} toca el piano"),
        "focal_point":subject,
        "composition":"Sujeto en el centro",
        "cast":[],
        "props":[],
        "emphasis":subject,
        "visual_action":{"subject":subject,"verb":"toca","must_show":[subject],"shot":"medio"}
    });
    if subject == "Nadia" {
        direction["subject_class"] = json!("mamifero");
    } else {
        direction["subject"] = json!({"name":subject,"class":"cefalopodo"});
    }
    replies.push(Reply::Text(direction.to_string()));
    let h = harness(Opts {
        llm: FakeLlm::scripted(replies),
        subject_guard: enabled,
        class_templates: templates,
        ..Opts::default()
    });
    let mut request = create_req(8);
    request.ajustes.scene_authoring = SceneAuthoring::TwoStage;
    let id = h.app.create(request).await.unwrap().id;
    advance_to(&h.app, &id, PipelineState::AudioListo).await;

    let mut project = h.app.get(&id).await.unwrap();
    project.beats[0].texto_narracion = format!("{subject} toca el piano en el teatro.");
    project.beats[0].concepto = subject.into();
    project.beats[0].tipo = BeatType::Prop;
    project.beats[0].personajes_presentes.clear();
    h.repo.save(&project, project.version).await.unwrap();

    run_stage_ok(&h.app, &id, Stage::Scenes).await;
    let saved = h.app.get(&id).await.unwrap();
    let scene = saved.beats[0].escena.as_ref().unwrap();
    assert!(scene.png.is_some());
    if subject == "Nadia" {
        let saved_subject = scene.direction.as_ref().unwrap().subject.as_ref().unwrap();
        assert_eq!(saved_subject.name, subject);
        assert_eq!(saved_subject.class.as_deref(), Some("mamifero"));
    }
    if templates {
        assert_eq!(
            scene.spec.resolution.as_ref().unwrap().resolved_by,
            ResolvedBy::Template
        );
        assert!(scene.spec.cast.is_empty());
        assert_eq!(scene.spec.hero, "props.0");
    } else if enabled {
        let resolution = scene.spec.resolution.as_ref().unwrap();
        assert_eq!(resolution.resolved_by, ResolvedBy::Placeholder);
        assert_eq!(resolution.placeholder.as_ref().unwrap().subject, "nautilo");
        assert!(scene.spec.cast.is_empty() && scene.spec.props.is_empty());
        assert!(
            scene
                .informe
                .as_ref()
                .unwrap()
                .warnings
                .iter()
                .any(|finding| matches!(finding.code.as_str(), "empty_frame" | "subject_missing"))
        );
    } else {
        // Sin guardia tampoco queda la toma vacía: la reposición puede poner la silueta de su
        // clase, pero nunca el marcador.
        assert!(scene.spec.resolution.as_ref().is_none_or(|r| {
            r.resolved_by == ResolvedBy::Template && r.placeholder.is_none()
        }));
    }
}

/// La traza guarda la spec anterior al bloqueo en el mensaje del corrector. La spec final
/// histórica ya tiene el marcador aplicado, así que queda únicamente como referencia del fallo.
#[test]
#[ignore = "requiere los proyectos y las trazas locales de la recuperación de F0.6"]
fn recovered_f06_projects_keep_their_scenic_content() {
    let root = std::env::var("FERIMENTY_RECOVERED_PROJECTS").expect("ruta a fallos-f06");
    let root = Path::new(&root);
    let status: Value =
        serde_json::from_str(&fs::read_to_string(root.join("estado.json")).unwrap()).unwrap();
    let cases = status["casos"].as_array().unwrap();
    for (name, beat_id, incorrect_subject) in [
        ("luthier", "b05", "taller"),
        ("aurora", "b01", "lago helado"),
        ("ajolote", "b03", "Rocío"),
    ] {
        let case = cases.iter().find(|case| case["case"] == name).unwrap();
        let saved = Path::new(case["proyecto"].as_str().unwrap()).join(format!("{name}-low.json"));
        let project: Project = serde_json::from_str(&fs::read_to_string(saved).unwrap()).unwrap();
        let beat = project
            .beats
            .iter()
            .find(|beat| beat.id.as_str() == beat_id)
            .unwrap();
        let scene = beat.escena.as_ref().unwrap();
        let historical = scene
            .spec
            .resolution
            .as_ref()
            .unwrap()
            .placeholder
            .as_ref()
            .unwrap();
        assert_eq!(historical.subject, incorrect_subject);
        let direction = scene.direction.as_ref().unwrap();
        let style = &project.ajustes.estilo;
        let tokens = StyleTokens::load(&style.preset, style.acento.as_deref()).unwrap();
        let mut brief = compose(&BriefInput {
            project: &project,
            beat,
            shot: ShotKind::Single,
            tokens: &tokens,
            findings: &[],
        });
        let trace = root
            .join(case["model"].as_str().unwrap().replace(':', "_"))
            .join(case["repetition"].as_str().unwrap())
            .join(name)
            .join("trace/llm-trace.jsonl");
        let trace = fs::read_to_string(trace).unwrap();
        let traced_candidate = trace.lines().rev().find_map(|line| {
            let row: Value = serde_json::from_str(line).unwrap();
            if row["role"] != "scene_fixer" || row["scope"] != beat_id {
                return None;
            }
            let message = row["request"]["user"].as_str()?;
            let (_, candidate) = message.split_once(
                "CANDIDATO ACTUAL (corrige solo lo señalado y copia el resto idéntico):",
            )?;
            serde_json::Deserializer::from_str(candidate)
                .into_iter::<SceneSpec>()
                .next()?
                .ok()
        });
        let mut candidate = if name == "aurora" {
            // Llama agotó los intentos con specs inválidas. Se reconstruye el respaldo de
            // paisaje con el título y el fondo guardados por la dirección.
            assert!(traced_candidate.is_none());
            let mut candidate = scene.spec.clone();
            candidate.resolution = None;
            candidate
                .title
                .text
                .clone_from(direction.title.as_ref().unwrap());
            candidate
                .bg
                .scene
                .clone_from(&direction.visual_action.as_ref().unwrap().place);
            candidate
        } else {
            traced_candidate.expect("spec candidata en la traza real")
        };
        if name == "luthier" {
            assert!(direction.cast.iter().any(|figure| figure.who == "Julia"));
            assert!(candidate.cast.iter().any(|member| member.id == "cuerpo"));
            brief.cast.clear();
        }
        let before = candidate.clone();
        let findings = subject_guard::apply(
            &mut candidate,
            &brief,
            Some(direction),
            None,
            style,
            &tokens,
        );
        assert!(findings.is_empty(), "{name} {beat_id}: {findings:?}");
        assert_eq!(candidate, before, "{name} {beat_id}");
        println!("{name} {beat_id}: sin marcador «{incorrect_subject}»");
    }
}
