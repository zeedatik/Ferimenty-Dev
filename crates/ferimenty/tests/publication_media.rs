//! Compone la portada de una publicación con Chromium real (título sobre la ilustración, en vertical y horizontal).
use ferimenty_adapter_capture_chromium::ChromiumCapturer;
use ferimenty_domain::CancelToken;
use ferimenty_ports::{CaptureLevel, CaptureRequest, SceneCapturer};

fn illustration(w: u32, h: u32) -> String {
    // Una escena nocturna sencilla: fondo, ventanas encendidas y un robot, con la zona de abajo despejada.
    let (wf, hf) = (w as f32, h as f32);
    let mut s = format!(
        "<svg viewBox=\"0 0 {w} {h}\"><defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">\
         <stop offset=\"0\" stop-color=\"#0b1030\"/><stop offset=\"1\" stop-color=\"#1c3a6b\"/></linearGradient></defs>\
         <rect width=\"{w}\" height=\"{h}\" fill=\"url(#g)\"/>"
    );
    for i in 0..14 {
        let x = wf * (0.06 + 0.065 * i as f32);
        let bh = hf * (0.30 + 0.18 * ((i * 7) % 5) as f32 / 5.0);
        s.push_str(&format!(
            "<rect x=\"{x}\" y=\"{y}\" width=\"{bw}\" height=\"{bh}\" fill=\"#10183c\"/>",
            y = hf * 0.66 - bh,
            bw = wf * 0.05
        ));
        for k in 0..5 {
            s.push_str(&format!(
                "<rect x=\"{wx}\" y=\"{wy}\" width=\"{ww}\" height=\"{ww}\" fill=\"#ffd66b\"/>",
                wx = x + wf * 0.012,
                wy = hf * 0.66 - bh + hf * 0.03 * (k as f32 + 1.0),
                ww = wf * 0.012
            ));
        }
    }
    let (cx, cy, r) = (wf * 0.5, hf * 0.40, wf.min(hf) * 0.16);
    s.push_str(&format!(
        "<rect x=\"{x}\" y=\"{y}\" width=\"{bw}\" height=\"{bh}\" rx=\"{rr}\" fill=\"#b8c4d9\"/>\
         <circle cx=\"{ex1}\" cy=\"{cy}\" r=\"{er}\" fill=\"#2ee6ff\"/><circle cx=\"{ex2}\" cy=\"{cy}\" r=\"{er}\" fill=\"#2ee6ff\"/>\
         <rect x=\"{ax}\" y=\"{ay}\" width=\"{aw}\" height=\"{ah}\" fill=\"#8da0c0\"/>",
        x = cx - r,
        y = cy - r * 0.8,
        bw = r * 2.0,
        bh = r * 1.6,
        rr = r * 0.35,
        ex1 = cx - r * 0.45,
        ex2 = cx + r * 0.45,
        er = r * 0.26,
        ax = cx - r * 0.12,
        ay = cy - r * 1.35,
        aw = r * 0.24,
        ah = r * 0.55
    ));
    s.push_str("</svg>");
    s
}

#[tokio::test]
#[ignore = "requiere Chromium local"]
async fn the_cover_puts_the_title_over_the_illustration() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/publicacion");
    std::fs::create_dir_all(&out).unwrap();
    let browser = ChromiumCapturer::default();
    let cases = [
        (
            "vertical",
            (1080u32, 1920u32),
            "El robot que aprendió a hackear su propia jaula",
        ),
        (
            "horizontal",
            (1920, 1080),
            "Byte, el robot que dejó boquiabierto al internet",
        ),
        (
            "largo",
            (1080, 1920),
            "Lo que nadie te contó sobre el robot diminuto que aprendió a hackear un centro de datos entero en una sola noche",
        ),
    ];
    for (name, (w, h), title) in cases {
        let art =
            ferimenty_scene::sanitize_art(&illustration(w, h), (w, h)).expect("ilustración válida");
        let html = ferimenty_app::cover_html(&art.viewbox, &art.svg, title, (w, h));
        let result = browser
            .capture(
                CaptureRequest {
                    html,
                    assets_dir: out.clone(),
                    width: w,
                    height: h,
                    scale: 1,
                    out_png: out.join(format!("portada-{name}.png")),
                    level: CaptureLevel::Dom,
                },
                &CancelToken::new(),
            )
            .await
            .unwrap();
        assert_eq!((result.width, result.height), (w, h));
    }
}
