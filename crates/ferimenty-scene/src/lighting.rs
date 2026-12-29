//! Luz desde arriba a la izquierda. Solo geometría local, sin filtros ni recursos externos.
use crate::layout::Item;
use ferimenty_domain::{SceneSpec, Staging};
use ferimenty_playbook::CharacterArt;
use std::fmt::Write;

/// Las franjas de luz quedan detrás del reparto, de los objetos y de los rótulos.
pub(crate) fn ambient(
    out: &mut String,
    scene: &str,
    style: CharacterArt,
    w: f32,
    h: f32,
) -> Option<&'static str> {
    if !matches!(
        style,
        CharacterArt::Human | CharacterArt::Comic | CharacterArt::Graphic
    ) {
        return None;
    }
    let (color, beams) = match scene {
        "bosque" => ("#ffebac", "M21 0H34L83 76L57 78Z M38 0H42L95 73L88 74Z"),
        "biblioteca" | "habitacion" | "cafeteria" => {
            ("#ffda94", "M0 16L72 59L77 71L0 30Z M0 34L77 75L80 84L0 44Z")
        }
        "calle" | "ciudad" | "parque" | "montana" | "mar-abierto" | "playa" | "desierto"
        | "nieve" | "selva" | "isla" | "rio" | "volcan" | "granja" | "mercado" | "carretera"
        | "estadio" | "castillo" | "cubierta-barco" | "puerto" | "feria" | "mar-orilla"
        | "neutro-exterior" | "planeta-rojo" | "luna" | "amanecer" | "cancha" | "patio"
        | "terreno-baldio" => ("#fff1ca", ""),
        "cueva" | "salon-clases" | "laboratorio" | "salon-trono" | "bano" | "sala" | "oficina"
        | "tienda" | "neutro-interior" => ("#ffda94", ""),
        "bajo-agua" => ("#85f5ff", "M12 0H24L64 76L43 68Z M29 0H33L85 81L72 75Z"),
        _ => return None,
    };
    let _ = write!(
        out,
        r#"<g data-light="ambient" transform="scale({} {})" fill="{color}">"#,
        w / 100.,
        h / 100.
    );
    if !beams.is_empty() {
        let _ = write!(out, r#"<path d="{beams}" opacity=".11"/>"#);
    }
    out.push_str("</g>");
    Some(color)
}

/// En la biblioteca la última balda llega al borde inferior del decorado.
/// Separar pared y suelo únicamente en tomas con pies visibles.
pub(crate) fn library_floor(out: &mut String, items: &[Item], w: f32, h: f32) {
    let Some(feet) = items
        .iter()
        .filter(|it| it.is_cast && it.feet > 0.)
        .map(|it| it.cy + it.feet)
        .reduce(f32::min)
    else {
        return;
    };
    let y = (feet - h * 0.085).max(0.);
    if y >= h {
        return;
    }
    let _ = write!(
        out,
        r##"<g data-light="floor" transform="translate(0 {y}) scale({} {})"><path fill="#825642" d="M0 0H100V100H0Z"/><path stroke="#482f2c" opacity=".35" stroke-width=".65" fill="none" d="M18 0L-20 100M31 0L9 100M45 0L39 100M59 0L70 100M73 0L100 100M87 0L130 100M0 22H100M0 56H100"/><path fill="#38262a" opacity=".45" d="M0 0H100V5H0Z"/><path fill="#ffdf92" opacity=".21" d="M0 10L35 8L51 24L0 30ZM39 8L65 6L88 20L56 23ZM0 33L54 27L77 49L0 62ZM59 26L92 23L125 42L82 48Z"/></g>"##,
        w / 100.,
        (h - y) / 100.
    );
}

fn floor_finish(scene: Option<&str>) -> &'static str {
    match scene {
        Some(
            "habitacion" | "biblioteca" | "cafeteria" | "cocina" | "pasillo" | "oficina"
            | "salon-clases" | "laboratorio" | "salon-trono" | "bano" | "sala" | "tienda",
        ) => "smooth",
        _ => "matte",
    }
}

