//! Biblioteca de símbolos (contrato v13): saneador con cargas hostiles, estilo, licencias y recuperación.

use ferimenty_playbook::icons::{Library, sanitize_icon, style_symbol};
use ferimenty_playbook::{AssetCatalog, asset_str};

const HEAD: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">";

fn wrap(inner: &str) -> String {
    format!("{HEAD}{inner}</svg>")
}

#[test]
fn a_tabler_style_icon_is_accepted() {
    let svg = wrap(
        "<path stroke=\"none\" d=\"M0 0h24v24H0z\" fill=\"none\"/><path d=\"M5 3v18\"/><circle cx=\"12\" cy=\"12\" r=\"3\"/>",
    );
    let shapes = sanitize_icon(&svg).expect("válido");
    assert_eq!(shapes.len(), 3);
}

#[test]
fn hostile_payloads_are_rejected() {
    let hostile: Vec<(&str, String)> = vec![
        ("script", wrap("<script>alert(1)</script>")),
        (
            "script en path",
            wrap("<path d=\"M0 0\"><script>alert(1)</script></path>"),
        ),
        (
            "onload en la raíz",
            format!(
                "{} </svg>",
                HEAD.replace("<svg ", "<svg onload=\"alert(1)\" ")
            ),
        ),
        (
            "onclick en path",
            wrap("<path d=\"M0 0\" onclick=\"alert(1)\"/>"),
        ),
        (
            "onmouseover en circle",
            wrap("<circle cx=\"1\" cy=\"1\" r=\"1\" onmouseover=\"x()\"/>"),
        ),
        (
            "foreignObject",
            wrap("<foreignObject width=\"10\" height=\"10\"><div>hola</div></foreignObject>"),
        ),
        (
            "image con href externo",
            wrap("<image href=\"http://evil.test/x.png\" width=\"1\" height=\"1\"/>"),
        ),
        (
            "use con href",
            wrap("<use href=\"http://evil.test/a.svg#x\"/>"),
        ),
        ("use con xlink", wrap("<use xlink:href=\"#a\"/>")),
        (
            "a con javascript",
            wrap("<a href=\"javascript:alert(1)\"><path d=\"M0 0\"/></a>"),
        ),
        (
            "style",
            wrap("<style>@import url(http://evil.test/x.css);</style><path d=\"M0 0\"/>"),
        ),
        (
            "style en atributo",
            wrap("<path d=\"M0 0\" style=\"fill:url(http://evil.test)\"/>"),
        ),
        (
            "animate",
            wrap("<path d=\"M0 0\"><animate attributeName=\"d\" values=\"M0 0\"/></path>"),
        ),
        (
            "set",
            wrap("<set attributeName=\"onmouseover\" to=\"alert(1)\"/>"),
        ),
        (
            "d con función",
            wrap("<path d=\"M0 0 url(http://evil.test)\"/>"),
        ),
        (
            "d con comillas",
            wrap("<path d=\"M0 0&quot; onload=&quot;x\"/>"),
        ),
        ("fill con url", wrap("<path d=\"M0 0\" fill=\"url(#a)\"/>")),
        (
            "fill con javascript",
            wrap("<path d=\"M0 0\" fill=\"javascript:alert(1)\"/>"),
        ),
        (
            "entidad en atributo",
            wrap("<path d=\"M0 0\" fill=\"&lt;script&gt;\"/>"),
        ),
        (
            "doctype con entidad externa",
            format!(
                "<!DOCTYPE svg [<!ENTITY x SYSTEM \"file:///etc/passwd\">]>{}<path d=\"M0 0\"/></svg>",
                HEAD
            ),
        ),
        ("cdata", wrap("<![CDATA[<script>alert(1)</script>]]>")),
        (
            "comentario",
            wrap("<!-- <script>alert(1)</script> --><path d=\"M0 0\"/>"),
        ),
        (
            "instrucción de proceso",
            wrap("<?xml-stylesheet href=\"http://evil.test/x.css\"?><path d=\"M0 0\"/>"),
        ),
        ("texto suelto", wrap("hola<path d=\"M0 0\"/>")),
        ("svg anidado", wrap("<svg><path d=\"M0 0\"/></svg>")),
        (
            "xmlns extra",
            HEAD.replace(
                "<svg ",
                "<svg xmlns:xlink=\"http://www.w3.org/1999/xlink\" ",
            )
            .to_string()
                + "<path d=\"M0 0\"/></svg>",
        ),
        (
            "espacio de nombres ajeno",
            HEAD.replace("http://www.w3.org/2000/svg", "http://evil.test/ns")
                .to_string()
                + "<path d=\"M0 0\"/></svg>",
        ),
        (
            "raíz que no es svg",
            "<html><path d=\"M0 0\"/></html>".to_string(),
        ),
        ("sin formas", wrap("")),
        (
            "lienzo distinto",
            HEAD.replace("0 0 24 24", "0 0 99999 99999").to_string() + "<path d=\"M0 0\"/></svg>",
        ),
        ("etiqueta con prefijo", wrap("<svg:path d=\"M0 0\"/>")),
        ("etiqueta en mayúsculas", wrap("<PATH d=\"M0 0\"/>")),
        (
            "número enorme",
            wrap("<circle cx=\"1e999\" cy=\"1\" r=\"1\"/>"),
        ),
        ("byte nulo", wrap("<path d=\"M0 0\u{0}\"/>")),
        ("XML roto", format!("{HEAD}<path d=\"M0 0\"")),
    ];
    for (name, svg) in hostile {
        assert!(sanitize_icon(&svg).is_err(), "debía rechazar: {name}");
    }
}

