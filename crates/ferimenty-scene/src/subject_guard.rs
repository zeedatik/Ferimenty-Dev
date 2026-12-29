//! Política de aceptación visual de B3. La selección semántica se valida contra la evidencia del plano.

use crate::{
    AssetCatalog, DRAWN_PROP_ID, StyleTokens, composition, layout, sanitize_svg, validate_spec,
};
use ferimenty_domain::{
    ActionSource, Anchor, Composition, Placeholder, ResolvedBy, SceneBrief, SceneDirection,
    SceneResolution, SceneSpec, ShotScale, StyleConfig, Template, ValidationIssue,
};
use ferimenty_playbook::{
    brief::{directed_symbol, fold},
    icons::{Library, mentions_term},
};
use quick_xml::{Reader, events::Event};
use serde_json::json;

pub const FLAG: &str = "FERIMENTY_SCENE_SUBJECT_GUARD";
pub const MIN_SUBJECT_HEIGHT: f32 = 0.18;

/// Criterio optativo de la etapa de autoría. No se consulta al reproducir una spec guardada.
pub fn enabled() -> bool {
    std::env::var(FLAG).is_ok_and(|value| value == "1")
}

#[derive(Clone, Copy)]
enum SubjectArt {
    Cast(usize),
    Prop(usize),
}

impl SubjectArt {
    fn matches(self, item: &layout::Item) -> bool {
        match self {
            Self::Cast(index) => item.is_cast && item.idx == index,
            Self::Prop(index) => !item.is_cast && item.idx == index,
        }
    }

    fn hero(self) -> String {
        match self {
            Self::Cast(index) => format!("cast.{index}"),
            Self::Prop(index) => format!("props.{index}"),
        }
    }
}

fn same_term(left: &str, right: &str) -> bool {
    mentions_term(left, right) && mentions_term(right, left)
}

fn landscape_head(text: &str) -> bool {
    let head = text
        .split(|c: char| !c.is_alphanumeric())
        .map(|word| fold(&word.to_lowercase()))
        .find(|word| {
            !matches!(
                word.as_str(),
                "" | "el" | "la" | "los" | "las" | "un" | "una" | "unos" | "unas"
            )
        });
    head.is_some_and(|head| {
        [
            "acuario", "bosque", "desierto", "lago", "laguna", "mar", "montana", "oceano",
            "paisaje", "playa", "rio", "selva", "taller", "valle",
        ]
        .iter()
        .any(|place| same_term(&head, place))
    })
}

fn clean_name(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(64)
        .collect()
}

fn primary_prop(id: &str, evidence: &str, catalog: &AssetCatalog) -> bool {
    if let Some(prop) = catalog.props.get(id) {
        mentions_term(&prop.label, evidence) || same_term(id, evidence)
    } else {
        Library::embedded().has_primary_term(id, evidence)
    }
}

fn issue(code: &str, path: &str, message: String, subject: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message,
        hint: Some(format!(
            "Representa «{subject}» con arte pertinente y al menos el 18 % del alto."
        )),
        fix: None,
    }
}

fn placed(spec: &SceneSpec, style: &StyleConfig, tokens: &StyleTokens) -> Vec<layout::Item> {
    let catalog = AssetCatalog::embedded();
    let (w, h) = style.size();
    composition::place_all(
        spec,
        catalog.template(spec.template),
        tokens,
        catalog,
        w as f32,
        h as f32,
        layout::is_vertical(spec.aspect),
    )
}

/// Trayectorias absolutas del ilustrador local. El control de una Bézier puede quedar
/// lejos de la tinta visible. Medimos el extremo interior en lugar de contar el control.
fn local_path_extent(path: &str) -> Option<(f32, f32)> {
    let mut parts = path.split_whitespace();
    let number = |part: &str| part.parse::<f32>().ok().filter(|n| n.is_finite());
    if parts.next()? != "M" {
        return None;
    }
    number(parts.next()?)?;
    let mut y = number(parts.next()?)?;
    let (mut low, mut high) = (y, y);
    while let Some(command) = parts.next() {
        let end = match command {
            "Z" if parts.next().is_none() => break,
            "L" => {
                number(parts.next()?)?;
                number(parts.next()?)?
            }
            "Q" => {
                number(parts.next()?)?;
                let control = number(parts.next()?)?;
                number(parts.next()?)?;
                let end = number(parts.next()?)?;
                let divisor = y - 2.0 * control + end;
                if divisor != 0.0 {
                    let t = (y - control) / divisor;
                    if t > 0.0 && t < 1.0 {
                        let u = 1.0 - t;
                        let peak = u * u * y + 2.0 * u * t * control + t * t * end;
                        low = low.min(peak);
                        high = high.max(peak);
                    }
                }
                end
            }
            _ => return None,
        };
        low = low.min(end);
        high = high.max(end);
        y = end;
    }
    Some((low, high))
}

