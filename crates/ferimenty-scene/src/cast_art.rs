//! Geometría original del reparto. Las familias comparten el anclaje de cabeza y suelo del plano.

use ferimenty_playbook::CharacterArt;
use std::fmt::Write;

struct Wardrobe {
    skin: &'static str,
    hair: &'static str,
    coat: &'static str,
    light: &'static str,
}

fn wardrobe(id: &str) -> Wardrobe {
    let (skin, hair, coat, light) = match id {
        "defensa" => ("#98634b", "#282332", "#625477", "#ab90b4"),
        "sabio" => ("#c18a68", "#c6c5c2", "#414956", "#8b9baf"),
        "doctor" => ("#b77557", "#302322", "#d4d5ca", "#efede3"),
        "enemigo" => ("#b88365", "#2c2320", "#764545", "#b56a59"),
        _ => ("#d79c77", "#382a26", "#347874", "#73a8a2"),
    };
    Wardrobe {
        skin,
        hair,
        coat,
        light,
    }
}

struct Acting {
    left: (i32, i32),
    right: (i32, i32),
    step: i32,
    tilt: i32,
}

fn acting(pose: &str) -> Acting {
    let (left, right, step, tilt) = match pose {
        "levanta-mano" => ((-27, 69), (35, -14), 0, 0),
        "senala" => ((-27, 69), (44, 30), 0, 0),
        "cubre-oidos" => ((-17, -2), (17, -2), 0, 0),
        "corre" | "marcha" => ((-37, 47), (35, 55), 17, 8),
        "guardia" | "jump" => ((-37, 23), (37, 23), 5, 0),
        "escribe" => ((-12, 56), (14, 53), 0, 5),
        "peek" | "side" | "entrando" => ((-22, 66), (23, 67), 8, -7),
        "slump" => ((-23, 72), (23, 71), 0, 5),
        _ => ((-26, 68), (26, 67), 0, 0),
    };
    Acting {
        left,
        right,
        step,
        tilt,
    }
}

fn expression(out: &mut String, intent: &str, comic: bool) {
    let (brow, mouth) = match intent {
        "happy" | "joy" | "relieved" => ("M-12-7h8 M4-7h8", "M-7 9q7 7 14 0"),
        "worried" | "sad" | "scared" => ("M-12-5l8-3 M4-8l8 3", "M-6 12q6-7 12 0"),
        "angry" | "determined" => ("M-12-8l8 3 M4-5l8-3", "M-6 9h12"),
        "surprised" => ("M-12-9h8 M4-9h8", "M-3 9q3-4 6 0v4q-3 3-6 0Z"),
        "suspicious" | "doubt" => ("M-12-8h8 M4-5l8-4", "M-5 10q5-2 11 1"),
        _ => ("M-12-7h8 M4-7h8", "M-5 10q5 2 10 0"),
    };
    if comic {
        let _ = write!(
            out,
            r##"<path d="M-15-2Q-11-7-4-3L-5 1Q-11 3-15-2Z M4-3Q11-7 15-2Q11 3 5 1Z" fill="#f9e7cb" stroke="#352827" stroke-width="1.3"/><path d="M-9-4v4 M9-4v4" stroke="#252329" stroke-width="3"/><path d="{brow} {mouth} M0-1l-3 7h5" fill="none" stroke="#352827" stroke-width="2.4" stroke-linecap="round"/>"##
        );
        return;
    }
    let _ = write!(
        out,
        r##"<path d="{brow} {mouth}" fill="none" stroke="#352827" stroke-width="1.7" stroke-linecap="round"/><circle cx="-8" cy="-1" r="1.8" fill="#252329"/><circle cx="8" cy="-1" r="1.8" fill="#252329"/>"##
    );
}

fn legs(out: &mut String, feet: i32, step: i32, tone: &str, edge: i32) {
    let (left, right) = (-12 - step, 12 + step);
    let heel = feet - 5;
    let _ = write!(
        out,
        r##"<path d="M-11 64L{left} {heel} M11 64L{right} {heel}" stroke="#232530" stroke-width="{edge}" stroke-linecap="round"/><path d="M-11 66L{left} {heel} M11 66L{right} {heel}" stroke="{tone}" stroke-width="13" stroke-linecap="round"/><path d="M{} {heel}h12 M{right} {heel}h10" stroke="#26232a" stroke-width="8" stroke-linecap="round"/>"##,
        left - 7
    );
}

