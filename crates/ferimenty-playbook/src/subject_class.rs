//! Clase del sujeto que escribe el director (diseño en `docs/contratos/FIDELIDAD-CLASE-DEL-SUJETO.md`).
//!
//! El modelo local no dibuja bien, pero sí elige de una lista: el director añade `subject_class` con una
//! clase cerrada y Rust la guarda en `SceneDirection.subject.class` (contrato S0), que es lo que lee la
//! cascada de plantillas por clase (B5). Va detrás de `FERIMENTY_SCENE_SUBJECT_CLASS=1` (apagada por
//! defecto) y solo tiene efecto con el prompt v2 del director, que es el que la pide.

use serde_json::{Value, json};

/// Variable de entorno que activa la clase del sujeto.
pub const SUBJECT_CLASS_FLAG: &str = "FERIMENTY_SCENE_SUBJECT_CLASS";

pub fn enabled() -> bool {
    std::env::var(SUBJECT_CLASS_FLAG).is_ok_and(|v| v == "1")
}

/// Las clases cerradas, en el orden en que se muestran al modelo. Son las que reconoce B5.
pub const CLASSES: [&str; 15] = [
    "persona",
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
    "fenomeno_lugar",
    "otro",
];

/// La clase de la lista que corresponde a lo que escribió el modelo (sin tildes, mayúsculas ni espacios
/// de más), o `None` si no está.
pub fn normalize(text: &str) -> Option<&'static str> {
    let key: String = crate::facts::fold(text)
        .trim()
        .chars()
        .map(|c| if c == ' ' || c == '-' { '_' } else { c })
        .collect();
    CLASSES.iter().copied().find(|c| *c == key)
}

/// Sustantivos que el código conoce y su clase. Para estos, la clase del código manda sobre la del modelo
/// (un 4B llama «persona» a una tortuga y «ave» a una mariposa). Sin tildes y en singular.
const LEXICON: [(&str, &[&str]); 11] = [
    (
        "mamifero",
        &[
            "pangolin",
            "jirafa",
            "perro",
            "gato",
            "leopardo",
            "tigre",
            "elefante",
            "caballo",
            "vaca",
            "oveja",
            "cerdo",
            "conejo",
            "zorro",
            "lobo",
            "oso",
            "mono",
            "raton",
            "ardilla",
            "delfin",
            "ballena",
            "murcielago",
            "burro",
            "cabra",
            "panda",
            "canguro",
            "cebra",
            "camello",
            "ciervo",
            "foca",
        ],
    ),
    (
        "ave",
        &[
            "pajaro", "gallina", "aguila", "loro", "buho", "lechuza", "pato", "gallo", "cisne",
            "pinguino", "flamenco", "colibri", "gaviota", "halcon", "cuervo", "pavo",
        ],
    ),
    (
        "reptil_anfibio",
        &[
            "ajolote",
            "rana",
            "tortuga",
            "salamandra",
            "lagarto",
            "serpiente",
            "culebra",
            "cocodrilo",
            "iguana",
            "camaleon",
            "sapo",
        ],
    ),
    ("pez", &["tiburon", "pez", "atun", "salmon"]),
    ("cefalopodo", &["pulpo", "calamar", "sepia"]),
    (
        "insecto",
        &[
            "hormiga",
            "mariposa",
            "abeja",
            "mosca",
            "mosquito",
            "escarabajo",
            "libelula",
            "grillo",
            "avispa",
            "polilla",
            "mariquita",
        ],
    ),
    (
        "vehiculo_terrestre",
        &[
            "bicicleta",
            "carruaje",
            "excavadora",
            "coche",
            "auto",
            "carro",
            "camion",
            "moto",
            "motocicleta",
            "tren",
            "autobus",
            "tractor",
            "patineta",
        ],
    ),
    (
        "vehiculo_aereo",
        &["avion", "cohete", "helicoptero", "dron", "nave"],
    ),
    (
        "vehiculo_acuatico",
        &[
            "velero",
            "barca",
            "barco",
            "bote",
            "submarino",
            "canoa",
            "lancha",
            "yate",
        ],
    ),
    (
        "maquina",
        &[
            "robot",
            "prensa",
            "horno",
            "lavadora",
            "licuadora",
            "impresora",
            "grua",
            "maquina",
            "refrigerador",
            "batidora",
        ],
    ),
    (
        "instrumento",
        &[
            "piano",
            "guitarra",
            "violin",
            "tambor",
            "trompeta",
            "flauta",
            "saxofon",
            "arpa",
            "bateria",
            "violonchelo",
            "acordeon",
        ],
    ),
];
const BUILDINGS: [&str; 9] = [
    "casa", "castillo", "faro", "torre", "iglesia", "escuela", "edificio", "cabana", "molino",
];

