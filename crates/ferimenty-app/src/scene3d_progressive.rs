//! Best-effort warming of the normal clip cache. No output movie, project writes or quota changes.
use super::*;
use crate::stages::assemble::{assembly_pace, beat_input, clip_tag_3d};
use ferimenty_domain::{Animation, logic::hash::audio_is_stale};
use ferimenty_ports::{AssembleRequest, FrameSource, RawClip};
use ferimenty_render_plan as rp;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, Weak},
};
use tokio::sync::{Mutex as Turn, MutexGuard, Notify};

#[derive(Default)]
struct Work {
    running: bool,
    pending: VecDeque<(ProjectId, BeatId)>,
}

#[derive(Default)]
pub(crate) struct Queue {
    work: Mutex<Work>,
    turn: Turn<()>,
    interrupt: Notify,
}

impl Queue {
    // Only wait for this application's speculative work, never queue behind other jobs.
    pub(crate) async fn foreground(&self) -> MutexGuard<'_, ()> {
        if let Ok(guard) = self.turn.try_lock() {
            return guard;
        }
        self.interrupt.notify_waiters();
        self.turn.lock().await
    }
}

pub(super) fn enqueue(
    inner: &Arc<Inner>,
    p: &Project,
    indices: impl Iterator<Item = usize>,
) -> usize {
    if p.ajustes.animacion != Some(Animation::ThreeD)
        || !inner.d.assembler.accepts_raw_frames()
        || p.beats.iter().any(|b| b.audio.is_none())
    {
        return 0;
    }
    let mut work = inner.warm.work.lock().unwrap();
    let mut queued = 0;
    for index in indices {
        let item = (p.id.clone(), p.beats[index].id.clone());
        if !work.pending.contains(&item) && work.pending.len() < 128 {
            work.pending.push_back(item);
            queued += 1;
        }
    }
    if queued > 0 && !work.running {
        work.running = true;
        tokio::spawn(drain(Arc::downgrade(inner)));
    }
    queued
}

async fn drain(owner: Weak<Inner>) {
    // Let immediate assembly or a second edit take priority.
    tokio::time::sleep(Duration::from_millis(250)).await;
    while let Some(inner) = owner.upgrade() {
        let (id, beat) = {
            let mut work = inner.warm.work.lock().unwrap();
            let Some(item) = work.pending.pop_front() else {
                work.running = false;
                break;
            };
            item
        };
        // Give interactive rendering a head start. One retry rechecks the approval
        // and the current document, without spinning through the rest of the queue.
        let mut result = prepare(&inner, &id, &beat).await;
        if matches!(
            result,
            Err(FerimentyError::Cancelled | FerimentyError::ResourceBusy(_))
        ) {
            tokio::time::sleep(Duration::from_millis(500)).await;
            result = prepare(&inner, &id, &beat).await;
        }
        if let Err(error) = result {
            tracing::debug!(%error, "3D: el ensamblado normal resolverá el clip");
        }
        tokio::task::yield_now().await;
    }
}

struct WarmSource<'a>(&'a Inner, MotionRequest);

#[async_trait::async_trait]
impl FrameSource for WarmSource<'_> {
    async fn open(&self, _: usize) -> Result<Option<RawClip>, FerimentyError> {
        let r = &self.1;
        Ok(Some(RawClip {
            width: r.width,
            height: r.height,
            frames: r.frames,
            stream: self.0.d.motion.open_rgb24(r.clone()).await?,
        }))
    }
}

async fn prepare(inner: &Inner, id: &ProjectId, beat: &BeatId) -> Result<(), FerimentyError> {
    let p = editable(inner, id, None, true).await?;
    let Some(i) = p.beats.iter().position(|b| b.id == *beat) else {
        return Ok(());
    };
    let b = &p.beats[i];
    if p.ajustes.animacion != Some(Animation::ThreeD)
        || b.active_split().is_some()
        || !(poster::current(&p, i) || poster::hand_current(&p, i))
        || audio_is_stale(b, &p.ajustes, &inner.d.tts.version())
        || !require_3d(inner, id).await?.allowed
        || !inner.d.motion.reads_rgb24().await
    {
        return Ok(());
    }
    let pace = assembly_pace(&p);
    let fps = inner.cfg.fps.max(1);
    let Some(secs) = p
        .beats
        .iter()
        .map(|b| b.audio.as_ref().map(|a| a.duracion_real_seg / pace))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(());
    };
    // The rounding remainder from earlier beats matters even for a single requested clip.
    let frames = rp::snap_frames(&secs, fps)[i];
    if frames > inner.cfg.motion_max_frames {
        return Ok(());
    }
    let mut found = find_scoped(inner, &p, Some(i)).await;
    let Some(Source::Scene(data)) = found.beats[i].take() else {
        return Ok(());
    };
    let doc = voiced_scene(inner, &p, i, &data).await?;
    let value =
        serde_json::from_str::<Value>(&doc).map_err(|e| FerimentyError::Internal(e.to_string()))?;
    let plans = audit::plans(inner, &p).await?;
    if !value["performance"].is_array()
        || !found.approved(&p, i, &data, &value, &plans[beat.scene_id()])
    {
        return Ok(());
    }
    let size = p.ajustes.estilo.size();
    let mut input = beat_input(inner, &p, b, pace).await?;
    let assets = inner.path(id, "assets").await?;
    input.audio_duration_s = frames as f32 / fps as f32;
    input.motion = Some(rp::MotionInput {
        frames_dir: assets.clone(),
        tag: clip_tag_3d(inner, &doc, true, size, fps, pace),
    });
    let req = AssembleRequest {
        plan: rp::plan::build_rgb_plan(rp::PlanInput {
            aspect: p.ajustes.estilo.aspecto,
            resolution: p.ajustes.estilo.resolucion,
            fps,
            beats: vec![input],
            incluir_subtitulos: p.ajustes.incluir_subtitulos,
            brand_watermark: inner.cfg.brand_watermark,
            partes_video: 1,
            caption_style: rp::CaptionStyle::default(),
            ass_path: PathBuf::new(),
            fonts_dir: None,
            soundtrack: None,
        })
        .plan,
        // Used only to locate renders/.clips, never to create an MP4.
        out_mp4: inner.path(id, "renders/pending.mp4").await?,
    };
    if inner.d.assembler.clip_is_cached(&req, 0).await {
        return Ok(());
    }
    let source = WarmSource(
        inner,
        MotionRequest {
            scene_3d: Some(doc),
            html: String::new(),
            assets_dir: assets.clone(),
            width: size.0,
            height: size.1,
            fps,
            frames,
            out_dir: assets,
        },
    );
    let interrupted = inner.warm.interrupt.notified();
    tokio::pin!(interrupted);
    interrupted.as_mut().enable();
    let Ok(_priority) = inner.warm.turn.try_lock() else {
        return Err(FerimentyError::Cancelled);
    };
    inner.ensure_idle(id)?;
    let _turn = inner.acquire_turn(tags::CHROMIUM).await?;
    let cancel = CancelToken::new();
    let encoding = inner
        .d
        .assembler
        .cache_raw_clip(&req, &source, &Silent, &cancel);
    tokio::pin!(encoding);
    tokio::select! {
        result = &mut encoding => { result?; }
        _ = interrupted => {
            cancel.cancel();
            encoding.await?;
        }
    }
    Ok(())
}
