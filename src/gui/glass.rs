#[path = "glass/wallpaper.rs"]
mod wallpaper;

use super::{App, AppWindow, Theme};
use serde::{Deserialize, Serialize};
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::PathBuf,
    rc::Rc,
};

const LIMITS: [(i32, i32); 16] = [
    (0, 90),
    (0, 95),
    (0, 95),
    (0, 100),
    (0, 100),
    (0, 6),
    (40, 130),
    (40, 200),
    (0, 1),
    (0, 1),
    (85, 112),
    (0, 1),
    (0, 1),
    (0, 28),
    (0, 90),
    (0, 1),
];
#[derive(Clone, Serialize, Deserialize)]
struct Style {
    version: u8,
    mode: i32,
    colors: [Option<u32>; 11],
    levels: [i32; 16],
    #[serde(default)]
    photo: String,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            version: 1,
            mode: 2,
            colors: [None; 11],
            levels: [54, 43, 19, 25, 28, 2, 100, 100, 1, 1, 100, 0, 0, 6, 12, 1],
            photo: String::new(),
        }
    }
}
impl Style {
    fn set_color(&mut self, slot: usize, value: u32) {
        self.colors[slot] = Some(value);
        if slot == 0 {
            // Выбранный вручную акцент имеет приоритет над цветом обложки.
            self.levels[12] = 0;
        }
    }

