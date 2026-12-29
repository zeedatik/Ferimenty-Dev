use super::*;
use crate::{render, scene::Scene};
use serde_json::Value;
#[test]
fn speech_respects_closures_silence_and_listener() {
    let mut d = json!({"v":3,"cast":["A","B"],"beats":["B saluda"],"speech":{"speaker":0,"curve":[[100,0],[100,2],[100,3],[0,3],[100,1]]}});
    let parse = |d: &Value| Script::parse(&serde_json::to_vec(d).unwrap());
    let s = parse(&d).unwrap();
    let lips = |u| s.expression(0, 0, u).lips;
    assert_eq!(lips(0.), V::ZERO);
    assert!(lips(0.25).y > 0.5);
    assert!(lips(0.5).x > lips(1.).x);
    assert_eq!(lips(0.75), V::ZERO);
    assert!(lips(1.).z > 0.5);
    for n in 0..=120 {
        assert_eq!(s.expression(0, 1, n as f32 / 120.).lips, V::ZERO);
    }
    for bad in [
        json!({"curve":[]}),
        json!({"curve":[[101,0]]}),
        json!({"curve":[[0,8]]}),
        json!({"speaker":2,"curve":[[0,1]]}),
        json!({"curve":vec![[0,0];2401]}),
    ] {
        d["speech"] = bad;
        assert!(parse(&d).is_err());
    }
}
#[test]
#[ignore = "explicit CPU matrix, run with --ignored"]
fn quality_matrix() {
    let kinds = ["human", "biped", "bird", "dragon", "quadruped"];
    let mut scenes = 0;
    let mut frames = 0;
    let mut poses = 0;
    let mut contacts = 0;
    let mut peak = 0_f32;
    let mut max_clipped = 0_f32;
    let mut motion_peak = 0_f32;
    let mut min_changes = usize::MAX;
    for l in kinds {
        for r in kinds {
            for (a, b) in [(80, 120), (100, 100), (120, 80)] {
                for (act, line) in [
                    "Paz caminó",
                    "Paz entregó la pelota a Leo",
                    "Paz saludó",
                    "Paz y Leo chocan los cinco",
                    "Paz saltó",
                    "Paz voló",
                    "Paz asintió",
                    "Paz escucha",
                ]
                .iter()
                .enumerate()
                {
                    let mut d: Value =
                        serde_json::from_str(include_str!("../../examples/studio.json")).unwrap();
                    for (key, kind, t, h) in [("left", l, a, b), ("right", r, b, a)] {
                        d["design"][key]["anatomy"] = json!({"kind":kind,"torso":t,"legs":h,"tail":if kind=="dragon"{90}else{0},"wings":if act==5{85}else{0}});
                    }
                    d["beats"] = json!([line, "Leo escucha."]);
                    d["shot"] = json!(0);
                    d["speech"] = json!({"speaker":act%2,"curve":(0..80).map(|i|[(i*7)%101,i%8]).collect::<Vec<_>>()});
                    for (n, light) in ["studio", "sunset", "moon", "auto"].iter().enumerate() {
                        d["lighting"] = json!(light);
                        let mode = (act + scenes % 4 + a as usize / 20) % 4;
                        d["effects"] = json!({"floor":(["plain","wet","asphalt","water"][mode]),"fog":(scenes*7)%101,"filmic":scenes%3!=0,"materials":{"#DD7390":"paint","#1B9475":"rubber","#617787":"stone","#FEB531":"lamp","#226B72":"leaf"}});
                        let scene = crate::scene::parse(&serde_json::to_vec(&d).unwrap()).unwrap();
                        let Scene::Script(s) = &scene else { panic!() };
                        scenes += 1;
                        assert_eq!(
                            s.beats[0].action,
                            [
                                Action::Walk,
                                Action::Give,
                                Action::Wave,
                                Action::HighFive,
                                Action::Jump,
                                Action::Fly,
                                Action::Nod,
                                Action::Listen
                            ][act]
                        );
                        let mut prev = None;
                        let mut pixels: Option<Vec<u8>> = None;
                        let mut changes = 0;
                        for j in 0..=30 {
                            let t = j as f32 / 30.;
                            let solids = s.pose(t);
                            poses += 1;
                            assert!(solids.iter().all(|p| p.center.is_finite()
                                && p.size.min_element() > 0.
                                && p.rot.is_normalized()
                                && p.color.is_finite()));
                            assert_eq!(s.expression(0, 1 - act % 2, t).lips, V::ZERO);
                            if act == 1 {
                                let c = solids.last().unwrap().center;
                                if let Some(p) = prev {
                                    peak = peak.max(c.distance(p));
                                }
                                prev = Some(c);
                                if matches!(l, "human" | "biped") && matches!(r, "human" | "biped")
                                {
                                    let touch = solids
                                        .iter()
                                        .filter(|p| {
                                            p.size == V::splat(0.098)
                                                && (p.center.distance(c) - 0.272).abs() < 0.001
                                        })
                                        .count();
                                    assert!(touch >= 1 && (j != 15 || touch == 2));
                                    contacts += 1;
                                }
                            }
                            if j % 2 == 0 {
                                let (cam, _, _) = s.view_at(0, t);
                                assert!(cam.target.is_finite() && cam.zoom > 0.);
                                let (w, h) = [(96, 54), (54, 96), (72, 72), (96, 54)][n];
                                let rgb = render::render(&scene, t, w, h);
                                assert_eq!(rgb.len(), w * h * 3);
                                let range = rgb.iter().max().unwrap() - rgb.iter().min().unwrap();
                                assert!(range > 45);
                                let clipped = rgb
                                    .as_chunks::<3>()
                                    .0
                                    .iter()
                                    .filter(|p| p.iter().all(|v| *v >= 252))
                                    .count();
                                max_clipped = max_clipped.max(clipped as f32 / (w * h) as f32);
                                if let Some(last) = pixels.as_ref() {
                                    let delta = rgb
                                        .iter()
                                        .zip(last)
                                        .map(|(a, b)| a.abs_diff(*b) as u32)
                                        .sum::<u32>();
                                    motion_peak = motion_peak.max(delta as f32 / rgb.len() as f32);
                                    if delta > 0 {
                                        changes += 1;
                                    }
                                }
                                if n == 0 && j == 16 {
                                    assert_eq!(rgb, render::render(&scene, t, w, h));
                                }
                                pixels = Some(rgb);
                                frames += 1;
                            }
                        }
                        min_changes = min_changes.min(changes);
                    }
                }
            }
        }
    }
    println!(
        "white_peak={max_clipped} frame_mean_delta_peak={motion_peak} min_changes={min_changes}"
    );
    assert!(max_clipped < 0.2 && motion_peak < 55. && min_changes >= 10);
    println!(
        "scenes={scenes} poses={poses} rendered={frames} hand_contacts={contacts} max_prop_step={peak}"
    );
    assert!(peak < 0.25);
}

