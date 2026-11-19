//! Uso:
//!   benchtool catalog <preset> <9:16|16:9> [acento]   -> bloque ESTILO/CATALOGO (copia fiel de scenes.rs::catalog_block)
//!   benchtool check  < {"spec":..,"beat_id":"b07","preset":..,"aspect":..,"acento":null}
//!        -> {parsed, raw_ok, final_ok, autofixed, errors:[..], spec}  (mismo flujo que scenes.rs::check_spec)
//!   benchtool html < {"spec":..,"preset":..,"acento":null}   -> HTML compilado
use ferimenty_domain::{Aspect, SceneSpec, StyleConfig};
use ferimenty_scene::{AssetCatalog, StyleTokens, autofix, compile_to_html, validate_spec};
use serde_json::{Value, json};
use std::io::Read;

fn catalog_block(tokens: &StyleTokens, style: &StyleConfig) -> String {
    let cat = AssetCatalog::embedded();
    let vertical = style.aspecto == Aspect::Vertical;
    let mut s = format!(
        "ESTILO: {} (acento: {})\nCATALOGO\n",
        style.preset,
        style.acento.as_deref().unwrap_or("del fondo")
    );
    s.push_str("plantillas (id: personajes y props con sus slots):\n");
    for (id, t) in &cat.templates {
        let lay = if vertical { &t.v } else { &t.h };
        let cast: Vec<&str> = lay.cast.keys().map(String::as_str).collect();
        let props: Vec<&str> = lay.props.keys().map(String::as_str).collect();
        s.push_str(&format!(
            "- {id}: cast[{}] props[{}] (hasta {} personajes)\n",
            cast.join(","),
            props.join(","),
            t.cast_max
        ));
    }
    let list = |v: Vec<&str>| v.join(", ");
    s.push_str(&format!("personajes: {}\n", list(cat.cast.keys().map(String::as_str).collect())));
    s.push_str(&format!("poses: {}\n", list(cat.poses.iter().map(String::as_str).collect())));
    s.push_str(&format!("expresiones: {}\n", list(cat.expressions.iter().map(String::as_str).collect())));
    s.push_str(&format!("props: {}\n", list(cat.props.keys().map(String::as_str).collect())));
    s.push_str(&format!("marcas: {}\n", list(cat.marks.keys().map(String::as_str).collect())));
    s.push_str(&format!("fondos: {}\n", list(tokens.bgs.keys().map(String::as_str).collect())));
    let ph: Vec<String> = tokens.phase_bg.iter().map(|(k, v)| format!("{k}={v}")).collect();
    s.push_str(&format!("fondo por fase: {}\n", ph.join(", ")));
    s
}

fn style_of(preset: &str, aspect: &str, acento: Option<String>) -> StyleConfig {
    StyleConfig {
        resolucion: None,
        preset: preset.into(),
        aspecto: if aspect == "16:9" { Aspect::Horizontal } else { Aspect::Vertical },
        acento,
    }
}

fn issues(v: &[ferimenty_domain::ValidationIssue]) -> Value {
    json!(v.iter().map(|i| json!({"code": i.code, "path": i.path, "message": i.message, "hint": i.hint, "fix": i.fix})).collect::<Vec<_>>())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cmd = a.get(1).map(String::as_str).unwrap_or("");
    if cmd == "catalog" {
        let st = style_of(&a[2], &a[3], a.get(4).cloned());
        let tokens = StyleTokens::load(&st.preset, st.acento.as_deref()).expect("estilo");
        print!("{}", catalog_block(&tokens, &st));
        return;
    }
    let mut buf = String::new();
    std::io::stdin().read_to_string(&mut buf).unwrap();
    let inp: Value = serde_json::from_str(&buf).expect("stdin JSON");
    let acento = inp["acento"].as_str().map(String::from);
    let st = style_of(inp["preset"].as_str().unwrap_or("simple-eficaz"), inp["aspect"].as_str().unwrap_or("9:16"), acento);
    let mut v = inp["spec"].clone();
    if cmd == "check" {
        // normalize_identity (scenes.rs)
        if let (Some(o), Some(b)) = (v.as_object_mut(), inp["beat_id"].as_str()) {
            o.insert("beat_id".into(), json!(b));
            o.insert("scene_id".into(), json!(format!("s{}", &b[1..])));
            o.insert("aspect".into(), json!(if st.aspecto == Aspect::Vertical { "9:16" } else { "16:9" }));
            o.insert("style_ref".into(), json!(st.preset));
        }
        let report = validate_spec(&v, &st);
        let parsed = serde_json::from_value::<SceneSpec>(v.clone());
        let out = match (report.ok, parsed) {
            (true, Ok(s)) => json!({"parsed":true,"raw_ok":true,"final_ok":true,"autofixed":false,"errors":[],"warnings":issues(&report.warnings),"spec":s}),
            (true, Err(e)) => json!({"parsed":false,"raw_ok":false,"final_ok":false,"autofixed":false,"errors":[{"code":"schema","path":"","message":e.to_string(),"hint":"respeta el esquema","fix":null}],"spec":v}),
            (false, Ok(s)) => {
                let (fixed, log) = autofix(s, &report);
                let fv = json!(fixed);
                let r2 = validate_spec(&fv, &st);
                json!({"parsed":true,"raw_ok":false,"final_ok":r2.ok,"autofixed":r2.ok,"autofix_log":log,"raw_errors":issues(&report.errors),"errors":issues(&r2.errors),"warnings":issues(&r2.warnings),"spec":fv})
            }
            (false, Err(_)) => json!({"parsed":false,"raw_ok":false,"final_ok":false,"autofixed":false,"errors":issues(&report.errors),"spec":v}),
        };
        println!("{out}");
    } else if cmd == "fallback" {
        // fallback_spec real del pipeline: stdin {"beat":{Beat serde},"preset":..,"aspect":..}
        let beat: ferimenty_domain::Beat = serde_json::from_value(inp["beat"].clone()).expect("beat");
        let s = ferimenty_scene::fallback_spec(&beat, &st);
        let fv = json!(s);
        let r = validate_spec(&fv, &st);
        println!("{}", json!({"spec": fv, "final_ok": r.ok, "errors": issues(&r.errors)}));
    } else if cmd == "html" {
        let spec: SceneSpec = serde_json::from_value(v).expect("spec");
        let tokens = StyleTokens::load(&st.preset, st.acento.as_deref()).expect("estilo");
        let c = compile_to_html(&spec, &tokens, AssetCatalog::embedded());
        print!("{}", c.html);
    } else {
        eprintln!("uso: catalog|check|html");
        std::process::exit(2);
    }
}
