//! Registro oficial de un MP4 terminado fuera de Ferimenty: se comprueba, se guarda como una versión nueva del
//! video (nunca encima de otra) y el proyecto queda ensamblado, igual que si lo hubiera hecho la app.

use crate::core::{App, Inner};
use crate::montage_svc::{copy_into, file_sha256, local_file};
use crate::stages::{issue, validation};
use ferimenty_domain::logic::montage::{AudioTrack, MediaEntry, Montage, Segment, StoredMedia, When};
use ferimenty_domain::{
    CancelToken, EventKind, FerimentyError, Job, JobId, JobStatus, PipelineState, ProjectId, Stage,
};
use ferimenty_ports::{ImportRender, LanguageVariantInput};
use serde_json::{Value, json};
use std::path::PathBuf;

const MAX_VIDEO: u64 = 8 * 1024 * 1024 * 1024;
const MAX_SOURCE: u64 = 1024 * 1024 * 1024;
const MAX_SOURCES: usize = 300;

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(format!("importación: {e}"))
}

fn refuse(code: &str, path: &str, message: String, hint: &str) -> FerimentyError {
    validation(vec![issue(code, path, message, Some(hint))])
}

fn video_number(name: &str) -> Option<u32> {
    name.strip_prefix("video_v")?.strip_suffix(".mp4")?.parse().ok()
}

fn base(language: &str) -> String {
    language
        .split(['-', '_'])
        .next()
        .unwrap_or("es")
        .to_ascii_lowercase()
}

/// Resultado de la importación, si el último video entró por `import_render`.
async fn last_import(inner: &Inner, id: &ProjectId) -> Option<Value> {
    inner
        .d
        .jobs
        .list_by_project(id, 50)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|j| j.status == JobStatus::Succeeded)
        .filter_map(|j| j.result)
        .find(|r| r.get("assembled_version").is_some())
        .filter(|r| r["imported"] == true)
}

/// Para sacar otros formatos de un video importado: ese mismo video, entero, como único tramo. Así la exportación
/// sale de lo que la persona ve y no de escenas que no lo representan.
pub(crate) async fn as_montage(inner: &Inner, id: &ProjectId) -> Option<Montage> {
    let import = last_import(inner, id).await?;
    let file = import["video"].as_str()?.to_owned();
    if !inner.d.artifacts.exists(id, &file).await {
        return None;
    }
    let checked = &import["checked"];
    let has_audio = checked["audio"] == true;
    let mut doc = Montage {
        v: 1,
        captions: Some(false),
        ..Default::default()
    };
    doc.media.insert(
        "video".into(),
        MediaEntry::Stored(StoredMedia {
            name: file.clone(),
            file,
            sha256: checked["sha256"].as_str()?.into(),
            kind: "video".into(),
            seconds: checked["seconds"].as_f64()?,
            has_audio,
            size: None,
            onsets: Vec::new(),
        }),
    );
    doc.segments.push(Segment {
        id: "imagen".into(),
        media: Some("video".into()),
        ..Default::default()
    });
    if has_audio {
        doc.audio.push(AudioTrack {
            id: "sonido".into(),
            media: Some("video".into()),
            until: Some(When::Anchor("end".into())),
            ..Default::default()
        });
    }
    Some(doc)
}

impl App {
    /// ¿El último video lo hizo otra herramienta y entró por `import_render`?
    pub(crate) async fn imported_render(&self, id: &ProjectId) -> bool {
        last_import(&self.inner, id).await.is_some()
    }

