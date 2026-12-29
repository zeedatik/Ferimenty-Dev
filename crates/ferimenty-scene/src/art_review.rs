//! Avisos para la IA que dibuja escenas completas (`submit_scene_art`). Nunca cambian su dibujo ni bloquean el
//! guardado. Aquí vive el tamaño relativo entre escenas y la configuración que el navegador usa para revisar
//! caras tapadas (`occlusion.js`).
//!
//! El tamaño es la escala efectiva del MISMO dibujo (mismo id y misma caja propia, sea pieza `<use>` o grupo), así
//! que no lo cambian los distintos orígenes, las escalas de los grupos contenedores ni el cambio de plano.

use ferimenty_domain::{ArtMotion, ValidationIssue};
use quick_xml::Reader;
use quick_xml::events::Event;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Cambio de proporción entre dos personajes que se tolera. En los proyectos revisados lo correcto varió hasta
/// 1,19 veces y el error claro fue de 1,8; 1,4 deja holgura a ambos lados con una muestra escasa.
pub const SIZE_RATIO_MARGIN: f32 = 1.4;
/// Cambio de ancho/alto de una pieza respecto a su mediana. Lo correcto llegó a 1,14 y los errores a 1,29 y 1,84.
pub const DEFORM_CHANGE: f32 = 1.2;
/// Sin escena anterior que comparar. Alto porque las piezas 100×100 se estiran a la caja del actor (1,47).
pub const DEFORM_ABSOLUTE: f32 = 1.6;
/// Diferencia máxima de altura entre los pies (fracción del alto) para comparar dos tamaños: si no, hay profundidad.
const FEET_TOLERANCE: f32 = 0.05;
/// Dos dibujos con el mismo id son el mismo si su caja propia difiere menos que esto.
const SAME_DRAWING: f32 = 0.05;
const MAX_SIZE_WARNINGS: usize = 3;

/// Partes del cuerpo cuya escala representa el tamaño del personaje, por orden de preferencia.
const CORE: [&[&str]; 5] = [
    &["torso", "cuerpo", "body"],
    &["cabeza", "head"],
    &[""],
    &["cuello", "neck"],
    &["pierna", "leg"],
];

/// Lo que se sabe de una escena dibujada.
pub struct ReviewScene<'a> {
    pub scene_id: String,
    /// `viewBox` del dibujo (`0 0 ancho alto`).
    pub viewbox: &'a str,
    /// SVG interior ya expandido (piezas usadas dentro de `<defs>`).
    pub svg: &'a str,
    pub motion: Option<&'a ArtMotion>,
    /// Personajes del plan visual.
    pub names: Vec<String>,
    /// Frases del plan y la narración, para reconocer cambios de tamaño u oclusiones buscados.
    pub context: Vec<String>,
}

/// Minúsculas, sin acentos y con `dashHead` separado como `dash-head`.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut lower = false;
    for c in text.trim().chars() {
        if lower && c.is_uppercase() {
            out.push('-');
        }
        lower = c.is_lowercase();
        out.extend(c.to_lowercase().map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        }));
    }
    out
}

fn key_of(name: &str) -> String {
    plain(name).split_whitespace().collect::<Vec<_>>().join("-")
}

fn belongs(id: &str, key: &str) -> bool {
    let id = plain(id);
    id.strip_prefix(key)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '_']))
}

/// Un personaje y los nombres con los que puede aparecer en el dibujo («Sancho Panza» suele ser `sancho`).
struct Character {
    key: String,
    aliases: Vec<String>,
}

impl Character {
    fn new(name: &str) -> Self {
        const SKIP: [&str; 14] = [
            "don", "dona", "el", "la", "los", "las", "un", "una", "de", "del", "senor", "senora",
            "the", "mr",
        ];
        let key = key_of(name);
        let mut aliases = vec![key.clone()];
        aliases.extend(
            key.split('-')
                .filter(|w| w.len() > 2 && !SKIP.contains(w) && *w != key)
                .map(str::to_owned),
        );
        Self { key, aliases }
    }
    fn owns(&self, id: &str) -> bool {
        self.aliases.iter().any(|a| belongs(id, a))
    }
    fn named_in(&self, sentence: &str) -> bool {
        self.aliases
            .iter()
            .any(|a| sentence.contains(&a.replace('-', " ")))
    }
}

