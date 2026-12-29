//! Objetos ilustrados (Fluent Emoji Flat, MIT; `assets/library/FLUENT-LICENSE`): qué dibujo pide una
//! frase y qué color, cantidad y tamaño le pone. Todo es determinista: la frase se lee por su núcleo,
//! sin inventar coincidencias. Ante una palabra ambigua sin pista no se dibuja nada.

use crate::brief::{fold, stem, words_of};
use crate::{ASSETS, asset_str};
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

/// Dónde se apoya un objeto.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Support {
    Suelo,
    Mesa,
    Agua,
    Cuelga,
    Flota,
    Vuela,
}

impl Support {
    /// Lo que descansa sobre algo comparte la línea de suelo del plano.
    pub fn grounded(self) -> bool {
        matches!(self, Self::Suelo | Self::Mesa | Self::Agua)
    }
}

#[derive(Deserialize, Debug)]
pub struct Tint {
    pub principal: String,
    pub colores: Vec<String>,
}

/// Ficha de un dibujo (`fe-fichas.json`).
#[derive(Deserialize, Debug)]
pub struct Sheet {
    pub id: String,
    pub es: Vec<String>,
    #[serde(default)]
    pub es_ambiguas: Vec<String>,
    /// Glosas ambiguas en las que este dibujo es el sentido más común (español de México).
    #[serde(default)]
    pub es_defecto: Vec<String>,
    #[serde(default)]
    pub en: Vec<String>,
    pub categoria: String,
    pub apoyo: Support,
    pub alto_m: f32,
    pub ancho_sobre_alto: f32,
    /// `frente`, `izquierda` o `derecha`.
    pub mira: String,
    #[serde(default)]
    pub solo_cabeza: bool,
    #[serde(default)]
    pub texto_o_emblema: bool,
    #[serde(default)]
    pub tinte: Option<Tint>,
    /// Figura completa de alguien con oficio: es una persona y no lleva otra encima.
    #[serde(default)]
    pub persona: bool,
    /// Fondo del catálogo donde esto se encuentra sin duda.
    #[serde(default)]
    pub lugar_natural: Option<String>,
    /// Por dónde se toma, en fracción de su caja; sin dato no es de mano.
    #[serde(default)]
    pub agarre: Option<Grip>,
    /// Lo que llena un recipiente (monedas, agua, dulces).
    #[serde(default)]
    pub contenido: bool,
    /// Grupo de variantes de un mismo objeto («puerta», «foco»): mismo lienzo, tamaño y apoyo.
    #[serde(default)]
    pub estado_de: Option<String>,
    /// Nombre de la variante dentro de su grupo («abierta», «apagado», «rojo»).
    #[serde(default)]
    pub estado: Option<String>,
    /// Lo que una persona tiene en la mano o a los pies y se puede separar de ella.
    #[serde(default)]
    pub lleva: Vec<Held>,
    /// Objeto suelto de `lleva`: se pide por id, ninguna palabra lo dibuja.
    #[serde(default)]
    pub pieza: bool,
}

/// Un objeto separable de una persona.
#[derive(Deserialize, Debug)]
pub struct Held {
    /// Id de la ficha y del símbolo del objeto suelto.
    pub id: String,
    /// Id del grupo que lo dibuja dentro del símbolo de la persona.
    pub grupo: String,
    /// Variable CSS que, puesta en `none` sobre el `<use>` de la persona, lo oculta.
    pub variable: String,
    /// Dónde está dentro de la persona, en fracción de la caja de esta.
    pub caja: Frame,
    /// Por dónde se toma, en fracción de la caja del objeto suelto.
    pub agarre: Grip,
}

#[derive(Deserialize, Debug, Clone, Copy)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

#[derive(Deserialize, Debug, Clone, Copy)]
pub struct Grip {
    pub x: f32,
    pub y: f32,
}

#[derive(Deserialize)]
struct Sheets {
    dibujos: Vec<Sheet>,
}

/// Un juego de dibujos: sus fichas y su sprite.
struct Pack {
    prefix: &'static str,
    sheets: &'static str,
    sprite: &'static str,
}

/// En orden de preferencia para la misma palabra y sentido: los dibujos del proyecto antes que los
/// de Fluent. Una versión ampliada de un juego solo cambia sus dos archivos.
const PACKS: [Pack; 2] = [
    Pack {
        prefix: "fm-",
        sheets: "library/fm-fichas.json",
        sprite: "library/fm-sprite.svg",
    },
    Pack {
        prefix: "fe-",
        sheets: "library/fe-fichas.json",
        sprite: "library/fe-sprite.svg",
    },
];

/// Preferencia del juego al que pertenece un id (mayor gana).
fn pack_rank(id: &str) -> usize {
    PACKS
        .iter()
        .position(|p| id.starts_with(p.prefix))
        .map_or(0, |i| PACKS.len() - i)
}

pub fn sheets() -> &'static BTreeMap<String, Sheet> {
    static SHEETS: OnceLock<BTreeMap<String, Sheet>> = OnceLock::new();
    SHEETS.get_or_init(|| {
        PACKS
            .iter()
            .flat_map(|pack| {
                let raw = asset_str(pack.sheets).unwrap_or("{\"dibujos\":[]}");
                let sheets: Sheets = serde_json::from_str(raw).expect(pack.sheets);
                sheets.dibujos
            })
            .map(|s| (s.id.clone(), s))
            .collect()
    })
}

/// `plain_words` de una glosa de ficha, calculado una sola vez: se consultan miles por cada frase.
fn gloss_words(gloss: &str) -> Cow<'static, [String]> {
    static WORDS: OnceLock<HashMap<&'static str, Vec<String>>> = OnceLock::new();
    let words = WORDS.get_or_init(|| {
        sheets()
            .values()
            .flat_map(|s| s.es.iter().chain(&s.en))
            .map(|g| (g.as_str(), plain_words(g)))
            .collect()
    });
    match words.get(gloss) {
        Some(cached) => Cow::Borrowed(cached.as_slice()),
        None => Cow::Owned(plain_words(gloss)),
    }
}

pub fn sheet(id: &str) -> Option<&'static Sheet> {
    sheets().get(id)
}

/// El id es de un dibujo ilustrado de algún juego.
pub fn is_drawn(id: &str) -> bool {
    sheet(id).is_some()
}

/// Seres de cuento que son un dibujo completo: no llevan figura humana, cara ni ropa del reparto.
const CREATURES: [&str; 12] = [
    "fm-sirena",
    "fm-hada",
    "fm-centauro",
    "fm-pegaso",
    "fm-unicornio-entero",
    "fm-ogro",
    "fm-monstruo",
    "fm-yeti",
    "fm-fantasma",
    "fm-extraterrestre",
    "fm-robot",
    "fe-dragon",
];

/// ¿El id es el de una de esas criaturas?
pub fn is_creature(id: &str) -> bool {
    CREATURES.contains(&id) || sheet(id).is_some_and(|s| s.persona)
}

