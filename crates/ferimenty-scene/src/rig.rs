//! Reglas geométricas que complementan el esquema JSON común.
use ferimenty_domain::ValidationIssue;
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

pub(crate) fn check(svg: &str, rig: &Value, cine: bool) -> Vec<ValidationIssue> {
    static SCHEMA: OnceLock<jsonschema::Validator> = OnceLock::new();
    let schema = SCHEMA
        .get_or_init(|| jsonschema::validator_for(&ferimenty_playbook::rig_schema()).expect("rig"));
    let fail = |path: String, message: String| ValidationIssue {
        code: "rig_invalid".into(),
        path: format!("/motion/rig{path}"),
        message,
        hint: Some("usa ids únicos de la escena y coordenadas locales".into()),
        fix: None,
    };
    if let Err(err) = schema.validate(rig) {
        return vec![fail(
            err.instance_path().to_string(),
            "estructura, tamaño o valor fuera del contrato".into(),
        )];
    }
    let mut errors = Vec::new();
    let (nodes, ids) = tree(svg);
    let index = |value: &Value| ids.get(value.as_str().unwrap_or("")).copied().unwrap_or(0);
    let contains = |a: usize, b: usize| a != 0 && a < b && b < nodes[a].end;
    let mut goals = Vec::new();
    let mut driven = BTreeSet::new();
    let mut controlled = BTreeSet::new();
    let mut states = BTreeSet::new();
    for (key, fields) in [
        ("actors", &["root", "face", "head_asset"][..]),
        ("contacts", &["source", "target"]),
        ("arms", &["upper", "lower", "hand", "goal"]),
        ("eyes", &["eye", "pupil"]),
        ("parallax", &["target", "mask"]),
        ("continuity", &[]),
        ("poses", &[]),
        ("landmarks", &["target"]),
    ] {
        let list = if key == "parallax" {
            &rig[key]["layers"]
        } else {
            &rig[key]
        };
        for (i, item) in list.as_array().into_iter().flatten().enumerate() {
            let path = format!("/{key}/{i}");
            let refs = fields
                .iter()
                .map(|f| &item[*f])
                .chain(item["parts"].as_array().into_iter().flatten());
            for id in refs.filter_map(Value::as_str) {
                let n = ids.get(id).copied().unwrap_or(0);
                if n == 0 || (nodes[n].hidden && item["head_asset"] != id && item["mask"] != id) {
                    errors.push(fail(
                        path.clone(),
                        format!("falta «{id}» o su id es ambiguo"),
                    ));
                }
            }
            let interval_ok = |w: &Value| w[0].as_f64() < w[1].as_f64();
            if key == "actors" {
                for test in item["verify"].as_array().into_iter().flatten() {
                    let part = index(&test["part"]);
                    if !contains(index(&item["root"]), part)
                        || nodes[part].hidden
                        || !interval_ok(&test["interval"])
                    {
                        errors.push(fail(path.clone(),"la acción necesita una pieza visible del actor y un intervalo creciente".into()));
                    }
                }
            }
            if key == "contacts" {
                if let Some(relative) = item.get("relative_to") {
                    let part = index(&relative["part"]);
                    if part == 0 || nodes[part].hidden {
                        errors.push(fail(
                            path.clone(),
                            "la referencia de ancho debe estar en escena".into(),
                        ));
                    }
                }
                if (item.get("edge_entry").is_some() && item["kind"] != "wrist")
                    || item["occluded"].as_array().into_iter().flatten().any(|w| {
                        !interval_ok(w)
                            || w[0].as_f64() < item["interval"][0].as_f64()
                            || w[1].as_f64() > item["interval"][1].as_f64()
                    })
                {
                    errors.push(fail(path.clone(),"edge_entry solo se aplica a wrist y las oclusiones deben quedar dentro del contacto".into()));
                }
            }
            if matches!(key, "landmarks" | "poses") {
                let keys = item["keys"].as_array().unwrap();
                if keys
                    .windows(2)
                    .any(|w| w[0]["t"].as_f64() >= w[1]["t"].as_f64())
                {
                    errors.push(fail(
                        path.clone(),
                        "ordena las claves por tiempo creciente".into(),
                    ));
                }
                if key == "poses" {
                    let views = item["views"].as_array().unwrap();
                    let parent = nodes[index(&views[0])].parent;
                    if views.iter().any(|v| {
                        let n = index(v);
                        n == 0
                            || nodes[n].hidden
                            || nodes[n].parent != parent
                            || !controlled.insert(n)
                    }) || keys.iter().any(|k| !views.contains(&k["view"]))
                    {
                        errors.push(fail(
                            path.clone(),
                            "usa vistas hermanas exclusivas y claves con vistas declaradas".into(),
                        ));
                    }
                } else if !controlled.insert(index(&item["target"])) {
                    errors.push(fail(
                        path.clone(),
                        "el grupo ya tiene un control de pose o deformación".into(),
                    ));
                }
            }
            if key == "parallax"
                && item.get("mask").is_some()
                && nodes[index(&item["mask"])].kind != "mask"
            {
                errors.push(fail(
                    path.clone(),
                    "mask debe referenciar un elemento mask".into(),
                ));
            }
            if key == "eyes" && !contains(index(&item["eye"]), index(&item["pupil"])) {
                errors.push(fail(
                    path.clone(),
                    "la pupila debe estar dentro del ojo".into(),
                ));
            }
            if key == "arms" {
                let wrist = index(&item["hand"]);
                let end = nodes[wrist].end;
                if wrist != 0 && (end != wrist + 2 || nodes[wrist + 1].kind != "circle") {
                    errors.push(fail(format!("{path}/hand"),"La mano debe ser un grupo con un único circle al final del brazo, sin dedos.".into()));
                }
                goals.push(index(&item["goal"]));
                let parent = nodes[index(&item["upper"])].parent;
                if parent == 0 {
                    errors.push(fail(
                        path.clone(),
                        "agrupa los tres segmentos bajo un mismo grupo del cuerpo".into(),
                    ));
                }
                for field in ["upper", "lower", "hand"] {
                    let segment = &nodes[index(&item[field])];
                    if segment.parent != parent || segment.transformed || segment.kind != "g" {
                        errors.push(fail(
                            path.clone(),
                            "upper, lower y hand deben ser grupos hermanos sin transform".into(),
                        ));
                    }
                    if !driven.insert(item[field].as_str().unwrap()) || item[field] == item["goal"]
                    {
                        errors.push(fail(
                            path.clone(),
                            "un segmento no puede tener dos controles ni ser su propio objetivo"
                                .into(),
                        ));
                    }
                }
            }
            if key == "continuity" && !states.insert(item["id"].as_str().unwrap()) {
                errors.push(fail(path.clone(), "estado repetido".into()));
            }
            if key == "contacts" && item["interval"][0].as_f64() > item["interval"][1].as_f64() {
                errors.push(fail(path.clone(), "intervalo invertido".into()));
            }
            if key == "eyes"
                && (item["gaze"]
                    .as_array()
                    .unwrap()
                    .windows(2)
                    .any(|w| w[0]["t"].as_f64() >= w[1]["t"].as_f64())
                    || item["blink"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|w| w[0].as_f64() >= w[1].as_f64()))
            {
                errors.push(fail(
                    path,
                    "los tiempos de mirada y parpadeo deben crecer".into(),
                ));
            }
        }
    }
    for id in driven {
        let i = ids.get(id).copied().unwrap_or(0);
        if controlled.contains(&i) || goals.iter().any(|g| contains(i, *g) || i == *g) {
            errors.push(fail(
                "/arms".into(),
                "el objetivo debe ser independiente de los segmentos resueltos".into(),
            ));
        }
    }
    if !cine && rig.get("parallax").is_some() {
        errors.push(fail(
            "/parallax".into(),
            "el paralaje requiere nivel cinematográfico".into(),
        ));
    }
    errors
}