/// Pintar las sombras antes del reparto evita oscurecer a los demás personajes.
pub(crate) fn shadows(out: &mut String, spec: &SceneSpec, style: CharacterArt, items: &[Item]) {
    let scene = spec.bg.scene.as_deref();
    if matches!(style, CharacterArt::Legacy | CharacterArt::Stickman)
        || matches!(
            scene,
            Some("bajo-agua" | "mar-abierto" | "espacio" | "interior-cuerpo")
        )
        || spec
            .composition
            .as_ref()
            .and_then(|c| c.staging)
            .is_some_and(|s| {
                matches!(
                    s,
                    Staging::Riding | Staging::LookingOut | Staging::StepsIntoDepth
                )
            })
    {
        return;
    }
    for it in items.iter().filter(|i| i.is_cast && i.feet > 0.) {
        let pose = spec.cast[it.idx].pose.as_str();
        if pose == "jump" {
            continue;
        }
        let (dx, dy) = crate::cast_art::foot_offset(
            if spec.viewpoint.is_some() {
                "front"
            } else {
                pose
            },
            it.feet,
        );
        let scale = it.size / 100.;
        let spread = if matches!(pose, "corre" | "marcha") {
            1.4
        } else {
            1.0
        };
        let _ = write!(
            out,
            r##"<g data-light="contact" data-owner="{}" data-floor="{}" transform="translate({:.2} {:.2}) scale({:.4} {:.4})" fill="#18182c">"##,
            it.idx,
            floor_finish(scene),
            it.cx + dx,
            it.cy
                + dy
                + if matches!(style, CharacterArt::Human | CharacterArt::Comic) {
                    0.03 * it.size
                } else {
                    0.
                },
            scale * spread,
            scale
        );
        match style {
            CharacterArt::Pixel => out.push_str(
                r#"<path shape-rendering="crispEdges" opacity=".34" d="M-24-4H28V0H36V4H-24Z"/>"#,
            ),
            CharacterArt::Graphic | CharacterArt::Comic => {
                out.push_str(r#"<path d="M-24 1L-11-5L31-5L53 2L14 5Z" opacity=".29"/>"#)
            }
            _ => {
                let length = if matches!(scene, Some("calle" | "parque" | "bosque" | "ciudad")) {
                    1.0
                } else {
                    0.55
                };
                let _ = write!(
                    out,
                    r#"<g transform="scale({length} 1)"><ellipse cx="23" cy="2" rx="45" ry="6" opacity=".1"/><ellipse cx="22" cy="2" rx="39" ry="4.5" opacity=".12"/></g><ellipse rx="28" ry="5" opacity=".15"/><ellipse rx="23" ry="3" opacity=".24"/>"#
                );
            }
        }
        out.push_str("</g>");
    }
}

/// Muestra el tercio superior para orientar la luz y el suelo para el rebote.
/// El muestreo está acotado y se hace antes de recodificar el PNG ya validado.
#[derive(Clone, Copy)]
pub(crate) struct Environment {
    direction: f32,
    ground: [u8; 3],
    strength: f32,
}

impl Environment {
    pub(crate) fn sample(pixels: &image::RgbaImage) -> Self {
        let (w, h) = pixels.dimensions();
        let mut light = [0.; 2];
        let mut ground = [0.; 3];
        for row in 0..12 {
            for col in 0..24 {
                let x = (2 * col + 1) * w / 48;
                let top = pixels.get_pixel(x, (2 * row + 1) * h / 72);
                let luma = 0.21 * top[0] as f32 + 0.72 * top[1] as f32 + 0.07 * top[2] as f32;
                light[(col / 12) as usize] += luma / 144.;
                let floor = pixels.get_pixel(x, (48 + 2 * row + 1) * h / 72);
                for c in 0..3 {
                    ground[c] += floor[c] as f32 / 288.;
                }
            }
        }
        Self {
            direction: if light[1] > light[0] + 4. { -1. } else { 1. },
            ground: ground.map(|x| x.round() as u8),
            strength: ((light[0] + light[1]) / 510.).clamp(0.18, 0.88),
        }
    }

    pub(crate) fn vector(place: &str) -> Self {
        let ground = match place {
            "bosque" | "parque" | "montana" => [111, 145, 71],
            "mar-abierto" | "bajo-agua" => [54, 144, 185],
            _ => [180, 128, 91],
        };
        Self {
            direction: 1.,
            ground,
            strength: 0.56,
        }
    }

    pub(crate) fn defs(&self, out: &mut String, sid: &str) {
        let [r, g, b] = self.ground;
        let [red, green, blue] = self.ground.map(|v| v as f32 / 255. * 0.075);
        let gain = 0.84 + 0.18 * self.strength;
        let _ = write!(
            out,
            r##"<filter id="{sid}-bounce" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values="{gain} 0 0 0 {red} 0 {gain} 0 0 {green} 0 0 {gain} 0 {blue} 0 0 0 1 0"/></filter>
<radialGradient id="{sid}-shade"><stop stop-color="#111521" stop-opacity=".78"/><stop offset=".57" stop-color="#151629" stop-opacity=".4"/><stop offset="1" stop-color="#18182c" stop-opacity="0"/></radialGradient>
<radialGradient id="{sid}-ground"><stop stop-color="rgb({r},{g},{b})" stop-opacity=".52"/><stop offset="1" stop-color="rgb({r},{g},{b})" stop-opacity="0"/></radialGradient>
<linearGradient id="{sid}-title-shade" x2="0" y2="1"><stop stop-color="var(--bg)" stop-opacity=".94"/><stop offset=".5" stop-color="var(--bg)" stop-opacity=".73"/><stop offset="1" stop-color="var(--bg)" stop-opacity="0"/></linearGradient>"##
        );
    }

    /// Un claro en primer plano tapa la base de los troncos que el modelo
    /// puede haber dibujado por delante de los pies. El sendero se ensancha
    /// hacia la cámara y sale del lienzo por debajo de la zona de subtítulos.
    fn clearing(&self, out: &mut String, sid: &str, w: f32, h: f32, foot: f32) {
        if !(0.56 * h..=0.98 * h).contains(&foot) {
            return;
        }
        let horizon = foot - h * 0.052;
        let tone = |factor: f32, sun: f32| {
            let [r, g, b] = self.ground.map(|c| c as f32 * factor);
            format!(
                "rgb({:.0},{:.0},{:.0})",
                (r + sun).min(255.),
                (g + sun * 0.85).min(255.),
                (b + sun * 0.46).min(255.)
            )
        };
        let dark = tone(0.58, 0.);
        let shade = tone(0.79, 0.);
        let grass = tone(1.03, 11.);
        let lime = tone(1.24, 26.);
        let sand = tone(0.48, 151.);
        let trail = tone(0.42, 112.);
        let _ = write!(
            out,
            r#"<g data-light="clearing" transform="translate(0 {horizon}) scale({} {})">
<defs><linearGradient id="{sid}-meadow" x2="0" y2="1"><stop stop-color="{shade}"/><stop offset=".36" stop-color="{grass}"/><stop offset="1" stop-color="{dark}"/></linearGradient>
<linearGradient id="{sid}-trail" x2="0" y2="1"><stop stop-color="{trail}"/><stop offset=".45" stop-color="{sand}"/><stop offset="1" stop-color="{trail}"/></linearGradient></defs>
<path fill="{dark}" d="M0 1Q18 -7 36 3T74 4Q88 -2 100 -4V101H0Z"/>
<path fill="url(#{sid}-meadow)" d="M0 4Q19 -3 40 6T79 4L100 0V101H0Z"/>
<path fill="{lime}" opacity=".55" d="M0 23Q20 12 49 14Q70 13 100 4V14Q69 22 47 20T0 32ZM0 64Q28 39 100 36V44Q36 42 0 79Z"/>
<path fill="url(#{sid}-trail)" d="M41 4C31 13 68 16 56 31C44 46 12 44 9 101H72C54 63 85 55 76 32C69 14 36 12 45 5Z"/>
<path fill="{sand}" opacity=".66" d="M48 39Q59 36 61 30Q65 34 61 37L56 39ZM25 70Q44 54 69 54Q64 60 63 66Z"/>
<path fill="{shade}" opacity=".36" d="M0 27Q24 21 65 28Q40 29 0 42ZM100 64L35 88L100 78Z"/>
<path fill="{dark}" d="M0 78Q11 82 23 100H0ZM100 62Q82 70 65 100H100Z"/>"#,
            w / 100.,
            (h - horizon) / 100.
        );
        for i in 0..46 {
            let x = (i * 37 + 11) % 101;
            let y = if i < 24 {
                3 + (i * 17) % 7
            } else {
                23 + (i * 23) % 77
            };
            if (30..74).contains(&x) || (y > 48 && x < 30 && x > 13) {
                continue;
            }
            let size = 0.35 + y as f32 * 0.012;
            let fill = if i % 3 == 0 { &lime } else { &dark };
            let _ = write!(
                out,
                r#"<path fill="{fill}" transform="translate({x} {y}) scale({size})" d="M0 0L-2 -3L0 -1L1 -5L1 -1L3 -2L2 0Z"/>"#
            );
        }
        out.push_str("</g>");
    }

    fn contact(&self, out: &mut String, sid: &str, x: f32, y: f32, width: f32, h: f32) {
        // Una huella cercana se ve menos comprimida que otra cerca del horizonte.
        let depth = (y / h).clamp(0.35, 1.);
        let length = self.direction * (0.32 + self.strength * 0.44);
        let angle = self.direction * 9.;
        let opacity = 0.33 + 0.42 * self.strength;
        let _ = write!(
            out,
            r#"<g data-light="contact" transform="translate({x:.2} {y:.2}) scale({width:.2} {:.2})">
<ellipse rx="1.28" ry=".34" fill="url(#{sid}-ground)"/>
<g fill="url(#{sid}-shade)"><ellipse transform="rotate({angle})" cx="{length:.3}" rx="1.05" ry=".18" opacity="{opacity:.3}"/>
<ellipse rx=".76" ry=".115"/><ellipse rx=".56" ry=".068"/></g></g>"#,
            width * depth
        );
    }

    pub(crate) fn supports(
        &self,
        out: &mut String,
        sid: &str,
        spec: &SceneSpec,
        items: &[Item],
        size: (f32, f32),
    ) {
        let (w, h) = size;
        if matches!(
            spec.bg.scene.as_deref(),
            Some("mar-abierto" | "bajo-agua" | "espacio" | "interior-cuerpo")
        ) {
            return;
        }
        if spec.bg.local_png.is_some()
            && matches!(
                spec.bg.scene.as_deref(),
                Some("bosque" | "parque" | "montana")
            )
        {
            let nearest_ground = if let Some(help) = &spec.bg.assistance {
                help.contacts
                    .iter()
                    .map(|c| c.y as f32 * h / 100.)
                    .reduce(f32::min)
            } else {
                items
                    .iter()
                    .filter(|it| it.is_cast && it.feet > 0. && spec.cast[it.idx].pose != "jump")
                    .map(|it| {
                        it.cy
                            + crate::cast_art::foot_offset(
                                if spec.viewpoint.is_some() {
                                    "front"
                                } else {
                                    &spec.cast[it.idx].pose
                                },
                                it.feet,
                            )
                            .1
                            + 0.03 * it.size
                    })
                    .reduce(f32::min)
            };
            if let Some(foot) = nearest_ground {
                self.clearing(out, sid, w, h, foot);
            }
        }
        if let Some(help) = &spec.bg.assistance {
            for foot in &help.contacts {
                self.contact(
                    out,
                    sid,
                    foot.x as f32 * w / 100.,
                    foot.y as f32 * h / 100.,
                    foot.width as f32 * w / 100.,
                    h,
                );
            }
            return;
        }
        for it in items.iter().filter(|i| i.is_cast && i.feet > 0.) {
            let pose = spec.cast[it.idx].pose.as_str();
            if pose == "jump" {
                continue;
            }
            let (dx, dy) = crate::cast_art::foot_offset(
                if spec.viewpoint.is_some() {
                    "front"
                } else {
                    pose
                },
                it.feet,
            );
            let width = if matches!(pose, "marcha" | "corre") {
                0.68
            } else {
                0.47
            };
            let _ = write!(
                out,
                r#"<g data-shadow="{}" data-direction="{}" data-power="{:.3}" data-floor="{}">"#,
                it.idx,
                self.direction,
                self.strength,
                floor_finish(spec.bg.scene.as_deref())
            );
            self.contact(
                out,
                sid,
                it.cx + dx,
                it.cy + dy + 0.03 * it.size,
                it.size * width,
                h,
            );
            out.push_str("</g>");
        }
    }
}
