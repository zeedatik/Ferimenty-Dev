//! Catalogo de documentos legales vigentes (version + SHA-256 del texto). El servidor compara con el
//! catalogo, no con lo que diga el cliente (ACE-01). Sin IP en las aceptaciones.

use crate::dto::{AceptacionEnvio, DocumentoVigente};
use crate::error::{ApiError, Code};
use crate::util::sha256_hex;

#[derive(Debug, Clone)]
pub struct LegalDoc {
    pub codigo: String,
    pub version: String,
    pub idioma: String,
    pub sha256: String,
    /// `aceptacion | informativo`.
    pub modo: String,
    /// Momentos en que se exige: `registro | instalacion | pago | reaceptacion`.
    pub obligatorio_en: Vec<String>,
    pub texto_md: String,
}

impl LegalDoc {
    pub fn new(
        codigo: &str,
        version: &str,
        idioma: &str,
        modo: &str,
        momentos: &[&str],
        texto: &str,
    ) -> Self {
        Self {
            codigo: codigo.into(),
            version: version.into(),
            idioma: idioma.into(),
            sha256: sha256_hex(texto.as_bytes()),
            modo: modo.into(),
            obligatorio_en: momentos.iter().map(|s| s.to_string()).collect(),
            texto_md: texto.into(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct LegalCatalog {
    pub docs: Vec<LegalDoc>,
}

pub const MOMENTOS: &[&str] = &["registro", "instalacion", "pago", "reaceptacion"];

impl LegalCatalog {
    /// Catalogo PROVISIONAL de desarrollo (textos marcadores): los definitivos son del abogado y del sitio.
    pub fn provisional() -> Self {
        let mut docs = Vec::new();
        for (idioma, pre) in [("es", "TEXTO PROVISIONAL"), ("en", "PROVISIONAL TEXT")] {
            let d = |codigo: &str, modo: &str, m: &[&str]| {
                LegalDoc::new(
                    codigo,
                    "0.1.0",
                    idioma,
                    modo,
                    m,
                    &format!("# {pre}: {codigo}\n"),
                )
            };
            docs.push(d(
                "mayoria_edad",
                "aceptacion",
                &["registro", "instalacion", "reaceptacion"],
            ));
            docs.push(d(
                "terminos",
                "aceptacion",
                &["registro", "instalacion", "pago", "reaceptacion"],
            ));
            docs.push(d(
                "contrato_licencia",
                "aceptacion",
                &["instalacion", "pago", "reaceptacion"],
            ));
            docs.push(d(
                "uso_aceptable",
                "aceptacion",
                &["registro", "instalacion", "pago", "reaceptacion"],
            ));
            docs.push(d(
                "reembolsos_bajas",
                "aceptacion",
                &["pago", "reaceptacion"],
            ));
            docs.push(d("renovacion_automatica", "aceptacion", &["pago"]));
            docs.push(d(
                "privacidad",
                "informativo",
                &["registro", "instalacion", "pago"],
            ));
        }
        Self { docs }
    }

    pub fn vigentes(&self, momento: &str, idioma: Option<&str>) -> Vec<DocumentoVigente> {
        self.docs
            .iter()
            .filter(|d| d.obligatorio_en.iter().any(|m| m == momento))
            .filter(|d| idioma.is_none_or(|i| d.idioma == i))
            .map(|d| DocumentoVigente {
                documento_codigo: d.codigo.clone(),
                version: d.version.clone(),
                idioma: d.idioma.clone(),
                sha256: d.sha256.clone(),
                modo: d.modo.clone(),
                texto_md: Some(d.texto_md.clone()),
            })
            .collect()
    }

    /// Exige UNA aceptacion exacta (codigo, version, idioma, sha256) por cada documento de modo
    /// `aceptacion` del momento. Devuelve los documentos aceptados; no crea nada.
    pub fn require(
        &self,
        momento: &str,
        enviadas: &[AceptacionEnvio],
    ) -> Result<Vec<LegalDoc>, ApiError> {
        let mut out: Vec<LegalDoc> = Vec::new();
        let mut codigos = std::collections::BTreeSet::new();
        for d in self
            .docs
            .iter()
            .filter(|d| d.modo == "aceptacion" && d.obligatorio_en.iter().any(|m| m == momento))
        {
            codigos.insert(d.codigo.clone());
        }
        for codigo in &codigos {
            let ok = enviadas.iter().find_map(|a| {
                if &a.documento_codigo != codigo {
                    return None;
                }
                self.docs.iter().find(|d| {
                    d.codigo == a.documento_codigo
                        && d.version == a.version
                        && d.idioma == a.idioma
                        && d.sha256 == a.sha256
                        && d.obligatorio_en.iter().any(|m| m == momento)
                })
            });
            match ok {
                Some(d) => out.push(d.clone()),
                None => return Err(ApiError::new(Code::AceptacionesFaltantes)),
            }
        }
        // No se aceptan documentos fuera del catalogo (ni repetidos).
        let mut seen = std::collections::BTreeSet::new();
        for a in enviadas {
            if !seen.insert(a.documento_codigo.clone()) {
                return Err(ApiError::new(Code::AceptacionesFaltantes));
            }
        }
        Ok(out)
    }
}
