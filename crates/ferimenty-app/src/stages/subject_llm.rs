//! Clase del sujeto cuando el director no la escribe y el código no conoce el sustantivo (F0.3).
//!
//! Dos llamadas cortas, con salida cerrada (`enum` de las clases) y solo con `FERIMENTY_SCENE_SUBJECT_CLASS=1`:
//! - `classify_subject`: clasifica el sustantivo del plano. Un 4B no reconoce siempre un sustantivo que el
//!   léxico no tiene, pero elegir UNA clase de una lista cerrada le sale mucho mejor que dibujarlo libre.
//! - `carry_story_subject`: si el director eligió como sujeto algo que no es una especie («mano», «sonido»),
//!   el plano muestra al protagonista de la historia en vez de un marcador. El protagonista se decide una vez
//!   por proyecto, de la idea.
//!
//! Los ejemplos de los prompts son sustantivos que NO están en F0.3 ni en F0.4.

use crate::core::Ctx;
use ferimenty_domain::{DirectionSubject, FerimentyError, Project, SceneDirection};
use ferimenty_playbook::subject_class::{self, CLASSES};
use ferimenty_ports::{ChatRequest, LlmRole, Thinking};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const CLASS_GUIDE: &str = "Clases: persona (un ser humano o su rol: niña, doctor, público), mamifero, ave, reptil_anfibio, pez (animales que viven en el agua), cefalopodo, insecto (insectos, arañas y bichos pequeños), vehiculo_terrestre, vehiculo_aereo, vehiculo_acuatico, maquina (aparato con motor o mecanismo: lavadora, grúa), instrumento (de música), edificio (una construcción), fenomeno_lugar (clima, paisaje o lugar), otro (utensilios y objetos simples sin motor, como una taza o una silla, y cualquier cosa que no encaje). Elige la clase por la FORMA física de lo que hay que dibujar.";

type Cache = Mutex<HashMap<String, Option<(String, String)>>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn real_model(ctx: &Ctx) -> bool {
    ctx.inner.d.llm.describe().adapter != "fake"
}

async fn ask(ctx: &Ctx, system: String, user: String, schema: Value) -> Option<Value> {
    let request = ChatRequest {
        role: LlmRole::SceneDirector,
        system,
        user,
        json_schema: Some(schema),
        temperature: 0.0,
        max_tokens: 60,
        thinking: Thinking::Off,
        stream_to: None,
    };
    let reply = ctx.inner.d.llm.chat(request, &ctx.cancel).await.ok()?;
    serde_json::from_str(reply.content.trim()).ok()
}

fn valid_class(value: &Value) -> Option<&'static str> {
    CLASSES.iter().copied().find(|c| Some(*c) == value.as_str())
}

/// Pone la clase del sujeto con el modelo si falta (o es «otro») y el código no conoce el sustantivo.
pub(super) async fn classify_subject(
    ctx: &Ctx,
    direction: &mut SceneDirection,
    narration: &str,
) -> Result<(), FerimentyError> {
    if !subject_class::enabled() || !real_model(ctx) {
        return Ok(());
    }
    let Some(subject) = direction.subject.as_mut() else {
        return Ok(());
    };
    // El léxico del código ya decidió la clase de un sustantivo conocido. Para el resto se clasifica SIEMPRE
    // con la llamada de salida cerrada, aunque el director haya escrito una clase: en la línea base de F0.3 el
    // director llamó «instrumento» a un paraguas y «persona» a un tucán.
    if subject_class::infer(&subject.name).is_some() || subject.name.trim().is_empty() {
        return Ok(());
    }
    let key = subject.name.to_lowercase();
    let cached = cache().lock().ok().and_then(|c| c.get(&key).cloned());
    let class = match cached {
        Some(Some((_, class))) => Some(class),
        Some(None) => None,
        None => {
            let narration: String = narration.chars().take(160).collect();
            let answer = ask(
                ctx,
                format!("Clasificas un sustantivo de un guion visual en UNA clase para elegir qué silueta dibujar. {CLASS_GUIDE} Responde solo el objeto JSON."),
                format!("Sustantivo: {}\nFrase: {narration}", subject.name),
                json!({"type":"object","additionalProperties":false,"required":["clase"],
                       "properties":{"clase":{"enum":CLASSES}}}),
            )
            .await;
            let class = answer.as_ref().and_then(|a| valid_class(&a["clase"]));
            if let Ok(mut c) = cache().lock() {
                c.insert(key, class.map(|c| (subject.name.clone(), c.to_string())));
            }
            class.map(str::to_owned)
        }
    };
    if let Some(class) = class {
        let non_person = subject_class::is_non_person(&class);
        subject.class = Some(class);
        if non_person {
            direction.cast.clear();
        }
    }
    Ok(())
}

