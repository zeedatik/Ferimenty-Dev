//! Prompt del director de escena con módulos condicionales (FI.2.4 del plan de fidelidad).
//!
//! El director de siempre recibe `criterio_visual.md` + `director_escena.md`: ≈ 5 100 tokens de
//! sistema, de los que casi la mitad son secciones que solo aplican a algunos planos, contradicciones
//! entre reglas (catálogo cerrado frente a vocabulario libre, «cambia respecto de lo anterior» sin
//! lo anterior, lugar «del catálogo» frente a lugares de la historia) y ejemplos que solo cubren
//! personajes del catálogo (ver `docs/contratos/FIDELIDAD-AUDITORIA-PROMPTS.md`).
//!
//! La versión 2 (`FERIMENTY_SCENE_PROMPT_V2=1`, apagada por defecto) separa un **núcleo estable**
//! (`director_v2_nucleo.md`), seis **ejemplos** de temas distintos (`director_v2_ejemplos.md`) y
//! **módulos** que se inyectan solo cuando un disparador determinista del brief los pide. No toca el
//! contexto del mensaje: es la única variable de su vuelta de medición.

use crate::{asset_str, brief::fold};
use ferimenty_domain::{BeatType, SceneBrief, ShotKind};

/// Variable de entorno que activa el prompt v2 del director.
pub const PROMPT_V2_FLAG: &str = "FERIMENTY_SCENE_PROMPT_V2";

pub fn v2_enabled() -> bool {
    std::env::var(PROMPT_V2_FLAG).is_ok_and(|v| v == "1")
}

const PATH_WORDS: &[&str] = &[
    "camino",
    "ruta",
    "escalera",
    "escaleras",
    "puente",
    "sube",
    "suben",
    "baja",
    "bajan",
    "cruza",
    "cruzan",
    "avanza",
    "avanzan",
    "rueda",
    "ruedan",
    "pedalea",
    "carretera",
    "pasillo",
    "tren",
    "sendero",
    "rampa",
    "cuesta",
    "sigue",
];
const CREATURE_WORDS: &[&str] = &[
    "criatura",
    "monstruo",
    "dragon",
    "fantasma",
    "espiritu",
    "alien",
    "extraterrestre",
    "bestia",
    "robot",
    "maquina",
    "gigante",
    "duende",
    "sombra",
];
const RELATION_WORDS: &[&str] = &[
    "encima",
    "debajo",
    "dentro",
    "choca",
    "encaja",
    "atraviesa",
    "apoya",
    "monta",
    "cabalga",
    "sobre",
    "entre",
    "bloquea",
    "atasca",
];

fn mentions(narration: &[String], words: &[&str]) -> bool {
    narration.iter().any(|w| words.contains(&w.as_str()))
}

/// Los módulos que pide este brief, en un orden fijo.
pub fn director_modules(brief: &SceneBrief) -> Vec<&'static str> {
    let words: Vec<String> = brief
        .beat
        .narration
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(fold)
        .collect();
    let mut modules = Vec::new();
    if brief.beat.shot != ShotKind::Single {
        modules.push("montaje");
    }
    if brief.beat.kind == BeatType::Prop {
        modules.push("elipsis");
    }
    if mentions(&words, PATH_WORDS) {
        modules.push("recorrido");
    }
    if mentions(&words, CREATURE_WORDS) {
        modules.push("criatura");
    }
    if mentions(&words, RELATION_WORDS) {
        modules.push("relacion");
    }
    if brief
        .sequence
        .as_ref()
        .is_some_and(|sequence| !sequence.previous.is_empty())
    {
        modules.push("continuidad");
    }
    if crate::subject_class::enabled() {
        modules.push("clase");
    }
    modules
}

fn part(name: &str) -> &'static str {
    asset_str(&format!("prompts/director_v2_{name}.md"))
        .unwrap_or_else(|| panic!("falta el prompt director_v2_{name}"))
        .trim_end()
}

/// El prompt de sistema del director v2 para este brief: núcleo, ejemplos y los módulos que toquen.
pub fn director_system_v2(brief: &SceneBrief) -> String {
    let mut system = String::from(part("nucleo"));
    for module in director_modules(brief) {
        system.push_str("\n\n");
        system.push_str(part(&format!("mod_{module}")));
    }
    system.push_str("\n\n");
    system.push_str(part("ejemplos"));
    system.push('\n');
    system
}

/// Los archivos de un prompt v2, para medir su tamaño.
pub const V2_PARTS: &[&str] = &[
    "nucleo",
    "ejemplos",
    "mod_montaje",
    "mod_elipsis",
    "mod_recorrido",
    "mod_criatura",
    "mod_relacion",
    "mod_continuidad",
    "mod_clase",
];

pub fn v2_part(name: &str) -> &'static str {
    part(name)
}

/// Variable de entorno que activa el prompt v2 del dibujante (sin los ejemplos que el modelo copia).
pub const DRAWER_V2_FLAG: &str = "FERIMENTY_SCENE_DRAWER_V2";

pub fn drawer_v2_enabled() -> bool {
    std::env::var(DRAWER_V2_FLAG).is_ok_and(|v| v == "1")
}

/// El prompt de sistema del dibujante local. La v2 quita la media luna y la franja de ejemplo (el
/// 60 % de los dibujos libres del piloto S1 copiaba la ruta exacta de la media luna) y limita la
/// receta `obstructed-route` a un recorrido detenido por un objeto (se elegía en el 49 % de las
/// llamadas, también para un ajolote o una panadera).
pub fn drawer_system() -> String {
    let name = if drawer_v2_enabled() {
        "dibujante_escena_v2"
    } else {
        "dibujante_escena"
    };
    asset_str(&format!("prompts/{name}.md"))
        .unwrap_or_default()
        .to_string()
}
