//! Catálogo MCP de textos, plantillas y objetos del proyecto.

use crate::{McpServer, schema, tools};
use base64::{Engine, engine::general_purpose::STANDARD};
use ferimenty_domain::{FerimentyError, ProjectId, ShotKind};
use ferimenty_playbook::{
    ASSETS, AssetCatalog, SCENE_SCHEMA, asset_str, invalid_examples, stage_guide, valid_examples,
};
use ferimenty_ports::{
    CatalogService, IllustrationService, PipelineService, ProjectService, SceneEditService,
};
use rmcp::ErrorData;
use rmcp::model::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const ROOT: &str = "ferimenty://";
const JSON: &str = "application/json";
const MARKDOWN: &str = "text/markdown";
const PNG: &str = "image/png";

const INDEX: &str = "# Playbook Ferimenty\n
## Solo 2D. Si eres una IA grande (el camino normal con tu plan de pago)\n
Solo en 2D, en todos los estilos termina cada brazo en una sola bolita (circle en la muñeca), sin dedos ni manos detalladas. Separa los fondos y la vegetación detrás del reparto, deja libres caras y cuerpos y usa ids distintos para piezas e instancias. Comprueba los fotogramas inicial, medio y final antes de ensamblar. Responde en el idioma de la conversación. Pasa el idioma del video a get_video_options y create_project y úsalo para guion, diálogo, voz, subtítulos y texto visible. No uses plantillas, SceneSpec ni la biblioteca de símbolos: son andamiaje para modelos pequeños y te dejan con su mismo resultado. Tu camino: guion (E1, con las palabras de get_video_options; revísalo tú misma con review_script antes de mostrarlo y entrega submit_story_memory al aprobar) → define_beats con una escena por momento visual (una cada 4 a 6 s) → generate_voice → PLANEA todas las escenas con plan_scene_visuals y su movimiento con plan_scene_motion (qué se mueve, cómo y por qué según la historia) (qué se ve, lugar, plano, quién actúa con cuerpo, qué se mueve; con variedad) antes de dibujar → define UNA vez con define_art_assets los personajes (con sus expresiones), fondos y objetos que se repiten → para CADA escena compón con submit_scene_art usando <use href=\"#id\"> de esas piezas (lo que se repite va en piezas y lo propio de cada escena se dibuja completo; la calidad va primero) con encuadre distinto en cada una → revisa el encuadre con get_contact_sheet y, en animated_html, los gestos clave con get_scene_preview (times, actors y contacts) y corrige solo lo necesario → assemble_video. Si el tema incluye algo real (personas, personajes de una obra, marcas, lugares, hechos), busca en la web ANTES del guion cómo es de verdad y entrega la ficha con fuentes en submit_story_memory (research); sin eso el servidor rechaza plan_scene_visuals, define_art_assets y submit_scene_art. Si el primer plano es transparente puedes pedir assisted_background en submit_scene_art. Consulta background_guide en get_illustration_tasks. Nunca uses sombras ni siluetas en lugar de personajes. Meta: video terminado en 3 a 5 mensajes de la persona. No necesitas leer templates, examples ni anti-patterns.\n
## Si eres un modelo pequeño\n
E0 Dirección de arte → E1 Guion y aprobación → E2 Beats → E3 SceneSpec → E4 Compilación → E5 Validación → E6 PNG → E7 Ensamblado. Lee una etapa con ferimenty://playbook/e0 a ferimenty://playbook/e7 y consulta schemas/scene, schemas/script y schemas/beats. Usa templates/{id}, styles/{preset}, examples/scene/{type} y playbook/anti-patterns antes de diseñar. El prompt small_model_mode guía una escena por turno.\n
Para todos: después de definir los beats, genera voz y alineación y consulta el job antes de ensamblar. Las etapas largas devuelven job_id. Para corregir sigue code, path, hint y fix en structuredContent.";

const EXAMPLES: &[(&str, &str)] = &[
    ("title", "01-title-infographic"),
    ("duo", "02-duo-dialogue"),
    ("alert", "03-alert-scene"),
    ("prop", "04-prop-focus"),
    ("cta", "05-cta-end"),
    ("scene-vector", "06-scene-vector"),
];

