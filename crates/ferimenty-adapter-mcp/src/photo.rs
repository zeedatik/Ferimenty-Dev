//! Generación de piezas con un modelo local configurado por el propietario.
//! Ningún argumento MCP selecciona procesos, modelos, rutas ni destinos de red.
mod library;
use crate::invalid;
use base64::{Engine, engine::general_purpose::STANDARD};
use ferimenty_domain::{Aspect, CancelToken, FerimentyError};
use image::{ImageFormat, ImageReader, Rgba, RgbaImage};
use serde_json::{Value, json};
use std::{io::Cursor, path::PathBuf, time::Duration};
use tokio::io::AsyncWriteExt;

static GENERATION: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

/// Carpeta del entorno de difusión local: la instala el asistente de primer arranque o
/// `tools/difusion-local/preparar.sh`. Solo existe en macOS con Apple Silicon.
pub fn diffusion_home() -> Option<PathBuf> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        return None;
    }
    std::env::var_os("FERIMENTY_DIFFUSION_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| {
                PathBuf::from(h).join("Library/Application Support/Ferimenty/diffusion-runtime")
            })
        })
}

fn default_runtime() -> Option<(PathBuf, PathBuf)> {
    let base = diffusion_home()?;
    Some((base.join("venv/bin/python"), base.join("sd15")))
}

fn config() -> Option<(PathBuf, PathBuf)> {
    let (exe, model) = match (
        std::env::var_os("FERIMENTY_PHOTO_PYTHON"),
        std::env::var_os("FERIMENTY_PHOTO_MODEL"),
    ) {
        (Some(exe), Some(model)) => (PathBuf::from(exe), PathBuf::from(model)),
        _ => default_runtime()?,
    };
    (exe.is_absolute()
        && exe.is_file()
        && model.is_absolute()
        && model.join("model_index.json").is_file())
    .then_some((exe, model))
}
/// ¿Hay un entorno de difusión local preparado en este equipo?
pub fn local_diffusion_ready() -> bool {
    config().is_some()
}
pub fn capabilities() -> Value {
    json!({"local_diffusion_configured":config().is_some(),"materials":["brushed_bronze","grain"],"import":["image/png"],"max_import_edge":2048,"requires":"cinematic","remote":false})
}
fn unavailable(msg: &str) -> FerimentyError {
    invalid(
        "generation_unavailable",
        "/prompt",
        msg,
        "Consulta options.art_generation. Para fotografía se requiere un modelo local SD con verificador de contenido y pesos safetensors.",
    )
}

/// El mismo proceso aislado sirve a las piezas MCP y a los fondos de escenas locales.
pub struct LocalDiffusion(pub PathBuf);

#[async_trait::async_trait]
impl ferimenty_ports::LocalIllustrator for LocalDiffusion {
    fn ready(&self) -> bool {
        config().is_some()
    }
    async fn backdrop(
        &self,
        prompt: &str,
        seed: u32,
        aspect: Aspect,
        cancel: &CancelToken,
    ) -> Result<String, FerimentyError> {
        let size = match aspect {
            Aspect::Vertical => [384, 640],
            Aspect::Horizontal => [640, 384],
            Aspect::Square => [512, 512],
            Aspect::Portrait => [448, 576],
        };
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        let request = json!({"prompt":prompt,"seed":seed,"size":size,"background":true});
        let root = self.0.clone();
        let lookup = request.clone();
        let (path, hit) = tokio::task::spawn_blocking(move || {
            let path = config().and_then(|(_, model)| library::entry(&root, &model, &lookup));
            let hit = path.as_deref().and_then(|p| library::read(p, size));
            (path, hit)
        })
        .await
        .unwrap_or_default();
        if cancel.is_cancelled() {
            return Err(FerimentyError::Cancelled);
        }
        if let Some(data) = hit {
            return Ok(STANDARD.encode(data));
        }
        let data = generate(request, cancel).await?;
        if !library::valid(&data, size) {
            return Err(unavailable(
                "El fondo generado no tiene el tamaño o el formato previsto",
            ));
        }
        if let Some(path) = path {
            let copy = data.clone();
            let _ = tokio::task::spawn_blocking(move || library::save(&path, &copy)).await;
        }
        Ok(STANDARD.encode(data))
    }
}

