//! Biblioteca de estilos de dibujo de la persona: estilos con nombre, descripción e imágenes de referencia que se
//! guardan en la app (no en un proyecto) y que una IA de pago puede consultar por MCP. El adaptador solo traduce:
//! la validación (tipo por los primeros bytes, 4 imágenes, 5 MiB, 12 estilos) la hace el servicio.

use crate::{
    HttpState,
    problem::{Payload, Problem},
};
use axum::{
    Json,
    body::{Body, Bytes},
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
pub struct StyleBody {
    nombre: String,
    #[serde(default)]
    descripcion: String,
}

/// `GET /estilos`
pub async fn list(State(s): State<HttpState>) -> Result<Json<Value>, Problem> {
    Ok(Json(
        json!({"estilos": s.illustration.style_library().await?}),
    ))
}

/// `POST /estilos`
pub async fn create(
    State(s): State<HttpState>,
    Payload(body): Payload<StyleBody>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let item = s
        .illustration
        .style_library_save(None, &body.nombre, &body.descripcion)
        .await?;
    Ok((StatusCode::CREATED, Json(json!(item))))
}

/// `PUT /estilos/{id}`
pub async fn update(
    State(s): State<HttpState>,
    Path(id): Path<String>,
    Payload(body): Payload<StyleBody>,
) -> Result<Json<Value>, Problem> {
    let item = s
        .illustration
        .style_library_save(Some(&id), &body.nombre, &body.descripcion)
        .await?;
    Ok(Json(json!(item)))
}

/// `DELETE /estilos/{id}`
pub async fn delete(
    State(s): State<HttpState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Problem> {
    s.illustration.style_library_delete(&id).await?;
    Ok(Json(json!({"ok": true})))
}

/// `POST /estilos/{id}/imagenes`: el cuerpo es la imagen tal cual.
pub async fn add_image(
    State(s): State<HttpState>,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let item = s
        .illustration
        .style_library_add_image(&id, body.to_vec())
        .await?;
    Ok((StatusCode::CREATED, Json(json!(item))))
}

/// `DELETE /estilos/{id}/imagenes/{imagen}`
pub async fn remove_image(
    State(s): State<HttpState>,
    Path((id, image)): Path<(String, String)>,
) -> Result<Json<Value>, Problem> {
    Ok(Json(json!(
        s.illustration
            .style_library_remove_image(&id, &image)
            .await?
    )))
}

/// `GET /estilos/{id}/imagenes/{imagen}`: la imagen, para mostrar la miniatura.
pub async fn image(
    State(s): State<HttpState>,
    Path((id, image)): Path<(String, String)>,
) -> Result<Response, Problem> {
    let (mime, bytes) = s.illustration.style_library_image(&id, &image).await?;
    let mut response = Response::new(Body::from(bytes));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}