fn rig_actors(motion: Option<&ArtMotion>) -> Vec<&Value> {
    motion
        .and_then(|m| m.rig.as_ref())
        .and_then(|r| r["actors"].as_array())
        .into_iter()
        .flatten()
        .collect()
}

impl ReviewScene<'_> {
    /// Los del plan y el rig, más cualquier figura del dibujo que tenga una parte llamada cabeza.
    fn characters(&self) -> Vec<Character> {
        static ID: OnceLock<Regex> = OnceLock::new();
        let id =
            ID.get_or_init(|| Regex::new(r#"\bid="([A-Za-z][A-Za-z0-9_-]*)""#).expect("regex"));
        let mut out: Vec<Character> = self.names.iter().map(|n| Character::new(n)).collect();
        out.extend(
            rig_actors(self.motion)
                .iter()
                .filter_map(|a| a["identity"].as_str().map(Character::new)),
        );
        for found in id.captures_iter(self.svg) {
            let part = plain(&found[1]);
            let Some(figure) = ["-head", "_head", "-cabeza", "_cabeza"]
                .iter()
                .find_map(|end| part.strip_suffix(end))
            else {
                continue;
            };
            if !out.iter().any(|c| c.owns(figure)) {
                out.push(Character::new(figure));
            }
        }
        out.retain(|c| !c.key.is_empty());
        out.sort_by(|a, b| a.key.cmp(&b.key));
        out.dedup_by(|a, b| a.key == b.key);
        out
    }

    /// ¿El plan o la narración piden que aquí cambien las proporciones?
    fn size_justified(&self) -> bool {
        const GROWTH: [&str; 9] = [
            "crecer",
            "crece",
            "encog",
            "achic",
            "agrand",
            "anos despues",
            "anos antes",
            "infancia",
            "miniatura",
        ];
        // Estas solo cuentan si la frase habla de un personaje («tenía ojos enormes» no).
        const ABOUT_SOMEONE: [&str; 13] = [
            "gigant",
            "enorme",
            "diminut",
            "de nino",
            "de nina",
            "al fondo",
            "lejos",
            "lejan",
            "distancia",
            "perspectiva",
            "profundidad",
            "primer termino",
            "primer plano",
        ];
        let characters = self.characters();
        self.context.iter().any(|sentence| {
            let s = plain(sentence);
            GROWTH.iter().any(|w| s.contains(w))
                || (ABOUT_SOMEONE.iter().any(|w| s.contains(w))
                    && characters.iter().any(|c| c.named_in(&s)))
        })
    }

    fn deformed_on_purpose(&self) -> bool {
        self.context.iter().any(|sentence| {
            let s = plain(sentence);
            ["aplast", "estira", "deforma", "achata"]
                .iter()
                .any(|w| s.contains(w))
        })
    }

    /// Personaje cuyo tamaño cambia a propósito: pista de escala o capa de paralaje.
    fn scaled_on_purpose(&self, character: &Character) -> bool {
        let Some(motion) = self.motion else {
            return false;
        };
        let mine = |id: &str| {
            character.owns(id)
                || rig_actors(Some(motion)).iter().any(|a| {
                    a["root"] == id
                        && a["identity"].as_str().map(key_of).as_deref() == Some(&character.key)
                })
        };
        motion
            .tracks
            .iter()
            .any(|t| mine(&t.target) && t.keys.iter().any(|k| (k.s - 1.0).abs() > 0.1))
            || motion
                .rig
                .as_ref()
                .and_then(|r| r["parallax"]["layers"].as_array())
                .into_iter()
                .flatten()
                .any(|l| l["target"].as_str().is_some_and(mine))
    }
}

#[derive(Clone, Copy)]
struct Matrix([f32; 6]);

impl Matrix {
    const IDENTITY: Self = Self([1., 0., 0., 1., 0., 0.]);
    fn then(self, o: Self) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let [g, h, i, j, k, l] = o.0;
        Self([
            a * g + c * h,
            b * g + d * h,
            a * i + c * j,
            b * i + d * j,
            a * k + c * l + e,
            b * k + d * l + f,
        ])
    }
    fn scales(self) -> (f32, f32) {
        let [a, b, c, d, ..] = self.0;
        (a.hypot(b), c.hypot(d))
    }
    fn parse(text: &str) -> Self {
        static OP: OnceLock<Regex> = OnceLock::new();
        let op = OP.get_or_init(|| Regex::new(r"(\w+)\s*\(([^)]*)\)").expect("regex"));
        op.captures_iter(text).fold(Self::IDENTITY, |m, c| {
            let v: Vec<f32> = c[2]
                .split([',', ' ', '\n', '\t'])
                .filter_map(|n| n.parse().ok())
                .collect();
            let at = |i: usize, default: f32| v.get(i).copied().unwrap_or(default);
            let next = match &c[1] {
                "translate" => Self([1., 0., 0., 1., at(0, 0.), at(1, 0.)]),
                "scale" => Self([at(0, 1.), 0., 0., at(1, at(0, 1.)), 0., 0.]),
                "rotate" => {
                    let (s, c) = at(0, 0.).to_radians().sin_cos();
                    let (x, y) = (at(1, 0.), at(2, 0.));
                    Self([c, s, -s, c, x - c * x + s * y, y - s * x - c * y])
                }
                "matrix" if v.len() == 6 => Self([v[0], v[1], v[2], v[3], v[4], v[5]]),
                "skewX" => Self([1., 0., at(0, 0.).to_radians().tan(), 1., 0., 0.]),
                "skewY" => Self([1., at(0, 0.).to_radians().tan(), 0., 1., 0., 0.]),
                _ => Self::IDENTITY,
            };
            m.then(next)
        })
    }
}

