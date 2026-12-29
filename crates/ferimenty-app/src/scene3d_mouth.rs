//! Boca del original en una versión en otro idioma. Mientras existan estos archivos, los personajes mueven los labios
//! como en el video de partida (el motor reparte la curva por la toma, dure lo que dure la voz nueva). Quitarlos
//! devuelve la sincronía con la voz propia.
use super::*;

/// Boca de cada tramo del último montaje ensamblado, para poder heredarla.
const SPOKEN: &str = "assets/3d/montaje.habla.json";
const KEPT_MONTAGE: &str = "assets/3d/montaje.boca.json";

fn path(beat: &BeatId) -> String {
    format!("assets/3d/{beat}.boca.json")
}

async fn read(inner: &Inner, id: &ProjectId, rel: &str) -> Option<Value> {
    let text = read_capped(inner, id, rel).await?.ok()?;
    serde_json::from_str(&text).ok()
}

pub(crate) async fn kept(inner: &Inner, id: &ProjectId, beat: &BeatId) -> Option<Value> {
    read(inner, id, &path(beat)).await
}

pub(super) async fn keep(
    inner: &Inner,
    id: &ProjectId,
    beat: &BeatId,
    speech: &Value,
) -> Result<(), FerimentyError> {
    if speech.is_object() {
        inner
            .d
            .artifacts
            .put_bytes(id, &path(beat), speech.to_string().as_bytes())
            .await?;
    }
    Ok(())
}

/// Bocas heredadas de los tramos de un montaje, por identificador de tramo.
pub(crate) async fn kept_segments(inner: &Inner, id: &ProjectId) -> Value {
    read(inner, id, KEPT_MONTAGE).await.unwrap_or(Value::Null)
}

/// Pone en el documento de un tramo la boca heredada, si la hay.
pub(crate) fn apply(data: &str, speech: &Value) -> Option<String> {
    if !speech.is_object() {
        return None;
    }
    let mut doc: Value = serde_json::from_str(data).ok()?;
    let track = doc["performance"]
        .as_array_mut()?
        .iter_mut()
        .find(|t| t["dialogue"] == true)?;
    track["speech"] = speech.clone();
    Some(doc.to_string()).filter(|s| s.len() <= MAX_SCENE)
}

/// La boca con la que sale un tramo ya preparado.
pub(crate) fn spoken(data: &str) -> Option<Value> {
    let mut doc: Value = serde_json::from_str(data).ok()?;
    doc["performance"]
        .as_array_mut()?
        .iter_mut()
        .find(|t| t["dialogue"] == true)
        .map(|t| t["speech"].take())
        .filter(Value::is_object)
}

pub(crate) async fn remember_segments(
    inner: &Inner,
    id: &ProjectId,
    mouths: &serde_json::Map<String, Value>,
) -> Result<(), FerimentyError> {
    if mouths.is_empty() {
        return inner.d.artifacts.remove_file(id, SPOKEN).await;
    }
    let text = json!(mouths).to_string();
    // Más grande no se podría volver a leer: la versión sincroniza esos tramos con su voz.
    if text.len() > MAX_SCENE {
        return inner.d.artifacts.remove_file(id, SPOKEN).await;
    }
    inner.d.artifacts.put_bytes(id, SPOKEN, text.as_bytes()).await?;
    Ok(())
}

/// Tras copiar `assets/3d`: los tramos del original pasan a ser los heredados.
pub(super) async fn adopt_segments(inner: &Inner, id: &ProjectId) -> Result<(), FerimentyError> {
    if let Some(mouths) = read(inner, id, SPOKEN).await {
        inner
            .d
            .artifacts
            .put_bytes(id, KEPT_MONTAGE, mouths.to_string().as_bytes())
            .await?;
    }
    Ok(())
}

/// Vuelve a mover los labios con la voz del proyecto. Devuelve si había algo que soltar.
pub(crate) async fn release(inner: &Inner, p: &Project) -> Result<bool, FerimentyError> {
    let mut found = false;
    let files = p.beats.iter().map(|b| path(&b.id));
    for rel in files.chain([KEPT_MONTAGE.to_owned()]) {
        found |= inner.d.artifacts.exists(&p.id, &rel).await;
        inner.d.artifacts.remove_file(&p.id, &rel).await?;
    }
    Ok(found)
}
