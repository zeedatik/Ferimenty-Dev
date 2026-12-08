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
        .trim()
        .chars()
        .take(40)
        .collect::<String>();
    if name.is_empty() {
        return;
    }
    let class = given.map(|g| g.as_str().and_then(normalize).unwrap_or("otro"));
    let subject = match class {
        Some(class) => json!({"name": name, "class": class}),
        None => json!({"name": name}),
    };
    object.insert("subject".into(), subject);
    if class.is_some_and(|c| NON_PERSON.contains(&c)) {
        object.insert("cast".into(), json!([]));
    }
}
