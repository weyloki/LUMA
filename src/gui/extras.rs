//! Таймер сна, спектр с выхода микшера и очистка временных данных.
use super::{with_ctx, App, Cmd, Ctx};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::path::Path;
use std::rc::Rc;
#[cfg(test)]
use std::time::{Duration, Instant};
use yamusic_core::audio::output::{SPECTRUM_LEN, TAP};

const BARS: usize = 20;
#[derive(Default)]
pub(super) struct Spectrum {
    motion: super::live::Motion,
    writes: u32,
    levels: [f32; BARS],
    model: Option<Rc<VecModel<f32>>>,
}

pub(super) fn bind(app: &App) {
    app.on_fade_timer(|seconds|with_ctx(|c|c.player.send(Cmd::Fade(seconds))));
    app.on_sleep_timer(|minutes|with_ctx(|c|{
        let fade=c.ui().global::<App>().get_sleep_fade();
        c.player.send(Cmd::Sleep(minutes,fade));
    }));
}

// Алгоритм Гёрцеля с окном Ханна. Вычисляется вне аудиопотока, 20 частот на логарифмической шкале.
fn analyze(samples: &[f32; SPECTRUM_LEN], rate: u32) -> [f32; BARS] {
    use std::f32::consts::TAU;
    static WINDOW: std::sync::LazyLock<[f32; SPECTRUM_LEN]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f32 / SPECTRUM_LEN as f32).cos())
    });
    let rate = rate.max(8000) as f32;
    let input: [f32; SPECTRUM_LEN] = std::array::from_fn(|i| samples[i] * WINDOW[i]);
    let high = (rate * 0.45).min(16_000.);
    std::array::from_fn(|i| {
        let hz = 60. * (high / 60.).powf(i as f32 / (BARS - 1) as f32);
        let coeff = 2. * (TAU * hz / rate).cos();
        let (mut prev, mut older) = (0., 0.);
        for &sample in &input {
            let next = sample + coeff * prev - older;
            older = prev;
            prev = next;
        }
        let power = (prev * prev + older * older - coeff * prev * older).max(0.);
        let db = 20. * (power.sqrt() * 4. / SPECTRUM_LEN as f32).max(1e-6).log10();
        ((db + 66.) / 60.).clamp(0., 1.)
    })
}

#[cfg(test)]
fn remaining(until: Instant, now: Instant) -> String {
    let seconds = until.saturating_duration_since(now).as_millis().div_ceil(1000);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl Ctx {
    pub(super) fn draw_spectrum(&self, app: &App, awake: bool) {
        let ui=self.ui();let theme=ui.global::<super::Theme>();
        let vinyl = app.get_fullscreen() && app.get_vinyl();
        let bars = app.get_spectrum_visible();
        let active = awake && !app.get_mini() && !app.get_logged_out()
            && (bars || vinyl || theme.get_live_animated())
            && app.get_motion() && app.get_playing();
        TAP.listen_spectrum(active);
        let mut st = self.st.borrow_mut();
        let view = &mut st.playback.spectrum;
        view.motion.tick(app, &theme, awake, &view.levels);
        if (!bars || !active) && view.model.take().is_some() {
            app.set_spectrum(ModelRc::default());
        }
        if !active {
            view.levels.fill(0.);
            return;
        }
        let (writes, samples, rate) = TAP.spectrum();
        let levels = if view.writes != writes { analyze(&samples, rate) } else { [0.; BARS] };
        view.writes = writes;
        if !bars {
            view.levels = levels;
            return;
        }
        let model = view.model.get_or_insert_with(|| {
            let model = Rc::new(VecModel::from(vec![0.; BARS]));
            app.set_spectrum(ModelRc::from(model.clone()));
            model
        });
        for (i, (level, target)) in view.levels.iter_mut().zip(levels).enumerate() {
            let next = target.max(*level * 0.79);
            *level = if next < 0.005 { 0. } else { next };
            // При тишине не помечаем неизменившиеся строки на перерисовку.
            if model.row_data(i) != Some(*level) {
                model.set_row_data(i, *level);
            }
        }
    }

    pub(super) fn sync_modes(self:&Rc<Self>,app:&App,s:&yamusic_core::player::Shared) {
        app.set_sleep_minutes(s.sleep.0);
        let left=s.sleep.1;
        if app.get_sleep_seconds()!=left as i32 || (s.sleep.0!=0)==app.get_sleep_left().is_empty(){
            app.set_sleep_seconds(left as i32);
            app.set_sleep_left(if s.sleep.0==0{Default::default()}else{format!("{}:{:02}",left/60,left%60).into()});
        }
        let notice=s.mode_notice;
        if self.st.borrow().playback.mode_notice!=notice.0{
            self.st.borrow_mut().playback.mode_notice=notice.0;
            if !notice.1.is_empty(){self.toast(crate::i18n::tr(notice.1));}
        }
    }

    pub(super) fn clear_cache(self: &Rc<Self>) {
        if self.ui().global::<App>().get_cache_busy() { return; }
        self.ui().global::<App>().set_cache_busy(true);
        self.images.clear();
        std::thread::spawn(|| {
            let (bytes, errors) = clear_assets(&yamusic_core::config::cache_dir().join("assets"));
            let _ = slint::invoke_from_event_loop(move || with_ctx(|c| {
                c.ui().global::<App>().set_cache_busy(false);
                crate::platform::sys::release_memory();
                let mut msg = format!("Обложки выгружены. На диске освобождено {:.1} МБ", bytes as f64 / 1_048_576.);
                if errors > 0 { msg.push_str(". Часть файлов недоступна"); }
                c.toast(msg);
            }));
        });
    }
}

// На Windows конфигурация и кэш лежат рядом. Удаляем только известные файлы без перехода по ссылкам.
fn real_dir(path: &Path) -> bool {
    let Ok(meta) = path.symlink_metadata() else { return false };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return false; }
    }
    meta.is_dir()
}