#[test]
fn size_and_node_limits_hold() {
    let many = wrap(&"<path d=\"M0 0\"/>".repeat(80));
    assert!(sanitize_icon(&many).unwrap_err().contains("nodos"));
    let long = wrap(&format!("<path d=\"M{}\"/>", "1 ".repeat(5000)));
    assert!(sanitize_icon(&long).is_err());
    let huge = wrap(&format!("<path d=\"M0 0\"/>{}", " ".repeat(20_000)));
    assert!(sanitize_icon(&huge).unwrap_err().contains("bytes"));
}

#[test]
fn the_styled_symbol_only_uses_theme_variables_and_safe_elements() {
    let shapes = sanitize_icon(&wrap(
        "<path stroke=\"none\" d=\"M0 0h24v24H0z\" fill=\"none\"/><path d=\"M5 3v18\"/><path d=\"M1 1h2\" fill=\"currentColor\"/>",
    ))
    .unwrap();
    let sym = style_symbol("demo", &shapes);
    assert!(sym.starts_with("<symbol id=\"p-ic-demo\" viewBox=\"0 0 200 200\">"));
    assert!(!sym.contains("currentColor") && !sym.contains("<script") && !sym.contains("href"));
    // el recuadro de Tabler no se dibuja
    assert!(!sym.contains("M0 0h24v24H0z"));
    // todo color es una variable del tema
    for part in sym
        .split("fill=\"")
        .skip(1)
        .chain(sym.split("stroke=\"").skip(1))
    {
        let v = part.split('"').next().unwrap();
        assert!(v == "none" || v.starts_with("var(--"), "{v}");
    }
}

