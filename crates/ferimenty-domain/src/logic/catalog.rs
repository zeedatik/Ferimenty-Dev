//! Catálogos de tonos, restricciones y presets de estilo (docs/14 §2: `presets_tono_guion.py`,
//! `presets_estilo.py`). Los textos de tonos y restricciones son los del original, sin cambios.

use crate::model::ProjectSettings;

/// (slug, descripción). El orden es el del original.
pub const SCRIPT_TONES: &[(&str, &str)] = &[
    (
        "accion",
        "Ritmo trepidante: persecuciones, peleas, decisiones bajo presión de tiempo. Frases cortas en los momentos de tensión física.",
    ),
    (
        "misterio",
        "Información revelada por partes, pistas que el espectador nota pero no entiende del todo hasta más adelante. Preguntas abiertas que se sostienen varias escenas.",
    ),
    (
        "suspenso",
        "Anticipación constante de que algo malo va a pasar. Cliffhangers frecuentes, no solo al final del video.",
    ),
    (
        "fantasia",
        "Elementos mágicos, sobrenaturales o mundos que no siguen las reglas físicas normales, tratados como parte natural de la historia.",
    ),
    (
        "terror",
        "Atmósfera de amenaza latente, algo que acecha o no se entiende del todo. El miedo viene más de la incertidumbre que de la violencia explícita.",
    ),
    (
        "comedia",
        "Situaciones absurdas o irónicas, diálogos con humor, un tono que no se toma a sí mismo demasiado en serio.",
    ),
    (
        "drama",
        "Conflicto emocional real entre personajes, consecuencias que importan, decisiones difíciles sin salida fácil.",
    ),
    (
        "romance",
        "Tensión y conexión emocional entre personajes, deseo de cercanía, miradas y silencios que dicen tanto como el diálogo.",
    ),
    (
        "erotismo_sutil",
        "Atracción física y tensión romántica insinuada con elegancia -- sugerida, no explícita ni gráfica.",
    ),
    (
        "morbo",
        "Curiosidad por lo prohibido o incómodo: secretos oscuros, dilemas morales sin respuesta limpia, la sensación de 'no debería querer saber esto, pero quiero'.",
    ),
    (
        "crimen",
        "Investigación, delito, moralidad ambigua entre perseguidor y perseguido. Detalles concretos que hacen sentir realismo, no glamour gratuito.",
    ),
];

/// (slug, qué debe evitar el guion). El orden es el del original.
pub const SCRIPT_CONSTRAINTS: &[(&str, &str)] = &[
    (
        "sin_violencia_grafica",
        "sangre, heridas o violencia física explícita/gráfica",
    ),
    (
        "sin_gore",
        "mutilación, cuerpos mutilados o descripciones de tortura explícita",
    ),
    (
        "sin_menores",
        "personajes menores de edad en cualquier contexto romántico, sexual o de riesgo",
    ),
    (
        "sin_contenido_explicito",
        "descripciones sexuales explícitas (se permite tensión/insinuación, no gráfico)",
    ),
    (
        "sin_drogas",
        "consumo de drogas o alcohol como parte de la trama",
    ),
    (
        "sin_lenguaje_ofensivo",
        "insultos fuertes o lenguaje discriminatorio",
    ),
    ("sin_autolesion", "autolesión, suicidio o su glorificación"),
    (
        "sin_odio_discriminacion",
        "discurso de odio o discriminación por raza, género, religión u orientación",
    ),
    (
        "sin_personas_reales",
        "personas reales identificables (famosos, políticos, conocidos) como personajes",
    ),
    (
        "sin_actividad_ilegal_detallada",
        "instrucciones detalladas de actividades ilegales (armas, hacking, fabricación de sustancias)",
    ),
    (
        "sin_crueldad_animal",
        "crueldad o maltrato animal explícito",
    ),
    (
        "sin_spoilers_finales_tristes",
        "finales trágicos o sin resolución -- preferir cierre esperanzador o ambiguo",
    ),
];

pub fn tone_description(slug: &str) -> Option<&'static str> {
    SCRIPT_TONES
        .iter()
        .find(|(s, _)| *s == slug)
        .map(|(_, d)| *d)
}

/// Directriz breve de un tono: la primera oración de su descripción.
pub fn tone_directive(slug: &str) -> Option<&'static str> {
    let text = tone_description(slug)?;
    let end = text.find(". ").map_or(text.len(), |i| i + 1);
    Some(text[..end].trim_end())
}

pub fn constraint_description(slug: &str) -> Option<&'static str> {
    SCRIPT_CONSTRAINTS
        .iter()
        .find(|(s, _)| *s == slug)
        .map(|(_, d)| *d)
}