#[derive(Default)]
struct Node {
    name: String,
    attrs: BTreeMap<String, String>,
    children: Vec<Node>,
}

impl Node {
    fn get(&self, key: &str) -> &str {
        self.attrs.get(key).map_or("", String::as_str)
    }
    fn number(&self, key: &str) -> f32 {
        self.get(key).parse().unwrap_or(0.)
    }
    fn hidden(&self) -> bool {
        let zero = self.get("opacity").parse::<f32>().is_ok_and(|v| v < 0.05);
        zero || self.get("display") == "none" || self.get("visibility") == "hidden"
    }
}

fn tree(svg: &str) -> Node {
    let doc = format!("<svg>{svg}</svg>");
    let mut reader = Reader::from_str(&doc);
    let mut stack = vec![Node::default()];
    loop {
        let event = reader.read_event();
        let open = matches!(event, Ok(Event::Start(_)));
        match event {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                let node = Node {
                    name: e.name().as_ref().to_string(),
                    attrs: e
                        .attributes()
                        .flatten()
                        .map(|a| (a.key.as_ref().to_string(), a.value.to_string()))
                        .collect(),
                    children: Vec::new(),
                };
                if open {
                    stack.push(node);
                } else if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                }
            }
            Ok(Event::End(_)) if stack.len() > 1 => {
                let node = stack.pop().unwrap_or_default();
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    stack.swap_remove(0)
}

fn index<'a>(node: &'a Node, out: &mut BTreeMap<&'a str, &'a Node>) {
    if !node.get("id").is_empty() {
        out.entry(node.get("id")).or_insert(node);
    }
    for child in &node.children {
        index(child, out);
    }
}

/// Caja `[x0, y0, x1, y1]`.
type Bounds = Option<[f32; 4]>;

fn grow(bounds: &mut Bounds, x: f32, y: f32) {
    if x.is_finite() && y.is_finite() {
        let b = bounds.get_or_insert([x, y, x, y]);
        *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
}

fn merge(bounds: &mut Bounds, other: Bounds, matrix: Matrix) {
    if let Some([x0, y0, x1, y1]) = other {
        let [a, b, c, d, e, f] = matrix.0;
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            grow(bounds, a * x + c * y + e, b * x + d * y + f);
        }
    }
}

