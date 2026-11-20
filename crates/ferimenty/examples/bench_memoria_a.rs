//! Brazo A de la comparación de arquitecturas de memoria (solo esfuerzo bajo): UNA llamada del escritor
//! devuelve `{"text": ..., "memory": ...}` (historia y ficha básica juntas). Se mide contra el brazo B
//! (escritor de solo texto + extractor) de `bench_guion`, primera ronda y sin crítico:
//! tiempo, tokens, JSON válido, banda de palabras, protagonista y consistencia/completitud de la ficha.
//!
//! `cargo run --example bench_memoria_a -- --ideas bench/twil/ronda5/ideas.json --out ...jsonl`

use ferimenty_adapter_llm_ollama::{OllamaBackend, OllamaConfig};
use ferimenty_domain::CancelToken;
use ferimenty_domain::logic::llm_text::{clean_script_text, extract_json};
use ferimenty_domain::logic::script_checks::{check_script, name_in_text, words_band};
use ferimenty_ports::{ChatRequest, LlmBackend, LlmRole, Thinking};
use serde_json::{Value, json};
use std::time::Instant;

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

const SCHEMA_A: &str = r#"{"text":"<el guion narrado completo>","memory":{"setting":{"place":"","era":"","backdrop":""},"protagonist":{"name":"","role":"","appearance":"","goal":""},"cast":[{"name":"","symbol_id":"cuerpo","anchor":""}],"locations":[{"name":"","kind":"principal","description":""}]}}"#;

fn filled(v: &Value, path: &[&str]) -> bool {
    let mut cur = v;
    for key in path {
        cur = &cur[*key];
    }
    cur.as_str()
        .is_some_and(|s| s.chars().any(char::is_alphanumeric))
}

#[tokio::main]
async fn main() {
    let ideas: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(arg("--ideas").expect("--ideas")).unwrap())
            .unwrap();
    let out = arg("--out").expect("--out");
    let llm = OllamaBackend::new(OllamaConfig::default()).expect("ollama");
    let system_template = ferimenty_playbook::asset_str("prompts/escritor_bajo.md").unwrap();
    for idea in &ideas {
        let id = idea["id"].as_str().unwrap();
        let seconds = idea["seconds"].as_f64().unwrap_or(60.0) as f32;
        let band = words_band(seconds);
        let system = format!(
            "{}\n\nSALIDA (sustituye a la anterior): un solo objeto JSON, sin texto fuera de él, escribiendo PRIMERO la historia en \"text\" y DESPUÉS la ficha \"memory\" que describe lo que ya escribiste (nombres y lugares tal como aparecen en el texto):\n{SCHEMA_A}",
            system_template
                .replace("{{idioma}}", "español")
                .replace("{{palabras_min}}", &band.min.to_string())
                .replace("{{palabras_max}}", &band.max.to_string())
                .replace("{{palabras_objetivo}}", &band.target.to_string())
                .replace("{{parrafos_aprox}}", "4"),
        );
        let user = format!(
            "IDEA: {}\nduracion_objetivo: {} s\npalabras: {}-{} (objetivo {})\ntono: {}\n",
            idea["idea"].as_str().unwrap(),
            seconds as u32,
            band.min,
            band.max,
            band.target,
            idea["tone"].as_str().unwrap_or("")
        );
        eprintln!("== A / {id} ==");
        let start = Instant::now();
        let resp = llm
            .chat(
                ChatRequest {
                    role: LlmRole::ScriptWriter,
                    system,
                    user,
                    json_schema: None,
                    temperature: 0.8,
                    max_tokens: 4096,
                    thinking: Thinking::Off,
                    stream_to: None,
                },
                &CancelToken::new(),
            )
            .await
            .expect("chat");
        let secs = start.elapsed().as_secs_f64();
        let parsed = extract_json(&resp.content, "escritor").ok();
        let text = parsed
            .as_ref()
            .and_then(|v| v["text"].as_str())
            .map(clean_script_text);
        let memory = parsed.as_ref().map(|v| v["memory"].clone());
        let findings = text.as_deref().map(|t| check_script(t, seconds, None));
        let mut names: Vec<String> = Vec::new();
        if let Some(m) = &memory {
            if let Some(n) = m["protagonist"]["name"].as_str() {
                names.push(n.into());
            }
            for c in m["cast"].as_array().into_iter().flatten() {
                if let Some(n) = c["name"].as_str() {
                    names.push(n.into());
                }
            }
            for l in m["locations"].as_array().into_iter().flatten() {
                if let Some(n) = l["name"].as_str() {
                    names.push(n.into());
                }
            }
        }
        let present = text
            .as_deref()
            .map_or(0, |t| names.iter().filter(|n| name_in_text(t, n)).count());
        let fields = memory.as_ref().map_or(0, |m| {
            [
                filled(m, &["protagonist", "name"]),
                filled(m, &["protagonist", "role"]),
                filled(m, &["protagonist", "appearance"]),
                filled(m, &["protagonist", "goal"]),
                filled(&m["locations"][0], &["name"]),
                filled(&m["locations"][0], &["description"]),
            ]
            .into_iter()
            .filter(|f| *f)
            .count()
        });
        let row = json!({
            "arch": "A", "id": id, "secs": secs,
            "tokens_out": resp.tokens_out, "tok_s": resp.tokens_out as f64 / secs,
            "truncated": resp.truncated,
            "json_valid": parsed.is_some() && text.is_some() && memory.as_ref().is_some_and(|m| m.is_object()),
            "words": findings.as_ref().map(|f| f.measured.words),
            "band": [band.min, band.max],
            "in_band": findings.as_ref().map(|f| f.measured.words >= band.min && f.measured.words <= band.max),
            "protagonist_ok": findings.as_ref().map(|f| !f.has_code("sin_protagonista_nombrado")),
            "errors": findings.as_ref().map(|f| f.errors.iter().map(|e| e.code.clone()).collect::<Vec<_>>()),
            "memory_fields": [fields, 6],
            "memory_names": [present, names.len()],
            "text": text,
            "raw": resp.content,
        });
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&out)
            .unwrap();
        writeln!(file, "{row}").unwrap();
        eprintln!("   {secs:.0}s json_valid={}", row["json_valid"]);
    }
    let _ = llm.unload().await;
}
