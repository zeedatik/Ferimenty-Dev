//! ENT-2 y ENT-3 (destino: HTML de la imagen). Cargas hostiles en cada campo de texto de una
//! `SceneSpec` llegan inertes al HTML que se captura con Chromium:
//! `cargo test -p ferimenty-scene --test security`.
//!
//! La prueba es genérica: recorre toda hoja `string` de los ejemplos válidos del playbook, la
//! sustituye por cada carga y, si la spec sigue deserializando (es un campo de texto libre y no
//! un enum), compila y comprueba el HTML. Un campo de texto nuevo queda cubierto sin tocar nada.

use ferimenty_domain::SceneSpec;
use ferimenty_domain::logic::csp;
use ferimenty_playbook::{AssetCatalog, StyleTokens, valid_examples};
use ferimenty_scene::compile_to_html;
use serde_json::Value;
use std::collections::BTreeSet;

const PAYLOADS: &[&str] = &[
    "<script>alert(1)</script>",
    "\"><img src=x onerror=alert(1)>",
    "'><svg onload=alert(1)>",
    "</svg><script>alert(1)</script>",
    "</title><script>alert(1)</script>",
    "' onmouseover='alert(1)",
    "\" onfocus=\"alert(1)\" autofocus=\"",
    "'; DROP TABLE projects;--",
    "../../etc/passwd",
    "%2e%2e%2f",
    "{\\an8\\fs500}",
    "$(touch /tmp/x)",
    "; rm -rf /",
    "file:///etc/passwd",
    "javascript:alert(1)",
    "url(file:///etc/passwd)",
    "\u{202E}txet\u{202C}",
    "a\0b\u{1b}[31m",
];

fn tokens() -> StyleTokens {
    StyleTokens::load("simple-eficaz", None).unwrap()
}

/// Etiquetas y atributos del HTML compilado. Falla si algún atributo no va entre comillas dobles,
/// si hay manejadores `on*`, o si `href`/`src` apuntan fuera del documento.
fn scan(html: &str) -> (BTreeSet<String>, usize) {
    let (mut names, mut scripts) = (BTreeSet::new(), 0);
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        if rest.starts_with('!') {
            rest = &rest[rest.find('>').map_or(rest.len(), |j| j + 1)..];
            continue;
        }
        let end = rest
            .find('>')
            .unwrap_or_else(|| panic!("etiqueta sin cerrar: {rest:.80}"));
        let tag = &rest[..end];
        let closing = tag.starts_with('/');
        let body = tag.trim_start_matches('/').trim_end_matches('/');
        let name: String = body
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        assert!(!name.is_empty(), "etiqueta sin nombre: <{tag}>");
        names.insert(name.to_ascii_lowercase());
        rest = &rest[end + 1..];
        if closing {
            continue;
        }
        // Atributos: `nombre="valor"` o `nombre` suelto, nunca comillas simples ni sin comillas.
        let mut attrs = body[name.len()..].trim();
        while !attrs.is_empty() {
            let n: String = attrs
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '_'))
                .collect();
            assert!(!n.is_empty(), "atributo ilegible en <{tag}>");
            assert!(
                !n.to_ascii_lowercase().starts_with("on"),
                "manejador {n} en <{tag}>"
            );
            attrs = attrs[n.len()..].trim_start();
            if let Some(v) = attrs.strip_prefix('=') {
                let v = v.trim_start();
                let v = v
                    .strip_prefix('"')
                    .unwrap_or_else(|| panic!("valor sin comillas dobles en <{tag}>"));
                let close = v
                    .find('"')
                    .unwrap_or_else(|| panic!("comilla sin cerrar en <{tag}>"));
                let value = &v[..close];
                // La meta de la CSP es la única que lleva `'` legítimas (las fuentes de la política).
                let csp_meta = name == "meta" && n == "content";
                assert!(
                    !value.contains('<') && (csp_meta || !value.contains('\'')),
                    "valor sin escapar: {value}"
                );
                if matches!(
                    n.as_str(),
                    "href" | "xlink:href" | "src" | "srcset" | "action" | "formaction"
                ) {
                    assert!(
                        value.starts_with('#') || n == "href" && value.is_empty(),
                        "{n}={value:?}"
                    );
                }
                attrs = v[close + 1..].trim_start();
            }
        }
        if name.eq_ignore_ascii_case("script") || name.eq_ignore_ascii_case("style") {
            scripts += usize::from(name.eq_ignore_ascii_case("script"));
            let close = format!("</{}>", name.to_ascii_lowercase());
            let at = rest.find(&close).expect("bloque sin cerrar");
            rest = &rest[at..];
        }
    }
    (names, scripts)
}

