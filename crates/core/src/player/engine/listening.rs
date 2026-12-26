use super::{Engine, Source, Task};
use chrono::{Datelike, Local};
use std::collections::HashSet;
use std::sync::Arc;

impl Engine {
    pub(super) fn begin_run(&mut self) {
        self.modes.reset_track();
        if self.modes.minutes == 0 {
            self.sleep_gain.store(1f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
        }
        self.read_ms = self.meter.millis();
        self.run = Default::default();
        if matches!(&self.q.source,Source::List{id,..} if id.starts_with("trailer:")) {
            return;
        }
        self.run.track = self.q.current.as_ref().filter(|t| !t.is_nonmusic()).cloned().map(Arc::new);
    }
    pub(super) fn capture_time(&mut self) {
        if self.uid.is_empty() {
            return;
        }
        let now = Local::now();
        let day = now.num_days_from_ce();
        if self.day != day {
            self.day = day;
            self.today.clear();
            self.sh().journal_revision += 1;
            if self.wave.filtered_batches >= 3 {
                self.wave.filtered_batches = 0;
                self.fetch_batch();
            }
        }
        let total = self.meter.millis();
        let delta = total.saturating_sub(self.read_ms);
        self.read_ms = total;
        if delta == 0 {
            return;
        }
        let Some(track) = self.run.track.clone() else { return };
        let mut changed = false;
        self.run.split(now.naive_local(), delta, |d, ms, play| {
            self.sequence += 1;
            let _ = self.journal.send(Task::Add(self.sequence, track.clone(), d, ms, play));
            if play && day == d {
                self.today.insert(track.id.clone());
                changed = true;
            }
        });
        if changed {
            self.sh().journal_revision += 1;
            self.filter_wave();
        }
    }

    pub(super) fn filtering(&self) -> bool {
        self.no_repeats && self.q.list.is_none() && self.q.source == Source::Wave
    }
    pub(super) fn filter_wave(&mut self) {
        if !self.filtering() {
            return;
        }
        let mut returned = self.q.returned;
        let mut seen = HashSet::new();
        self.q.queue.retain(|t| {
            if returned > 0 {
                returned -= 1;
                return true;
            }
            t.batch_id.is_empty() || (!self.today.contains(&t.id) && seen.insert(t.id.clone()))
        });
        if self
            .prefetch
            .as_ref()
            .is_some_and(|(key, _)| !self.q.queue.front().is_some_and(|t| key.matches(&t.id)))
        {
            self.prefetch = None;
        }
    }
}
