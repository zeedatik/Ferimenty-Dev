//! Imagen del editor tomada del propio 3D. Nunca pisa una imagen 2D vigente hecha a mano.
use super::*;
use ferimenty_domain::{
    Animation, PngArtifact, SceneOrigin, SceneState, SceneStatus,
    logic::hash::{png_is_stale, scene_input_hash},
};
use ferimenty_scene::{COMPILER_VERSION, fallback_spec, spec_hash};

/// Imagen 2D hecha por una persona o una IA (no tomada del 3D) y todavía vigente.
pub(crate) fn hand_current(p: &Project, i: usize) -> bool {
    let beat = &p.beats[i];
    beat.escena
        .as_ref()
        .and_then(|s| s.png.as_ref())
        .is_some_and(|a| !a.ruta.starts_with("png/shot3d-"))
        && !png_is_stale(beat, &p.ajustes, COMPILER_VERSION)
}

/// La imagen de editor ya sale del 3D y sigue vigente.
pub(super) fn current(p: &Project, i: usize) -> bool {
    let beat = &p.beats[i];
    beat.escena
        .as_ref()
        .and_then(|s| s.png.as_ref())
        .is_some_and(|a| a.ruta.starts_with("png/shot3d-"))
        && !png_is_stale(beat, &p.ajustes, COMPILER_VERSION)
}

/// Fotograma central de un motor sin salida RGB, como PNG.
async fn still(inner: &Inner, p: &Project, request: MotionRequest) -> Result<(Vec<u8>, u32, u32), FerimentyError> {
    let dir = inner
        .path(&p.id, &format!("work/preview3d/{}", inner.d.ids.new_id()))
        .await?;
    let request = MotionRequest {
        assets_dir: dir.clone(),
        out_dir: dir.clone(),
        ..request
    };
    let result = async {
        inner
            .d
            .motion
            .capture_frames(request, &Silent, &CancelToken::new())
            .await?;
        let jpeg = tokio::fs::read(dir.join("f00002.jpg"))
            .await
            .map_err(|e| FerimentyError::Internal(format!("imagen de editor 3D: {e}")))?;
        ferimenty_scene::image_metrics::jpeg_to_png(&jpeg).map_err(FerimentyError::Internal)
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&dir).await;
    result
}

/// Crea la imagen del editor desde el 3D. No toca una imagen 2D vigente hecha a mano.
pub(super) async fn save(
    inner: &Inner,
    p: &mut Project,
    i: usize,
    doc: &str,
) -> Result<(), FerimentyError> {
    if p.ajustes.animacion != Some(Animation::ThreeD)
        || p.beats[i].active_split().is_some()
        || hand_current(p, i)
    {
        return Ok(());
    }
    let (w, h) = preview_size(p.ajustes.estilo.size(), 768);
    let dir = inner.path(&p.id, "assets").await?;
    let _turn = inner.gate(tags::CHROMIUM).await?;
    let request = MotionRequest {
        scene_3d: Some(doc.into()),
        html: String::new(),
        assets_dir: dir.clone(),
        width: w,
        height: h,
        fps: 30,
        frames: 3,
        out_dir: dir,
    };
    let (png, w, h) = if inner.d.motion.reads_rgb24().await {
        (middle_rgb(inner, request).await?, w, h)
    } else {
        still(inner, p, request).await?
    };
    let beat = &p.beats[i];
    let hash = sha256_hex(&png);
    let path = format!("png/shot3d-{}-{}.png", beat.id, hash);
    inner.d.artifacts.put_bytes(&p.id, &path, &png).await?;
    let spec = fallback_spec(beat, &p.ajustes.estilo);
    let sh = spec_hash(&spec);
    let input_hash = scene_input_hash(&sh, &p.ajustes, COMPILER_VERSION);
    // Una imagen anterior hecha a mano (ya desfasada) queda archivada, no se pierde.
    let mut historial = Vec::new();
    if let Some(old) = &beat.escena {
        historial = old.historial.clone();
        if old.png.as_ref().is_some_and(|a| !a.ruta.starts_with("png/shot3d-")) {
            let n = old.next_revision();
            historial.push(old.to_revision(n, "sustituida_por_3d", inner.d.clock.now()));
        }
    }
    p.beats[i].escena = Some(SceneState {
        spec,
        spec_hash: sh,
        direction: None,
        origen: SceneOrigin::ClienteMcp,
        intentos: 1,
        estado: SceneStatus::Capturada,
        informe: None,
        historial,
        png: Some(PngArtifact {
            ruta: path,
            sha256: hash,
            input_hash,
            ancho: w,
            alto: h,
        }),
    });
    Ok(())
}

async fn middle_rgb(inner: &Inner, request: MotionRequest) -> Result<Vec<u8>, FerimentyError> {
    let (w, h) = (request.width, request.height);
    let (mut raw, count) = match inner.d.motion.open_poster_rgb24(&request).await? {
        Some(frame) => (frame, 1),
        None => (inner.d.motion.open_rgb24(request).await?, 3),
    };
    let mut rgb = vec![0; w as usize * h as usize * 3];
    let capture = async {
        let mut png = Vec::new();
        for index in 0..count {
            let mut offset = 0;
            while offset < rgb.len() {
                let n = raw.read(&mut rgb[offset..]).await?;
                if n == 0 {
                    return Err(FerimentyError::Internal("Fotograma 3D incompleto".into()));
                }
                offset += n;
            }
            if index == count / 2 {
                png = ferimenty_scene::image_metrics::rgb_to_png(&rgb, w, h)
                    .map_err(FerimentyError::Internal)?;
            }
        }
        if raw.read(&mut [0]).await? != 0 {
            return Err(FerimentyError::Internal("Exceso de datos RGB".into()));
        }
        raw.finish().await?;
        Ok(png)
    }
    .await;
    if capture.is_err() {
        raw.abort().await;
    }
    capture
}
