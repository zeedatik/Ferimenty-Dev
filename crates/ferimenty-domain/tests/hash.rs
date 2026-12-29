mod common;
use common::*;
use ferimenty_domain::logic::hash::*;
use ferimenty_domain::{Aspect, VoiceRef};
use serde_json::json;

#[test]
fn sha256_nist_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    // cruza el límite de bloque de 64 bytes (55, 56, 64 bytes de entrada)
    assert_eq!(
        sha256_hex(&[b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    for n in [55usize, 56, 63, 64, 65] {
        assert_eq!(sha256_hex(&vec![b'x'; n]).len(), 64);
    }
}

#[test]
fn canonical_json_orders_keys() {
    let a = json!({"b": 1, "a": {"y": [2, {"d": 1, "c": 2}], "x": "é\"q"}});
    let b: serde_json::Value =
        serde_json::from_str(r#"{"a":{"x":"é\"q","y":[2,{"c":2,"d":1}]},"b":1}"#).unwrap();
    assert_eq!(canonical_json(&a), canonical_json(&b));
    assert_eq!(
        canonical_json(&a),
        r#"{"a":{"x":"é\"q","y":[2,{"c":2,"d":1}]},"b":1}"#
    );
    assert_eq!(hash_json(&a), hash_json(&b));
}

#[test]
fn audio_hash_depends_on_exactly_its_inputs() {
    let b = beat("b01", "Hola mundo");
    let s = ferimenty_domain::ProjectSettings::default();
    let h = audio_input_hash(&b, &s, "say-1");
    assert_eq!(h.len(), 64);
    assert_eq!(h, audio_input_hash(&b, &s, "say-1"), "determinista");

    let mut b2 = b.clone();
    b2.texto_narracion = "Hola mundo!".into();
    assert_ne!(h, audio_input_hash(&b2, &s, "say-1"));
    let mut b3 = b.clone();
    b3.texto_narracion = "  Hola mundo \n".into();
    assert_eq!(
        h,
        audio_input_hash(&b3, &s, "say-1"),
        "espacios en los bordes no invalidan"
    );
    let mut s2 = s.clone();
    s2.voz = VoiceRef::Builtin("Monica".into());
    assert_ne!(h, audio_input_hash(&b, &s2, "say-1"));
    let mut s3 = s.clone();
    s3.idioma = "en".into();
    assert_ne!(h, audio_input_hash(&b, &s3, "say-1"));
    assert_ne!(h, audio_input_hash(&b, &s, "say-2"));
    // campos ajenos no influyen
    let mut b4 = b.clone();
    b4.concepto = "otro".into();
    let mut s4 = s.clone();
    s4.estilo.preset = "hud-dark".into();
    s4.partes_video = 3;
    assert_eq!(h, audio_input_hash(&b4, &s4, "say-1"));
}

#[test]
fn scene_hash_depends_on_exactly_its_inputs() {
    let s = ferimenty_domain::ProjectSettings::default();
    let h = scene_input_hash("sh", &s, "c1");
    assert_eq!(h, scene_input_hash("sh", &s, "c1"));
    assert_ne!(h, scene_input_hash("sh2", &s, "c1"));
    assert_ne!(h, scene_input_hash("sh", &s, "c2"));
    let mut s2 = s.clone();
    s2.estilo.preset = "hud-dark".into();
    assert_ne!(h, scene_input_hash("sh", &s2, "c1"));
    let mut s3 = s.clone();
    s3.estilo.aspecto = Aspect::Horizontal;
    assert_ne!(h, scene_input_hash("sh", &s3, "c1"));
    let mut s4 = s.clone();
    s4.idioma = "en".into();
    s4.voz = VoiceRef::Builtin("x".into());
    assert_eq!(h, scene_input_hash("sh", &s4, "c1"));
}

#[test]
fn audio_and_scene_hashes_never_collide_by_domain() {
    let s = ferimenty_domain::ProjectSettings::default();
    assert_ne!(
        audio_input_hash(&beat("b01", ""), &s, ""),
        scene_input_hash("", &s, "")
    );
}

#[test]
fn staleness_detection() {
    let s = ferimenty_domain::ProjectSettings::default();
    let mut b = beat("b01", "hola");
    assert!(!audio_is_stale(&b, &s, "t"), "sin audio nada es obsoleto");
    assert!(!png_is_stale(&b, &s, "c"));

    let ah = audio_input_hash(&b, &s, "t");
    let b_audio = with_audio(b.clone(), 1.0, &ah);
    assert!(!audio_is_stale(&b_audio, &s, "t"));
    assert!(audio_is_stale(&b_audio, &s, "t2"));
    b.texto_narracion = "otra cosa".into();
    let mut edited = b_audio.clone();
    edited.texto_narracion = b.texto_narracion;
    assert!(audio_is_stale(&edited, &s, "t"));

    let sh = "spechash";
    let ph = scene_input_hash(sh, &s, "c");
    let b_scene = with_scene(beat("b01", "x"), &ph);
    assert!(!png_is_stale(&b_scene, &s, "c"));
    assert!(png_is_stale(&b_scene, &s, "c2"));
    let mut s2 = s.clone();
    s2.estilo.aspecto = Aspect::Horizontal;
    assert!(png_is_stale(&b_scene, &s2, "c"));
}

// La v27 solo cambia el dibujo local de actores no humanos: el arte externo de v25 y v26
// se captura igual y sigue vigente.
#[test]
fn v27_preserves_only_unchanged_full_svg_from_v25_and_v26() {
    let settings = ferimenty_domain::ProjectSettings::default();
    for version in ["scene-compiler/25", "scene-compiler/26"] {
        let old = scene_input_hash("spechash", &settings, version);
        let mut b = with_scene(beat("b01", "x"), &old);
        assert!(png_is_stale(&b, &settings, "scene-compiler/27"));
        b.escena.as_mut().unwrap().spec.art = Some(ferimenty_domain::SceneArt {
            viewbox: "0 0 1080 1920".into(),
            svg: "<circle r=\"3\"/>".into(),
            motion: None,
        });
        assert!(!png_is_stale(&b, &settings, "scene-compiler/27"));
        assert!(png_is_stale(&b, &settings, "scene-compiler/28"));
        b.escena.as_mut().unwrap().spec_hash = "changed".into();
        assert!(png_is_stale(&b, &settings, "scene-compiler/27"));
    }
}
