//! Shared structured output for local and remote art direction.
use serde_json::Value;
use std::sync::OnceLock;

pub fn schema() -> Value {
    serde_json::from_str(include_str!(
        "../../ferimenty-playbook/assets/schemas/diseno_3d.schema.json"
    ))
    .expect("valid design schema")
}
pub fn validate(design: &Value, count: usize) -> Result<(), String> {
    static VALIDATOR: OnceLock<jsonschema::Validator> = OnceLock::new();
    let validator =
        VALIDATOR.get_or_init(|| jsonschema::validator_for(&schema()).expect("design schema"));
    validator
        .validate(design)
        .map_err(|e| format!("Valor incompatible en {}", e.instance_path()))?;
    let sets = design["sets"].as_array().ok_or("Faltan decorados")?;
    for actor in [&design["left"], &design["right"]] {
        if ["legs", "torso", "tail", "wings"]
            .iter()
            .any(|k| !actor["anatomy"][*k].is_u64())
        {
            return Err("Las proporciones anatómicas deben ser enteras".into());
        }
    }
    let mut previous = None;
    for set in sets {
        let from = set["from"].as_u64().ok_or("from debe ser entero")? as usize;
        if from >= count || previous.map_or(from != 0, |p| p >= from) {
            return Err(
                "Los índices from deben comenzar en 0, aumentar y existir en el guion".into(),
            );
        }
        previous = Some(from);
    }
    if let Some(c) = design.get("cinema") {
        let sites = c["sites"].as_array().ok_or("Faltan lugares")?;
        let shots = c["shots"].as_array().ok_or("Faltan tomas")?;
        if sites.len() != sets.len()
            || shots.len() != count
            || sites.iter().any(|s| {
                s["buildings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|b| !b["x"].is_i64())
            })
        {
            return Err(
                "Se requiere un sitio por decorado, una toma por frase y coordenadas enteras"
                    .into(),
            );
        }
        for (i, shot) in shots.iter().enumerate() {
            let k = shot["place"].as_u64().ok_or("place debe ser entero")? as usize;
            if k >= sets.len()
                || sets[k]["from"].as_u64().unwrap() as usize > i
                || sets
                    .iter()
                    .enumerate()
                    .any(|(j, s)| s["from"] == i && j != k)
                || !shot["advance"].is_i64()
                || shot
                    .get("blocking")
                    .is_some_and(|b| !b["zoom"].is_u64() || !b["yaw"].is_i64())
            {
                return Err(format!(
                    "Lugar o desplazamiento incompatible en la toma {i}. Revisa from y place."
                ));
            }
        }
    }
    for group in sets.iter().chain([&design["left"], &design["right"]]) {
        for p in group["parts"].as_array().ok_or("Faltan piezas")? {
            if !p["roll"].is_i64()
                || ["at", "size"].iter().any(|k| {
                    !p[*k]
                        .as_array()
                        .is_some_and(|v| v.iter().all(Value::is_i64))
                })
            {
                return Err("Coordenadas y giros deben ser enteros".into());
            }
        }
    }
    Ok(())
}

pub fn cinema_schema(count: usize, places: usize) -> Value {
    let mut s = schema()["properties"]["cinema"].take();
    for (key, n) in [("sites", places), ("shots", count)] {
        for bound in ["minItems", "maxItems"] {
            s["properties"][key][bound] = Value::from(n);
        }
    }
    s["properties"]["shots"]["items"]["properties"]["place"]["maximum"] =
        Value::from(places.saturating_sub(1));
    s
}