#[test]
fn narration_keeps_the_action_and_suppresses_every_mouth() {
    let mut d = json!({"v":3,"cast":["Paz","Leo"],"beats":["Todo salió bien"],"actions":["Leo saltando"],"voice_role":"narration","speech":{"speaker":0,"curve":vec![[95,3];80]}});
    let parse = |d: &Value| Script::parse(&serde_json::to_vec(d).unwrap()).unwrap();
    let narrator = parse(&d);
    assert_eq!(narrator.beats[0].actor, 1);
    assert_eq!(narrator.beats[0].action, Action::Jump);
    d["voice_role"] = json!("dialogue");
    let dialogue = parse(&d);
    d.as_object_mut().unwrap().remove("speech");
    d.as_object_mut().unwrap().remove("voice_role");
    let silent = parse(&d);
    for j in 0..=60 {
        let u = j as f32 / 60.;
        for actor in 0..2 {
            assert_eq!(narrator.expression(0, actor, u).lips, V::ZERO);
        }
        assert!(dialogue.expression(0, 0, u).lips.x > 0.8);
        assert_eq!(dialogue.expression(0, 1, u).lips, V::ZERO);
        let a = narrator.pose(u);
        let b = silent.pose(u);
        assert_eq!(a.len(), b.len());
        assert!(
            a.iter()
                .zip(b)
                .all(|(x, y)| x.center == y.center && x.size == y.size && x.rot == y.rot)
        );
    }
}

#[test]
fn exact_phones_and_silence() {
    let mut d = json!({"v":3,"cast":["A","B"],"beats":["A habla"],"speech":{"speaker":0,"curve":vec![[95,1];40],"phones":[[0,135,"m"],[135,480,"o"],[530,775,"s"],[775,1000,"a"]]}});
    let parse = |d: &Value| Script::parse(&serde_json::to_vec(d).unwrap());
    let s = parse(&d).unwrap();
    for ms in 0..1000 {
        let lips = s.expression(0, 0, ms as f32 / 1000.).lips;
        match ms {
            0..135 | 480..530 => assert_eq!(lips, V::ZERO),
            135..480 => assert!(lips.y > 0.7),
            530..775 => assert!(lips.z > 0.5),
            _ => assert!(lips.x > 0.8),
        }
    }
    for bad in [
        json!([[0, 300, "a"], [210, 400, "f"]]),
        json!([[0, 1001, "a"]]),
        json!([[0, 500, "bad"]]),
    ] {
        d["speech"]["phones"] = bad;
        assert!(parse(&d).is_err());
    }
    d["voice_role"] = json!("narration");
    assert_eq!(parse(&d).unwrap().expression(0, 0, 0.3).lips, V::ZERO);
}

#[test]
fn avenue_mesh_deflects_on_the_animated_rig() {
    let data = include_bytes!("../../examples/avenue.json");
    let stage = Script::parse(data).unwrap();
    let mesh = &stage.meshes[0];
    let offset = mesh.offset(1.);
    let mut first = None;
    let mut peak = 0.0_f32;
    for tick in 1..=480 {
        let t = tick as f32 / 480.;
        let p = mesh.offset(t);
        let last = mesh.offset((tick - 1) as f32 / 480.);
        peak = peak.max(p.distance(last));
        if p.distance(mesh.travel * t) > 0.001 {
            first.get_or_insert(tick);
        }
    }
    assert!(matches!(first, Some(1..480)));
    assert!(peak < 0.04);
    assert!(offset.distance(mesh.travel) > 0.1);
    let mut free: Value = serde_json::from_slice(data).unwrap();
    free["meshes"][0]["collider"] = json!(false);
    let free = Script::parse(free.to_string().as_bytes()).unwrap();
    assert_eq!(free.meshes[0].offset(1.), mesh.travel);
    assert_eq!(mesh.offset(1.), offset);
    eprintln!(
        "avenue contact={first:?}/480 peak_step={peak} deflection={}",
        offset.distance(mesh.travel)
    );
}