/// Puntos de un trazado, controles incluidos: basta para una caja aproximada.
fn path_bounds(d: &str) -> Bounds {
    static TOKEN: OnceLock<Regex> = OnceLock::new();
    let token = TOKEN.get_or_init(|| {
        Regex::new(r"[A-Za-z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?").expect("regex")
    });
    let mut bounds = None;
    let (mut command, mut args) = ('M', Vec::<f32>::new());
    let (mut x, mut y, mut start) = (0f32, 0f32, (0f32, 0f32));
    for t in token.find_iter(d).map(|m| m.as_str()) {
        if let Some(c) = t.chars().next().filter(char::is_ascii_alphabetic) {
            command = c;
            args.clear();
            if c.eq_ignore_ascii_case(&'z') {
                (x, y) = start;
            }
            continue;
        }
        args.push(t.parse().unwrap_or(0.));
        let kind = command.to_ascii_uppercase();
        let need = match kind {
            'H' | 'V' => 1,
            'M' | 'L' | 'T' => 2,
            'S' | 'Q' => 4,
            'C' => 6,
            'A' => 7,
            _ => continue,
        };
        if args.len() < need {
            continue;
        }
        let (bx, by) = if command.is_ascii_lowercase() {
            (x, y)
        } else {
            (0., 0.)
        };
        match kind {
            'H' => x = bx + args[0],
            'V' => y = by + args[0],
            'A' => (x, y) = (bx + args[5], by + args[6]),
            _ => {
                for p in args.chunks(2) {
                    grow(&mut bounds, bx + p[0], by + p[1]);
                }
                (x, y) = (bx + args[need - 2], by + args[need - 1]);
            }
        }
        grow(&mut bounds, x, y);
        if kind == 'M' {
            start = (x, y);
            command = if command == 'm' { 'l' } else { 'L' };
        }
        args.clear();
    }
    bounds
}

fn shape(node: &Node) -> Bounds {
    let n = |k| node.number(k);
    let corners = |x0: f32, y0: f32, x1: f32, y1: f32| Some([x0, y0, x1, y1]);
    match node.name.as_str() {
        "rect" | "image" => corners(n("x"), n("y"), n("x") + n("width"), n("y") + n("height")),
        "circle" => corners(
            n("cx") - n("r"),
            n("cy") - n("r"),
            n("cx") + n("r"),
            n("cy") + n("r"),
        ),
        "ellipse" => corners(
            n("cx") - n("rx"),
            n("cy") - n("ry"),
            n("cx") + n("rx"),
            n("cy") + n("ry"),
        ),
        "line" => path_bounds(&format!("M{} {}L{} {}", n("x1"), n("y1"), n("x2"), n("y2"))),
        "polygon" | "polyline" => path_bounds(&format!("M{}", node.get("points"))),
        "path" => path_bounds(node.get("d")),
        _ => None,
    }
}

/// Una colocación visible de un dibujo con nombre: pieza instanciada o grupo con `id`.
struct Placement {
    id: String,
    scale: (f32, f32),
    /// Caja propia, antes de cualquier escala: identifica el dibujo.
    size: (f32, f32),
    feet: f32,
    ancestors: Vec<String>,
}

struct Walk<'a> {
    ids: BTreeMap<&'a str, &'a Node>,
    out: Vec<Placement>,
    budget: usize,
}

impl<'a> Walk<'a> {
    /// Devuelve la caja del nodo en sus propias coordenadas y anota las colocaciones de su interior.
    fn visit(
        &mut self,
        node: &'a Node,
        world: Matrix,
        chain: &mut Vec<String>,
        depth: u8,
    ) -> Bounds {
        if self.budget == 0 || depth > 24 {
            return None;
        }
        self.budget -= 1;
        let mut bounds = shape(node);
        let id = node.get("id");
        if !id.is_empty() {
            chain.push(id.to_owned());
        }
        let target = node
            .attrs
            .get("href")
            .or_else(|| node.attrs.get("xlink:href"))
            .and_then(|l| l.strip_prefix('#'))
            .filter(|_| node.name == "use");
        if let Some(target) = target {
            let shift = Matrix([1., 0., 0., 1., node.number("x"), node.number("y")]);
            if let Some(&inner) = self.ids.get(target) {
                let own = Matrix::parse(inner.get("transform"));
                chain.push(target.to_owned());
                // El grupo de la propia pieza no es otra colocación.
                let local = self.children(inner, world.then(shift).then(own), chain, depth + 1);
                chain.pop();
                merge(&mut bounds, local, own);
                self.place(target, world.then(shift), bounds, chain);
                bounds = bounds.and_then(|b| {
                    let mut moved = None;
                    merge(&mut moved, Some(b), shift);
                    moved
                });
            }
        } else {
            let inside = self.children(node, world, chain, depth);
            merge(&mut bounds, inside, Matrix::IDENTITY);
        }
        if !id.is_empty() {
            chain.pop();
            if node.name == "g" {
                self.place(id, world, bounds, chain);
            }
        }
        bounds
    }