/// «Dos globos verdes y uno amarillo»: un grupo por color, cada uno con su cantidad. Vacío si la
/// frase no separa al menos dos colores del mismo objeto.
pub fn groups(text: &str, glosses: &[String]) -> Vec<(u8, &'static str)> {
    let glosses: Vec<_> = glosses.iter().map(|g| gloss_words(g)).collect();
    for sentence in text.split(['.', ';', ':', '!', '?']) {
        let mut out: Vec<(u8, &'static str)> = Vec::new();
        let mut open = false;
        let segments = sentence.replace(',', " y ");
        for segment in plain_words(&segments).split(|w| w == "y" || w == "and") {
            let named = (0..segment.len())
                .find_map(|i| glosses.iter().find(|g| gloss_at(segment, i, g).is_some()));
            let one = |w: &str| matches!(w, "un" | "uno" | "una" | "otro" | "otra" | "one");
            // «Uno rojo», «y otro de color rojo», «uno de ellos es rojo»: el nombre va callado y
            // lo que siga (verbo, lugar) no cuenta.
            let elided = segment
                .iter()
                .take_while(|w| {
                    one(w)
                        || determiner(w)
                        || number_word(w).is_some()
                        || color_word(w).is_some()
                        || matches!(
                            w.as_str(),
                            "mas" | "solo" | "de" | "ellos" | "ellas" | "color" | "es" | "era"
                        )
                })
                .count();
            let elided = &segment[..elided];
            let counted = elided.iter().any(|w| one(w) || number_word(w).is_some());
            let color = if named.is_some() {
                segment.iter().find_map(|w| color_word(w))
            } else {
                elided.iter().find_map(|w| color_word(w))
            };
            open = named.is_some() || open && counted && color.is_some();
            let Some(color) = color.filter(|_| open) else {
                continue;
            };
            let count = segment
                .iter()
                .find_map(|w| number_word(w))
                .unwrap_or_else(|| {
                    let plural = !segment.iter().any(|w| one(w)) && color_is_plural(segment);
                    if plural { 3 } else { 1 }
                });
            match out.iter_mut().find(|(_, c)| *c == color) {
                Some(group) => group.0 = group.0.max(count),
                None => out.push((count, color)),
            }
        }
        if out.len() > 1 {
            return out;
        }
    }
    Vec::new()
}

fn color_is_plural(words: &[String]) -> bool {
    words
        .iter()
        .any(|w| color_word(w).is_some() && w.ends_with('s') && w != "gris")
}

/// Rasgos que piden a una persona concreta y no la figura genérica de su oficio.
const TRAITS: &[&str] = &[
    "nino", "nina", "pelo", "cabello", "ojo", "barba", "bigote", "alto", "alta", "bajito",
    "bajita", "viste", "vestia", "lleva", "gafa", "lente", "anciano", "anciana", "joven",
];

/// La figura de oficio que nombra la frase. Con nombre propio o rasgos pedidos se usa la persona
/// de siempre.
fn profession(text: &str) -> Option<&'static str> {
    let named = text.split(['.', ';', ':', '!', '?']).any(|sentence| {
        sentence
            .split_whitespace()
            .skip(1)
            .any(|w| w.chars().next().is_some_and(char::is_uppercase))
    });
    let words = plain_words(text);
    if named || words.iter().any(|w| TRAITS.contains(&w.as_str())) {
        return None;
    }
    let found = (0..words.len()).find_map(|at| {
        // «Disfraz de pirata» o «como un rey» no son alguien.
        let mut start = at;
        while start > 0 && determiner(&words[start - 1]) {
            start -= 1;
        }
        if start > 0 && matches!(words[start - 1].as_str(), "de" | "del" | "como" | "sin") {
            return None;
        }
        // El nombre de varias palabras manda: «jugador de fútbol americano», «cajero automático».
        if let Some((_, id)) = compound_at(&words, at) {
            return sheet(id).is_some_and(|s| s.persona).then_some(id);
        }
        sheets()
            .values()
            .filter(|s| s.persona)
            .find(|s| {
                s.es.iter()
                    .any(|gloss| gloss_at(&words, at, &gloss_words(gloss)).is_some())
            })
            .map(|s| s.id.as_str())
    });
    found.map(|id| gendered(id, text))
}

/// La criatura que nombra la frase. «Cola de sirena», «como un ogro» o la sirena que suena no son
/// un ser de la historia.
pub fn creature(text: &str) -> Option<&'static str> {
    let words = plain_words(text);
    let alarm = words.iter().any(|w| {
        matches!(
            w.as_str(),
            "suena"
                | "sono"
                | "sonar"
                | "ambulancia"
                | "patrulla"
                | "bombero"
                | "alarma"
                | "policia"
        )
    });
    for at in 0..words.len() {
        let mut start = at;
        while start > 0 && (determiner(&words[start - 1]) || leading_adjective(&words[start - 1])) {
            start -= 1;
        }
        if start > 0 && matches!(words[start - 1].as_str(), "de" | "del" | "como" | "sin") {
            continue;
        }
        for id in CREATURES {
            let named = sheet(id).is_some_and(|s| {
                s.es.iter()
                    .any(|gloss| gloss_at(&words, at, &gloss_words(gloss)).is_some())
            });
            if named && !(alarm && id == "fm-sirena") {
                return Some(id);
            }
        }
    }
    profession(text)
}

/// Apoyo para un icono sin ficha que comparte plano con dibujos que sí la tienen: en el suelo.
pub fn plain_sheet() -> &'static Sheet {
    static PLAIN: OnceLock<Sheet> = OnceLock::new();
    PLAIN.get_or_init(|| Sheet {
        id: String::new(),
        es: Vec::new(),
        es_ambiguas: Vec::new(),
        es_defecto: Vec::new(),
        en: Vec::new(),
        categoria: String::new(),
        apoyo: Support::Suelo,
        alto_m: 0.15,
        ancho_sobre_alto: 1.0,
        mira: "frente".into(),
        solo_cabeza: false,
        texto_o_emblema: false,
        tinte: None,
        persona: false,
        lugar_natural: None,
        agarre: None,
        contenido: false,
        estado_de: None,
        estado: None,
        lleva: Vec::new(),
        pieza: false,
    })
}

/// `<symbol id="p-…">` de cada dibujo. Los que admiten tinte llevan sus colores como variables
/// (`--fe-c0`, `--fe-c1`…) con el color natural por omisión.
pub(crate) fn symbols() -> &'static BTreeMap<String, String> {
    static SYMBOLS: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    SYMBOLS.get_or_init(|| {
        let mut out = BTreeMap::new();
        for pack in &PACKS {
            let Some(sprite) = ASSETS.get_file(pack.sprite).and_then(|f| f.contents_utf8()) else {
                continue;
            };
            let mut rest = sprite;
            while let Some(start) = rest.find("<symbol ") {
                let Some(length) = rest[start..].find("</symbol>") else {
                    break;
                };
                let end = start + length + "</symbol>".len();
                let block = &rest[start..end];
                rest = &rest[end..];
                let Some(id) = block
                    .split("id=\"")
                    .nth(1)
                    .and_then(|s| s.split('"').next())
                else {
                    continue;
                };
                let Some(sheet) = sheets().get(id) else {
                    continue;
                };
                let mut symbol =
                    block.replacen(&format!("id=\"{id}\""), &format!("id=\"p-{id}\""), 1);
                for (k, color) in sheet
                    .tinte
                    .iter()
                    .flat_map(|t| t.colores.iter().enumerate())
                {
                    for attribute in ["fill", "stroke", "stop-color"] {
                        symbol = symbol.replace(
                            &format!(" {attribute}=\"{color}\""),
                            &format!(" {attribute}=\"var(--fe-c{k},{color})\""),
                        );
                    }
                }
                out.insert(id.to_string(), symbol);
            }
        }
        out
    })
}

fn rgb(hex: &str) -> Option<[f32; 3]> {
    let hex = hex
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.is_ascii())?;
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(f32::from);
    Some([part(0)?, part(2)?, part(4)?])
}

/// Declaraciones CSS que repintan un dibujo con `target` conservando sombras y luces: cada tono
/// guarda su claridad respecto del principal. `None` si el dibujo no admite tinte.
pub fn tint_style(id: &str, target: &str) -> Option<String> {
    let tint = sheet(id)?.tinte.as_ref()?;
    let target = rgb(target)?;
    let light = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let base = light(rgb(&tint.principal)?).max(1.0);
    let mut style = String::new();
    for (k, color) in tint.colores.iter().enumerate() {
        let ratio = light(rgb(color)?) / base;
        let shade = target.map(|channel| {
            if ratio <= 1.0 {
                channel * ratio
            } else {
                channel + (255.0 - channel) * (ratio - 1.0).min(0.85)
            }
            .clamp(0.0, 255.0) as u8
        });
        style.push_str(&format!(
            "--fe-c{k}:#{:02x}{:02x}{:02x};",
            shade[0], shade[1], shade[2]
        ));
    }
    Some(style)
}

// ------------------------------------------------------------------ estados, objetos en la mano y personas

/// Las variantes del grupo de `id`, como `(estado, id)`. Vacío si no tiene estados.
pub fn state_variants(id: &str) -> Vec<(&'static str, &'static str)> {
    let Some(group) = sheet(id).and_then(|s| s.estado_de.as_deref()) else {
        return Vec::new();
    };
    sheets()
        .values()
        .filter(|s| s.estado_de.as_deref() == Some(group))
        .filter_map(|s| Some((s.estado.as_deref()?, s.id.as_str())))
        .collect()
}

