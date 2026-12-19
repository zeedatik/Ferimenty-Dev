use ferimenty_adapter_llm_ollama::LocalVision;
use ferimenty_domain::CancelToken;
use ferimenty_ports::{Visibility, VisionReviewer};

#[tokio::test]
#[ignore = "requiere Ollama local, qwen3-vl:2b y las capturas del banco de integración"]
async fn read_saved_illustrations() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../pruebas/integracion-local/png");
    for (file, expected) in [
        ("ines.png", Visibility::Yes),
        ("externa.png", Visibility::No),
    ] {
        let start = std::time::Instant::now();
        let result = LocalVision
            .inspect(&root.join(file), &CancelToken::new())
            .await
            .unwrap();
        println!("{file} {:?} {result:?}", start.elapsed());
        assert_eq!(result.glasses, expected);
        assert_eq!(result.raised_hand, expected);
    }
}

#[tokio::test]
#[ignore = "requiere la captura real I01 y qwen3-vl:2b"]
async fn review_handoff() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../pruebas/poses-interaccion/real/png/I01.png");
    let start = std::time::Instant::now();
    let result = LocalVision
        .inspect(&path, &CancelToken::new())
        .await
        .unwrap();
    println!("I01 {:?} {result:?}", start.elapsed());
    assert_eq!(result.cut_off_head, Visibility::No);
}
