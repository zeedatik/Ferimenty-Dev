//! Imágenes de referencia del estilo propio de las ilustraciones (modos que las hace una IA de pago).
//!
//! La persona sube imágenes (hasta 4, 5 MiB, PNG, JPEG o WebP); el servidor comprueba el tipo por los
//! primeros bytes (nunca por el nombre ni por la cabecera), les da el id de su huella (la misma imagen dos
//! veces es una sola) y las guarda en `estilo/` del proyecto. Quitar una referencia borra también el archivo.

use crate::{HttpState, problem::Problem};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
};
use ferimenty_domain::logic::{hash::sha256_hex, validate::validate_settings};
use ferimenty_domain::{
    FerimentyError, ProjectId, STYLE_REFERENCE_MAX_BYTES, StyleReference, StyleRequest,
};
use ferimenty_ports::ProjectPatch;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct NameQuery {
    #[serde(default)]
    nombre: Option<String>,
}

/// Tipo y extensión por los primeros bytes. SVG, HTML y cualquier otra cosa quedan fuera.
fn sniff(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

fn display_name(raw: Option<&str>) -> String {
    let cleaned: String = raw
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .take(60)
        .collect();
    // Sin secuencias de puntos ni punto inicial: el nombre es solo para mostrar, pero no debe parecer una ruta.
    let mut cleaned = cleaned.trim().trim_start_matches('.').to_owned();
    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", ".");
    }
    if cleaned.is_empty() {
        "referencia".into()
    } else {
        cleaned
    }
}

fn file_name(reference: &StyleReference) -> String {
    let ext = match reference.mime.as_str() {
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "png",
    };
    format!("estilo/{}.{ext}", reference.id)
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `POST /api/proyectos/{id}/estilo/referencias?nombre=...`: el cuerpo es la imagen tal cual.
pub async fn add(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
    Query(q): Query<NameQuery>,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), Problem> {
    if body.is_empty() {
        return Err(Problem::bad_request("La imagen está vacía"));
    }
    if body.len() > STYLE_REFERENCE_MAX_BYTES as usize {
        return Err(Problem::bad_request("La imagen supera los 5 MB"));
    }
    let Some((mime, ext)) = sniff(&body) else {
        return Err(Problem::bad_request(
            "El archivo no es una imagen PNG, JPEG o WebP",
        ));
    };
    let sha256 = sha256_hex(&body);
    let project = s.projects.get(&id).await?;
    let mut settings = project.ajustes.clone();
    let style = settings.ia.style.get_or_insert_with(StyleRequest::default);
    let reference_id = sha256[..32].to_owned();
    if let Some(found) = style.references.iter().find(|r| r.id == reference_id) {
        return Ok((StatusCode::OK, Json(json!(found))));
    }
    let reference = StyleReference {
        id: reference_id,
        mime: mime.into(),
        bytes: body.len() as u32,
        sha256,
        name: display_name(q.nombre.as_deref()),
    };
    style.references.push(reference.clone());
    // Se valida ANTES de escribir el archivo: así una imagen rechazada no deja nada en disco.
    let report = validate_settings(&settings, project.duracion_objetivo_seg);
    if !report.ok {
        return Err(Problem::from(FerimentyError::Validation(report)));
    }
    s.artifacts
        .put_bytes(&id, &format!("estilo/{}.{ext}", reference.id), &body)
        .await?;
    s.projects
        .update(
            &id,
            ProjectPatch {
                ajustes: Some(settings),
                ..ProjectPatch::default()
            },
            Some(project.version),
        )
        .await
        .map_err(|e| Problem::precondition(e, true))?;
    Ok((StatusCode::CREATED, Json(json!(reference))))
}

/// `DELETE /api/proyectos/{id}/estilo/referencias/{ref}`: la quita de los ajustes y borra el archivo.
pub async fn remove(
    State(s): State<HttpState>,
    Path((id, reference_id)): Path<(ProjectId, String)>,
) -> Result<Json<Value>, Problem> {
    if !valid_id(&reference_id) {
        return Err(FerimentyError::NotFound("referencia".into()).into());
    }
    let project = s.projects.get(&id).await?;
    let mut settings = project.ajustes.clone();
    let Some(style) = settings.ia.style.as_mut() else {
        return Err(FerimentyError::NotFound("referencia".into()).into());
    };
    let Some(at) = style.references.iter().position(|r| r.id == reference_id) else {
        return Err(FerimentyError::NotFound("referencia".into()).into());
    };
    let removed = style.references.remove(at);
    // Un estilo que se queda sin descripción ni imágenes desaparece: vacío no es un estilo.
    if style.is_empty() {
        settings.ia.style = None;
    }
    s.projects
        .update(
            &id,
            ProjectPatch {
                ajustes: Some(settings),
                ..ProjectPatch::default()
            },
            Some(project.version),
        )
        .await
        .map_err(|e| Problem::precondition(e, true))?;
    s.artifacts.remove_file(&id, &file_name(&removed)).await?;
    Ok(Json(json!({"ok": true})))
}
