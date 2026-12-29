//! Elemento intermediario de la autoría de escenas (contrato v7): compone el `SceneBrief` de un
//! momento clave, lo muestra como texto acotado para un modelo de 4B y valida la dirección que
//! escribe el «director de escena» (etapa 1) contra ese brief. Todo es puro y determinista.
//!
//! Presupuesto (ver `docs/contratos/ESCENAS-DOS-ETAPAS.md`): el texto de entrada del director no
//! pasa de `DIRECTOR_INPUT_TOKENS` y el del autor de `AUTHOR_INPUT_TOKENS` (estimación de 3
//! caracteres por token), medidos sobre el catálogo completo y cuatro personajes.

use crate::protagonist::{Cues, Lead, Protagonist, classify, is_thing_character, lead_with};
use crate::species::{is_object, name_key, same_name, spoken_forms};
use crate::{AssetCatalog, StyleTokens, asset_str};
use ferimenty_domain::logic::catalog::tone_directive;
use ferimenty_domain::logic::hash::hash_json;
use ferimenty_domain::logic::title::{close_title, is_dangling};
use ferimenty_domain::{
    BRIEF_VERSION, Beat, BeatType, BriefBeat, BriefCanvas, BriefCast, BriefCatalog, BriefLimits,
    BriefPlace, BriefStyle, BriefTemplate, BriefTone, DirectedFigure, FigureSize, MemorySource,
    Project, SceneBrief, SceneDirection, SceneSpec, ShotKind, ValidationIssue,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Tope estimado de tokens del texto de usuario para el director y para el autor.
pub const DIRECTOR_INPUT_TOKENS: usize = 1100;
pub const AUTHOR_INPUT_TOKENS: usize = 1700;
/// Tonos y hallazgos que caben en el brief.
const MAX_TONES: usize = 3;
const MAX_FINDINGS: usize = 4;
const MAX_PALETTE: usize = 8;

/// Estimación conservadora de tokens (3 caracteres por token en español con el tokenizador Qwen).
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(3)
}

pub struct BriefInput<'a> {
    pub project: &'a Project,
    /// Beat ya ajustado al plano (narración, concepto y duración del plano).
    pub beat: &'a Beat,
    pub shot: ShotKind,
    pub tokens: &'a StyleTokens,
    pub findings: &'a [ValidationIssue],
}

pub fn template_hint(kind: BeatType) -> &'static str {
    match kind {
        BeatType::Title | BeatType::Stat | BeatType::List => "title-infographic",
        BeatType::Solo => "solo-reaction",
        BeatType::Duo => "duo-dialogue",
        BeatType::Prop => "prop-focus",
        BeatType::Compare => "scale-compare",
        BeatType::Thought => "thought-memory",
        BeatType::Alert => "alert-scene",
        BeatType::Quote => "quote-card",
        BeatType::Cta => "cta-end",
    }
}

fn short(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let cut: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{}…", cut.trim_end())
    }
}

/// Compone el brief. Función pura: mismas entradas, mismo JSON y mismo `hash`. El contexto de
/// secuencia (FI.2.1) solo entra con `FERIMENTY_SCENE_SEQUENCE_CONTEXT=1`.
pub fn compose(input: &BriefInput<'_>) -> SceneBrief {
    compose_with(input, BriefOptions::from_env())
}

/// Qué contexto opcional entra al brief (todo apagado por defecto; una variable por vuelta).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BriefOptions {
    /// Contexto de secuencia (FI.2.1).
    pub sequence: bool,
    /// Hoja de hechos del plano (FI.2.2).
    pub facts: bool,
    /// Lugares de la historia (FI.2.3).
    pub places: bool,
}

impl BriefOptions {
    pub fn from_env() -> Self {
        Self {
            sequence: crate::sequence::enabled(),
            facts: crate::facts::enabled(),
            places: free_place_enabled(),
        }
    }
}

/// Variable de entorno que activa los lugares libres (FI.2.3).
pub const FREE_PLACE_FLAG: &str = "FERIMENTY_SCENE_FREE_PLACE";

pub fn free_place_enabled() -> bool {
    std::env::var(FREE_PLACE_FLAG).is_ok_and(|v| v == "1")
}

/// Los lugares de la memoria enriquecida del guion aprobado (principal primero, hasta 3), con
/// recortes: lo que escribió el LLM de la memoria no manda sobre el presupuesto del director.
pub fn story_places(project: &Project) -> Vec<BriefPlace> {
    let Some(continuity) = project
        .guion
        .approved_version()
        .and_then(|version| version.continuity.as_ref())
    else {
        return Vec::new();
    };
    let mut locations: Vec<_> = continuity.locations.iter().collect();
    locations.sort_by_key(|location| location.kind != "principal");
    locations
        .into_iter()
        .filter(|location| !location.name.trim().is_empty())
        .take(3)
        .map(|location| BriefPlace {
            name: short(&location.name, 40),
            description: short(&location.description, 80),
            light: short(&location.light, 20),
            time_of_day: short(&location.time_of_day, 20),
            weather: short(&location.weather, 20),
        })
        .collect()
}