fn arms(out: &mut String, a: &Acting, coat: &str, skin: &str, comic: bool) {
    let (lx, ly) = a.left;
    let (rx, ry) = a.right;
    let width = if comic { 16 } else { 13 };
    let limbs = if comic {
        format!(
            "M-24 31L{} 49L{lx} {ly} M24 31L{} {}L{rx} {ry}",
            (lx - 28) / 2,
            (rx + 34) / 2,
            (ry + 39) / 2
        )
    } else {
        format!(
            "M-18 28Q-23 46 {lx} {ly} M18 28Q{} {} {rx} {ry}",
            (18 + rx) / 2 + 3,
            (28 + ry) / 2 + 9
        )
    };
    let _ = write!(
        out,
        r##"<path d="{limbs}" fill="none" stroke="#302a30" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/><path d="{limbs}" fill="none" stroke="{coat}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/><circle cx="{lx}" cy="{ly}" r="5.5" fill="{skin}"/><circle cx="{rx}" cy="{ry}" r="5.5" fill="{skin}"/>"##,
        width + 3
    );
}

fn drawn_person(out: &mut String, id: &str, acting: &Acting, intent: &str, feet: i32, comic: bool) {
    let Wardrobe {
        skin,
        hair,
        coat,
        light,
    } = wardrobe(id);
    let (coat, light, edge, jaw, torso) = if comic {
        let (coat, light) = match id {
            "defensa" => ("#734457", "#b27788"),
            "doctor" => ("#897052", "#d2b182"),
            "sabio" => ("#54636a", "#8a9fa0"),
            "enemigo" => ("#5c4242", "#9f6960"),
            _ => ("#a65438", "#dc925f"),
        };
        (
            coat,
            light,
            3,
            20,
            "M-31 29L-18 20L0 25L18 20L31 29L19 70H-18Z",
        )
    } else {
        (
            coat,
            light,
            1,
            15,
            "M-20 29Q-14 21-7 20H7Q14 21 20 29L16 68Q1 73-17 68Z",
        )
    };
    legs(
        out,
        feet,
        acting.step,
        if comic { "#5b3e43" } else { "#4c586c" },
        18,
    );
    arms(out, acting, coat, skin, comic);
    let _ = write!(
        out,
        r##"<path d="{torso}" fill="{coat}" stroke="#3a2a2a" stroke-width="{edge}"/><rect x="-6" y="11" width="12" height="15" rx="4" fill="{skin}"/><path d="M-{jaw} -4C-{jaw} -18 -10 -26 1 -24C17 -25 {jaw} -15 {jaw} -4Q{jaw} 10 9 16Q0 21-9 16Q-{jaw} 10 -{jaw} -4Z" fill="{skin}" stroke="#3a2a2a" stroke-width="{edge}"/><path d="M5-17Q16-17 16-5Q16 12 7 15Q13 5 10-2Z" fill="#8b4433" opacity=".28"/>"##
    );
    if comic {
        let _ = write!(
            out,
            r##"<path d="M-13 25L0 34L14 25L20 32L8 45L13 68H6L0 47L-10 63L-16 58L-7 42L-18 31Z" fill="{light}" stroke="#492e2e" stroke-width="2"/><path d="M-18 69h36v5h-36Z" fill="#492e2e"/>"##
        );
    } else {
        let _ = write!(
            out,
            r##"<path d="M-7 24L0 28L7 24L5 48H-5Z" fill="#efe0c9"/><path d="M-13 27L-15 57M13 27L15 57" stroke="{light}" stroke-opacity=".58" stroke-width="2" stroke-linecap="round"/><path d="M3 26V69" stroke="#242631" opacity=".4" fill="none" stroke-width="1.2"/>"##
        );
    }
    let hair_path = match id {
        "defensa" => {
            "M-17 3Q-24-5-19-14Q-17-23-7-25Q5-31 15-24Q23-21 20-5L15-8L12-15Q3-11-13-14L-16 4Z"
        }
        "sabio" => "M-16 3Q-23-6-16-17Q-13-22-8-21L-12-11L-12 0Z M13-13L7-23Q18-24 19-9L16 2Z",
        _ if comic => {
            "M-21 1L-24-12L-19-24L-11-23L-7-30L2-27L9-31L15-25L21-23L24-10L19 1L15-12L5-10L-3-14L-15-10Z"
        }
        _ => "M-17 3Q-21-7-16-17Q-9-27 5-24Q18-22 18-8L16-1L13-12Q2-8-11-13L-15-5Z",
    };
    let _ = write!(out, r#"<path d="{hair_path}" fill="{hair}"/>"#);
    if id == "sabio" {
        out.push_str(r##"<path d="M-13-2h11v6h-11z M2-2h11v6h-11z M-2 0h4" fill="none" stroke="#423b39" stroke-width="1.3"/>"##);
    }
    if comic {
        out.push_str(r##"<path d="M-22 49l8-4m-8 9l7-4m-7 9l7-4M15 58l6-3m-6 7l5-3" fill="none" stroke="#733925" stroke-width="1.4"/><path d="M-14 5l3 2m21-2l-3 2" stroke="#a95040" opacity=".6" stroke-width="2"/>"##);
    }
    expression(out, intent, comic);
}

fn graphic_person(out: &mut String, id: &str, a: &Acting, intent: &str, feet: i32) {
    let Wardrobe {
        skin,
        hair,
        coat,
        light,
    } = wardrobe(id);
    let (lx, ly) = a.left;
    let (rx, ry) = a.right;
    let hem = feet - 28;
    let left = -10 - a.step;
    let right = 10 + a.step;
    let _ = write!(
        out,
        r##"<path d="M-15 {hem}L{} {feet}H{}L-2 {hem} M3 {hem}L{} {feet}H{}L17 {hem}" fill="#7791a7"/><path d="M-12 24L-27 37L-37 {hem}L34 {hem}L25 35L10 22Z" fill="{coat}"/><path d="M0 25L25 35L34 {hem}H0Z" fill="#202c41" opacity=".61"/><path d="M-13 25L0 36L11 24L4 52L-6 48Z" fill="{light}"/><path d="M-23 38L{lx} {ly} M21 36L{rx} {ry}" stroke="{light}" stroke-width="8" fill="none" stroke-linecap="square"/><path d="M-14-14L8-22L19-7L17 10L4 20L-12 12Z" fill="{skin}"/><path d="M-16 10L-23-12L-10-25L13-25L21-10L4-12L-9-5Z" fill="{hair}"/><path d="M4-3H11 M1 {}h9" stroke="#292731" stroke-width="2.2"/>"##,
        left - 5,
        left + 6,
        right - 5,
        right + 7,
        if matches!(intent, "worried" | "sad") {
            13
        } else {
            11
        }
    );
}

fn hud_person(out: &mut String, a: &Acting, intent: &str, feet: i32, light: &str) {
    let (lx, ly) = a.left;
    let (rx, ry) = a.right;
    let (left, right) = (-13 - a.step, 13 + a.step);
    let heel = feet - 5;
    let visor = match intent {
        "worried" | "angry" | "scared" => "M-15-9l10 4 M5-5l10-4",
        "joy" | "happy" | "relieved" => "M-15-4q5-8 10 0 M5-4q5-8 10 0",
        _ => "M-15-6h10 M5-6h10",
    };
    let _ = write!(
        out,
        r##"<path d="M-14 65L{left} {heel} M14 65L{right} {heel}" fill="none" stroke="#445b70" stroke-width="16"/><path d="M{left} 76V{heel} M{right} 76V{heel}" fill="none" stroke="{light}" stroke-width="3"/><path d="M{} {heel}h16 M{} {heel}h16" stroke="#8190a4" stroke-width="10"/><path d="M-24 32L{lx} {ly} M24 32L{rx} {ry}" fill="none" stroke="#688390" stroke-width="12"/><path d="M-19 22H19L28 37L21 62L13 71H-13L-21 62L-28 37Z" fill="#354d61" stroke="#101d30" stroke-width="3"/><path d="M-18 30h36l6 10-7 13h-34l-7-13Z" fill="#1b3049"/><path d="M-12 39h8l4 5h4l5-8h5" fill="none" stroke="#61e5e1" stroke-width="2.7"/><path d="M-26-15L-16-25H16L26-15V8L16 18H-16L-26 8Z" fill="#748994" stroke="#172535" stroke-width="3.6"/><rect x="-21" y="-14" width="42" height="24" rx="6" fill="#152f45"/><path d="{visor}" fill="none" stroke="#68f0e1" stroke-width="3" stroke-linecap="square"/><path d="M-20 13h8m24 0h8" stroke="{light}" stroke-width="2.5"/>"##,
        left - 8,
        right - 8
    );
}

fn pixel_person(out: &mut String, id: &str, a: &Acting, intent: &str, feet: i32) {
    let Wardrobe {
        skin,
        hair,
        coat,
        light,
    } = wardrobe(id);
    let x = |n: i32| (n as f32 / 4.0).round() as i32 * 4;
    let (left, right, heel) = (x(-12 - a.step), x(12 + a.step), x(feet - 8));
    let (lx, ly) = (x(a.left.0), x(a.left.1));
    let (rx, ry) = (x(a.right.0), x(a.right.1));
    let shadow = "#25213c";
    let _ = write!(
        out,
        r##"<g shape-rendering="crispEdges"><path d="M-20 60H-4V80H{left}V{heel}H{}V80H-20Z M4 60H20V80H{}V{heel}H{right}V80H4Z" fill="#4b5282"/><path d="M{} {heel}h16v8h-16Z M{} {heel}h16v8h-16Z" fill="{shadow}"/><path d="M-24 28H-16V48H{lx}V{ly}H{}V48H-24Z M16 28H24V{ry}H{rx}V{}H16Z" fill="{light}"/><path d="M{lx} {ly}h8v8h-8Z M{rx} {ry}h8v8h-8Z" fill="{skin}"/><path d="M-20 24H20V64H-20Z" fill="{coat}"/><path d="M-16 28H-8V60H-16Z M-4 24H4V56H-4Z" fill="{light}"/><path d="M-20-20H16V-16H20V8H16V16H-16V12H-20Z" fill="{shadow}"/><path d="M-16-16H16V8H12V12H-12V8H-16Z M-4 12H4V24H-4Z" fill="{skin}"/><path d="M-20-16H-12V-24H12V-20H20V-8H12V-12H-12V0H-20Z" fill="{hair}"/><path d="M-12-4h4v4h-4Z M8-4h4v4H8Z M-4 {}h8v4h-8Z" fill="{shadow}"/></g>"##,
        left + 8,
        right + 8,
        left - 4,
        right - 4,
        lx + 8,
        ry + 8,
        if matches!(intent, "worried" | "scared") {
            4
        } else {
            8
        }
    );
}

/// Devuelve la cabeza, el cuerpo y el gesto en coordenadas normalizadas.
pub(crate) fn figure(
    out: &mut String,
    style: CharacterArt,
    id: &str,
    pose: &str,
    intent: &str,
    feet: i32,
) {
    let a = acting(pose);
    let name = match style {
        CharacterArt::Human => "human",
        CharacterArt::Comic => "comic",
        CharacterArt::Graphic => "graphic",
        CharacterArt::Hud => "hud",
        CharacterArt::Pixel => "pixel",
        _ => return,
    };
    let _ = write!(
        out,
        r#"<g data-character-art="{name}" transform="rotate({})">"#,
        a.tilt
    );
    match style {
        CharacterArt::Human | CharacterArt::Comic => {
            drawn_person(out, id, &a, intent, feet, style == CharacterArt::Comic)
        }
        CharacterArt::Graphic => graphic_person(out, id, &a, intent, feet),
        CharacterArt::Hud => hud_person(out, &a, intent, feet, wardrobe(id).light),
        CharacterArt::Pixel => pixel_person(out, id, &a, intent, feet),
        _ => {}
    }
    out.push_str("</g>");
}
