use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ValidationReport {
    pub ok: bool,
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
    pub metrics: serde_json::Value,
    pub auto_fixes: Vec<String>,
}

impl Default for ValidationReport {
    fn default() -> Self {
        Self {
            ok: true,
            errors: Vec::new(),
            warnings: Vec::new(),
            metrics: serde_json::Value::Null,
            auto_fixes: Vec::new(),
        }
    }
}

impl std::fmt::Display for ValidationReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} error(es), {} advertencia(s)",
            self.errors.len(),
            self.warnings.len()
        )?;
        if let Some(first) = self.errors.first() {
            write!(
                f,
                "; primero: [{}] {} {}",
                first.code, first.path, first.message
            )?;
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ValidationIssue {
    /// schema | text_overflow | out_of_safe_zone | fragment_rejected | low_contrast |
    /// unreadable_at_576 | too_many_cast | font_missing | blank_image | clipped_edges ...
    pub code: String,
    /// JSON pointer dentro de la spec, p.ej. "/title/text".
    pub path: String,
    pub message: String,
    /// Regla de una línea para el LLM.
    pub hint: Option<String>,
    /// Parche JSON sugerido (RFC 6902 simplificado: `{path, value}`).
    pub fix: Option<serde_json::Value>,
}
