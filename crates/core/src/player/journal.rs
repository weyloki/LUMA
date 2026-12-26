//! Локальные данные одного аккаунта. Вся работа с книгой идёт в одном потоке.
use super::{Msg, Track};
use chrono::{Datelike, Days, Local, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

#[derive(Default, Serialize, Deserialize)]
struct Entry {
    info: Value,
    days: BTreeMap<i32, (u64, u32)>,
}
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Book {
    since: String,
    entries: HashMap<String, Entry>,
    seq: u64,
    #[serde(skip)]
    dirty: bool,
}
#[derive(Default)]
pub struct Report {
    pub since: String,
    pub period: String,
    pub ms: u64,
    pub distinct: usize,
    pub activity: Vec<f32>,
    pub artists: Vec<(String, String, u32)>,
    pub tracks: Vec<(Track, u32)>,
    pub mixes: [Vec<String>; 3],
}
pub type Review = Box<dyn FnOnce(Report) + Send>;
pub(super) enum Task {
    Account(String),
    Add(u64, std::sync::Arc<Track>, i32, u64, bool),
    Review(i32, super::Likes, super::Likes, Review),
    Clear,
    Flush(Sender<()>),
}
fn period(date: NaiveDate, tab: i32) -> (NaiveDate, NaiveDate) {
    match tab {
        1 | 2 => {
            let start = if tab == 1 { date.with_day(1) } else { date.with_ordinal(1) }.unwrap();
            (start, start + chrono::Months::new(if tab == 1 { 1 } else { 12 }))
        }
        _ => {
            let start = date - Days::new(date.weekday().num_days_from_monday() as u64);
            (start, start + Days::new(7))
        }
    }
}

impl Book {
    fn new(day: NaiveDate) -> Self {
        Self {
            since: day.format("%d.%m.%Y").to_string(),
            dirty: true,
            ..Default::default()
        }
    }
    fn today(&self, d: i32) -> HashSet<String> {
        self.entries
            .iter()
            .filter(|(_, r)| r.days.get(&d).is_some_and(|v| v.1 > 0))
            .map(|(id, _)| id.clone())
            .collect()
    }
    fn add(&mut self, seq: u64, t: &Track, d: i32, ms: u64, count: bool) {
        if seq <= self.seq {
            return;
        }
        self.seq = seq;
        self.dirty = true;
        let r = self.entries.entry(t.id.clone()).or_insert_with(|| Entry {
            info: json!({"id":t.id,"title":t.title,"durationMs":t.duration_ms,"explicit":t.explicit,
                "coverUri":t.cover,"albums":[{"id":t.album_id,"title":t.album_title}],
                "artists":t.artist_list.iter().map(|a|json!({"id":a.id,"name":a.name})).collect::<Vec<_>>()}),
            ..Default::default()
        });
        let total = r.days.entry(d).or_default();
        total.0 += ms;
        total.1 += u32::from(count);
    }
    fn report(&self, day: NaiveDate, tab: i32, likes: &HashSet<String>, blocked: &HashSet<String>) -> Report {
        let (start, end) = period(day, tab);
        let mut out = Report {
            since: self.since.clone(),
            period: format!("{} — {}", start.format("%d.%m.%Y"), (end - Days::new(1)).format("%d.%m.%Y")),
            activity: vec![0.; if tab == 2 { 12 } else { (end - start).num_days() as usize }],
            ..Default::default()
        };
        let mut artists: HashMap<String, (String, u32, u64)> = HashMap::new();
        let mut top = vec![];
        let mut mixes: [Vec<(i64, String)>; 3] = Default::default();
        let today = day.num_days_from_ce();
        for (id, r) in &self.entries {
            let Some(t) = crate::api::parse_track(&r.info) else { continue };
            let (mut plays, mut total) = (0, 0);
            for (&d, &(ms, n)) in r.days.range(start.num_days_from_ce()..end.num_days_from_ce()) {
                let i = if tab == 2 {
                    NaiveDate::from_num_days_from_ce_opt(d).unwrap().month0() as usize
                } else {
                    (d - start.num_days_from_ce()) as usize
                };
                out.activity[i] += ms as f32;
                plays += n;
                total += ms;
            }
            if total > 0 {
                out.ms += total;
                out.distinct += 1;
                for a in &t.artist_list {
                    if a.id.is_empty() {
                        continue;
                    }
                    let v = artists.entry(a.id.clone()).or_insert_with(|| (a.name.clone(), 0, 0));
                    v.1 += plays;
                    v.2 += total;
                }
                if plays > 0 {
                    top.push((t.clone(), plays, total));
                }
            }
            if blocked.contains(id) || t.explicit && !crate::api::allow_explicit() {
                continue;
            }
            let mut days = r.days.iter().filter(|(_, v)| v.1 > 0).map(|(&d, _)| d);
            let Some(first) = days.next() else { continue };
            let last = days.next_back().unwrap_or(first);
            if likes.contains(id) {
                let n: u32 = r.days.range(today - 29..=today).map(|(_, v)| v.1).sum();
                if n > 0 {
                    mixes[0].push((-(n as i64), id.clone()));
                }
                if last <= today - 30 {
                    mixes[1].push((last as i64, id.clone()));
                }
            }
            if (today - 13..=today).contains(&first) {
                mixes[2].push((-(first as i64), id.clone()));
            }
        }
        let max = out.activity.iter().copied().fold(1., f32::max);
        for v in &mut out.activity {
            *v /= max;
        }
        top.sort_by_key(|(t, n, ms)| (std::cmp::Reverse((*n, *ms)), t.id.clone()));
        out.tracks = top.into_iter().take(10).map(|(t, n, _)| (t, n)).collect();
        let mut artists: Vec<_> = artists.into_iter().filter(|(_, v)| v.1 > 0).collect();
        artists.sort_by_key(|(id, v)| (std::cmp::Reverse((v.1, v.2)), id.clone()));
        out.artists = artists.into_iter().take(10).map(|(id, (name, n, _))| (id, name, n)).collect();
        out.mixes = mixes.map(|mut m| {
            m.sort();
            m.into_iter().map(|(_, id)| id).collect()
        });
        out
    }
    fn save(&mut self, path: &std::path::Path) -> std::io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(tmp, path)?;
        self.dirty = false;
        Ok(())
    }
}