async fn generate(request: Value, cancel: &CancelToken) -> Result<Vec<u8>, FerimentyError> {
    if cancel.is_cancelled() {
        return Err(FerimentyError::Cancelled);
    }
    let (python, model) =
        config().ok_or_else(|| unavailable("no hay modelo de fotografía local configurado"))?;
    let _permit = GENERATION
        .try_acquire()
        .map_err(|_| unavailable("el motor de imagen ya está ocupado"))?;
    let dir =
        tempfile::tempdir().map_err(|_| unavailable("no se pudo crear el espacio temporal"))?;
    let mut child = tokio::process::Command::new(python)
        .arg("-I")
        .arg("-c")
        .arg(include_str!("photo.py"))
        .arg(model)
        .current_dir(dir.path())
        .kill_on_drop(true)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| unavailable("falló el inicio del motor local"))?;
    let mut stream = child
        .stdin
        .take()
        .ok_or_else(|| unavailable("motor sin entrada"))?;
    stream
        .write_all(request.to_string().as_bytes())
        .await
        .map_err(|_| unavailable("falló la entrada del modelo"))?;
    drop(stream);
    let stop = async {
        while !cancel.is_cancelled() {
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    };
    let status = tokio::select! {
        _ = stop => {
            let _ = child.kill().await;
            return Err(FerimentyError::Cancelled);
        }
        _ = tokio::time::sleep(Duration::from_secs(300)) => {
            let _ = child.kill().await;
            return Err(unavailable("generación cancelada tras cinco minutos"));
        }
        result = child.wait() => result.map_err(|_| unavailable("falló el motor de imagen"))?,
    };
    if !status.success() {
        return Err(unavailable(match status.code() {
            Some(20) => "el modelo carece de verificador de contenido",
            Some(22) => "el motor produjo una imagen vacía o inválida",
            Some(21) => "el verificador no autorizó la imagen",
            _ => "no se pudo ejecutar el modelo, comprueba el entorno local y los pesos",
        }));
    }
    let path = dir.path().join("layer.png");
    let bad = || unavailable("la salida del modelo no es un PNG válido");
    let meta = tokio::fs::symlink_metadata(&path)
        .await
        .map_err(|_| bad())?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return Err(bad());
    }
    tokio::fs::read(path).await.map_err(|_| bad())
}

async fn diffusion(prompt: &str, seed: u32) -> Result<RgbaImage, FerimentyError> {
    let bytes = generate(json!({"prompt":prompt,"seed":seed}), &CancelToken::new()).await?;
    let bad = || unavailable("la salida del modelo no es un PNG válido");
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(512);
    limits.max_image_height = Some(512);
    limits.max_alloc = Some(8 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode().map_err(|_| bad())?.into_rgba8())
}

// Ruido reproducible. El bronce añade vetas longitudinales y una banda de luz especular.
fn material(kind: &str, seed: u32) -> RgbaImage {
    let mut state = seed;
    let mut noise = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 24) as f32 / 255.0 - 0.5
    };
    let mut image = RgbaImage::new(256, 256);
    for y in 0..256 {
        let stripe = noise() * 19.0;
        let mut brushed = 0.0;
        for x in 0..256 {
            let n = noise();
            brushed = 0.86 * brushed + 0.14 * n;
            let v = 100.0
                + stripe
                + brushed * 80.0
                + n * 14.0
                + 95.0 * (-((x as f32 - 117.0) / 39.0).powi(2)).exp();
            let pixel = if kind == "grain" {
                let c = if n > 0.0 { 255 } else { 0 };
                Rgba([c, c, c, (n.abs() * 60.0) as u8])
            } else {
                Rgba([(v * 1.13) as u8, (v * 0.74) as u8, (v * 0.41) as u8, 255])
            };
            image.put_pixel(x, y, pixel);
        }
    }
    image
}

fn import_png(bytes: Vec<u8>) -> Result<RgbaImage, FerimentyError> {
    use image::{ImageDecoder, codecs::png::PngDecoder};
    let bad = || {
        invalid(
            "invalid_reference",
            "/reference_id",
            "se requiere una referencia PNG estática y visible",
            "usa un PNG de hasta 2048 × 2048 y 16 MiB decodificados",
        )
    };
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(bad());
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(32 * 1024 * 1024);
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    let decoder = PngDecoder::with_limits(Cursor::new(bytes), limits).map_err(|_| bad())?;
    if decoder.is_apng().map_err(|_| bad())? || decoder.total_bytes() > 16 * 1024 * 1024 {
        return Err(bad());
    }
    let img = image::DynamicImage::from_decoder(decoder)
        .map_err(|_| bad())?
        .into_rgba8();
    if !img.pixels().any(|p| p[3] > 0) {
        return Err(bad());
    }
    Ok(img)
}

pub struct Layer {
    pub markup: String,
    pub png: String,
}

pub async fn layer(
    args: &Value,
    reference: Option<Vec<u8>>,
) -> Result<(Layer, Value), FerimentyError> {
    let seed = args["seed"].as_u64().unwrap_or(1) as u32;
    let id = args["asset_id"].as_str().unwrap_or_default();
    let kind = args["kind"].as_str().unwrap_or_default();
    if id.is_empty()
        || !id.starts_with(|c: char| c.is_ascii_alphabetic())
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(unavailable("identificador de pieza inválido"));
    }
    let img = match kind {
        "reference" => {
            let bytes = reference.ok_or_else(|| {
                invalid(
                    "missing_reference",
                    "/reference_id",
                    "falta la imagen del proyecto",
                    "elige un id de referencia PNG",
                )
            })?;
            tokio::task::spawn_blocking(move || import_png(bytes))
                .await
                .map_err(|e| FerimentyError::Internal(e.to_string()))??
        }
        "photo" => {
            diffusion(
                args["prompt"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| unavailable("falta una descripción para el modelo"))?,
                seed,
            )
            .await?
        }
        "brushed_bronze" | "grain" => material(kind, seed),
        _ => return Err(unavailable("tipo de capa desconocido")),
    };
    let original = img.dimensions();
    let id = id.to_owned();
    let kind = kind.to_owned();
    tokio::task::spawn_blocking(move || encode_layer(img, &id, &kind, seed, original))
        .await
        .map_err(|e| FerimentyError::Internal(e.to_string()))?
}

