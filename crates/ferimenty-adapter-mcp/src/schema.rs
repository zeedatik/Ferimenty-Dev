//! Catálogo y validación de los argumentos de las herramientas.

use ferimenty_domain::ValidationIssue;
use ferimenty_domain::logic::timeline::{
    BASE_VIDEO_PACE, MAX_DURATION_SEG, MAX_STORED_SPEED, MAX_USER_SPEED, MIN_DURATION_SEG,
};
use ferimenty_playbook::SCENE_SCHEMA;
use rmcp::model::{Tool, ToolAnnotations};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;

const DRAFT: &str = "https://json-schema.org/draft/2020-12/schema";
const STAGE: &[&str] = &["script", "segment", "voice", "scenes", "assemble"];
const EMOTION: &[&str] = &["neutral", "tension", "humor", "revelation", "calm"];
const PHASE: &[&str] = &[
    "gancho",
    "concepto",
    "mecanismo",
    "ejemplo",
    "peligro",
    "cierre",
];
const BEAT_TYPE: &[&str] = &[
    "title", "solo", "duo", "prop", "compare", "thought", "alert", "stat", "quote", "list", "cta",
];

fn object(required: &[&str], properties: &[(&str, Value)]) -> Value {
    let properties: Map<_, _> = properties
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    json!({"type": "object", "additionalProperties": false, "required": required, "properties": properties})
}

/// Tope del SVG de una ilustración: el mismo del saneador de fragmentos de la escena (16 KiB).
const SVG_MAX_BYTES: u32 = 16 * 1024;
const ART_MAX_BYTES: u32 = 400 * 1024;
const ASSETS_MAX_BYTES: u32 = 640 * 1024;

/// Movimiento de las piezas de una escena dibujada por la IA (`submit_scene_art`).
fn motion_schema() -> Value {
    let key = json!({"type":"object","additionalProperties":false,"required":["t"],"properties":{
        "t":{"type":"number","minimum":0,"maximum":1,"description":"fracción de la duración de la escena: 0 al empezar, 1 al terminar; crece de una clave a la siguiente"},
        "x":{"type":"number","description":"desplazamiento horizontal desde donde está dibujada la pieza, en unidades del viewBox (positivo a la derecha)"},
        "y":{"type":"number","description":"desplazamiento vertical en unidades del viewBox (positivo hacia abajo)"},
        "r":{"type":"number","description":"giro en grados alrededor del pivot"},
        "s":{"type":"number","minimum":0,"maximum":8,"description":"escala (1 = tamaño original)"},
        "o":{"type":"number","minimum":0,"maximum":1,"description":"opacidad"},
        "d":{"type":"number","minimum":0,"maximum":1,"description":"cuánto del trazo está dibujado (0 nada, 1 completo): para líneas, subrayados y contornos que se dibujan solos"}}});
    json!({"type":"object","additionalProperties":false,"properties":{
        "rig":ferimenty_playbook::rig_schema(),
        "entrance":{"type":"string","enum":["none","fade","rise","pop"],"default":"none",
            "description":"cómo entran los grupos de primer nivel. none (lo normal si pones pistas): todo está en su sitio y solo se mueve lo que digan las pistas"},
        "tracks":{"type":"array","maxItems":120,"items":{"type":"object","additionalProperties":false,"required":["target","keys"],"properties":{
            "target":{"type":"string","pattern":"^[A-Za-z][A-Za-z0-9_-]*$","description":"id de un elemento del SVG (cualquier <g> o forma con id, no solo los de primer nivel)"},
            "keys":{"type":"array","minItems":2,"maxItems":32,"items":key},
            "ease":{"type":"string","enum":["linear","out","in_out","back","spring"],"default":"out","description":"curva entre claves: out frena al llegar, back se pasa y vuelve, spring oscila y se asienta, linear para movimientos continuos"},
            "repeat":{"type":"integer","minimum":1,"maximum":30,"default":1,"description":"veces que se repite la pista en la escena: nubes que pasan, líneas de carretera, llamas, respiración"},
            "yoyo":{"type":"boolean","default":false,"description":"al repetir, ir y volver en vez de saltar al inicio"},
            "pivot":{"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":0,"maximum":1},"description":"punto fijo del giro y la escala dentro de la pieza ([0.5,0.5] centro; un brazo gira desde el hombro, p. ej. [0.1,0.1])"}}}}}})
}

/// Plan visual de una escena: lo que la IA decide ANTES de dibujar.
fn brief_schema() -> Value {
    json!({"type":"object","additionalProperties":false,
        "required":["scene_id","what_happens","place","shot","objects","motion","mood_and_light"],
        "properties":{
        "scene_id":{"type":"string","pattern":"^s[0-9]{1,10}$"},
        "what_happens":{"type":"string","maxLength":400,"description":"qué ocurre y qué se debe VER, una frase de 6 a 60 palabras con verbo (no el tema ni lo que se dice)"},
        "place":{"type":"string","maxLength":160,"description":"dónde ocurre: interior o exterior y rasgos del sitio"},
        "shot":{"type":"string","enum":["wide","medium","full_body","detail","top_down","low_angle","subjective"],
            "description":"wide: lugar entero con figuras pequeñas; medium: de la cintura para arriba; full_body: figuras de pies a cabeza actuando; detail: un objeto o una mano; top_down: desde arriba; low_angle: desde abajo (poder, amenaza); subjective: lo que ve un personaje"},
        "characters":{"type":"array","maxItems":8,"items":{"type":"object","additionalProperties":false,"required":["who","pose","body"],"properties":{
            "who":{"type":"string","maxLength":80},
            "pose":{"type":"string","maxLength":160,"description":"qué hace con el cuerpo: corre hacia la cámara, se sienta, señala, cae…"},
            "body":{"type":"string","enum":["full","half","bust"],"description":"cuánto del cuerpo se ve; una acción pide full o half"},
            "expression":{"type":"string","maxLength":80}}}},
        "objects":{"type":"array","minItems":1,"maxItems":12,"items":{"type":"string","maxLength":80},"description":"objetos o rasgos del lugar que cuentan la historia (la jeringa, el cartel de neón, la cámara de cine); al menos uno"},
        "motion":{"type":"array","minItems":2,"maxItems":10,"items":{"type":"object","additionalProperties":false,"required":["piece","action"],"properties":{
            "piece":{"type":"string","maxLength":80},
            "action":{"type":"string","maxLength":200,"description":"cómo y cuándo se mueve: entra corriendo por la izquierda al empezar, las cartas se reparten una a una…"}}}},
        "mood_and_light":{"type":"string","maxLength":160},
        "different_from_previous":{"type":"string","maxLength":300,"description":"en qué se distingue de la escena anterior (plano, lugar, composición); obligatorio desde la segunda escena"},
        "metaphor":{"type":"string","maxLength":200,"description":"opcional: imagen simbólica que refuerza la idea"},
        "before_after":{"type":"boolean","description":"true si esta escena es la SEGUNDA toma de la misma idea (antes y después, puerta abierta y luego cerrada, un contraste): puede repetir el plano y el lugar de la anterior, pero different_from_previous debe decir qué cambió"},
        "key_moment":{"type":"string","maxLength":120,"description":"si la escena es un momento imprescindible o mítico de algo real (la pelea del club, la alfombra roja), su nombre: exige más detalle (plano wide, full_body, low_angle, subjective o top_down; 3 piezas en movimiento, 3 objetos y luz descrita)"}}})
}

fn motion_brief_schema() -> Value {
    json!({"type":"object","additionalProperties":false,
        "required":["scene_id","story_context","movers","camera"],
        "properties":{
        "scene_id":{"type":"string","pattern":"^s[0-9]{1,10}$"},
        "staging":{"type":"object","additionalProperties":false,"description":"3D v2. Usa ids exactos de performance. En detail exige focus del objeto. Declara quién se desplaza y qué mano debe alcanzar un objeto.","properties":{
          "focus":{"type":"string","minLength":1,"maxLength":80},
          "travel":{"type":"array","maxItems":10,"items":{"type":"string","minLength":1,"maxLength":80}},
          "contacts":{"type":"array","maxItems":10,"items":{"type":"object","additionalProperties":false,"required":["actor","target"],"properties":{"actor":{"type":"string","minLength":1,"maxLength":80},"target":{"type":"string","minLength":1,"maxLength":80}}}}
        }},
        "story_context":{"type":"string","maxLength":500,"description":"qué pasa en la historia en este punto (qué pasó antes, qué cambia para los personajes) y por qué la escena se mueve como se mueve: de 8 a 60 palabras, con las palabras de ESTA escena"},
        "movers":{"type":"array","minItems":2,"maxItems":10,"items":{"type":"object","additionalProperties":false,
            "required":["piece","kind","what","why","when","amplitude"],"properties":{
            "piece":{"type":"string","maxLength":80,"description":"el id de la pieza del dibujo que se mueve (el grupo del personaje o del objeto); será el target de su pista"},
            "kind":{"type":"string","enum":["action","reaction","emotion","object","environment"],"description":"action: un personaje hace algo con el cuerpo; reaction: reacciona (retrocede, cae); emotion: expresa lo que siente (tiembla, respira hondo); object: un objeto se mueve; environment: lluvia, humo, luces, multitud"},
            "what":{"type":"string","maxLength":240,"description":"qué hace en concreto, hacia dónde y con qué: se lanza contra Frank y le hunde la mano en la cara"},
            "why":{"type":"string","maxLength":240,"description":"por qué se mueve así en la historia (qué siente, qué quiere, qué cambió justo antes); distinto de lo que hace"},
            "when":{"type":"string","enum":["start","middle","end","throughout"]},
            "amplitude":{"type":"string","enum":["small","medium","large"],"description":"small: un gesto (0,4 % del ancho o 2° o 0,02 de escala); medium: un movimiento claro (3 % o 10° o 0,08); large: se ve de lejos (8 % o 30° o 0,2)"}}}},
        "camera":{"type":"object","additionalProperties":false,"required":["kind"],"properties":{
            "kind":{"type":"string","enum":["hold","push_in","pull_back","pan_left","pan_right","tilt_up","tilt_down","shake"],"description":"se hace con una pista sobre un grupo `camera` que envuelve la escena"},
            "why":{"type":"string","maxLength":200,"description":"por qué se mueve la cámara (obligatorio si no es hold)"}}},
        "different_from_previous":{"type":"string","maxLength":300,"description":"en qué se distingue el movimiento del de la escena anterior; obligatorio desde la segunda"}}})
}

fn language() -> Value {
    json!({"type":"string","maxLength":35,"description":"Language of the finished video, e.g. en for English or es for Spanish. Use the language the user requests, even if the conversation is in a different language. Pass this same value to create_project."})
}

fn text(max: u32) -> Value {
    json!({"type": "string", "minLength": 1, "maxLength": max})
}

/// Velocidad sobre el ritmo normal; cambiarla solo obliga a reensamblar.
fn speed() -> Value {
    json!({"type":"number","minimum":1,"maximum":MAX_STORED_SPEED,
        "description":format!("Factor adicional al ritmo base de {BASE_VIDEO_PACE:.2}, hasta {MAX_USER_SPEED:.1} (un valor mayor se reproduce a ese máximo). Usa el speed sugerido en get_illustration_tasks para 3D. El valor 1 conserva el ritmo normal. Cambiarla solo requiere volver a ensamblar.")})
}

fn integer(min: u64, max: u64) -> Value {
    json!({"type": "integer", "minimum": min, "maximum": max})
}

fn choice(choices: &[&str]) -> Value {
    json!({"type": "string", "enum": choices})
}

fn sequence(items: Value, max: u32) -> Value {
    json!({"type": "array", "items": items, "minItems": 1, "maxItems": max})
}

fn aspect() -> Value {
    choice(&["9:16", "16:9", "1:1", "4:5"])
}

