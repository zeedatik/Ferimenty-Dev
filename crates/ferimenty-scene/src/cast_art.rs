//! Geometría original del reparto. Las familias comparten el anclaje de cabeza y suelo del plano.

use ferimenty_domain::{
    CharacterLook, FacialHair, Garment, HairShape, LookColor, Presentation, SkinTone,
};
use ferimenty_playbook::CharacterArt;
use std::fmt::Write;

struct Wardrobe {
    skin: &'static str,
    hair: &'static str,
    coat: &'static str,
    light: &'static str,
}

fn swatch(color: LookColor) -> (&'static str, &'static str) {
    match color {
        LookColor::Black => ("#2d2d36", "#656474"),
        LookColor::Brown => ("#67482e", "#a2805d"),
        LookColor::Blond => ("#b48649", "#dcb574"),
        LookColor::Gray => ("#747783", "#abb1ba"),
        LookColor::White => ("#d9d6cc", "#f1eee9"),
        LookColor::Red => ("#9f4045", "#df7978"),
        LookColor::Green => ("#427351", "#90b788"),
        LookColor::Blue => ("#3d628b", "#7a9dcc"),
        LookColor::Yellow => ("#c39534", "#f3cd70"),
        LookColor::Purple => ("#715382", "#a58bb9"),
    }
}

fn wardrobe(id: &str, look: Option<&CharacterLook>) -> Wardrobe {
    if let Some(look) = look {
        let skins = ["#d79c77", "#98634b", "#c18a68", "#e1b294", "#ab7158"];
        let hairs = ["#382a26", "#242530", "#623d2c", "#54434a", "#79604a"];
        let coats = [
            ("#347874", "#73a8a2"),
            ("#79536c", "#ad829d"),
            ("#6f6146", "#c1a669"),
            ("#38567c", "#658ab5"),
            ("#854f40", "#c27c62"),
            ("#47594a", "#829d79"),
        ];
        let n = look.variant as usize;
        let (coat, light) = look
            .garment_color
            .map_or(coats[(n >> 8) % coats.len()], swatch);
        return Wardrobe {
            skin: match look.skin {
                Some(SkinTone::Light) => "#f3c5a5",
                Some(SkinTone::Medium) => "#d99c72",
                Some(SkinTone::Brown) => "#a46848",
                Some(SkinTone::Dark) => "#704331",
                None => skins[(n >> 4) % skins.len()],
            },
            hair: look
                .hair_color
                .map_or(hairs[(n >> 12) % hairs.len()], |color| swatch(color).0),
            coat,
            light,
        };
    }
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

pub(crate) fn hair_shape(look: &CharacterLook) -> &'static str {
    match look.hair {
        HairShape::Short => "M-17 3Q-21-7-16-17Q-9-27 5-24Q18-22 18-8L16-1L13-12Q2-8-11-13L-15-5Z",
        HairShape::Curly => {
            "M-17 2Q-23 0-20-7Q-26-13-19-17Q-20-24-12-25Q-7-31-2-27Q5-32 10-26Q19-28 20-21Q27-18 22-11Q25-3 17 3L13-10Q4-13-12-12Z"
        }
        HairShape::Bob => {
            "M-20 12Q-24-4-19-17Q-13-28 0-27Q16-27 21-13Q24-1 18 16L12 12Q17 3 13-10Q1-9-11-15Q-19-5-12 13Z"
        }
        HairShape::Long => {
            "M-18 0Q-22-16-10-23Q5-30 17-21Q26-13 21 4L25 26Q18 32 13 25L14-10Q5-6-12-16L-15 0L-12 25Q-20 30-25 23Z"
        }
        HairShape::Tied => {
            "M-16-4Q-21-14-13-22Q-4-29 10-25Q20-21 19-11Q27-15 32-8Q36 3 28 18L21 10Q25 4 23-4L16-8L10-14Q0-8-13-13Z"
        }
        HairShape::Shaved => "M-14-13Q-6-23 4-21Q13-21 16-12Q5-17-14-13Z",
    }
}

pub(crate) fn hair_color(look: &CharacterLook) -> &'static str {
    wardrobe("", Some(look)).hair
}

pub(crate) fn rider_colors(look: &CharacterLook) -> (&'static str, &'static str) {
    let outfit = wardrobe("", Some(look));
    (outfit.skin, outfit.coat)
}

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Rest,
    Wave,
    Point,
    Support,
    Grip,
}

struct Acting {
    hand: Hand,
    gaze: bool,
    speaking: bool,
    tool: bool,
    embrace: bool,
    foreground: bool,
    left: (i32, i32),
    right: (i32, i32),
    step: i32,
    tilt: i32,
}

fn acting(pose: &str) -> Acting {
    let (left, right, step, tilt) = match pose {
        "levanta-mano" => ((-27, 69), (38, -12), 0, 0),
        "door" => ((-26, 68), (44, 54), 0, 0),
        "hammer" => ((-26, 68), (44, 48), 0, 0),
        "pickup" | "offer" => ((-26, 68), (48, 43), 0, 0),
        "receive" => ((-26, 68), (48, 43), 0, 0),
        "speak" => ((-27, 68), (46, 26), 0, 0),
        "listen" | "gaze" | "embrace" => ((-27, 68), (26, 68), 0, 0),
        "senala-arriba" => ((-27, 69), (34, -15), 0, 0),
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
        hand: match pose {
            "levanta-mano" => Hand::Wave,
            "senala" | "senala-arriba" => Hand::Point,
            "pickup" | "offer" | "receive" | "speak" => Hand::Support,
            "door" | "hammer" | "guardia" | "corre" | "marcha" | "escribe" => Hand::Grip,
            _ => Hand::Rest,
        },
        gaze: matches!(
            pose,
            "offer" | "receive" | "speak" | "listen" | "gaze" | "embrace"
        ),
        speaking: pose == "speak",
        tool: pose == "hammer",
        embrace: pose == "embrace",
        foreground: matches!(pose, "escribe" | "cubre-oidos" | "guardia"),
        left,
        right,
        step,
        tilt,
    }
}