    fn children(
        &mut self,
        node: &'a Node,
        world: Matrix,
        chain: &mut Vec<String>,
        depth: u8,
    ) -> Bounds {
        let mut bounds = shape(node);
        for child in &node.children {
            if matches!(child.name.as_str(), "defs" | "clipPath" | "mask") || child.hidden() {
                continue;
            }
            let own = Matrix::parse(child.get("transform"));
            let local = self.visit(child, world.then(own), chain, depth + 1);
            merge(&mut bounds, local, own);
        }
        bounds
    }

    fn place(&mut self, id: &str, world: Matrix, local: Bounds, chain: &[String]) {
        let Some(b) = local else {
            return;
        };
        let mut scene = None;
        merge(&mut scene, local, world);
        self.out.push(Placement {
            id: id.to_owned(),
            scale: world.scales(),
            size: (b[2] - b[0], b[3] - b[1]),
            feet: scene.map_or(0., |s| s[3]),
            ancestors: chain.to_vec(),
        });
    }
}

fn placements(svg: &str) -> Vec<Placement> {
    let root = tree(svg);
    let mut ids = BTreeMap::new();
    index(&root, &mut ids);
    let mut walk = Walk {
        ids,
        out: Vec::new(),
        budget: 40_000,
    };
    walk.children(&root, Matrix::IDENTITY, &mut Vec::new(), 0);
    walk.out
}

#[derive(Clone)]
struct Part {
    id: String,
    rank: usize,
    sx: f32,
    sy: f32,
    size: (f32, f32),
}

impl Part {
    fn same_drawing(&self, other: &Part) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() <= SAME_DRAWING * a.max(b);
        self.id == other.id && near(self.size.0, other.size.0) && near(self.size.1, other.size.1)
    }
}

struct Figure {
    parts: Vec<Part>,
    feet: f32,
}

/// Partes de cada personaje con una escala única en la escena.
fn measure(scene: &ReviewScene<'_>, characters: &[Character]) -> BTreeMap<String, Figure> {
    let placed = placements(scene.svg);
    let mut out = BTreeMap::new();
    for character in characters {
        let roots: Vec<&str> = rig_actors(scene.motion)
            .into_iter()
            .filter(|a| a["identity"].as_str().map(key_of).as_ref() == Some(&character.key))
            .filter_map(|a| a["root"].as_str())
            .collect();
        let mut found: BTreeMap<&str, Option<Part>> = BTreeMap::new();
        let mut feet = f32::MIN;
        for p in &placed {
            let id = plain(&p.id);
            let whole = character.aliases.contains(&id) || roots.contains(&p.id.as_str());
            let inside = p
                .ancestors
                .iter()
                .any(|a| character.owns(a) || roots.contains(&a.as_str()));
            if !(whole || inside || character.owns(&p.id)) {
                continue;
            }
            feet = feet.max(p.feet);
            // La parte es lo que acompaña al nombre del personaje (ana-torso, torso-ana o torso).
            let words: Vec<&str> = id.split(['-', '_']).collect();
            let rank = CORE.iter().position(|names| {
                names.iter().any(|n| {
                    if n.is_empty() {
                        whole
                    } else {
                        words.contains(n)
                    }
                })
            });
            let (sx, sy) = p.scale;
            let Some(rank) = rank else { continue };
            if !(sx > 0.001 && sy > 0.001 && sx.is_finite() && sy.is_finite()) {
                continue;
            }
            found
                .entry(p.id.as_str())
                .and_modify(|m| {
                    // Dos copias con escalas distintas (reflejo, multitud): no es una medida fiable.
                    if m.as_ref().is_some_and(|m| {
                        (m.sy / sy - 1.).abs() > 0.05 || (m.sx / sx - 1.).abs() > 0.05
                    }) {
                        *m = None;
                    }
                })
                .or_insert_with(|| {
                    Some(Part {
                        id: p.id.clone(),
                        rank,
                        sx,
                        sy,
                        size: p.size,
                    })
                });
        }
        let mut parts: Vec<Part> = found.into_values().flatten().collect();
        parts.sort_by_key(|p| p.rank);
        if !parts.is_empty() {
            out.insert(character.key.clone(), Figure { parts, feet });
        }
    }
    out
}

fn same<'a>(now: &'a Figure, then: &'a Figure) -> Option<(&'a Part, &'a Part)> {
    now.parts.iter().find_map(|a| {
        then.parts
            .iter()
            .find(|b| a.same_drawing(b))
            .map(|b| (a, b))
    })
}