    /// El proyecto que lleva la versión en `language`: este mismo, uno vinculado o uno nuevo si llega la traducción.
    async fn target_for(
        &self,
        id: &ProjectId,
        input: &ImportRender,
    ) -> Result<(ProjectId, bool), FerimentyError> {
        let Some(language) = input.language.as_deref().map(base) else {
            return Ok((id.clone(), false));
        };
        let family = self.family(id).await?;
        if let Some(found) = family
            .iter()
            .find(|m| m["idioma"] == json!(language))
            .and_then(|m| m["proyecto"].as_str())
        {
            return Ok((ProjectId::new(found), false));
        }
        let Some(translations) = input.translations.clone() else {
            return Err(refuse(
                "variant_missing",
                "/language",
                format!("Este video todavía no tiene versión en «{language}»."),
                "Envía `translations` en esta misma llamada (narración traducida por escena) o crea antes la versión con create_language_variant.",
            ));
        };
        let origin = family
            .first()
            .and_then(|m| m["proyecto"].as_str())
            .map_or_else(|| id.clone(), ProjectId::new);
        let made = self
            .make_language_variant(
                &origin,
                LanguageVariantInput {
                    language,
                    translations: Some(translations),
                    montage_texts: None,
                    start: false,
                    lip_sync: false,
                },
            )
            .await?;
        made["proyecto"]
            .as_str()
            .map(|id| (ProjectId::new(id), true))
            .ok_or_else(|| FerimentyError::Internal("la versión no se creó".into()))
    }