fn clear_assets(dir: &Path) -> (u64, usize) {
    let mut bytes = 0;
    let mut errors = 0;
    if !real_dir(dir) { return (0, usize::from(dir.exists())); }
    let fonts = yamusic_core::data::assets::FONTS.iter().map(|name| ("fonts", format!("{name}.woff")));
    let icons = crate::yandex_id::names().map(|name| ("id", format!("{name}.svg")));
    for (sub, name) in fonts.chain(icons).chain([("icons", "sprite.svg".into())]) {
        let folder = dir.join(sub);
        if !real_dir(&folder) { continue; }
        let file = folder.join(name);
        match file.symlink_metadata() {
            Ok(meta) if meta.is_file() => {
                if std::fs::remove_file(file).is_ok() { bytes += meta.len(); } else { errors += 1; }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => errors += 1,
        }
    }
    (bytes, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectrum_distinguishes_bass_from_treble_and_silence() {
        let peak = |hz: f32| {
            let x = std::array::from_fn(|i| (i as f32 * hz * std::f32::consts::TAU / 48000.).sin() * 0.2);
            analyze(&x, 48000).into_iter().enumerate().max_by(|a,b| a.1.total_cmp(&b.1)).unwrap().0
        };
        assert_eq!(analyze(&[0.; SPECTRUM_LEN], 48000), [0.; BARS]);
        assert!(peak(85.) < 4);
        assert!(peak(16000.) > 16);
    }

    #[test]
    fn countdown_rounds_up_and_stops_at_zero() {
        let now = Instant::now();
        assert_eq!(remaining(now + Duration::from_millis(59_900), now), "1:00");
        assert_eq!(remaining(now, now + Duration::from_secs(2)), "0:00");
    }

    #[test]
    fn cleanup_preserves_unrelated_files() {
        let dir = std::env::temp_dir().join(format!("luma-assets-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let icons = dir.join("icons");
        std::fs::create_dir(&icons).unwrap();
        std::fs::write(icons.join("sprite.svg"), b"icon").unwrap();
        let other = icons.join("personal.svg");
        std::fs::write(&other, b"keep").unwrap();
        assert_eq!(clear_assets(&dir), (4, 0));
        assert_eq!(std::fs::read(&other).unwrap(), b"keep");
        std::fs::remove_file(other).unwrap();
        std::fs::remove_dir(icons).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