fn warning(code: &str, message: String, hint: String) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: "/svg".into(),
        message,
        hint: Some(hint),
        fix: None,
    }
}

/// Proporción entre personajes frente a escenas anteriores y piezas deformadas. `previous` va en orden.
pub fn size_warnings(
    previous: &[ReviewScene<'_>],
    current: &ReviewScene<'_>,
) -> Vec<ValidationIssue> {
    let mut characters = current.characters();
    characters.extend(previous.iter().flat_map(|s| s.characters()));
    characters.sort_by(|a, b| a.key.cmp(&b.key));
    characters.dedup_by(|a, b| a.key == b.key);
    let now = measure(current, &characters);
    let before: Vec<_> = previous
        .iter()
        .map(|s| (s, measure(s, &characters)))
        .collect();
    let on_purpose = |scene: &ReviewScene<'_>, key: &str| {
        characters
            .iter()
            .any(|c| c.key == key && scene.scaled_on_purpose(c))
    };
    let level = |scene: &ReviewScene<'_>, a: &Figure, b: &Figure| {
        let height = scene
            .viewbox
            .split_whitespace()
            .nth(3)
            .and_then(|h| h.parse::<f32>().ok());
        height.is_some_and(|h| (a.feet - b.feet).abs() <= FEET_TOLERANCE * h)
    };
    let mut out = Vec::new();
    let keys: Vec<&String> = if current.size_justified() {
        Vec::new()
    } else {
        now.keys().filter(|k| !on_purpose(current, k)).collect()
    };
    let comparable: Vec<_> = before.iter().filter(|(s, _)| !s.size_justified()).collect();
    for (i, a) in keys.iter().enumerate() {
        for b in &keys[i + 1..] {
            let (fa, fb) = (&now[*a], &now[*b]);
            if !level(current, fa, fb) {
                continue;
            }
            let mut changes: Vec<(f32, &str, &Part, &Part)> = comparable
                .iter()
                .filter_map(|(scene, m)| {
                    let (oa, ob) = (m.get(*a)?, m.get(*b)?);
                    if on_purpose(scene, a) || on_purpose(scene, b) || !level(scene, oa, ob) {
                        return None;
                    }
                    let (a1, a0) = same(fa, oa)?;
                    let (b1, b0) = same(fb, ob)?;
                    let change = (a1.sy / b1.sy) / (a0.sy / b0.sy);
                    Some((change, scene.scene_id.as_str(), a1, b1))
                })
                .collect();
            changes.sort_by(|x, y| x.0.total_cmp(&y.0));
            let Some(&(change, scene, pa, pb)) = changes.get(changes.len() / 2) else {
                continue;
            };
            if change.max(change.recip()) <= SIZE_RATIO_MARGIN {
                continue;
            }
            // Se nombra primero a quien ha quedado relativamente más grande.
            let (big, small, part, change) = if change > 1. {
                (a, b, pa, change)
            } else {
                (b, a, pb, change.recip())
            };
            out.push(warning(
                "art_size_changed",
                format!(
                    "«{big}» respecto a «{small}» está un {:.0} % más grande que en {scene}.",
                    (change - 1.) * 100.
                ),
                format!(
                    "Multiplica la escala de «{big}» por {:.2}: en «{}» la escala vertical pasaría de {:.2} a {:.2}. Ignora el aviso si es profundidad o un cambio buscado y dilo en el plan.",
                    change.recip(),
                    part.id,
                    part.sy,
                    part.sy / change
                ),
            ));
        }
    }
    out.truncate(MAX_SIZE_WARNINGS);
    if current.deformed_on_purpose() {
        return out;
    }
    let mut deformed = 0;
    for (key, figure) in &now {
        let Some((part, aspect, usual)) = figure.parts.iter().find_map(|part| {
            let aspect = part.sx / part.sy;
            let mut seen: Vec<f32> = before
                .iter()
                .filter_map(|(_, all)| {
                    all.get(key)?
                        .parts
                        .iter()
                        .find(|o| part.same_drawing(o))
                        .map(|o| o.sx / o.sy)
                })
                .collect();
            seen.sort_by(f32::total_cmp);
            let usual = seen.get(seen.len() / 2).copied();
            let off = match usual {
                Some(was) => (aspect / was).max(was / aspect) > DEFORM_CHANGE,
                None => aspect.max(aspect.recip()) > DEFORM_ABSOLUTE,
            };
            off.then_some((part, aspect, usual))
        }) else {
            continue;
        };
        let against = usual.map_or_else(String::new, |u| format!(" (lo habitual es {u:.2})"));
        out.push(warning(
            "art_piece_deformed",
            format!(
                "«{key}»: la pieza «{}» está deformada, ancho/alto {aspect:.2}{against}.",
                part.id
            ),
            format!(
                "Usa scale({:.2} {:.2}).",
                part.sy * usual.unwrap_or(1.0),
                part.sy
            ),
        ));
        deformed += 1;
        if deformed == MAX_SIZE_WARNINGS {
            break;
        }
    }
    out
}