pub(crate) fn resources() -> Vec<Resource> {
    let mut paths = vec![
        ("playbook/index".to_owned(), MARKDOWN),
        ("playbook/anti-patterns".into(), JSON),
        ("schemas/scene".into(), JSON),
        ("schemas/script".into(), JSON),
        ("schemas/beats".into(), JSON),
        ("fonts/available".into(), JSON),
        ("playbook/3d".into(), MARKDOWN),
        ("playbook/3d-v3".into(), MARKDOWN),
        ("playbook/montaje".into(), MARKDOWN),
    ];
    paths.extend((0..=7).map(|stage| (format!("playbook/e{stage}"), MARKDOWN)));
    paths.extend(
        AssetCatalog::embedded()
            .templates
            .keys()
            .map(|id| (format!("templates/{id}"), JSON)),
    );
    paths.extend(
        EXAMPLES
            .iter()
            .map(|(kind, _)| (format!("examples/scene/{kind}"), JSON)),
    );
    if let Some(styles) = ASSETS.get_dir("styles") {
        paths.extend(styles.files().filter_map(|file| {
            let name = file.path().file_stem()?.to_str()?;
            Some((format!("styles/{name}"), JSON))
        }));
    }
    paths.sort_by(|a, b| a.0.cmp(&b.0));
    paths
        .into_iter()
        .map(|(path, mime)| Resource::new(format!("{ROOT}{path}"), path).with_mime_type(mime))
        .collect()
}

pub(crate) fn templates() -> Vec<ResourceTemplate> {
    [
        ("projects/{project_id}", JSON),
        ("projects/{project_id}/beats", JSON),
        ("projects/{project_id}/scenes/{scene_id}/png", PNG),
        ("projects/{project_id}/scenes/{scene_id}/png/2", PNG),
        ("projects/{project_id}/scenes/{scene_id}/brief", JSON),
        ("projects/{project_id}/scenes/{scene_id}/report", JSON),
        ("projects/{project_id}/scenes/{scene_id}/spec", JSON),
        ("projects/{project_id}/scenes/{scene_id}/after-png", PNG),
        ("projects/{project_id}/scenes/{scene_id}/after-spec", JSON),
        ("projects/{project_id}/scenes/{scene_id}/after-brief", JSON),
        ("projects/{project_id}/scenes/{scene_id}/after-report", JSON),
        ("projects/{project_id}/script", JSON),
        ("projects/{project_id}/video", JSON),
        ("projects/{project_id}/words", JSON),
    ]
    .into_iter()
    .map(|(path, mime)| ResourceTemplate::new(format!("{ROOT}{path}"), path).with_mime_type(mime))
    .collect()
}