fn file(base: &std::path::Path, id: &str) -> std::path::PathBuf {
    use sha2::{Digest, Sha256};
    base.join(format!("listens-{:x}.json", Sha256::digest(id)))
}
pub(super) fn worker(tx: Sender<Msg>) -> Sender<Task> {
    let (send, recv) = mpsc::channel();
    std::thread::spawn(move || {
        let mut book = Book::default();
        let mut owner = String::new();
        let mut path = std::path::PathBuf::new();
        let mut last = Instant::now();
        let mut broken = false;
        let mut pending = HashMap::new();
        loop {
            let task = match recv.recv_timeout(Duration::from_secs(10)) {
                Ok(t) => Some(t),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(_) => None,
            };
            let mut flush = None;
            let force = matches!(task, Some(Task::Clear | Task::Account(_) | Task::Flush(_)));
            let day = Local::now().date_naive();
            match task {
                Some(Task::Account(id)) => {
                    if !broken && book.save(&path).is_err() {
                        pending.insert(owner, std::mem::take(&mut book));
                    }
                    owner = id;
                    path = file(&crate::config::dir(), &owner);
                    broken = false;
                    book = pending.remove(&owner).unwrap_or_else(|| match std::fs::read(&path) {
                        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                            broken = true;
                            Book::new(day)
                        }),
                        Err(e) => {
                            broken = e.kind() != std::io::ErrorKind::NotFound;
                            Book::new(day)
                        }
                    });
                    let _ = tx.send(Msg::Today(
                        owner.clone(),
                        day.num_days_from_ce(),
                        book.today(day.num_days_from_ce()),
                        book.seq,
                    ));
                }
                Some(Task::Add(seq, t, d, ms, count)) => book.add(seq, &t, d, ms, count),
                Some(Task::Clear) => {
                    book = Book::new(day);
                    broken = false;
                }
                Some(Task::Review(tab, likes, blocked, done)) => {
                    let likes = likes.lock().unwrap().clone();
                    let blocked = blocked.lock().unwrap().clone();
                    done(book.report(day, tab, &likes, &blocked));
                }
                Some(Task::Flush(done)) => flush = Some(done),
                None => {}
            }
            if force || last.elapsed() >= Duration::from_secs(10) {
                last = Instant::now();
                if (broken && force) || (!broken && book.save(&path).is_err()) {
                    let _ = tx.send(Msg::JournalError(owner.clone()));
                }
            }
            if let Some(done) = flush {
                let _ = done.send(());
            }
        }
    });
    send
}

#[derive(Default)]
pub(super) struct Run {
    pub track: Option<std::sync::Arc<Track>>,
    pub elapsed: u64,
    pub counted: bool,
}
impl Run {
    pub fn split(&mut self, now: chrono::NaiveDateTime, ms: u64, mut add: impl FnMut(i32, u64, bool)) {
        let Some(t) = &self.track else { return };
        let threshold = if t.duration_ms == 0 {
            30000
        } else {
            30000.min(t.duration_ms.div_ceil(2))
        };
        let day = now.date().num_days_from_ce();
        let after = now.num_seconds_from_midnight() as u64 * 1000 + now.and_utc().timestamp_subsec_millis() as u64;
        for (d, part) in [(day - 1, ms.saturating_sub(after)), (day, ms.min(after))] {
            if part == 0 {
                continue;
            }
            self.elapsed += part;
            let play = !self.counted && self.elapsed >= threshold;
            self.counted |= play;
            add(d, part, play);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_time_midnight_and_restart() {
        let day = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
        let t = crate::api::parse_track(&json!({"id":"1","title":"Test","durationMs":180000,"artists":[{"id":"7","name":"A"}]})).unwrap();
        let mut run = Run {
            track: Some(t.clone().into()),
            ..Default::default()
        };
        let mut b = Book::new(day - Days::new(1));
        let mut seq = 0;
        for (s, ms) in [(0, 20000), (40, 40000)] {
            run.split(day.and_hms_opt(0, 0, s).unwrap(), ms, |d, m, p| {
                seq += 1;
                b.add(seq, &t, d, m, p);
                b.add(seq, &t, d, m, p);
            });
        }
        let root = std::env::temp_dir().join(format!("luma-ledger-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = file(&root, "a");
        assert!(b.save(&path.join("missing")).is_err());
        b.save(&path).unwrap();
        assert!(!file(&root, "b").exists());
        let b: Book = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let report = |date, tab| b.report(date, tab, &HashSet::from(["1".into(), "unknown".into()]), &HashSet::new());
        assert_eq!(report(day, 0).ms, 60000);
        assert_eq!(report(day, 1).ms, 40000);
        assert_eq!(report(day - Days::new(1), 2).ms, 20000);
        assert_eq!(report(day, 2).tracks[0].1, 1);
        assert_eq!(report(day, 2).artists[0].0, "7");
        assert_eq!(report(day, 1).mixes, [vec!["1"], vec![], vec!["1"]]);
        assert_eq!(report(day + Days::new(30), 1).mixes, [vec![], vec!["1"], vec![]]);
        assert_eq!(period(day, 0).0.weekday(), chrono::Weekday::Mon);
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_dir(root);
    }
}