/// Lo que `occlusion.js` necesita para revisar caras: personajes (sin los que el plan tapa a propósito) y las
/// oclusiones declaradas en el rig.
pub fn face_probes(scene: &ReviewScene<'_>) -> Value {
    // Vendas, máscaras, abrazos y ataques tapan a propósito.
    const HIDES: [&str; 12] = [
        "tapa",
        "tapand",
        "cubr",
        "cubiert",
        "ocult",
        "escond",
        "venda",
        "mascara",
        "abraz",
        "besa",
        "estrangul",
        "asfix",
    ];
    let characters = scene.characters();
    let hidden: Vec<String> = scene
        .context
        .iter()
        .map(|s| plain(s))
        .filter(|s| {
            s.contains("de espaldas")
                || s.contains("detras de")
                || s.split(|c: char| !c.is_alphanumeric())
                    .any(|w| HIDES.iter().any(|h| w.starts_with(h)))
        })
        .collect();
    // Una frase que no nombra a nadie vale para toda la escena.
    if hidden
        .iter()
        .any(|s| !characters.iter().any(|c| c.named_in(s)))
    {
        return json!({"faces":[],"contacts":[]});
    }
    let faces: Vec<Value> = characters
        .iter()
        .filter(|c| !hidden.iter().any(|s| c.named_in(s)))
        .map(|c| {
            let actor = rig_actors(scene.motion)
                .into_iter()
                .find(|a| a["identity"].as_str().map(key_of).as_ref() == Some(&c.key));
            json!({"who":c.key,"keys":c.aliases,"root":actor.map(|a|&a["root"]),"face":actor.map(|a|&a["face"])})
        })
        .collect();
    let contacts: Vec<&Value> = scene
        .motion
        .and_then(|m| m.rig.as_ref())
        .and_then(|r| r["contacts"].as_array())
        .into_iter()
        .flatten()
        .filter(|c| c.get("occluded").is_some())
        .collect();
    json!({"faces":faces,"contacts":contacts})
}