/// Cota de la silueta de las primitivas que produce el dibujante local. Los fragmentos de autor
/// sin procedencia o con geometría opaca no prueban que el sujeto alcance el mínimo.
fn fragment_height(spec: &SceneSpec, size: f32) -> Option<f32> {
    let fragment = spec.fragment.as_ref()?;
    let viewbox: Vec<f32> = fragment
        .viewbox
        .split_ascii_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let &[_, y, width, height] = viewbox.as_slice() else {
        return None;
    };
    if !(width.is_finite() && height.is_finite() && y.is_finite() && width > 0.0 && height > 0.0) {
        return None;
    }
    let clean = sanitize_svg(&fragment.svg).ok()?;
    let mut reader = Reader::from_str(&clean);
    let mut minimum = f32::INFINITY;
    let mut maximum = f32::NEG_INFINITY;
    loop {
        let element = match reader.read_event().ok()? {
            Event::Start(element) | Event::Empty(element) => element,
            Event::Eof => break,
            _ => continue,
        };
        let attributes = element.attributes().collect::<Result<Vec<_>, _>>().ok()?;
        let attribute = |key: &str| {
            attributes
                .iter()
                .find(|attr| attr.key.as_ref() == key)
                .map(|attr| attr.value.as_ref())
        };
        let numeric = |key| {
            attribute(key)?
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
        };
        let points = |key| -> Option<Vec<f32>> {
            attribute(key)?
                .split(|c: char| c.is_ascii_whitespace() || c == ',')
                .filter(|part| !part.is_empty())
                .map(str::parse::<f32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()
        };
        if attribute("transform").is_some() || attribute("opacity").is_some() {
            return None;
        }
        let (top, bottom) = match element.name().as_ref() {
            "rect" => (numeric("y")?, numeric("y")? + numeric("height")?),
            "circle" => (
                numeric("cy")? - numeric("r")?,
                numeric("cy")? + numeric("r")?,
            ),
            "ellipse" => (
                numeric("cy")? - numeric("ry")?,
                numeric("cy")? + numeric("ry")?,
            ),
            "line" => {
                let (a, b) = (numeric("y1")?, numeric("y2")?);
                (a.min(b), a.max(b))
            }
            "path" => local_path_extent(attribute("d")?)?,
            "polygon" | "polyline" => {
                let coords = points("points")?;
                let (pairs, remainder) = coords.as_chunks::<2>();
                if pairs.len() < 2 || !remainder.is_empty() {
                    return None;
                }
                pairs.iter().fold(
                    (f32::INFINITY, f32::NEG_INFINITY),
                    |(top, bottom), point| (top.min(point[1]), bottom.max(point[1])),
                )
            }
            "g" => continue,
            _ => return None,
        };
        minimum = minimum.min(top);
        maximum = maximum.max(bottom);
    }
    (maximum > minimum)
        .then(|| (maximum.min(y + height) - minimum.max(y)).max(0.0) * size / width.max(height))
}

fn height_of(spec: &SceneSpec, subject: SubjectArt, item: &layout::Item) -> f32 {
    match subject {
        SubjectArt::Cast(_) => (composition::HEAD_UP * item.size + item.feet)
            .max((composition::HEAD_UP + composition::HEAD_DOWN) * item.size),
        SubjectArt::Prop(index) if spec.props[index].id == DRAWN_PROP_ID => {
            fragment_height(spec, item.size).unwrap_or(0.0)
        }
        SubjectArt::Prop(index)
            if ferimenty_playbook::icons::is_library_id(&spec.props[index].id) =>
        {
            Library::embedded()
                .get(&spec.props[index].id)
                .map_or(0.0, |icon| {
                    (item.up + item.down).min(item.size) * icon.scene_height_ratio
                })
        }
        // Envolvente conservadora usada por las métricas geométricas de composición.
        SubjectArt::Prop(_) => (item.up + item.down).min(item.size) * 0.84,
    }
}

fn height_fraction(
    spec: &SceneSpec,
    subject: SubjectArt,
    style: &StyleConfig,
    tokens: &StyleTokens,
) -> Option<f32> {
    let item = placed(spec, style, tokens)
        .into_iter()
        .find(|item| subject.matches(item))?;
    let height = style.size().1 as f32;
    Some(height_of(spec, subject, &item).min(height) / height)
}

fn focus(spec: &mut SceneSpec, subject: SubjectArt) -> SubjectArt {
    spec.marks.clear();
    spec.panels.clear();
    spec.figures = None;
    spec.chip = None;
    spec.framing = None;
    spec.motion = None;
    spec.camera.movement = ferimenty_domain::CameraMove::None;
    spec.composition = Some(Composition {
        shot: ShotScale::PrimerPlano,
        anchor: Anchor::Center,
        floor: false,
        staging: None,
        rider_look: None,
        note_number: None,
    });
    let new_subject = match subject {
        SubjectArt::Cast(index) => {
            let mut actor = spec.cast.swap_remove(index);
            actor.slot = "center".into();
            spec.cast = vec![actor];
            spec.props.clear();
            spec.fragment = None;
            spec.template = Template::SoloReaction;
            SubjectArt::Cast(0)
        }
        SubjectArt::Prop(index) => {
            let mut prop = spec.props.swap_remove(index);
            prop.slot = "center".into();
            if prop.id != DRAWN_PROP_ID {
                spec.fragment = None;
            }
            spec.props = vec![prop];
            spec.cast.clear();
            spec.template = Template::PropFocus;
            SubjectArt::Prop(0)
        }
    };
    spec.hero = new_subject.hero();
    new_subject
}

/// Respaldo persistente. La forma y el rótulo se componen en Rust; no usa un fragmento de autor.
pub fn placeholder(spec: &mut SceneSpec, subject: &str, reason: &str) {
    spec.cast.clear();
    spec.props.clear();
    spec.marks.clear();
    spec.panels.clear();
    spec.figures = None;
    spec.fragment = None;
    spec.html = None;
    spec.chip = None;
    spec.framing = None;
    spec.motion = None;
    spec.composition = None;
    spec.camera.movement = ferimenty_domain::CameraMove::None;
    spec.bg.scene = None;
    spec.template = Template::PropFocus;
    spec.hero = "title".into();
    spec.title.text = "Ilustración pendiente".into();
    spec.title.accent_word = None;
    spec.resolution = Some(SceneResolution {
        resolved_by: ResolvedBy::Placeholder,
        placeholder: Some(Placeholder {
            subject: clean_name(subject),
            reason: reason.into(),
        }),
    });
}

/// Protege una spec automática ya compuesta. Las etiquetas de dibujos locales llegan del
/// dibujante después de validar su fragmento, nunca de los metadatos de la spec del autor.
pub fn apply(
    spec: &mut SceneSpec,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
    drawing_label: Option<&str>,
    style: &StyleConfig,
    tokens: &StyleTokens,
) -> Vec<ValidationIssue> {
    apply_with(
        spec,
        brief,
        direction,
        SubjectDrawing::Legacy(drawing_label),
        style,
        tokens,
    )
}

/// B5 recibe únicamente una fábrica de geometría de Rust para el sujeto seleccionado.
pub enum SubjectDrawing<'a> {
    Legacy(Option<&'a str>),
    Cascade(&'a dyn Fn(&str, Option<&str>) -> Option<ferimenty_domain::Fragment>),
}

pub fn apply_with(
    spec: &mut SceneSpec,
    brief: &SceneBrief,
    direction: Option<&SceneDirection>,
    drawing: SubjectDrawing<'_>,
    style: &StyleConfig,
    tokens: &StyleTokens,
) -> Vec<ValidationIssue> {
    // Las tarjetas y las infografías cuentan el plano con sus propios elementos.
    if composition::is_info(spec.template)
        || matches!(
            spec.template,
            Template::QuoteCard | Template::CtaEnd | Template::TitleInfographic
        )
    {
        return Vec::new();
    }

    let narration = &brief.beat.narration;
    let catalog = AssetCatalog::embedded();
    let action = direction.and_then(|d| d.visual_action.as_ref());
    let explicit = direction.and_then(|d| d.subject.as_ref());
    let facts = brief.facts.as_ref();
    let spoken = |name: &str| mentions_term(name, narration);
    let absent = |term: &str| {
        facts.is_some_and(|f| f.absent.iter().any(|a| same_term(a, term)))
            || brief
                .offscreen_cast
                .iter()
                .any(|name| same_term(name, term))
    };
    let directed_cast: Vec<_> = direction
        .into_iter()
        .flat_map(|d| &d.cast)
        .filter_map(|figure| {
            let name = figure.role.as_deref().unwrap_or(&figure.who);
            if absent(name) {
                return None;
            }
            Some((directed_symbol(brief, figure)?, name))
        })
        .collect();
    let known_cast = |name: &str| {
        brief.cast.iter().any(|c| same_term(&c.name, name))
            || directed_cast.iter().any(|(_, who)| same_term(who, name))
    };
    let explicit_location = explicit.filter(|subject| {
        subject.class.as_deref().is_some_and(|class| {
            [
                "lugar",
                "paisaje",
                "place",
                "landscape",
                "escenario",
                "fenomeno_lugar",
            ]
            .iter()
            .any(|location| same_term(class, location))
        })
    });
    let locations = [
        explicit_location.map(|subject| subject.name.as_str()),
        facts.and_then(|f| f.place.as_deref()),
        action.and_then(|a| a.place.as_deref()),
        explicit.and_then(|s| s.place.as_deref()),
        brief.setting.as_ref().map(|setting| setting.place.as_str()),
    ];
    let eligible = |name: &str| {
        !name.trim().is_empty()
            && !absent(name)
            && !landscape_head(name)
            && !locations
                .iter()
                .flatten()
                .any(|place| same_term(place, name))
    };
    let grounded = |name: &&str| eligible(name) && (spoken(name) || known_cast(name));
    let Some(subject) = explicit
        // Lo que el director declaró con una clase de no-persona manda sobre una palabra suelta de la ficha.
        .filter(|s| s.class.as_deref().is_some_and(is_declared_class) && eligible(&s.name))
        .map(|s| s.name.as_str())
        .or_else(|| {
            facts
                .and_then(|f| f.subject.as_deref())
                .filter(|name| eligible(name))
        })
        .or_else(|| explicit.map(|s| s.name.as_str()).filter(grounded))
        // Un sujeto que el director declaró con una clase que no es persona no necesita nombrarse en
        // la narración de este plano (puede decir «se sentó» tras presentarlo antes).
        .or_else(|| {
            explicit
                .filter(|s| s.class.as_deref().is_some_and(is_declared_class) && eligible(&s.name))
                .map(|s| s.name.as_str())
        })
        .or_else(|| action.map(|a| a.subject.as_str()).filter(grounded))
        .or_else(|| {
            (matches!(drawing, SubjectDrawing::Cascade(_))
                && brief.beat.kind == ferimenty_domain::BeatType::Prop)
                .then_some(brief.beat.concept.as_str())
                .filter(grounded)
        })
    else {
        if matches!(drawing, SubjectDrawing::Cascade(_))
            && (spec.fragment.is_some() || spec.html.is_some())
        {
            let reason = "El dibujo propuesto carece de un sujeto identificado.";
            placeholder(spec, "Sujeto sin identificar", reason);
            return vec![issue(
                "subject_missing",
                "/resolution",
                reason.into(),
                "el sujeto del plano",
            )];
        }
        // Nada que mostrar y ningún sujeto identificado: que no pase por una captura válida.
        if matches!(drawing, SubjectDrawing::Cascade(_))
            && action.is_some_and(|a| !a.subject.trim().is_empty())
            && spec.cast.is_empty()
            && spec.props.is_empty()
            && spec.fragment.is_none()
            && spec.html.is_none()
        {
            return vec![issue(
                "empty_frame",
                "/resolution",
                "El plano quedó sin contenido narrativo.".into(),
                "el sujeto del plano",
            )];
        }
        return Vec::new();
    };
    let mut findings = Vec::new();

    spec.cast.retain(|member| {
        directed_cast.iter().any(|(id, _)| *id == member.id)
            || brief.cast.iter().any(|c| {
                c.symbol_id == member.id
                    && !absent(&c.name)
                    && (spoken(&c.name) || same_term(&c.name, subject))
            })
    });
    let actor = spec.cast.iter().position(|member| {
        directed_cast
            .iter()
            .any(|(id, name)| *id == member.id && same_term(name, subject))
            || brief
                .cast
                .iter()
                .any(|c| c.symbol_id == member.id && same_term(&c.name, subject))
    });
    let drawing_label = match drawing {
        SubjectDrawing::Legacy(label) => label,
        SubjectDrawing::Cascade(template) => {
            let class = explicit
                .filter(|s| same_term(&s.name, subject))
                .and_then(|s| s.class.as_deref());
            let prop = catalog
                .props
                .iter()
                .find(|(id, prop)| same_term(id, subject) || same_term(&prop.label, subject));
            // Una clase animal explícita también puede tener un nombre humano en el reparto.
            let fragment = template(subject, class);
            let catalog_actor = if fragment.is_none() && class.is_none_or(|c| c == "persona") {
                actor.or_else(|| {
                    let id = brief
                        .cast
                        .iter()
                        .find(|c| same_term(&c.name, subject))
                        .map(|c| c.symbol_id.as_str())
                        .or_else(|| {
                            directed_cast
                                .iter()
                                .find(|(_, name)| same_term(name, subject))
                                .map(|(id, _)| *id)
                        })?;
                    catalog.cast.get(id)?;
                    spec.cast.push(ferimenty_domain::CastMember {
                        id: id.into(),
                        pose: "front".into(),
                        expression: "neutral".into(),
                        slot: "center".into(),
                        scale: 1.0,
                        outfit: None,
                        body: None,
                        look: None,
                    });
                    Some(spec.cast.len() - 1)
                })
            } else {
                None
            };
            let fit = |mut candidate: SceneSpec, art, by| {
                candidate.html = None;
                let art = focus(&mut candidate, art);
                candidate.resolution = Some(SceneResolution {
                    resolved_by: by,
                    placeholder: None,
                });
                (height_fraction(&candidate, art, style, tokens)
                    .is_some_and(|h| h >= MIN_SUBJECT_HEIGHT)
                    && validate_spec(&json!(candidate), style).ok)
                    .then_some(candidate)
            };
            let fit_prop = |id: String, fragment, by| {
                let mut candidate = spec.clone();
                candidate.fragment = fragment;
                candidate.props.push(ferimenty_domain::PropRef {
                    id,
                    slot: "center".into(),
                    tint: None,
                    count: None,
                    size: None,
                    faces: None,
                });
                let art = SubjectArt::Prop(candidate.props.len() - 1);
                fit(candidate, art, by)
            };
            let candidate = catalog_actor
                .and_then(|i| fit(spec.clone(), SubjectArt::Cast(i), ResolvedBy::Catalog))
                .or_else(|| fit_prop(prop?.0.clone(), None, ResolvedBy::Catalog))
                .or_else(|| fit_prop(DRAWN_PROP_ID.into(), Some(fragment?), ResolvedBy::Template))
                .or_else(|| {
                    fit_prop(
                        Library::embedded().literal_id(subject)?,
                        None,
                        ResolvedBy::Symbol,
                    )
                });
            if let Some(candidate) = candidate {
                *spec = candidate;
                return findings;
            }
            let reason = "Falta una representación verificable del sujeto al tamaño requerido.";
            placeholder(spec, subject, reason);
            findings.push(issue(
                "subject_missing",
                "/resolution",
                reason.into(),
                subject,
            ));
            return findings;
        }
    };
    let prop_match = |id: &str, term: &str| {
        if id == DRAWN_PROP_ID {
            drawing_label.is_some_and(|drawing| same_term(drawing, term))
        } else {
            catalog.props.get(id).map_or_else(
                || Library::embedded().matches_primary_term(id, term),
                |prop| same_term(&prop.label, term) || same_term(id, term),
            )
        }
    };
    let preferred_prop = spec
        .props
        .iter()
        .find(|prop| prop_match(&prop.id, subject))
        .map(|prop| prop.id.clone());
    let needed = |id: &str| {
        facts.is_some_and(|f| f.objects.iter().any(|term| prop_match(id, term)))
            || action.is_some_and(|a| {
                a.must_show.iter().any(|term| {
                    let term = ferimenty_playbook::fidelity::split_pin(term).0;
                    spoken(term) && prop_match(id, term)
                })
            })
    };
    let mut decorative = 0;
    spec.props.retain(|prop| {
        let id = prop.id.as_str();
        let main = preferred_prop.as_deref() == Some(id);
        let key = needed(id);
        let grounded = if id == DRAWN_PROP_ID {
            drawing_label.is_some_and(|label| spoken(label) || main || key)
        } else {
            primary_prop(id, narration, catalog)
                || key
                || main
                || brief.cast.iter().any(|cast| {
                    cast.accessories
                        .iter()
                        .any(|a| primary_prop(id, a, catalog))
                })
        };
        if !grounded || facts.is_some_and(|f| f.absent.iter().any(|term| prop_match(id, term))) {
            findings.push(issue(
                "irrelevant_icon",
                "/props",
                format!("Se omitió «{id}» por falta de respaldo en el plano."),
                subject,
            ));
            return false;
        }
        if !main && !key && ferimenty_playbook::icons::is_library_id(id) {
            decorative += 1;
            return decorative <= 2;
        }
        true
    });
    if !spec.props.iter().any(|p| p.id == DRAWN_PROP_ID) {
        spec.fragment = None;
    }
    let main = actor.map(SubjectArt::Cast).or_else(|| {
        let id = preferred_prop.as_deref()?;
        spec.props
            .iter()
            .position(|prop| prop.id == id)
            .map(SubjectArt::Prop)
    });
    let mut missing = if spec.cast.is_empty() && spec.props.is_empty() {
        "empty_frame"
    } else {
        "subject_missing"
    };
    if let Some(art) = main {
        spec.hero = art.hero();
        let fits = |spec: &SceneSpec, item: SubjectArt| {
            height_fraction(spec, item, style, tokens)
                .is_some_and(|height| height >= MIN_SUBJECT_HEIGHT)
        };
        let placed = placed(spec, style, tokens);
        let key_too_small = spec.props.iter().enumerate().any(|(index, prop)| {
            !matches!(art, SubjectArt::Prop(main) if index == main)
                && needed(&prop.id)
                && !fits(spec, SubjectArt::Prop(index))
        });
        let overlaps_face = |it: &layout::Item| {
            placed.iter().filter(|actor| actor.is_cast).any(|actor| {
                (it.cx - actor.cx).abs() < it.hw + composition::HEAD_HW * actor.size
                    && it.cy + it.down > actor.cy - composition::HEAD_UP * actor.size
                    && it.cy - it.up < actor.cy + composition::HEAD_DOWN * actor.size
            })
        };
        let unsafe_decoration = placed
            .iter()
            .filter(|it| {
                !it.is_cast
                    && !art.matches(it)
                    && ferimenty_playbook::icons::is_library_id(&spec.props[it.idx].id)
            })
            .any(overlaps_face);
        let checked = validate_spec(&json!(spec), style);
        let reframe = !fits(spec, art) || key_too_small || unsafe_decoration || !checked.ok;
        let art = if reframe { focus(spec, art) } else { art };
        if fits(spec, art) && validate_spec(&json!(spec), style).ok {
            let resolved_by = match art {
                SubjectArt::Cast(_) => ResolvedBy::Catalog,
                SubjectArt::Prop(index) if spec.props[index].id == DRAWN_PROP_ID => {
                    ResolvedBy::Free
                }
                SubjectArt::Prop(index)
                    if ferimenty_playbook::icons::is_library_id(&spec.props[index].id) =>
                {
                    ResolvedBy::Symbol
                }
                SubjectArt::Prop(_) => ResolvedBy::Catalog,
            };
            spec.resolution = Some(SceneResolution {
                resolved_by,
                placeholder: None,
            });
            return findings;
        }
        missing = "subject_sticker";
    }
    let message = match missing {
        "empty_frame" => "El plano quedó sin contenido narrativo.",
        "subject_sticker" => "El sujeto no alcanza una altura verificable del 18 % del lienzo.",
        _ => "El sujeto principal no tiene una representación respaldada por la narración.",
    };
    findings.push(issue(missing, "/resolution", message.into(), subject));
    placeholder(spec, subject, message);
    findings
}

/// Protege el contenido automático; las decisiones que el usuario editó pasan por su propio flujo.
/// Clases cerradas del director cuyo sujeto no es una persona ni un lugar.
fn is_declared_class(class: &str) -> bool {
    [
        "mamifero",
        "ave",
        "reptil_anfibio",
        "pez",
        "cefalopodo",
        "insecto",
        "vehiculo_terrestre",
        "vehiculo_aereo",
        "vehiculo_acuatico",
        "maquina",
        "instrumento",
        "edificio",
    ]
    .contains(&class)
}

pub fn is_automatic(direction: Option<&SceneDirection>) -> bool {
    direction.is_none_or(|d| {
        d.user_note.is_none()
            && d.visual_action
                .as_ref()
                .is_none_or(|a| a.source != ActionSource::User)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferimenty_domain::{Aspect, Fragment, logic::catalog::CORE_STYLE_PRESETS};

    fn brief(narration: &str, subject: &str) -> SceneBrief {
        serde_json::from_value(json!({
            "brief_version":1,
            "beat":{"id":"b01","shot":"single","narration":narration,"concept":subject,
                    "type":"prop","phase":"mecanismo","emotion":"neutral","est_duration":4,"template_hint":"prop-focus"},
            "memory_source":"derived","cast":[{"name":"Ada","symbol_id":"cuerpo","anchor":"","accessories":[]}],
            "style":{"preset":"simple-eficaz","palette":[]},
            "tone":[],"canvas":{"aspect":"9:16","width":1080,"height":1920,"layout":"vertical"},
            "catalog":{"templates":[],"symbols":[],"poses":[],"expressions":[],"props":[],"marks":[],"backgrounds":[],
                       "limits":ferimenty_domain::BriefLimits::DEFAULT},
            "facts":{"subject":subject},"findings":[],"hash":"test"
        })).unwrap()
    }

    fn spec(
        cfg: &StyleConfig,
        tokens: &StyleTokens,
        cast: serde_json::Value,
        props: serde_json::Value,
    ) -> SceneSpec {
        serde_json::from_value(json!({
            "schema_version":1,"scene_id":"s01","beat_id":"b01","est_duration":4,"aspect":cfg.aspecto,
            "template":"prop-focus","style_ref":cfg.preset,"phase":"mecanismo",
            "bg":{"token":tokens.bgs.keys().next().unwrap(),"vignette":0},
            "title":{"text":"EL PLANO"},"cast":cast,"props":props,
            "hero":"title","camera":{"move":"none","amount":1,"anchor":"center"},
            "transition_in":{"kind":"cut"}
        })).unwrap()
    }

    fn actor() -> serde_json::Value {
        json!([{"id":"cuerpo","pose":"front","expression":"neutral","slot":"below-left","scale":1}])
    }

    #[test]
    fn editorial_templates_keep_their_title_and_content() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        for (template, narration, subject) in [
            (
                Template::DataFigures,
                "9 de cada 10 doctores revisan la alarma.",
                "doctores",
            ),
            (Template::QuoteCard, "La paciencia lleva tiempo.", ""),
            (Template::CtaEnd, "Comparte la historia con un amigo.", ""),
            (
                Template::TitleInfographic,
                "Las mareas cambian cada día.",
                "",
            ),
            (Template::FlowSteps, "Prepara y revisa el equipo.", "equipo"),
            (
                Template::CompareSplit,
                "Compara el puerto con la estación.",
                "puerto",
            ),
        ] {
            let mut scene = spec(&style, &tokens, json!([]), json!([]));
            scene.template = template;
            match template {
                Template::DataFigures => {
                    scene.figures = Some(
                        serde_json::from_value(json!({"total":10,"highlighted":9,"icon":"doctor"}))
                            .unwrap(),
                    );
                }
                Template::FlowSteps | Template::CompareSplit => {
                    scene.panels = serde_json::from_value(
                        json!([{"label":"ANTES","icon":"doctor"},{"label":"DESPUÉS"}]),
                    )
                    .unwrap();
                }
                _ => {}
            }
            let before = scene.clone();
            let checked = validate_spec(&json!(scene), &style);
            assert!(checked.ok, "{template:?}: {checked}");
            let findings = apply(
                &mut scene,
                &brief(narration, subject),
                None,
                None,
                &style,
                &tokens,
            );
            assert!(findings.is_empty(), "{template:?}: {findings:?}");
            assert_eq!(scene, before);
        }
    }

    #[test]
    fn scenic_template_without_identified_subject_is_untouched() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let mut scene = spec(&style, &tokens, json!([]), json!([]));
        scene.template = Template::ThoughtMemory;
        let before = scene.clone();
        let findings = apply(
            &mut scene,
            &brief("A veces, todo cambia de golpe.", ""),
            None,
            None,
            &style,
            &tokens,
        );
        assert!(findings.is_empty());
        assert_eq!(scene, before);
    }

    #[test]
    fn sufficient_subject_keeps_editorial_elements() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let mut scene = spec(&style, &tokens, actor(), json!([]));
        scene.template = Template::SoloReaction;
        scene.cast[0].slot = "center".into();
        scene.hero = "cast.0".into();
        scene.marks = vec!["spark".into()];
        scene.panels =
            serde_json::from_value(json!([{"label":"REVISIÓN","icon":"doctor"}])).unwrap();
        let before = scene.clone();
        let findings = apply(
            &mut scene,
            &brief("Ada mira al frente.", "Ada"),
            None,
            None,
            &style,
            &tokens,
        );
        assert!(findings.is_empty());
        assert_eq!(
            scene.resolution.take().unwrap().resolved_by,
            ResolvedBy::Catalog
        );
        assert_eq!(scene, before);
    }

    #[test]
    fn unsupported_subject_has_a_large_safe_marker_in_every_preset_and_aspect() {
        for preset in CORE_STYLE_PRESETS {
            for aspect in [Aspect::Vertical, Aspect::Square, Aspect::Horizontal] {
                let style = StyleConfig {
                    preset: (*preset).into(),
                    aspecto: aspect,
                    ..StyleConfig::default()
                };
                let tokens = StyleTokens::load(preset, None).unwrap();
                for (narration, subject) in [
                    ("El pulpo toca el piano en el teatro.", "pulpo"),
                    ("El robot vierte café en una taza.", "robot"),
                    ("La astronauta flota junto al satélite.", "astronauta"),
                ] {
                    let mut scene = spec(
                        &style,
                        &tokens,
                        actor(),
                        json!([{"id":"ic-calculator","slot":"above-right"}]),
                    );
                    let findings = apply(
                        &mut scene,
                        &brief(narration, subject),
                        None,
                        None,
                        &style,
                        &tokens,
                    );
                    let checked = validate_spec(&json!(scene), &style);
                    assert!(checked.ok, "{preset}, {aspect:?}: {}", checked);
                    assert!(scene.cast.is_empty() && scene.props.is_empty());
                    assert!(findings.iter().any(|finding| finding.code == "empty_frame"));
                    let resolution = scene.resolution.as_ref().unwrap();
                    assert_eq!(resolution.resolved_by, ResolvedBy::Placeholder);
                    assert_eq!(resolution.placeholder.as_ref().unwrap().subject, subject);
                    let html = crate::compile_to_html_with_title(
                        &scene,
                        &tokens,
                        AssetCatalog::embedded(),
                        style.size(),
                        false,
                    )
                    .html;
                    assert!(html.contains("Ilustración pendiente") && html.contains(subject));
                    assert!(html.contains(&format!(
                        "height:{}px",
                        (style.size().1 as f32 * 0.48 * 10.0).round() / 10.0
                    )));
                }
            }
        }
    }

    #[test]
    fn cascade_restores_the_identified_catalog_actor_even_if_the_author_omitted_it() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let mut scene = spec(&style, &tokens, json!([]), json!([]));
        apply_with(
            &mut scene,
            &brief("Ada entra.", "Ada"),
            None,
            SubjectDrawing::Cascade(&|_, _| None),
            &style,
            &tokens,
        );
        assert_eq!(scene.resolution.unwrap().resolved_by, ResolvedBy::Catalog);
        assert_eq!(scene.cast[0].id, "cuerpo");
    }

    #[test]
    fn cascade_prefers_catalog_then_template_then_primary_symbol_then_placeholder() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let catalog = AssetCatalog::embedded();
        let prop = catalog.props.get("flor").unwrap();
        for (name, has_template, expected) in [
            (prop.label.as_str(), true, ResolvedBy::Catalog),
            ("calculadora", true, ResolvedBy::Template),
            ("calculadora", false, ResolvedBy::Symbol),
            ("sujeto inventado", false, ResolvedBy::Placeholder),
        ] {
            let mut scene = spec(&style, &tokens, actor(), json!([]));
            let template = |_: &str, _: Option<&str>| {
                has_template.then(|| ferimenty_domain::Fragment {
                    slot: "center".into(),
                    viewbox: "0 0 100 100".into(),
                    svg: r#"<circle cx="50" cy="50" r="45" fill="currentColor"/>"#.into(),
                })
            };
            apply_with(
                &mut scene,
                &brief(name, name),
                None,
                SubjectDrawing::Cascade(&template),
                &style,
                &tokens,
            );
            assert_eq!(scene.resolution.unwrap().resolved_by, expected, "{name}");
            assert!(scene.cast.is_empty());
        }
    }

    fn pulpo_direction(declared: bool) -> ferimenty_domain::SceneDirection {
        let mut value = json!({
            "action": "el pulpo se sienta", "focal_point": "el pulpo", "composition": "centrada",
            "visual_action": {"subject": "pulpo", "verb": "sentarse", "must_show": ["pulpo @dibujo"]}
        });
        if declared {
            value["subject"] = json!({"name": "pulpo", "class": "cefalopodo"});
        }
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_declared_non_person_subject_is_drawn_even_if_the_narration_does_not_name_it() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let template = |_: &str, class: Option<&str>| {
            assert_eq!(class, Some("cefalopodo"));
            Some(ferimenty_domain::Fragment {
                slot: "center".into(),
                viewbox: "0 0 100 100".into(),
                svg: r#"<circle cx="50" cy="50" r="45" fill="currentColor"/>"#.into(),
            })
        };
        let mut scene = spec(&style, &tokens, json!([]), json!([]));
        apply_with(
            &mut scene,
            &brief("Se sentó en el tablero.", ""),
            Some(&pulpo_direction(true)),
            SubjectDrawing::Cascade(&template),
            &style,
            &tokens,
        );
        assert_eq!(scene.resolution.unwrap().resolved_by, ResolvedBy::Template);
    }

    #[test]
    fn an_unnamed_undeclared_subject_with_nothing_on_screen_is_reported_as_empty() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let template = |_: &str, _: Option<&str>| None;
        let mut scene = spec(&style, &tokens, json!([]), json!([]));
        let findings = apply_with(
            &mut scene,
            &brief("Se sentó en el tablero.", ""),
            Some(&pulpo_direction(false)),
            SubjectDrawing::Cascade(&template),
            &style,
            &tokens,
        );
        assert!(
            findings.iter().any(|f| f.code == "empty_frame"),
            "{findings:?}"
        );
    }

    #[test]
    fn weak_alias_does_not_admit_calculators_or_lungs_as_art() {
        let library = Library::embedded();
        assert!(library.has_primary_term("ic-calculator", "Una calculadora"));
        assert!(!library.has_primary_term("ic-calculator", "Ada lee una cuenta de aire"));
        assert!(!library.has_primary_term("ic-lungs", "Ada respira aire frío"));
        assert!(!library.matches_primary_term("ic-key", "llave inglesa"));
        assert!(library.get("ic-calculator").unwrap().scene_height_ratio > 0.55);
    }

    #[test]
    fn supported_primary_symbol_is_reframed_to_meet_the_floor() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let props = json!([{"id":"ic-calculator","slot":"above-right"},{"id":"ic-lungs","slot":"above-left"}]);
        let mut scene = spec(&style, &tokens, json!([]), props);
        let findings = apply(
            &mut scene,
            &brief(
                "La calculadora muestra un número en la mesa.",
                "calculadora",
            ),
            None,
            None,
            &style,
            &tokens,
        );
        assert_eq!(
            scene.resolution.as_ref().unwrap().resolved_by,
            ResolvedBy::Symbol,
            "{findings:?}"
        );
        assert_eq!(scene.props.len(), 1);
        assert_eq!(scene.props[0].slot, "center");
        assert!(
            height_fraction(&scene, SubjectArt::Prop(0), &style, &tokens).unwrap()
                >= MIN_SUBJECT_HEIGHT
        );
    }

    #[test]
    fn quadratic_extent_measures_the_visible_curve_and_rejects_unknown_commands() {
        assert_eq!(
            local_path_extent("M 0 50 Q 40 0 80 50 Q 90 100 95 50 Z"),
            Some((25.0, 75.0))
        );
        assert_eq!(
            local_path_extent("M 0 10 Q 15 20 30 30 L 50 60"),
            Some((10.0, 60.0))
        );
        for path in [
            "M 2 4 Q 1 4",
            "M 0 0 C 1 2 3 4 5 6",
            "M 0 0 L 1 NaN",
            "M 0 0 Z L 3 4",
        ] {
            assert!(local_path_extent(path).is_none());
        }
    }

    #[test]
    fn tiny_drawings_and_unproven_fragments_end_as_markers() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let brief = brief("Un pulpo sale del agua.", "pulpo");
        for (art, source, expected) in [
            (
                r#"<circle cx="50" cy="50" r="1" fill="currentColor"/>"#,
                Some("pulpo"),
                "subject_sticker",
            ),
            (
                r#"<circle cx="50" cy="50" r="40" fill="currentColor"/>"#,
                None,
                "empty_frame",
            ),
            ("<script/>", Some("pulpo"), "subject_sticker"),
        ] {
            let mut scene = spec(
                &style,
                &tokens,
                json!([]),
                json!([{"id":DRAWN_PROP_ID,"slot":"center"}]),
            );
            scene.fragment = Some(Fragment {
                slot: "center".into(),
                viewbox: "0 0 100 100".into(),
                svg: art.into(),
            });
            let findings = apply(&mut scene, &brief, None, source, &style, &tokens);
            assert!(findings.iter().any(|f| f.code == expected), "{findings:?}");
            assert!(scene.fragment.is_none());
            assert_eq!(
                scene.resolution.unwrap().resolved_by,
                ResolvedBy::Placeholder
            );
        }
    }

    #[test]
    fn approved_episodic_figure_stays_when_missing_from_the_brief_cast() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let mut brief = brief(
            "Ada abre la puerta mientras el vigía nocturno espera.",
            "Ada",
        );
        brief.catalog.symbols = vec!["cuerpo".into(), "defensa".into()];
        let mut direction = SceneDirection::basic("abre", "Ada", "dos figuras");
        direction.cast = serde_json::from_value(json!([
            {"who":"Ada","intent":"abre la puerta","size":"large"},
            {"who":"defensa","role":"vigía nocturno","intent":"espera","size":"medium"}
        ]))
        .unwrap();
        assert_eq!(directed_symbol(&brief, &direction.cast[1]), Some("defensa"));
        let mut scene = spec(
            &style,
            &tokens,
            json!([
                {"id":"cuerpo","pose":"front","expression":"neutral","slot":"left","scale":1.0},
                {"id":"defensa","pose":"front","expression":"neutral","slot":"right","scale":0.8}
            ]),
            json!([]),
        );
        scene.template = Template::DuoDialogue;
        scene.hero = "cast.0".into();
        let checked = validate_spec(&json!(scene), &style);
        assert!(checked.ok, "{checked}");
        let findings = apply(&mut scene, &brief, Some(&direction), None, &style, &tokens);
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(scene.resolution.unwrap().resolved_by, ResolvedBy::Catalog);
        assert_eq!(scene.cast.len(), 2);
        assert_eq!(scene.cast[1].id, "defensa");
    }

    #[test]
    fn named_cast_is_preserved_and_marker_names_are_escaped() {
        let style = StyleConfig::default();
        let tokens = StyleTokens::load(&style.preset, None).unwrap();
        let mut scene = spec(&style, &tokens, actor(), json!([]));
        apply(
            &mut scene,
            &brief("Ada mira al frente.", "Ada"),
            None,
            None,
            &style,
            &tokens,
        );
        assert_eq!(
            scene.resolution.as_ref().unwrap().resolved_by,
            ResolvedBy::Catalog
        );
        assert_eq!(scene.cast.len(), 1);
        placeholder(&mut scene, "<script onload=bad>&", "sujeto ausente");
        let html = crate::compile_to_html(&scene, &tokens, AssetCatalog::embedded()).html;
        assert!(html.contains("&lt;script onload=bad&gt;&amp;"));
        assert!(!html.contains("<script onload=bad>"));
    }
}
