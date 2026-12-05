//! Paridad con `bench/fidelidad/libro_hechos.py`: lee una narración por línea (JSON) y escribe
//! los hechos extraídos, también como JSON. Uso: `facts_dump < narraciones.jsonl`.

use ferimenty_playbook::facts::extract;
use serde_json::json;
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(text) = serde_json::from_str::<String>(&line) else {
            continue;
        };
        let facts = extract(&text);
        println!(
            "{}",
            json!({
                "subjects": facts.subjects,
                "objects": facts.objects,
                "attributes": facts.attributes.iter().map(|a| json!({"of": a.of, "kind": a.kind, "value": a.value})).collect::<Vec<_>>(),
                "place": facts.place,
                "absent": facts.absent,
            })
        );
    }
}