#[derive(Default)]
struct Node {
    parent: usize,
    end: usize,
    kind: String,
    hidden: bool,
    transformed: bool,
}

/// El SVG ya está saneado. Los intervalos del recorrido permiten comprobar parentesco en O(1).
fn tree(svg: &str) -> (Vec<Node>, std::collections::BTreeMap<String, usize>) {
    use quick_xml::{Reader, events::Event};
    let mut xml = Reader::from_str(svg);
    let mut nodes = vec![Node::default()];
    let mut stack = vec![0];
    let mut ids = std::collections::BTreeMap::new();
    while let Ok(event) = xml.read_event() {
        match &event {
            Event::Start(e) | Event::Empty(e) => {
                let parent = *stack.last().unwrap();
                let index = nodes.len();
                let kind = e.name().as_ref().to_string();
                let hidden = nodes[parent].hidden
                    || matches!(
                        kind.as_str(),
                        "defs" | "clipPath" | "mask" | "filter" | "pattern"
                    );
                let mut transformed = false;
                for a in e.attributes().flatten() {
                    match a.key.as_ref() {
                        "id" => {
                            ids.entry(a.value.to_string())
                                .and_modify(|n| *n = 0)
                                .or_insert(index);
                        }
                        "transform" => transformed = true,
                        _ => (),
                    }
                }
                nodes.push(Node {
                    parent,
                    end: index + 1,
                    kind,
                    hidden,
                    transformed,
                });
                if matches!(event, Event::Start(_)) {
                    stack.push(index);
                }
            }
            Event::End(_) if stack.len() > 1 => {
                let i = stack.pop().unwrap();
                nodes[i].end = nodes.len();
            }
            Event::Eof => break,
            _ => (),
        }
    }
    (nodes, ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const SVG: &str = r#"<svg><g id="body"><g id="a"/><g id="b"/></g><g id="outside"/></svg>"#;

    #[test]
    fn a_rigged_hand_is_one_circle() {
        let rig = json!({"arms":[{"upper":"a","lower":"b","hand":"palm","goal":"outside","shoulder":[0,0],"lengths":[15,14],"goal_xy":[0,0],"bend":1}]});
        let valid = SVG.replace(
            r#"<g id="b"/>"#,
            r#"<g id="b"/><g id="palm"><circle r="5"/></g>"#,
        );
        assert!(check(&valid, &rig, true).is_empty());
        let complex = valid.replace("<circle", "<path/><circle");
        assert!(
            check(&complex, &rig, true)
                .iter()
                .any(|e| e.path.ends_with("/hand"))
        );
    }

    #[test]
    fn pose_keys_only_select_sibling_views() {
        let mut rig =
            json!({"poses":[{"views":["a","b"],"keys":[{"t":0,"view":"a"},{"t":0.5,"view":"b"}]}]});
        assert!(check(SVG, &rig, true).is_empty());
        rig["poses"][0]["keys"][1]["view"] = json!("outside");
        assert!(!check(SVG, &rig, true).is_empty());
        rig["poses"][0]["views"][1] = json!("outside");
        assert!(!check(SVG, &rig, true).is_empty());
    }

    #[test]
    fn actions_must_belong_to_the_actor() {
        let mut rig = json!({"actors":[{"root":"body","identity":"ana","parts":["a"],
            "verify":[{"part":"a","test":"blink","interval":[0.2,0.6]}]}]});
        assert!(check(SVG, &rig, true).is_empty());
        rig["actors"][0]["verify"][0]["part"] = json!("outside");
        assert!(!check(SVG, &rig, true).is_empty());
    }
}