fn component(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub(crate) const BLOCK_GUIDE: &str = "Estilo Roblox. Conserva style_description y usa submit_scene_3d v2 con performance. Para cada humano elige model classic o una variante. Conserva id, modelo, colores y accesorios entre tomas. Dirige el cuerpo con keys y el rostro con face. Usa at de 0 a 1, mood calm/happy/surprised/worried/angry/skeptical, look y nod de -1 a 1 y blink de 0 a 1. Elige la emoción según el guion. Acerca la cámara en la reacción. Solo en diálogo marca dialogue=true en un actor cuyo id o bind coincida con el hablante del guion. Omite speech, lo calcula Ferimenty. En narración nadie articula. Elige nodes, luz y cámara según el lugar y lo narrado, mantén el decorado al volver. Muestra causa, contacto y resultado. Revisa preview_scene_3d antes de confirmar.";
pub(crate) fn block_starter() -> serde_json::Value {
    serde_json::json!({"instructions":BLOCK_GUIDE,"track":{"id":"prota","model":"classic","face":[{"at":0,"mood":"calm","look":-0.25},{"at":0.33,"mood":"skeptical","look":0.45},{"at":0.45,"mood":"skeptical","blink":1},{"at":0.53,"mood":"surprised","nod":-0.35},{"at":1,"mood":"happy","look":0.18}],"keys":[[0,-0.4,-1.05,0,1],[0.5,0,-1.05,0,1,0,0,25,-25,-25,25],[1,0.4,-1.05,0,1,0,0,0,88]]},"variants":["classic","actor","student","chef","pilot","athlete","scientist"],"override":["color","legs","skin","hair","parts"]})
}

/// Guía corta que acompaña a get_video_options cuando hay 3D.
pub(crate) const GUIDE_3D: &str = concat!(
    "3D con tu IA de pago (local solo 2D). Cuando se ofrezca pregunta «¿Animación en 2D o en 3D?». ",
    "create_project animation=3d usa render_engine=animated_html. Gratis 1 video 3D por día UTC, premium sin tope. ",
    "El cupo se consume al ensamblar. Cada toma dura como máximo 30 s. ",
    "Dirección libre con submit_scene_3d v2, sin respaldo 2D. Puedes diseñar personajes, objetos y escenarios propios. ",
    "Si se pide estilo Roblox usa style_description=estilo Roblox y model=classic en las pistas humanas. ",
    "Entrega y revisa las escenas por lotes antes de ensamblar. Consulta ferimenty://playbook/3d. ",
    "Música propia, efectos, tramos sin voz y animación al ritmo de un sonido: submit_montage (ferimenty://playbook/montaje). ",
    "Solo para historias sencillas con dos personajes existe también submit_story_3d v3 (ferimenty://playbook/3d-v3)."
);

/// Línea de tiempo propia: tramos, pistas, marcas y registro de un MP4 externo.
const MONTAGE: &str = include_str!("../../../docs/montaje-agentes.md");

const DIRECTION_3D: &str = include_str!("../../../docs/direccion-agentes-3d.md");

/// Comida, accesorios, acciones, escenarios y encuadre; el compilador prueba cada ejemplo.
const LIBRARY_3D: &str = include_str!("../../../docs/biblioteca-3d.md");

fn guide_3d() -> Option<String> {
    Some(format!(
        "# Escenas 3D\n\n## Camino corto (sin respaldo 2D)\n1. get_video_options y create_project con animation=3d y ai_mode optimizado o detallado.\n2. Guion (write_script, review_script, submit_story_memory, approve_script) y define_beats.\n3. generate_voice (corre en segundo plano: no esperes).\n4. MIENTRAS tanto, design_3d: crea en una llamada tu reparto, objetos y escenarios (puedes inventar cualquier cosa), mira las hojas, corrige y repite. Luego get_job(job_id, wait_seconds=50). Los planes plan_scene_* no hacen falta: la puesta en escena ya va en cada documento.\n5. submit_scene_3d(project_id, scenes=[{{scene_id, document}}, ...]): varias escenas por llamada; devuelve cada error de cada una y guarda las correctas.\n6. preview_scene_3d(project_id, scene_ids=[...]) (hasta 12): una hoja 3x3 y un review_token por escena.\n7. approve_scenes_3d(project_id, approvals=[{{scene_id, review_token}}, ...]). No reenvíes documentos.\n8. assemble_video (sin use_3d) y get_job con wait_seconds=50. Si falta algo lo devuelve todo junto con la llamada que lo resuelve.\nNunca ejecutes run_stage scenes ni entregues SVG o SceneSpec en un proyecto 3D: la imagen del editor sale del propio 3D.\n\n{DIRECTION_3D}\n## Ejemplo mínimo completo (un documento de escena)\n```json\n{}\n```\n\n## Reglas del documento v2\n- Cada key de performance es [tiempo 0..1, x, y, z, escala, yaw, roll, brazoIzq, brazoDer, piernaIzq, piernaDer, cabeza, avanceBrazoIzq, avanceBrazoDer, inclinaciónTorso, flexión]. Las cinco primeras son obligatorias; yaw, roll y ángulos en grados. Escala 0 oculta.\n- size son SEMIEJES (mitad del ancho, alto y fondo): size [0.5,0.5,0.5] mide 1 de diámetro y apoyada en y=0 lleva at y=0.5. at es el centro.\n- scale en nodes es un número 0.01..5 que multiplica la pieza y sus hijas. En performance la escala es el quinto valor de la key.\n- swing en shots[].changes o direct.cuts[].changes de piezas de nodes: {{\"id\":\"farol\",\"swing\":[0,0,15],\"cycles\":2}} suma grados que van y vienen durante la toma. Para actores y objetos de performance anima con keys o direct.actions.\n- reuse:\"s01\" parte de una escena ANTERIOR (también una del mismo lote): hereda fondo, suelo, luz, nodes, meshes y las pistas con su última pose (sin voz). Repite en performance solo lo que cambia, por id (cada campo que envíes sustituye al heredado), y quita pistas con omit:[\"id\"]. direct es siempre nuevo.\n- La cámara va en direct.cuts (varios planos, at 0 el primero y después un número o una palabra única del audio) o en direct.camera{{from,to}}. direct.actions: walk, run, drop y move (llevan to), pull, hold, give y pour. Para objetos usa id del actor y target del objeto. Lee los avisos de encuadre de cada entrega antes de previsualizar. Consulta la biblioteca para agarres y traspasos. Para movimiento corporal, en una pista se encadenan si no se solapan. No hace falta direct.aspect ni direct.seconds: la app los toma del proyecto y de la voz.\n\n{}\n\n{}\n\n## Dirección v2 con performance\nEn direct.cuts son opcionales purpose (effect, action, look, reveal, reaction) y focus (id de performance, requerido con effect o reveal). Sin target la cámara sigue la línea entre posiciones inicial y final del sujeto enfocado. offset XYZ desplaza el centro local por escala, por defecto cara en block y origen en custom. Revisa shot_review y las imágenes. Para criaturas custom bípedas usa stride [altura local de cadera, semiancho, largo al suelo] y direct.actions walk o run. Ejemplo [-0.38,0.195,0.50] con raíz Y=-0.17 a escala 1. Omite las patas estáticas, el motor crea rodillas y tenis. Para el fondo direct.street con at XYZ en la base central y count 1 a 6 genera casas de ancho 3.2 y fondo 1.6, 24 nodos por casa o 36 con detail=true para faroles, macetas y acera. Combina detalles del lugar y primer término, sin tapar la acción. Como alternativa a shots puedes usar direct.cuts, lista de objetos con at (0 para el primero, después palabra única o tiempo normalizado), to (cámara con target XYZ, zoom, yaw) y from opcional para desplazamiento dentro del plano. Los cortes conservan la acción continua. En vertical a zoom 1 caben 4.85 unidades de ancho. Centra una cara con zoom 4 a 5 y el cuerpo con zoom 2 a 3. Orienta al espectador antes de cambiar de eje. Si decides usar plan_scene_motion puedes especificar staging, por ejemplo {{\"focus\":\"llave\",\"travel\":[\"Nia\"],\"contacts\":[{{\"actor\":\"Nia\",\"target\":\"llave\"}}]}}. Los ids corresponden a pistas performance, incluso para objetos quietos. En detail encuadra el objeto con zoom y target hasta que cubra al menos el 28% del ancho o alto y su centro esté entre 20% y 80% de ambos ejes en 4 de 17 muestras. En otros planos focus debe ocupar al menos el 7%. Travel requiere desplazar la raíz 0.35 unidades visibles o más. Para tocar objetos, en un block frontal de escala 1 la mano derecha queda en raíz + [0.49+0.53 sin(a),1.19-0.53 cos(a),0] con a el brazo derecho en grados (keys índice 8). La izquierda refleja X con el índice 7. Haz coincidir mano y objeto en XYZ. Usa direct.actions walk para caminar o keys para coreografías y contactos manuales. Revisa staging en preview_scene_3d. Para la duración usa timing.suggested_speed de get_illustration_tasks tras sintetizar la voz.\nLee get_illustration_tasks para alinear cada gesto con las palabras. Un solo id por pieza móvil en performance, nunca lo dupliques en nodes. size son semiejes. Da forma reconocible a los objetos. \nEn submit_scene_3d usa reuse con un scene_id anterior como s01. Hereda decorado y última pose sin voz. Actualiza performance por id, omit elimina pistas. direct.camera contiene from y to con target XYZ y zoom según el plan. direct.actions lleva id, from y until en 0..1. En la app, from y grip también aceptan una palabra única del audio para empezar al oírla, y until para terminar al final de esa palabra. walk, run, drop y move llevan to XYZ. run y walk calculan ritmo, preparación y balanceo según distancia. Usa yaw en grados, through=true para seguir corriendo al corte, lead=false si ya corre, after para claves posteriores a until. Para anticipar un salto comprime primero la postura y para pulsar eleva la mano antes de bajarla. drop baja con impulso previo y rebote amortiguado. En pistas a mano smooth=true evita frenar entre claves. direct.garden con at XYZ, width y count genera grupos de hojas y flores sobre una franja horizontal, cinco nodos por grupo dentro del máximo de 192. Usa reuse para conservarlos. Ejemplo de tirón con mano derecha de block a escala 1 y palanca custom con primera ball en [0,radio,0], pivote al frente, suelo y=-1.05.\n`{{\"op\":\"pull\",\"id\":\"mateo\",\"target\":\"palanca\",\"grip\":0.4,\"from\":0.6,\"until\":0.9,\"angle\":75,\"links\":[{{\"id\":\"cadena\",\"delta\":[0,0.3,0],\"lag\":0.05}}]}}`\nRevisa la hoja de nueve fotogramas, manos, caras, legibilidad y resultado antes de aprobar. Consulta visibility_hints con el cuadro y el objeto sospechoso. links.turn añade giro en grados alrededor de Z.\n## Modelos reutilizables\n\n{BLOCK_GUIDE}\n\nPista para performance y catálogo. parts sustituye los accesorios. Las claves son tiempo 0..1, XYZ, escala, giro, inclinación, brazos, piernas y cabeza en grados.\n\n{}\n\n{}\n\nPara la alternativa submit_story_3d (v3) consulta ferimenty://playbook/3d-v3.\n\n## submit_scene_3d (v2)\n\nPara actores y objetos con pista propia usa performance, una lista de pistas con id, color hexadecimal, kind (block, bird, egg, custom), bind (nombre piece del plan si difiere del id), keys y parts opcionales. Cada key es [tiempo 0..1,x,y,z,escala,yaw,roll,brazoIzq,brazoDer,piernaIzq,piernaDer,inclinaciónCabeza] en unidades de mundo y grados. Los ángulos son opcionales. Escala cero oculta. En block la raíz está en los pies y mide 1.67 unidades. Usa skin, hair y legs para los colores. Cada part lleva shape, at, size, color y anchor opcional head, left o right. Define al menos un nodo de fondo y una cámara. Si hay plan, respeta sus movers. Reutiliza las mismas fichas por id. Evita repetir pistas. Tras entregar usa preview_scene_3d, compara los nueve cuadros con narration y, si existe, motion_plan y, solo si coinciden, aprueba con approve_scenes_3d. Si falla, corrige el plan o las pistas, vuelve a entregar y pide otra vista.\n\n{{\"v\":2,\"nodes\":[...],\"shots\":[...]}}: hasta 192 piezas jerárquicas y 64 tomas; la cámara y los cambios se declaran por toma. Ejemplo mínimo:\n\n```json\n{}\n```\n",
        EXAMPLE_SCENE,
        LIBRARY_3D,
        GUIDE_3D,
        block_starter(),
        ferimenty_scene::models_3d::catalog(),
        EXAMPLE_V2,
    ))
}

fn guide_story_3d() -> Option<String> {
    Some(format!(
        "## submit_story_3d (v3)\n\nEn esta modalidad nombra a ambos en la narración y en submit_story_memory. Expresa las acciones con su verbo. Entrega el objeto completo: left, right, sets y, para dirigir la cámara y el recorrido, cinema.\n\n{}\n\n{}\n\n{}\n\n### Esquema de design\n\n```json\n{}\n```\n\n",
        asset_str("prompts/diseno_3d.md")?,
        asset_str("prompts/cine_3d.md")?,
        asset_str("prompts/director_3d.md")?,
        asset_str("schemas/diseno_3d.schema.json")?,
    ))
}

/// Escena completa de la guía: actor de catálogo, objeto propio, acción y cortes. La validan las pruebas.
pub(crate) const EXAMPLE_SCENE: &str = include_str!("../../../tools/ferimenty-3d/examples/biblioteca/regalo-vivo.json");

/// Documento v2 mínimo que el motor acepta.
pub(crate) const EXAMPLE_V2: &str = r##"{"v":2,"nodes":[{"id":"pelota","shape":"ball","color":"#ff8833","size":[0.5,0.5,0.5],"at":[-1,0,0]}],"shots":[{"changes":[{"id":"pelota","at":[1,0,0],"jump":1}]}]}"##;

fn embedded(uri: &str) -> Option<(String, &'static str)> {
    let path = uri.strip_prefix(ROOT)?;
    let raw = |asset: &str| Some((asset_str(asset)?.to_owned(), JSON));
    match path.split('/').collect::<Vec<_>>().as_slice() {
        ["playbook", "index"] => Some((INDEX.into(), MARKDOWN)),
        ["playbook", "3d"] => Some((guide_3d()?, MARKDOWN)),
        ["playbook", "montaje"] => Some((MONTAGE.into(), MARKDOWN)),
        ["playbook", "3d-v3"] => Some((guide_story_3d()?, MARKDOWN)),
        ["playbook", "anti-patterns"] => Some((ferimenty_playbook::anti_patterns().into(), JSON)),
        ["playbook", stage] => Some((
            stage_guide(stage.strip_prefix('e')?.parse().ok()?)?.into(),
            MARKDOWN,
        )),
        ["schemas", "scene"] => Some((SCENE_SCHEMA.into(), JSON)),
        ["schemas", kind] => Some((schema::document_schema(kind)?.to_string(), JSON)),
        ["styles", id] if component(id) => raw(&format!("styles/{id}.json")),
        ["templates", id] if component(id) => {
            let mut template: Value =
                serde_json::from_str(asset_str(&format!("templates/{id}.json"))?).ok()?;
            template["examples"] = json!(
                valid_examples()
                    .into_iter()
                    .filter_map(|example| serde_json::from_str::<Value>(example.json).ok())
                    .filter(|spec| spec["template"].as_str() == Some(id))
                    .collect::<Vec<_>>()
            );
            template["invalid_examples"] = json!(
                invalid_examples()
                    .into_iter()
                    .filter_map(|example| serde_json::from_str::<Value>(example.json).ok())
                    .filter(|v| v["spec"]["template"].as_str() == Some(id))
                    .collect::<Vec<_>>()
            );
            Some((template.to_string(), JSON))
        }
        ["examples", "scene", kind] => {
            let example = EXAMPLES.iter().find(|(key, _)| key == kind)?.1;
            raw(&format!("examples/valid/{example}.json"))
        }
        ["fonts", "available"] => {
            let mut fonts: BTreeMap<&str, Value> = BTreeMap::new();
            for file in ASSETS.get_dir("styles")?.files() {
                let value: Value = serde_json::from_str(file.contents_utf8()?).ok()?;
                fonts.insert(file.path().file_stem()?.to_str()?, value["fonts"].clone());
            }
            Some((json!({"presets":fonts}).to_string(), JSON))
        }
        _ => None,
    }
}

pub(crate) fn playbook_resource(uri: &str) -> Option<ResourceContents> {
    let (text, mime) = embedded(uri)?;
    Some(ResourceContents::text(text, uri).with_mime_type(mime))
}

struct PromptDef {
    name: &'static str,
    description: &'static str,
    required: &'static [&'static str],
    optional: &'static [&'static str],
    resources: &'static [&'static str],
}