fn leaves(v: &Value, path: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    match v {
        Value::String(_) => out.push(path.clone()),
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                path.push(i.to_string());
                leaves(x, path, out);
                path.pop();
            }
        }
        Value::Object(o) => {
            for (k, x) in o {
                path.push(k.clone());
                leaves(x, path, out);
                path.pop();
            }
        }
        _ => {}
    }
}

fn set(v: &mut Value, path: &[String], to: &str) {
    let mut cur = v;
    for key in path {
        cur = match cur {
            Value::Array(a) => &mut a[key.parse::<usize>().unwrap()],
            Value::Object(o) => o.get_mut(key).unwrap(),
            _ => unreachable!(),
        };
    }
    *cur = Value::String(to.to_string());
}

#[test]
fn every_free_text_field_reaches_the_html_inert() {
    let (mut compiled, mut fields) = (0usize, 0usize);
    for example in valid_examples() {
        let base: Value = serde_json::from_str(example.json).unwrap();
        let spec: SceneSpec = serde_json::from_value(base.clone()).unwrap();
        let baseline = compile_to_html(&spec, &tokens(), AssetCatalog::embedded());
        let (base_tags, base_scripts) = scan(&baseline.html);
        assert_eq!(
            base_scripts, 1,
            "el HTML estático lleva un solo script constante"
        );
        let mut paths = Vec::new();
        leaves(&base, &mut Vec::new(), &mut paths);
        for path in paths {
            for payload in PAYLOADS {
                let mut v = base.clone();
                set(&mut v, &path, payload);
                // Si es un enum o el esquema lo rechaza, no es un campo de texto libre.
                let Ok(spec) = serde_json::from_value::<SceneSpec>(v) else {
                    continue;
                };
                let out = compile_to_html(&spec, &tokens(), AssetCatalog::embedded());
                let (tags, scripts) = scan(&out.html);
                assert_eq!(
                    scripts, 1,
                    "{} {path:?} {payload:?}: script extra",
                    example.name
                );
                assert!(
                    tags.is_subset(&base_tags),
                    "{} {path:?} {payload:?}: etiquetas nuevas {:?}",
                    example.name,
                    tags.difference(&base_tags).collect::<Vec<_>>()
                );
                compiled += 1;
            }
            fields += 1;
        }
    }
    assert!(
        fields > 20 && compiled > 100,
        "{fields} campos, {compiled} compilaciones"
    );
}

#[test]
fn the_page_carries_a_closed_policy_that_allows_only_its_own_script() {
    let ex = valid_examples().remove(0);
    let spec: SceneSpec = serde_json::from_str(ex.json).unwrap();
    let html = compile_to_html(&spec, &tokens(), AssetCatalog::embedded()).html;
    let head = &html[..html.find("<title>").unwrap()];
    assert!(head.contains("http-equiv=\"Content-Security-Policy\""));
    for needle in [
        "default-src 'none'",
        "connect-src 'none'",
        "img-src 'none'",
        "base-uri 'none'",
    ] {
        assert!(head.contains(needle), "{needle}");
    }
    // La meta va antes que cualquier contenido y autoriza el script por hash.
    let script = html
        .split("<script>")
        .nth(1)
        .and_then(|s| s.split("</script>").next())
        .unwrap();
    assert!(head.contains(&csp::script_hash_source(script)));
    assert!(!head.contains("unsafe-eval") && !head.contains("script-src 'unsafe-inline'"));
}

#[test]
fn quotes_are_escaped_in_text_and_attributes() {
    let ex = valid_examples().remove(0);
    let mut v: Value = serde_json::from_str(ex.json).unwrap();
    v["title"]["text"] = Value::String("It's \"quoted\" & <b>".into());
    let spec: SceneSpec = serde_json::from_value(v).unwrap();
    let html = compile_to_html(&spec, &tokens(), AssetCatalog::embedded()).html;
    assert!(
        html.contains("It&#39;S") || html.contains("IT&#39;S"),
        "{html}"
    );
    assert!(html.contains("&quot;") && html.contains("&lt;B&gt;") || html.contains("&lt;b&gt;"));
    assert!(!html.contains("<b>"));
}