/// Junta las descripciones de los tonos pedidos con un espacio (en el orden pedido). Los slugs
/// desconocidos se ignoran en silencio, igual que el original (`descripcion_para_tonos`).
pub fn tones_description<S: AsRef<str>>(slugs: &[S]) -> String {
    slugs
        .iter()
        .filter_map(|s| tone_description(s.as_ref()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Igual para restricciones, separadas por ", " (`descripcion_para_restricciones`).
pub fn constraints_description<S: AsRef<str>>(slugs: &[S]) -> String {
    slugs
        .iter()
        .filter_map(|s| constraint_description(s.as_ref()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Restricciones de catálogo + texto libre, separadas por ", " (`_restricciones_combinadas`).
/// El texto libre se recorta; si queda vacío se omite (el original solo omitía la cadena vacía).
pub fn combined_constraints(s: &ProjectSettings) -> String {
    let mut parts: Vec<String> = Vec::new();
    let cat = constraints_description(&s.restricciones_guion_catalogo);
    if !cat.is_empty() {
        parts.push(cat);
    }
    let free = s.restricciones_guion.trim();
    if !free.is_empty() {
        parts.push(free.to_string());
    }
    parts.join(", ")
}

/// Slugs de tonos desconocidos (para validar peticiones; el original los ignoraba sin avisar).
pub fn unknown_tones<S: AsRef<str>>(slugs: &[S]) -> Vec<String> {
    slugs
        .iter()
        .map(|s| s.as_ref())
        .filter(|s| tone_description(s).is_none())
        .map(str::to_string)
        .collect()
}

/// Slugs de restricciones desconocidos.
pub fn unknown_constraints<S: AsRef<str>>(slugs: &[S]) -> Vec<String> {
    slugs
        .iter()
        .map(|s| s.as_ref())
        .filter(|s| constraint_description(s).is_none())
        .map(str::to_string)
        .collect()
}

/// Preset visual del original (`PRESETS_ESTILO`), conservado solo como referencia y migración: la
/// difusión ya no existe (docs/14 §2), los presets reales viven en `playbook/assets/styles`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyStylePreset {
    pub slug: &'static str,
    pub prefijo_positivo: &'static str,
    pub negativo_extra: &'static str,
    pub requisito_base_rostro: Option<&'static str>,
}

pub const LEGACY_STYLE_PRESETS: &[LegacyStylePreset] = &[
    LegacyStylePreset {
        slug: "stickman",
        prefijo_positivo: "simple stick figure style, minimalist",
        negativo_extra: "realistic anatomy, detailed muscles, skin texture, photorealistic, 3d render, photograph, sketchy pencil lines, portrait, close-up, formal wear, business suit, tie, glasses",
        requisito_base_rostro: Some("round white head with dot eyes, small mouth"),
    },
    LegacyStylePreset {
        slug: "realista",
        prefijo_positivo: "photorealistic, cinematic lighting, detailed, high quality photography, sharp focus",
        negativo_extra: "cartoon, illustration, drawing, anime, 3d render, unrealistic, line art",
        requisito_base_rostro: None,
    },
    LegacyStylePreset {
        slug: "anime",
        prefijo_positivo: "anime style illustration, cel shaded, vibrant colors, clean line art, japanese animation style",
        negativo_extra: "photorealistic, realistic skin texture, 3d render, western comic style",
        requisito_base_rostro: None,
    },
    LegacyStylePreset {
        slug: "animacion",
        prefijo_positivo: "3D animated cartoon style, pixar-like render, colorful, smooth shading, friendly character design",
        negativo_extra: "photorealistic, realistic skin texture, flat 2d illustration",
        requisito_base_rostro: None,
    },
    LegacyStylePreset {
        slug: "abstracto",
        prefijo_positivo: "abstract minimalist art, geometric shapes, bold flat colors, no realistic details, high contrast composition",
        negativo_extra: "photorealistic, realistic details, recognizable objects, human anatomy",
        requisito_base_rostro: None,
    },
];

pub fn legacy_style_preset(slug: &str) -> Option<&'static LegacyStylePreset> {
    LEGACY_STYLE_PRESETS.iter().find(|p| p.slug == slug)
}

/// Presets de estilo del núcleo (docs/14 §2): ids que debe resolver el playbook.
pub const CORE_STYLE_PRESETS: &[&str] = &[
    "simple-eficaz",
    "hud-dark",
    "flat-night",
    "comic-warm",
    "trazo-stickman",
    "pixel-retro",
];

/// Preset por defecto del proyecto.
pub const DEFAULT_STYLE_PRESET: &str = "simple-eficaz";

pub fn is_core_style_preset(slug: &str) -> bool {
    CORE_STYLE_PRESETS.contains(&slug)
}

/// Migra un preset del original al equivalente actual: `stickman` -> `simple-eficaz`; un id ya
/// actual se devuelve igual; los fotorrealistas/difusión se descartan (`None`).
pub fn migrate_legacy_style(slug: &str) -> Option<&'static str> {
    if slug == "stickman" {
        return Some("simple-eficaz");
    }
    CORE_STYLE_PRESETS.iter().copied().find(|p| *p == slug)
}
