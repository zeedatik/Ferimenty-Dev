//! Cuánto detalla el video una obra o hecho que ya existe (película, serie, libro, juego, suceso histórico).
//!
//! Es distinto de la duración y de `story_depth`: aquí se decide cuántos hechos importantes se cuentan y con cuánto
//! peso, para que la IA sepa qué desarrollar y qué dejar fuera sin extenderse.

use crate::model::WorkDetail;

/// Qué le toca cubrir a la IA en cada nivel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DetailPolicy {
    pub level: WorkDetail,
    /// Escenas marcadas como momento clave (`key_moment`) en el plan: mínimo y máximo.
    pub key_moments: (usize, usize),
    /// Personajes con nombre que se cuentan con ficha propia (el resto es fondo o multitud).
    pub named_characters: usize,
    pub name: &'static str,
    pub guidance: &'static str,
}

const COMMON: &str = "Da visión (más escenas, planos ricos y detalle) a los hechos que cambian la historia y NO te extiendas en lo que no la cambia: nada de subtramas, personajes o datos que no hayas incluido a propósito. Todo lo que cuentes viene de tus fuentes.";

impl DetailPolicy {
    pub const fn for_level(level: WorkDetail) -> Self {
        match level {
            WorkDetail::Low => Self {
                level,
                key_moments: (3, 5),
                named_characters: 4,
                name: "Bajo · lo esencial",
                guidance: "Cuenta solo la línea principal causa → efecto: quién quiere qué, qué se lo impide y cómo termina. 3 a 5 momentos clave, el protagonista y hasta 3 personajes con nombre; sin subtramas, fechas ni cifras que no muevan la historia. Una escena por hecho.",
            },
            WorkDetail::Medium => Self {
                level,
                key_moments: (6, 10),
                named_characters: 8,
                name: "Medio · la historia completa",
                guidance: "Línea principal más una o dos subtramas que expliquen las causas. 6 a 10 momentos clave, cada giro con su antecedente (qué pasó antes para que ocurra), hasta 8 personajes con nombre. Los momentos famosos llevan más de una escena si hace falta.",
            },
            WorkDetail::High => Self {
                level,
                key_moments: (10, 20),
                named_characters: 16,
                name: "Alto · a fondo",
                guidance: "Cadena causal completa: cada hecho con su antecedente, su motivo y su consecuencia, y las relaciones entre personajes. 10 a 20 momentos clave, todos los personajes con nombre que intervienen (hasta 16), lugares y vestuario por momento. Los momentos icónicos llevan varias ilustraciones (antes y después, contraste). Aun así, solo lo que cambia la historia.",
            },
        }
    }

    /// Texto para la IA: el nivel, lo que cubre y la regla común.
    pub fn instructions(&self) -> String {
        format!("{}: {} {COMMON}", self.name, self.guidance)
    }
}

/// Problema del plan frente al nivel pedido, si lo hay (cuántos momentos clave marcó la IA).
pub fn check_key_moments(level: WorkDetail, marked: usize) -> Option<String> {
    let p = DetailPolicy::for_level(level);
    let (min, max) = p.key_moments;
    if marked < min {
        Some(format!(
            "nivel de detalle «{}»: marcaste {marked} momentos clave y se esperan de {min} a {max}; marca con key_moment los hechos que cambian la historia",
            p.name
        ))
    } else if marked > max {
        Some(format!(
            "nivel de detalle «{}»: marcaste {marked} momentos clave y se esperan de {min} a {max}; deja como clave solo los que más pesan",
            p.name
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_level_widens_what_is_covered() {
        let (l, m, h) = (
            DetailPolicy::for_level(WorkDetail::Low),
            DetailPolicy::for_level(WorkDetail::Medium),
            DetailPolicy::for_level(WorkDetail::High),
        );
        assert!(l.key_moments.1 < m.key_moments.0 || l.key_moments.1 <= m.key_moments.1);
        assert!(m.key_moments.1 <= h.key_moments.1 && l.named_characters < m.named_characters);
        assert!(m.named_characters < h.named_characters);
    }

    #[test]
    fn key_moments_outside_the_range_are_reported() {
        assert!(check_key_moments(WorkDetail::Low, 4).is_none());
        assert!(check_key_moments(WorkDetail::Low, 2).is_some());
        assert!(check_key_moments(WorkDetail::Low, 9).is_some());
        assert!(check_key_moments(WorkDetail::High, 12).is_none());
    }
}
