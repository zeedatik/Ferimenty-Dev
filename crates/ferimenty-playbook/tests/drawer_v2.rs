//! El prompt v2 del dibujante no contiene los ejemplos que el modelo copiaba (piloto S1).

use ferimenty_playbook::asset_str;

fn read(name: &str) -> &'static str {
    asset_str(&format!("prompts/{name}.md")).unwrap()
}

#[test]
fn v2_drops_the_copied_examples_and_gates_the_route_recipe() {
    let old = read("dibujante_escena");
    let new = read("dibujante_escena_v2");
    // El ejemplo de la media luna (ruta exacta) y el de la franja existen en el prompt de siempre...
    assert!(old.contains("[59,10,5,17,12,61,25,98,70,83,32,70,32,47,33,26,59,10]"));
    assert!(old.contains("[18,46,57,49,35,63,84,18,76]"));
    // ...y no en el v2, ni ningún otro bloque de coordenadas de ejemplo.
    assert!(!new.contains("59,10") && !new.contains("18,46,57") && !new.contains("media luna"));
    assert!(new.contains("no repitas formas, coordenadas ni colores de este texto"));
    // `obstructed-route` solo con un recorrido detenido por un objeto.
    assert!(new.contains("SOLO cuando la narración dice que algo avanza por un camino"));
    assert!(new.contains("para cualquier otro sujeto (animal, objeto, persona, lugar) no la uses"));
    // Lo demás se conserva: mismas recetas y mismas formas de capa.
    for keep in [
        "quadruped",
        "horn-base",
        "appliance",
        "frontal-creature",
        "ellipse",
        "polygon",
        "curve-line",
    ] {
        assert_eq!(old.contains(keep), new.contains(keep), "{keep}");
    }
    assert!(new.len() + 200 > old.len() / 2 && new.len() <= old.len());
}

#[test]
fn the_flag_selects_the_prompt() {
    let chosen = ferimenty_playbook::prompts::drawer_system();
    if ferimenty_playbook::prompts::drawer_v2_enabled() {
        assert_eq!(chosen, read("dibujante_escena_v2"));
    } else {
        assert_eq!(chosen, read("dibujante_escena"));
    }
}