/// El giro de la figura desplaza los pies respecto del centro de la cabeza.
pub(crate) fn foot_offset(pose: &str, feet: f32) -> (f32, f32) {
    let (sin, cos) = (acting(pose).tilt as f32).to_radians().sin_cos();
    (-feet * sin, feet * cos)
}

fn expression(out: &mut String, intent: &str, comic: bool, a: &Acting) {
    let (brow, mouth) = match intent {
        "joy" => ("M-12-7q4-4 8 0 M4-7q4-4 8 0", "M-7 8Q0 11 7 8Q0 21-7 8Z"),
        "relieved" => ("M-12-6q4-2 8 0 M4-6q4-2 8 0", "M-5 9q5 5 10 0"),
        "calm" => ("M-12-6h7 M5-6h7", "M-4 10q4 2 8 0"),
        "happy" => ("M-12-7h8 M4-7h8", "M-7 9q7 7 14 0"),
        "scared" => ("M-13-6q4-6 9-3 M4-9q5-3 9 3", "M-5 12Q0 3 5 12Q0 15-5 12Z"),
        "sad" => ("M-13-5q5 0 9-4 M4-9q4 4 9 4", "M-5 13q5-5 10 0"),
        "worried" => ("M-12-5l8-3 M4-8l8 3", "M-6 12q6-7 12 0"),
        "determined" => ("M-12-8l8 2 M4-6l8-2", "M-5 11L5 9"),
        "angry" => ("M-12-8l8 3 M4-5l8-3", "M-6 9h12"),
        "surprised" => ("M-12-9h8 M4-9h8", "M-3 9q3-4 6 0v4q-3 3-6 0Z"),
        "doubt" => ("M-12-5h8 M4-8q4-4 8 0", "M-4 10l4-1 5 2"),
        "suspicious" => ("M-12-8h8 M4-5l8-4", "M-5 10q5-2 11 1"),
        _ => ("M-12-7h8 M4-7h8", "M-5 10q5 2 10 0"),
    };
    let mouth = if a.speaking {
        "M-5 8Q0 10 6 8Q1 19-5 8Z"
    } else {
        mouth
    };
    if a.gaze {
        out.push_str(r#"<g data-gaze="partner" transform="translate(2 0)">"#);
    }
    out.push_str(r#"<g data-part="eyes">"#);
    if a.gaze && !comic {
        out.push_str(r##"<g fill="#fff6e5"><ellipse cx="-10" cy="-1" rx="4" ry="3.2"/><ellipse cx="6" cy="-1" rx="4" ry="3.2"/></g>"##);
    }
    if comic {
        let pupil = if a.gaze {
            "M-7-4v4 M11-4v4"
        } else {
            "M-9-4v4 M9-4v4"
        };
        let _ = write!(
            out,
            r##"<path d="M-15-2Q-11-7-4-3L-5 1Q-11 3-15-2Z M4-3Q11-7 15-2Q11 3 5 1Z" fill="#f9e7cb" stroke="#352827" stroke-width="1.3"/><path d="{pupil}" stroke="#252329" stroke-width="3"/></g><g fill="none" stroke="#352827" stroke-width="2.4" stroke-linecap="round"><path data-part="brows" d="{brow}"/><path d="M0-1l-3 7h5"/><path data-part="mouth" d="{mouth}"/></g>"##
        );
        return;
    }
    let _ = write!(
        out,
        r##"<circle cx="-8" cy="-1" r="1.8" fill="#252329"/><circle cx="8" cy="-1" r="1.8" fill="#252329"/></g><g fill="none" stroke="#352827" stroke-width="1.7" stroke-linecap="round"><path data-part="brows" d="{brow}"/><path data-part="mouth" d="{mouth}"/></g>"##
    );
}

fn legs(out: &mut String, feet: i32, step: i32, tone: &str, edge: i32) {
    for side in [-1, 1] {
        let ankle = side * (12 + step);
        let heel = feet - 5;
        let knee = side * (11 + step / 2) + if step > 10 { 9 } else { 2 };
        let mid = (64 + heel) / 2;
        let limb = format!("M{} 64L{knee} {mid}L{ankle} {heel}", side * 11);
        let _ = write!(
            out,
            r##"<g data-joint="knee" data-bones="{} 64 {knee} {mid} {ankle} {heel}" fill="none" stroke-linejoin="round" stroke-linecap="round"><path d="{limb}" stroke="#232530" stroke-width="{edge}"/><path d="{limb}" stroke="{tone}" stroke-width="13"/><path d="{limb}" transform="translate(-3 0)" stroke="#ddeaff" stroke-width="2" opacity=".2"/><path d="M{ankle} {heel}h{}" stroke="#26232a" stroke-width="9"/></g>"##,
            side * 11,
            side * 7
        );
    }
}

fn hand(out: &mut String, kind: Hand, skin: &str, x: i32, y: i32, angle: i32) {
    let (shape, lines) = match kind {
        Hand::Wave => (
            "M-4 5Q-7 1-9-4Q-10-8-7-7L-5-4L-6-12Q-5-15-3-13L-2-7L-2-15Q0-18 1-15L1-7L2-14Q4-16 5-13L4-6L6-10Q9-12 9-9L7 0Q6 5 3 6Z",
            "M-5-3Q0-4 2 1M-2 2L3 1",
        ),
        Hand::Point => (
            "M-5 5L-7-1Q-7-5-4-5L-3-14Q-1-17 0-14L1-6L6-5Q9-3 6 3L3 6Z",
            "M-6-3Q-2-5 2-2L-1 0M2-5V-2M5-4V-2",
        ),
        Hand::Support => (
            "M-5-3L-1-7Q1-9 3-7L1-4L12-5Q16-4 13-1L6 3Q0 6-5 4Z",
            "M1-1L10-3M2 2L9 0",
        ),
        Hand::Grip => (
            "M-5 5Q-8 0-5-5Q2-8 6-4L6 2Q4 7-5 5Z",
            "M-4-1L2-2L3 0L-1 2M0-5V-2M3-5V-2",
        ),
        Hand::Rest => (
            "M-4-4L4-4L6 2Q6 5 4 5L3 9Q0 12-4 8L-6 1Z",
            "M3 5L2 1M-1 9L-2 5",
        ),
    };
    let _ = write!(
        out,
        r##"<g data-joint="wrist" data-angle="{angle}" transform="translate({x} {y}) rotate({angle})"><path d="{shape}" fill="{skin}" stroke="#352731" stroke-width="1.1" stroke-linejoin="round"/><path d="{lines}" fill="none" stroke="#482533" stroke-opacity=".65" stroke-width=".85" stroke-linecap="round"/></g>"##
    );
}

fn sleeve(out: &mut String, points: [(i32, i32); 3], coat: &str, comic: bool) {
    let [(x, y), (ex, ey), (wx, wy)] = points;
    let width = if comic { 14 } else { 11 };
    let d = format!("M{x} {y}L{ex} {ey}L{wx} {wy}");
    let _ = write!(
        out,
        r##"<g data-joint="elbow" data-bones="{x} {y} {ex} {ey} {wx} {wy}" fill="none" stroke-linejoin="round" stroke-linecap="round"><path d="{d}" stroke="#302a30" stroke-width="{}"/><path d="{d}" stroke="{coat}" stroke-width="{width}"/><path d="{d}" transform="translate(-2 -1)" stroke="#fff0bb" stroke-width="2" opacity=".34"/></g>"##,
        width + 3
    );
}

fn arms(out: &mut String, a: &Acting, coat: &str, skin: &str, comic: bool) {
    for (side, (x, y)) in [(-1, a.left), (1, a.right)] {
        let kind = if side == 1 || a.hand == Hand::Grip {
            a.hand
        } else {
            Hand::Rest
        };
        let shoulder = side * if comic { 28 } else { 19 };
        let elbow = match (x, y) {
            (_, y) if y < 0 && x.abs() < 20 => (side * 36, 17),
            (_, y) if y < 0 => (side * 39, 14),
            (48, 43) => (32, 51),
            (46, 26) => (35, 44),
            (44, 30) => (33, 38),
            (_, y) if y < 60 => (side * 34, 48),
            _ => (side * 28, 48),
        };
        sleeve(out, [(shoulder, 30), elbow, (x, y)], coat, comic);
        if side == 1 && a.tool {
            out.push_str(r##"<g data-part="tool" transform="translate(44 48) rotate(55)" stroke="#302a36" stroke-width="2" stroke-linejoin="round"><rect x="-3" y="-29" width="6" height="40" rx="2" fill="#d78b49"/><path d="M-16-25Q-11-35 0-34H12V-23H5L3-26H-6Z" fill="#70879b"/><path d="M-8-30L9-31" stroke="#d3eff2"/></g>"##);
        }
        hand(
            out,
            kind,
            skin,
            x,
            y,
            if kind == Hand::Point && y > 0 { 90 } else { 0 },
        );
    }
}

// Los dos brazos visibles del abrazo pasan delante de ambos torsos.
pub(crate) fn embrace(
    out: &mut String,
    actor: &ferimenty_domain::CastMember,
    comic: bool,
    upper: bool,
) {
    let w = wardrobe(&actor.id, actor.look.as_ref());
    let y = if upper { 31 } else { 49 };
    sleeve(out, [(-19, 30), (2, y + 6), (30, y)], w.coat, comic);
    hand(out, Hand::Rest, w.skin, 33, y, -90);
}

fn clothing(out: &mut String, garment: Garment, coat: &str, light: &str) {
    let (outline, trim) = match garment {
        Garment::Dress => (
            "M-16 26L-10 21Q0 34 10 21L16 26L13 46L29 88Q0 96-29 88L-13 46Z",
            "M-13 46H13M-25 84Q0 91 25 84M-6 51L-11 81M6 51L11 81",
        ),
        Garment::Hoodie => (
            "M-18 34Q-31 12-8 19L0 26L8 19Q31 12 18 34L18 69H-18Z",
            "M-19 22L0 33L19 22M-5 31V44M5 31V44M-14 59L-8 50H8L14 59V63H-14Z",
        ),
        Garment::Shirt => (
            "M-17 27L-8 20L0 28L8 20L17 27V67H-17Z",
            "M-15 25L-7 35L0 28L7 35L15 25M0 29V66M5 40H14V48L9 51L5 48Z",
        ),
        Garment::Coat => (
            "M-18 29L-9 20L0 29L9 20L18 29L15 48L22 82H2L0 70L-2 82H-22L-15 48Z",
            "M-10 22L-14 31L-8 32L-12 37L0 48L12 37L8 32L14 31L10 22M0 48V70M-16 58L-7 55M16 58L7 55",
        ),
        Garment::Sweater => (
            "M-18 28L-8 21Q0 28 8 21L18 28V68H-18Z",
            "M-10 22Q0 33 10 22M-17 39L-9 46L0 39L9 46L17 39M-17 47L-9 54L0 47L9 54L17 47M-17 64H17",
        ),
    };
    let _ = write!(
        out,
        r##"<path d="{outline}" fill="{coat}" stroke="#302435" stroke-opacity=".55"/><path d="{trim}" fill="none" stroke="{light}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/>"##
    );
}

fn portrait_hair(id: &str, look: Option<&CharacterLook>, comic: bool) -> &'static str {
    if let Some(look) = look {
        hair_shape(look)
    } else {
        match id {
            "defensa" => {
                "M-17 3Q-24-5-19-14Q-17-23-7-25Q5-31 15-24Q23-21 20-5L15-8L12-15Q3-11-13-14L-16 4Z"
            }
            "sabio" => "M-16 3Q-23-6-16-17Q-13-22-8-21L-12-11L-12 0Z M13-13L7-23Q18-24 19-9L16 2Z",
            _ if comic => {
                "M-21 1L-24-12L-19-24L-11-23L-7-30L2-27L9-31L15-25L21-23L24-10L19 1L15-12L5-10L-3-14L-15-10Z"
            }
            _ => "M-17 3Q-21-7-16-17Q-9-27 5-24Q18-22 18-8L16-1L13-12Q2-8-11-13L-15-5Z",
        }
    }
}

fn portrait_palette(id: &str, look: Option<&CharacterLook>, comic: bool) -> Wardrobe {
    let mut w = wardrobe(id, look);
    if comic && look.is_none() {
        (w.coat, w.light) = match id {
            "defensa" => ("#734457", "#b27788"),
            "doctor" => ("#897052", "#d2b182"),
            "sabio" => ("#54636a", "#8a9fa0"),
            "enemigo" => ("#5c4242", "#9f6960"),
            _ => ("#a65438", "#dc925f"),
        };
    }
    w
}

fn trousers(comic: bool) -> &'static str {
    if comic { "#5b3e43" } else { "#4c586c" }
}

fn drawn_person(
    out: &mut String,
    id: &str,
    acting: &Acting,
    intent: &str,
    feet: i32,
    comic: bool,
    look: Option<&CharacterLook>,
) {
    let Wardrobe {
        skin,
        hair,
        coat,
        light,
    } = portrait_palette(id, look, comic);
    let (edge, jaw, torso) = if comic {
        (
            3,
            20,
            "M-34 30L-29 22L-12 19L0 22L12 19L29 22L34 30L21 70H-20Z",
        )
    } else {
        (1, 15, "M-23 30Q-16 21-7 20H7Q16 21 23 30L17 68Q1 73-18 68Z")
    };
    let jaw = if look.is_some_and(|look| look.presentation == Presentation::Feminine) {
        jaw - 2
    } else {
        jaw
    };
    legs(out, feet, acting.step, trousers(comic), 18);
    if !acting.foreground && !acting.embrace {
        arms(out, acting, coat, skin, comic);
    } else if acting.embrace {
        // En la pose fija el brazo interior ya queda detrás de la pareja.
        out.push_str(r#"<g data-part="rear" display="none">"#);
        sleeve(
            out,
            [(if comic { 28 } else { 19 }, 30), (31, 48), (27, 67)],
            coat,
            comic,
        );
        hand(out, Hand::Rest, skin, 27, 67, 0);
        out.push_str("</g>");
    }
    out.push_str(r#"<g data-part="torso">"#);
    let _ = write!(
        out,
        r##"<path d="{torso}" fill="{coat}" stroke="#3a2a2a" stroke-width="{edge}"/><rect x="-6" y="11" width="12" height="15" rx="4" fill="{skin}"/>"##
    );
    out.push_str(r##"<g data-light="volume"><path d="M-19 30Q-15 24-8 23L-11 34L-15 57Z" fill="#fff4c4" opacity=".38"/><path d="M7 22L18 32L14 57L9 39Z" fill="#372339" opacity=".19"/></g>"##);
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
    if let Some(garment) = look.and_then(|l| l.garment) {
        clothing(out, garment, coat, light);
    }
    out.push_str(r#"</g><g data-part="head">"#);
    let _ = write!(
        out,
        r##"<path d="M-{jaw} -4C-{jaw} -18 -10 -26 1 -24C17 -25 {jaw} -15 {jaw} -4Q{jaw} 10 9 16Q0 21-9 16Q-{jaw} 10 -{jaw} -4Z" fill="{skin}" stroke="#3a2a2a" stroke-width="{edge}"/><path d="M6-17Q{jaw}-15 {jaw}-4Q{jaw} 10 9 16Q4 19 0 18Q11 12 9-3Z" fill="#672e38" opacity=".24"/><path d="M-6 17Q0 21 6 17V21L-3 24L-6 22Z" fill="#632937" opacity=".35"/><path d="M-10 5L-7 4" stroke="#fff2d7" stroke-width="1.5" stroke-linecap="round" opacity=".46"/>"##
    );
    let hair_path = portrait_hair(id, look, comic);
    let _ = write!(out, r#"<path d="{hair_path}" fill="{hair}"/>"#);
    if let Some(look) = look {
        let shine = match look.hair {
            HairShape::Curly => "M-17-14Q-16-20-10-19M-8-21Q-4-26 1-22",
            HairShape::Shaved => "M-8-17L-3-19",
            HairShape::Bob | HairShape::Long => "M-16-9Q-15-20-4-22",
            HairShape::Short | HairShape::Tied => "M-13-13Q-10-20-2-20",
        };
        let _ = write!(
            out,
            r##"<path d="{shine}" fill="none" stroke="#ffe1aa" stroke-width="2.4" stroke-linecap="round" opacity=".38"/>"##
        );
    }
    if id == "sabio" && look.is_none() {
        out.push_str(r##"<path d="M-13-2h11v6h-11z M2-2h11v6h-11z M-2 0h4" fill="none" stroke="#423b39" stroke-width="1.3"/>"##);
    }
    if comic {
        out.push_str(r##"<path d="M-22 49l8-4m-8 9l7-4m-7 9l7-4M15 58l6-3m-6 7l5-3" fill="none" stroke="#733925" stroke-width="1.4"/><path d="M-14 5l3 2m21-2l-3 2" stroke="#a95040" opacity=".6" stroke-width="2"/>"##);
    }
    if let Some(facial) = look.and_then(|l| l.facial_hair) {
        let shape = match facial {
            FacialHair::Beard => "M-14 0Q-10 10-6 13Q0 17 6 13Q10 10 14 0L12 14Q0 29-12 14Z",
            FacialHair::Mustache => "M0 5Q-3 3-9 8Q-4 9 0 7Q4 9 9 8Q3 3 0 5Z",
        };
        let _ = write!(out, r#"<path d="{shape}" fill="{hair}"/>"#);
    }
    expression(out, intent, comic, acting);
    if acting.gaze {
        out.push_str("</g>");
    }
    out.push_str("</g>");
    if acting.foreground {
        arms(out, acting, coat, skin, comic);
    }
}

fn graphic_person(
    out: &mut String,
    id: &str,
    a: &Acting,
    intent: &str,
    feet: i32,
    look: Option<&CharacterLook>,
) {
    let Wardrobe {
        skin,
        hair,
        coat,
        light,
    } = wardrobe(id, look);
    let hair_path = look.map_or("M-16 10L-23-12L-10-25L13-25L21-10L4-12L-9-5Z", hair_shape);
    let (lx, ly) = a.left;
    let (rx, ry) = a.right;
    let hem = feet - 28;
    let left = -10 - a.step;
    let right = 10 + a.step;
    let _ = write!(
        out,
        r##"<path d="M-15 {hem}L{} {feet}H{}L-2 {hem} M3 {hem}L{} {feet}H{}L17 {hem}" fill="#7791a7"/><path d="M-12 24L-27 37L-37 {hem}L34 {hem}L25 35L10 22Z" fill="{coat}"/><path d="M0 25L25 35L34 {hem}H0Z" fill="#202c41" opacity=".61"/><path d="M-13 25L0 36L11 24L4 52L-6 48Z" fill="{light}"/><path d="M-23 38L{lx} {ly} M21 36L{rx} {ry}" stroke="{light}" stroke-width="8" fill="none" stroke-linecap="square"/><path d="M-14-14L8-22L19-7L17 10L4 20L-12 12Z" fill="{skin}"/><path d="{hair_path}" fill="{hair}"/><path d="M4-3H11 M1 {}h9" stroke="#292731" stroke-width="2.2"/>"##,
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

fn pixel_person(
    out: &mut String,
    id: &str,
    a: &Acting,
    intent: &str,
    feet: i32,
    look: Option<&CharacterLook>,
) {
    let Wardrobe {
        skin,
        hair,
        coat,
        light,
    } = wardrobe(id, look);
    let hair_path = match look.map(|item| item.hair) {
        Some(HairShape::Bob | HairShape::Long) => "M-20-16H-12V-24H12V-20H20V16H12V-12H-12V16H-20Z",
        Some(HairShape::Tied) => "M-20-16H-12V-24H12V-20H24V-12H32V8H24V-8H12V-12H-12V0H-20Z",
        Some(HairShape::Curly) => {
            "M-24-16H-16V-24H-4V-28H8V-24H20V-16H24V0H16V-8H8V-12H-12V-8H-24Z"
        }
        Some(HairShape::Shaved) => "M-12-20H12V-16H-12Z",
        _ => "M-20-16H-12V-24H12V-20H20V-8H12V-12H-12V0H-20Z",
    };
    let x = |n: i32| (n as f32 / 4.0).round() as i32 * 4;
    let (left, right, heel) = (x(-12 - a.step), x(12 + a.step), x(feet - 8));
    let (lx, ly) = (x(a.left.0), x(a.left.1));
    let (rx, ry) = (x(a.right.0), x(a.right.1));
    let shadow = "#25213c";
    let _ = write!(
        out,
        r##"<g shape-rendering="crispEdges"><path d="M-20 60H-4V80H{left}V{heel}H{}V80H-20Z M4 60H20V80H{}V{heel}H{right}V80H4Z" fill="#4b5282"/><path d="M{} {heel}h16v8h-16Z M{} {heel}h16v8h-16Z" fill="{shadow}"/><path d="M-24 28H-16V48H{lx}V{ly}H{}V48H-24Z M16 28H24V{ry}H{rx}V{}H16Z" fill="{light}"/><path d="M{lx} {ly}h8v8h-8Z M{rx} {ry}h8v8h-8Z" fill="{skin}"/><path d="M-20 24H20V64H-20Z" fill="{coat}"/><path d="M-16 28H-8V60H-16Z M-4 24H4V56H-4Z" fill="{light}"/><path d="M12 24H20V64H12Z M-20 56H12V64H-20Z" fill="{shadow}" opacity=".3"/><path d="M-20-20H16V-16H20V8H16V16H-16V12H-20Z" fill="{shadow}"/><path d="M-16-16H16V8H12V12H-12V8H-16Z M-4 12H4V24H-4Z" fill="{skin}"/><path d="{hair_path}" fill="{hair}"/><path d="M-12-4h4v4h-4Z M8-4h4v4H8Z M-4 {}h8v4h-8Z" fill="{shadow}"/></g>"##,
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
    look: Option<&CharacterLook>,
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
        CharacterArt::Human | CharacterArt::Comic => drawn_person(
            out,
            id,
            &a,
            intent,
            feet,
            style == CharacterArt::Comic,
            look,
        ),
        CharacterArt::Graphic => graphic_person(out, id, &a, intent, feet, look),
        CharacterArt::Hud => hud_person(out, &a, intent, feet, wardrobe(id, look).light),
        CharacterArt::Pixel => pixel_person(out, id, &a, intent, feet, look),
        _ => {}
    }
    if pose == "senala-arriba" && !matches!(style, CharacterArt::Human | CharacterArt::Comic) {
        let finger = wardrobe(id, look).skin;
        match style {
            CharacterArt::Pixel => {
                let _ = write!(
                    out,
                    r#"<path d="M32-24h4v12h-4Z" fill="{finger}" shape-rendering="crispEdges"/>"#
                );
            }
            CharacterArt::Hud => {
                out.push_str(r#"<path d="M34-15V-28" stroke="var(--fg)" stroke-width="4"/>"#)
            }
            _ => {
                let _ = write!(
                    out,
                    r##"<path d="M29-12L28-17Q28-19 30-19L30-27Q32-30 34-27V-20L39-19Q41-18 40-14L38-10Q34-7 29-12Z" fill="{finger}" stroke="#382632" stroke-width="1.2" stroke-linejoin="round"/><path d="M29-18Q35-19 35-16L32-15M36-19V-17M38-18V-16" fill="none" stroke="#6e4139" stroke-width=".8" stroke-linecap="round"/>"##
                );
            }
        }
    }
    out.push_str("</g>");
}

/// Elementos fijos respecto al suelo local (y=123), fuera del grupo móvil.
pub(crate) fn environment(out: &mut String, pose: &str) {
    let svg = match pose {
        "door" => {
            r##"<path d="M31 123V-22H103V123Z" fill="#382d40"/><path d="M36 123V-17H98V123" fill="#a5d6d7"/><path d="M37 96L98 46V123H37Z" fill="#73a5a1"/><path d="M36 120L98 95V123H36Z" fill="#ffe2a2"/><g data-part="leaf"><path d="M36-17H98V123H36Z" fill="#a85c39"/><path d="M44-8H90V39H44ZM44 69H90V113H44Z" fill="#cb8050" stroke="#743c33"/><path d="M47 34V-5H87M47 109V72H87" stroke="#ffbd79" fill="none"/><circle cx="44" cy="54" r="5" fill="#f5c857"/></g>"##
        }
        "sit" => {
            r##"<path d="M-31 121L-27 86H27L31 121M-24 84V43H24V84" fill="none" stroke="#433342" stroke-width="7"/><rect x="-33" y="35" width="66" height="39" rx="8" fill="#ac5846"/><path d="M-28 44H28" stroke="#f4af72"/><rect x="-36" y="86" width="72" height="10" rx="4" fill="#cf794e"/>"##
        }
        "stairs" => {
            r##"<path d="M-48 123H19V109H57V95H95V81H152V134H-48Z" fill="#6c7d92"/><path d="M-48 123H19V109H57V95H95V81H152" fill="none" stroke="#302f44" stroke-width="4"/><path d="M21 111H56M59 97H94M97 83H151" stroke="#ffda91" stroke-width="3"/><path d="M20 117H151M58 104H151M96 91H151" stroke="#49556a"/>"##
        }
        "hammer" => {
            r##"<path d="M51 123V61H93V123" fill="#955738"/><rect x="44" y="56" width="57" height="11" rx="2" fill="#e89e57"/><path d="M56 81H87M56 110H87" stroke="#bd7650"/><path data-part="nail" d="M74 56V42M70 42H78" fill="none" stroke="#333246" stroke-width="3"/>"##
        }
        _ => return,
    };
    let _ = write!(
        out,
        r##"<g data-environment="{pose}" stroke="#342b3e" stroke-width="2" stroke-linejoin="round">{svg}</g>"##
    );
}

/// Vistas de una figura sin interacción. Cada vista tiene su propio contorno
/// de rostro y cuerpo y utiliza la misma paleta que la figura frontal.
pub(crate) fn alternate_views(
    out: &mut String,
    c: &ferimenty_domain::CastMember,
    view: ferimenty_domain::FigureView,
    feet: i32,
    comic: bool,
) {
    use ferimenty_domain::FigureView::*;
    let Wardrobe {
        skin,
        hair,
        coat,
        light,
    } = portrait_palette(&c.id, c.look.as_ref(), comic);
    let look = c.look.as_ref();
    let curls = portrait_hair(&c.id, look, comic);
    let shaved =
        look.is_some_and(|l| l.hair == HairShape::Shaved) || (look.is_none() && c.id == "sabio");
    let shoulders = if comic { 28 } else { 20 };
    let jaw = if comic { 20 } else { 15 }
        - if look.is_some_and(|l| l.presentation == Presentation::Feminine) {
            2
        } else {
            0
        };
    let edge = if comic { 2.6 } else { 1.4 };
    let pants = trousers(comic);
    let sign = if matches!(view, ProfileLeft | TurnLeft) {
        -1
    } else {
        1
    };
    let back = matches!(view, Back | TurnAway);
    let turn = matches!(view, TurnLeft | TurnRight | TurnAway);
    let _ = write!(
        out,
        r#"<g data-rotation="{}" data-direction="{sign}">"#,
        if turn {
            if back { "away" } else { "turn" }
        } else if back {
            "back"
        } else {
            "side"
        }
    );
    for rear in [false, true] {
        if (rear && !back) || (!rear && view == Back) {
            continue;
        }
        let name = if rear { "back" } else { "side" };
        let visible = if rear == back { "inline" } else { "none" };
        let _ = write!(
            out,
            r##"<g data-view="{name}" display="{visible}" transform="scale({sign} 1)" stroke="#342735" stroke-linejoin="round" stroke-linecap="round" stroke-width="{edge}">"##
        );
        let spread = if rear { 12 } else { 5 };
        for d in [-1, 1] {
            let x = spread * d;
            let foot = feet - 5;
            let toe = if rear { d * 6 } else { 9 };
            let tone = if !rear && d < 0 { "#363343" } else { pants };
            let _ = write!(
                out,
                r##"<g data-limb="leg" fill="none"><path d="M{x} 63L{x} 90L{x} {foot}" stroke="#252636" stroke-width="17"/><path d="M{x} 63L{x} 90L{x} {foot}" stroke="{tone}" stroke-width="13"/><path d="M{x} {foot}h{toe}" stroke="#252636" stroke-width="10"/></g>"##
            );
        }
        for d in [-1, 1] {
            let x = if rear { shoulders * d } else { -3 * d };
            let wrist = if rear { (shoulders + 7) * d } else { 6 * d };
            let _ = write!(out, r#"<g data-limb="arm">"#);
            sleeve(out, [(x, 30), (x, 48), (wrist, 68)], coat, comic);
            hand(out, Hand::Rest, skin, wrist, 68, 0);
            out.push_str("</g>");
            if d == 1 {
                break;
            }
            let outline = if rear && comic {
                "M-34 30L-29 22L-12 19H12L29 22L34 30L21 70H-20Z"
            } else if rear {
                "M-24 31Q-20 20-7 20H7Q21 20 24 31L18 70H-18Z"
            } else {
                "M-15 29Q-11 16 8 22Q15 26 16 43L14 70H-16Z"
            };
            let _ = write!(
                out,
                r##"<g data-angle-torso=""><path d="{outline}" fill="{coat}"/><path d="M-12 32L-9 64H11" fill="none" stroke="{light}" stroke-width="3"/><path d="M-6 11H6V22H-6Z" fill="{skin}"/>"##
            );
            if rear {
                out.push_str(
                    r##"<path d="M-15 24Q0 34 15 24M0 30V64" fill="none" opacity=".4"/>"##,
                );
            }
            if let Some(garment) = look.and_then(|l| l.garment) {
                match garment {
                    Garment::Dress => {
                        let _ = write!(
                            out,
                            r#"<path d="M-13 49L-25 86Q0 91 25 86L13 49" fill="{coat}"/>"#
                        );
                    }
                    Garment::Hoodie => {
                        let _ = write!(
                            out,
                            r#"<path d="M-17 22Q-13 57 14 23Q0 13-17 22Z" fill="{light}"/>"#
                        );
                    }
                    Garment::Coat => {
                        let _ = write!(out, r#"<path d="M-15 46L-19 77H17L14 46" fill="{coat}"/>"#);
                    }
                    Garment::Shirt | Garment::Sweater => {}
                }
                let seam = match (garment, rear) {
                    (Garment::Shirt, true) => "M-16 26Q0 33 16 26M-18 35H18M0 35V41",
                    (Garment::Shirt, false) => "M6 22L11 32L14 26M9 40H15V48H10Z",
                    (Garment::Sweater, true) => {
                        "M-18 40L-9 47L0 40L9 47L18 40M-18 48L-9 55L0 48L9 55L18 48M-17 65H17"
                    }
                    (Garment::Sweater, false) => {
                        "M-14 40L-5 47L4 40L13 47M-14 48L-5 55L4 48L13 55M-14 65H14"
                    }
                    (Garment::Coat, true) => "M-16 34H16M0 34V74M-16 52H16",
                    (Garment::Coat, false) => "M8 23L13 32L9 36L14 45M4 55L13 59",
                    (Garment::Dress, _) => "M-12 48H12M-22 83Q0 88 22 83M-6 52L-10 81M6 52L10 81",
                    (Garment::Hoodie, _) => "M-14 61H14M-14 66H14",
                };
                let _ = write!(
                    out,
                    r#"<path d="{seam}" fill="none" stroke="{light}" stroke-width="2.2"/>"#
                );
            }
            match c.outfit.as_deref() {
                Some("bata") => out.push_str(
                    r#"<path d="M-18 28Q0 36 18 28L21 79H-21Z" fill="var(--tok-blanco)"/>"#,
                ),
                Some("capa") => out.push_str(
                    r#"<path d="M-18 23Q0 30 18 23L26 77Q0 85-28 77Z" fill="var(--tok-rojo)"/>"#,
                ),
                _ => {}
            }
            out.push_str("</g>");
        }
        out.push_str(r#"<g data-angle-head="">"#);
        if rear {
            let _ = write!(
                out,
                r#"<ellipse rx="{jaw}" ry="21" cy="-3" fill="{skin}"/>"#
            );
            if !shaved {
                let nape = match look.map(|l| l.hair) {
                    Some(HairShape::Long) => "M-19-10Q0-26 19-10L21 26Q0 33-21 26Z",
                    Some(HairShape::Bob) => "M-19-10Q0-26 19-10L18 15Q0 20-18 15Z",
                    _ => "M-17-9Q0-27 17-9L14 11Q0 18-14 11Z",
                };
                let _ = write!(out, r#"<path d="{nape}" fill="{hair}"/>"#);
            }
            let _ = write!(out, r#"<path d="{curls}" fill="{hair}"/>"#);
        } else {
            let _ = write!(
                out,
                r#"<path d="M-13 9Q-25-18 0-24Q17-24 17-5L23 3L17 5Q18 18 11 18L-2 15L-7 11Z" fill="{skin}"/>"#
            );
            if !shaved {
                let _ = write!(
                    out,
                    r#"<path d="M-14 11Q-26-13-14-17L9-17L1-9L-4 4L-8 12Z" fill="{hair}"/>"#
                );
            }
            let side = match look.map(|l| l.hair) {
                Some(HairShape::Long) => {
                    "M-18 26Q-32-19-9-24Q10-30 17-13L3-11L-9 3L-7 26Q-14 31-22 25Z"
                }
                Some(HairShape::Bob) => {
                    "M-20 14Q-26-19-8-25Q9-29 17-12L3-12L-7 3L-5 14Q-14 17-20 14Z"
                }
                _ => curls,
            };
            let flip = if look.is_some_and(|l| matches!(l.hair, HairShape::Long | HairShape::Bob)) {
                1.
            } else {
                -0.95
            };
            let (brow, mouth) = match c.expression.as_str() {
                "scared" => ("M6-7Q10-12 15-10", "M10 10Q12 6 16 10Q13 13 10 10Z"),
                "sad" | "worried" => ("M6-6L14-10", "M10 10Q13 7 16 10"),
                "surprised" => ("M6-9Q10-13 15-10", "M11 9Q13 4 16 9Q13 14 11 9Z"),
                "happy" | "joy" | "relieved" => ("M6-7L14-8", "M10 9Q13 12 16 9"),
                _ => ("M6-7L14-8", "M10 9H16"),
            };
            let _ = write!(
                out,
                r##"<path d="{side}" fill="{hair}" transform="translate(-2 -1) scale({flip} .97)"/><path d="M-3 2Q-8-4-11 2Q-11 9-5 9" fill="{skin}"/><path d="{brow}" fill="none"/><ellipse data-angle-eye="" cx="12" cy="-1" rx="2" ry="2.9" fill="#352938" stroke="none"/><path data-angle-mouth="" d="{mouth}" fill="none"/>"##
            );
            let facial = look.and_then(|l| l.facial_hair);
            if facial == Some(FacialHair::Beard) {
                let _ = write!(
                    out,
                    r#"<path d="M-5 4Q3 14 16 13Q18 24 2 18Z" fill="{hair}"/>"#
                );
            }
            if facial == Some(FacialHair::Mustache) || c.outfit.as_deref() == Some("bigote") {
                let _ = write!(
                    out,
                    r#"<path d="M17 5Q11 3 7 8Q13 8 17 7Z" fill="{hair}" stroke-width=".7"/>"#
                );
            }
            if c.outfit.as_deref() == Some("gafas") || (look.is_none() && c.id == "sabio") {
                out.push_str(r##"<path d="M-5-1L6-3" fill="none"/><ellipse cx="12" cy="-1" rx="6" ry="7" fill="#d0efff" fill-opacity=".17" stroke-width="2"/>"##);
            }
        }
        match c.outfit.as_deref() {
            Some("corona") => out.push_str(r#"<path d="M-14-10V-23L-7-17L0-26L7-17L14-23V-10Z" fill="var(--tok-amarillo)"/>"#),
            Some("casco-militar") => out.push_str(r#"<path d="M-22-8Q-22-26 0-26Q21-26 21-8Z M-23-10H23V-6H-23Z" fill="var(--tok-verde-d)"/>"#),
            Some("gorro-militar") => out.push_str(r#"<path d="M-18-10Q-16-27 0-24Q18-24 18-10Z" fill="var(--tok-granate)"/><path d="M-18-10H21V-7H-18Z" fill="var(--tok-carbon)"/>"#),
            Some("banda") => out.push_str(r#"<path d="M-19-10Q0-14 19-10V-5Q0-9-19-5ZM-18-7L-26-12M-18-7L-27-3" fill="var(--tok-rojo)" stroke="var(--tok-rojo)"/>"#),
            _ => {}
        }
        out.push_str("</g></g>");
    }
    out.push_str("</g>");
}