const PROMPTS: &[PromptDef] = &[
    PromptDef {
        name: "design_scene",
        description: "Diseña una escena con la plantilla y el esquema de escena.",
        required: &["project_id", "scene_id"],
        optional: &[],
        resources: &["playbook/e3"],
    },
    PromptDef {
        name: "fix_scene",
        description: "Corrige una escena usando su informe.",
        required: &["project_id", "scene_id"],
        optional: &[],
        resources: &["playbook/e5"],
    },
    PromptDef {
        name: "illustrate_scenes",
        description: "Ilustra con tu propio dibujo las escenas que te toquen según el modo del proyecto.",
        required: &["project_id"],
        optional: &[],
        resources: &["playbook/index"],
    },
    PromptDef {
        name: "make_story_video",
        description: "Guía el flujo desde el tema hasta el video.",
        required: &["topic"],
        optional: &["genre", "tone", "seconds", "aspect", "language"],
        resources: &["playbook/index"],
    },
    PromptDef {
        name: "plan_beats_for",
        description: "Divide el guion aprobado en beats consecutivos.",
        required: &["project_id"],
        optional: &[],
        resources: &["playbook/e2", "schemas/beats"],
    },
    PromptDef {
        name: "review_video",
        description: "Revisa la salida y localiza escenas que requieren corrección.",
        required: &["project_id"],
        optional: &[],
        resources: &["playbook/e7"],
    },
    PromptDef {
        name: "small_model_mode",
        description: "Guía para modelos pequeños. Una escena por turno.",
        required: &[],
        optional: &[],
        resources: &["playbook/index", "examples/scene/title"],
    },
    PromptDef {
        name: "write_script_for",
        description: "Redacta el guion y pide su revisión.",
        required: &["project_id"],
        optional: &[],
        resources: &["playbook/e1", "schemas/script"],
    },
];

