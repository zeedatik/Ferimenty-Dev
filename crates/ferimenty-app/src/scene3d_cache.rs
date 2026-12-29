//! Only complete JPEG sequences are reusable. Reports and approval receipts are never cached.
use std::collections::VecDeque;
use std::sync::Mutex;

const LIMIT: usize = 32 * 1024 * 1024;
#[derive(Default)]
struct Entries {
    bytes: usize,
    items: VecDeque<(String, Vec<Vec<u8>>)>,
}
#[derive(Default)]
pub(crate) struct Previews(Mutex<Entries>);

impl Previews {
    pub(super) fn get(&self, key: &str) -> Option<Vec<Vec<u8>>> {
        let mut cache = self.0.lock().ok()?;
        let i = cache.items.iter().position(|(k, _)| k == key)?;
        let hit = cache.items.remove(i)?;
        let frames = hit.1.clone();
        cache.items.push_back(hit);
        Some(frames)
    }

    pub(super) fn put(&self, key: String, frames: &[Vec<u8>]) {
        let size = frames.iter().map(Vec::len).sum::<usize>();
        if size > LIMIT || frames.is_empty() || frames.iter().any(Vec::is_empty) {
            return;
        }
        let Ok(mut cache) = self.0.lock() else { return };
        if cache.items.iter().any(|(k, _)| k == &key) {
            return;
        }
        while cache.bytes + size > LIMIT || cache.items.len() >= 128 {
            let Some((_, old)) = cache.items.pop_front() else {
                break;
            };
            cache.bytes -= old.iter().map(Vec::len).sum::<usize>();
        }
        cache.bytes += size;
        cache.items.push_back((key, frames.to_vec()));
    }
}

#[test]
fn preview_lru_keeps_recent_hits_and_rejects_empty_frames() {
    let cache = Previews::default();
    for i in 0..128 {
        cache.put(i.to_string(), &[vec![1]]);
    }
    assert!(cache.get("0").is_some());
    cache.put("new".into(), &[vec![2]]);
    cache.put("incomplete".into(), &[vec![1], vec![]]);
    assert!(cache.get("incomplete").is_none());
    assert!(cache.get("1").is_none());
    assert!(cache.get("0").is_some());
}