fn resolution() -> Value {
    object(
        &["width", "height"],
        &[
            ("width", integer(256, 3840)),
            ("height", integer(256, 3840)),
        ],
    )
}

/// Dirección de escena (contrato v7 + `user_note` del v9). Los textos largos no se rechazan aquí:
/// el validador de Rust los devuelve como avisos para no bloquear la edición manual.
fn direction() -> Value {
    object(
        &["action", "focal_point", "composition"],
        &[
            ("action", text(600)),
            ("focal_point", text(600)),
            ("composition", text(600)),
            ("title", text(200)),
            (
                "cast",
                json!({"type":"array","maxItems":6,"items":object(
                    &["who","intent","size"],
                    &[("who", text(80)), ("intent", text(300)),
                      ("size", choice(&["small","medium","large"]))])}),
            ),
            (
                "props",
                json!({"type":"array","items":text(80),"maxItems":8}),
            ),
            ("emphasis", text(600)),
            ("data_point", text(300)),
            ("mood", text(600)),
            ("user_note", text(400)),
            ("visual_action", visual_action()),
        ],
    )
}

/// Acción visual (contrato v10): el prompt de la imagen. `prompt` es la línea editable
/// («Sujeto: verbo. Como: ... Mostrar: a, b.»); `resolved` es de solo lectura y se ignora al escribir.
fn visual_action() -> Value {
    object(
        &[],
        &[
            ("subject", text(80)),
            ("verb", text(80)),
            ("metaphor", text(80)),
            (
                "must_show",
                json!({"type":"array","items":text(80),"maxItems":8}),
            ),
            ("shot", choice(&["general", "medio", "detalle"])),
            ("source", choice(&["model", "user", "template"])),
            ("prompt", text(600)),
            (
                "resolved",
                json!({"type":"array","items":{"type":"object"}}),
            ),
        ],
    )
}

fn script() -> Value {
    sequence(
        object(
            &["text", "emotion", "phase"],
            &[
                ("text", text(6000)),
                ("emotion", choice(EMOTION)),
                ("phase", choice(PHASE)),
                (
                    "emphasis",
                    json!({"type":"array", "items":text(120), "maxItems":60}),
                ),
            ],
        ),
        200,
    )
}

fn beats() -> Value {
    sequence(
        object(
            &["narration", "concept", "type", "emotion", "phase"],
            &[
                (
                    "beat_id",
                    json!({"type":"string", "pattern":"^b[0-9]{2,10}$"}),
                ),
                ("narration", text(3000)),
                ("concept", text(500)),
                ("type", choice(BEAT_TYPE)),
                ("emotion", choice(EMOTION)),
                ("phase", choice(PHASE)),
                (
                    "characters",
                    json!({"type":"array", "items":text(80), "maxItems":60}),
                ),
            ],
        ),
        200,
    )
}

pub(crate) fn document_schema(name: &str) -> Option<Value> {
    let mut schema = match name {
        "script" => object(&["paragraphs"], &[("paragraphs", script())]),
        "beats" => object(&["beats"], &[("beats", beats())]),
        _ => return None,
    };
    schema["$schema"] = json!(DRAFT);
    Some(schema)
}

type Catalog = BTreeMap<&'static str, (Tool, jsonschema::Validator)>;
static CATALOG: LazyLock<Catalog> = LazyLock::new(build);

/// ¿La herramienta solo lee? (anotación `readOnlyHint` del catálogo).
pub(crate) fn is_read_only(name: &str) -> bool {
    CATALOG
        .get(name)
        .and_then(|(tool, _)| tool.annotations.as_ref())
        .and_then(|a| a.read_only_hint)
        .unwrap_or(false)
}

pub(crate) fn tools() -> Vec<Tool> {
    CATALOG.values().map(|(tool, _)| tool.clone()).collect()
}

pub(crate) fn check(name: &str, arguments: &Value) -> Option<Result<(), Vec<ValidationIssue>>> {
    let (_, validator) = CATALOG.get(name)?;
    let issues: Vec<_> = validator
        .iter_errors(arguments)
        .take(12)
        .map(|e| {
            let mut path = e.instance_path().to_string();
            use jsonschema::error::ValidationErrorKind;
            let field = match e.kind() {
                ValidationErrorKind::Required { property } => property.as_str(),
                ValidationErrorKind::AdditionalProperties { unexpected } => {
                    unexpected.first().map(String::as_str)
                }
                _ => None,
            };
            if let Some(field) = field {
                path.push('/');
                path.push_str(&field.replace('~', "~0").replace('/', "~1"));
            }
            ValidationIssue {
                code: "schema".into(),
                path,
                message: format!("Argumento inválido ({})", e.schema_path()),
                hint: Some(
                    "Consulta inputSchema de esta herramienta y ajusta el argumento indicado."
                        .into(),
                ),
                fix: None,
            }
        })
        .collect();
    Some(if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    })
}

#[derive(Clone, Copy)]
enum Effect {
    Read,
    Add,
    /// Cambia el proyecto sin borrar nada (guarda una versión nueva o rehace una etapa): no es destructiva.
    Change,
    /// Como `Change`, pero repetirla con los mismos argumentos deja el mismo resultado.
    Set,
    /// Puede invalidar o reemplazar trabajo hecho: los clientes piden aprobación.
    Write,
    RepeatableWrite,
}

