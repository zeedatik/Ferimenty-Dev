//! Solo fondos genéricos del catálogo. Nunca guarda referencias ni piezas del usuario.
use ferimenty_domain::logic::hash::sha256_hex;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub(super) const MAX_BYTES: usize = 294912;
const LIMIT: usize = 96;

pub(super) fn entry(root: &Path, model: &Path, request: &serde_json::Value) -> Option<PathBuf> {
    // Invalidar también si se sustituyen los pesos en la misma instalación.
    let mut files = vec![model.join("model_index.json")];
    for dir in [
        "unet",
        "vae",
        "text_encoder",
        "safety_checker",
        "feature_extractor",
        "scheduler",
        "tokenizer",
    ] {
        for entry in fs::read_dir(model.join(dir)).ok()? {
            let path = entry.ok()?.path();
            if path.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut key = format!("{}\n{}", include_str!("../photo.py"), request);
    for file in files {
        let meta = fs::metadata(&file).ok()?;
        key.push_str(&format!(
            "\n{:?}:{}:{:?}",
            file,
            meta.len(),
            meta.modified().ok()?
        ));
    }
    Some(root.join(format!("{}.bg", sha256_hex(key.as_bytes()))))
}

pub(super) fn valid(bytes: &[u8], size: [u32; 2]) -> bool {
    if bytes.len() > MAX_BYTES {
        return false;
    }
    let reader =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    reader.into_dimensions().ok() == Some((size[0], size[1]))
        && image::load_from_memory_with_format(bytes, image::ImageFormat::Png).is_ok()
}

pub(super) fn read(path: &Path, size: [u32; 2]) -> Option<Vec<u8>> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let mut file = fs::File::open(path).ok()?;
    let mut digest = [0; 64];
    file.read_exact(&mut digest).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (sha256_hex(&bytes).as_bytes() == digest && valid(&bytes, size)).then_some(bytes)
}

pub(super) fn save(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let root = path.parent().expect("ruta de la biblioteca");
    fs::create_dir_all(root)?;
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    tmp.write_all(sha256_hex(bytes).as_bytes())?;
    tmp.write_all(bytes)?;
    tmp.persist(path)?;
    let mut entries = Vec::new();
    for entry in fs::read_dir(root)?.flatten() {
        let name = entry.file_name();
        if name
            .to_str()
            .and_then(|s| s.strip_suffix(".bg"))
            .is_some_and(|key| key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()))
            && entry.file_type()?.is_file()
            && entry.path() != path
        {
            entries.push((entry.metadata()?.modified()?, entry.path()));
        }
    }
    entries.sort();
    let count = entries.len().saturating_sub(LIMIT - 1);
    for (_, old) in entries.into_iter().take(count) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_tracks_request_and_installed_weights() {
        let root = tempfile::tempdir().unwrap();
        let model = root.path().join("sd");
        for name in [
            "unet",
            "vae",
            "text_encoder",
            "safety_checker",
            "feature_extractor",
            "scheduler",
            "tokenizer",
        ] {
            fs::create_dir_all(model.join(name)).unwrap();
        }
        fs::write(model.join("model_index.json"), "{}").unwrap();
        let weights = model.join("unet/weights.safetensors");
        fs::write(&weights, "v1").unwrap();
        let key = |prompt: &str, seed: u32, size: [u32; 2]| {
            entry(
                root.path(),
                &model,
                &serde_json::json!({"prompt":prompt,"seed":seed,"size":size}),
            )
            .unwrap()
        };
        let a = key("forest", 42, [384, 640]);
        assert_eq!(a, key("forest", 42, [384, 640]));
        assert_ne!(a, key("ocean", 42, [384, 640]));
        assert_ne!(a, key("forest", 43, [384, 640]));
        assert_ne!(a, key("forest", 42, [640, 384]));
        fs::write(weights, "v2-modified").unwrap();
        assert_ne!(a, key("forest", 42, [384, 640]));
    }

    #[test]
    fn damaged_or_incompatible_entries_are_misses() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("test.bg");
        let mut data = std::io::Cursor::new(Vec::new());
        image::RgbaImage::new(12, 14)
            .write_to(&mut data, image::ImageFormat::Png)
            .unwrap();
        save(&path, data.get_ref()).unwrap();
        assert_eq!(read(&path, [12, 14]).unwrap(), *data.get_ref());
        assert!(read(&path, [14, 12]).is_none());
        let mut damaged = fs::read(&path).unwrap();
        damaged[0] ^= 1;
        fs::write(&path, damaged).unwrap();
        assert!(read(&path, [12, 14]).is_none());
        save(&path, b"not png").unwrap();
        assert!(read(&path, [12, 14]).is_none());
    }
    #[test]
    fn library_is_bounded_and_preserves_unrelated_files() {
        let root = tempfile::tempdir().unwrap();
        let keep = root.path().join("keep.bg");
        fs::write(&keep, "keep").unwrap();
        for i in 0..LIMIT + 2 {
            save(&root.path().join(format!("{i:064x}.bg")), b"sample").unwrap();
        }
        assert!(keep.exists());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), LIMIT + 1);
    }
}
