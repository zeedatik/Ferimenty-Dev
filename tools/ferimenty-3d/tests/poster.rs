use serde_json::json;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn render(mode: &str, scene: &str, aa: &str) -> Vec<u8> {
    let mut process = Command::new(env!("CARGO_BIN_EXE_ferimenty-3d"))
        .args([mode, "-", "64", "96", "30", "3"])
        .env("FERIMENTY_3D_AA", aa)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(scene.as_bytes())
        .unwrap();
    let result = process.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

#[test]
fn poster_equals_the_original_second_frame() {
    let mut scene = json!({"v":2, "nodes":[], "shots":[{"camera":{"target":[0,0,0]}}],
        "performance":[{"id":"a","kind":"block","color":"#dd4411",
        "keys":[[0,-1,-1,0,1],[1,1,-1,0,1]],"face":[{"at":0,"mood":"happy"}]}]});
    for timed in [false, true] {
        if timed {
            scene["performance"][0]["dialogue"] = json!(true);
            scene["performance"][0]["speech"] = json!({"curve":[[80,3],[80,3],[80,3],[80,3]],
                "duration_ms":100,"phones":[[0,100,"a"]]});
        }
        for aa in ["1", "2"] {
            let raw = render("rgb24", &scene.to_string(), aa);
            let poster = render("poster", &scene.to_string(), aa);
            let len = 64 * 96 * 3;
            assert_eq!(raw.len(), 3 * len);
            assert_eq!(poster.len(), len);
            assert!(poster == raw[len..2 * len]);
            assert!(poster != raw[..len] && poster != raw[2 * len..]);
            println!("timed={timed} aa={aa}: {} bytes identical", poster.len());
        }
    }
}
