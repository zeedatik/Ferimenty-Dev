//! Publicación de un video terminado: título, hashtags (3 del tema + 1 de gancho, dentro del tope de la red más
//! estricta) y portada con el título encima. La IA de pago propone y Ferimenty valida, compone y guarda.

use crate::core::App;
use crate::stages::{issue, validation};
use ferimenty_domain::logic::hash::sha256_hex;
use ferimenty_domain::logic::publication::{self, Kit, KitInput};
use ferimenty_domain::{FerimentyError, Project, ProjectId};
use ferimenty_ports::{CaptureLevel, CaptureRequest, PublicationInput};
use serde_json::{Value, json};
use std::path::PathBuf;

const KIT: &str = "publicacion/kit.json";
const COVER: &str = "publicacion/portada.png";
const COVER_URL: &str = "portada.png";
/// Imagen de la portada antes de ponerle el título.
const COVER_ART: &str = "publicacion/portada-arte.png";
const MAX_COVER_BYTES: u64 = 40 * 1024 * 1024;

fn io(e: std::io::Error) -> FerimentyError {
    FerimentyError::Internal(format!("publicación: {e}"))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Tamaño del título según su largo y el lado menor del lienzo: los títulos largos se reducen para caber en
/// unas tres líneas.
fn title_px(title: &str, canvas: (u32, u32)) -> u32 {
    let side = canvas.0.min(canvas.1) as f32;
    let len = title.chars().count().max(1) as f32;
    (side * 0.105 * (26.0 / len).clamp(0.55, 1.0)).round() as u32
}

/// Portada: la ilustración a lienzo completo, una sombra suave abajo y el título encima. El título lo pone
/// Ferimenty (no la IA) para que siempre quepa, se lea y tenga el mismo tipo de letra.
pub fn cover_html(art_viewbox: &str, art: &str, title: &str, canvas: (u32, u32)) -> String {
    let art = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{}\" preserveAspectRatio=\"xMidYMid slice\">{art}</svg>",
        esc(art_viewbox)
    );
    cover_page(&art, title, canvas)
}