/// El dibujo del mismo grupo que `id` en ese estado.
pub fn state_variant(id: &str, state: &str) -> Option<&'static str> {
    state_variants(id)
        .into_iter()
        .find(|(name, _)| *name == state)
        .map(|(_, id)| id)
}

/// Lo que un estado significa, sin género: «abierta» y «abierto» son lo mismo.
fn state_kind(state: &str) -> &'static str {
    const KINDS: &[(&str, &str)] = &[
        ("abiert", "abierto"),
        ("cerrad", "cerrado"),
        ("llen", "lleno"),
        ("con-", "lleno"),
        ("vaci", "vacio"),
        ("rot", "roto"),
        ("prendid", "prendido"),
        ("apagad", "apagado"),
        ("rojo", "rojo"),
        ("amarillo", "amarillo"),
        ("verde", "verde"),
    ];
    KINDS
        .iter()
        .find(|(start, _)| state.starts_with(start))
        .map_or("", |(_, kind)| *kind)
}

/// El estado que dice una palabra (ya sin tildes).
fn said_state(word: &str) -> Option<&'static str> {
    Some(match word {
        "abierta" | "abierto" | "abre" | "abren" | "abrió" | "abrieron" | "abriendo" | "abrir" => {
            "abierto"
        }
        "cerrada" | "cerrado" | "cierra" | "cierran" | "cerró" | "cerraron" | "cerrando"
        | "cerrar" => "cerrado",
        "llena" | "lleno" | "llenas" | "llenos" => "lleno",
        "vacia" | "vacio" | "vacias" | "vacios" | "vaciaron" => "vacio",
        "roto" | "rota" | "rompe" | "rompió" | "rompieron" | "quebrado" | "quebró" => "roto",
        "prendido" | "prendida" | "prende" | "prenden" | "prendió" | "encendido" | "encendida"
        | "enciende" | "encienden" | "encendió" => "prendido",
        "apagado" | "apagada" | "apaga" | "apagan" | "apagó" | "apagaron" | "fundido" => "apagado",
        "rojo" | "roja" => "rojo",
        "amarillo" | "amarilla" | "ambar" => "amarillo",
        "verde" => "verde",
        _ => return None,
    })
}

/// Las variantes de `id` que el texto va pidiendo, en orden («estaba cerrada y se abrió»). Solo
/// miran las oraciones que nombran el objeto, si alguna lo hace.
pub fn states_in_text(id: &str, text: &str) -> Vec<&'static str> {
    let variants = state_variants(id);
    if variants.is_empty() {
        return Vec::new();
    }
    let glosses: Vec<String> = variants
        .iter()
        .filter_map(|(_, id)| sheet(id))
        .flat_map(|s| s.es.iter().cloned())
        .collect();
    let sentences: Vec<&str> = text.split(['.', ';', '!', '?']).collect();
    let naming: Vec<&str> = sentences
        .iter()
        .copied()
        .filter(|s| mentions(s, &glosses))
        .collect();
    let mut out: Vec<&'static str> = Vec::new();
    for sentence in if naming.is_empty() { sentences } else { naming } {
        let words = plain_words(sentence);
        for (i, word) in words.iter().enumerate() {
            let denied = words[i.saturating_sub(2)..i]
                .iter()
                .any(|w| w == "no" || w == "sin");
            let Some(kind) = said_state(word).filter(|_| !denied) else {
                continue;
            };
            let found = variants
                .iter()
                .find(|(state, _)| state_kind(state) == kind)
                // Una caja llena o vacía se ve abierta.
                .or_else(|| {
                    variants.iter().find(|(state, _)| {
                        matches!(kind, "lleno" | "vacio") && state_kind(state) == "abierto"
                    })
                });
            if let Some(&(_, id)) = found
                && out.last() != Some(&id)
            {
                out.push(id);
            }
        }
    }
    out
}

/// La variante de `id` en la que el texto deja el objeto; el mismo `id` si no dice ninguna o no
/// tiene estados.
pub fn state_from_text<'a>(id: &'a str, text: &str) -> &'a str {
    states_in_text(id, text).last().copied().unwrap_or(id)
}

/// La variante de un recipiente que deja ver lo que lleva dentro.
pub fn receiving(id: &str) -> &str {
    match sheet(id).and_then(|s| s.estado_de.as_deref()) {
        Some("caja") => state_variant(id, "abierta").unwrap_or(id),
        _ => id,
    }
}

/// Lo separable de una persona: cada objeto con su sitio y su punto de agarre.
pub fn held_items(id: &str) -> &'static [Held] {
    sheet(id).map(|s| s.lleva.as_slice()).unwrap_or_default()
}

/// Declaraciones CSS para el `<use>` de una persona que ya soltó lo que llevaba.
pub fn hide_held_style(id: &str) -> String {
    held_items(id)
        .iter()
        .map(|h| format!("{}:none;", h.variable))
        .collect()
}

/// Declaraciones CSS que cambian el tono de piel de una persona dibujada. En pieles oscuras añade
/// el blanco de los ojos y aclara la boca para que la cara se siga leyendo.
pub fn skin_style(hex: &str) -> Option<String> {
    let skin = rgb(hex)?;
    let shade = |f: f32| {
        let [r, g, b] = skin.map(|c| (c * f).clamp(0.0, 255.0) as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    let dark = 0.299 * skin[0] + 0.587 * skin[1] + 0.114 * skin[2] < 115.0;
    let mouth = if dark {
        "#e59a84".to_string()
    } else {
        shade(0.62)
    };
    let mut style = format!("--piel:{hex};--piel-d:{};--piel-boca:{mouth};", shade(0.85));
    if dark {
        style.push_str("--piel-ojo:#ffffff;");
    }
    Some(style)
}

/// La versión femenina o masculina de una persona según el sustantivo («cajera») o el artículo
/// («la futbolista»). El mismo `id` si el texto no lo decide o el dibujo no tiene pareja.
pub fn gendered<'a>(id: &'a str, text: &str) -> &'a str {
    let Some(base) = id
        .strip_suffix("-mujer")
        .or_else(|| id.strip_suffix("-hombre"))
    else {
        return id;
    };
    let (Some(female), Some(male)) = (
        sheet(&format!("{base}-mujer")),
        sheet(&format!("{base}-hombre")),
    ) else {
        return id;
    };
    let words = plain_words(text);
    for at in 0..words.len() {
        let length = |s: &Sheet| {
            s.es.iter()
                .map(|g| gloss_words(g))
                .filter(|g| gloss_at(&words, at, g).is_some())
                .map(|g| g.len())
                .max()
                .unwrap_or(0)
        };
        let (f, m) = (length(female), length(male));
        if f == 0 && m == 0 {
            continue;
        }
        if f > m {
            return female.id.as_str();
        }
        if m > f {
            return male.id.as_str();
        }
        // Nombre de género común: decide el artículo o la palabra de al lado.
        let mut start = at;
        while start > 0 && leading_adjective(&words[start - 1]) {
            start -= 1;
        }
        let article = start.checked_sub(1).map_or("", |i| words[i].as_str());
        let after = words.get(at + f).map_or("", String::as_str);
        let near = [article, after].map(fold);
        let says = |list: &[&str]| near.iter().any(|w| list.contains(&w.as_str()));
        if says(&[
            "la", "las", "una", "unas", "esta", "esa", "mujer", "chica", "senora",
        ]) {
            return female.id.as_str();
        }
        if says(&[
            "el", "los", "un", "unos", "este", "ese", "al", "del", "hombre", "chico", "senor",
        ]) {
            return male.id.as_str();
        }
    }
    id
}

// ------------------------------------------------------------------ lectura de la frase

/// Color real de cada nombre, igual en todos los estilos: no depende de la paleta.
pub fn color_hex(token: &str) -> Option<&'static str> {
    Some(match token {
        "rojo" => "#d62f3c",
        "azul" => "#3f7fd8",
        "celeste" => "#8fd0f2",
        "verde" => "#4fa83d",
        "amarillo" => "#ffd23f",
        "naranja" => "#f28c3d",
        "rosa" => "#f07ca6",
        "blanco" => "#f4f2ec",
        "carbon" => "#34353b",
        "gris" => "#9da3ae",
        "cafe" => "#8b5a36",
        "morado" => "#8a4fbf",
        "dorado" => "#e0ae2b",
        _ => return None,
    })
}

