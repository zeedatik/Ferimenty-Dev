//! FI.1.4: ningún prompt de sistema crece sin que alguien lo decida.
//!
//! Los topes son el tamaño ACTUAL de cada prompt (3 caracteres por token, como el presupuesto de
//! `ESCENAS-DOS-ETAPAS.md`), redondeado hacia arriba a 50 tokens. Es un trinquete, no una meta: el
//! presupuesto documentado del director es ≈ 1 000 tokens y hoy mide ≈ 3 500 (ver
//! `FIDELIDAD-AUDITORIA-PROMPTS.md`). FI.2.4 los baja a su objetivo; subir un tope exige justificarlo
//! en el commit y en la auditoría.

use ferimenty_playbook::asset_str;

/// (nombre, archivos que se concatenan, tope en tokens estimados, objetivo de FI.2.4 si ya está decidido).
/// El director real recibe `criterio_visual` + `director_escena` (`local_visual_prompt` en
/// `stages/scenes.rs`): en la traza de A3 el sistema mide 15 273 caracteres, no 10 391.
type Budget = (&'static str, &'static [&'static str], usize, Option<usize>);
const BUDGETS: &[Budget] = &[
    (
        "director (compuesto)",
        &["criterio_visual", "director_escena"],
        5100,
        Some(600),
    ),
    ("director_escena", &["director_escena"], 3500, None),
    (
        "autor_escena_dos_etapas",
        &["autor_escena_dos_etapas"],
        1750,
        None,
    ),
    ("autor_escena", &["autor_escena"], 1400, None),
    ("corrector", &["corrector"], 950, None),
    ("segmentador", &["segmentador"], 2450, None),
    ("extractor_memoria", &["extractor_memoria"], 850, None),
    ("dibujante_escena", &["dibujante_escena"], 2150, None),
    ("critico_direccion", &["critico_direccion"], 600, None),
    ("criterio_visual", &["criterio_visual"], 1650, None),
    (
        "director_v2_mod_clase",
        &["director_v2_mod_clase"],
        200,
        None,
    ),
    ("dibujante_escena_v2", &["dibujante_escena_v2"], 2150, None),
    // Prompt v2 del director (FI.2.4): núcleo, ejemplos y módulos se miden por separado.
    (
        "director_v2_nucleo",
        &["director_v2_nucleo"],
        800,
        Some(600),
    ),
    (
        "director_v2_ejemplos",
        &["director_v2_ejemplos"],
        1050,
        None,
    ),
    (
        "director_v2_mod_montaje",
        &["director_v2_mod_montaje"],
        150,
        None,
    ),
    (
        "director_v2_mod_elipsis",
        &["director_v2_mod_elipsis"],
        150,
        None,
    ),
    (
        "director_v2_mod_recorrido",
        &["director_v2_mod_recorrido"],
        150,
        None,
    ),
    (
        "director_v2_mod_criatura",
        &["director_v2_mod_criatura"],
        150,
        None,
    ),
    (
        "director_v2_mod_relacion",
        &["director_v2_mod_relacion"],
        150,
        None,
    ),
    (
        "director_v2_mod_continuidad",
        &["director_v2_mod_continuidad"],
        100,
        None,
    ),
];

fn tokens_of(files: &[&str]) -> usize {
    files
        .iter()
        .map(|name| {
            asset_str(&format!("prompts/{name}.md"))
                .unwrap_or_else(|| panic!("falta el prompt {name}"))
                .chars()
                .count()
        })
        .sum::<usize>()
        .div_ceil(3)
}

#[test]
fn system_prompts_stay_within_their_token_ceiling() {
    let mut over = Vec::new();
    for (name, files, ceiling, _) in BUDGETS {
        let now = tokens_of(files);
        if now > *ceiling {
            over.push(format!("{name}: {now} > {ceiling}"));
        }
    }
    assert!(
        over.is_empty(),
        "prompts por encima de su tope (≈ tokens a 3 caracteres): {over:?}"
    );
}

#[test]
fn ceilings_are_tight_so_the_ratchet_cannot_hide_growth() {
    // Un tope más de 150 tokens por encima del prompt deja crecer en silencio: bájalo al recortar.
    for (name, files, ceiling, _) in BUDGETS {
        let now = tokens_of(files);
        assert!(
            ceiling - now.min(*ceiling) <= 150,
            "{name}: tope {ceiling} muy holgado para {now}; bájalo"
        );
    }
}

#[test]
fn every_decided_target_is_below_its_ceiling() {
    for (name, _, ceiling, target) in BUDGETS {
        if let Some(target) = target {
            assert!(
                target < ceiling,
                "{name}: objetivo {target} ≥ tope {ceiling}"
            );
        }
    }
}