    pub(crate) async fn register_render(
        &self,
        id: &ProjectId,
        input: ImportRender,
    ) -> Result<Value, FerimentyError> {
        let inner = &self.inner;
        inner.load(id).await?;
        let source = local_file(&input.path, "/path", MAX_VIDEO).await?;
        let ext = source.extension().and_then(|e| e.to_str()).unwrap_or_default();
        if !ext.eq_ignore_ascii_case("mp4") {
            return Err(refuse("render_format", "/path", "El video debe ser un MP4.".into(), "Expórtalo como MP4 (H.264 y AAC)."));
        }
        if input.sources.len() > MAX_SOURCES {
            return Err(refuse("render_sources", "/sources", format!("Máximo {MAX_SOURCES} archivos."), "Agrúpalos en un ZIP."));
        }
        let mut sources = Vec::new();
        for (i, path) in input.sources.iter().enumerate() {
            sources.push(local_file(path, &format!("/sources/{i}"), MAX_SOURCE).await?);
        }

        // 1. Qué trae el archivo.
        let info = inner.d.assembler.probe(&source).await.map_err(|e| {
            refuse("render_unreadable", "/path", format!("El MP4 no se puede leer: {e}"), "Vuelve a exportarlo.")
        })?;
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let p = inner.load(id).await?;
        let canvas = p.ajustes.estilo.size();
        let size = info.width.zip(info.height);
        match size {
            _ if !info.has_video => errors.push(issue("render_no_video", "/path", "El archivo no tiene video.", None)),
            Some((w, h)) => {
                let (have, want) = (f64::from(w) / f64::from(h.max(1)), f64::from(canvas.0) / f64::from(canvas.1));
                if (have / want - 1.).abs() > 0.02 {
                    errors.push(issue(
                        "render_size",
                        "/path",
                        format!("El video mide {w}x{h} y el proyecto es de {}x{}.", canvas.0, canvas.1),
                        Some("Renderízalo con la proporción del proyecto o cambia el formato del proyecto."),
                    ));
                } else if (w, h) != canvas {
                    warnings.push(format!("El video mide {w}x{h}; el proyecto pide {}x{}.", canvas.0, canvas.1));
                }
            }
            None => errors.push(issue("render_no_video", "/path", "No se conoce el tamaño del video.", None)),
        }
        if let Some(v) = &info.video {
            if !matches!(v.codec.as_str(), "h264" | "hevc") {
                errors.push(issue("render_codec", "/path", format!("Códec «{}»: el reproductor y las redes piden H.264.", v.codec), Some("Expórtalo en H.264 (yuv420p).")));
            } else if v.codec == "hevc" || v.pixel_format != "yuv420p" {
                warnings.push(format!("{} {}: algunos reproductores no lo abren; H.264 yuv420p funciona en todos.", v.codec, v.pixel_format));
            }
            if (v.fps - f64::from(inner.cfg.fps)).abs() > 0.05 {
                warnings.push(format!("El video va a {:.2} fps; Ferimenty trabaja a {}.", v.fps, inner.cfg.fps));
            }
        }
        if !(0.3..=7200.).contains(&info.duration_s) {
            errors.push(issue("render_duration", "/path", format!("Dura {:.2} s.", info.duration_s), Some("De 0,3 s a 2 horas.")));
        }
        if !info.has_audio {
            warnings.push("El video no tiene sonido.".into());
        }
        if !errors.is_empty() {
            return Err(validation(errors));
        }
        // 2. Que se pueda ver entero: un MP4 cortado tiene cabecera correcta y falla a la mitad.
        let decoded = inner
            .d
            .assembler
            .verify_media(&source, &CancelToken::new())
            .await
            .map_err(|e| {
                tracing::warn!("import_render: {e}");
                refuse("render_damaged", "/path", "El MP4 está dañado o incompleto: no se puede reproducir entero.".into(), "Vuelve a exportarlo y repite la llamada.")
            })?;
        let declared = info.video.as_ref().map_or(0, |v| v.frames);
        if decoded > 0 && declared > 0 && decoded.abs_diff(declared) > 1 {
            return Err(refuse(
                "render_damaged",
                "/path",
                format!("El MP4 declara {declared} fotogramas y solo se pueden leer {decoded}."),
                "Vuelve a exportarlo y repite la llamada.",
            ));
        }
        let sha256 = file_sha256(source.clone()).await?;
        let checked = json!({
            "size": size, "seconds": info.duration_s,
            "frames": if decoded > 0 { decoded } else { declared },
            "fps": info.video.as_ref().map(|v| (v.fps * 1000.).round() / 1000.),
            "codec": info.video.as_ref().map(|v| v.codec.clone()),
            "audio": info.has_audio, "sha256": sha256,
        });
        if input.dry_run {
            return Ok(json!({"ok": true, "dry_run": true, "checked": checked, "warnings": warnings}));
        }

        // 3. A qué proyecto va.
        let (target, created) = self.target_for(id, &input).await?;
        inner.ensure_idle(&target)?;
        let mut p = inner.load(&target).await?;
        let renders = inner.d.artifacts.list_renders(&target).await?;
        // Solo la versión más nueva cuenta como «ya está»: es la que abre el reproductor.
        let newest = renders
            .iter()
            .filter_map(|r| Some((video_number(&r.nombre)?, r)))
            .max_by_key(|(n, _)| *n)
            .map(|(_, r)| (r.nombre.clone(), r.bytes));
        let previous = inner
            .d
            .jobs
            .list_by_project(&target, 50)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|j| j.status == JobStatus::Succeeded)
            .filter_map(|j| j.result)
            .find(|r| r["checked"]["sha256"] == json!(sha256) && r["imported"] == true);
        if let Some(old) = previous
            && let Some(video) = old["video"].as_str()
            && newest.as_ref().is_some_and(|(name, _)| video.ends_with(name.as_str()))
            && inner.d.artifacts.exists(&target, video).await
            && matches!(p.estado, PipelineState::Ensamblado | PipelineState::Editado)
        {
            return Ok(json!({
                "ok": true, "already_registered": true, "project_id": target, "language": base(&p.ajustes.idioma),
                "video": video, "checked": checked, "warnings": warnings,
            }));
        }

