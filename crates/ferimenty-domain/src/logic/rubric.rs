//! Rúbrica discreta del crítico (contrato v8): siete criterios de 0 a 2; el puntaje lo calcula el
//! código (`score = 10 * suma ponderada / 20`) y los vetos (protagonista o gancho en 0) impiden
//! aprobar. El `aprobado` del modelo se ignora.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct CriticCriteria {
    pub gancho: u8,
    pub protagonista: u8,
    pub conflicto_apuestas: u8,
    pub arco: u8,
    pub cierre: u8,
    pub desarrollo: u8,
    pub ritmo_claridad: u8,
}

pub const CRITERIA_KEYS: [&str; 7] = [
    "gancho",
    "protagonista",
    "conflicto_apuestas",
    "arco",
    "cierre",
    "desarrollo",
    "ritmo_claridad",
];

impl CriticCriteria {
    /// Lee `criterios` (cada uno 0, 1 o 2). Falta uno o fuera de rango: error para reintentar.
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let obj = value
            .as_object()
            .ok_or("\"criterios\" debe ser un objeto con los siete criterios")?;
        let get = |key: &str| -> Result<u8, String> {
            let n = obj
                .get(key)
                .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)))
                .ok_or_else(|| format!("falta el criterio numérico \"{key}\" (0, 1 o 2)"))?;
            if n > 2 {
                return Err(format!("el criterio \"{key}\" vale {n}: solo 0, 1 o 2"));
            }
            Ok(n as u8)
        };
        Ok(Self {
            gancho: get("gancho")?,
            protagonista: get("protagonista")?,
            conflicto_apuestas: get("conflicto_apuestas")?,
            arco: get("arco")?,
            cierre: get("cierre")?,
            desarrollo: get("desarrollo")?,
            ritmo_claridad: get("ritmo_claridad")?,
        })
    }

    /// `10 * (1.5 gancho + 2 protagonista + 1.5 conflicto + 1.5 arco + 1.5 cierre + desarrollo + ritmo) / 20`.
    pub fn score(&self) -> f32 {
        let weighted = 1.5 * f32::from(self.gancho)
            + 2.0 * f32::from(self.protagonista)
            + 1.5 * f32::from(self.conflicto_apuestas)
            + 1.5 * f32::from(self.arco)
            + 1.5 * f32::from(self.cierre)
            + f32::from(self.desarrollo)
            + f32::from(self.ritmo_claridad);
        (10.0 * weighted / 20.0 * 100.0).round() / 100.0
    }

    /// Motivo del veto: protagonista o gancho en 0.
    pub fn veto(&self) -> Option<&'static str> {
        if self.protagonista == 0 {
            Some("el crítico no encuentra un protagonista con nombre propio")
        } else if self.gancho == 0 {
            Some("el crítico no encuentra un gancho en la primera frase")
        } else {
            None
        }
    }
}

/// Aprobación con vetos y hallazgos: el puntaje solo no basta.
pub fn script_approved_strict(
    score: f32,
    threshold: f32,
    blocking_errors: usize,
    veto: Option<&str>,
) -> bool {
    score >= threshold && blocking_errors == 0 && veto.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn all(n: u8) -> Value {
        json!({"gancho":n,"protagonista":n,"conflicto_apuestas":n,"arco":n,"cierre":n,"desarrollo":n,"ritmo_claridad":n})
    }

    #[test]
    fn weights_add_up_to_ten() {
        assert!((CriticCriteria::from_json(&all(2)).unwrap().score() - 10.0).abs() < 1e-4);
        assert!((CriticCriteria::from_json(&all(1)).unwrap().score() - 5.0).abs() < 1e-4);
        assert!(CriticCriteria::from_json(&all(0)).unwrap().score().abs() < 1e-4);
    }

    #[test]
    fn vetoes_protagonist_and_hook_even_with_a_high_score() {
        let mut v = all(2);
        v["protagonista"] = json!(0);
        let c = CriticCriteria::from_json(&v).unwrap();
        assert!(c.score() >= 8.0, "{}", c.score());
        assert!(c.veto().is_some());
        assert!(!script_approved_strict(c.score(), 7.0, 0, c.veto()));
        let mut v = all(2);
        v["gancho"] = json!(0);
        assert!(CriticCriteria::from_json(&v).unwrap().veto().is_some());
        assert!(script_approved_strict(9.0, 8.0, 0, None));
        assert!(!script_approved_strict(9.0, 8.0, 1, None));
    }

    #[test]
    fn rejects_missing_or_out_of_range_criteria() {
        let mut v = all(2);
        v["arco"] = json!(5);
        assert!(CriticCriteria::from_json(&v).is_err());
        v.as_object_mut().unwrap().remove("arco");
        assert!(CriticCriteria::from_json(&v).is_err());
    }
}