/// Añade la configuración como datos (no se ejecuta ni se pinta) al HTML que va a revisar el navegador.
pub fn with_face_probes(mut html: String, probes: &Value) -> String {
    if probes["faces"].as_array().is_none_or(Vec::is_empty) {
        return html;
    }
    let data = probes.to_string().replace('<', "\\u003c");
    let tag = format!("<script type=\"application/json\" id=\"fy-faces\">{data}</script>");
    let at = html.rfind("</body>").unwrap_or(html.len());
    html.insert_str(at, &tag);
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFS: &str = r##"<defs><g id="ana-torso"><rect width="40" height="60"/></g><g id="luis-torso"><rect width="50" height="70"/></g></defs>"##;

    /// Dos torsos con los pies en y = 500.
    fn svg(ana: (f32, f32), luis: (f32, f32)) -> String {
        format!(
            r##"{DEFS}<g id="ana" transform="translate(100 {}) scale({} {})"><use href="#ana-torso"/></g><g id="luis" transform="translate(400 {}) scale({} {})"><use href="#luis-torso"/></g>"##,
            500. - 60. * ana.1,
            ana.0,
            ana.1,
            500. - 70. * luis.1,
            luis.0,
            luis.1
        )
    }

    fn scene<'a>(id: &str, svg: &'a str, context: &[&str]) -> ReviewScene<'a> {
        ReviewScene {
            scene_id: id.into(),
            viewbox: "0 0 900 1600",
            svg,
            motion: None,
            names: vec!["Ana".into(), "Luis".into()],
            context: context.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn codes(before: &str, now: &str, context: &[&str]) -> Vec<String> {
        size_warnings(&[scene("s01", before, &[])], &scene("s02", now, context))
            .into_iter()
            .map(|w| w.code)
            .collect()
    }

    const EVEN: (f32, f32) = (1.5, 1.5);

    #[test]
    fn a_change_of_proportion_is_reported_but_a_change_of_shot_is_not() {
        let base = svg(EVEN, EVEN);
        assert!(codes(&base, &svg((3., 3.), (3., 3.)), &[]).is_empty());
        assert!(codes(&base, &svg(EVEN, (1.26, 1.26)), &[]).is_empty());
        let shrunk = svg(EVEN, (0.9, 0.9));
        let found = size_warnings(&[scene("s01", &base, &[])], &scene("s02", &shrunk, &[]));
        assert_eq!(found.len(), 1);
        assert!(found[0].message.contains("«ana»") && found[0].message.contains("s01"));
        assert!(found[0].hint.as_deref().unwrap().contains("0.60"));
    }

    #[test]
    fn declared_growth_or_depth_is_not_reported() {
        let base = svg(EVEN, EVEN);
        let other = svg(EVEN, (0.7, 0.7));
        assert!(codes(&base, &other, &["Luis encoge hasta caber en la mano"]).is_empty());
        assert!(codes(&base, &other, &["Luis espera al fondo"]).is_empty());
        assert!(!codes(&base, &other, &["Tenía ojos enormes"]).is_empty());
        // Los pies más arriba son profundidad aunque nadie la declare.
        let far = other.replace("translate(400 451)", "translate(400 251)");
        assert_ne!(far, other);
        assert!(codes(&base, &far, &[]).is_empty());
    }

    // Caso real: una figura dibujada sin `<use>` encoge a la mitad junto a la otra, con los pies a la par.
    #[test]
    fn inline_figures_with_unplanned_names_are_compared_too() {
        let at = |s: f32| {
            format!(
                r##"<g transform="translate(200 {}) scale({s})"><g id="shelly"><g id="shellyHead"><circle cx="50" cy="30" r="30"/></g><rect y="60" width="100" height="240"/></g></g><g transform="translate(600 600) scale(1.3)"><g id="dash"><g id="dashHead"><circle cx="50" cy="40" r="40"/></g><rect y="80" width="90" height="220"/></g></g>"##,
                990. - 300. * s
            )
        };
        let (first, second) = (at(1.02), at(0.6));
        let found = size_warnings(&[scene("s01", &first, &[])], &scene("s02", &second, &[]));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.starts_with("«dash» respecto a «shelly»"));
    }

    // Caso real: agacharse hecho aplastando una figura 100×100.
    #[test]
    fn a_stretched_piece_is_reported_and_a_slight_turn_is_not() {
        let at = |sx: f32, sy: f32| {
            format!(
                r##"<defs><g id="ana"><rect x="25" y="5" width="50" height="90"/></g></defs><use href="#ana" transform="translate(700 490) scale({sx} {sy})"/>"##
            )
        };
        let usual = at(3.4, 4.9);
        assert!(codes(&usual, &at(3.8, 5.0), &[]).is_empty());
        assert_eq!(codes(&usual, &at(4.4, 3.4), &[]), ["art_piece_deformed"]);
        assert!(codes(&usual, &at(4.4, 3.4), &["La tienda la aplasta"]).is_empty());
    }

    #[test]
    fn a_face_hidden_by_the_plan_is_not_probed() {
        let all = svg(EVEN, EVEN);
        let probes = face_probes(&scene("s01", &all, &["Ana se tapa la cara"]));
        assert_eq!(probes["faces"].as_array().unwrap().len(), 1);
        assert_eq!(probes["faces"][0]["who"], "luis");
        let html = with_face_probes("<body></body>".into(), &probes);
        assert!(html.contains("id=\"fy-faces\"") && html.ends_with("</body>"));
    }

    #[test]
    fn long_names_and_path_boxes_are_understood() {
        let c = Character::new("Sancho Panza");
        assert!(
            c.owns("sancho") && !c.owns("don") && Character::new("Don Quijote").owns("quijote")
        );
        assert_eq!(
            path_bounds("M10 10 h20 v-5 l5 5z"),
            Some([10., 5., 35., 10.])
        );
    }
}