/// Primera palabra con contenido del nombre, sin tildes ni artículos ni el rastro `@dibujo`.
pub fn head_word(name: &str) -> Option<String> {
    crate::facts::fold(&name.to_lowercase())
        .split(|c: char| !c.is_alphanumeric())
        .find(|w| {
            !matches!(
                *w,
                "" | "el" | "la" | "los" | "las" | "un" | "una" | "unos" | "unas" | "dibujo"
            )
        })
        .map(str::to_owned)
}

/// Clase de un sustantivo conocido (singular o plural), o `None` si el código no lo conoce.
pub fn infer(name: &str) -> Option<&'static str> {
    known_subject(name).map(|(_, class)| class)
}

/// Conserva el sustantivo singular que identificó la clase, también para elegir la silueta.
pub fn known_subject(name: &str) -> Option<(&'static str, &'static str)> {
    let head = head_word(name)?;
    let lookup = |word: &str| {
        LEXICON
            .iter()
            .find_map(|(class, words)| words.iter().find(|&&w| w == word).map(|&w| (w, *class)))
            .or_else(|| {
                BUILDINGS
                    .iter()
                    .find(|&&w| w == word)
                    .map(|&w| (w, "edificio"))
            })
    };
    lookup(&head).or_else(|| {
        head.strip_suffix("es")
            .and_then(lookup)
            .or_else(|| head.strip_suffix('s').and_then(lookup))
    })
}

/// ¿La clase es de un sujeto que no es una persona ni un lugar (el código dibuja su silueta)?
pub fn is_non_person(class: &str) -> bool {
    NON_PERSON.contains(&class)
}

/// Clases cuyo sujeto no es una persona: el código dibuja la clase y el `cast` humano sobra.
const NON_PERSON: [&str; 12] = [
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
];

/// Saca `subject_class` de la respuesta cruda del director (siempre: el esquema de la dirección es
/// cerrado y una clave desconocida la rechazaría) y, con la bandera encendida:
/// - la guarda como `subject.class` (una clase que no está en la lista se guarda como `otro`);
/// - si el modelo la omitió, declara igualmente `subject` con el nombre de `visual_action.subject` y sin
///   clase, para que la cascada de B5 pueda inferirla por el nombre;
/// - si la clase es de un sujeto que no es persona, vacía `cast` (un 4B ignora la instrucción del prompt
///   y dibuja una persona con el título del sujeto).
pub fn absorb(raw: &mut Value) {
    absorb_with(raw, enabled());
}

/// Como [`absorb`], con la bandera elegida por quien llama (pruebas y mediciones).
pub fn absorb_with(raw: &mut Value, on: bool) {
    let Some(object) = raw.as_object_mut() else {
        return;
    };
    let given = object.remove("subject_class");
    if !on || object.contains_key("subject") {
        return;
    }
    let name = object
        .get("visual_action")
        .and_then(|va| va.get("subject"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .replace("@dibujo", "")
        .trim()
        .chars()
        .take(40)
        .collect::<String>();
    if name.is_empty() {
        return;
    }
    // Para un sustantivo conocido manda la clase del código; si no, la del modelo (o «otro» si no es válida).
    let class =
        infer(&name).or_else(|| given.map(|g| g.as_str().and_then(normalize).unwrap_or("otro")));
    let subject = match class {
        Some(class) => json!({"name": name, "class": class}),
        None => json!({"name": name}),
    };
    object.insert("subject".into(), subject);
    if class.is_some_and(|c| NON_PERSON.contains(&c)) {
        object.insert("cast".into(), json!([]));
    }
}
