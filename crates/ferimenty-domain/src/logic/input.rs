//! ENT-1: único punto de validación y normalización de entradas externas (HTTP, MCP y CLI).
//!
//! Todo texto que cruza la frontera de confianza (idea, nombre, indicaciones, guion, beats,
//! nombres de personaje, ids, voz) pasa por aquí **al escribir**, nunca al leer: los proyectos ya
//! guardados siguen abriéndose aunque excedan un límite posterior. Los errores salen como
//! [`ValidationIssue`] (`SCHEMA_INVALID`, HTTP 422) con mensaje y `hint` accionables.
//!
//! Reglas:
//! - Se rechazan NUL y caracteres de control (`Cc`), salvo `\n` y `\t` en texto de bloque.
//!   `\r\n` se normaliza a `\n`; `U+2028/2029` se tratan como saltos de línea o se rechazan.
//! - Las marcas bidireccionales (RLO, LRO, isolates...), los espacios de ancho cero y los
//!   caracteres "tag" (`U+E0000..`) se rechazan en identificadores y se **eliminan** del texto de
//!   pantalla.
//! - El texto se normaliza a NFC y se recorta; los nombres colapsan espacios repetidos.
//! - Los límites son constantes documentadas ([`InputLimits::DEFAULT`]) y solo se pueden **bajar**
//!   ([`InputLimits::lowered_by`], [`install_limits`]).

// `ValidationIssue` es el tipo de error de todo el sistema (contrato); se produce una vez por entrada
// rechazada, nunca en un bucle caliente.
#![allow(clippy::result_large_err)]