/// El protagonista de la historia que no es una persona, decidido una vez por proyecto con la idea.
async fn story_subject(ctx: &Ctx, p: &Project) -> Option<(String, String)> {
    let key = format!("historia:{}", p.id.as_str());
    if let Some(found) = cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
        return found;
    }
    let answer = ask(
        ctx,
        format!("Lees la idea de un video y dices quién o qué es su protagonista y de qué clase es. {CLASS_GUIDE} Si el protagonista es una persona o no hay uno claro, la clase es persona. Responde solo el objeto JSON."),
        format!("Idea: {}", p.prompt_inicial.chars().take(400).collect::<String>()),
        json!({"type":"object","additionalProperties":false,"required":["nombre","clase"],
               "properties":{"nombre":{"type":"string","maxLength":40},"clase":{"enum":CLASSES}}}),
    )
    .await;
    let found = answer.and_then(|a| {
        let class = valid_class(&a["clase"])?;
        let name = a["nombre"].as_str()?.trim().to_owned();
        (subject_class::is_non_person(class) && !name.is_empty()).then(|| (name, class.to_owned()))
    });
    if let Ok(mut c) = cache().lock() {
        c.insert(key, found.clone());
    }
    found
}

/// Si el sujeto del plano no es una especie conocida ni hay personas en escena, el plano muestra al protagonista.
pub(super) async fn carry_story_subject(ctx: &Ctx, p: &Project, direction: &mut SceneDirection) {
    if !subject_class::enabled() || !real_model(ctx) || !direction.cast.is_empty() {
        return;
    }
    let unresolved = match &direction.subject {
        Some(s) => {
            s.class.as_deref().is_none_or(|c| c == "otro")
                && subject_class::infer(&s.name).is_none()
        }
        None => direction.visual_action.is_some(),
    };
    if !unresolved {
        return;
    }
    if let Some((name, class)) = story_subject(ctx, p).await {
        direction.subject = Some(DirectionSubject {
            name,
            entity_id: None,
            class: Some(class),
            verb: None,
            place: None,
        });
    }
}

/// Especies que ya tienen una plantilla propia: sus rasgos no se piden.
const OWN_TEMPLATE: [&str; 6] = [
    "pangolin",
    "jirafa",
    "ajolote",
    "tortuga",
    "bicicleta",
    "mariposa",
];

type Features = Mutex<HashMap<String, Value>>;

fn features_cache() -> &'static Features {
    static FEATURES: OnceLock<Features> = OnceLock::new();
    FEATURES.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(test)]
pub(super) fn remember_features(name: &str, features: Value) {
    if let Ok(mut cache) = features_cache().lock() {
        cache.insert(name.to_lowercase(), features);
    }
}

/// Rasgos de la silueta que el modelo eligió para este sustantivo (si los pidió `describe_features`).
pub(super) fn features_for(name: &str) -> Option<Value> {
    features_cache()
        .lock()
        .ok()?
        .get(&name.to_lowercase())
        .cloned()
}

/// Pide al modelo los RASGOS de un animal de cuatro patas o de un vehículo terrestre, de una lista cerrada, para
/// que una misma plantilla dibuje especies distintas (pico y cola ancha, hocico largo, una tabla con ruedas…).
pub(super) async fn describe_features(ctx: &Ctx, direction: &SceneDirection, narration: &str) {
    if !subject_class::enabled() || !real_model(ctx) {
        return;
    }
    let Some(subject) = direction.subject.as_ref() else {
        return;
    };
    let Some(class) = subject.class.as_deref() else {
        return;
    };
    let key = subject.name.to_lowercase();
    let head = subject_class::head_word(&subject.name).unwrap_or_default();
    if OWN_TEMPLATE.contains(&head.as_str())
        || features_cache()
            .lock()
            .ok()
            .is_some_and(|c| c.contains_key(&key))
    {
        return;
    }
    let (system, schema) = match class {
        "mamifero" | "reptil_anfibio" => (
            "Describes la silueta de un animal de cuatro patas para dibujarlo con formas simples. hocico: round (corto y redondo), long (alargado) o bill (pico plano como de pato). cola: short (corta), long (larga y fina) o paddle (ancha y plana). orejas: true si se ven orejas externas. Responde solo el objeto JSON.",
            json!({"type":"object","additionalProperties":false,"required":["muzzle","tail","ears"],
                   "properties":{"muzzle":{"enum":["round","long","bill"]},
                                 "tail":{"enum":["short","long","paddle"]},
                                 "ears":{"type":"boolean"}}}),
        ),
        "vehiculo_terrestre" => (
            "Describes la forma de un vehículo terrestre para dibujarlo con formas simples. form: car (cabina cerrada con cuatro ruedas), two_wheeler (dos ruedas con manillar y cuadro) o board (una tabla plana con ruedas pequeñas y sin cabina). Responde solo el objeto JSON.",
            json!({"type":"object","additionalProperties":false,"required":["form"],
                   "properties":{"form":{"enum":["car","two_wheeler","board"]}}}),
        ),
        _ => return,
    };
    let narration: String = narration.chars().take(160).collect();
    let answer = ask(
        ctx,
        system.to_owned(),
        format!("Sujeto: {}\nFrase: {narration}", subject.name),
        schema,
    )
    .await;
    if let (Some(answer), Ok(mut cache)) = (answer, features_cache().lock()) {
        cache.insert(key, answer);
    }
}
