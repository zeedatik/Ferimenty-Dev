use crate::{HttpState, problem::Problem};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Request, State},
    http::{HeaderValue, StatusCode, header},
    response::Response,
};
use ferimenty_domain::{FerimentyError, JobId, ProjectId, RenderFile};
use serde::Serialize;
use std::{
    io,
    path::{Path as FsPath, PathBuf},
};
use tower_http::services::{ServeDir, ServeFile};

pub fn static_front(dir: &FsPath) -> Router<HttpState> {
    Router::new()
        .route_service("/", ServeFile::new(dir.join("index.html")))
        .route_service("/proyecto.html", ServeFile::new(dir.join("proyecto.html")))
        .route_service("/editor.html", ServeFile::new(dir.join("editor.html")))
        .route_service("/arranque.html", ServeFile::new(dir.join("arranque.html")))
        .route_service(
            "/configuracion.html",
            ServeFile::new(dir.join("configuracion.html")),
        )
        .nest_service(
            "/css",
            ServeDir::new(dir.join("css")).append_index_html_on_directories(false),
        )
        .nest_service(
            "/js",
            ServeDir::new(dir.join("js")).append_index_html_on_directories(false),
        )
        .nest_service(
            "/assets",
            ServeDir::new(dir.join("assets")).append_index_html_on_directories(false),
        )
        // Documentos legales estáticos (`front/legal/`); `/legal/` sirve su index.html.
        .nest_service("/legal", ServeDir::new(dir.join("legal")))
}

#[derive(Serialize)]
pub struct ListedRender {
    #[serde(flatten)]
    file: RenderFile,
    #[serde(skip_serializing_if = "Option::is_none")]
    incluir_subtitulos: Option<bool>,
}

pub async fn renders(
    State(s): State<HttpState>,
    Path(id): Path<ProjectId>,
) -> Result<Json<Vec<ListedRender>>, Problem> {
    s.projects.get(&id).await?;
    let files = s.artifacts.list_renders(&id).await?;
    let mut listed = Vec::with_capacity(files.len());
    for file in files.into_iter().filter(|r| valid_name(&r.nombre, "mp4")) {
        let incluir_subtitulos = export_subtitles(&s, &id, &file.nombre).await;
        listed.push(ListedRender {
            file,
            incluir_subtitulos,
        });
    }
    Ok(Json(listed))
}

async fn export_subtitles(s: &HttpState, id: &ProjectId, name: &str) -> Option<bool> {
    let (_, job_id) = name
        .strip_prefix("export_")?
        .strip_suffix(".mp4")?
        .split_once('_')?;
    let job = s.pipeline.get_job(&JobId::new(job_id)).await.ok()?;
    if job.project_id != *id {
        return None;
    }
    let result = job.result?;
    let belongs_to_export = result["exportaciones"]
        .as_array()?
        .iter()
        .any(|file| file["nombre"].as_str() == Some(name));
    if belongs_to_export {
        result["incluir_subtitulos"].as_bool()
    } else {
        None
    }
}

pub async fn file(
    State(s): State<HttpState>,
    Path((id, kind, name)): Path<(ProjectId, String, String)>,
    req: Request,
) -> Result<Response, Problem> {
    let ext = match kind.as_str() {
        "png" => "png",
        "audio" => "wav",
        "renders" => "mp4",
        // Portada de la publicación (`publicacion/portada.png`).
        "publicacion" => "png",
        // Referencias del estilo propio: `<32 hex>.<png|jpg|webp>`; nunca SVG ni HTML.
        "estilo" => match name.rsplit_once('.').map(|(_, e)| e) {
            Some(e @ ("png" | "jpg" | "webp")) => e,
            _ => {
                return Err(Problem::forbidden(
                    "Nombre de archivo de medio no permitido",
                ));
            }
        },
        _ => return Err(FerimentyError::NotFound("tipo de medio".into()).into()),
    };
    if !valid_name(&name, ext) {
        return Err(Problem::forbidden(
            "Nombre de archivo de medio no permitido",
        ));
    }
    let project = s.projects.get(&id).await?;
    // El front original pide b01.png por beat. El nuevo capturador guarda s01.png por escena.
    let disk_name = if kind == "png" {
        project
            .beats
            .iter()
            .find(|b| name.strip_suffix(".png") == Some(b.id.as_str()))
            .and_then(|b| b.escena.as_ref()?.png.as_ref())
            .and_then(|png| png.ruta.strip_prefix("png/"))
            .filter(|file| valid_name(file, "png"))
            .unwrap_or(&name)
    } else {
        &name
    };
    let path = s
        .artifacts
        .resolve(&id, &format!("{kind}/{disk_name}"))
        .await?;
    let path = contained_file(&path, &id, &kind).await?;
    let download = req.uri().query().is_some_and(|q| {
        q.split('&')
            .any(|p| p == "descargar" || p.starts_with("descargar="))
    });
    let response = ServeFile::new(&path)
        .ignore_multi_range_requests(true)
        .try_call(req)
        .await
        .map_err(|e| FerimentyError::Internal(e.to_string()))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Err(FerimentyError::NotFound(name).into());
    }
    let (mut parts, body) = response.into_parts();
    if kind == "audio" && parts.status.is_success() {
        parts
            .headers
            .insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/wav"));
    }
    if download && parts.status.is_success() {
        let value = HeaderValue::from_str(&format!("attachment; filename=\"{name}\""))
            .expect("valid_name admite únicamente ASCII sin comillas");
        parts.headers.insert(header::CONTENT_DISPOSITION, value);
    }
    Ok(Response::from_parts(parts, Body::new(body)))
}

async fn contained_file(path: &FsPath, id: &ProjectId, kind: &str) -> Result<PathBuf, Problem> {
    // El puerto resuelve <raíz>/<id>/<tipo>/<archivo>. La raíz puede estar en otro volumen,
    // pero solo se sirven archivos que realmente viven en la carpeta de ese proyecto.
    let root = path
        .ancestors()
        .nth(3)
        .ok_or_else(|| FerimentyError::Internal("ruta de medio sin raíz".into()))?;
    let canonical = tokio::fs::canonicalize(path)
        .await
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => FerimentyError::NotFound("archivo de medio".into()),
            _ => FerimentyError::Internal(error.to_string()),
        })?;
    let root = tokio::fs::canonicalize(root)
        .await
        .map_err(|error| FerimentyError::Internal(error.to_string()))?;
    if canonical.parent() != Some(root.join(id.as_str()).join(kind).as_path()) {
        return Err(Problem::forbidden("Archivo de medio fuera del proyecto"));
    }
    let meta = tokio::fs::metadata(&canonical)
        .await
        .map_err(|error| FerimentyError::Internal(error.to_string()))?;
    if !meta.is_file() {
        return Err(FerimentyError::NotFound("archivo de medio".into()).into());
    }
    Ok(canonical)
}

fn valid_name(file: &str, ext: &str) -> bool {
    let Some((stem, suffix)) = file.rsplit_once('.') else {
        return false;
    };
    suffix == ext
        && !stem.is_empty()
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'@'))
}