fn encode_layer(
    mut img: RgbaImage,
    id: &str,
    kind: &str,
    seed: u32,
    original: (u32, u32),
) -> Result<(Layer, Value), FerimentyError> {
    loop {
        let mut data = Cursor::new(Vec::new());
        img.write_to(&mut data, ImageFormat::Png)
            .map_err(|_| unavailable("no se pudo codificar el PNG"))?;
        let bytes = data.into_inner();
        let (w, h) = img.dimensions();
        if bytes.len() <= 220 * 1024 {
            let digest = ferimenty_domain::logic::hash::sha256_hex(&bytes);
            let png = STANDARD.encode(bytes);
            let svg = format!(
                r#"<svg><defs><g id="{id}"><image width="{w}" height="{h}" href="data:image/png;base64,{}"/></g></defs></svg>"#,
                png
            );
            return Ok((
                Layer { markup: svg, png },
                json!({"id":id,"kind":kind,"seed":if kind=="reference"{None}else{Some(seed)},"original_size":original,"resized":original!=(w,h),
                "transparent":img.pixels().any(|p|p[3]<255),"decoded_bytes":w*h*4,"width":w,"height":h,"sha256":digest}),
            ));
        }
        img = image::imageops::resize(
            &img,
            (w * 3 / 4).max(1),
            (h * 3 / 4).max(1),
            image::imageops::FilterType::Lanczos3,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn import_preserves_alpha_and_rejects_invisible_references() {
        let args = json!({"kind":"reference","asset_id":"portrait"});
        for alpha in [0u8, 128] {
            let img = RgbaImage::from_pixel(16, 16, Rgba([20, 40, 60, alpha]));
            let mut png = Cursor::new(Vec::new());
            img.write_to(&mut png, ImageFormat::Png).unwrap();
            let result = layer(&args, Some(png.into_inner())).await;
            if alpha == 0 {
                assert!(result.is_err());
            } else {
                let meta = result.unwrap().1;
                assert_eq!(meta["transparent"], true);
                assert_eq!(meta["decoded_bytes"], 1024);
            }
        }
        assert!(layer(&args, Some(vec![0; 48])).await.is_err());
    }

    #[tokio::test]
    async fn generated_materials_are_reproducible_bounded_pngs() {
        for kind in ["grain", "brushed_bronze"] {
            let args = json!({"kind":kind, "seed":7, "asset_id":"textura"});
            let (svg, meta) = layer(&args, None).await.unwrap();
            let (_, payload) = svg.markup.split_once("data:image/png;base64,").unwrap();
            assert_eq!(payload.split('"').next().unwrap(), svg.png);
            let png = STANDARD.decode(payload.split('"').next().unwrap()).unwrap();
            assert!(png.len() <= 220 * 1024);
            let image = image::load_from_memory_with_format(&png, ImageFormat::Png).unwrap();
            assert_eq!(meta["width"], image.width());
            assert_eq!(meta["height"], image.height());
            assert_eq!(
                meta["sha256"],
                ferimenty_domain::logic::hash::sha256_hex(&png)
            );
            assert_eq!(
                layer(&args, None).await.unwrap().1["sha256"],
                meta["sha256"]
            );
        }
    }
}

#[cfg(test)]
#[tokio::test]
#[ignore = "requiere el entorno local de difusión con SD 1.5"]
async fn shared_background_on_disk() {
    use ferimenty_ports::LocalIllustrator;
    use std::time::Instant;
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/personajes-biblioteca");
    std::fs::create_dir_all(&root).unwrap();
    let temp = tempfile::tempdir_in(&root).unwrap();
    let prompt = "Beautiful children's storybook background illustration, a sunlit forest clearing, tall pines framing the edges, winding sandy trail in the center, lush moss, distant hills, golden shafts of light through leaves, layered hand painted gouache, soft shapes, wide establishing shot, empty landscape";
    let render = || async {
        let started = Instant::now();
        let data = LocalDiffusion(temp.path().to_owned())
            .backdrop(prompt, 42, Aspect::Vertical, &CancelToken::new())
            .await
            .unwrap();
        println!("fondo {} bytes en {:?}", data.len(), started.elapsed());
        data
    };
    let first = render().await;
    let path = std::fs::read_dir(temp.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let stamp = std::fs::metadata(&path).unwrap().modified().unwrap();
    let second = render().await;
    assert_eq!(first, second);
    assert_eq!(std::fs::metadata(path).unwrap().modified().unwrap(), stamp);
    std::fs::write(root.join("bosque.png"), STANDARD.decode(first).unwrap()).unwrap();
}