/// Nombre de color que dice un adjetivo.
pub fn color_word(word: &str) -> Option<&'static str> {
    Some(match fold(word).as_str() {
        "rojo" | "roja" | "rojos" | "rojas" | "red" => "rojo",
        "azul" | "azules" | "blue" => "azul",
        "celeste" | "celestes" => "celeste",
        "verde" | "verdes" | "green" => "verde",
        "amarillo" | "amarilla" | "amarillos" | "amarillas" | "yellow" => "amarillo",
        "naranja" | "naranjas" | "anaranjado" | "anaranjada" | "orange" => "naranja",
        "rosa" | "rosado" | "rosada" | "pink" => "rosa",
        "blanco" | "blanca" | "blancos" | "blancas" | "white" => "blanco",
        "negro" | "negra" | "negros" | "negras" | "black" => "carbon",
        "gris" | "grises" | "gray" | "grey" => "gris",
        "marron" | "marrones" | "cafe" | "brown" => "cafe",
        "morado" | "morada" | "morados" | "moradas" | "violeta" | "purpura" | "purple" => "morado",
        "dorado" | "dorada" | "dorados" | "doradas" | "golden" | "gold" => "dorado",
        _ => return None,
    })
}

fn number_word(word: &str) -> Option<u8> {
    let n = match word {
        "dos" | "two" | "ambos" | "ambas" => 2,
        "tres" | "three" | "varios" | "varias" | "muchos" | "muchas" | "several" | "many" => 3,
        "cuatro" | "four" => 4,
        "cinco" | "five" => 5,
        _ => word.parse::<u32>().ok().filter(|n| *n > 1)?.min(5) as u8,
    };
    Some(n)
}

/// El color que la frase da a una de esas superficies («suelo rojo», «cielo de color verde»).
pub fn surface_color(text: &str, surfaces: &[&str]) -> Option<&'static str> {
    let words = plain_words(text);
    (0..words.len()).find_map(|i| {
        surfaces.contains(&words[i].as_str()).then(|| {
            words[i + 1..]
                .iter()
                .take(3)
                .take_while(|w| !determiner(w))
                .find_map(|w| color_word(w))
        })?
    })
}

/// Lo que desprende algo: sale junto a quien lo produce.
pub fn is_emission(id: &str) -> bool {
    sheet(id).is_some_and(|s| {
        s.es.iter()
            .any(|g| matches!(g.as_str(), "humo" | "polvo" | "chispas" | "vapor"))
    })
}

/// «big» o «small» cuando la frase exagera el tamaño.
pub fn size_word(phrase: &str) -> Option<&'static str> {
    let text = fold(&phrase.to_lowercase());
    if text.contains("tan grande") || text.contains("so big") {
        return Some("big");
    }
    words_of(&text).iter().find_map(|word| {
        let word = word.trim_end_matches('s');
        match word {
            "enorme" | "gigante" | "gigantesco" | "gigantesca" | "inmenso" | "inmensa" | "huge"
            | "giant" | "enormou" => Some("big"),
            "diminuto" | "diminuta" | "minusculo" | "minuscula" | "tiny" => Some("small"),
            _ => None,
        }
    })
}

fn determiner(word: &str) -> bool {
    matches!(
        word,
        "el" | "la"
            | "los"
            | "las"
            | "lo"
            | "un"
            | "una"
            | "unos"
            | "unas"
            | "su"
            | "sus"
            | "mi"
            | "mis"
            | "tu"
            | "tus"
            | "este"
            | "esta"
            | "estos"
            | "estas"
            | "ese"
            | "esa"
            | "esos"
            | "esas"
            | "the"
            | "a"
            | "an"
            | "some"
            | "its"
            | "his"
            | "her"
            | "their"
    )
}

/// Adjetivos que en español van delante del núcleo.
fn leading_adjective(word: &str) -> bool {
    matches!(
        word,
        "gran"
            | "grande"
            | "pequeno"
            | "pequena"
            | "viejo"
            | "vieja"
            | "nuevo"
            | "nueva"
            | "enorme"
            | "gigante"
            | "diminuto"
            | "diminuta"
            | "primer"
            | "primera"
            | "ultimo"
            | "ultima"
    )
}

/// Sin tildes, salvo la de una vocal final, que distingue palabras («papá» no es «papa»).
pub(crate) fn plain_word(word: &str) -> String {
    let single = word.strip_suffix('s').unwrap_or(word);
    match single.chars().last() {
        Some(last @ ('á' | 'é' | 'í' | 'ó' | 'ú')) => format!(
            "{}{last}{}",
            fold(&single[..single.len() - last.len_utf8()]),
            &word[single.len()..]
        ),
        _ => fold(word),
    }
}

/// Palabras de la frase normalizadas; el guion separa como un espacio.
pub(crate) fn plain_words(text: &str) -> Vec<String> {
    words_of(&text.to_lowercase().replace("wi-fi", "wifi"))
        .iter()
        .map(|w| plain_word(w))
        .collect()
}

/// Posición del núcleo de una frase en español: tras determinantes, cantidades y adjetivos antepuestos.
pub(crate) fn head_index(words: &[String]) -> usize {
    words
        .iter()
        .position(|w| !determiner(w) && !leading_adjective(w) && number_word(w).is_none())
        .unwrap_or(0)
}

/// Formas con las que una palabra puede figurar en una glosa: ella, su singular y, si es un
/// diminutivo, la palabra de la que sale.
fn forms(word: &str) -> Vec<String> {
    let mut out = vec![word.to_string(), stem(word)];
    if let Some(base) = word.strip_suffix("ces") {
        out.push(format!("{base}z"));
    }
    let single = word.strip_suffix('s').unwrap_or(word);
    for suffix in ["ecito", "ecita", "cito", "cita"] {
        if let Some(base) = single.strip_suffix(suffix).filter(|b| b.len() >= 3) {
            out.push(base.to_string());
            out.push(format!("{base}e"));
        }
    }
    for suffix in ["ito", "ita", "illo", "illa"] {
        let Some(base) = single.strip_suffix(suffix).filter(|b| b.len() >= 3) else {
            continue;
        };
        // barquito → barco, amiguito → amigo.
        let base = base
            .strip_suffix("qu")
            .map(|b| format!("{b}c"))
            .or_else(|| base.strip_suffix("gu").map(|b| format!("{b}g")))
            .unwrap_or_else(|| base.to_string());
        for end in ["o", "a", ""] {
            out.push(format!("{base}{end}"));
        }
    }
    out
}

/// La glosa coincide con las palabras desde `at`. Devuelve cuántas transformaciones hicieron falta
/// (0 = literal), para preferir la palabra dicha a su diminutivo.
fn gloss_at(words: &[String], at: usize, gloss: &[String]) -> Option<usize> {
    if gloss.is_empty() || at + gloss.len() > words.len() {
        return None;
    }
    let mut cost = 0;
    for (word, said) in words[at..].iter().zip(gloss) {
        // Ni el singular ni el diminutivo cambian la primera letra: así casi todas las glosas se
        // descartan sin construir formas (esta función es el grueso de la búsqueda de dibujos).
        if word.as_bytes().first() != said.as_bytes().first() {
            return None;
        }
        let part = stem(said);
        // Con la misma raíz gana la glosa escrita igual: «libro» no es «libros».
        cost += 2 * forms(word)
            .iter()
            .position(|form| *form == *part || stem(form) == part)?
            + usize::from(word != said);
    }
    Some(cost)
}

fn looks_english(words: &[String]) -> bool {
    let count = |list: &[&str]| words.iter().filter(|w| list.contains(&w.as_str())).count();
    count(&[
        "the", "and", "is", "are", "of", "with", "his", "her", "was", "to",
    ]) > count(&[
        "el", "la", "los", "las", "de", "que", "y", "un", "una", "con",
    ])
}