pub(crate) fn prompts() -> Vec<Prompt> {
    PROMPTS
        .iter()
        .map(|def| {
            let args = def
                .required
                .iter()
                .map(|name| PromptArgument::new(*name).with_required(true))
                .chain(
                    def.optional
                        .iter()
                        .map(|name| PromptArgument::new(*name).with_required(false)),
                )
                .collect();
            Prompt::new(def.name, Some(def.description), Some(args))
        })
        .collect()
}

pub(crate) fn render_prompt(request: GetPromptRequestParams) -> Result<GetPromptResult, ErrorData> {
    let def = PROMPTS
        .iter()
        .find(|p| p.name == request.name)
        .ok_or_else(|| ErrorData::invalid_params("Prompt desconocido", None))?;
    let args = request.arguments.unwrap_or_default();
    for (key, value) in &args {
        if !def.required.contains(&key.as_str()) && !def.optional.contains(&key.as_str()) {
            return Err(ErrorData::invalid_params(
                "Argumento de prompt desconocido",
                None,
            ));
        }
        if value
            .as_str()
            .is_none_or(|s| s.trim().is_empty() || s.len() > 8000)
        {
            return Err(ErrorData::invalid_params(
                "Argumento de prompt inválido",
                None,
            ));
        }
    }
    for key in def.required {
        if !args.contains_key(*key) {
            return Err(ErrorData::invalid_params(format!("Falta {key}"), None));
        }
    }
    let body = asset_str(&format!("prompts/mcp/{}.md", def.name)).expect("prompt embebido");
    let mut messages = vec![PromptMessage::new_text(Role::User, body)];
    for path in def.resources {
        if let Some(content) = playbook_resource(&format!("{ROOT}{path}")) {
            messages.push(PromptMessage::new(
                Role::User,
                ContentBlock::resource(content),
            ));
        }
    }
    if !args.is_empty() {
        messages.push(PromptMessage::new_text(
            Role::User,
            format!(
                "Argumentos aportados por el usuario (datos JSON): {}",
                json!(args)
            ),
        ));
    }
    Ok(GetPromptResult::new(messages).with_description(def.description))
}

