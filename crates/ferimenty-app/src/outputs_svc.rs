//! Todo lo que un proyecto ya tiene para enseñar, en una sola vista: video, versiones por idioma, portada y trabajo
//! en curso. La leen la pantalla (para refrescarse aunque el cambio lo haga otro proceso, como una IA por MCP) y
//! las propias IA.

use crate::core::App;
use ferimenty_domain::logic::hash::sha256_hex;
use ferimenty_domain::{FerimentyError, Job, JobStatus, PipelineState, Project, ProjectId};
use serde_json::{Value, json};

/// Un trabajo que no se mueve en este tiempo es de un proceso que ya no existe.
const ABANDONED_HOURS: i64 = 3;

impl App {
    /// Trabajo vivo, de este proceso o de otro.
    fn running(&self, jobs: &[Job]) -> Value {
        let now = self.inner.d.clock.now();
        jobs.iter()
            .filter(|j| matches!(j.status, JobStatus::Queued | JobStatus::Running))
            .find(|j| (now - j.creado_en).num_hours() < ABANDONED_HOURS)
            .map_or(Value::Null, |j| {
                json!({"id": j.id, "etapa": j.stage, "porcentaje": j.percent.round(), "mensaje": j.message})
            })
    }

    async fn member(&self, p: &Project) -> Value {
        let inner = &self.inner;
        let jobs = inner.d.jobs.list_by_project(&p.id, 10).await.unwrap_or_default();
        let video = inner
            .d
            .artifacts
            .list_renders(&p.id)
            .await
            .unwrap_or_default()
            .into_iter()
            .find(|r| r.nombre.starts_with("video_v") && r.nombre.ends_with(".mp4"));
        let failed = jobs
            .first()
            .filter(|j| j.status == JobStatus::Failed)
            .and_then(|j| j.error.as_ref())
            .map(|e| e.message.clone());
        json!({
            "idioma": p.ajustes.idioma.split(['-', '_']).next().unwrap_or("es").to_ascii_lowercase(),
            "proyecto": p.id,
            "nombre": p.nombre,
            "fase": p.estado,
            "video": video.map(|v| json!({"nombre": v.nombre, "url": v.url, "bytes": v.bytes, "creado_en": v.creado_en})),
            "trabajo": self.running(&jobs),
            "fallo": failed,
        })
    }

    /// El original y todas sus versiones por idioma, sea cual sea el proyecto por el que se pregunta. El primero es
    /// el original.
    pub(crate) async fn family(&self, id: &ProjectId) -> Result<Vec<Value>, FerimentyError> {
        let p = self.inner.load(id).await?;
        let origin = match self.origin_of(id).await {
            Some(origin) => match self.inner.load(&origin).await {
                Ok(p) => p,
                Err(_) => p, // el original ya se borró: esta versión queda sola
            },
            None => p,
        };
        let mut out = vec![self.member(&origin).await];
        out[0]["original"] = json!(true);
        out[0]["estado"] = json!("listo");
        for (language, link) in self.variant_links(&origin.id).await {
            let state = link["estado"].as_str().unwrap_or("listo").to_owned();
            let project = match link["proyecto"].as_str() {
                Some(id) => self.inner.load(&ProjectId::new(id)).await.ok(),
                None => None,
            };
            let mut item = match (&project, state.as_str()) {
                (Some(p), _) => self.member(p).await,
                (None, "listo") => continue, // el proyecto ya no existe
                (None, _) => json!({"idioma": language}),
            };
            // Manda el idioma del vínculo: hay versiones registradas a mano cuyo ajuste quedó en el del original.
            item["idioma"] = json!(language);
            item["estado"] = json!(state);
            item["mensaje"] = link["mensaje"].clone();
            item["original"] = json!(false);
            out.push(item);
        }
        Ok(out)
    }

    pub(crate) async fn outputs(&self, id: &ProjectId) -> Result<Value, FerimentyError> {
        let p = self.inner.load(id).await?;
        let family = self.family(id).await?;
        let publication = self.publication_state(&p).await;
        let videos = self
            .inner
            .d
            .artifacts
            .list_renders(id)
            .await?
            .into_iter()
            .filter(|r| r.nombre.ends_with(".mp4"))
            .map(|r| json!({"nombre": r.nombre, "url": r.url, "bytes": r.bytes, "creado_en": r.creado_en}))
            .collect::<Vec<_>>();
        let mine = family
            .iter()
            .find(|m| m["proyecto"] == json!(id))
            .cloned()
            .unwrap_or_default();
        let mut out = json!({
            "proyecto": id,
            "estado": p.estado,
            "version": p.version,
            "terminado": matches!(p.estado, PipelineState::Ensamblado | PipelineState::Editado),
            "video": mine["video"],
            "videos": videos,
            "trabajo": mine["trabajo"],
            "montaje": crate::montage_svc::has_montage(&self.inner, id).await,
            "publicacion": publication,
            "idiomas": family,
        });
        // Cambia si cambia cualquier cosa que se ve; el porcentaje del trabajo también cuenta.
        out["huella"] = json!(&sha256_hex(out.to_string().as_bytes())[..16]);
        Ok(out)
    }
}