fn cover_page(art: &str, title: &str, canvas: (u32, u32)) -> String {
    let (w, h) = canvas;
    let px = title_px(title, canvas);
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>\
         html,body{{margin:0;width:{w}px;height:{h}px;overflow:hidden;background:#101218}}\
         #art{{position:absolute;inset:0}}#art svg,#art img{{width:100%;height:100%;display:block;object-fit:cover}}\
         #shade{{position:absolute;inset:0;background:linear-gradient(to top,rgba(8,10,14,.82) 0%,rgba(8,10,14,.55) 34%,rgba(8,10,14,0) 62%)}}\
         h1{{position:absolute;left:6%;right:6%;bottom:6%;margin:0;color:#fff;\
         font:800 {px}px/1.06 Inter,'Helvetica Neue',Arial,sans-serif;letter-spacing:-.02em;\
         text-wrap:balance;text-shadow:0 .04em .16em rgba(0,0,0,.55)}}\
         </style></head><body>\
         <div id=\"art\">{art}</div>\
         <div id=\"shade\"></div><h1>{t}</h1>\
         <script>window.__scene={{ready:document.fonts.ready.then(()=>true),metrics:()=>[]}};</script>\
         </body></html>",
        t = esc(title),
    )
}

impl App {
    async fn stored_kit(&self, id: &ProjectId) -> Option<Value> {
        let path = self.inner.path(id, KIT).await.ok()?;
        serde_json::from_slice(&tokio::fs::read(path).await.ok()?).ok()
    }

    /// Lo que necesita quien propone la publicación y lo que ya hay guardado.
    pub(crate) async fn publication_view(&self, id: &ProjectId) -> Result<Value, FerimentyError> {
        let p = self.inner.load(id).await?;
        let (w, h) = p.ajustes.estilo.size();
        let budget = publication::hashtag_budget();
        let stored = self.stored_kit(id).await;
        let state = self.publication_state(&p).await;
        let has_cover = state["portada"].is_object();
        Ok(json!({
            "proyecto": {"nombre": p.nombre, "idioma": p.ajustes.idioma},
            "limites": {
                "hashtags_total": budget,
                "hashtags_del_tema": budget.saturating_sub(1).min(publication::TOPIC_HASHTAGS),
                "gancho": 1,
                "tope_comun_de_las_redes": publication::network_cap(),
                "titulo_max": publication::title_cap(),
                "redes": publication::NETWORKS,
            },
            "portada": {
                "ancho": w, "alto": h,
                "viewbox": format!("0 0 {w} {h}"),
                "regla": "cover_path (PNG o JPG terminado, también hecho con otra IA; con cover_has_title=true no se le pone nada encima) o cover_svg sin texto (el título lo pone Ferimenty). Misma proporción que el video.",
                "guardada": state["portada"],
                "existe": has_cover,
                "archivo": has_cover.then_some(COVER_URL),
            },
            "guardada": stored,
            "completa": state["completa"],
            "falta": state["falta"],
            "entrega": self.inner.cfg.delivery_dir.as_ref().map(|d| d.display().to_string()),
        }))
    }

    /// Lo que de verdad hay en el proyecto: la portada se comprueba en el archivo, no en el kit.
    pub(crate) async fn publication_state(&self, p: &Project) -> Value {
        let kit = self.stored_kit(&p.id).await;
        let cover = async {
            let path = self.inner.path(&p.id, COVER).await.ok()?;
            let bytes = tokio::fs::read(path).await.ok()?;
            let (w, h) = ferimenty_scene::image_metrics::dimensions(&bytes).ok()?;
            let sha = sha256_hex(&bytes);
            Some(json!({
                "archivo": COVER_URL, "ancho": w, "alto": h, "bytes": bytes.len(),
                "url": format!("/media/proyectos/{}/{COVER}?v={}", p.id, &sha[..12]), "sha256": sha,
            }))
        }
        .await;
        let mut missing = Vec::new();
        if kit.is_none() {
            missing.push("titulo_y_hashtags");
        }
        if cover.is_none() {
            missing.push("portada");
        }
        json!({
            "titulo": kit.as_ref().map(|k| k["title"].clone()),
            "descripcion": kit.as_ref().map(|k| k["description"].clone()),
            "hashtags": kit.as_ref().map(|k| json!([k["hashtags"], k["hook"]])),
            "portada": cover, "completa": missing.is_empty(), "falta": missing,
        })
    }

    pub(crate) async fn publish_kit(
        &self,
        id: &ProjectId,
        input: PublicationInput,
    ) -> Result<Value, FerimentyError> {
        let p = self.inner.load(id).await?;
        let description = publication::description(input.description.as_deref())
            .map_err(FerimentyError::Validation)?;
        if input.cover_svg.is_some() && input.cover_path.is_some() {
            return Err(validation(vec![issue(
                "cover_twice",
                "/cover_path",
                "Llegaron dos portadas.",
                Some("Envía cover_path (imagen terminada) o cover_svg (ilustración), no los dos."),
            )]));
        }
        let kit: Kit = publication::validate(&KitInput {
            title: input.title,
            hashtags: input.hashtags,
            hook: input.hook,
        })
        .map_err(FerimentyError::Validation)?;

        let canvas = p.ajustes.estilo.size();
        let mut warnings = Vec::new();
        let mut cover_made = false;
        // Una imagen terminada se guarda tal cual; el título solo se compone si quien la entrega dice que no lo trae.
        let mut html = None;
        if let Some(path) = input.cover_path.as_deref() {
            let file =
                crate::montage_svc::local_file(path, "/cover_path", MAX_COVER_BYTES).await?;
            let bytes = tokio::fs::read(file).await.map_err(io)?;
            let png = tokio::task::spawn_blocking(move || {
                ferimenty_scene::image_metrics::fit_cover(&bytes, canvas)
            })
            .await
            .map_err(|e| FerimentyError::Internal(e.to_string()))?
            .map_err(|e| {
                validation(vec![issue(
                    "cover_image",
                    "/cover_path",
                    e,
                    Some(&format!("Entrega un PNG o JPG de {}x{} píxeles.", canvas.0, canvas.1)),
                )])
            })?;
            if input.cover_has_title.unwrap_or(true) {
                self.inner.d.artifacts.put_bytes(id, COVER, &png).await?;
                cover_made = true;
            } else {
                self.inner.d.artifacts.put_bytes(id, COVER_ART, &png).await?;
                html = Some(cover_page("<img src=\"portada-arte.png\" alt=\"\">", &kit.title, canvas));
            }
        } else if let Some(svg) = input.cover_svg.as_deref() {
            let art = ferimenty_scene::sanitize_art(svg, canvas).map_err(validation)?;
            html = Some(cover_html(&art.viewbox, &art.svg, &kit.title, canvas));
        }
        if let Some(html) = html {
            let out = self.inner.path(id, COVER).await?;
            if let Some(dir) = out.parent() {
                tokio::fs::create_dir_all(dir).await.map_err(io)?;
            }
            let assets_dir = out.parent().map(PathBuf::from).unwrap_or_default();
            let _guard = self.inner.gate(crate::tags::CHROMIUM).await?;
            let shot = self
                .inner
                .d
                .capturer
                .capture(
                    CaptureRequest {
                        html,
                        assets_dir,
                        width: canvas.0,
                        height: canvas.1,
                        scale: 1,
                        out_png: out,
                        level: CaptureLevel::Dom,
                    },
                    &ferimenty_domain::CancelToken::new(),
                )
                .await?;
            if let Some(m) = shot.issues.first() {
                warnings.push(json!({"codigo": m.code, "mensaje": m.message}));
            }
            cover_made = true;
        }
        let has_cover = cover_made
            || match self.inner.path(id, COVER).await {
                Ok(path) => tokio::fs::metadata(path).await.is_ok(),
                Err(_) => false,
            };
        if !has_cover {
            warnings.push(json!({"codigo": "sin_portada", "mensaje": "Falta la portada: envía cover_path (imagen terminada) o cover_svg (ilustración)."}));
        }

        let caption = kit.caption_with(description.as_deref());
        let doc = json!({
            "title": kit.title, "description": description, "language": p.ajustes.idioma, "hashtags": kit.hashtags, "hook": kit.hook,
            "caption": caption, "portada": has_cover.then_some(COVER_URL),
        });
        let kit_path = self.inner.path(id, KIT).await?;
        if let Some(dir) = kit_path.parent() {
            tokio::fs::create_dir_all(dir).await.map_err(io)?;
        }
        tokio::fs::write(
            &kit_path,
            serde_json::to_vec_pretty(&doc).map_err(|e| FerimentyError::Internal(e.to_string()))?,
        )
        .await
        .map_err(io)?;

        // Copia en la carpeta del usuario, junto al video. Un fallo aquí no invalida la propuesta.
        let delivered = match &self.inner.cfg.delivery_dir {
            None => Value::Null,
            Some(root) => {
                let stem = ferimenty_domain::logic::delivery::safe_name(&p.nombre, "Video");
                let text =
                    std::env::temp_dir().join(format!("ferimenty-publicacion-{}.txt", id.as_str()));
                let mut files = Vec::new();
                match tokio::fs::write(&text, &caption).await {
                    Ok(()) => files.push((text.clone(), format!("{stem} publicación.txt"))),
                    Err(e) => warnings.push(json!({"codigo": "entrega", "mensaje": e.to_string()})),
                }
                if has_cover && let Ok(cover) = self.inner.path(id, COVER).await {
                    files.push((cover, format!("{stem} portada.png")));
                }
                let result =
                    crate::delivery::deliver_as(root, &id.to_string(), &p.nombre, &files).await;
                let _ = tokio::fs::remove_file(&text).await;
                match result {
                    Ok(folder) => json!({"carpeta": folder.display().to_string()}),
                    Err(e) => json!({"error": e.to_string()}),
                }
            }
        };
        let state = self.publication_state(&p).await;
        Ok(json!({
            "portada": state["portada"],
            "completa": state["completa"],
            "falta": state["falta"],
            "guardada": doc,
            "hashtags_en_orden": kit.all_hashtags(),
            "avisos": warnings,
            "entrega": delivered,
        }))
    }
}