/// Como [`compose`], con el contexto opcional elegido por quien llama (pruebas y mediciones).
pub fn compose_with(input: &BriefInput<'_>, options: BriefOptions) -> SceneBrief {
    let BriefOptions {
        sequence,
        facts,
        places,
    } = options;
    let BriefInput {
        project,
        beat,
        shot,
        tokens,
        findings,
    } = *input;
    let catalog = AssetCatalog::embedded();
    let settings = &project.ajustes;
    let style = &settings.estilo;
    let memory = project
        .guion
        .approved_version()
        .and_then(|version| version.story_memory.as_ref());

    let narration = words_of(&beat.texto_narracion);
    let spoken = |name: &[String]| {
        !name.is_empty() && narration.windows(name.len()).any(|part| part == name)
    };
    // Sin el artículo o el título solo si no hay otro personaje que encaje igual.
    let folded: Vec<String> = narration.iter().map(|word| fold(word)).collect();
    let mentioned = |label: &str| {
        spoken(&words_of(label))
            || spoken_forms(label).iter().any(|form| {
                folded.windows(form.len()).any(|part| part == form)
                    && memory.is_some_and(|m| {
                        let form = form.join(" ");
                        m.cast.iter().filter(|a| same_name(&form, &a.name)).count() == 1
                    })
            })
    };
    let cast_named = |name: &str| {
        beat.personajes_presentes.iter().any(|present| {
            words_of(present) == words_of(name)
                || memory.is_some_and(|m| {
                    unique_name(present, m.cast.iter().map(|a| a.name.as_str())) == Some(name)
                })
        })
    };
    let explicit_cast =
        memory.is_some_and(|memory| memory.cast.iter().any(|anchor| cast_named(&anchor.name)));
    let mut cast: Vec<BriefCast> = memory
        .map(|memory| {
            memory
                .cast
                .iter()
                .filter(|anchor| {
                    (!explicit_cast && mentioned(&anchor.name))
                        || cast_named(&anchor.name)
                        || beat.personajes_presentes.iter().any(|name| {
                            project.personajes.iter().any(|c| {
                                c.nombre != c.symbol_id
                                    && c.nombre.eq_ignore_ascii_case(name)
                                    && c.symbol_id == anchor.symbol_id
                            })
                        })
                })
                .map(|anchor| {
                    let identity = project
                        .personajes
                        .iter()
                        .find(|character| character.nombre.eq_ignore_ascii_case(&anchor.name))
                        .filter(|c| {
                            c.descripcion.starts_with("Mujer · ")
                                || c.descripcion.starts_with("Hombre · ")
                        });
                    BriefCast {
                        name: anchor.name.clone(),
                        symbol_id: anchor.symbol_id.clone(),
                        anchor: short(
                            identity.map_or(anchor.anchor.as_str(), |c| &c.descripcion),
                            160,
                        ),
                        accessories: anchor.accessories.clone(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let mut derived = false;
    for name in &beat.personajes_presentes {
        let key = name.trim().to_lowercase();
        let covered = cast.iter().any(|c| c.symbol_id == key)
            || unique_name(name, cast.iter().map(|c| c.name.as_str())).is_some();
        if covered {
            continue;
        }
        let named = unique_name(name, project.personajes.iter().map(|c| c.nombre.as_str()));
        if let Some(character) = project
            .personajes
            .iter()
            .find(|c| Some(c.nombre.as_str()) == named || c.symbol_id == key)
        {
            if memory.is_some()
                && character.nombre == character.symbol_id
                && !mentioned(&character.nombre)
            {
                continue;
            }
            derived = true;
            cast.push(BriefCast {
                name: character.nombre.clone(),
                symbol_id: character.symbol_id.clone(),
                anchor: short(&character.descripcion, 160),
                accessories: Vec::new(),
            });
        }
    }
    // Una continuación solo hereda anclas del reparto que aparece en esta toma.
    for actor in &mut cast {
        if let Some(card) = project.ajustes.ia.visual_cast.iter().find(|v| {
            fold(&v.name.trim().to_lowercase()) == fold(&actor.name.trim().to_lowercase())
        }) && !card.appearance.is_empty()
        {
            actor.anchor = short(&card.appearance, 160);
        }
    }
    let memory_source = match (memory.is_some(), derived || !cast.is_empty()) {
        (true, _) => MemorySource::Approved,
        (false, true) => MemorySource::Derived,
        (false, false) => MemorySource::None,
    };

    let palette: Vec<String> = match memory {
        Some(memory) if memory.style.preset == style.preset => memory.style.palette.clone(),
        _ => tokens.colors.keys().take(MAX_PALETTE).cloned().collect(),
    };
    let phase_key = serde_json::to_value(beat.fase)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let (width, height) = style.size();
    let vertical = style.aspecto != ferimenty_domain::Aspect::Horizontal;
    let templates = catalog
        .templates
        .values()
        .map(|t| {
            let layout = if vertical { &t.v } else { &t.h };
            BriefTemplate {
                id: t.id.clone(),
                cast_min: t.cast_min,
                cast_max: t.cast_max,
                props_max: t.props_max,
                cast_slots: layout.cast.keys().cloned().collect(),
                prop_slots: layout.props.keys().cloned().collect(),
            }
        })
        .collect();

    let mut brief = SceneBrief {
        brief_version: BRIEF_VERSION,
        beat: BriefBeat {
            id: beat.id.to_string(),
            shot,
            narration: beat.texto_narracion.trim().to_string(),
            concept: beat.concepto.trim().to_string(),
            kind: beat.tipo,
            phase: beat.fase,
            emotion: beat.emocion,
            est_duration: (beat.duracion_estimada_seg.clamp(1.5, 8.0) * 10.0).round() / 10.0,
            template_hint: template_hint(beat.tipo).into(),
        },
        memory_source,
        setting: memory.map(|m| m.setting.clone()),
        offscreen_cast: memory
            .into_iter()
            .flat_map(|m| &m.cast)
            .filter(|anchor| mentioned(&anchor.name) && !cast.iter().any(|c| c.name == anchor.name))
            .map(|anchor| anchor.name.clone())
            .collect(),
        cast,
        style: BriefStyle {
            preset: style.preset.clone(),
            accent: style.acento.clone(),
            palette,
            phase_background: tokens.phase_bg.get(&phase_key).cloned(),
        },
        tone: settings
            .tonos_guion
            .iter()
            .filter_map(|id| {
                Some(BriefTone {
                    id: id.clone(),
                    directive: tone_directive(id)?.to_string(),
                })
            })
            .take(MAX_TONES)
            .collect(),
        canvas: BriefCanvas {
            aspect: style.aspecto.ratio().into(),
            width,
            height,
            layout: if vertical { "vertical" } else { "horizontal" }.into(),
        },
        catalog: BriefCatalog {
            templates,
            symbols: catalog.cast.keys().cloned().collect(),
            poses: catalog.poses.clone(),
            outfits: catalog.outfits.keys().cloned().collect(),
            // Los neutros son el recurso sin pista; el modelo no los elige.
            scenes: catalog
                .backdrops
                .keys()
                .filter(|id| !id.starts_with("neutro-"))
                .cloned()
                .collect(),
            expressions: catalog.expressions.clone(),
            props: catalog.props.keys().cloned().collect(),
            marks: catalog.marks.keys().cloned().collect(),
            backgrounds: tokens.bgs.keys().cloned().collect(),
            limits: BriefLimits::DEFAULT,
        },
        findings: findings.iter().take(MAX_FINDINGS).cloned().collect(),
        places: if places {
            story_places(project)
        } else {
            Vec::new()
        },
        sequence: if sequence {
            crate::sequence::context(project, beat.id.as_str(), shot)
        } else {
            None
        },
        facts: None,
        hash: String::new(),
    };
    if facts {
        let previous = project
            .beats
            .iter()
            .position(|b| b.id == beat.id)
            .filter(|_| shot != ShotKind::After)
            .and_then(|i| i.checked_sub(1))
            .map(|i| project.beats[i].texto_narracion.as_str());
        let places: Vec<&str> = brief
            .setting
            .iter()
            .map(|setting| setting.place.as_str())
            .collect();
        brief.facts = Some(crate::facts::sheet(
            &brief.beat.narration,
            previous,
            &places,
        ));
    }
    brief.hash = hash_json(&json!(brief));
    brief
}

// ------------------------------------------------------------------ texto para el LLM

fn shot_label(shot: ShotKind) -> &'static str {
    match shot {
        ShotKind::Single => "plano único",
        ShotKind::Before => "plano inicial del beat",
        ShotKind::After => "plano siguiente del beat",
    }
}

fn enum_text<T: serde::Serialize>(value: &T) -> String {
    json!(value).as_str().unwrap_or_default().to_string()
}

fn prop_list(brief: &SceneBrief) -> String {
    let catalog = AssetCatalog::embedded();
    brief
        .catalog
        .props
        .iter()
        .map(|id| match catalog.props.get(id) {
            Some(def) => format!("{id}({})", def.label.to_lowercase()),
            None => id.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn outfit_list(brief: &SceneBrief) -> String {
    let catalog = AssetCatalog::embedded();
    brief
        .catalog
        .outfits
        .iter()
        .map(|id| match catalog.outfits.get(id) {
            Some(def) => format!("{id}({})", def.label),
            None => id.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn findings_text(brief: &SceneBrief) -> String {
    if brief.findings.is_empty() {
        return String::new();
    }
    let v: Vec<Value> = brief
        .findings
        .iter()
        .map(|i| json!({"code": i.code, "path": i.path, "message": i.message, "hint": i.hint}))
        .collect();
    format!(
        "HALLAZGOS DE UN INTENTO ANTERIOR (evítalos): {}\n",
        json!(v)
    )
}

/// Bloque común: beat, lienzo, lugar, reparto, tono y estilo (sin catálogo).
fn context_text(brief: &SceneBrief) -> String {
    let b = &brief.beat;
    let mut s = format!(
        "beat_id: {}\n{}\nnarración: {}\nconcepto: {}\ntipo: {} · fase: {} · emoción: {} · duración: {:.1} s\nplantilla sugerida: {}\nlienzo: {} {}×{} px ({})\n",
        b.id,
        shot_label(b.shot),
        json!(b.narration),
        json!(b.concept),
        enum_text(&b.kind),
        enum_text(&b.phase),
        enum_text(&b.emotion),
        b.est_duration,
        b.template_hint,
        brief.canvas.aspect,
        brief.canvas.width,
        brief.canvas.height,
        brief.canvas.layout,
    );
    s.push_str(&render_local_identities(brief));
    if brief.tone.is_empty() {
        s.push_str("tono de la historia: sin tono elegido\n");
    } else {
        for t in &brief.tone {
            s.push_str(&format!(
                "tono de la historia: {} — {}\n",
                t.id, t.directive
            ));
        }
    }
    s.push_str(&format!(
        "estilo: {} · acento: {} · paleta: {} · fondo de respaldo: {}\n",
        brief.style.preset,
        brief.style.accent.as_deref().unwrap_or("del fondo"),
        brief.style.palette.join(", "),
        brief.style.phase_background.as_deref().unwrap_or("-"),
    ));
    s
}

/// Solo identidades y rasgos dibujables. La memoria global puede describir otros momentos.
pub fn render_local_identities(brief: &SceneBrief) -> String {
    let mut text = "Identidades de referencia. Elige las visibles y deduce el lugar de la narración del plano.\n".to_string();
    if !brief.offscreen_cast.is_empty() {
        text.push_str(&format!(
            "Mencionados fuera de cuadro: {}.\n",
            brief.offscreen_cast.join(", ")
        ));
    }
    let catalog = AssetCatalog::embedded();
    for figure in &brief.cast {
        let anchor = words_of(&figure.anchor);
        let outfits = catalog
            .outfits
            .iter()
            .filter_map(|(id, def)| {
                let matches = std::iter::once(def.label.as_str())
                    .chain(def.aliases.iter().map(String::as_str))
                    .any(|label| {
                        let label = words_of(label);
                        !label.is_empty() && anchor.windows(label.len()).any(|w| w == label)
                    });
                (matches || figure.accessories.contains(id)).then_some(id.as_str())
            })
            .collect::<Vec<_>>();
        text.push_str(&format!("- {} [símbolo {}]", figure.name, figure.symbol_id));
        let identity = figure
            .anchor
            .split_whitespace()
            .take_while(|word| {
                !matches!(
                    fold(&word.to_lowercase()).trim_matches(|c: char| !c.is_alphabetic()),
                    "despues" | "luego" | "posteriormente" | "finalmente"
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        let identity = identity.trim_end_matches([',', ';', ':']);
        if !identity.is_empty() {
            text.push_str(&format!(" · identidad: {identity}"));
        }
        if !outfits.is_empty() {
            text.push_str(&format!(" · rasgos: {}", outfits.join(", ")));
        }
        text.push('\n');
    }
    text
}

/// Entrada de usuario de la etapa 1 (director de escena).
pub fn render_director_input(brief: &SceneBrief) -> String {
    let c = &brief.catalog;
    let l = &c.limits;
    let mut s = context_text(brief);
    if let Some(sequence) = &brief.sequence {
        s.push_str(&crate::sequence::render(sequence));
    }
    if let Some(sheet) = &brief.facts {
        s.push_str(&crate::facts::render(sheet));
    }
    s.push_str(&places_text(&brief.places));
    s.push_str(&format!(
        "CATÁLOGO\nsímbolos de personaje: {}\nprops: {}\nposes: {}\natuendos: {}\nfondos ambientales (lugar): {}\nexpresiones: {}\nLÍMITES: hasta {} personajes y {} props; título de hasta {} palabras y {} caracteres.\n",
        c.symbols.join(", "),
        prop_list(brief),
        c.poses.join(", "),
        outfit_list(brief),
        c.scenes.join(", "),
        c.expressions.join(", "),
        l.max_cast,
        l.max_props,
        l.title_max_words,
        l.title_max_chars,
    ));
    s.push_str(&findings_text(brief));
    s
}

/// Los lugares de la historia como línea del director (vacío si no hay).
pub fn places_text(places: &[BriefPlace]) -> String {
    if places.is_empty() {
        return String::new();
    }
    let list: Vec<String> = places
        .iter()
        .map(|p| {
            let details: Vec<&str> = [&p.light, &p.time_of_day, &p.weather]
                .into_iter()
                .map(String::as_str)
                .filter(|d| !d.is_empty())
                .collect();
            if details.is_empty() {
                p.name.clone()
            } else {
                format!("{} ({})", p.name, details.join(", "))
            }
        })
        .collect();
    format!("lugares de la historia: {}\n", list.join("; "))
}

/// Entrada de usuario de la etapa 2 (autor): brief más la dirección aceptada.
pub fn render_author_input(brief: &SceneBrief, direction: &SceneDirection) -> String {
    let c = &brief.catalog;
    let l = &c.limits;
    let mut s = context_text(brief);
    s.push_str(
        "CATÁLOGO\nplantillas (id: cast[slots] props[slots] rango de personajes; props máx.):\n",
    );
    for t in &c.templates {
        s.push_str(&format!(
            "- {}: cast[{}] props[{}] ({}–{} personajes; {} props)\n",
            t.id,
            t.cast_slots.join(","),
            t.prop_slots.join(","),
            t.cast_min,
            t.cast_max,
            t.props_max
        ));
    }
    s.push_str(&format!(
        "personajes: {}\nposes: {}\natuendos: {}\nexpresiones: {}\nprops: {}\nmarcas: {}\nfondos de color: {}\nfondos ambientales (bg.scene): {}\nLÍMITES: hasta {} personajes, {} props y {} marcas; scale entre {} y {}; chip de hasta {} caracteres.\n",
        c.symbols.join(", "),
        c.poses.join(","),
        c.outfits.join(", "),
        c.expressions.join(","),
        c.props.join(", "),
        c.marks.join(", "),
        c.backgrounds.join(", "),
        // Sin espacios: es la lista que más crece y el texto tiene un tope.
        c.scenes.join(","),
        l.max_cast,
        l.max_props,
        l.max_marks,
        l.scale_range[0],
        l.scale_range[1],
        l.chip_max_chars,
    ));
    let mut shown = SceneDirection {
        brief_hash: None,
        user_note: None,
        ..direction.clone()
    };
    if let Some(va) = shown.visual_action.as_mut() {
        // El prompt de la imagen va aparte, en una línea; aquí solo lo que Rust resolvió.
        va.resolved.clear();
    }
    if let Some(va) = &direction.visual_action {
        s.push_str(&visual_plan_text(va));
    }
    s.push_str(&format!(
        "DIRECCIÓN ACEPTADA (impleméntala; el título ya está decidido):\n{}\n",
        json!(shown)
    ));
    if let Some(note) = direction.user_note.as_deref().filter(|n| !n.is_empty()) {
        s.push_str(&format!(
            "INDICACIÓN DEL USUARIO (prevalece sobre lo demás mientras quepa en el catálogo y los límites): {}\n",
            json!(note)
        ));
    }
    s.push_str(&findings_text(brief));
    s
}

/// Bloque «ACCIÓN VISUAL»: el prompt de la imagen y a qué elementos del catálogo se resolvió.
fn visual_plan_text(va: &ferimenty_domain::VisualAction) -> String {
    let prompt = crate::fidelity::action_prompt(va);
    let mut s = format!("ACCIÓN VISUAL (lo que se debe ver): {prompt}\n");
    if let Some(t) = va
        .form
        .as_deref()
        .and_then(crate::fidelity::template_for_form)
    {
        s.push_str(&format!("plantilla recomendada por la forma: {t}\n"));
    }
    let drawn: Vec<String> = va
        .resolved
        .iter()
        .filter_map(|r| Some(format!("{} {}", r.kind.as_deref()?, r.id.as_deref()?)))
        .collect();
    let gaps: Vec<&str> = va
        .resolved
        .iter()
        .filter(|r| r.kind.is_none())
        .map(|r| r.text.as_str())
        .collect();
    if !drawn.is_empty() {
        s.push_str(&format!("se dibuja con: {}\n", drawn.join(", ")));
    }
    if !gaps.is_empty() {
        s.push_str(&format!(
            "sin catálogo (no se puede dibujar, omítelo): {}\n",
            gaps.join(", ")
        ));
    }
    s
}

// ------------------------------------------------------------------ normalización

pub fn fold(word: &str) -> String {
    word.chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// Singular aproximado: quita la -s o -es final.
pub(crate) fn stem(word: &str) -> String {
    // «-es» solo se quita tras vocal y consonante que lo pide («flores», no «coches» ni «calles»).
    word.strip_suffix("es")
        .filter(|w| {
            let mut tail = w.chars().rev();
            w.chars().count() >= 3
                && matches!(tail.next(), Some('l' | 'r' | 'n' | 'd' | 'j' | 'y'))
                && tail.next().is_some_and(|c| "aeiou".contains(c))
        })
        .or_else(|| word.strip_suffix('s'))
        .unwrap_or(word)
        .to_string()
}

fn has_accent(word: &str) -> bool {
    word.chars().any(|c| "áéíóúüñ".contains(c))
}

pub(crate) fn words_of(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push(
                (prev[j] + usize::from(ca != cb))
                    .min(prev[j + 1] + 1)
                    .min(cur[j] + 1),
            );
        }
        prev = cur;
    }
    prev[b.len()]
}

fn common_words() -> &'static BTreeSet<String> {
    static COMMON: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    COMMON.get_or_init(|| {
        asset_str("vocab/es-comun.txt")
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_string)
            .collect()
    })
}

/// Vocabulario comprobable de un brief: narración, concepto, lugar, reparto y props.
fn brief_vocabulary(brief: &SceneBrief) -> BTreeSet<String> {
    let catalog = AssetCatalog::embedded();
    let mut text = vec![brief.beat.narration.clone(), brief.beat.concept.clone()];
    if let Some(g) = &brief.setting {
        text.extend([g.place.clone(), g.era.clone(), g.backdrop.clone()]);
    }
    for c in &brief.cast {
        text.extend([c.name.clone(), c.anchor.clone()]);
    }
    for id in &brief.catalog.props {
        text.push(id.clone());
        if let Some(def) = catalog.props.get(id) {
            text.push(def.label.clone());
        }
    }
    text.iter().flat_map(|t| words_of(t)).collect()
}

// ------------------------------------------------------------------ validación de la dirección

#[derive(Default, Debug)]
pub struct DirectionReport {
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
}

impl DirectionReport {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

pub(crate) fn issue(code: &str, path: &str, message: String, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message,
        hint: Some(hint.into()),
        fix: None,
    }
}

pub(crate) fn numbers_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    out
}

const BIG_WORDS: &[&str] = &[
    "enorme",
    "enormes",
    "gigante",
    "gigantes",
    "gigantesco",
    "gigantesca",
    "inmenso",
    "inmensa",
    "colosal",
    "grande",
    "grandes",
    "descomunal",
];
const SMALL_WORDS: &[&str] = &[
    "pequeno",
    "pequena",
    "pequenos",
    "pequenas",
    "diminuto",
    "diminuta",
    "minusculo",
    "minuscula",
    "chiquito",
    "chiquita",
    "minimo",
    "minima",
];

fn without_determiners(words: &[String]) -> &[String] {
    let start = words
        .iter()
        .position(|word| !crate::species::is_determiner(&fold(word)))
        .unwrap_or(0);
    &words[start..]
}

// Aceptar una tilde o un artículo omitidos solo si la identidad sigue siendo inequívoca.
fn unique_name<'a>(label: &str, names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let key = label.trim().to_lowercase();
    let mut candidate = None;
    let mut ambiguous = false;
    for name in names {
        let actual = name.trim().to_lowercase();
        if actual == key {
            return Some(name);
        }
        if same_name(label, name) {
            ambiguous |= candidate.is_some();
            candidate = Some(name);
        }
    }
    candidate.filter(|_| !ambiguous)
}

pub(crate) fn resolve_who<'a>(brief: &'a SceneBrief, who: &str) -> Option<&'a str> {
    let key = who.trim().to_lowercase();
    brief
        .cast
        .iter()
        .find(|c| c.name.trim().to_lowercase() == key || c.symbol_id == key)
        .map(|c| c.symbol_id.as_str())
        .or_else(|| {
            let name = unique_name(who, brief.cast.iter().map(|c| c.name.as_str()))?;
            brief
                .cast
                .iter()
                .find(|c| c.name == name)
                .map(|c| c.symbol_id.as_str())
        })
        .or_else(|| {
            brief
                .cast
                .is_empty()
                .then(|| brief.catalog.symbols.iter().find(|s| **s == key))
                .flatten()
                .map(String::as_str)
        })
}

/// Una figura episódica puede ocupar un símbolo libre cuando su rol está en la voz.
pub fn directed_symbol<'a>(brief: &'a SceneBrief, figure: &DirectedFigure) -> Option<&'a str> {
    if let Some(role) = &figure.role {
        // Un personaje conocido conserva su símbolo, aunque venga como rol.
        if let Some(name) = unique_name(role, brief.cast.iter().map(|c| c.name.as_str())) {
            return resolve_who(brief, name);
        }
        if literal_prop(brief, role) || offscreen(brief, role) {
            return None;
        }
        let role = words_of(role);
        let role = without_determiners(&role);
        let narration = words_of(&brief.beat.narration);
        let key = figure.who.trim().to_lowercase();
        if !(1..=4).contains(&role.len())
            || !role
                .iter()
                .any(|word| word.chars().filter(|ch| ch.is_alphabetic()).count() >= 2)
            || !narration.windows(role.len()).any(|p| p == role)
            || brief.cast.iter().any(|c| c.symbol_id == key)
        {
            return None;
        }
        return brief
            .catalog
            .symbols
            .iter()
            .find(|s| **s == key)
            .map(String::as_str);
    }
    resolve_who(brief, &figure.who)
}

fn literal_prop(brief: &SceneBrief, label: &str) -> bool {
    // Un ser nombrado en la voz es un actor, aunque exista un icono con su nombre. «Un robot
    // de cocina» sigue siendo un objeto.
    if name_key(label)
        .split(' ')
        .next()
        .and_then(crate::species::species_word)
        .is_some()
    {
        let voice: Vec<_> = words_of(&brief.beat.narration)
            .iter()
            .map(|word| fold(word))
            .collect();
        if !is_object(&voice) {
            return false;
        }
    }
    let resolved = crate::fidelity::resolve_element(label, brief);
    resolved.kind.as_deref() == Some("prop")
        && (resolved.via.as_deref() == Some("catalog") || resolved.score == Some(100))
        && !matches!(
            resolved.id.as_deref(),
            Some("ic-man" | "ic-woman" | "ic-user" | "ic-users" | "ic-friends" | "ic-child")
        )
}

fn offscreen(brief: &SceneBrief, label: &str) -> bool {
    brief
        .offscreen_cast
        .iter()
        .any(|name| same_name(name, label))
}

fn bind_local_roles(brief: &SceneBrief, direction: &mut SceneDirection) {
    let Some(action) = &direction.visual_action else {
        return;
    };
    // Una cosa sola no lleva reparto, aunque el director ofrezca un símbolo humano.
    let narration = brief.beat.narration.as_str();
    let cues = Cues::new(
        brief
            .cast
            .iter()
            .filter(|c| c.name != c.symbol_id)
            .map(|c| (c.name.as_str(), c.anchor.as_str())),
        &[],
        &[narration],
        &action.verb,
    );
    if lead_with(narration, &cues) != Lead::Person
        && classify(narration, &action.subject, action.subject_kind) == Protagonist::Thing
    {
        direction.cast.clear();
        return;
    }
    let mut occupied: BTreeSet<&str> = brief.cast.iter().map(|c| c.symbol_id.as_str()).collect();
    occupied.extend(
        direction
            .cast
            .iter()
            .filter_map(|f| directed_symbol(brief, f)),
    );
    let narration = words_of(&brief.beat.narration);
    direction.cast.retain_mut(|figure| {
        if directed_symbol(brief, figure).is_some() {
            return true;
        }
        let label = figure.role.as_deref().unwrap_or(&figure.who).trim();
        if literal_prop(brief, label)
            || offscreen(brief, label)
            || is_thing_character(&brief.beat.narration, label, "")
        {
            return false;
        }
        let words = words_of(label);
        let words = without_determiners(&words);
        if !(1..=4).contains(&words.len())
            || !words
                .iter()
                .any(|word| word.chars().filter(|ch| ch.is_alphabetic()).count() >= 2)
            || !narration.windows(words.len()).any(|p| p == words)
        {
            return false;
        }
        let Some(symbol) = brief
            .catalog
            .symbols
            .iter()
            .find(|id| !occupied.contains(id.as_str()))
        else {
            return false;
        };
        occupied.insert(symbol);
        figure.role = Some(label.into());
        figure.who.clone_from(symbol);
        true
    });
}

pub(crate) fn resolve_prop(brief: &SceneBrief, name: &str) -> Option<String> {
    let key = name.trim().to_lowercase();
    let catalog = AssetCatalog::embedded();
    catalog
        .resolve_ref(&key)
        .and_then(|dom| dom.strip_prefix("p-").map(str::to_string))
        .or_else(|| {
            // La etiqueta visible del símbolo (ALARMA, PELIGRO...) también lo nombra.
            catalog
                .props
                .iter()
                .find(|(_, def)| def.label.to_lowercase() == key)
                .map(|(id, _)| id.clone())
        })
        .filter(|id| brief.catalog.props.contains(id))
}

/// Valida la dirección contra el brief (esquema, catálogo, título, reparto y narración).
pub fn validate_direction(brief: &SceneBrief, d: &SceneDirection) -> DirectionReport {
    let mut r = DirectionReport::default();
    let l = &brief.catalog.limits;

    for (path, text, max) in [
        ("/action", &d.action, 160),
        ("/focal_point", &d.focal_point, 160),
        ("/composition", &d.composition, 160),
    ] {
        if text.chars().count() > max || !text.chars().any(char::is_alphanumeric) {
            r.errors.push(issue(
                "direction_text",
                path,
                format!("{path} debe ser una frase breve y concreta (hasta {max} caracteres)"),
                "escribe una sola frase concreta",
            ));
        }
    }
    for (path, text, max) in [("/emphasis", &d.emphasis, 160), ("/mood", &d.mood, 160)] {
        if let Some(text) = text
            && (text.chars().count() > max || !text.chars().any(char::is_alphanumeric))
        {
            r.errors.push(issue(
                "direction_text",
                path,
                format!("{path} debe ser una frase breve (hasta {max} caracteres)"),
                "acórtala o déjala en null",
            ));
        }
    }

    // ---- reparto
    if d.cast.len() > l.max_cast {
        r.errors.push(issue(
            "too_many_cast",
            "/cast",
            format!(
                "hay {} personajes y el máximo es {}",
                d.cast.len(),
                l.max_cast
            ),
            "deja el protagonista y, como mucho, uno secundario",
        ));
    }
    let mut shown = BTreeSet::new();
    for (i, figure) in d.cast.iter().enumerate() {
        if figure.intent.chars().count() > 100 || figure.intent.trim().is_empty() {
            r.errors.push(issue(
                "direction_text",
                &format!("/cast/{i}/intent"),
                "intent debe describir pose y expresión en una frase corta".into(),
                "ejemplo: «de frente, sorprendida»",
            ));
        }
        match directed_symbol(brief, figure) {
            Some(symbol) => {
                if !shown.insert(symbol.to_string()) {
                    r.errors.push(issue(
                        "duplicate_character",
                        &format!("/cast/{i}/who"),
                        format!("«{}» aparece dos veces", figure.who),
                        "cada personaje aparece una vez",
                    ));
                }
            }
            None => r.errors.push(issue(
                "unknown_character",
                &format!("/cast/{i}/who"),
                format!("«{}» no está en el reparto de este beat", figure.who),
                &format!(
                    "usa un ancla de referencia o un símbolo libre con role literal de la narración. Referencias: {}",
                    if brief.cast.is_empty() {
                        brief.catalog.symbols.join(", ")
                    } else {
                        brief
                            .cast
                            .iter()
                            .map(|c| c.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                ),
            )),
        }
    }
    for c in brief.cast.iter().take(l.max_cast) {
        if d.visual_action.is_some() {
            break;
        }
        let listed = d
            .cast
            .iter()
            .any(|f| resolve_who(brief, &f.who) == Some(c.symbol_id.as_str()));
        if !listed {
            r.errors.push(issue(
                "cast_missing",
                "/cast",
                format!(
                    "el beat declara a «{}» y la dirección no lo muestra",
                    c.name
                ),
                "incluye a los personajes declarados del beat",
            ));
        }
    }

    // ---- props
    if d.props.len() > l.max_props {
        r.errors.push(issue(
            "too_many_props",
            "/props",
            format!("hay {} props y el máximo es {}", d.props.len(), l.max_props),
            "deja los props que cuentan la acción",
        ));
    }
    let mut listed_props = BTreeSet::new();
    for (i, prop) in d.props.iter().enumerate() {
        match resolve_prop(brief, prop) {
            Some(id) => {
                listed_props.insert(id);
            }
            None => r.errors.push(issue(
                "unknown_prop",
                &format!("/props/{i}"),
                format!("«{prop}» no existe en el catálogo de props"),
                &format!("usa solo estos ids: {}", brief.catalog.props.join(", ")),
            )),
        }
    }

    let story_words: BTreeSet<String> =
        words_of(&format!("{} {}", brief.beat.narration, brief.beat.concept))
            .iter()
            .map(|w| stem(&fold(w)))
            .collect();
    let accessories: BTreeSet<&str> = brief
        .cast
        .iter()
        .flat_map(|c| c.accessories.iter().map(String::as_str))
        .collect();
    for (i, prop) in d.props.iter().enumerate() {
        if let Some(id) = resolve_prop(brief, prop) {
            let def = AssetCatalog::embedded().props.get(&id);
            let names = std::iter::once(id.clone())
                .chain(def.map(|p| p.label.to_lowercase()))
                .chain(def.into_iter().flat_map(|p| p.aliases.clone()));
            let mentioned = names
                .into_iter()
                .any(|n| story_words.contains(&stem(&fold(&n))));
            if !mentioned && !accessories.contains(id.as_str()) {
                r.errors.push(issue(
                    "prop_not_in_narration",
                    &format!("/props/{i}"),
                    format!(
                        "el prop «{id}» no aparece en la narración ni en los accesorios del reparto"
                    ),
                    "muestra solo objetos que la narración nombra; props [] si ninguno",
                ));
            }
        }
    }

    // ---- personajes y props nombrados en los textos
    let narration_words: BTreeSet<String> =
        words_of(&format!("{} {}", brief.beat.narration, brief.beat.concept))
            .iter()
            .map(|w| fold(w))
            .collect();
    let catalog = AssetCatalog::embedded();
    // Con acción visual, `action`, `focal_point` y `composition` los deriva Rust: se comprueba el
    // sujeto del modelo y no el texto derivado.
    let derived = d.visual_action.is_some();
    let subject = d.visual_action.as_ref().map(|v| v.subject.clone());
    let named: Vec<(&str, String)> = [
        ("/action", (!derived).then_some(&d.action)),
        ("/focal_point", (!derived).then_some(&d.focal_point)),
        ("/composition", (!derived).then_some(&d.composition)),
        ("/visual_action/subject", subject.as_ref()),
        ("/emphasis", d.emphasis.as_ref()),
        ("/mood", d.mood.as_ref()),
        ("/title", d.title.as_ref()),
    ]
    .into_iter()
    .filter_map(|(p, t)| Some((p, t?.clone())))
    .collect();
    let present: BTreeSet<&str> = brief.cast.iter().map(|c| c.symbol_id.as_str()).collect();
    let present_names: BTreeSet<String> = brief
        .cast
        .iter()
        .flat_map(|c| words_of(&c.name).into_iter().map(|w| fold(&w)))
        .collect();
    for (path, text) in &named {
        for word in words_of(text) {
            let key = fold(&word);
            let key = key.strip_suffix('s').unwrap_or(&key).to_string();
            if catalog.cast.contains_key(&key)
                && !present.contains(key.as_str())
                && !present_names.contains(&key)
                && !narration_words.contains(&key)
                && !shown.contains(&key)
            {
                r.errors.push(issue(
                    "unknown_character",
                    path,
                    format!("se nombra a «{word}», que no está en el reparto del beat"),
                    "nombra solo a los personajes del reparto del beat",
                ));
            }
            if let Some(id) = resolve_prop(brief, &key)
                && !listed_props.contains(&id)
            {
                r.warnings.push(issue(
                    "prop_not_listed",
                    path,
                    format!("se nombra «{word}» pero el prop «{id}» no está en props"),
                    "añádelo a props o quítalo del texto",
                ));
            }
        }
    }

    // ---- acción visual (v10)
    if let Some(va) = &d.visual_action {
        r.errors.extend(crate::fidelity::validate_action(va));
    }

    // ---- título
    match &d.title {
        None => r.errors.push(issue(
            "title_missing",
            "/title",
            "falta el título propuesto".into(),
            "título de 3 a 5 palabras en mayúsculas",
        )),
        Some(title) => validate_title(brief, title, &mut r),
    }

    // ---- dato destacado
    let narration_numbers = numbers_in(&brief.beat.narration);
    match &d.data_point {
        Some(data) => {
            let norm = |t: &str| fold(&words_of(t).join(" "));
            if !norm(&brief.beat.narration).contains(&norm(data)) {
                r.errors.push(issue(
                    "data_point_not_in_narration",
                    "/data_point",
                    format!("«{data}» no aparece en la narración"),
                    "copia el dato tal cual está en la narración o déjalo en null",
                ));
            } else if let Some(title) = &d.title {
                let digits = numbers_in(data);
                if !digits.is_empty() && !digits.iter().all(|n| numbers_in(title).contains(n)) {
                    r.errors.push(issue(
                        "data_not_in_title",
                        "/title",
                        format!("el título no incluye la cifra «{data}»"),
                        "incluye la cifra en el título para que se vea",
                    ));
                }
            }
        }
        None if !narration_numbers.is_empty() => r.warnings.push(issue(
            "data_point_missing",
            "/data_point",
            "la narración contiene una cifra y la dirección no la destaca".into(),
            "copia el dato en data_point",
        )),
        None => {}
    }

    // ---- tamaños frente a la narración
    let all_words: BTreeSet<String> = words_of(&brief.beat.narration)
        .iter()
        .map(|w| fold(w))
        .collect();
    let magnitude = BIG_WORDS
        .iter()
        .chain(SMALL_WORDS)
        .any(|w| all_words.contains(*w));
    if magnitude && d.cast.len() >= 2 {
        let has = |size| d.cast.iter().any(|f| f.size == size);
        if !(has(FigureSize::Large) && has(FigureSize::Small)) {
            r.errors.push(issue(
                "size_contrast_missing",
                "/cast",
                "la narración compara tamaños y el reparto no tiene un large y un small".into(),
                "pon large al grande y small al pequeño (nunca medium)",
            ));
        }
    }
    r
}

fn validate_title(brief: &SceneBrief, title: &str, r: &mut DirectionReport) {
    let l = &brief.catalog.limits;
    let words = words_of(title);
    if words.is_empty() {
        r.errors.push(issue(
            "title_missing",
            "/title",
            "el título está vacío".into(),
            "título de 3 a 5 palabras en mayúsculas",
        ));
        return;
    }
    if words.len() > l.title_max_words || title.chars().count() > l.title_max_chars {
        r.errors.push(issue(
            "title_too_long",
            "/title",
            format!(
                "el título tiene {} palabras y {} caracteres (máx. {} y {})",
                words.len(),
                title.chars().count(),
                l.title_max_words,
                l.title_max_chars
            ),
            "acórtalo a 3-5 palabras sin perder la idea",
        ));
    }
    let vocabulary = brief_vocabulary(brief);
    let folded: BTreeMap<String, &String> = vocabulary.iter().map(|w| (fold(w), w)).collect();
    let common = common_words();
    for word in &words {
        if word.chars().any(|c| c.is_ascii_digit()) || word.chars().count() <= 2 {
            continue;
        }
        let key = fold(word);
        let variants = |set: &dyn Fn(&str) -> bool| {
            let stem = key
                .strip_suffix("es")
                .or(key.strip_suffix('s'))
                .unwrap_or(&key);
            let swapped = |s: &str| {
                let mut chars: Vec<char> = s.chars().collect();
                match chars.last_mut() {
                    Some(c @ 'o') => *c = 'a',
                    Some(c @ 'a') => *c = 'o',
                    _ => {}
                }
                chars.into_iter().collect::<String>()
            };
            // Persona del verbo: «prepara» y «preparan» son la misma palabra (no una errata).
            let plural = format!("{key}n");
            let singular = key.strip_suffix('n').unwrap_or(&key).to_string();
            [
                key.clone(),
                stem.to_string(),
                swapped(&key),
                swapped(stem),
                plural,
                singular,
            ]
            .iter()
            .any(|v| set(v))
        };
        if vocabulary.contains(word) {
            continue;
        }
        if let Some(known) = folded.get(&key) {
            if has_accent(known) && !has_accent(word) {
                let mut err = issue(
                    "title_accent",
                    "/title",
                    format!("«{word}» lleva tilde o eñe: «{known}»"),
                    &format!("escribe «{}»", known.to_uppercase()),
                );
                err.fix = Some(json!({"from": word.to_uppercase(), "to": known.to_uppercase()}));
                r.errors.push(err);
            }
            continue;
        }
        if variants(&|v| common.contains(v) || folded.contains_key(v)) {
            continue;
        }
        if key.chars().count() >= 4 {
            let limit = if key.chars().count() >= 8 { 2 } else { 1 };
            let nearest = folded
                .iter()
                .map(|(k, original)| (distance(&key, k), *original))
                .chain(common.iter().map(|k| (distance(&key, k), k)))
                .filter(|(dist, _)| *dist >= 1 && *dist <= limit)
                .min_by_key(|(dist, w)| (*dist, w.len()));
            if let Some((dist, suggestion)) = nearest {
                let mut found = issue(
                    "title_unknown_word",
                    "/title",
                    format!("«{}» no es una palabra reconocida", word.to_uppercase()),
                    &format!(
                        "¿quisiste escribir «{}»? Revisa la ortografía",
                        suggestion.to_uppercase()
                    ),
                );
                if dist == 1 {
                    // Una errata a una letra de una palabra conocida: Rust la corrige sin otra llamada.
                    found.fix = Some(json!({
                        "path": "/title",
                        "from": word.to_uppercase(),
                        "to": suggestion.to_uppercase()
                    }));
                }
                r.errors.push(found);
            }
        }
    }
    // Concordancia básica: «N de cada M» pide el verbo en plural.
    if let Some(i) = words
        .windows(3)
        .position(|w| w[0] == "de" && w[1] == "cada")
        && let Some(verb) = words.get(i + 3)
    {
        let plural = format!("{verb}n");
        if (verb.ends_with('a') || verb.ends_with('e')) && vocabulary.contains(&plural) {
            r.errors.push(issue(
                "title_agreement",
                "/title",
                format!(
                    "«… de cada …» lleva el verbo en plural, no «{}»",
                    verb.to_uppercase()
                ),
                &format!("escribe «{}»", plural.to_uppercase()),
            ));
        }
    }
}

const PROP_CODES: &[&str] = &["unknown_prop", "too_many_props", "prop_not_in_narration"];

/// Parsea y valida la respuesta del director: objeto JSON con la dirección (sin claves extra).
pub fn parse_direction(
    raw: &Value,
    brief: &SceneBrief,
) -> Result<SceneDirection, Vec<ValidationIssue>> {
    let mut direction = read_direction(raw)?;
    let report = validate_direction(brief, &direction);
    if report.ok() {
        finish(&mut direction, brief);
        Ok(direction)
    } else {
        Err(report.errors)
    }
}

/// Igual que `parse_direction`, pero los props inválidos (fuera de catálogo, de más o que la
/// narración no nombra) se podan en lugar de pedir otra llamada: son decoración que el modelo
/// añade con facilidad y que Rust corrige sin ambigüedad. Devuelve también lo podado.
pub fn parse_direction_pruning_props(
    raw: &Value,
    brief: &SceneBrief,
) -> Result<(SceneDirection, Vec<String>), Vec<ValidationIssue>> {
    let mut direction = read_direction(raw)?;
    bind_local_roles(brief, &mut direction);
    shorten_local_title(brief, &mut direction);
    let mut dropped = Vec::new();
    fix_title_typos(&mut direction, brief);
    let report = validate_direction(brief, &direction);
    if !report.ok()
        && report
            .errors
            .iter()
            .all(|e| PROP_CODES.contains(&e.code.as_str()))
    {
        let mut kept = Vec::new();
        for prop in std::mem::take(&mut direction.props) {
            let ok = resolve_prop(brief, &prop).is_some_and(|id| {
                let mut probe = direction.clone();
                probe.props = vec![id.clone()];
                !kept.contains(&id)
                    && kept.len() < brief.catalog.limits.max_props
                    && validate_direction(brief, &probe).ok()
            });
            match (ok, resolve_prop(brief, &prop)) {
                (true, Some(id)) => kept.push(id),
                _ => dropped.push(prop),
            }
        }
        direction.props = kept;
    }
    let report = validate_direction(brief, &direction);
    if report.ok() {
        if direction.visual_action.is_some() {
            ground_narrative_title(&mut direction, brief);
        }
        finish(&mut direction, brief);
        Ok((direction, dropped))
    } else {
        Err(report.errors)
    }
}

fn shorten_local_title(brief: &SceneBrief, direction: &mut SceneDirection) {
    let Some(title) = direction.title.as_mut() else {
        return;
    };
    let limits = &brief.catalog.limits;
    if words_of(title).len() <= limits.title_max_words
        && title.chars().count() <= limits.title_max_chars
        && !title.split_whitespace().last().is_some_and(is_dangling)
    {
        return;
    }
    let mut shorter = close_title(title, limits.title_max_words, |t| {
        t.chars().count() <= limits.title_max_chars
    });
    if shorter.starts_with('¿')
        && !shorter.ends_with('?')
        && shorter.chars().count() < limits.title_max_chars
    {
        shorter.push('?');
    }
    if !shorter.is_empty() {
        *title = shorter;
    }
}

/// Un rótulo muy alejado de la voz cede a una frase corta del momento.
fn ground_narrative_title(direction: &mut SceneDirection, brief: &SceneBrief) {
    let Some(title) = direction.title.as_deref() else {
        return;
    };
    let spoken: BTreeSet<_> = words_of(&brief.beat.narration)
        .iter()
        .map(|word| fold(word))
        .collect();
    let new_words = words_of(title)
        .iter()
        .map(|word| fold(word))
        .filter(|word| word.chars().count() >= 4 && !spoken.contains(word))
        .count();
    if new_words < 2 || direction.data_point.is_some() {
        return;
    }
    let Some(clause) = brief
        .beat
        .narration
        .split(['.', ',', ';', '…', '!', '?'])
        .next()
        .filter(|clause| (3..=7).contains(&clause.split_whitespace().count()))
    else {
        return;
    };
    let clause = clause.trim();
    let mut replacement = clause.to_uppercase();
    if replacement.starts_with('¿') {
        replacement.push('?');
    }
    let mut report = DirectionReport::default();
    validate_title(brief, &replacement, &mut report);
    if report.ok() {
        direction.title = Some(replacement);
    }
}

/// Aplica correcciones inequívocas del título antes de volver a validar la dirección.
fn fix_title_typos(direction: &mut SceneDirection, brief: &SceneBrief) -> Vec<(String, String)> {
    let report = validate_direction(brief, direction);
    let mut applied = Vec::new();
    if let Some(title) = direction.title.as_mut() {
        for e in report
            .errors
            .iter()
            .filter(|e| matches!(e.code.as_str(), "title_accent" | "title_unknown_word"))
        {
            let (Some(from), Some(to)) = (
                e.fix.as_ref().and_then(|f| f["from"].as_str()),
                e.fix.as_ref().and_then(|f| f["to"].as_str()),
            ) else {
                continue;
            };
            let words: Vec<String> = title
                .split(' ')
                .map(|w| {
                    if w.trim_matches(|c: char| !c.is_alphanumeric()) == from {
                        w.replace(from, to)
                    } else {
                        w.to_string()
                    }
                })
                .collect();
            *title = words.join(" ");
            applied.push((from.to_string(), to.to_string()));
        }
    }
    applied
}

fn read_direction(raw: &Value) -> Result<SceneDirection, Vec<ValidationIssue>> {
    let mut raw = raw.clone();
    crate::fidelity::fill_derived_fields(&mut raw);
    let mut direction: SceneDirection = serde_json::from_value(raw).map_err(|e| {
        vec![issue(
            "direction_schema",
            "",
            format!("la dirección no cumple el esquema: {e}"),
            "responde solo con el objeto JSON de la dirección, con las claves indicadas",
        )]
    })?;
    direction.brief_hash = None;
    if let Some(title) = direction.title.take() {
        direction.title = Some(title.trim().to_uppercase()).filter(|t| !t.is_empty());
    }
    if let Some(va) = direction.visual_action.as_mut() {
        // El modelo no decide si la acción viene de él o del usuario, ni la resolución.
        va.source = ferimenty_domain::ActionSource::Model;
        va.resolved.clear();
        va.prompt = None;
        for entry in &mut va.must_show {
            let (label, pin) = crate::fidelity::split_pin(entry);
            if pin.is_some_and(|pin| pin != "dibujo") {
                *entry = label.to_string();
            }
        }
        crate::fidelity::clamp_action(va);
    }
    Ok(direction)
}

/// Deja la dirección en su forma canónica: ids de props del catálogo y el hash del brief.
pub(crate) fn finish(direction: &mut SceneDirection, brief: &SceneBrief) {
    direction.props = direction
        .props
        .iter()
        .filter_map(|p| resolve_prop(brief, p))
        .collect();
    direction.brief_hash = Some(brief.hash.clone());
    if let Some(va) = direction.visual_action.as_mut() {
        crate::fidelity::finish_action(va, brief);
    }
}

// ------------------------------------------------------------------ coherencia de la etapa 2

fn size_target(size: FigureSize) -> f32 {
    match size {
        FigureSize::Small => 0.6,
        FigureSize::Medium => 0.8,
        FigureSize::Large => 1.0,
    }
}

/// Comprueba que la spec implementa la dirección: reparto, props y relación de tamaños.
pub fn check_spec_against_direction(
    brief: &SceneBrief,
    direction: &SceneDirection,
    spec: &SceneSpec,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    for figure in &direction.cast {
        let Some(symbol) = directed_symbol(brief, figure) else {
            continue;
        };
        if !spec.cast.iter().any(|c| c.id == symbol) {
            out.push(issue(
                "direction_cast_missing",
                "/cast",
                format!(
                    "la dirección muestra a «{}» y la spec no lo incluye",
                    figure.who
                ),
                &format!("agrega un cast con id «{symbol}»"),
            ));
        }
    }
    for prop in &direction.props {
        if let Some(id) = resolve_prop(brief, prop)
            && !spec.props.iter().any(|p| p.id == id)
        {
            out.push(issue(
                "direction_prop_missing",
                "/props",
                format!("la dirección muestra el prop «{id}» y la spec no lo incluye"),
                &format!("agrega props con id «{id}» en un slot libre"),
            ));
        }
    }
    let mut used: BTreeSet<&str> = BTreeSet::new();
    for slot in spec
        .cast
        .iter()
        .map(|c| c.slot.as_str())
        .chain(spec.props.iter().map(|p| p.slot.as_str()))
    {
        if !used.insert(slot) {
            out.push(issue(
                "slot_collision",
                "/props",
                format!("el slot «{slot}» lo usan dos elementos y se superponen"),
                "cada slot una sola vez entre personajes y props",
            ));
            break;
        }
    }
    let sized: Vec<(usize, FigureSize)> = direction
        .cast
        .iter()
        .filter_map(|f| {
            let symbol = directed_symbol(brief, f)?;
            Some((spec.cast.iter().position(|c| c.id == symbol)?, f.size))
        })
        .collect();
    if let [(ia, sa), (ib, sb)] = sized[..] {
        let (a, b) = (spec.cast[ia].scale, spec.cast[ib].scale);
        let want = size_target(sa) - size_target(sb);
        if want.abs() >= 0.3 && (a - b) * want.signum() < 0.3 - 1e-3 {
            let small = if want > 0.0 { ib } else { ia };
            let mut item = issue(
                "size_mismatch",
                &format!("/cast/{small}/scale"),
                format!(
                    "la dirección pide un personaje grande y otro pequeño, pero scale vale {a} y {b}"
                ),
                "el grande scale 1.0 (o 1.2) y el pequeño 0.6",
            );
            item.fix = Some(json!({"path": format!("/cast/{small}/scale"), "value": 0.6}));
            out.push(item);
        }
    }
    out
}

/// Deja en la spec solo los props que la dirección eligió (decoración añadida por la etapa 2 se poda).
pub fn prune_props_not_in_direction(
    spec: &mut Value,
    brief: &SceneBrief,
    direction: &SceneDirection,
) {
    let mut wanted: BTreeSet<String> = direction
        .props
        .iter()
        .filter_map(|p| resolve_prop(brief, p))
        .collect();
    // contrato v13: los símbolos de la biblioteca que resolvió la acción visual también son de la dirección
    if let Some(va) = &direction.visual_action {
        wanted.extend(
            va.resolved
                .iter()
                .filter(|r| r.kind.as_deref() == Some("prop"))
                .filter_map(|r| r.id.clone()),
        );
    }
    if let Some(props) = spec["props"].as_array_mut() {
        props.retain(|p| p["id"].as_str().is_some_and(|id| wanted.contains(id)));
    }
}

/// Mueve a un slot libre del catálogo los props que se superponen con otro elemento. Los modelos de
/// 4B repiten el mismo casillero de la cuadrícula y no lo corrigen al pedírselo.
pub fn resolve_slot_collisions(spec: &mut Value, brief: &SceneBrief) {
    let Some(template) = spec["template"]
        .as_str()
        .and_then(|id| brief.catalog.templates.iter().find(|t| t.id == id))
    else {
        return;
    };
    let mut used: BTreeSet<String> = spec["cast"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["slot"].as_str().map(str::to_string))
        .collect();
    let Some(props) = spec["props"].as_array_mut() else {
        return;
    };
    for prop in props {
        let slot = prop["slot"].as_str().unwrap_or_default().to_string();
        if used.contains(&slot)
            && let Some(free) = template.prop_slots.iter().find(|s| !used.contains(*s))
        {
            prop["slot"] = json!(free);
        }
        if let Some(slot) = prop["slot"].as_str() {
            used.insert(slot.to_string());
        }
    }
}

/// Impone a la spec el título de la dirección (lo decide la etapa 1, con su ortografía revisada).
pub fn impose_direction_title(spec: &mut Value, direction: &SceneDirection) {
    let Some(title) = &direction.title else {
        return;
    };
    spec["title"]["text"] = json!(title);
    let accent = direction
        .data_point
        .as_deref()
        .and_then(|d| numbers_in(d).into_iter().next())
        .filter(|n| words_of(title).contains(n));
    spec["title"]["accent_word"] = accent.map_or(Value::Null, |a| json!(a.to_uppercase()));
}

/// Longitud máxima de la indicación libre del usuario.
pub const USER_NOTE_MAX_CHARS: usize = 400;

/// Normaliza una dirección escrita por el usuario (contrato v9) y la valida con las mismas reglas que
/// la del director. Nunca falla: los hallazgos vuelven como avisos para que no bloqueen la edición
/// manual. El título pasa a mayúsculas, los props que el catálogo reconoce se reducen a su id y la
/// dirección queda atada al brief vigente.
pub fn normalize_user_direction(
    brief: &SceneBrief,
    mut direction: SceneDirection,
) -> (SceneDirection, Vec<ValidationIssue>) {
    let clean = |t: &mut String| *t = t.trim().to_string();
    clean(&mut direction.action);
    clean(&mut direction.focal_point);
    clean(&mut direction.composition);
    direction.title = direction
        .title
        .take()
        .map(|t| t.trim().to_uppercase())
        .filter(|t| !t.is_empty());
    direction.user_note = direction
        .user_note
        .take()
        .map(|n| {
            n.trim()
                .chars()
                .take(USER_NOTE_MAX_CHARS)
                .collect::<String>()
        })
        .filter(|n| !n.is_empty());
    for text in [
        &mut direction.emphasis,
        &mut direction.mood,
        &mut direction.data_point,
    ] {
        *text = text
            .take()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
    }
    direction.props = direction
        .props
        .iter()
        .map(|p| resolve_prop(brief, p).unwrap_or_else(|| p.trim().to_string()))
        .filter(|p| !p.is_empty())
        .collect();
    if let Some(va) = direction.visual_action.as_mut() {
        // El prompt editado como una línea reemplaza los campos y marca la acción como del usuario.
        if let Some(text) = va.prompt.take().filter(|t| !t.trim().is_empty()) {
            let same = crate::fidelity::action_prompt(va).trim() == text.trim();
            if !same {
                *va = crate::fidelity::parse_action_prompt(&text);
                direction.action = crate::fidelity::action_prompt(va);
                if direction.focal_point.trim().is_empty() {
                    direction.focal_point = va.must_show.first().cloned().unwrap_or_default();
                }
            }
        }
        crate::fidelity::finish_action(va, brief);
    }
    let report = validate_direction(brief, &direction);
    direction.brief_hash = Some(brief.hash.clone());
    let warnings = report.errors.into_iter().chain(report.warnings).collect();
    (direction, warnings)
}

/// Figura de ejemplo para pruebas y documentación.
pub fn figure(who: &str, intent: &str, size: FigureSize) -> DirectedFigure {
    DirectedFigure {
        who: who.into(),
        role: None,
        outfit: None,
        intent: intent.into(),
        size,
    }
}