    fn valid(&self) -> bool {
        self.version == 1
            && (0..=2).contains(&self.mode)
            && self.photo.len() < 4096
            && self.levels.iter().zip(LIMITS).all(|(&v, (a, b))| (a..=b).contains(&v))
    }
    fn preset(n: i32) -> Self {
        let mut s = Self {
            mode: if matches!(n, 1 | 4 | 5 | 7) { 1 } else { 0 },
            ..Self::default()
        };
        let (accent, base) = match n {
            2 => (0x5396ef, 0xe6f3ff),
            3 => (0xd46799, 0xffedf4),
            4 => (0xc0c5ce, 0x222326),
            5 => (0xc2bbff, 0),
            6 => (0x68738e, 0xffffff),
            7 => {
                s.levels[..3].copy_from_slice(&[84, 76, 48]);
                (0xaeaaff, 0x23263b)
            }
            _ => return s,
        };
        s.colors[0] = Some(0xff000000 | accent);
        s.colors[1] = Some(0xff000000 | base);
        if n == 5 {
            s.colors[2] = Some(0xff000000);
            s.colors[3] = Some(0xff101010);
            s.levels[0] = 90;
        }
        s
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
struct Library {
    current: Style,
    saved: BTreeMap<String, Style>,
    recent: Vec<u32>,
}
fn path() -> PathBuf {
    yamusic_core::config::dir().join("glass-v1.json")
}
fn load(p: PathBuf) -> Option<Library> {
    let data = fs::read(p).ok()?;
    if data.len() > 1_000_000 {
        return None;
    }
    let l: Library = serde_json::from_slice(&data).ok()?;
    (l.current.valid()
        && l.saved.len() <= 100
        && l.saved.iter().all(|(n, s)| n.len() <= 128 && s.valid())
        && l.recent.len() <= 8)
        .then_some(l)
}
fn persist(l: &Library) -> std::io::Result<()> {
    let p = path();
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(l)?)?;
    if load(p.clone()).is_some() {
        fs::copy(&p, p.with_extension("bak"))?;
    }
    fs::rename(tmp, p)
}
fn model<T: Clone + 'static>(it: impl IntoIterator<Item = T>) -> ModelRc<T> {
    Rc::new(VecModel::from(it.into_iter().collect::<Vec<_>>())).into()
}
fn hex(v: u32) -> String {
    format!("#{:08X}", v.rotate_left(8))
}
fn parse(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        6 => Some(0xff000000 | v),
        8 => Some(v.rotate_right(8)),
        _ => None,
    }
}
fn channels(v: u32) -> [i32; 7] {
    let [a, r, g, b] = v.to_be_bytes();
    let (r, g, b) = (r as i32, g as i32, b as i32);
    let m = r.max(g).max(b);
    let d = m - r.min(g).min(b);
    let h = if d == 0 {
        0
    } else if m == r {
        60 * (g - b) / d
    } else if m == g {
        120 + 60 * (b - r) / d
    } else {
        240 + 60 * (r - g) / d
    };
    [r, g, b, a as i32, h.rem_euclid(360), (100 * d + m / 2) / m.max(1), (100 * m + 127) / 255]
}
fn color([r, g, b, a, h, s, v]: [i32; 7], hsv: bool) -> u32 {
    let f = |n: i32| {
        let k = (n as f32 + h as f32 / 60.) % 6.;
        (2.55 * v as f32 * (1. - s as f32 / 100. * k.min(4. - k).clamp(0., 1.))).round() as u8
    };
    u32::from_be_bytes(if hsv {
        [a as u8, f(5), f(3), f(1)]
    } else {
        [a as u8, r as u8, g as u8, b as u8]
    })
}
fn render(t: &Theme, l: &Library, slot: usize) -> [i32; 7] {
    let s = &l.current;
    t.set_levels(model(s.levels));
    t.set_custom(model(s.colors.map(|v| v.is_some())));
    t.set_paints(model(s.colors.map(|v| Color::from_argb_encoded(v.unwrap_or_default()))));
    t.set_saved(model(l.saved.keys().map(|n| SharedString::from(n.as_str()))));
    t.set_recent(model(l.recent.iter().copied().map(Color::from_argb_encoded)));
    t.set_wallpaper(s.photo.clone().into());
    t.set_slot(slot as i32);
    let sample = [
        t.get_accent(),
        t.get_canvas(),
        t.get_side(),
        t.get_deck(),
        t.get_ink(),
        t.get_muted(),
        t.get_glyph(),
        t.get_edge(),
        t.get_active(),
        t.get_progress(),
        t.get_ribbon(),
    ][slot];
    let v = sample.as_argb_encoded();
    t.set_hex(hex(v).into());
    t.set_sample(sample);
    let c = channels(v);
    t.set_channels(model(c));
    c
}
fn wheel() -> slint::Image {
    const SIZE: u32 = 360;
    let mut buffer = slint::SharedPixelBuffer::new(SIZE, SIZE);
    let radius = SIZE as f32 / 2.;
    for (i, rgba) in buffer.make_mut_bytes().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i as u32 % SIZE) as f32 + 0.5 - radius;
        let y = (i as u32 / SIZE) as f32 + 0.5 - radius;
        let distance = x.hypot(y);
        if distance <= radius {
            let hue = y.atan2(x).to_degrees().round() as i32;
            let saturation = (distance * 100. / radius).round() as i32;
            let alpha = ((radius - distance).min(1.) * 255.) as i32;
            let rgb = color([0, 0, 0, alpha, hue.rem_euclid(360), saturation, 100], true);
            *rgba = rgb.rotate_left(8).to_be_bytes();
        }
    }
    slint::Image::from_rgba8(buffer)
}
fn read_style(file: &str) -> Option<Style> {
    let mut data = Vec::new();
    fs::File::open(file).ok()?.take(65537).read_to_end(&mut data).ok()?;
    if data.len() > 65536 {
        return None;
    }
    let mut s: Style = serde_json::from_slice(&data).ok()?;
    // Imported themes never trigger file or network access.
    s.photo.clear();
    s.valid().then_some(s)
}
fn export_style(file: &str, s: &Style) -> std::io::Result<()> {
    let mut copy = s.clone();
    copy.photo.clear();
    let mut out = fs::OpenOptions::new().write(true).create_new(true).open(file)?;
    out.write_all(&serde_json::to_vec_pretty(&copy)?)
}
pub(super) fn bind(ui: &AppWindow, system_light: fn() -> bool) {
    let t = ui.global::<Theme>();
    t.set_can_pick(cfg!(windows));
    let mut l = load(path())
        .or_else(|| load(path().with_extension("bak")))
        .unwrap_or_default();
    let mut original = l.clone();
    let mut slot = 0;
    let mut ch = render(&t, &l, slot);
    wallpaper::load(ui, l.current.photo.clone(), l.current.levels[13]);
    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    let state = std::cell::RefCell::new(move |cmd: SharedString, arg: SharedString, n: i32| {
        let Some(ui) = weak.upgrade() else { return };
        let t = ui.global::<Theme>();
        let app = ui.global::<App>();
        let v = arg.trim();
        let idx = n as usize;
        let before = (l.current.photo.clone(), l.current.levels[13]);
        let mut msg = "";
        let mut keep = false;
        match cmd.as_str() {
            #[cfg(windows)]
            "pick" if !t.get_picking() => {
                let w = ui.as_weak();
                t.set_picking(true);
                slint::Timer::single_shot(std::time::Duration::from_secs(2), move || {
                    let Some(u) = w.upgrade() else { return };
                    let t = u.global::<Theme>();
                    if !t.get_picking() || !t.get_editing() {
                        return;
                    }
                    t.set_picking(false);
                    use windows_sys::Win32::{
                        Graphics::Gdi::{GetDC, GetPixel, ReleaseDC},
                        UI::WindowsAndMessaging::GetCursorPos,
                    };
                    unsafe {
                        let mut p = std::mem::zeroed();
                        if GetCursorPos(&mut p) == 0 {
                            return;
                        }
                        let dc = GetDC(std::ptr::null_mut());
                        if dc.is_null() {
                            return;
                        }
                        let rgb = GetPixel(dc, p.x, p.y);
                        ReleaseDC(std::ptr::null_mut(), dc);
                        if rgb != u32::MAX {
                            t.invoke_action("hex".into(), format!("{:06x}", rgb.swap_bytes() >> 8).into(), 0);
                        }
                    }
                });
                return;
            }
            "open" => {
                if t.get_wheel().size().width == 0 {
                    t.set_wheel(wheel());
                }
                l.current.mode = match app.get_theme_mode().as_str() {
                    "dark" => 1,
                    "light" => 0,
                    _ => 2,
                };
                original = l.clone();
                t.set_editing(true);
            }
            "cancel" => {
                l = original.clone();
                t.set_editing(false);
            }
            "apply" => {
                if t.get_photo_loading() && l.current.photo != original.current.photo {
                    return;
                }
                if t.get_photo_error() && l.current.photo != original.current.photo {
                    t.set_status("Выберите другой фон или уберите его".into());
                    return;
                }
                if persist(&l).is_err() {
                    t.set_status("Не удалось сохранить настройки".into());
                    return;
                }
                t.set_editing(false);
                app.invoke_account_action(
                    format!("theme:{}", ["light", "dark", "system"][l.current.mode as usize]).into(),
                );
            }
            "preset" => {
                let mut preset = Style::preset(n);
                preset.photo = std::mem::take(&mut l.current.photo);
                preset.levels[13..=14].copy_from_slice(&l.current.levels[13..=14]);
                l.current = preset;
            }
            "reset" => l.current = Style::default(),
            "mode" if idx < 3 => l.current.mode = n,
            "slot" if idx < 11 => slot = idx,
            "clear" => l.current.colors[slot] = None,
            "hex" | "recent" => {
                let value = if cmd == "recent" { l.recent.get(idx).copied() } else { parse(v) };
                if let Some(p) = value {
                    l.current.set_color(slot, p);
                } else {
                    msg = "Введите цвет, например #8580FF или #8580FF80"
                }
            }
            "wheel" | "channel" if cmd == "wheel" || idx < 7 => {
                let value = v.parse::<i32>().unwrap_or(0);
                if cmd == "wheel" {
                    ch[4] = n.rem_euclid(360);
                    ch[5] = value.clamp(0, 100);
                } else {
                    ch[idx] = value.clamp(0, [255, 255, 255, 255, 359, 100, 100][idx]);
                }
                let hsv = cmd == "wheel" || idx >= 4;
                let p = color(ch, hsv);
                l.current.set_color(slot, p);
                if hsv {
                    ch[..3].copy_from_slice(&channels(p)[..3]);
                } else if idx < 3 {
                    ch = channels(p);
                }
                keep = true;
            }
            "remember" => {
                let p = t.get_sample().as_argb_encoded();
                l.recent.retain(|x| *x != p);
                l.recent.insert(0, p);
                l.recent.truncate(8);
                keep = true;
            }
            "level" if idx < LIMITS.len() => {
                let (a, b) = LIMITS[idx];
                l.current.levels[idx] = v.parse::<i32>().unwrap_or(a).clamp(a, b);
            }
            "photo" if v.len() < 4096 => l.current.photo = v.trim_matches('"').into(),
            "save" if !v.is_empty() && v.len() <= 128 && (l.saved.len() < 100 || l.saved.contains_key(v)) => {
                l.saved.insert(v.into(), l.current.clone());
                msg = "Тема добавлена. Нажмите «Применить»"
            }
            "save" => msg = "Проверьте имя темы и лимит в 100 тем",
            "load" => {
                if let Some(s) = l.saved.get(v) {
                    l.current = s.clone()
                }
            }
            "delete" => {
                l.saved.remove(v);
            }
            "export" if v.to_ascii_lowercase().ends_with(".json") => {
                msg = if export_style(v, &l.current).is_ok() {
                    "Тема экспортирована"
                } else {
                    "Укажите новый доступный файл .json"
                }
            }
            "export" => msg = "Укажите путь с расширением .json",
            "import" => {
                if let Some(mut s) = read_style(v) {
                    s.photo.clone_from(&l.current.photo);
                    l.current = s;
                    msg = "Тема загружена. Нажмите «Применить»"
                } else {
                    msg = "Некорректный файл или версия темы"
                }
            }
            _ => return,
        }
        if !t.get_editing() {
            t.set_picking(false);
        }
        t.set_status(msg.into());
        if l.current.mode == 2 && matches!(cmd.as_str(), "open" | "mode" | "load" | "reset" | "import") {
            t.set_system_dark(!system_light())
        }
        t.set_preview(if t.get_editing() { l.current.mode } else { -1 });
        let c = render(&t, &l, slot);
        if keep {
            t.set_channels(model(ch))
        } else {
            ch = c
        }
        if cmd == "photo" || before.0 != l.current.photo {
            timer.stop();
            wallpaper::load(&ui, l.current.photo.clone(), l.current.levels[13]);
        } else if before.1 != l.current.levels[13] && !l.current.photo.is_empty() {
            let w = ui.as_weak();
            let file = l.current.photo.clone();
            let blur = l.current.levels[13];
            timer.start(
                slint::TimerMode::SingleShot,
                std::time::Duration::from_millis(180),
                move || {
                    if let Some(u) = w.upgrade() {
                        wallpaper::load(&u, file.clone(), blur)
                    }
                },
            );
        }
    });
    t.on_action(move |cmd, arg, n| (state.borrow_mut())(cmd, arg, n));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exchange_round_trips_colors_without_exporting_private_paths() {
        let file = std::env::temp_dir().join(format!("luma-theme-test-{}.json", std::process::id()));
        let path = file.to_str().unwrap();
        let mut style = Style::preset(3);
        style.photo = "private-wallpaper.gif".into();
        export_style(path, &style).unwrap();
        assert!(export_style(path, &Style::default()).is_err());
        assert!(!fs::read_to_string(path).unwrap().contains(&style.photo));
        let imported = read_style(path).unwrap();
        assert_eq!(imported.colors, style.colors);
        assert_eq!(imported.levels, style.levels);
        fs::write(path, serde_json::to_vec(&style).unwrap()).unwrap();
        assert!(read_style(path).unwrap().photo.is_empty());
        fs::write(path, vec![b' '; 65537]).unwrap();
        assert!(read_style(path).is_none());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn palette() {
        for i in 0..8 {
            let s = Style::preset(i);
            assert!(s.valid());
            assert!(serde_json::from_slice::<Style>(&serde_json::to_vec(&s).unwrap())
                .unwrap()
                .valid());
        }
        assert_eq!(parse(&hex(0x80445566)), Some(0x80445566));
        assert_eq!(parse("#xyz"), None);
        assert_eq!(color(channels(0xffff0000), true), 0xffff0000);
    }
    #[test]
    fn wheel_preserves_opacity_and_manual_accent_overrides_cover() {
        assert_eq!(color([0, 0, 0, 128, 120, 100, 100], true), 0x8000ff00);
        assert_eq!(color([0, 0, 0, 128, 240, 0, 100], true), 0x80ffffff);
        let mut s = Style::default();
        s.levels[12] = 1;
        s.set_color(1, 0xff2288aa);
        assert_eq!(s.levels[12], 1);
        s.set_color(0, 0xff2288aa);
        assert_eq!(s.levels[12], 0);
    }

    #[test]
    fn rejects_invalid() {
        let mut s = Style::default();
        s.levels[10] = 0;
        assert!(!s.valid());
        s = Style::default();
        s.version = 2;
        assert!(!s.valid());
    }
}