/// Qué objeto ilustrado pide una frase.
#[derive(Debug, PartialEq, Eq)]
pub enum Match {
    Found(&'static str),
    /// La palabra nombra varias cosas (o una que también significa otra) y nada la decide.
    Ambiguous,
    None,
}

/// Busca el dibujo del núcleo de `phrase`. `context` (la narración) solo sirve para decidir palabras
/// ambiguas y el idioma.
pub fn find(phrase: &str, context: &str) -> Match {
    let words = plain_words(phrase);
    if words.is_empty() {
        return Match::None;
    }
    let head = head_index(&words);
    // «sobre la mesa» sitúa; no pide un sobre.
    if words[head] == "sobre" && words.get(head + 1).is_some_and(|w| determiner(w)) {
        return Match::None;
    }
    if color_only(context, &fold(&words[head])) {
        return Match::None;
    }
    let around = plain_words(context);
    let mut found = best(
        &words,
        &around,
        |words, gloss, _| gloss_at(words, head, gloss),
        false,
    );
    if found == Match::None {
        let english_context = looks_english(&around);
        // En inglés el núcleo cierra el grupo nominal.
        let end = words
            .iter()
            .position(|w| matches!(w.as_str(), "of" | "with" | "on" | "in" | "at"))
            .unwrap_or(words.len());
        let end = words[..end]
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, w)| w.ends_with("ing"))
            .map_or(end, |(i, _)| i);
        found = best(
            &words,
            &around,
            |words, gloss, _| {
                let start = end.checked_sub(gloss.len())?;
                // Fuera de un texto en inglés, el resto de la frase debe quedar explicado.
                let explained = words[..start]
                    .iter()
                    .all(|w| determiner(w) || color_word(w).is_some() || number_word(w).is_some());
                (english_context || explained).then(|| gloss_at(words, start, gloss))?
            },
            true,
        );
    }
    match found {
        Match::Found(id) => Match::Found(state_from_text(gendered(id, phrase), phrase)),
        other => other,
    }
}

fn best(
    words: &[String],
    around: &[String],
    at: impl Fn(&[String], &[String], &Sheet) -> Option<usize>,
    english: bool,
) -> Match {
    // (largo, pista en la frase, juego, cuerpo entero, palabra literal, glosa principal)
    type Rank = (usize, bool, usize, bool, std::cmp::Reverse<usize>, bool);
    let mut chosen: Option<(Rank, &'static str)> = None;
    let mut ambiguous = 0;
    for (id, sheet) in sheets() {
        if sheet.pieza {
            continue;
        }
        let glosses = if english { &sheet.en } else { &sheet.es };
        for (order, gloss) in glosses.iter().enumerate() {
            let parts = gloss_words(gloss);
            let Some(cost) = at(words, &parts, sheet) else {
                continue;
            };
            // Un emblema o un rótulo solo sale si se pide exactamente.
            if sheet.texto_o_emblema && parts.len() + head_index(words) < words.len() {
                continue;
            }
            let unsure = !english && sheet.es_ambiguas.contains(gloss);
            let clued = unsure && has_clue(sheet, gloss, words, around);
            // Sin pista manda el sentido más común; si no lo hay, no se dibuja.
            if unsure && !clued && !sheet.es_defecto.contains(gloss) {
                ambiguous = ambiguous.max(parts.len());
                continue;
            }
            let rank = (
                parts.len(),
                clued,
                pack_rank(id),
                !sheet.solo_cabeza,
                std::cmp::Reverse(cost),
                order == 0,
            );
            if chosen.is_none_or(|(current, _)| rank > current) {
                chosen = Some((rank, id.as_str()));
            }
        }
    }
    match chosen {
        Some((rank, id)) if rank.0 >= ambiguous => Match::Found(id),
        _ if ambiguous > 0 => Match::Ambiguous,
        _ => Match::None,
    }
}

/// Otra palabra de la frase o de la narración que pertenece a esta ficha y no a la palabra ambigua.
fn has_clue(sheet: &Sheet, gloss: &str, words: &[String], around: &[String]) -> bool {
    let own = gloss_words(gloss);
    let category = stem(&fold(&sheet.categoria));
    sheet
        .es
        .iter()
        .chain(&sheet.en)
        .flat_map(|g| gloss_words(g).into_owned())
        .chain(std::iter::once(category))
        .filter(|clue| clue.len() > 3 && !own.contains(clue))
        .any(|clue| {
            words
                .iter()
                .chain(around)
                .any(|word| stem(word) == stem(&clue))
        })
}

/// El nombre de varias palabras que empieza en `at` («camión de basura») y cuántas ocupa: sus
/// partes no piden dibujos aparte.
pub(crate) fn compound_at(words: &[String], at: usize) -> Option<(usize, &'static str)> {
    let plain: Vec<String> = words.iter().map(|w| plain_word(w)).collect();
    sheets()
        .iter()
        .filter(|(_, sheet)| !sheet.texto_o_emblema && !sheet.pieza)
        .flat_map(|(id, sheet)| {
            sheet
                .es
                .iter()
                .map(move |gloss| (gloss_words(gloss), id.as_str()))
        })
        .filter(|(parts, _)| parts.len() > 1 && gloss_at(&plain, at, parts).is_some())
        .max_by_key(|(parts, id)| (parts.len(), pack_rank(id)))
        .map(|(parts, id)| (parts.len(), id))
}

/// «Rueda por el suelo» es algo que pasa; «una rueda», una cosa.
pub(crate) fn used_as_verb(words: &[String], at: usize) -> bool {
    ferimenty_domain::Movement::from_text(&words[at]).is_some()
        && at.checked_sub(1).is_none_or(|i| {
            let before = words[i].as_str();
            !(determiner(before)
                || number_word(before).is_some()
                || matches!(before, "de" | "del" | "con" | "y"))
        })
}

/// El sitio que el conjunto del texto deja claro por lo que nombra («un astronauta y su nave»):
/// el que más cosas señalan; con empate, ninguno.
pub fn natural_place(texts: &[&str]) -> Option<&'static str> {
    let mut seen: Vec<&str> = Vec::new();
    let mut votes: BTreeMap<&'static str, usize> = BTreeMap::new();
    for text in texts {
        let words = plain_words(text);
        for at in 0..words.len() {
            if after_without(&words, at) || used_as_verb(&words, at) {
                continue;
            }
            let found = match compound_at(&words, at) {
                Some((_, id)) => id,
                None => match find(&words[at], text) {
                    Match::Found(id) => id,
                    _ => continue,
                },
            };
            if seen.contains(&found) {
                continue;
            }
            seen.push(found);
            if let Some(place) = sheet(found).and_then(|s| s.lugar_natural.as_deref()) {
                *votes.entry(place).or_default() += 1;
            }
        }
    }
    let most = votes.values().copied().max()?;
    let mut best = votes.iter().filter(|(_, n)| **n == most);
    let (place, _) = best.next()?;
    best.next().is_none().then_some(*place)
}

/// Cosas que se llenan; el contenido del plano va dentro.
const CONTAINERS: &str = "cofre canasta cesta frasco olla caja bolsa saco barril cubeta balde \
    jarra tarro vaso taza bol cuenco alcancia";

/// ¿Este dibujo es un recipiente que puede llevar algo dentro?
pub fn is_container(id: &str) -> bool {
    sheet(id).is_some_and(|s| {
        let named = s.es.iter().any(|g| {
            let gloss = fold(g);
            CONTAINERS.split_whitespace().any(|c| c == gloss)
        });
        // Las variantes de un recipiente lo son aunque su glosa diga el estado («caja abierta»).
        let variant = matches!(s.estado_de.as_deref(), Some("caja" | "cubeta" | "vaso"))
            && s.estado.as_deref() != Some("roto");
        !s.contenido && (named || variant)
    })
}

/// El dibujo de contenido que nombra una palabra («lleno de agua», «lleno de oro»).
pub fn content_of(word: &str) -> Option<&'static str> {
    let said = [word.to_string()];
    sheets()
        .iter()
        .filter(|(_, s)| s.contenido)
        .find(|(_, s)| {
            s.es.iter()
                .any(|g| gloss_at(&said, 0, &gloss_words(g)).is_some())
        })
        .map(|(id, _)| id.as_str())
}

