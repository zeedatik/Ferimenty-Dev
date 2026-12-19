//! Revisión opcional de píxeles. Solo Ollama en loopback, sin redirecciones ni proxy.
use base64::{Engine, engine::general_purpose::STANDARD};
use ferimenty_domain::{CancelToken, FerimentyError};
use ferimenty_ports::{VisionReviewer, VisualObservations};
use serde_json::{Value, json};
use std::{io::Cursor, path::Path, time::Duration};

pub struct LocalVision;
fn unavailable() -> FerimentyError {
    FerimentyError::Internal("No se pudo completar la revisión visual local".into())
}

fn thumbnail(path: &Path) -> Result<String, FerimentyError> {
    let file = std::fs::File::open(path).map_err(|_| unavailable())?;
    if file.metadata().map_err(|_| unavailable())?.len() > 48 * 1024 * 1024 {
        return Err(unavailable());
    }
    let mut reader =
        image::ImageReader::with_format(std::io::BufReader::new(file), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|_| unavailable())?
        .thumbnail(560, 560);
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|_| unavailable())?;
    Ok(STANDARD.encode(bytes.into_inner()))
}

#[async_trait::async_trait]
impl VisionReviewer for LocalVision {
    fn model(&self) -> &'static str {
        "qwen3-vl:2b"
    }
    async fn inspect(
        &self,
        png: &Path,
        cancel: &CancelToken,
    ) -> Result<VisualObservations, FerimentyError> {
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        let path = png.to_owned();
        let image = tokio::task::spawn_blocking(move || thumbnail(&path))
            .await
            .map_err(|_| unavailable())??;
        let fields = ["glasses", "raised_hand", "cut_off_head", "floating"];
        let mut properties = json!({});
        for field in fields {
            properties[field] = json!({"type":"string","enum":["yes","no","unclear"]});
        }
        let request = json!({"model":self.model(),"stream":false,"think":false,"keep_alive":0,
            "options":{"temperature":0,"num_ctx":2048,"num_predict":1200},
            "format":{"type":"object","required":fields,"properties":properties,"additionalProperties":false},
            "messages":[{"role":"user","images":[image],"content":"Inspect the illustrated figures. For each field answer yes if ANY figure has the feature, no if none do, unclear if not visible. glasses: wearing eyeglasses. raised_hand: a hand above the head. cut_off_head: top of head cropped by canvas. floating: feet clearly above ground. Ignore text. Return only the four fields."}]});
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(90))
            .build()
            .map_err(|_| unavailable())?;
        let query = async {
            let mut response = client
                .post("http://127.0.0.1:11434/api/chat")
                .json(&request)
                .send()
                .await
                .and_then(|r| r.error_for_status())
                .map_err(|_| unavailable())?;
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
                if bytes.len() + chunk.len() > 65536 {
                    return Err(unavailable());
                }
                bytes.extend_from_slice(&chunk);
            }
            let body: Value = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
            if body["done_reason"] == "length" {
                return Err(FerimentyError::Internal(
                    "El modelo de visión agotó el límite de tokens".into(),
                ));
            }
            if body["done_reason"] != "stop" {
                return Err(unavailable());
            }
            serde_json::from_str(
                body["message"]["content"]
                    .as_str()
                    .ok_or_else(unavailable)?,
            )
            .map_err(|_| unavailable())
        };
        let result = tokio::select! {
            result=query=>result,
            _=async{while !cancel.is_cancelled(){tokio::time::sleep(Duration::from_millis(100)).await;}}=>Err(FerimentyError::Cancelled)
        };
        // keep_alive=0 responde mientras Ollama aún está liberando Metal.
        // Conservar el turno hasta que el modelo deje de figurar como residente.
        let released = tokio::time::timeout(Duration::from_secs(12), async {
            loop {
                let ps: Value = client
                    .get("http://127.0.0.1:11434/api/ps")
                    .send()
                    .await
                    .ok()?
                    .json()
                    .await
                    .ok()?;
                if !ps["models"]
                    .as_array()?
                    .iter()
                    .any(|m| m["name"] == self.model() || m["model"] == self.model())
                {
                    return Some(());
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
        })
        .await;
        if result.is_ok() && !matches!(released, Ok(Some(()))) {
            return Err(unavailable());
        }
        result
    }
}