use crate::model::{ProjectSettings, SceneDirection, ValidationIssue, VoiceRef};
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Límites por campo. Unidad: caracteres Unicode (puntos de código tras NFC) salvo `*_bytes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputLimits {
    /// Nombre del proyecto.
    pub project_name_chars: usize,
    /// Idea o prompt inicial.
    pub idea_chars: usize,
    /// Indicación libre del usuario (`restricciones_guion`).
    pub note_chars: usize,
    /// Un párrafo del guion enviado por un cliente.
    pub paragraph_chars: usize,
    /// Guion completo enviado por un cliente.
    pub script_total_chars: usize,
    /// Párrafos por guion.
    pub paragraphs_max: usize,
    /// Narración de un beat.
    pub beat_narration_chars: usize,
    /// Concepto de un beat.
    pub beat_concept_chars: usize,
    /// Nombre de personaje, lugar u objeto.
    pub entity_name_chars: usize,
    /// Personajes presentes por beat.
    pub entities_per_beat_max: usize,
    /// Beats por envío.
    pub beats_max: usize,
    /// Ids (proyecto, beat), tokens de estilo, slugs e idioma.
    pub id_chars: usize,
    /// Nombre de voz.
    pub voice_name_chars: usize,
    /// Énfasis por párrafo y longitud de cada uno.
    pub emphasis_max: usize,
    pub emphasis_chars: usize,
    /// Campos de texto de una dirección de escena (acción, composición, énfasis, ánimo...).
    pub direction_chars: usize,
    /// Indicación libre del usuario para una imagen (`SceneDirection.user_note`).
    pub user_note_chars: usize,
    /// Tonos y restricciones de catálogo por proyecto.
    pub catalog_slugs_max: usize,
    /// Tamaño serializado de una spec de escena.
    pub scene_spec_bytes: usize,
}

impl InputLimits {
    /// Valores por defecto. Un guion de 600 s a ~2,5 palabras/s son ~9000 caracteres; obras amplias llegan a
    /// 30 minutos o más. 80000 caracteres (~85 KB de JSON) cabe bajo el tope de 128 KiB de la petición HTTP.
    pub const DEFAULT: Self = Self {
        project_name_chars: 120,
        idea_chars: 12_000,
        note_chars: 1_500,
        paragraph_chars: 6_000,
        script_total_chars: 80_000,
        paragraphs_max: 200,
        beat_narration_chars: 3_000,
        beat_concept_chars: 160,
        entity_name_chars: 60,
        entities_per_beat_max: 12,
        beats_max: 200,
        id_chars: 64,
        voice_name_chars: 80,
        emphasis_max: 20,
        emphasis_chars: 60,
        catalog_slugs_max: 16,
        direction_chars: 600,
        user_note_chars: 400,
        scene_spec_bytes: 2 * 1024 * 1024,
    };

    /// Mínimo campo a campo: un valor mayor que el actual se ignora (solo hacia abajo).
    pub fn lowered_by(self, other: Self) -> Self {
        let m = |a: usize, b: usize| a.min(b);
        Self {
            project_name_chars: m(self.project_name_chars, other.project_name_chars),
            idea_chars: m(self.idea_chars, other.idea_chars),
            note_chars: m(self.note_chars, other.note_chars),
            paragraph_chars: m(self.paragraph_chars, other.paragraph_chars),
            script_total_chars: m(self.script_total_chars, other.script_total_chars),
            paragraphs_max: m(self.paragraphs_max, other.paragraphs_max),
            beat_narration_chars: m(self.beat_narration_chars, other.beat_narration_chars),
            beat_concept_chars: m(self.beat_concept_chars, other.beat_concept_chars),
            entity_name_chars: m(self.entity_name_chars, other.entity_name_chars),
            entities_per_beat_max: m(self.entities_per_beat_max, other.entities_per_beat_max),
            beats_max: m(self.beats_max, other.beats_max),
            id_chars: m(self.id_chars, other.id_chars),
            voice_name_chars: m(self.voice_name_chars, other.voice_name_chars),
            emphasis_max: m(self.emphasis_max, other.emphasis_max),
            emphasis_chars: m(self.emphasis_chars, other.emphasis_chars),
            catalog_slugs_max: m(self.catalog_slugs_max, other.catalog_slugs_max),
            direction_chars: m(self.direction_chars, other.direction_chars),
            user_note_chars: m(self.user_note_chars, other.user_note_chars),
            scene_spec_bytes: m(self.scene_spec_bytes, other.scene_spec_bytes),
        }
    }

    /// Lee `FERIMENTY_LIMIT_<CAMPO>` (por ejemplo `FERIMENTY_LIMIT_IDEA_CHARS=2000`). Los valores
    /// ausentes o no numéricos se ignoran; los mayores que el límite por defecto no suben nada.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Self {
        let mut l = Self::DEFAULT;
        let read = |name: &str, slot: &mut usize| {
            if let Some(v) = get(&format!("FERIMENTY_LIMIT_{name}"))
                .and_then(|s| s.trim().parse::<usize>().ok())
                .filter(|v| *v > 0)
            {
                *slot = v;
            }
        };
        read("PROJECT_NAME_CHARS", &mut l.project_name_chars);
        read("IDEA_CHARS", &mut l.idea_chars);
        read("NOTE_CHARS", &mut l.note_chars);
        read("PARAGRAPH_CHARS", &mut l.paragraph_chars);
        read("SCRIPT_TOTAL_CHARS", &mut l.script_total_chars);
        read("PARAGRAPHS_MAX", &mut l.paragraphs_max);
        read("BEAT_NARRATION_CHARS", &mut l.beat_narration_chars);
        read("BEAT_CONCEPT_CHARS", &mut l.beat_concept_chars);
        read("ENTITY_NAME_CHARS", &mut l.entity_name_chars);
        read("ENTITIES_PER_BEAT_MAX", &mut l.entities_per_beat_max);
        read("BEATS_MAX", &mut l.beats_max);
        read("ID_CHARS", &mut l.id_chars);
        read("VOICE_NAME_CHARS", &mut l.voice_name_chars);
        read("EMPHASIS_MAX", &mut l.emphasis_max);
        read("EMPHASIS_CHARS", &mut l.emphasis_chars);
        read("CATALOG_SLUGS_MAX", &mut l.catalog_slugs_max);
        read("DIRECTION_CHARS", &mut l.direction_chars);
        read("USER_NOTE_CHARS", &mut l.user_note_chars);
        read("SCENE_SPEC_BYTES", &mut l.scene_spec_bytes);
        Self::DEFAULT.lowered_by(l)
    }
}

static LIMITS: OnceLock<InputLimits> = OnceLock::new();

/// Límites vigentes del proceso: los de [`InputLimits::DEFAULT`] salvo que el arranque haya
/// instalado otros más bajos con [`install_limits`].
pub fn limits() -> InputLimits {
    LIMITS.get().copied().unwrap_or(InputLimits::DEFAULT)
}

/// Instala los límites del proceso (una sola vez, al arrancar). Nunca sube un límite por encima del
/// valor por defecto. Devuelve `false` si ya se había instalado alguno.
pub fn install_limits(requested: InputLimits) -> bool {
    LIMITS
        .set(InputLimits::DEFAULT.lowered_by(requested))
        .is_ok()
}

// ------------------------------------------------------------------------------------ texto

/// Forma del texto aceptado.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextKind {
    /// Una línea: nombres y conceptos. Sin saltos de línea ni tabuladores; colapsa espacios.
    Line,
    /// Varias líneas: idea, indicaciones y narración. Admite `\n` y `\t`.
    Block,
}

/// Resultado de limpiar un texto de pantalla.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cleaned {
    pub text: String,
    /// Marcas bidireccionales, espacios de ancho cero o caracteres "tag" eliminados.
    pub removed_invisible: usize,
}

/// Invisibles que se eliminan del texto de pantalla (y se rechazan en identificadores).
fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{061C}' | '\u{200B}' | '\u{200E}' | '\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{2069}'
        | '\u{FEFF}' | '\u{00AD}'
        | '\u{E0000}'..='\u{E007F}')
}

fn bad(code: &str, path: &str, message: String, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message,
        hint: Some(hint.into()),
        fix: None,
    }
}

fn too_long(path: &str, have: usize, max: usize) -> ValidationIssue {
    bad(
        "too_long",
        path,
        format!("{path} tiene {have} caracteres; el máximo es {max}"),
        &format!("acorta el texto a {max} caracteres o menos"),
    )
}

/// Limpia y valida un texto. `required`: rechaza el texto vacío tras recortar.
pub fn clean_text(
    path: &str,
    raw: &str,
    kind: TextKind,
    max_chars: usize,
    required: bool,
) -> Result<Cleaned, ValidationIssue> {
    // Corte barato antes de procesar: ningún texto aceptable pesa más de 8 bytes por carácter.
    if raw.len() > max_chars.saturating_mul(8).saturating_add(64) {
        return Err(too_long(path, raw.chars().count(), max_chars));
    }
    let mut removed = 0usize;
    let mut buf = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\u{2028}' | '\u{2029}' | '\r' if kind == TextKind::Block => buf.push('\n'),
            '\t' if kind == TextKind::Block => buf.push('\t'),
            c if c.is_control() => {
                return Err(bad(
                    "control_char",
                    path,
                    format!(
                        "{path} contiene un carácter de control no permitido (U+{:04X})",
                        c as u32
                    ),
                    if kind == TextKind::Line {
                        "usa una sola línea de texto, sin saltos ni caracteres de control"
                    } else {
                        "elimina los caracteres de control; solo se admiten saltos de línea y tabuladores"
                    },
                ));
            }
            '\u{2028}' | '\u{2029}' => {
                return Err(bad(
                    "control_char",
                    path,
                    format!("{path} contiene un salto de línea Unicode no permitido"),
                    "usa una sola línea de texto",
                ));
            }
            c if is_invisible(c) => removed += 1,
            c => buf.push(c),
        }
    }
    let normalized: String = buf.nfc().collect();
    let text = match kind {
        TextKind::Line => normalized.split_whitespace().collect::<Vec<_>>().join(" "),
        TextKind::Block => normalized.trim().to_string(),
    };
    let have = text.chars().count();
    if have > max_chars {
        return Err(too_long(path, have, max_chars));
    }
    if required && text.is_empty() {
        return Err(bad(
            "empty",
            path,
            format!("{path} no puede estar vacío"),
            "escribe un texto",
        ));
    }
    Ok(Cleaned {
        text,
        removed_invisible: removed,
    })
}

/// Atajo que acumula el error y devuelve el texto limpio (o el original si falló).
pub fn clean_into(
    issues: &mut Vec<ValidationIssue>,
    path: &str,
    raw: &str,
    kind: TextKind,
    max_chars: usize,
    required: bool,
) -> Cleaned {
    match clean_text(path, raw, kind, max_chars, required) {
        Ok(c) => c,
        Err(e) => {
            issues.push(e);
            Cleaned {
                text: raw.to_string(),
                removed_invisible: 0,
            }
        }
    }
}

/// Limpieza defensiva de texto que ya está guardado y se emite a un formato de salida (ASS,
/// listas de FFmpeg): los caracteres de control pasan a espacio y los invisibles se eliminan. No
/// valida ni recorta: es la última barrera por si el texto llegó sin pasar por [`clean_text`].
pub fn sanitize_display(s: &str) -> String {
    s.chars()
        .filter(|c| !is_invisible(*c))
        .map(|c| {
            if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

// ------------------------------------------------------------------------- identificadores

/// Identificador ASCII `[A-Za-z0-9._-]`, sin empezar por `.` ni contener `..`.
pub fn check_ident(path: &str, raw: &str, max_chars: usize) -> Result<(), ValidationIssue> {
    let ok = !raw.is_empty()
        && raw.chars().count() <= max_chars
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && !raw.starts_with('.')
        && !raw.contains("..");
    if ok {
        return Ok(());
    }
    let why = if raw.chars().any(is_invisible) {
        "contiene marcas bidireccionales o caracteres invisibles"
    } else {
        "solo admite letras ASCII, números, `.`, `_` y `-`"
    };
    Err(bad(
        "bad_id",
        path,
        format!("{path} no es un identificador válido: {why} (máximo {max_chars} caracteres)"),
        "usa el identificador que devolvió la API",
    ))
}

/// Id de proyecto (UUID u otro identificador seguro).
pub fn check_project_id(raw: &str) -> Result<(), ValidationIssue> {
    check_ident("/id", raw, limits().id_chars)
}

/// Id de beat: `b` más dígitos (`b01`, `b100`).
pub fn check_beat_id(path: &str, raw: &str) -> Result<(), ValidationIssue> {
    let ok = raw
        .strip_prefix('b')
        .is_some_and(|r| (1..=6).contains(&r.len()) && r.bytes().all(|c| c.is_ascii_digit()));
    if ok {
        Ok(())
    } else {
        Err(bad(
            "bad_beat_id",
            path,
            format!("{path} no es un id de beat válido"),
            "usa ids con formato b01, b02...",
        ))
    }
}

/// Ruta relativa y local (muestras de voz): sin `..`, sin raíz, sin barras invertidas ni esquemas.
pub fn check_relative_path(path: &str, raw: &str, max_chars: usize) -> Result<(), ValidationIssue> {
    let ok = !raw.is_empty()
        && raw.chars().count() <= max_chars
        && !raw.starts_with('/')
        && !raw.contains('\\')
        && !raw.contains(':')
        && !raw.contains('%')
        && raw.chars().all(|c| !c.is_control() && !is_invisible(c))
        && raw
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != "..");
    if ok {
        Ok(())
    } else {
        Err(bad(
            "bad_path",
            path,
            format!("{path} no es una ruta relativa segura"),
            "usa una ruta relativa sin `..`, sin `:` y sin barras invertidas",
        ))
    }
}

// ------------------------------------------------------------------------------- ajustes

/// Limpia los textos libres de los ajustes de un proyecto. Con `prev`, los campos que no cambian
/// respecto del proyecto guardado se dejan como están (el guardado antiguo no se revalida).
pub fn clean_settings(
    s: &mut ProjectSettings,
    prev: Option<&ProjectSettings>,
    issues: &mut Vec<ValidationIssue>,
) {
    let l = limits();
    if prev.is_none_or(|p| p.restricciones_guion != s.restricciones_guion) {
        s.restricciones_guion = clean_into(
            issues,
            "/ajustes/restricciones_guion",
            &s.restricciones_guion,
            TextKind::Block,
            l.note_chars,
            false,
        )
        .text;
    }
    if prev.is_none_or(|p| p.idioma != s.idioma) {
        issues.extend(check_ident("/ajustes/idioma", &s.idioma, 16).err());
    }
    if prev.is_none_or(|p| p.estilo.preset != s.estilo.preset) {
        issues.extend(check_ident("/ajustes/estilo/preset", &s.estilo.preset, l.id_chars).err());
    }
    if let Some(a) = &s.estilo.acento
        && prev.is_none_or(|p| p.estilo.acento != s.estilo.acento)
    {
        issues.extend(check_ident("/ajustes/estilo/acento", a, l.id_chars).err());
    }
    for (path, now, before) in [
        (
            "/ajustes/tonos_guion",
            &s.tonos_guion,
            prev.map(|p| &p.tonos_guion),
        ),
        (
            "/ajustes/restricciones_guion_catalogo",
            &s.restricciones_guion_catalogo,
            prev.map(|p| &p.restricciones_guion_catalogo),
        ),
    ] {
        if before == Some(now) {
            continue;
        }
        if now.len() > l.catalog_slugs_max {
            issues.push(bad(
                "too_many",
                path,
                format!(
                    "{path} tiene {} elementos; el máximo es {}",
                    now.len(),
                    l.catalog_slugs_max
                ),
                "quita elementos de la lista",
            ));
        }
        for (i, slug) in now.iter().enumerate() {
            issues.extend(check_ident(&format!("{path}/{i}"), slug, l.id_chars).err());
        }
    }
    if prev.is_none_or(|p| p.voz != s.voz) {
        match &mut s.voz {
            VoiceRef::Builtin(name) => {
                *name = clean_into(
                    issues,
                    "/ajustes/voz",
                    name,
                    TextKind::Line,
                    l.voice_name_chars,
                    true,
                )
                .text;
            }
            VoiceRef::Sample(path) => {
                issues.extend(check_relative_path("/ajustes/voz", path, 128).err());
            }
        }
    }
}

// ---------------------------------------------------------------------- guion y beats

/// Textos de un beat ya limpios. Cada campo es `None` si no se pasó (parches).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CleanBeat {
    pub narration: Option<String>,
    pub concept: Option<String>,
    pub characters: Option<Vec<String>>,
    pub removed_invisible: usize,
}

/// Limpia narración, concepto y personajes presentes de un beat (`prefix`: `""` o `/beats/3`).
pub fn clean_beat_fields(
    prefix: &str,
    narration: Option<&str>,
    concept: Option<&str>,
    characters: Option<&[String]>,
    issues: &mut Vec<ValidationIssue>,
) -> CleanBeat {
    let l = limits();
    let mut out = CleanBeat::default();
    if let Some(t) = narration {
        let c = clean_into(
            issues,
            &format!("{prefix}/texto_narracion"),
            t,
            TextKind::Block,
            l.beat_narration_chars,
            false,
        );
        out.removed_invisible += c.removed_invisible;
        out.narration = Some(c.text);
    }
    if let Some(t) = concept {
        let c = clean_into(
            issues,
            &format!("{prefix}/concepto"),
            t,
            TextKind::Line,
            l.beat_concept_chars,
            false,
        );
        out.removed_invisible += c.removed_invisible;
        out.concept = Some(c.text);
    }
    if let Some(names) = characters {
        let path = format!("{prefix}/personajes_presentes");
        if names.len() > l.entities_per_beat_max {
            issues.push(bad(
                "too_many",
                &path,
                format!(
                    "{path} tiene {} nombres; el máximo es {}",
                    names.len(),
                    l.entities_per_beat_max
                ),
                "reduce los personajes presentes del momento clave",
            ));
        }
        let cleaned = names
            .iter()
            .take(l.entities_per_beat_max.saturating_mul(2))
            .enumerate()
            .map(|(i, n)| {
                let c = clean_into(
                    issues,
                    &format!("{path}/{i}"),
                    n,
                    TextKind::Line,
                    l.entity_name_chars,
                    true,
                );
                out.removed_invisible += c.removed_invisible;
                c.text
            })
            .collect();
        out.characters = Some(cleaned);
    }
    out
}

/// Párrafo de guion limpio.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CleanParagraph {
    pub text: String,
    pub emphasis: Option<Vec<String>>,
}

/// Limpia un guion enviado por un cliente: cantidad de párrafos, longitud de cada uno, total y
/// énfasis. Devuelve los párrafos limpios y cuántos invisibles se eliminaron.
pub fn clean_script(
    paragraphs: &[(&str, Option<&[String]>)],
    issues: &mut Vec<ValidationIssue>,
) -> (Vec<CleanParagraph>, usize) {
    let l = limits();
    if paragraphs.len() > l.paragraphs_max {
        issues.push(bad(
            "too_many",
            "/paragraphs",
            format!(
                "el guion tiene {} párrafos; el máximo es {}",
                paragraphs.len(),
                l.paragraphs_max
            ),
            "agrupa la narración en menos párrafos",
        ));
    }
    let (mut out, mut removed, mut total) = (Vec::new(), 0usize, 0usize);
    for (i, (text, emphasis)) in paragraphs.iter().enumerate().take(l.paragraphs_max) {
        let c = clean_into(
            issues,
            &format!("/paragraphs/{i}/text"),
            text,
            TextKind::Block,
            l.paragraph_chars,
            false,
        );
        removed += c.removed_invisible;
        total += c.text.chars().count();
        let emphasis = emphasis.map(|list| {
            if list.len() > l.emphasis_max {
                issues.push(bad(
                    "too_many",
                    &format!("/paragraphs/{i}/emphasis"),
                    format!(
                        "el énfasis tiene {} elementos; el máximo es {}",
                        list.len(),
                        l.emphasis_max
                    ),
                    "deja solo las palabras clave",
                ));
            }
            list.iter()
                .take(l.emphasis_max)
                .enumerate()
                .map(|(j, w)| {
                    clean_into(
                        issues,
                        &format!("/paragraphs/{i}/emphasis/{j}"),
                        w,
                        TextKind::Line,
                        l.emphasis_chars,
                        false,
                    )
                    .text
                })
                .collect()
        });
        out.push(CleanParagraph {
            text: c.text,
            emphasis,
        });
    }
    if total > l.script_total_chars {
        issues.push(too_long("el guion", total, l.script_total_chars));
    }
    (out, removed)
}

// --------------------------------------------------------------------------- dirección

/// Limpia los textos de una dirección de escena escrita por el usuario o por un cliente MCP. Los
/// campos vacíos se conservan vacíos; la normalización semántica sigue en el playbook.
pub fn clean_direction(d: &mut SceneDirection, issues: &mut Vec<ValidationIssue>) -> usize {
    let l = limits();
    let mut removed = 0usize;
    let mut one = |issues: &mut Vec<ValidationIssue>,
                   path: &str,
                   text: &mut String,
                   kind: TextKind,
                   max: usize| {
        let c = clean_into(issues, path, text, kind, max, false);
        removed += c.removed_invisible;
        *text = c.text;
    };
    for (path, text) in [
        ("/action", &mut d.action),
        ("/focal_point", &mut d.focal_point),
        ("/composition", &mut d.composition),
    ] {
        one(issues, path, text, TextKind::Block, l.direction_chars);
    }
    for (path, text) in [
        ("/emphasis", &mut d.emphasis),
        ("/mood", &mut d.mood),
        ("/data_point", &mut d.data_point),
    ] {
        if let Some(t) = text {
            one(issues, path, t, TextKind::Block, l.direction_chars);
        }
    }
    if let Some(t) = &mut d.title {
        one(issues, "/title", t, TextKind::Line, 200);
    }
    if let Some(t) = &mut d.user_note {
        one(issues, "/user_note", t, TextKind::Block, l.user_note_chars);
    }
    if d.cast.len() > 6 {
        issues.push(bad(
            "too_many",
            "/cast",
            format!("/cast tiene {} figuras; el máximo es 6", d.cast.len()),
            "deja a lo sumo 6 personajes visibles",
        ));
    }
    for (i, f) in d.cast.iter_mut().enumerate().take(6) {
        one(
            issues,
            &format!("/cast/{i}/who"),
            &mut f.who,
            TextKind::Line,
            l.entity_name_chars,
        );
        one(
            issues,
            &format!("/cast/{i}/intent"),
            &mut f.intent,
            TextKind::Block,
            300,
        );
    }
    if d.props.len() > 8 {
        issues.push(bad(
            "too_many",
            "/props",
            format!("/props tiene {} elementos; el máximo es 8", d.props.len()),
            "deja a lo sumo 8 props",
        ));
    }
    for (i, p) in d.props.iter_mut().enumerate().take(8) {
        one(
            issues,
            &format!("/props/{i}"),
            p,
            TextKind::Line,
            l.entity_name_chars.max(80),
        );
    }
    if let Some(va) = &mut d.visual_action {
        one(
            issues,
            "/visual_action/subject",
            &mut va.subject,
            TextKind::Line,
            80,
        );
        one(
            issues,
            "/visual_action/verb",
            &mut va.verb,
            TextKind::Line,
            80,
        );
        for (path, text) in [
            ("/visual_action/metaphor", &mut va.metaphor),
            ("/visual_action/form", &mut va.form),
            ("/visual_action/place", &mut va.place),
            ("/visual_action/moment", &mut va.moment),
        ] {
            if let Some(t) = text {
                one(issues, path, t, TextKind::Line, 80);
            }
        }
        if let Some(t) = &mut va.prompt {
            one(
                issues,
                "/visual_action/prompt",
                t,
                TextKind::Block,
                l.direction_chars,
            );
        }
        if va.must_show.len() > 8 {
            issues.push(bad(
                "too_many",
                "/visual_action/must_show",
                format!(
                    "/visual_action/must_show tiene {} elementos; el máximo es 8",
                    va.must_show.len()
                ),
                "deja a lo sumo 8 elementos",
            ));
        }
        for (i, t) in va.must_show.iter_mut().enumerate().take(8) {
            one(
                issues,
                &format!("/visual_action/must_show/{i}"),
                t,
                TextKind::Line,
                80,
            );
        }
    }
    removed
}

// --------------------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn line(raw: &str) -> Result<Cleaned, ValidationIssue> {
        clean_text("/nombre", raw, TextKind::Line, 20, true)
    }

    #[test]
    fn rejects_nul_and_controls() {
        for raw in ["a\0b", "a\u{1b}[31m", "a\u{7f}", "a\u{85}b", "a\nb", "a\tb"] {
            let e = line(raw).unwrap_err();
            assert_eq!(e.code, "control_char", "{raw:?}");
            assert!(e.hint.is_some());
        }
        let ok = clean_text("/x", "a\r\nb\tc\u{2028}d", TextKind::Block, 50, true).unwrap();
        assert_eq!(ok.text, "a\nb\tc\nd");
        assert_eq!(
            clean_text("/x", "a\0", TextKind::Block, 50, true)
                .unwrap_err()
                .code,
            "control_char"
        );
    }

    #[test]
    fn bidi_and_invisibles_are_stripped_from_display_text() {
        let c = line("ab\u{202E}cd\u{200B}\u{2066}e\u{E0041}").unwrap();
        assert_eq!(c.text, "abcde");
        assert_eq!(c.removed_invisible, 4);
    }

    #[test]
    fn normalizes_nfc_trims_and_collapses_spaces() {
        // "é" descompuesta (e + U+0301) pasa a la forma compuesta.
        let c = line("  Jose\u{301}   Ruiz ").unwrap();
        assert_eq!(c.text, "José Ruiz");
        assert_eq!(c.text.chars().count(), 9);
    }

    #[test]
    fn enforces_length_empty_and_cheap_cut() {
        assert_eq!(line(&"a".repeat(21)).unwrap_err().code, "too_long");
        assert!(line(&"a".repeat(20)).is_ok());
        assert_eq!(line("   ").unwrap_err().code, "empty");
        let huge = "x".repeat(10_000_000);
        let e = line(&huge).unwrap_err();
        assert_eq!(e.code, "too_long");
        assert!(e.message.contains("máximo es 20"));
    }

    #[test]
    fn idents_are_ascii_allowlists() {
        assert!(check_ident("/id", "6f1e-aa_b.c", 64).is_ok());
        for raw in [
            "",
            "../../etc/passwd",
            "..%2f",
            "a/b",
            ".hidden",
            "a..b",
            "a\u{202E}b",
            "a b",
            "é",
            "a\0",
        ] {
            assert!(check_ident("/id", raw, 64).is_err(), "{raw:?}");
        }
        assert!(check_ident("/id", &"a".repeat(65), 64).is_err());
        assert!(check_beat_id("/b", "b01").is_ok());
        assert!(check_beat_id("/b", "b100").is_ok());
        for raw in ["", "b", "s01", "b0x", "b1234567", "B01", "../b01"] {
            assert!(check_beat_id("/b", raw).is_err(), "{raw:?}");
        }
    }

    #[test]
    fn relative_paths_reject_traversal_and_schemes() {
        assert!(check_relative_path("/p", "voces/mia.wav", 128).is_ok());
        for raw in [
            "/etc/passwd",
            "../x",
            "a/../b",
            "a//b",
            "C:\\x",
            "file:///x",
            "%2e%2e%2f",
            "a\\b",
            "",
        ] {
            assert!(check_relative_path("/p", raw, 128).is_err(), "{raw:?}");
        }
    }

    #[test]
    fn limits_only_go_down() {
        let up = InputLimits::from_lookup(|k| {
            (k == "FERIMENTY_LIMIT_IDEA_CHARS").then(|| "999999".to_string())
        });
        assert_eq!(up.idea_chars, InputLimits::DEFAULT.idea_chars);
        let down = InputLimits::from_lookup(|k| {
            (k == "FERIMENTY_LIMIT_IDEA_CHARS").then(|| "100".to_string())
        });
        assert_eq!(down.idea_chars, 100);
        assert_eq!(down.note_chars, InputLimits::DEFAULT.note_chars);
        let junk = InputLimits::from_lookup(|_| Some("abc".to_string()));
        assert_eq!(junk, InputLimits::DEFAULT);
    }
}