/// Color, cantidad y tamaño que la frase o la narración dan al objeto que nombran esas glosas.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Attributes {
    pub mentioned: bool,
    pub color: Option<&'static str>,
    pub count: Option<u8>,
    /// La cantidad se dijo con un número; un plural suelto no lo es.
    pub stated: bool,
    pub size: Option<&'static str>,
}

/// ¿El texto dice alguna glosa entera? «arena» no dice «reloj de arena», y «sobre la mesa» no
/// dice «sobre».
pub fn mentions(text: &str, glosses: &[String]) -> bool {
    text.split(['.', ',', ';', ':', '!', '?']).any(|clause| {
        let words = plain_words(clause);
        (0..words.len()).any(|i| {
            !(words[i] == "sobre" && words.get(i + 1).is_some_and(|w| determiner(w)))
                && !after_without(&words, i)
                && !color_only(text, &fold(&words[i]))
                && glosses
                    .iter()
                    .any(|g| gloss_at(&words, i, &gloss_words(g)).is_some())
        })
    })
}

/// «sin zapatos», «sin un techo»: lo que sigue a «sin» no está.
fn after_without(words: &[String], at: usize) -> bool {
    at >= 1 && words[at - 1] == "sin"
        || at >= 2 && words[at - 2] == "sin" && determiner(&words[at - 1])
}

/// Palabras que nombran a la vez un color y una cosa.
const COLOR_THINGS: &[&str] = &[
    "naranja", "rosa", "violeta", "turquesa", "cafe", "oro", "plata",
];

/// La palabra solo aparece como color («de color naranja», «rojo, rosa y azul»).
fn color_only(text: &str, noun: &str) -> bool {
    if !COLOR_THINGS.contains(&noun) {
        return false;
    }
    let mut seen = false;
    for sentence in text.split(['.', ';', ':', '!', '?']) {
        let words: Vec<String> = plain_words(sentence).iter().map(|w| fold(w)).collect();
        let word = |i: usize| words.get(i).map_or("", String::as_str);
        let color = |w: &str| color_word(w).is_some() || COLOR_THINGS.contains(&w);
        let and = |w: &str| matches!(w, "y" | "o");
        for i in (0..words.len()).filter(|&i| word(i) == noun) {
            seen = true;
            let prev = if i == 0 { "" } else { word(i - 1) };
            let listed_before = i >= 2 && and(prev) && color(word(i - 2));
            let as_color = if determiner(prev) || number_word(prev).is_some() {
                i >= 3 && and(word(i - 2)) && color(word(i - 3))
            } else if i >= 2 && prev == "de" && word(i - 2).starts_with("llen") {
                false
            } else {
                matches!(prev, "color" | "de" | "en" | "a" | "al" | "del")
                    || color(prev)
                    || listed_before
                    || color(word(i + 1))
                    || and(word(i + 1)) && color(word(i + 2))
            };
            if !as_color {
                return false;
            }
        }
    }
    seen
}

/// ¿El texto dice que falta?
pub fn denied(text: &str, glosses: &[String]) -> bool {
    text.split(['.', ',', ';', ':', '!', '?']).any(|clause| {
        let words = plain_words(clause);
        (0..words.len()).any(|i| {
            after_without(&words, i)
                && glosses
                    .iter()
                    .any(|g| gloss_at(&words, i, &gloss_words(g)).is_some())
        })
    })
}

/// El sustantivo principal de una frase.
pub fn head_noun(phrase: &str) -> Option<String> {
    let words = plain_words(phrase);
    words.get(head_index(&words)).cloned()
}

/// Recupera un término que llegó dañado (guion que la voz no tiene, otro alfabeto, un final que no
/// son letras) contra las palabras que sí se dijeron: solo si un prefijo de cuatro letras o más
/// señala una única. Una palabra bien escrita se queda como está, tenga dibujo o no. `None` si
/// todo era basura y no hubo con qué recuperarlo.
pub fn repair(term: &str, said: &[&str]) -> Option<String> {
    let vocabulary: Vec<String> = said
        .iter()
        .flat_map(|t| words_of(&t.to_lowercase()))
        .collect();
    let mut out = Vec::new();
    for raw in term.split_whitespace() {
        let word = raw
            // Solo se quita la puntuación corriente: cualquier otro símbolo es daño.
            .trim_matches(|c: char| ".,;:!?¡¿\"'()«»“”".contains(c))
            .to_lowercase();
        let letters = |c: char| c.is_ascii_alphabetic() || "áéíóúüñ".contains(c);
        let whole = word.chars().all(letters)
            || word.chars().all(|c| c.is_ascii_digit())
            || said.iter().any(|t| t.to_lowercase().contains(&word));
        if whole {
            out.push(word);
            continue;
        }
        let start: Vec<char> = fold(&word).chars().take_while(|c| letters(*c)).collect();
        let shared = |v: &String| {
            fold(v)
                .chars()
                .zip(&start)
                .take_while(|(a, b)| a == *b)
                .count()
        };
        let best = vocabulary.iter().map(shared).max().unwrap_or(0);
        let mut found: Vec<&String> = vocabulary
            .iter()
            .filter(|v| best >= 4 && shared(v) == best)
            .collect();
        found.sort_by_key(|v| stem(&fold(v)));
        found.dedup_by_key(|v| stem(&fold(v)));
        if let [only] = found[..] {
            out.push(only.clone());
        }
    }
    let repaired = out.join(" ");
    (!repaired.trim().is_empty()).then_some(repaired)
}

/// Cómo se ven juntas dos cosas que la frase relaciona.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Beside,
    On,
    Inside,
    /// El sujeto tiene que verse claramente mayor que la base («no cabe», «más grande que»).
    Bigger,
    Smaller,
    /// Sujeto unido a la base con una cuerda.
    Tied,
    /// Sujeto que pende de la base.
    Hung,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Related {
    pub subject: String,
    /// Aquello encima o dentro de lo cual va el sujeto, o su compañero.
    pub base: String,
    pub how: Relation,
    /// A quién se dirige el sujeto desde su sitio («le canta a los peces desde una roca»).
    pub toward: Option<String>,
}

/// Las dos cosas que una oración pone en relación («cabe en», «encima de», «más grande que»…).
/// `carried` es el protagonista que la frase calla y hereda («No cabe en la caja»).
pub fn related(text: &str, carried: Option<&str>) -> Option<Related> {
    text.split(['.', ';', ':', '!', '?'])
        .find_map(|sentence| related_in(sentence, text, carried))
}