fn build() -> Catalog {
    use Effect::*;
    let mut catalog = BTreeMap::new();
    let mut add = |name,
                   description,
                   effect,
                   project: bool,
                   scene: bool,
                   required: &[&str],
                   props: &[(&str, Value)]| {
        let mut required = required.to_vec();
        let mut props = props.to_vec();
        if project {
            required.push("project_id");
            props.push((
                "project_id",
                json!({"type":"string", "pattern":"^[a-zA-Z0-9_-]{1,100}$"}),
            ));
        }
        if scene {
            required.push("scene_id");
            props.push((
                "scene_id",
                json!({"type":"string", "pattern":"^s[0-9]{1,10}$"}),
            ));
        }
        let mut schema = object(&required, &props);
        schema["$schema"] = json!(DRAFT);
        let mut validation = schema.clone();
        if name == "define_art_assets" {
            validation["oneOf"] = json!([{"required":["svg"]},{"required":["from_cast"]}]);
        }
        if name == "submit_scene_art" {
            validation["oneOf"] = json!([
                {"required":["svg"],"not":{"required":["refresh_assets"]}},
                {"required":["refresh_assets","expected_version"],"not":{"anyOf":[{"required":["svg"]},{"required":["motion"]}]}}
            ]);
        }
        // O se entrega o se quita.
        if name == "submit_story_3d" {
            validation["oneOf"] = json!([
                {"required":["design"],"not":{"required":["remove"]}},
                {"required":["remove"],"properties":{"remove":{"const":true}},"not":{"required":["design"]}}
            ]);
        }
        if name == "submit_scene_3d" {
            validation["oneOf"] = json!([
                {"required":["scene_id","document"],"not":{"anyOf":[{"required":["remove"]},{"required":["scenes"]}]}},
                {"required":["scene_id","remove"],"properties":{"remove":{"const":true}},"not":{"anyOf":[{"required":["document"]},{"required":["scenes"]}]}},
                {"required":["scenes"],"not":{"anyOf":[{"required":["scene_id"]},{"required":["document"]},{"required":["remove"]}]}},
                {"required":["review_token"],"not":{"anyOf":[{"required":["document"]},{"required":["scenes"]},{"required":["remove"]}]}}
            ]);
        }
        if name == "submit_montage" {
            validation["oneOf"] = json!([
                {"required":["montage"]},{"required":["montage_file"]},
                {"required":["remove"],"properties":{"remove":{"const":true}}}
            ]);
        }
        if name == "preview_scene_3d" {
            validation["oneOf"] = json!([{"required":["scene_id"]},{"required":["scene_ids"]}]);
        }
        if schema["properties"].get("spec").is_some() {
            let mut scene_schema: Value =
                serde_json::from_str(SCENE_SCHEMA).expect("esquema de escena embebido");
            for key in ["$schema", "$id", "$defs"] {
                if let Some(value) = scene_schema.as_object_mut().unwrap().remove(key)
                    && key == "$defs"
                {
                    schema[key] = value;
                }
            }
            schema["properties"]["spec"] = scene_schema;
            // App emite rutas, sugerencias y autofix del compilador para el documento de escena.
            validation["properties"]["spec"] = json!(true);
        }
        let validator = jsonschema::validator_for(&validation).expect("esquema MCP válido");
        let annotations = ToolAnnotations::new()
            .read_only(matches!(effect, Read))
            .destructive(matches!(effect, Write | RepeatableWrite))
            .idempotent(matches!(effect, Read | Set | RepeatableWrite))
            .open_world(false);
        let tool = Tool::new(name, description, schema.as_object().unwrap().clone())
            .with_annotations(annotations);
        catalog.insert(name, (tool, validator));
    };
    let version = || integer(1, u64::MAX);
    let level = || choice(&["schema", "full"]);
    add(
        "create_project",
        "Crea un proyecto local y devuelve su identificador y el siguiente paso. ANTES de llamarla, llama a get_video_options y presenta juntas las decisiones, confirma las indicaciones previas y pregunta solo lo que falte. Si responde, envía decisions=confirmed_by_user y asked con los ids preguntados. Envía decisions=confirmed_by_user si respondió, o decisions=delegated_by_user si te dijo que decidas tú y cuéntale después qué elegiste.",
        Add,
        false,
        false,
        &["title", "target_seconds", "aspect", "decisions"],
        &[
            (
                "decisions",
                json!({"type":"string","enum":["confirmed_by_user","delegated_by_user"],
                "description":"confirmed_by_user: la persona respondió las preguntas del proyecto. delegated_by_user: la persona te pidió que decidieras tú. No la envíes sin haber preguntado."}),
            ),
            (
                "asked",
                json!({"type":"array","uniqueItems":true,"maxItems":12,
                "items":{"type":"string","enum":["topic","duration","aspect","voice","style","scenes","subtitles","ai_mode","work_detail","visual_tier","also_language","animation"]},
                "description":"Las decisiones que confirmó la persona, incluidas las que ya había indicado (ids de get_video_options.questions). Con decisions=confirmed_by_user deben estar todas: topic, duration, aspect, voice, style, scenes, subtitles y ai_mode, más animation cuando get_video_options la pregunta (hay 3D)."}),
            ),
            (
                "voice_mode",
                json!({"type":"string","enum":["narrador","personajes"],
                "description":"narrador: una sola voz en off, como un cuentacuentos o un presentador, que también cuenta lo que dicen los personajes. personajes: cada personaje con su propia voz."}),
            ),
            (
                "ai_mode",
                json!({"type":"string","enum":["hibrido","optimizado","detallado"],"default":"hibrido",
                "description":"hibrido: todo con la IA local y mejoras tú las escenas que la persona marque. optimizado: la IA local hace casi todo y tú ilustras. detallado: tú escribes el guion y haces las imágenes."}),
            ),
            ("style_description", text(800)),
            (
                "cast_from_project",
                json!({"type":"string","pattern":"^[a-zA-Z0-9_-]{1,100}$","description":"Para una continuación, copia el reparto visual del proyecto elegido. Mantén los nombres y consulta visual_cast en get_illustration_tasks."}),
            ),
            (
                "my_style_id",
                json!({"type":"string","pattern":"^[0-9a-fA-F]{32}$",
                "description":"id de un estilo guardado por la persona (list_my_styles): su descripción y sus imágenes de referencia pasan al proyecto. No se combina con style_description."}),
            ),
            ("title", text(300)),
            ("topic", text(8000)),
            (
                "tone",
                json!({"type":"string","maxLength":100,
                "description": format!("Tono del guion. Es libre: escribe el que quieras (ternura, sarcasmo, épico...). Los del catálogo ajustan el escritor: {}.",
                    ferimenty_domain::logic::catalog::SCRIPT_TONES.iter().map(|(slug, _)| *slug).collect::<Vec<_>>().join(", "))}),
            ),
            (
                "target_seconds",
                json!({"type":"number", "minimum":MIN_DURATION_SEG, "maximum":MAX_DURATION_SEG}),
            ),
            ("video_speed", speed()),
            ("aspect", aspect()),
            ("resolution", resolution()),
            ("subtitles", choice(&["karaoke", "none"])),
            ("style_preset", text(100)),
            ("language", language()),
            ("target_beats", integer(3, 200)),
            (
                "rhythm_seconds",
                json!({"type":"number","minimum":1.5,"maximum":30,
                "description":"Una imagen cada tantos segundos (ritmo): N = round(target_seconds / rhythm_seconds), de 3 a 200. No se combina con target_beats ni auto_scenes."}),
            ),
            (
                "auto_scenes",
                json!({"type":"boolean","description":"El segmentador decide cuántas escenas hay entre un mínimo y un máximo según la riqueza visual; en videos de menos de 30 s las tomas salen de las frases del guion y es lo recomendado. No se combina con target_beats ni rhythm_seconds."}),
            ),
            (
                "effort",
                json!({"type":"string","enum":["low","medium","high"],"default":"low",
                "description":"Esfuerzo del guion con el LLM interno: low (rápido), medium (razona antes de escribir) o high (más razonamiento y revisiones). Solo cambia el guion; las escenas se generan igual."}),
            ),
            (
                "story_depth",
                json!({"type":"string","enum":["low","medium","high"],
                "description":"Profundidad de la historia: low (breve), medium (equilibrada), high (a fondo). Ajusta el desarrollo y las palabras objetivo dentro de la duración elegida."}),
            ),
            (
                "work_detail",
                json!({"type":"string","enum":["low","medium","high"],
                "description":"SOLO si el video cuenta una obra o hecho que ya existe (película, serie, libro, juego, suceso): cuánto detallarlo. low = lo esencial (3 a 5 momentos clave), medium = la historia completa (6 a 10), high = a fondo, con la cadena causal (10 a 20). Es la respuesta de la persona a options.work_detail; con ella el servidor revisa cuántos momentos clave marca tu plan."}),
            ),
            (
                "voice_id",
                json!({"type":"string","maxLength":120,
                "description":"Voz del proyecto (voice_id de list_voices o de get_video_options). Se fija AL CREAR el proyecto: después de aprobar el guion ya no se puede cambiar. La respuesta devuelve la voz resuelta (voice.resolved_voice_id)."}),
            ),
            (
                "visual_tier",
                json!({"type":"string","enum":["standard","cinematic"],
                "description":"Techo visual de lo que dibuja la IA de pago. standard: formas, degradados, máscaras (96 KB y 600 elementos por escena). cinematic: además filtros acotados (brillo, desenfoque de profundidad, grano, lluvia, ruido, luz), patrones, mezcla de capas y PNG locales con transparencia, hasta 400 KiB y 3000 elementos por escena y 120 pistas de movimiento; tarda más y gasta más del plan de la persona. Solo si la persona lo quiere (options.questions[visual_tier])."}),
            ),
            (
                "local_vision",
                json!({"type":"boolean",
                "description":"Revisa con un modelo de visión local (Ollama) cada captura de las escenas automáticas y avisa de cabezas cortadas, manos o figuras flotando. Solo advierte. Úsalo solo si la persona lo pide; consulta get_video_options.readiness.local_vision."}),
            ),
            (
                "local_diffusion",
                json!({"type":"boolean",
                "description":"Genera con difusión local (Stable Diffusion, solo macOS con Apple Silicon y con el entorno preparado) el paisaje de fondo de las escenas automáticas. Es lenta. Úsalo solo si la persona lo pide y get_video_options.readiness.local_diffusion es true."}),
            ),
            (
                "also_languages",
                json!({"type":"array","uniqueItems":true,"maxItems":1,"items":{"type":"string","enum":["es","en"]},
                "description":"Otro idioma en el que la persona quiere también el mismo video (distinto de language). Solo si lo pidió (options.questions[also_language]). Al terminar de ensamblar, con solo IA local la app lo crea sola; con IA de pago tú lo creas con create_language_variant."}),
            ),
            (
                "script_mode",
                json!({"type":"string","enum":["fast","thinking"],
                "description":"Alias heredado de effort: fast = low, thinking = medium. Se ignora si se envía effort."}),
            ),
            (
                "scene_authoring",
                json!({"type":"string","enum":["single","two_stage"],
                "description":"Cómo autora las escenas el LLM interno: una llamada por escena o dirección y spec en dos etapas."}),
            ),
            (
                "render_engine",
                json!({"type":"string","enum":["static_png","animated_html"],"default":"static_png",
                "description":"Motor de render del video: static_png (una imagen por escena, zoom y desplazamiento con FFmpeg) o animated_html (la escena se anima con entrada, énfasis del héroe y cámara; cuesta cerca del doble de tiempo de render). Los proyectos antiguos siguen en static_png."}),
            ),
            (
                "animation",
                json!({"type":"string","enum":["2d","3d"],
                "description":"Respuesta a «¿Animación en 2D o en 3D?». 3d solo con IA de pago (ai_mode optimizado o detallado) y render_engine=animated_html; 2d ensambla sin gastar cupo 3D."}),
            ),
            ("client_request_id", text(128)),
        ],
    );
    add(
        "list_projects",
        "Lista proyectos locales.",
        Read,
        false,
        false,
        &[],
        &[],
    );
    add(
        "get_project_status",
        "Consulta estado, obsolescencia, trabajo activo y próximos pasos.",
        Read,
        true,
        false,
        &[],
        &[],
    );
    add(
        "delete_project",
        "Elimina un proyecto y sus archivos con confirmación explícita del usuario.",
        RepeatableWrite,
        true,
        false,
        &["confirm"],
        &[("confirm", json!({"type":"boolean", "const":true}))],
    );
    add(
        "reopen_from",
        "Reabre una etapa e invalida el material dependiente.",
        RepeatableWrite,
        true,
        false,
        &["stage"],
        &[("stage", choice(STAGE))],
    );
    add(
        "run_stage",
        "Lanza una etapa con los adaptadores de Ferimenty; para guion, segmentación y escenas usa su LLM. Con stage=script y memory_only=true vuelve a extraer la memoria del guion sin cambiar el texto.",
        Change,
        true,
        false,
        &["stage"],
        &[
            ("stage", choice(STAGE)),
            (
                "memory_only",
                json!({"type":"boolean","default":false,
                "description":"Solo con stage=script: repite la extracción de memoria sobre la versión aprobada (o la última) sin reescribir el guion."}),
            ),
        ],
    );
    add(
        "run_all",
        "Lanza el pipeline con los adaptadores de Ferimenty y devuelve un trabajo.",
        Change,
        true,
        false,
        &[],
        &[("force_approve", json!({"type":"boolean", "default":false}))],
    );
    for (name, description, effect) in [
        (
            "get_job",
            "Consulta progreso, estado y resultado de un trabajo. Con wait_seconds (hasta 50) responde en cuanto termina o falla: úsalo en lugar de sleep.",
            Read,
        ),
        (
            "cancel_job",
            "Solicita la cancelación cooperativa del trabajo indicado.",
            Set,
        ),
    ] {
        add(
            name,
            description,
            effect,
            false,
            false,
            &["job_id"],
            &if name == "get_job" {
                vec![("job_id", text(100)), ("wait_seconds", integer(0, 50))]
            } else {
                vec![("job_id", text(100))]
            },
        );
    }
    add(
        "write_script",
        "Guarda y valida un guion escrito por el cliente. Revisa el informe antes de aprobarlo.",
        Change,
        true,
        false,
        &["paragraphs"],
        &[("paragraphs", script()), ("expected_version", version())],
    );
    add(
        "read_script",
        "Lee la última versión del guion o la versión indicada.",
        Read,
        true,
        false,
        &[],
        &[("version", integer(1, u64::from(u32::MAX)))],
    );
    add(
        "approve_script",
        "Aprueba la versión revisada del guion.",
        RepeatableWrite,
        true,
        false,
        &["script_version"],
        &[("script_version", integer(1, u64::from(u32::MAX)))],
    );
    add(
        "approve_visual_sample",
        "Registra que LA PERSONA aprobó la muestra visual (cara, vestuario y movimiento de los personajes). En temas reales solo se dibujan 3 escenas de muestra hasta que esto ocurra, y assemble_video no corre sin ello. Enséñale primero get_contact_sheet y espera su respuesta; no la apruebes tú.",
        RepeatableWrite,
        true,
        false,
        &[],
        &[],
    );
    add(
        "define_beats",
        "Entrega beats en orden con la narración aprobada y dentro del máximo de imágenes del proyecto.",
        Change,
        true,
        false,
        &["beats"],
        &[("beats", beats()), ("expected_version", version())],
    );
    add(
        "list_scene_templates",
        "Lista plantillas compatibles con un preset de estilo.",
        Read,
        false,
        false,
        &[],
        &[("style_preset", text(100))],
    );
    add(
        "submit_scene_spec",
        "Valida y guarda la SceneSpec del cliente. Usa full para validar el render y capturar el PNG.",
        Change,
        true,
        true,
        &["spec"],
        &[
            ("spec", json!({})),
            ("level", level()),
            ("expected_version", version()),
        ],
    );
    add(
        "validate_scene",
        "Valida una escena guardada. full comprueba el render y sus métricas.",
        Read,
        true,
        true,
        &["level"],
        &[("level", level())],
    );
    add(
        "capture_scene_png",
        "Captura la escena guardada; scale=1 guarda el PNG que utilizará el ensamble.",
        Change,
        true,
        true,
        &[],
        &[("scale", integer(1, 2))],
    );
    add(
        "get_illustration_tasks",
        "Lista las escenas que debes ilustrar según el modo del proyecto (híbrido: solo las marcadas, con su motivo; optimizado y detallado: todas), con el estilo propio de la persona y las reglas del dibujo.",
        Read,
        true,
        false,
        &[],
        &[],
    );
    add(
        "mark_scenes",
        "Marca las escenas que la persona quiere mejorar (reemplaza las marcas manuales; las automáticas las pone la app con su motivo).",
        Set,
        true,
        false,
        &["scene_ids"],
        &[(
            "scene_ids",
            json!({"type":"array","maxItems":60,"uniqueItems":true,
                   "items":{"type":"string","pattern":"^s[0-9]{1,10}$"}}),
        )],
    );
    add(
        "review_script",
        "REVISA tu propio guion como lo haría un crítico exigente, ANTES de mostrárselo a la persona. Puntúa los siete criterios de 0 a 2 (gancho, protagonista, conflicto_apuestas, arco, cierre, desarrollo, ritmo_claridad): 2 = sólido, 1 = aceptable con peros, 0 = falta o falla. El servidor calcula la nota (0 a 10) y los vetos (sin protagonista con nombre propio o sin gancho en la primera frase no se aprueba). Nombra al menos dos debilidades CONCRETAS aunque apruebes (un gancho flojo, un tramo lento, un dato sin verificar, un final apresurado). Si es un tema real, verifica hechos y fechas y revisa que estén los momentos imprescindibles. Si la nota queda por debajo del umbral o hay veto, reescribe con write_script atendiendo tus debilidades y vuelve a revisar; no se lo muestres a la persona hasta aprobar tu propia revisión. La revisión queda guardada como evaluación de esa versión del guion.",
        Change,
        true,
        false,
        &["criteria", "weaknesses"],
        &[
            (
                "criteria",
                json!({"type":"object","additionalProperties":false,
                "required":["gancho","protagonista","conflicto_apuestas","arco","cierre","desarrollo","ritmo_claridad"],
                "properties":{
                    "gancho":{"type":"integer","minimum":0,"maximum":2},
                    "protagonista":{"type":"integer","minimum":0,"maximum":2},
                    "conflicto_apuestas":{"type":"integer","minimum":0,"maximum":2},
                    "arco":{"type":"integer","minimum":0,"maximum":2},
                    "cierre":{"type":"integer","minimum":0,"maximum":2},
                    "desarrollo":{"type":"integer","minimum":0,"maximum":2},
                    "ritmo_claridad":{"type":"integer","minimum":0,"maximum":2}}}),
            ),
            (
                "weaknesses",
                json!({"type":"array","minItems":2,"maxItems":8,"items":{"type":"string","maxLength":300}}),
            ),
            ("comments", text(1200)),
        ],
    );
    add(
        "submit_story_memory",
        "Entrega la memoria de la historia: quién es el protagonista y cada personaje con su ASPECTO (si es real, el verificado: pelo, ojos, edad, ropa característica), los lugares con su luz y sus objetos, los objetos que se repiten, el tono y los motivos. Es lo que la persona ve en «Memoria del guion» y lo que debes usar al ilustrar; sustituye a la extracción automática de un modelo pequeño, que se equivoca. Hazlo al aprobar el guion y antes de planear las escenas. Marca inferred=true en lo que no verificaste. OBLIGATORIO research: si el tema es real, ya debes haber buscado en la web el aspecto y pasar las fuentes; sin eso plan_scene_visuals, define_art_assets y submit_scene_art se rechazan.",
        Change,
        true,
        false,
        &["protagonist", "research"],
        &[
            (
                "research",
                json!({"type":"object","required":["real_subject"],"additionalProperties":false,"properties":{
                "real_subject":{"type":"boolean","description":"true si el video muestra personas, personajes de una película/serie/juego, marcas, lugares o hechos que existen. Si es true, busca en la web ANTES y entrega al menos 2 fuentes https."},
                "sources":{"type":"array","maxItems":30,"items":{"type":"object","required":["subject","url"],"additionalProperties":false,"properties":{
                "subject":{"type":"string","maxLength":120},"url":{"type":"string","maxLength":500}}}},
                "subjects":{"type":"array","maxItems":24,"description":"Una ficha por personaje que se dibuja (protagonista incluido): cómo se VE en la obra. El reparto de actores no basta.","items":{"type":"object","required":["name","hair","eyes","outfit","source_url"],"additionalProperties":false,"properties":{
                "name":{"type":"string","maxLength":120},"hair":{"type":"string","maxLength":200},"eyes":{"type":"string","maxLength":120},
                "outfit":{"type":"string","maxLength":300},"source_url":{"type":"string","maxLength":500}}}}}}),
            ),
            (
                "protagonist",
                json!({"type":"object","required":["name"],"additionalProperties":false,"properties":{
                "name":{"type":"string","maxLength":120},"role":{"type":"string","maxLength":200},"appearance":{"type":"string","maxLength":600},
                "personality":{"type":"string","maxLength":400},"goal":{"type":"string","maxLength":300},"flaw":{"type":"string","maxLength":300},
                "distinguishing_features":{"type":"array","maxItems":8,"items":{"type":"string","maxLength":120}},"inferred":{"type":"boolean"}}}),
            ),
            (
                "characters",
                json!({"type":"array","maxItems":24,"items":{"type":"object","required":["name"],"additionalProperties":false,"properties":{
                "name":{"type":"string","maxLength":120},"role":{"type":"string","maxLength":200},"appearance":{"type":"string","maxLength":600},
                "personality":{"type":"string","maxLength":400},"relation":{"type":"string","maxLength":300},
                "distinguishing_features":{"type":"array","maxItems":8,"items":{"type":"string","maxLength":120}},"inferred":{"type":"boolean"}}}}),
            ),
            (
                "locations",
                json!({"type":"array","maxItems":16,"items":{"type":"object","required":["id","name"],"additionalProperties":false,"properties":{
                "id":{"type":"string","maxLength":60},"name":{"type":"string","maxLength":120},"kind":{"type":"string","enum":["principal","secundaria"]},
                "description":{"type":"string","maxLength":500},"light":{"type":"string","maxLength":200},"time_of_day":{"type":"string","maxLength":80},
                "weather":{"type":"string","maxLength":80},"colors":{"type":"array","maxItems":8,"items":{"type":"string","maxLength":40}},
                "objects":{"type":"array","maxItems":12,"items":{"type":"string","maxLength":80}},"inferred":{"type":"boolean"}}}}),
            ),
            (
                "recurring_props",
                json!({"type":"array","maxItems":16,"items":{"type":"object","required":["name"],"additionalProperties":false,"properties":{
                "name":{"type":"string","maxLength":80},"description":{"type":"string","maxLength":300},"owner":{"type":"string","maxLength":80},"accessory_id":{"type":"string","maxLength":60}}}}),
            ),
            ("tone", text(200)),
            (
                "motifs",
                json!({"type":"array","maxItems":10,"items":{"type":"string","maxLength":120}}),
            ),
        ],
    );
    add(
        "plan_scene_visuals",
        "PLANEA cómo se ilustrará cada escena ANTES de dibujar (es lo que hacía el director del modelo pequeño y evita que todas las escenas salgan con la misma composición mientras el guion cuenta acción). Para cada escena, escribe: qué ocurre y qué se debe VER (con verbo), el lugar, el plano (wide, medium, full_body, detail, top_down, low_angle o subjective), quién actúa y cuánto cuerpo se ve (una acción pide cuerpo, no solo la cara), los objetos que cuentan la historia, al menos DOS piezas que se mueven y cómo, la emoción y la luz, y en qué se distingue de la escena anterior. Piensa cada escena leyendo su narración: qué verbos y qué sustantivos hay, qué se puede mostrar en vez de decir. Reglas que el servidor comprueba: una acción no se cuenta con bustos; un plano wide o full_body muestra figuras enteras; dos escenas seguidas no repiten plano y lugar; en el conjunto hay variedad de planos, no más del 30 % de escenas solo con bustos, algún plano general y algún detalle. Entrega las escenas por tandas (de 10 a 20 por llamada); lo rechazado vuelve con el motivo para corregir solo eso. submit_scene_art no funciona hasta que TODAS las escenas están planeadas y el conjunto tiene variedad. Cuesta pocas palabras por escena y es lo que más mejora el video.",
        Add,
        true,
        false,
        &["plans"],
        &[(
            "plans",
            json!({"type":"array","minItems":1,"maxItems":30,"items":brief_schema()}),
        )],
    );
    add(
        "plan_scene_motion",
        "PLANEA el MOVIMIENTO de cada escena después de planear qué se ve (plan_scene_visuals) y ANTES de dibujar, solo con render_engine=animated_html. Para cada escena escribe: el contexto de la historia (qué pasó antes, qué cambia aquí y por qué la escena se mueve así), cada pieza que se mueve (el id de su grupo en el dibujo, si es una acción, una reacción, una emoción, un objeto o el ambiente), QUÉ hace en concreto, POR QUÉ se mueve así según la historia, cuándo y con qué fuerza (pequeña, media o grande), y la cámara (quieta, acercarse, alejarse, paneo, inclinación o temblor) con su razón. Piensa cada escena con su narración: si cuenta un golpe, una caída, una muerte o un abrazo, quien lo hace y quien lo recibe se mueven con fuerza grande y eso es lo que se ve. Reglas que el servidor comprueba: dos a diez piezas, si hay personajes, al menos uno del plan visual actúa, reacciona o expresa algo con el cuerpo. Si el plano es de objetos o ambiente sin personas usa solo object o environment (el barrido de luz solo no cuenta); un porqué de la historia en cada movimiento; la acción que cuenta la narración se mueve con su verbo y amplitud grande; un momento clave lleva 3 piezas y un movimiento grande o de cámara; en el conjunto, sin frases de plantilla, la cámara no se queda quieta en más del 80 %, no se repite el mismo movimiento de cámara tres veces seguidas y hay movimientos grandes. Después, submit_scene_art comprueba que `motion.tracks` cumplan el plan: una pista por pieza con su amplitud, la cámara sobre un grupo con id `camera`, y rechaza pistas idénticas repetidas en muchas escenas (motion_boilerplate). Entrega por tandas de 10 a 20 escenas.",
        Add,
        true,
        false,
        &["plans"],
        &[(
            "plans",
            json!({"type":"array","minItems":1,"maxItems":30,"items":motion_brief_schema()}),
        )],
    );
    add(
        "get_scene_plans",
        "Devuelve el plan visual y el plan de movimiento ya guardados de las escenas (en el orden del video), para retomarlos o revisarlos antes de dibujar.",
        Read,
        true,
        false,
        &[],
        &[],
    );
    add(
        "generate_art_asset",
        "Genera una pieza local cinematic. Con preview_only=true devuelve la muestra PNG sin guardar ni reemplazar. Para guardarla repite los parámetros con preview_only=false y el mismo seed. grain produce grano transparente y brushed_bronze metal cepillado. reference importa una referencia PNG del mismo proyecto con reference_id y conserva su transparencia. photo necesita prompt y un modelo local configurado. Consulta options.art_generation antes de ofrecerlo. No uses un id existente salvo para reemplazarlo expresamente.",
        Add,
        true,
        false,
        &["asset_id", "kind"],
        &[
            (
                "asset_id",
                json!({"type":"string","pattern":"^[A-Za-z][A-Za-z0-9_-]{0,63}$"}),
            ),
            (
                "kind",
                choice(&["photo", "grain", "brushed_bronze", "reference"]),
            ),
            (
                "reference_id",
                json!({"type":"string","pattern":"^[0-9a-fA-F]{32}$"}),
            ),
            ("prompt", text(800)),
            ("seed", integer(0, 4294967295)),
            ("preview_only", json!({"type":"boolean","default":false})),
            ("replace", json!({"type":"boolean"})),
        ],
    );
    add(
        "define_art_assets",
        "Usa exactamente una opción, svg o from_cast. Para una continuación puedes pasar from_cast con los ids de get_illustration_tasks.cast_assets para copiar las piezas y sus dependencias sin reemplazar piezas distintas. Define UNA vez las piezas que se repiten en el video (cada personaje con sus expresiones, los fondos, los objetos recurrentes) para no volver a dibujarlas en cada escena. Entrega un <svg><defs> con elementos que llevan `id` (por ejemplo <g id=\"ana-neutral\">, <g id=\"ana-sorpresa\">, <g id=\"plaza-fondo\">). Cada escena las compone después con <use href=\"#ana-neutral\" x=\"…\" y=\"…\"/> dentro de sus grupos, y mueve, escala o gira cada uso con transform o con motion.tracks: lo que se repite no lo reescribes; el fondo, la luz, los objetos y los gestos propios de cada escena sí los dibujas completos. Mismas reglas de dibujo que submit_scene_art (formas básicas, hex o var(--tok-*), sin texto ni scripts); hasta 200 KiB y 1500 elementos en estándar o 640 KiB y 5000 en cinematic entre todas las piezas. Si defines un id que ya existe, lo reemplaza; devuelve los ids disponibles. Hazlo después de planear las escenas (plan_scene_visuals) y antes de la primera escena, con todos los personajes de cuerpo completo y los fondos que ya sabes que vas a usar. Una mano nunca es una pieza suelta: va dentro del brazo.",
        Add,
        true,
        false,
        &[],
        &[
            ("svg", text(ASSETS_MAX_BYTES)),
            (
                "from_cast",
                json!({"type":"array","items":text(128),"minItems":1,"maxItems":64,"uniqueItems":true}),
            ),
        ],
    );
    add(
        "list_art_assets",
        "Lista los ids de las piezas reutilizables que ya definiste en este proyecto (define_art_assets). Úsala si no recuerdas qué ids hay antes de componer una escena.",
        Read,
        true,
        false,
        &[],
        &[],
    );
    add(
        "submit_scene_art",
        "Para IAs grandes, entrega una escena completa o un primer plano transparente con assisted_background según get_illustration_tasks.background_guide, siguiendo su plan (REQUIERE que antes hayas planeado TODAS las escenas con plan_scene_visuals y que el plan tenga variedad: si no, devuelve plan_needs_work), a lienzo entero, en lugar de un símbolo de la biblioteca. No necesitas enviar antes una spec ni elegir plantilla: basta con los beats y la voz; si la escena ya tenía spec se conserva su título y movimiento, y si no se crea una mínima. El dibujo sustituye por completo al arte de la plantilla y conserva título, voz y subtítulos. Formato: <svg viewBox=\"0 0 ANCHO ALTO\"> con la proporción exacta del proyecto (16:9 → 1600 900, 9:16 → 900 1600, 1:1 → 1000 1000, 4:5 → 1000 1250). Etiquetas: g path circle ellipse rect line polyline polygon use defs linearGradient radialGradient stop clipPath mask. Colores: hex (#1e2026) o var(--tok-NOMBRE); sin texto, scripts, URL remotas ni estilos. Solo cinematic permite hasta cuatro capas PNG estáticas de 2048 × 2048 máx. con transparencia, también en define_art_assets, usando <image width=\"…\" height=\"…\" href=\"data:image/png;base64,…\"/>. Usa dry_run para medir el coste antes de guardar. Guarda en motion.rig actores, contactos y continuidad. arms resuelve el codo y la muñeca, eyes controla la mirada y el parpadeo, actors[].verify comprueba move, hold, blink o pose por parte e intervalo, poses selecciona vistas alternativas, landmarks ajusta rasgos alrededor de un pivote, parallax desplaza capas según profundidad y hide_titles oculta rótulos editoriales. Hasta 96 KB y 600 nodos; con visual_tier=cinematic, además filtros acotados, patrones y mezcla de capas, hasta 400 KB y 3000 nodos (skill ferimenty-cine). LA CALIDAD VA PRIMERO; el ahorro sale de no repetir lo que ya hiciste: define personajes (con cabeza, cuello, torso, brazos y piernas), fondos y objetos que se repiten una vez con define_art_assets y compón cada escena con <use href=\"#id\">, pero dibuja completo lo propio de la escena (fondo de ese lugar, luz, objetos y gestos de esa acción). Acierta a la primera y reenvía una escena si se ve una mano suelta, personajes encimados, una cara deforme o amontonamiento; revisa la composición con get_contact_sheet y el movimiento con get_scene_preview. ROSTROS: construye cada cara simétrica y simple (ojos iguales en la misma línea; la expresión va en cejas y boca) y NUNCA dibujes encima de un rostro luz, lluvia, grano, líneas de textura ni sombras de borde duro: esos efectos van detrás de los personajes. Revisa las caras de cerca con get_scene_preview (max_px alto) antes de seguir. COSAS REALES: si la escena muestra una persona, un personaje de una obra, una marca, un lugar o un objeto que existe, dibújalo con los rasgos que VERIFICASTE (pelo, ojos, ropa, escenario): si no los verificaste, no los dibujes de memoria; busca primero o pregunta. REGLAS DE CALIDAD: (1) compón la escena entera: fondo (rect o degradado a todo el lienzo), plano medio y primer plano, no un icono suelto; (2) el sujeto ocupa al menos el 40 % del alto y se lee de un vistazo; (3) deja libre la franja de arriba (título) y el 20 % de abajo (subtítulos); (4) la entrada automática afecta a los grupos principales. En todos los estilos usa solo una bolita al final del brazo. Con rig.arms usa tres grupos hermanos sin transform, hand con un único circle sin dedos y una meta independiente. Dibuja el fondo antes del reparto y usa ids distintos para las instancias y sus piezas. Para pistas manuales anida mano, antebrazo y brazo; pon el fondo fijo fuera de los grupos y de uno a cinco grupos de acción por escena; (5) NIVEL DE DETALLE: una escena completa tiene al menos 30 elementos (6 en cinematic con dos PNG de 256 × 256 o más, consulta usage.minimum_nodes) y suele pesar de 10 a 40 KB; fondo en 3 capas (cielo o pared, plano medio, suelo) con degradados, luz y sombras; personajes con cara y expresión, ropa con pliegues y costuras, manos, calzado y accesorios propios de la historia; objetos del lugar con detalle (no un solo icono) y texturas con trazos; (6) VARIEDAD: cada escena distinta en encuadre (plano general, medio, detalle), escala, hora del día y paleta; no repitas la misma pose ni la misma composición en escenas seguidas; personajes constantes en rasgos y ropa entre escenas; (7) contornos de grosor uniforme y colores coherentes con el tono de la historia. MOVIMIENTO REAL (lo que separa un video de una presentación): NO dejes que todo solo aparezca. Ponle `id` a cada pieza que deba moverse y descríbelo en `motion.tracks` (fotogramas clave con t de 0 a 1, x/y/r/s/o relativos a donde dibujaste la pieza). Separa en grupos con id lo que se mueve distinto: cuerpo, brazo, mano, objeto que pasa de una mano a otra, cartas, humo, nube, línea de carretera. Recetas: «el diablo entra» = pista de su grupo con x de -900 a 0 y ease back; «el mendigo recibe el pan» = pista del pan con x e y desde la mano que lo da hasta la que lo recibe, más el brazo que lo da con r desde el hombro (pivot); «reparte cartas» = una pista por carta con t escalonado y giro; «camina» = alterna apoyos de pies, flexiona rodillas y contrapesa los brazos. Para bailar, varía rostros y tiempos entre parejas. Verifica agarres con get_scene_preview y contacts; fondo vivo = nubes, humo, estrellas parpadeando u olas con repeat y ease linear; una línea o subrayado que se dibuja = key d de 0 a 1; una barra que se llena = escala en x con pivot [0,0.5]. Haz que al menos dos o tres cosas se muevan en cada escena y que el movimiento cuente lo que dice la narración, con entradas distintas (por los lados, desde arriba, con rebote), no siempre el mismo fundido. Si planeaste cámara, anima el grupo camera. Al terminar llama a get_scene_preview con times, actors y contacts para revisar la acción y corrige con otra entrega si algo se ve chico, cortado o pegado al borde.",
        Change,
        true,
        true,
        &[],
        &[
            ("svg", text(ART_MAX_BYTES)),
            ("assisted_background", {
                let mut help = serde_json::from_str::<Value>(SCENE_SCHEMA).unwrap()["properties"]["bg"]["properties"]["assistance"].take();
                help["description"] = json!(
                    "Opcional para SVG transparente. El motor aporta paisaje y luz. contacts indica centro de los pies (x,y) y ancho entre los pies (width) en porcentajes enteros del lienzo. Omite contactos en agua, saltos o figuras en movimiento. Omite la ayuda si ya dibujaste el fondo."
                );
                help
            }),
            (
                "refresh_assets",
                json!({"type":"boolean","const":true,"description":"Recompone solo esta escena desde su SVG original con las piezas actuales. Requiere expected_version del proyecto. Omite svg y motion. Consulta list_scenes con audit=true."}),
            ),
            (
                "dry_run",
                json!({"type":"boolean","description":"Calcula bytes, nodos, capas y pistas tras expandir las piezas. No guarda ni comprueba el plan."}),
            ),
            (
                "review_motion",
                json!({"type":"boolean","description":"En animated_html devuelve tres fotogramas y conserva el diagnóstico con la escena. Automático si declaras controles de movimiento en rig."}),
            ),
            ("motion", motion_schema()),
            ("expected_version", version()),
        ],
    );
    add(
        "submit_scene_illustration",
        "Entrega el dibujo de una escena como SVG (solo formas básicas y colores var(--tok-NOMBRE) de la paleta; sin texto ni scripts). Se sanea, se compone como protagonista, se captura de nuevo y se quita su marca.",
        Change,
        true,
        true,
        &["svg"],
        &[
            ("svg", text(SVG_MAX_BYTES)),
            ("expected_version", version()),
        ],
    );
    add(
        "list_my_styles",
        "Lista los estilos de dibujo que la persona dejó guardados en Ferimenty (su biblioteca de estilos): nombre, descripción e imágenes de referencia. Úsala cuando quiera que sus videos sigan un estilo que ya guardó, o para ofrecérselos al preguntar el estilo visual. Para ver una imagen usa get_my_style_image; para aplicar un estilo a un proyecto, create_project con my_style_id. Solo para IAs de pago.",
        Read,
        false,
        false,
        &[],
        &[],
    );
    add(
        "get_my_style_image",
        "Devuelve una imagen de referencia de un estilo guardado en la biblioteca de la persona, para que la veas y la analices antes de dibujar.",
        Read,
        false,
        false,
        &["style_id", "image_id"],
        &[
            (
                "style_id",
                json!({"type":"string","pattern":"^[0-9a-fA-F]{32}$"}),
            ),
            (
                "image_id",
                json!({"type":"string","pattern":"^[0-9a-fA-F]{32}$"}),
            ),
        ],
    );
    add(
        "get_style_reference",
        "Devuelve una imagen de referencia del estilo propio de la persona para que la veas y la analices antes de dibujar.",
        Read,
        true,
        false,
        &["reference_id"],
        &[(
            "reference_id",
            json!({"type":"string","pattern":"^[0-9a-fA-F]{32}$"}),
        )],
    );
    add(
        "get_contact_sheet",
        "Una sola imagen con todas las escenas ya capturadas (hasta 24 por hoja, numeradas por su posición). Es la forma barata de revisar el video entero: úsala UNA vez cuando termines de dibujar y corrige solo las escenas que de verdad lo necesiten, en lugar de pedir una vista previa por escena (cada una es una imagen más que consume el plan de la persona). Para ver una escena de cerca usa get_scene_preview con max_px bajo (512).",
        Read,
        true,
        false,
        &[],
        &[("from", integer(1, 200)), ("to", integer(1, 200))],
    );
    add(
        "get_scene_preview",
        "Con compare_detail=true devuelve pares de fotogramas sin rótulos (base sin ojos animados, deformaciones ni paralaje y luego resultado al mismo tiempo). Máximo cuatro tiempos. Con cut_before=true devuelve el último fotograma de la escena previa y el primero de esta. Devuelve una vista previa PNG del artefacto capturado. Con revision muestra una versión anterior. Para animated_html usa times=[0,0.5,1] para ver fotogramas JPEG de la escena vigente sin subtítulos ni marca. contacts mide puntos locales de grupos SVG tras las transformaciones en cada fotograma del intervalo. max_px dentro del contacto es la tolerancia en píxeles del lienzo original.",
        Read,
        true,
        true,
        &[],
        &[
            ("compare_detail", json!({"type":"boolean"})),
            ("cut_before", json!({"type":"boolean"})),
            (
                "times",
                json!({"type":"array","minItems":1,"maxItems":8,"items":{"type":"number","minimum":0,"maximum":1}}),
            ),
            (
                "contacts",
                json!({"type":"array","minItems":1,"maxItems":8,"items":object(
                &["source","target","source_xy","target_xy","interval","max_px"], &[
                    ("source", text(128)), ("target", text(128)),
                    ("source_xy",json!({"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":-100000,"maximum":100000}})),
                    ("target_xy",json!({"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":-100000,"maximum":100000}})),
                    ("interval",json!({"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":0,"maximum":1}})),
                    ("max_px",json!({"type":"number","minimum":0,"maximum":4096}))
                ])}),
            ),
            (
                "actors",
                json!({"type":"array","minItems":1,"maxItems":16,
                "description":"Declara root (grupo SVG), identity (identidad visual), parts (ids de articulaciones que deben moverse respecto al grupo) y reflection para reflejos intencionales. Detecta CAST_CLONE y RIGID_ACTION.",
                "items":object(&["root","identity","parts"],&[
                    ("root",text(128)),("identity",text(128)),("reflection",json!({"type":"boolean"})),
                    ("parts",json!({"type":"array","minItems":1,"maxItems":8,"uniqueItems":true,"items":text(128)}))
                ])}),
            ),
            ("max_px", integer(1, 768)),
            ("revision", integer(1, 10_000)),
        ],
    );
    add(
        "get_scene_prompt",
        "Lee lo que generó la imagen de una escena: dirección vigente, spec, el texto exacto que recibieron el director y el autor, avisos y las revisiones anteriores.",
        Read,
        true,
        true,
        &[],
        &[],
    );
    add(
        "edit_scene_prompt",
        "Edita la dirección (prompt) de una escena y regenera SOLO su imagen con ella; la imagen anterior queda como revisión. Las demás escenas no cambian. Con dry_run solo normaliza y valida (los hallazgos son avisos). Reensambla después con assemble_video.",
        Change,
        true,
        true,
        &["direction"],
        &[
            ("direction", direction()),
            ("dry_run", json!({"type":"boolean"})),
        ],
    );
    add(
        "edit_scene_narration",
        "Cambia el texto narrado de una escena. Invalida solo su audio; la imagen se conserva salvo regenerate_image=true.",
        Change,
        true,
        true,
        &["text"],
        &[
            ("text", text(2000)),
            ("regenerate_voice", json!({"type":"boolean","default":true})),
            (
                "regenerate_image",
                json!({"type":"boolean","default":false}),
            ),
        ],
    );
    add(
        "set_scene_voice",
        "Fija la voz de una sola escena con una voz de list_voices (voice_id null devuelve la escena a la voz del proyecto) y regenera su audio.",
        Change,
        true,
        true,
        &["voice_id"],
        &[
            (
                "voice_id",
                json!({"type":["string","null"],"maxLength":160}),
            ),
            ("regenerate", json!({"type":"boolean","default":true})),
        ],
    );
    add(
        "redo_scene",
        "Rehace una escena completa en orden: narración (opcional, con el LLM), dirección e imagen, y voz. Las demás escenas no se tocan.",
        Change,
        true,
        true,
        &[],
        &[
            ("narration", json!({"type":"boolean","default":false})),
            ("image", json!({"type":"boolean","default":true})),
            ("voice", json!({"type":"boolean","default":true})),
        ],
    );
    add(
        "revert_scene_image",
        "Restaura una revisión anterior de la imagen de una escena (de get_scene_prompt). La imagen vigente queda archivada y se puede volver a ella.",
        Write,
        true,
        true,
        &["revision"],
        &[("revision", integer(1, 10_000))],
    );
    add(
        "regenerate_scene",
        "Regenera una escena con el LLM, una plantilla o la spec del cliente.",
        Change,
        true,
        true,
        &["mode"],
        &[
            ("mode", choice(&["llm", "template", "apply_spec"])),
            ("spec", json!({})),
        ],
    );
    add(
        "submit_story_3d",
        "Entrega la historia animada 3D de un proyecto con DOS personajes: `design` v3 (left, right, sets y cinema con una toma por frase; ver ferimenty://playbook/3d-v3). El reparto, las frases y la voz salen del proyecto. Requiere render_engine animated_html y que get_video_options.readiness.three_d lo ofrezca. Valida con el motor, no consume cupo (se consume al ensamblar) y no borra la escena 2D. dry_run solo valida; remove=true la quita.",
        Set,
        true,
        false,
        &[],
        &[
            ("design", json!({"type":"object"})),
            ("remove", json!({"type":"boolean"})),
            ("dry_run", json!({"type":"boolean"})),
            ("expected_version", integer(1, u64::MAX)),
        ],
    );
    let scene_id = || json!({"type":"string", "pattern":"^s[0-9]{1,10}$"});
    add(
        "submit_scene_3d",
        "Entrega el 3D de una escena (scene_id + document) o de VARIAS a la vez: scenes=[{scene_id, document}] (preferido; devuelve el resultado de cada una con todos sus errores y guarda las correctas; reuse puede apuntar a una escena anterior del mismo lote). document: v=2 con nodes, performance y direct (cuts, camera, actions, garden) o v=1, máximo 256 KiB de autor. Para editar envía document={base_revision,patch:[{op,path,value}]} usando revision de la entrega o list_scenes. Admite add, replace y remove (sin value), con índices o @id. Ejemplo válido y orden de keys en ferimenty://playbook/3d. Las escenas con performance se aprueban después con preview_scene_3d y approve_scenes_3d, sin reenviar el documento. Manda sobre la historia; proyecto 3D no necesita respaldo 2D. dry_run solo valida; remove=true quita la escena 3D.",
        Set,
        true,
        false,
        &[],
        &[
            ("scene_id", scene_id()),
            ("document", json!({"type":"object"})),
            (
                "scenes",
                json!({"type":"array","minItems":1,"maxItems":60,"items":{"type":"object","additionalProperties":false,
                    "required":["scene_id","document"],"properties":{"scene_id":scene_id(),"document":{"type":"object"}}}}),
            ),
            ("remove", json!({"type":"boolean"})),
            ("dry_run", json!({"type":"boolean"})),
            ("expected_version", integer(1, u64::MAX)),
            // Solo para explicar cómo se aprueba a quien lo intenta por aquí.
            ("review_token", json!({"type":"string","maxLength":128})),
            ("reviewed", json!({})),
        ],
    );
    add(
        "preview_scene_3d",
        "Fotogramas reales del motor 3D. Con scene_ids (hasta 12) devuelve por escena una hoja compacta (nueve cuadros en rejilla 3x3, de izquierda a derecha y de arriba abajo), su review_token, timeline con palabras y cuadros por plano cuando esté disponible y avisos para revisar antes de approve_scenes_3d. Con scene_id devuelve los cuadros sueltos y el informe completo (shot_review, staging, visibility_hints). La estimación no detecta obstáculos: mira las imágenes. No consume cupo.",
        Read,
        true,
        false,
        &[],
        &[
            ("scene_id", scene_id()),
            (
                "scene_ids",
                json!({"type":"array","minItems":1,"maxItems":12,"uniqueItems":true,"items":scene_id()}),
            ),
            ("max_px", integer(64, 768)),
        ],
    );
    add(
        "approve_scenes_3d",
        "Aprueba en lote vistas 3D que ya miraste: approvals=[{scene_id, review_token}] con el token que dio preview_scene_3d para esa escena. No reenvíes documentos. Comprueba que lo visible cumple su función en el relato. Si la voz describe una acción en pantalla, verifica su momento y resultado. Si el documento, la narración o el plan cambiaron, hay que pedir la vista otra vez. Devuelve el resultado por escena y lo que aún falta para ensamblar.",
        Set,
        true,
        false,
        &["approvals"],
        &[(
            "approvals",
            json!({"type":"array","minItems":1,"maxItems":200,"items":{"type":"object","additionalProperties":false,
                "required":["scene_id","review_token"],"properties":{"scene_id":scene_id(),"review_token":{"type":"string","minLength":1,"maxLength":128}}}}),
        )],
    );
    let design_item = |with_document: bool| {
        let mut properties = json!({"kind":{"type":"string","enum":["model","set"]},
            "name":{"type":"string","pattern":"^[a-zA-Z0-9_-]{1,40}$"}});
        let mut required = vec!["kind", "name"];
        if with_document {
            properties["document"] = json!({"type":"object","description":"Formato en ferimenty://playbook/3d."});
            required.push("document");
        }
        json!({"type":"array","maxItems":24,"items":{"type":"object","additionalProperties":false,
            "required":required,"properties":properties}})
    };
    add(
        "design_3d",
        "Crea tus propios personajes, objetos (kind=model) y escenarios (kind=set) del proyecto 3D, varios por llamada en items=[{kind,name,document}]. Devuelve en la misma respuesta la hoja de revisión de cada uno y sus avisos: mira, corrige y repite; volver a enviar un name lo reemplaza y remove=[{kind,name}] lo quita. Las escenas los citan por nombre (performance[].model, direct.set). Puede usarse mientras se genera la voz. Sin items ni remove lista lo guardado.",
        Set,
        true,
        false,
        &[],
        &[
            ("items", design_item(true)),
            ("remove", design_item(false)),
            ("dry_run", json!({"type":"boolean"})),
        ],
    );
    add(
        "list_scenes",
        "Lista las escenas. Con audit=true devuelve el manifiesto con estados de objetos, cambios entre cortes, revisiones, avisos y huellas de recursos.",
        Read,
        true,
        false,
        &[],
        &[("audit", json!({"type":"boolean"}))],
    );
    add(
        "get_video_options",
        "EMPIEZA AQUÍ cuando la persona te pida un video, aunque solo diga la idea («hazme un video de X con Ferimenty»). Devuelve en una sola llamada una propuesta completa y lista (duración, formato, voz, modo, estilo, subtítulos), lo que de verdad está disponible en este equipo (voz de alta o baja calidad, avisos) y la pregunta única que debes mostrar. No interrogues a la persona con una lista de preguntas: muestra la propuesta adaptada a su idea, pregunta solo lo que no se deduzca de lo que ya dijo y pide su visto bueno. Después llama a create_project.",
        Read,
        false,
        false,
        &[],
        &[
            ("idea", text(2000)),
            ("language", language()),
            (
                "target_seconds",
                integer(MIN_DURATION_SEG as u64, MAX_DURATION_SEG as u64),
            ),
            ("aspect", aspect()),
        ],
    );
    add(
        "list_voices",
        "Lista las voces instaladas disponibles en el adaptador.",
        Read,
        false,
        false,
        &[],
        &[],
    );
    add(
        "generate_voice",
        "Lanza síntesis de voz y alineación. Consulta el trabajo con get_job.",
        Change,
        true,
        false,
        &[],
        &[("voice_id", text(160))],
    );
    add(
        "assemble_video",
        "Ensambla los PNG y audios vigentes. Para el video final omite formats. Un único formato idéntico a los ajustes de salida también genera el maestro de la app. Consulta el trabajo con get_job.",
        Add,
        true,
        false,
        &[],
        &[
            ("subtitles", choice(&["karaoke", "none"])),
            ("parts", integer(1, 10)),
            ("speed", speed()),
            (
                "use_3d",
                json!({"type":"boolean","description":"Manda sobre la animación guardada en el proyecto. false ensambla en 2D sin borrar las escenas 3D ni gastar cupo 3D. Omítelo para respetar lo elegido."}),
            ),
            (
                "formats",
                sequence(
                    object(
                        &["aspect"],
                        &[("aspect", aspect()), ("resolution", resolution())],
                    ),
                    4,
                ),
            ),
        ],
    );
    add(
        "export_project",
        "Copia los PNG o MP4 disponibles a una carpeta nueva de exportación local.",
        Add,
        true,
        false,
        &["include"],
        &[("include", choice(&["png", "mp4", "all"]))],
    );
    add(
        "get_language_variants",
        "Las versiones del video en otros idiomas (cada una es un proyecto vinculado) y su estado: traduciendo, listo o error.",
        Read,
        true,
        false,
        &[],
        &[],
    );
    add(
        "create_language_variant",
        "Crea el MISMO video en otro idioma (es o en), 2D o 3D: un proyecto vinculado que reutiliza lo visual. Tú SOLO traduces los textos y llamas UNA vez con start=true: la app pone la voz, los subtítulos y ensambla sin gastar tokens. No rehagas, revises ni reanimes escenas (salvo las de `reutilizado.por_revisar` o `faltan`). En 3D conserva modelos, escenarios, cámaras, animaciones y el montaje (música, efectos, transiciones), y hasta el movimiento de los labios, adapta los tiempos a la voz nueva y no pide imágenes 2D; `reutilizado` dice qué quedó aprobado y qué revisar. En 2D el original debe tener todas sus imágenes. La versión lleva su propia portada y publicación. Entrega tú la traducción en `translations` (una entrada por escena, en el mismo orden y con los mismos id: ADAPTA para decirse en voz alta, no traduzcas palabra por palabra, conserva el largo con ±15 % y los nombres propios, y traduce `title` y `chip` si la escena los trae); sin ella la hace el modelo local. Con start=true la versión sigue sola hasta el video. Si ya existe, devuelve la existente.",
        Add,
        true,
        false,
        &["language"],
        &[
            ("language", choice(&["es", "en"])),
            (
                "start",
                json!({"type":"boolean","description":"Lanza enseguida voz, escenas y ensamblado de la versión nueva."}),
            ),
            (
                "lip_sync",
                json!({"type":"boolean","default":false,"description":"3D: mover los labios con la voz nueva. Solo si la persona lo pidió; sin ello se conserva el movimiento del original. En una versión que ya existe, la próxima vez que se ensamble."}),
            ),
            (
                "translations",
                json!({"type":"array","minItems":1,"maxItems":200,"items":object(&["id","narration"],&[
                    ("id", json!({"type":"string","pattern":"^[bs][0-9]{1,10}$","description":"Id de la escena de origen: s01 (como en list_scenes) o b01; son la misma."})),
                    ("narration", json!({"type":"string","minLength":1,"maxLength":4000})),
                    ("title", json!({"type":"string","maxLength":64})),
                    ("chip", json!({"type":"string","maxLength":64})),
                ])}),
            ),
            (
                "montage_texts",
                json!({"type":"array","maxItems":200,"items":{"type":"string","minLength":1,"maxLength":300},"description":"Si hay montaje con texts: su traducción, uno por texto y en el orden de get_montage."}),
            ),
        ],
    );
    add(
        "get_publication_tasks",
        "Para un video ya ensamblado: los límites de las redes (cuántos hashtags caben en TODAS: se proponen 3 del tema y 1 de gancho viral), el largo máximo del título, el tamaño exacto de la portada (la misma proporción del video) y lo ya guardado: `completa`, `falta` y la portada real del proyecto (tamaño, bytes, sha256 y url). Llámala antes de submit_publication y otra vez después, para comprobarlo.",
        Read,
        true,
        false,
        &[],
        &[],
    );
    add(
        "submit_publication",
        "Entrega la publicación del video terminado: un título atractivo y fiel al video, 3 hashtags del tema y 1 hashtag de gancho viral (los que usan los videos virales de ese tema: búscalos en la web si puedes; si no, dilo), la descripción y la portada, todo en el idioma de esta versión (cada idioma lleva la suya). Portada: cover_path con una imagen TERMINADA (también hecha con otra IA; no se le pone nada encima) o cover_svg con una ilustración sin texto. Ferimenty valida los límites de las redes, guarda todo y deja una copia en la carpeta de videos de la persona. Es una sugerencia: no prometas viralidad.",
        Set,
        true,
        false,
        &["title", "hashtags", "hook"],
        &[
            (
                "title",
                json!({"type":"string","minLength":1,"maxLength":200,"description":"Título del video para las redes, atractivo y fiel a lo que se ve y se cuenta. Máximo según get_publication_tasks.limites.titulo_max."}),
            ),
            (
                "hashtags",
                json!({"type":"array","minItems":1,"maxItems":10,"items":{"type":"string","minLength":1,"maxLength":40},"description":"Hashtags del tema, sin el gancho, tantos como indique get_publication_tasks.limites.hashtags_del_tema. Sin espacios; con o sin #."}),
            ),
            (
                "hook",
                json!({"type":"string","minLength":1,"maxLength":40,"description":"Un hashtag de gancho viral, distinto de los anteriores, de los que usan los videos virales del mismo tema."}),
            ),
            (
                "cover_svg",
                json!({"type":"string","minLength":20,"maxLength":400000,"description":"Ilustración de la portada: <svg viewBox=\"0 0 W H\"> con la proporción EXACTA de get_publication_tasks.portada.viewbox, a lienzo completo, llamativa y SIN texto: el título lo pone Ferimenty encima, en la parte de abajo (deja esa zona despejada). Mismas reglas de dibujo que submit_scene_art."}),
            ),
            (
                "cover_path",
                json!({"type":"string","minLength":2,"maxLength":4096,"description":"Portada terminada: ruta absoluta de un PNG o JPG de este equipo, con la proporción del video. No la combines con cover_svg."}),
            ),
            (
                "cover_has_title",
                json!({"type":"boolean","description":"La imagen de cover_path ya incluye el título (por defecto true: se guarda sin texto encima). false = Ferimenty compone el título sobre ella."}),
            ),
            (
                "description",
                json!({"type":"string","maxLength":1800,"description":"Descripción para las redes, sin hashtags."}),
            ),
        ],
    );
    add(
        "submit_montage",
        "Tu propia línea de tiempo para el video: tramos con o sin narración (escenas, documentos 3D, videos o imágenes), varias pistas de audio (música de la persona, efectos, voces) con curvas de volumen, velocidad y tono, fundidos, eco y reversa, textos, y anclas para que la animación caiga en un golpe concreto. assemble_video y el botón de la app lo usan desde entonces. Lee ferimenty://playbook/montaje. dry_run valida y devuelve los tiempos; remove=true vuelve al ensamblado normal.",
        Set,
        true,
        false,
        &[],
        &[
            ("montage", json!({"type":"object"})),
            ("montage_file", json!({"type":"string","minLength":2,"maxLength":4096,"description":"Alternativa a montage: ruta absoluta de un JSON con el montaje."})),
            ("remove", json!({"type":"boolean"})),
            ("dry_run", json!({"type":"boolean"})),
            ("expected_version", integer(1, u64::MAX)),
        ],
    );
    add(
        "get_montage",
        "El montaje guardado, su línea de tiempo en segundos, lo que falta para ensamblar y, con preview=[id de tramo], fotogramas reales de esos tramos 3D. full=true incluye los documentos completos.",
        Read,
        true,
        false,
        &[],
        &[
            ("preview", json!({"type":"array","maxItems":6,"uniqueItems":true,"items":{"type":"string","minLength":1,"maxLength":40}})),
            ("max_px", integer(64, 768)),
            ("full", json!({"type":"boolean"})),
        ],
    );
    add(
        "import_render",
        "Registra en el proyecto un MP4 que terminaste con otras herramientas: comprueba tamaño, duración, fotogramas y audio, lo guarda como versión NUEVA (nunca sobrescribe) y actualiza estado y reproductor. Es la única forma correcta: no copies archivos ni toques la base de datos. Con language de otro idioma lo registra en su versión vinculada; si no existe, entrega translations y la crea. sources guarda los archivos del montaje junto a la versión. No consume cupo. Repetir el mismo archivo no lo duplica.",
        Add,
        true,
        false,
        &["path"],
        &[
            ("path", json!({"type":"string","minLength":2,"maxLength":4096,"description":"Ruta absoluta del MP4."})),
            ("language", choice(&["es", "en"])),
            (
                "translations",
                json!({"type":"array","minItems":1,"maxItems":200,"items":object(&["id","narration"],&[
                    ("id", json!({"type":"string","pattern":"^[bs][0-9]{1,10}$"})),
                    ("narration", json!({"type":"string","minLength":1,"maxLength":4000})),
                    ("title", json!({"type":"string","maxLength":64})),
                    ("chip", json!({"type":"string","maxLength":64})),
                ])}),
            ),
            ("sources", json!({"type":"array","maxItems":300,"items":{"type":"string","minLength":2,"maxLength":4096},"description":"Rutas absolutas de los archivos del montaje (guiones, mezclas, documentos)."})),
            ("note", json!({"type":"string","maxLength":2000})),
            ("dry_run", json!({"type":"boolean"})),
        ],
    );
    add(
        "get_voice_engine",
        "Estado del motor de voz local: modelo descargado o no, progreso de la descarga y si puede replicar una voz. La réplica de una voz se sube solo desde la interfaz, con el consentimiento de la persona.",
        Read,
        false,
        false,
        &[],
        &[],
    );
    add(
        "forget_voice",
        "Borra una voz propia (muestra y derivados) con confirmación explícita del usuario. No borra las voces incluidas.",
        RepeatableWrite,
        false,
        false,
        &["voice_id", "confirm"],
        &[
            (
                "voice_id",
                json!({"type":"string","pattern":"^clon-[0-9a-f]{12}$"}),
            ),
            ("confirm", json!({"type":"boolean","const":true})),
        ],
    );
    catalog
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED: [&str; 62] = [
        "approve_scenes_3d",
        "approve_script",
        "approve_visual_sample",
        "assemble_video",
        "cancel_job",
        "capture_scene_png",
        "create_language_variant",
        "create_project",
        "define_art_assets",
        "define_beats",
        "delete_project",
        "design_3d",
        "edit_scene_narration",
        "edit_scene_prompt",
        "export_project",
        "forget_voice",
        "generate_art_asset",
        "generate_voice",
        "get_contact_sheet",
        "get_illustration_tasks",
        "get_job",
        "get_language_variants",
        "get_montage",
        "get_my_style_image",
        "get_project_status",
        "get_publication_tasks",
        "get_scene_plans",
        "get_scene_preview",
        "get_scene_prompt",
        "get_style_reference",
        "get_video_options",
        "get_voice_engine",
        "import_render",
        "list_art_assets",
        "list_my_styles",
        "list_projects",
        "list_scene_templates",
        "list_scenes",
        "list_voices",
        "mark_scenes",
        "plan_scene_motion",
        "plan_scene_visuals",
        "preview_scene_3d",
        "read_script",
        "redo_scene",
        "regenerate_scene",
        "reopen_from",
        "revert_scene_image",
        "review_script",
        "run_all",
        "run_stage",
        "set_scene_voice",
        "submit_montage",
        "submit_publication",
        "submit_scene_3d",
        "submit_scene_art",
        "submit_scene_illustration",
        "submit_scene_spec",
        "submit_story_3d",
        "submit_story_memory",
        "validate_scene",
        "write_script",
    ];

    #[test]
    fn import_or_define_assets() {
        let valid = |v: Value| check("define_art_assets", &v).unwrap().is_ok();
        assert!(valid(json!({"project_id":"test","from_cast":["ana"]})));
        assert!(valid(json!({"project_id":"test","svg":"<svg/>"})));
        assert!(!valid(json!({"project_id":"test","from_cast":[]})));
        assert!(!valid(
            json!({"project_id":"test","from_cast":["ana"],"svg":"<svg/>"})
        ));
        assert!(!valid(json!({"project_id":"test"})));
    }

    #[test]
    fn assisted_background_is_bounded_and_optional() {
        let mut args = json!({"project_id":"test","scene_id":"s01","svg":"<svg/>","assisted_background":{"place":"bosque","contacts":[{"x":50,"y":81,"width":18}]}});
        let valid = |v: &Value| check("submit_scene_art", v).unwrap().is_ok();
        assert!(valid(&args));
        args["assisted_background"]["contacts"][0]["y"] = json!(101);
        assert!(!valid(&args));
        args["assisted_background"] = json!({"place":"https://example.org"});
        assert!(!valid(&args));
        args.as_object_mut().unwrap().remove("assisted_background");
        assert!(valid(&args));
    }

    #[test]
    fn asset_refresh_requires_the_revision_and_keeps_original_motion() {
        let mut args = json!({"project_id":"test","scene_id":"s01","refresh_assets":true});
        let valid = |v: &Value| check("submit_scene_art", v).unwrap().is_ok();
        assert!(!valid(&args));
        args["expected_version"] = json!(4);
        assert!(valid(&args));
        args["motion"] = json!({});
        assert!(!valid(&args));
        args.as_object_mut().unwrap().remove("motion");
        args["svg"] = json!("<svg/>");
        assert!(!valid(&args));
    }

    #[test]
    fn closed_list_of_62_tools() {
        let names: Vec<String> = tools().iter().map(|t| t.name.to_string()).collect();
        assert_eq!(names, EXPECTED);
        assert!(check("shell", &json!({})).is_none());
    }

    #[test]
    fn montage_import_and_cover_arguments() {
        let ok = |tool: &str, v: Value| check(tool, &v).unwrap().is_ok();
        assert!(ok("submit_montage", json!({"project_id":"p","montage":{"v":1}})));
        assert!(ok("submit_montage", json!({"project_id":"p","remove":true})));
        assert!(!ok("submit_montage", json!({"project_id":"p"})));
        assert!(!ok("submit_montage", json!({"project_id":"p","montage":{},"remove":true})));
        assert!(ok("get_montage", json!({"project_id":"p","preview":["baile"]})));
        assert!(ok("import_render", json!({"project_id":"p","path":"/a.mp4","language":"en"})));
        assert!(!ok("import_render", json!({"project_id":"p"})));
        let variant = |id: &str| json!({"project_id":"p","language":"en","translations":[{"id":id,"narration":"Hi"}]});
        assert!(ok("create_language_variant", variant("s01")));
        assert!(ok("create_language_variant", variant("b01")));
        assert!(!ok("create_language_variant", variant("x01")));
        assert!(ok("submit_publication", json!({"project_id":"p","title":"t","hashtags":["a","b","c"],"hook":"d","cover_path":"/c.png","cover_has_title":false,"description":"x"})));
    }

    #[test]
    fn scene_density_arguments_of_create_project_have_closed_ranges() {
        let base = json!({"title":"t","target_seconds":60,"aspect":"9:16","decisions":"delegated_by_user"});
        let with = |extra: Value| {
            let mut args = base.clone();
            args.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            check("create_project", &args).unwrap().is_ok()
        };
        assert!(with(json!({"target_beats": 3})) && with(json!({"target_beats": 200})));
        assert!(!with(json!({"target_beats": 2})) && !with(json!({"target_beats": 201})));
        assert!(with(json!({"rhythm_seconds": 1.5})) && with(json!({"rhythm_seconds": 30})));
        assert!(!with(json!({"rhythm_seconds": 1.4})) && !with(json!({"rhythm_seconds": 31})));
        assert!(with(json!({"auto_scenes": true})) && !with(json!({"auto_scenes": "si"})));
    }

    #[test]
    fn only_really_destructive_tools_ask_for_approval() {
        let mut destructive: Vec<String> = tools()
            .iter()
            .filter(|t| {
                serde_json::to_value(t.annotations.as_ref().unwrap()).unwrap()["destructiveHint"]
                    == true
            })
            .map(|t| t.name.to_string())
            .collect();
        destructive.sort();
        assert_eq!(
            destructive,
            [
                "approve_script",
                "approve_visual_sample",
                "delete_project",
                "forget_voice",
                "reopen_from",
                "revert_scene_image"
            ],
            "el flujo de crear un video no debe pedir aprobación en cada paso"
        );
    }

    #[test]
    fn every_tool_is_strict_and_annotated() {
        for tool in tools() {
            let schema = Value::Object((*tool.input_schema).clone());
            assert_eq!(schema["additionalProperties"], false, "{}", tool.name);
            assert_eq!(schema["$schema"], DRAFT, "{}", tool.name);
            let a = serde_json::to_value(tool.annotations.as_ref().unwrap()).unwrap();
            for hint in ["readOnlyHint", "destructiveHint", "idempotentHint"] {
                assert!(a[hint].is_boolean(), "{} sin {hint}", tool.name);
            }
            // Un argumento desconocido siempre se rechaza con code=schema y path.
            let mut args = serde_json::Map::new();
            args.insert("zzz".into(), json!(1));
            let err = check(&tool.name, &Value::Object(args))
                .unwrap()
                .unwrap_err();
            assert!(err.iter().all(|e| e.code == "schema"), "{}", tool.name);
            assert!(err.iter().any(|e| e.path == "/zzz"), "{}", tool.name);
        }
    }

    #[test]
    fn required_arguments_are_reported_with_path() {
        let err = check("write_script", &json!({})).unwrap().unwrap_err();
        let paths: Vec<_> = err.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.contains(&"/project_id") && paths.contains(&"/paragraphs"));
        assert!(check("list_projects", &json!({})).unwrap().is_ok());
        assert!(
            check(
                "delete_project",
                &json!({"project_id":"p1","confirm":false})
            )
            .unwrap()
            .is_err()
        );
        assert!(
            check("run_stage", &json!({"project_id":"p1","stage":"voice"}))
                .unwrap()
                .is_ok()
        );
        assert!(
            check("run_stage", &json!({"project_id":"p1","stage":"nope"}))
                .unwrap()
                .is_err()
        );
    }

    #[test]
    fn scene_edit_tools_validate_their_arguments() {
        let base = json!({"project_id":"p1","scene_id":"s02"});
        let with = |extra: Value| {
            let mut v = base.clone();
            v.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            v
        };
        let ok = |name: &str, args: Value| check(name, &args).unwrap().is_ok();
        let direction = json!({"action":"a","focal_point":"f","composition":"c","title":"T",
            "cast":[{"who":"cuerpo","intent":"i","size":"large"}],"props":["alarma"],"user_note":"n"});
        assert!(ok("get_scene_prompt", base.clone()));
        assert!(ok(
            "edit_scene_prompt",
            with(json!({"direction": direction}))
        ));
        assert!(ok(
            "edit_scene_prompt",
            with(json!({"direction": direction, "dry_run": true}))
        ));
        // La dirección exige sus tres campos y rechaza claves ajenas (también `brief_hash`).
        assert!(!ok(
            "edit_scene_prompt",
            with(json!({"direction": {"action":"a"}}))
        ));
        assert!(!ok(
            "edit_scene_prompt",
            with(
                json!({"direction": {"action":"a","focal_point":"f","composition":"c","brief_hash":"x"}})
            )
        ));
        assert!(!ok("edit_scene_prompt", base.clone()));
        assert!(ok(
            "edit_scene_narration",
            with(json!({"text":"hola","regenerate_image":true}))
        ));
        assert!(!ok("edit_scene_narration", with(json!({"text":""}))));
        assert!(ok("set_scene_voice", with(json!({"voice_id":"default"}))));
        assert!(ok(
            "set_scene_voice",
            with(json!({"voice_id":null,"regenerate":false}))
        ));
        assert!(!ok("set_scene_voice", base.clone()));
        assert!(ok("redo_scene", with(json!({"narration":true}))));
        assert!(ok("redo_scene", base.clone()));
        assert!(!ok("redo_scene", with(json!({"narration":"si"}))));
        assert!(ok("revert_scene_image", with(json!({"revision":1}))));
        assert!(!ok("revert_scene_image", with(json!({"revision":0}))));
        assert!(ok("get_scene_preview", with(json!({"revision":2}))));
        assert!(ok(
            "get_scene_preview",
            with(
                json!({"times":[0,0.5,1],"contacts":[{"source":"a","target":"b","source_xy":[0,0],"target_xy":[0,0],"interval":[0,1],"max_px":3}]})
            )
        ));
        assert!(!ok("get_scene_preview", with(json!({"times":[1.1]}))));
        assert!(!ok("get_scene_preview", with(json!({"contacts":[{}]}))));
        let track = json!({"target":"arm","keys":vec![json!({"t":0});32]});
        assert!(ok(
            "submit_scene_art",
            with(
                json!({"dry_run":true,"svg":"<svg/>","motion":{"tracks":vec![track.clone();120]}})
            )
        ));
        assert!(!ok(
            "submit_scene_art",
            with(json!({"svg":"<svg/>","motion":{"tracks":vec![track;121]}}))
        ));
        // Sin scene_id ninguna herramienta por escena es válida.
        for name in ["get_scene_prompt", "redo_scene"] {
            assert!(!ok(name, json!({"project_id":"p1"})), "{name}");
        }
    }

    #[test]
    fn scene_3d_tools_reject_paths_and_ambiguous_requests() {
        let ok = |name: &str, args: Value| check(name, &args).unwrap().is_ok();
        let scene = |extra: Value| {
            let mut v = json!({"project_id":"p1","scene_id":"s01"});
            v.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            v
        };
        assert!(ok("submit_scene_3d", scene(json!({"document":{}}))));
        assert!(ok("submit_scene_3d", scene(json!({"remove":true}))));
        assert!(!ok("submit_scene_3d", scene(json!({}))));
        assert!(!ok("submit_scene_3d", scene(json!({"remove":false}))));
        assert!(!ok(
            "submit_scene_3d",
            scene(json!({"document":{},"remove":true}))
        ));
        assert!(ok(
            "submit_story_3d",
            json!({"project_id":"p1","design":{}})
        ));
        assert!(!ok("submit_story_3d", json!({"project_id":"p1"})));
        assert!(!ok(
            "submit_story_3d",
            json!({"project_id":"../p","design":{}})
        ));
        for id in ["../s01", "s01/..", "/etc"] {
            let args = json!({"project_id":"p1","scene_id":id,"document":{}});
            assert!(!ok("submit_scene_3d", args), "{id}");
        }
        assert!(ok("preview_scene_3d", scene(json!({"max_px":480}))));
        let batch = json!({"project_id":"p1","scenes":[{"scene_id":"s01","document":{}}]});
        assert!(ok("submit_scene_3d", batch));
        assert!(!ok("submit_scene_3d", scene(json!({"scenes":[]}))));
        assert!(ok("preview_scene_3d", json!({"project_id":"p1","scene_ids":["s01","s02"]})));
        assert!(!ok("preview_scene_3d", json!({"project_id":"p1"})));
        assert!(ok(
            "approve_scenes_3d",
            json!({"project_id":"p1","approvals":[{"scene_id":"s01","review_token":"abc"}]})
        ));
        assert!(!ok("preview_scene_3d", scene(json!({"max_px":4000}))));
        assert!(ok(
            "assemble_video",
            json!({"project_id":"p1","use_3d":false})
        ));
    }

    #[test]
    fn create_project_cannot_be_called_without_declaring_who_decided() {
        let ok = |extra: Value| {
            let mut args = json!({"title":"t","target_seconds":60,"aspect":"9:16"});
            args.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            check("create_project", &args).unwrap().is_ok()
        };
        assert!(!ok(json!({})), "sin decisions no se crea el proyecto");
        assert!(!ok(json!({"decisions": "yes"})));
        assert!(ok(json!({"decisions": "confirmed_by_user"})));
        assert!(ok(
            json!({"decisions": "confirmed_by_user", "asked": ["topic", "voice", "ai_mode"]})
        ));
        assert!(!ok(
            json!({"decisions": "confirmed_by_user", "asked": ["clima"]})
        ));
        assert!(ok(
            json!({"decisions": "delegated_by_user", "voice_mode": "narrador", "ai_mode": "optimizado"})
        ));
        assert!(!ok(
            json!({"decisions": "delegated_by_user", "voice_mode": "dos voces"})
        ));
        assert!(!ok(
            json!({"decisions": "delegated_by_user", "ai_mode": "gratis"})
        ));
        assert!(ok(
            json!({"decisions": "confirmed_by_user", "style_description": "acuarela suave"})
        ));
        assert!(!ok(
            json!({"decisions": "confirmed_by_user", "style_description": "x".repeat(801)})
        ));
    }
}
