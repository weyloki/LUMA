use super::{Duration, Engine, Instant};
use std::sync::atomic::Ordering;

#[derive(Default)]
pub(super) struct Modes {
    pub minutes: i32,
    deadline: Option<Instant>,
    fade: f32,
    pub left: u32,
    pub notice: (u64, &'static str),
}
impl Modes {
    fn notify(&mut self, text: &'static str) {
        self.notice = (self.notice.0 + 1, text);
    }
    pub fn reset_track(&mut self) {
        if self.minutes < 0 {
            self.timer(0, 0, Instant::now());
        }
    }
    pub fn blocks_next(&self) -> bool {
        self.minutes < 0
    }
    pub fn timer(&mut self, minutes: i32, fade: i32, now: Instant) {
        if !matches!(minutes, -1 | 0 | 15 | 30 | 45 | 60 | 90) {
            return;
        }
        self.minutes = minutes;
        self.deadline = (minutes > 0).then(|| now + Duration::from_secs(minutes as u64 * 60));
        self.fade = fade.clamp(0, 30) as f32;
        self.left = 0;
    }
    pub fn set_fade(&mut self, seconds: i32) {
        self.fade = seconds.clamp(0, 30) as f32;
    }
    fn gain(&mut self, now: Instant, remaining: f32) -> (f32, bool) {
        let left = if self.minutes < 0 {
            remaining.max(0.)
        } else if let Some(end) = self.deadline {
            end.saturating_duration_since(now).as_secs_f32()
        } else {
            return (1., false);
        };
        self.left = left.ceil() as u32;
        (
            if self.fade > 0. { (left / self.fade).min(1.) } else { 1. },
            self.deadline.is_some_and(|end| now >= end),
        )
    }
}
impl Engine {
    pub(super) fn sleep_tick(&mut self) -> bool {
        if self.modes.minutes == 0 {
            return false;
        }
        let remaining = self.sh().duration - self.pos();
        let (gain, expired) = self.modes.gain(Instant::now(), remaining);
        self.sleep_gain.store(gain.to_bits(), Ordering::Relaxed);
        if expired {
            self.sleep_stop(false);
        }
        expired
    }
    pub(super) fn sleep_stop(&mut self, end: bool) {
        self.pause();
        if end {
            self.held_pos = Some(0.);
            self.capture_time();
            self.begin_run();
        }
        self.modes.timer(0, 0, Instant::now());
        self.modes.notify("Таймер сна сработал");
        self.sleep_gain.store(1f32.to_bits(), Ordering::Relaxed);
        self.publish_status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minute_timer_survives_track_change_and_end_timer_resets() {
        let mut m = Modes::default();
        let now = Instant::now();
        m.timer(15, 30, now);
        m.reset_track();
        assert!(!m.blocks_next());
        assert_eq!(m.gain(now + Duration::from_secs(885), 9.), (0.5, false));
        assert!(m.gain(now + Duration::from_secs(900), 9.).1);
        m.timer(-1, 15, now);
        assert!(m.blocks_next());
        assert_eq!(m.gain(now + Duration::from_secs(999), 7.5), (0.5, false));
        m.reset_track();
        assert_eq!(m.minutes, 0);
        assert!(!m.blocks_next());
    }
}