#[test]
fn scene_art_fills_closed_surfaces_and_leaves_open_details_as_strokes() {
    let lamp = &Library::embedded().get("ic-lamp").unwrap().scene_symbol;
    assert!(
        lamp.contains(
            r#"fill="var(--prop-fill,var(--tok-celeste))" stroke="var(--ink)" d="M5 12h14l-4 -8h-6l-4 8""#
        )
    );
    assert!(lamp.contains(r#"<path d="M12 20v-8"/>"#));
    let envelope = &Library::embedded().get("ic-mail").unwrap().scene_symbol;
    assert!(envelope.contains(r#"stroke="var(--ink)" d="M3 7l9 6l9 -6""#));
    assert!(!lamp.contains("<circle"));
}

#[test]
fn hostile_library_entries_never_reach_the_catalog() {
    let json = format!(
        "{{\"fuente\":\"x\",\"version\":\"1\",\"licencia\":\"MIT\",\"icons\":[\
         {{\"id\":\"bueno\",\"es\":[\"bueno\"],\"svg\":{ok}}},\
         {{\"id\":\"malo\",\"es\":[\"malo\"],\"svg\":{bad}}},\
         {{\"id\":\"\\\"><script>x</script>\",\"es\":[\"inyeccion\"],\"svg\":{ok}}}]}}",
        ok = serde_json::to_string(&wrap("<path d=\"M0 0h2\"/>")).unwrap(),
        bad = serde_json::to_string(&wrap("<script>alert(1)</script>")).unwrap(),
    );
    let lib = Library::load(&json, None).unwrap();
    assert_eq!(lib.icons.len(), 1);
    assert_eq!(lib.icons[0].id, "bueno");
    assert_eq!(lib.rejected.len(), 2);
}

#[test]
fn every_shipped_icon_passes_the_sanitizer() {
    let lib = Library::embedded();
    assert!(lib.rejected.is_empty(), "rechazados: {:?}", lib.rejected);
    assert!(lib.icons.len() >= 700, "{} iconos", lib.icons.len());
    assert_eq!(lib.license, "MIT");
    let cat = AssetCatalog::embedded();
    for icon in &lib.icons {
        assert!(cat.symbol(&format!("p-ic-{}", icon.id)).is_some());
        assert!(!icon.es.is_empty(), "{} sin palabras clave", icon.id);
        assert!(cat.has_prop(&format!("ic-{}", icon.id)));
    }
    assert!(!cat.has_prop("ic-no-existe"));
    assert!(!cat.has_prop("ic-"));
}

#[test]
fn license_and_attribution_ship_with_the_library() {
    let lic = asset_str("library/TABLER-LICENSE").expect("falta la licencia de Tabler");
    assert!(lic.contains("MIT License") && lic.contains("Paweł Kuna"));
    let notices = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../THIRD-PARTY-NOTICES.md"
    ))
    .expect("falta THIRD-PARTY-NOTICES.md en la raíz");
    assert!(notices.contains("Tabler Icons") && notices.contains("MIT"));
}

#[test]
fn lexical_search_is_deterministic_and_ignores_accents_and_plurals() {
    let lib = Library::embedded();
    for (q, want) in [
        ("balón", "ic-ball-football"),
        ("BALON", "ic-ball-football"),
        ("microscopio", "ic-microscope"),
        ("alcancía", "ic-pig-money"),
        ("mochila", "ic-backpack"),
        ("mochilas", "ic-backpack"),
        ("semillas", "ic-seedling"),
        ("cerebro", "ic-brain"),
    ] {
        let hit = lib
            .resolve(q, None)
            .unwrap_or_else(|| panic!("sin resultado para {q}"));
        assert_eq!(hit.id, want, "{q}");
        assert_eq!(lib.resolve(q, None), Some(hit), "no determinista: {q}");
    }
    // una palabra sin dibujo no se resuelve con un icono cualquiera
    assert!(lib.resolve("capitalismo", None).is_none());
    assert!(lib.resolve("", None).is_none());
}

#[test]
fn embeddings_are_versioned_and_consistent_with_the_icons() {
    let lib = Library::embedded();
    let (model, prefix, dim) = lib
        .embedding_info()
        .expect("faltan los embeddings guardados");
    assert_eq!(model, "nomic-embed-text");
    assert_eq!(prefix, "search_query: ");
    assert_eq!(dim, 768);
    // sin vector de consulta la búsqueda sigue funcionando (respaldo léxico determinista)
    assert!(lib.resolve("balón", None).is_some());
    // con un vector que no es de la dimensión se ignora en lugar de fallar
    assert!(lib.resolve("balón", Some(&[0.1, 0.2])).is_some());
}