        // 4. Versión nueva. El archivo llega entero antes de tener nombre de video.
        let inside = inner.path(&target, "renders").await?;
        tokio::fs::create_dir_all(&inside).await.map_err(io)?;
        let inside = tokio::fs::canonicalize(&inside).await.map_err(io)?;
        // El mismo archivo puede estar ya ahí, copiado a mano: se registra ese y no se duplica.
        let bytes = tokio::fs::metadata(&source).await.map_err(io)?.len();
        let twin = match newest {
            Some((name, size))
                if size == bytes && file_sha256(inside.join(&name)).await? == sha256 =>
            {
                Some(name)
            }
            _ => None,
        };
        let name = match twin {
            Some(name) => name,
            None => {
                let staged = inside.join(format!(".importa-{}.tmp", inner.d.ids.new_id()));
                tokio::fs::copy(&source, &staged).await.map_err(io)?;
                let mut n = renders
                    .iter()
                    .filter_map(|r| r.nombre.strip_prefix("video_v"))
                    .filter_map(|r| {
                        r.chars()
                            .take_while(char::is_ascii_digit)
                            .collect::<String>()
                            .parse::<u32>()
                            .ok()
                    })
                    .max()
                    .unwrap_or(0);
                // Un enlace no reemplaza: si otro proceso tomó el número, se usa el siguiente.
                let name = loop {
                    n += 1;
                    let name = format!("video_v{n}.mp4");
                    match tokio::fs::hard_link(&staged, inside.join(&name)).await {
                        Ok(()) => break Ok(name),
                        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                        Err(e) => break Err(io(e)),
                    }
                };
                let _ = tokio::fs::remove_file(&staged).await;
                name?
            }
        };
        let number = video_number(&name).unwrap_or(1);
        let mut kept = Vec::new();
        for source in sources {
            let file = source
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut rel = format!("montajes/v{number}/{file}");
            let mut k = 1;
            while kept.contains(&rel) {
                k += 1;
                rel = format!("montajes/v{number}/{k}-{file}");
            }
            copy_into(&source, &inner.path(&target, &rel).await?).await?;
            kept.push(rel);
        }

        // 5. Estado, trabajo y eventos: lo mismo que deja un ensamblado propio.
        let from = p.estado;
        p.estado = PipelineState::Ensamblado;
        inner.save(&mut p).await?;
        let video = format!("renders/{name}");
        let path = inner.path(&target, &video).await?;
        let delivered = self.deliver_file(&p, path, &name).await;
        let now = inner.d.clock.now();
        let job = Job {
            id: JobId::new(inner.d.ids.new_id()),
            project_id: target.clone(),
            stage: Some(Stage::Assemble),
            status: JobStatus::Succeeded,
            percent: 100.,
            message: "video importado".into(),
            result: Some(json!({
                "video": video, "imported": true, "duration_s": info.duration_s, "checked": checked,
                "sources": kept, "note": input.note, "assembled_version": p.version, "entrega": delivered,
            })),
            error: None,
            creado_en: now,
            iniciado_en: Some(now),
            terminado_en: Some(now),
        };
        inner.d.jobs.upsert(&job).await?;
        inner
            .bus
            .emit(&target, Some(&job.id), EventKind::StateChanged { from, to: p.estado })
            .await;
        inner
            .bus
            .emit(&target, Some(&job.id), EventKind::StageCompleted { stage: Stage::Assemble })
            .await;
        Ok(json!({
            "ok": true, "project_id": target, "language": base(&p.ajustes.idioma), "variant_created": created,
            "video": video, "url": format!("/media/proyectos/{target}/{video}"), "version": number,
            "state": p.estado, "job_id": job.id, "checked": checked, "sources": kept, "warnings": warnings,
            "entrega": delivered,
            "next_steps": ["Prepara su publicación: get_publication_tasks y submit_publication, con portada, título, descripción y hashtags en el idioma de esta versión."],
        }))
    }

    async fn deliver_file(
        &self,
        p: &ferimenty_domain::Project,
        path: PathBuf,
        name: &str,
    ) -> Value {
        let Some(root) = &self.inner.cfg.delivery_dir else {
            return Value::Null;
        };
        match crate::delivery::deliver(root, &p.id.to_string(), &p.nombre, &[(path, name.into())]).await {
            Ok(folder) => json!({"carpeta": folder.display().to_string()}),
            Err(e) => json!({"error": e.to_string()}),
        }
    }
}
