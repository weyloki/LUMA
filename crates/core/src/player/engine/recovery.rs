//! Локальная страховка при аварийном завершении. Штатный выход оставляет продолжение за Ynison.
use super::{Api, Duration, Engine, Instant, Repeat, Source, Track};
use crate::player::{queue::QueueState, wave_session::Resume};
use crate::config;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::Path;

const LIMIT: usize = 5000;
const MAX_BYTES: u64 = 1024 * 1024;
const INTERVAL: Duration = Duration::from_secs(10);

#[derive(Serialize, Deserialize)]
struct Snapshot {
    owner: String,
    source: Source,
    repeat: Repeat,
    shuffle: bool,
    position: f32,
    index: usize,
    // Порядок воспроизведения и исходная позиция в списке. Повторяющиеся треки не склеиваем.
    entries: Vec<(String, usize)>,
}

impl Snapshot {
    fn capture(owner: &str, q: &QueueState, position: f32) -> Option<Self> {
        let current = q.current.as_ref()?;
        let index = if q.is_wave() { 0 } else {
            q.list_history.min(q.history.len()).min(LIMIT.saturating_sub(1 + q.queue.len()))
        };
        let entries = q.history[q.history.len() - index..].iter()
            .chain(std::iter::once(current))
            .chain(&q.queue)
            .take(LIMIT)
            .map(|t| (t.id.clone(), t.queue_index))
            .collect();
        Some(Self { owner: owner.to_owned(), source: q.source.clone(), repeat: q.repeat, shuffle: q.shuffle, position, index, entries })
    }

    fn save(&self, path: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(io::Error::other("очередь слишком большая"));
        }
        let tmp = path.with_extension("tmp");
        let mut options = std::fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let _ = std::fs::remove_file(&tmp);
        options.open(&tmp)?.write_all(&bytes)?;
        std::fs::rename(tmp, path)
    }

    fn read(path: &Path, owner: &str) -> Option<Self> {
        let mut bytes = Vec::new();
        std::fs::File::open(path).ok()?.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > MAX_BYTES {
            return None;
        }
        let data: Self = serde_json::from_slice(&bytes).ok()?;
        if owner.is_empty() || data.owner != owner || data.index >= data.entries.len() || data.entries.len() > LIMIT
            || !data.position.is_finite() || data.position < 0.0
            || data.entries.iter().any(|(id, _)| id.is_empty() || id.len() > 128 || id.contains([',', '\n', '\r']))
        {
            return None;
        }
        Some(data)
    }

    fn resolve(self, fetched: Vec<Track>) -> Option<Resume> {
        let by_id: HashMap<_, _> = fetched.into_iter().map(|t| (t.id.clone(), t)).collect();
        let current = by_id.get(&self.entries.get(self.index)?.0)?;
        let position = self.position.min(current.duration_ms as f32 / 1000.);
        let mut rows: Vec<_> = self.entries.iter().enumerate().filter_map(|(i, (id, original))| {
            by_id.get(id).map(|t| (i, *original, t.clone()))
        }).collect();
        let order = (self.shuffle && self.source.station().is_none()).then(|| {
            rows.sort_by_key(|row| row.1);
            let mut permutation: Vec<usize> = (0..rows.len()).collect();
            permutation.sort_unstable_by_key(|&i| rows[i].0);
            permutation
        });
        let index = rows.iter().position(|row| row.0 == self.index)?;
        let tracks = rows.into_iter().map(|row| row.2).collect();
        Some(Resume { source: self.source, tracks, index, position, repeat: self.repeat, order })
    }
}

pub(super) fn recover(owner: &str, api: &Api) -> Option<Resume> {
    if cfg!(any(test, target_os = "android")) { return None; }
    let snapshot = Snapshot::read(&config::dir().join("queue-recovery.json"), owner)?;
    let ids: Vec<_> = snapshot.entries.iter().map(|(id, _)| id.clone()).collect();
    snapshot.resolve(api.tracks(&ids).ok()?)
}

impl Engine {
    pub(super) fn checkpoint_queue(&mut self) {
        if cfg!(any(test, target_os = "android")) || self.uid.is_empty() || !self.loaded || self.q.current.is_none() {
            return;
        }
        let position = self.pos();
        let second = position as u64;
        if self.checkpoint.is_some_and(|(generation, at, saved)| {
            generation == self.gen && (at.elapsed() < INTERVAL || (self.paused && saved == second))
        }) { return; }
        self.checkpoint = Some((self.gen, Instant::now(), second));
        if let Some(snapshot) = Snapshot::capture(&self.uid, &self.q, position) {
            if let Err(e) = snapshot.save(&config::dir().join("queue-recovery.json")) {
                config::log(format!("сохранение очереди: {e}"));
            }
        }
    }

    pub(super) fn discard_checkpoint(&mut self) {
        self.checkpoint = None;
        if !cfg!(any(test, target_os = "android")) {
            let path = config::dir().join("queue-recovery.json");
            let _ = std::fs::remove_file(path.with_extension("tmp"));
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(id: u32) -> Track {
        crate::api::parse_track(&serde_json::json!({"id": id, "title": "test", "durationMs": 60000})).unwrap()
    }

    #[test]
    fn crash_snapshot_is_account_bound_and_preserves_play_order() {
        let mut q = QueueState { source: Source::List { kind: crate::player::ListKind::Tracks, id: "list".into(), title: "Test".into() },
            shuffle: true, repeat: Repeat::All, ..Default::default() };
        q.restore_list(vec![track(1), track(2), track(1), track(4)], 2, Some(vec![1, 2, 3, 0]));
        q.current = q.queue.pop_front();
        let path = std::env::temp_dir().join(format!("luma-queue-{}.json", std::process::id()));
        Snapshot::capture("alice", &q, 28.5).unwrap().save(&path).unwrap();
        assert!(Snapshot::read(&path, "bob").is_none());
        let saved = Snapshot::read(&path, "alice").unwrap();
        let result = saved.resolve(vec![track(1), track(2)]).unwrap();
        assert_eq!((result.index, result.position, result.repeat), (2, 28.5, Repeat::All));
        assert_eq!(result.order.unwrap(), [1, 2, 0]);
        std::fs::write(&path, b"{").unwrap();
        assert!(Snapshot::read(&path, "alice").is_none());
        std::fs::remove_file(path).unwrap();
    }
}