fn related_in(sentence: &str, context: &str, carried: Option<&str>) -> Option<Related> {
    let words: Vec<String> = plain_words(sentence).iter().map(|w| fold(w)).collect();
    let said = plain_words(sentence);
    let word = |i: usize| words.get(i).map_or("", String::as_str);
    // «Tan grande que no cabe» compara por lo que no cabe: esa pista gana a la que abre la frase.
    let too_big = (1..words.len())
        .find(|&i| word(i - 1) == "no" && matches!(word(i), "cabe" | "caben" | "cabia" | "cabian"))
        .map(|i| (i, Relation::Bigger));
    let travels = words.iter().any(|w| {
        matches!(
            w.as_str(),
            "llega"
                | "llegan"
                | "viene"
                | "vienen"
                | "sale"
                | "salen"
                | "baja"
                | "bajan"
                | "cae"
                | "caen"
        )
    });
    let (cue, how) = too_big.or_else(|| {
        (0..words.len()).find_map(|i| {
            let how = match word(i) {
                // «Desde una roca»: quien no se está moviendo de allí, está encima.
                "desde" if !travels && determiner(word(i + 1)) => Relation::On,
                "cabe" | "caben" | "cabia" | "cabian" if i > 0 && word(i - 1) == "no" => {
                    Relation::Bigger
                }
                "mas" if word(i + 2) == "que" => match word(i + 1) {
                    "grande" | "grandes" | "alto" | "alta" | "largo" | "larga" | "ancho"
                    | "ancha" => Relation::Bigger,
                    "pequeno" | "pequena" | "chico" | "chica" | "bajo" | "baja" | "corto"
                    | "corta" => Relation::Smaller,
                    _ => Relation::Beside,
                },
                "amarrado" | "amarrada" | "amarrados" | "amarradas" | "atado" | "atada"
                | "atados" | "atadas"
                    if matches!(word(i + 1), "a" | "al") =>
                {
                    Relation::Tied
                }
                "colgado" | "colgada" | "colgados" | "colgadas" | "cuelga" | "cuelgan"
                    if matches!(word(i + 1), "de" | "del") =>
                {
                    Relation::Hung
                }
                // «Amarra el globo a una silla», «colgó la lámpara del techo».
                "amarra" | "amarran" | "amarro" | "amarrar" | "amarraron" | "amarrando" | "ata"
                | "atan" | "atar" | "ato" | "ataron" | "atando"
                    if words[i + 1..].iter().any(|w| w == "a" || w == "al") =>
                {
                    Relation::Tied
                }
                "colgar" | "colgo" | "colgaron" | "colgando" | "cuelgo"
                    if words[i + 1..]
                        .iter()
                        .any(|w| matches!(w.as_str(), "de" | "del" | "en")) =>
                {
                    Relation::Hung
                }
                "encima" => Relation::On,
                // «Un cofre lleno de monedas»: lo que va detrás está dentro de lo de delante.
                "lleno" | "llena" | "llenos" | "llenas" if word(i + 1) == "de" => Relation::Inside,
                "sobre" if determiner(word(i + 1)) => Relation::On,
                "dentro" | "cabe" | "caben" | "cabia" | "cabian" => Relation::Inside,
                "junto" if matches!(word(i + 1), "a" | "al") => Relation::Beside,
                "lado" if i > 0 && word(i - 1) == "al" => Relation::Beside,
                "debajo" | "choca" | "chocan" | "choco" | "chocaron" => Relation::Beside,
                "mas" | "tan" if matches!(word(i + 2), "que" | "como") => Relation::Beside,
                _ => return None,
            };
            Some((i, how))
        })
    })?;
    let mut things: Vec<(usize, &'static str)> = Vec::new();
    for i in 0..said.len() {
        let filled = i >= 2 && said[i - 1] == "de" && word(i - 2).starts_with("llen");
        let introduced = i > 0
            && (filled
                || determiner(&said[i - 1])
                || number_word(&said[i - 1]).is_some()
                || matches!(said[i - 1].as_str(), "del" | "al" | "hay"));
        if !introduced || after_without(&said, i) {
            continue;
        }
        let phrase = said[i..said.len().min(i + 3)]
            .iter()
            .take_while(|w| !matches!(w.as_str(), "encima" | "dentro" | "junto" | "sobre" | "y"))
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        let found = match filled.then(|| content_of(&said[i])).flatten() {
            Some(id) => Match::Found(id),
            None => find(&phrase, context),
        };
        if let Match::Found(id) = found
            && things.iter().all(|(_, known)| *known != id)
        {
            things.push((i, id));
        }
    }
    let after_in = |at: usize| (1..=2).any(|k| at >= k && word(at - k) == "en");
    // «Desde», «encima de», «sobre»: la base es lo primero que sigue y el sujeto, lo nombrado
    // antes o, si la frase abre con el sitio, lo que viene después.
    if how == Relation::On
        && let Some(&(_, base)) = things.iter().find(|t| t.0 > cue)
        && let Some(&(_, subject)) = things
            .iter()
            .find(|t| t.0 < cue)
            .or_else(|| things.iter().filter(|t| t.0 > cue).nth(1))
    {
        // Quien va tras «a» es el destinatario, no el apoyo.
        let toward = things
            .iter()
            .find(|(at, id)| {
                *id != subject
                    && *id != base
                    // La cosa puede empezar en su artículo («a los peces») o en el nombre.
                    && (word(*at) == "al"
                        || *at >= 1 && matches!(word(at - 1), "a" | "al")
                        || *at >= 2 && word(at - 2) == "a")
            })
            .map(|(_, id)| (*id).to_string());
        return Some(Related {
            subject: subject.to_string(),
            base: base.to_string(),
            how,
            toward,
        });
    }
    // Lo que va dentro pide la variante que lo deja ver (la caja, abierta).
    let open = |id: String| match how {
        Relation::Inside => receiving(&id).to_string(),
        _ => id,
    };
    let (subject, base) = match things[..] {
        [first, second, ..] => {
            // La base es lo que sigue a la preposición («encima de X», «cabe en X»).
            let first_is_base = match how {
                Relation::Beside => false,
                // En lo atado o colgado la base es la que lleva la preposición delante.
                Relation::Tied | Relation::Hung => {
                    (1..=2).any(|k| first.0 >= k && matches!(word(first.0 - k), "a" | "al" | "del"))
                }
                _ if word(cue).starts_with("llen") => true,
                _ if word(cue).starts_with("cab") => after_in(first.0) && !after_in(second.0),
                Relation::Bigger | Relation::Smaller => false,
                _ => first.0 > cue,
            };
            if first_is_base {
                (second.1.to_string(), first.1.to_string())
            } else {
                (first.1.to_string(), second.1.to_string())
            }
        }
        [(at, only)] => {
            let other = carried.filter(|c| *c != only)?.to_string();
            if at > cue || after_in(at) {
                (other, only.to_string())
            } else {
                (only.to_string(), other)
            }
        }
        [] => return None,
    };
    Some(Related {
        subject,
        base: open(base),
        how,
        toward: None,
    })
}

/// ¿«hasta», «contra» o «hacia» + este objeto? Ahí acaba el recorrido.
pub fn ends_at(text: &str, id: &str) -> bool {
    let words = plain_words(text);
    (0..words.len().saturating_sub(2)).any(|i| {
        matches!(words[i].as_str(), "hasta" | "contra" | "hacia")
            && determiner(&words[i + 1])
            && (words[i + 2] == fold(id)
                || matches!(find(&words[i + 2], text), Match::Found(found)
                    if found == id || physics(id).is_some_and(|s| s.id == found)))
    })
}

/// ¿La narración nombra el objeto como cosa («la puerta», «del árbol», «tres llaves»)?
pub fn named_as_thing(text: &str, glosses: &[String]) -> bool {
    text.split(['.', ',', ';', ':', '!', '?']).any(|clause| {
        let words = plain_words(clause);
        (1..words.len()).any(|i| {
            let before = words[i - 1].as_str();
            (determiner(before) || number_word(before).is_some() || matches!(before, "del" | "al"))
                && !after_without(&words, i)
                && glosses
                    .iter()
                    .any(|g| gloss_at(&words, i, &gloss_words(g)).is_some())
        })
    })
}

/// Ficha que da apoyo y proporción a un prop: la suya o, para un símbolo propio, la del objeto del
/// mismo nombre.
pub fn physics(id: &str) -> Option<&'static Sheet> {
    sheet(id).or_else(|| {
        if id.starts_with("ic-") || PACKS.iter().any(|p| id.starts_with(p.prefix)) {
            return None;
        }
        sheets()
            .values()
            .filter(|s| s.es.iter().any(|g| fold(g) == id))
            .max_by_key(|s| pack_rank(&s.id))
    })
}

