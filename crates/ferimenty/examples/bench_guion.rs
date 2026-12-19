//! Arnés de la ronda 5 (esfuerzo del guion): corre SOLO la etapa `guion` (escritor, crítico, extractor)
//! con Ollama real y todo lo demás simulado, y escribe una línea JSON por corrida con las métricas
//! del diseño (puntaje, palabras frente a la banda, protagonista, gancho, completitud y consistencia
//! de la memoria, tiempos y tokens por segundo).
//!
//! Uso (Ollama debe estar libre; compila ANTES de cargar un modelo):
//! `cargo run --release --example bench_guion -- --ideas bench/twil/ronda5/ideas.json \
//!    --efforts low,medium --ids a,b --out bench/twil/ronda5/resultados/low_medium.jsonl`

use async_trait::async_trait;
use ferimenty::SystemClock;
use ferimenty_adapter_llm_ollama::{OllamaBackend, OllamaConfig};
use ferimenty_app::{App, AppConfig, AppDeps, SemaphoreGate, SequentialIdGen};
use ferimenty_domain::logic::hash::script_text_hash;
use ferimenty_domain::logic::memory_checks::{completeness, name_consistency};
use ferimenty_domain::logic::script_checks::{check_script_with_band, story_words_band};
use ferimenty_domain::{
    BackendInfo, CancelToken, FerimentyError, Project, ScriptEffort, Stage, StoryDepth,
};
use ferimenty_ports::{
    ChatRequest, ChatResponse, CreateProject, LlmBackend, LlmRole, PipelineService, ProjectService,
    Thinking,
};
use ferimenty_testkit::{
    FakeAligner, FakeAssembler, FakeCapturer, FakeTts, MemoryArtifactStore, MemoryRepository,
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
struct CallRec {
    role: LlmRole,
    thinking: bool,
    secs: f64,
    tokens_in: u32,
    tokens_out: u32,
    truncated: bool,
    /// Respuesta cruda (solo del extractor, para depurar JSON inválido).
    content: Option<String>,
}

struct TimedLlm {
    inner: OllamaBackend,
    calls: Arc<Mutex<Vec<CallRec>>>,
}

#[async_trait]
impl LlmBackend for TimedLlm {
    async fn chat(
        &self,
        req: ChatRequest,
        cancel: &CancelToken,
    ) -> Result<ChatResponse, FerimentyError> {
        let (role, thinking) = (req.role, !matches!(req.thinking, Thinking::Off));
        let start = Instant::now();
        let r = self.inner.chat(req, cancel).await;
        if let Ok(resp) = &r {
            self.calls.lock().unwrap().push(CallRec {
                role,
                thinking,
                secs: start.elapsed().as_secs_f64(),
                tokens_in: resp.tokens_in,
                tokens_out: resp.tokens_out,
                truncated: resp.truncated,
                content: (role == LlmRole::MemoryExtractor).then(|| resp.content.clone()),
            });
        }
        r
    }
    async fn unload(&self) -> Result<(), FerimentyError> {
        self.inner.unload().await
    }
    async fn ensure_idle(&self) -> Result<(), FerimentyError> {
        self.inner.ensure_idle().await
    }
    fn describe(&self) -> BackendInfo {
        self.inner.describe()
    }
}

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn effort_of(name: &str) -> ScriptEffort {
    match name {
        "medium" => ScriptEffort::Medium,
        "high" => ScriptEffort::High,
        _ => ScriptEffort::Low,
    }
}

fn project_metrics(p: &Project, calls: &[CallRec], secs: f64, status: &str) -> Value {
    let band = story_words_band(p.duracion_objetivo_seg, p.ajustes.profundidad_historia);
    let suggested = None;
    let versions: Vec<Value> = p
        .guion
        .versiones
        .iter()
        .map(|v| {
            let f = check_script_with_band(&v.texto, band, suggested);
            json!({
                "version": v.version,
                "words": f.measured.words,
                "score": v.feedback.as_ref().map(|x| x.score),
                "aprobado": v.feedback.as_ref().map(|x| x.aprobado),
                "errors": f.errors.iter().map(|e| e.code.clone()).collect::<Vec<_>>(),
                "warnings": f.warnings.iter().map(|e| e.code.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    // Versión final: la que lleva la memoria; si no hay, la mejor evaluada; si no, la última.
    let final_version = p
        .guion
        .versiones
        .iter()
        .find(|v| v.continuity.is_some())
        .or_else(|| {
            p.guion
                .versiones
                .iter()
                .filter(|v| v.feedback.is_some())
                .max_by(|a, b| {
                    a.feedback
                        .as_ref()
                        .unwrap()
                        .score
                        .total_cmp(&b.feedback.as_ref().unwrap().score)
                })
        })
        .or_else(|| p.guion.versiones.last());
    let final_json = final_version.map(|v| {
        let f = check_script_with_band(&v.texto, band, suggested);
        let band = f.measured.band.unwrap();
        let hook_ok = !f.has_code("gancho_prohibido")
            && !f.has_code("gancho_largo")
            && !f.has_code("script_hook_weak");
        let memory = v.continuity.as_ref().map(|c| {
            let (filled, required) = completeness(c.meta.depth, c);
            let cast: Vec<String> = v
                .story_memory
                .as_ref()
                .map(|m| m.cast.iter().map(|x| x.name.clone()).collect())
                .unwrap_or_default();
            let (present, total) = name_consistency(&v.texto, c, &cast);
            json!({
                "depth": c.meta.depth,
                "completeness": filled as f64 / required.max(1) as f64,
                "fields": [filled, required],
                "consistency": present as f64 / total.max(1) as f64,
                "names": [present, total],
                "hash_matches_text": c.meta.text_sha256 == script_text_hash(&v.texto),
                "protagonist": c.protagonist.name,
                "json_chars": serde_json::to_string(c).map_or(0, |s| s.chars().count()),
            })
        });
        json!({
            "version": v.version,
            "score": v.feedback.as_ref().map(|x| x.score),
            "aprobado": v.feedback.as_ref().map(|x| x.aprobado),
            "words": f.measured.words,
            "band": [band.min, band.max, band.target],
            "in_band": f.measured.words >= band.min && f.measured.words <= band.max,
            "in_hard_band": f.measured.words >= band.hard_min && f.measured.words <= band.hard_max,
            "protagonist": f.measured.protagonist.as_ref().map(|c| json!({"name": c.name, "count": c.count, "first_word": c.first_word})),
            "protagonist_ok": !f.has_code("sin_protagonista_nombrado"),
            "first_sentence_words": f.measured.first_sentence_words,
            "hook_ok": hook_ok,
            "errors": f.errors.iter().map(|e| e.code.clone()).collect::<Vec<_>>(),
            "warnings": f.warnings.iter().map(|e| e.code.clone()).collect::<Vec<_>>(),
            "memory": memory,
            "text": v.texto,
        })
    });
    let secs_of = |role: LlmRole| -> f64 {
        calls
            .iter()
            .filter(|c| c.role == role)
            .map(|c| c.secs)
            .sum()
    };
    let gen_tokens: u32 = calls.iter().map(|c| c.tokens_out).sum();
    let gen_secs: f64 = calls.iter().map(|c| c.secs).sum();
    json!({
        "status": status,
        "secs_total": secs,
        "secs": {
            "writer": secs_of(LlmRole::ScriptWriter),
            "critic": secs_of(LlmRole::Critic),
            "extractor": secs_of(LlmRole::MemoryExtractor),
        },
        "calls": calls.iter().map(|c| json!({
            "role": c.role, "thinking": c.thinking, "secs": c.secs,
            "tokens_in": c.tokens_in, "tokens_out": c.tokens_out, "truncated": c.truncated, "content": c.content,
            "tok_s": if c.secs > 0.0 { c.tokens_out as f64 / c.secs } else { 0.0 },
        })).collect::<Vec<_>>(),
        "extractor_calls": calls.iter().filter(|c| c.role == LlmRole::MemoryExtractor).count(),
        "tokens_out": gen_tokens,
        "tok_s": if gen_secs > 0.0 { gen_tokens as f64 / gen_secs } else { 0.0 },
        "rounds": p.guion.versiones.len(),
        "versions": versions,
        "final": final_json,
    })
}

#[tokio::main]
async fn main() {
    let ideas: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(arg("--ideas").expect("--ideas")).expect("leer ideas"),
    )
    .expect("ideas JSON");
    let efforts: Vec<ScriptEffort> = arg("--efforts")
        .unwrap_or_else(|| "low".into())
        .split(',')
        .map(effort_of)
        .collect();
    let only: Option<Vec<String>> = arg("--ids").map(|s| s.split(',').map(String::from).collect());
    let out = arg("--out").expect("--out");
    let label = arg("--label").unwrap_or_default();
    let story_depth = arg("--story-depth").map(|value| {
        serde_json::from_value::<StoryDepth>(json!(value))
            .expect("--story-depth: low, medium o high")
    });
    let max_minutes: u64 = arg("--max-minutes")
        .and_then(|s| s.parse().ok())
        .unwrap_or(30);

    for effort in efforts {
        for idea in &ideas {
            let id = idea["id"].as_str().unwrap();
            if only.as_ref().is_some_and(|o| !o.iter().any(|x| x == id)) {
                continue;
            }
            let calls = Arc::new(Mutex::new(Vec::new()));
            let mut cfg = OllamaConfig::default().with_thinking();
            cfg.thinking_budget_tokens = 2048;
            let llm = Arc::new(TimedLlm {
                inner: OllamaBackend::new(cfg).expect("ollama"),
                calls: calls.clone(),
            });
            let clock = Arc::new(SystemClock);
            let repo = Arc::new(MemoryRepository::with_clock(clock.clone()));
            let deps = AppDeps {
                llm,
                tts: Arc::new(FakeTts::new()),
                aligner: Arc::new(FakeAligner),
                vision: None,
                illustrator: None,
                capturer: Arc::new(FakeCapturer::new()),
                motion: Arc::new(FakeCapturer::new()),
                assembler: Arc::new(FakeAssembler::new()),
                repo: repo.clone(),
                jobs: repo.clone(),
                events: repo.clone(),
                artifacts: Arc::new(MemoryArtifactStore::new()),
                clock,
                ids: Arc::new(SequentialIdGen::new("bench")),
                gate: Arc::new(SemaphoreGate::new(1)),
            };
            let app = App::new(deps, AppConfig::default());
            let mut request = CreateProject {
                nombre: id.to_string(),
                prompt_inicial: idea["idea"].as_str().unwrap().to_string(),
                duracion_objetivo_seg: idea["seconds"].as_f64().unwrap_or(60.0) as f32,
                ajustes: Default::default(),
            };
            request.ajustes.esfuerzo = Some(effort);
            request.ajustes.profundidad_historia = story_depth;
            if let Some(tone) = idea["tone"].as_str() {
                request.ajustes.tonos_guion = vec![tone.to_string()];
            }
            let project_id = app.create(request).await.expect("crear").id;
            eprintln!("== {id} / {effort:?} ==");
            let start = Instant::now();
            let job = app
                .run_stage(&project_id, Stage::Script)
                .await
                .expect("lanzar");
            let timer = {
                let app = app.clone();
                let project_id = project_id.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(max_minutes * 60)).await;
                    let _ = app.cancel(&project_id).await;
                })
            };
            let job = app.wait_job(&job).await.expect("esperar");
            timer.abort();
            let secs = start.elapsed().as_secs_f64();
            let project = app.get(&project_id).await.expect("leer");
            let recs = calls.lock().unwrap().clone();
            let mut row = project_metrics(&project, &recs, secs, &format!("{:?}", job.status));
            row["id"] = json!(id);
            row["effort"] = json!(effort);
            row["story_depth"] = json!(story_depth);
            row["label"] = json!(label);
            row["idea"] = idea["idea"].clone();
            row["tone"] = idea["tone"].clone();
            let events = ferimenty_ports::EventQuery::since(&app, &project_id, 0)
                .await
                .unwrap_or_default();
            row["warnings"] = json!(
                events
                    .iter()
                    .filter_map(|e| match &e.kind {
                        ferimenty_domain::EventKind::Warning { code, message, .. } =>
                            Some(format!("{code}: {message}")),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            );
            if let Some(e) = &job.error {
                row["error"] = json!(e.message);
            }
            eprintln!(
                "   {:?} {:.0}s score={} palabras={} memoria={}",
                job.status,
                secs,
                row["final"]["score"],
                row["final"]["words"],
                row["final"]["memory"]["completeness"]
            );
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&out)
                .expect("abrir salida");
            writeln!(file, "{row}").expect("escribir");
        }
    }
}