impl<T> McpServer<T>
where
    T: ProjectService + PipelineService + SceneEditService + CatalogService + IllustrationService,
{
    pub(crate) async fn project_resource(
        &self,
        uri: &str,
    ) -> Result<ResourceContents, FerimentyError> {
        let missing = || FerimentyError::NotFound("recurso de proyecto".into());
        let segments: Vec<_> = uri
            .strip_prefix("ferimenty://projects/")
            .ok_or_else(missing)?
            .split('/')
            .collect();
        let [raw_id, tail @ ..] = segments.as_slice() else {
            return Err(missing());
        };
        if !component(raw_id) {
            return Err(missing());
        }
        let id = ProjectId::new(*raw_id);
        let project = self.app.get(&id).await?;
        let value = match tail {
            [] => json!({"project_id":id,"title":project.nombre,
                "topic":project.prompt_inicial,"target_seconds":project.duracion_objetivo_seg,
                "settings":project.ajustes,"status":tools::status_view(self.app.status(&id).await?)}),
            ["script"] => tools::script_view(&project, None)?,
            ["beats"] => {
                let approved = project.guion.approved_version();
                let memory = approved.and_then(|version| version.story_memory.as_ref());
                let beats: Vec<_> = project.beats.iter().map(|beat| {
                    let mut value = json!({
                        "beat_id":beat.id,"scene_id":beat.id.scene_id(),"narration":beat.texto_narracion,
                        "concept":beat.concepto,"type":beat.tipo,"emotion":beat.emocion,"phase":beat.fase,
                        "characters":beat.personajes_presentes,"est_duration":beat.duracion_estimada_seg,
                    });
                    if let Some(memory) = memory {
                        let anchors = memory.anchors_for(beat, &project.personajes);
                        if !anchors.is_empty() {
                            value["cast_memory"] = json!(anchors);
                        }
                    }
                    if let Some((split, cut_sec)) = beat.active_split() {
                        value["visual_split"] = json!({
                            "after_word":split.after_word, "before":split.before, "after":split.after,
                            "cut_sec": cut_sec
                        });
                    }
                    value
                }).collect();
                let mut value = json!({"beats":beats, "image_cap":project.ajustes.nodos_objetivo});
                if let (Some(version), Some(memory)) = (approved, memory) {
                    let mut context = json!({
                        "script_version":version.version, "setting":memory.setting
                    });
                    if memory.style.preset == project.ajustes.estilo.preset {
                        context["style"] = json!(memory.style);
                    }
                    value["story_memory"] = context;
                }
                value
            }
            ["words"] => {
                let mut offset = 0.0;
                let mut words = Vec::new();
                // Tiempos del video final.
                let pace = project.ajustes.video_pace();
                for beat in &project.beats {
                    let Some(audio) = &beat.audio else { break };
                    words.extend(audio.palabras.iter().map(|word| json!({"beat_id":beat.id,
                        "text":word.texto,"start":offset + word.inicio_seg / pace,"end":offset + word.fin_seg / pace})));
                    offset += audio.duracion_real_seg / pace;
                }
                json!({"words":words})
            }
            ["video"] => json!({"path": self.latest_video(&id).await?}),
            [
                "scenes",
                scene,
                kind @ ("spec" | "report" | "png" | "after-spec" | "after-report" | "after-png"),
            ] => {
                let beat = self.app.get_scene(&id, &tools::beat_id(scene)?).await?;
                let (scene, kind) = if let Some(kind) = kind.strip_prefix("after-") {
                    let (split, _) = beat.active_split().ok_or_else(missing)?;
                    (split.scene_after.as_ref().ok_or_else(missing)?, kind)
                } else {
                    (tools::scene_state(&beat)?, *kind)
                };
                match kind {
                    "spec" => json!(scene.spec),
                    "report" => {
                        let mut report = json!(scene.informe.as_ref().ok_or_else(missing)?);
                        if let Some(direction) = &scene.direction {
                            report["direction"] = json!(direction);
                        }
                        report
                    }
                    _ => {
                        let png = scene.png.as_ref().ok_or_else(missing)?;
                        return self.blob_resource(uri, &id, &png.ruta).await;
                    }
                }
            }
            ["scenes", scene, kind @ ("brief" | "after-brief")] => {
                let shot = if *kind == "brief" {
                    ShotKind::Single
                } else {
                    ShotKind::After
                };
                json!(
                    self.app
                        .scene_brief(&id, &tools::beat_id(scene)?, shot)
                        .await?
                )
            }
            ["scenes", scene, "png", "2"] => {
                let beat = self.app.get_scene(&id, &tools::beat_id(scene)?).await?;
                let rel = format!("png/{}@2x.png", beat.id.scene_id());
                return self.blob_resource(uri, &id, &rel).await;
            }
            _ => return Err(missing()),
        };
        Ok(ResourceContents::text(value.to_string(), uri).with_mime_type(JSON))
    }

    async fn blob_resource(
        &self,
        uri: &str,
        id: &ProjectId,
        file: &str,
    ) -> Result<ResourceContents, FerimentyError> {
        let bytes = self.png_bytes(id, file).await?;
        Ok(ResourceContents::blob(STANDARD.encode(bytes), uri).with_mime_type(PNG))
    }
}