/// Lee cada mención del objeto dentro de su cláusula. Un plural sin número se dibuja como tres,
/// salvo que la propia glosa sea plural («gafas»).
pub fn attributes(text: &str, glosses: &[String]) -> Attributes {
    let mut out = Attributes::default();
    for clause in text.split(['.', ',', ';', ':', '!', '?']) {
        let words = plain_words(clause);
        let Some((start, length)) = (0..words.len()).find_map(|i| {
            glosses.iter().find_map(|gloss| {
                let parts = gloss_words(gloss);
                gloss_at(&words, i, &parts).map(|_| (i, parts.len()))
            })
        }) else {
            continue;
        };
        out.mentioned = true;
        let noun = &words[start + length - 1];
        let before = &words[start.saturating_sub(3)..start];
        let after = &words[start + length..(start + length + 4).min(words.len())];
        // «globos azules», «red balloon», «el globo es rojo».
        out.color = out.color.or_else(|| {
            after
                .iter()
                .take_while(|w| !matches!(w.as_str(), "y" | "and" | "con" | "with" | "de" | "of"))
                .find_map(|w| color_word(w))
                .or_else(|| before.last().and_then(|w| color_word(w)))
        });
        let spoken = before.iter().rev().find_map(|w| number_word(w));
        let plural_gloss = glosses.iter().any(|g| gloss_words(g).last() == Some(noun));
        if out.count.is_none() {
            let vague = before.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "varios" | "varias" | "muchos" | "muchas" | "several" | "many"
                )
            });
            out.stated = spoken.is_some() && !vague;
            out.count = spoken.or_else(|| (noun.ends_with('s') && !plural_gloss).then_some(3));
        }
        // El tamaño es del objeto que lo lleva al lado, no de todo lo que nombre la cláusula.
        let beside: Vec<&str> = words[start.saturating_sub(2)..start]
            .iter()
            .chain(
                words[start + length..]
                    .iter()
                    .take(3)
                    .take_while(|w| !determiner(w) && !matches!(w.as_str(), "y" | "con")),
            )
            .map(String::as_str)
            .collect();
        out.size = out.size.or_else(|| {
            size_word(&beside.join(" ")).or_else(|| {
                let whole = words.join(" ");
                (whole.contains("tan grande") || whole.contains("so big")).then_some("big")
            })
        });
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn where_the_way_ends() {
        assert!(super::ends_at("La pelota rueda hasta la cama.", "cama"));
        assert!(!super::ends_at("La pelota rueda por la cama.", "cama"));
    }

    #[test]
    fn the_listener_is_not_the_support() {
        let r = related("La sirena le canta a los peces desde una roca.", None).unwrap();
        assert_eq!(
            (r.subject.as_str(), r.base.as_str(), r.how),
            ("fm-sirena", "fe-rock", Relation::On)
        );
        assert_eq!(r.toward.as_deref(), Some("fe-fish"), "{r:?}");
    }

    #[test]
    fn comparisons_elided_colors_and_color_names() {
        use super::*;
        let r = related("Un globo tan grande que no cabe en la canasta.", None).unwrap();
        assert_eq!(
            (r.how, r.subject.as_str()),
            (Relation::Bigger, "fe-balloon")
        );
        let glosses = sheet("fe-balloon")
            .map(|s| s.es.clone())
            .unwrap_or_default();
        for text in [
            "Dos globos azules y uno rojo están amarrados a una silla.",
            "Dos globos azules suben y otro de color rojo se queda.",
            "Vio dos globos azules y uno de ellos es rojo.",
        ] {
            let found = groups(text, &glosses);
            assert_eq!(found, vec![(2, "azul"), (1, "rojo")], "{text}");
        }
        assert_eq!(
            find("naranja", "Pintó de verde, naranja y azul."),
            Match::None
        );
        assert_ne!(find("naranja", "Pela una naranja."), Match::None);
    }

    #[test]
    fn color_groups_and_ties() {
        use super::*;
        let glosses = sheet("fe-balloon")
            .map(|s| s.es.clone())
            .unwrap_or_default();
        assert_eq!(
            groups("Sube dos globos morados y uno blanco.", &glosses),
            vec![(2, "morado"), (1, "blanco")]
        );
        assert!(groups("Un globo rojo y la puerta azul.", &glosses).is_empty());
        let r = related("Hay un globo amarrado a una silla.", None).unwrap();
        assert_eq!(r.how, Relation::Tied);
        assert_eq!(r.subject, "fe-balloon");
    }

    #[test]
    fn own_drawings_and_story_creatures() {
        use super::*;
        assert_eq!(find("un pollo", ""), Match::Found("fm-gallina"));
        assert_eq!(
            find("un unicornio", ""),
            Match::Found("fm-unicornio-entero")
        );
        assert_eq!(creature("Una hada recorre el huerto."), Some("fm-hada"));
        assert_eq!(creature("El viejo ogro bosteza."), Some("fm-ogro"));
        assert_eq!(creature("Guarda la cola de sirena."), None);
        assert_eq!(creature("Suena la sirena de la ambulancia."), None);
        assert!(symbols().contains_key("fm-sirena") && is_drawn("fm-sirena"));
    }

    use super::*;

    #[test]
    fn a_phrase_is_read_by_its_head_in_plural_and_diminutive() {
        for (phrase, id) in [
            ("los girasoles", "fe-sunflower"),
            ("tres tortuguitas", "fe-turtle"),
            ("una nube gris", "fe-cloud"),
            ("yellow umbrella", "fm-paraguas"),
        ] {
            if sheets().contains_key(id) {
                assert_eq!(find(phrase, ""), Match::Found(id), "{phrase}");
            }
        }
        for phrase in ["porque entonces", "silbando quedito", "qwerty"] {
            assert_eq!(find(phrase, ""), Match::None, "{phrase}");
        }
    }

    #[test]
    fn color_count_and_size_come_from_the_clause_that_names_the_object() {
        let glosses = vec!["paraguas".to_string()];
        let read = attributes(
            "Llevaba dos sombrillas. Un paraguas enorme y rojo.",
            &glosses,
        );
        assert!(read.mentioned);
        assert_eq!(read.size, Some("big"));
        let balloons = attributes("Soltaron cuatro cometas verdes.", &["cometa".to_string()]);
        assert_eq!((balloons.color, balloons.count), (Some("verde"), Some(4)));
        assert_eq!(attributes("No hay nada.", &glosses), Attributes::default());
    }

    #[test]
    fn a_tint_keeps_the_shades_of_the_natural_drawing() {
        let Some((id, sheet)) = sheets()
            .iter()
            .find(|(_, s)| s.tinte.as_ref().is_some_and(|t| t.colores.len() > 1))
        else {
            panic!("hay dibujos con varios tonos");
        };
        let style = tint_style(id, "#2050c0").expect("admite tinte");
        assert!(
            style.contains("--fe-c0:") && style.contains("--fe-c1:"),
            "{style}"
        );
        assert!(symbols()[id].contains("var(--fe-c0,"), "{}", sheet.id);
    }

    #[test]
    fn a_compound_name_or_a_preposition_does_not_name_a_thing() {
        let glass = vec!["reloj de arena".to_string()];
        assert!(!mentions("Los niños juegan con la arena.", &glass));
        assert!(mentions("Voltea el reloj de arena.", &glass));
        let envelope = vec!["sobre".to_string()];
        assert!(!mentions("Vuela sobre el tejado.", &envelope));
    }

    #[test]
    fn two_things_in_one_relation_are_read_with_their_places() {
        let read = |text, carried| related(text, carried).map(|r| (r.subject, r.base, r.how));
        let pair = |a: &str, b: &str, how| Some((a.to_string(), b.to_string(), how));
        assert_eq!(
            read("La tortuga duerme encima del tambor.", None),
            pair("fe-turtle", "fe-drum", Relation::On)
        );
        assert_eq!(
            read("La zanahoria cabe en la canasta.", None),
            pair("fe-carrot", "fe-basket", Relation::Inside)
        );
        assert_eq!(
            read("Dentro de la canasta hay un violín.", None),
            pair("fe-violin", "fe-basket", Relation::Inside)
        );
        assert_eq!(
            read("No cabe en la canasta.", Some("fe-violin")),
            pair("fe-violin", "fe-basket", Relation::Bigger)
        );
        assert_eq!(
            read("Es más pequeña que la silla.", Some("fe-drum")),
            pair("fe-drum", "fe-chair", Relation::Smaller)
        );
        assert_eq!(read("La tortuga duerme tranquila.", None), None);
    }

    #[test]
    fn what_is_missing_or_damaged_is_not_taken_at_face_value() {
        let shoes = vec!["zapato".to_string()];
        assert!(!mentions("Camina sin zapatos.", &shoes));
        assert!(denied("Camina sin zapatos.", &shoes));
        let said = ["La canasta quedó junto al tambor."];
        assert_eq!(repair("canas-xq", &said).as_deref(), Some("canasta"));
        assert_eq!(repair("zzz-qq", &said), None);
        // Bien escrita y sin dibujo: no se cambia por otra que empiece igual.
        let said = ["El martillo quedó sobre la mesa."];
        assert_eq!(repair("martes", &said).as_deref(), Some("martes"));
        assert_eq!(repair("mart的", &said).as_deref(), Some("martillo"));
    }
}
