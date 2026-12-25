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
    [r, g, b, a as i32, h.rem_euclid(360), 100 * d / m.max(1), 100 * m / 255]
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
    t.set_recent(model(l.recent.iter().map(|v| SharedString::from(hex(*v)))));
    t.set_wallpaper(s.photo.clone().into());
    t.set_slot(slot as i32);
    let v = s.colors[slot].unwrap_or_else(|| {
        [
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
        ][slot]
            .as_argb_encoded()
    });
    t.set_hex(hex(v).into());
    let c = channels(v);
    t.set_channels(model(c));
    c
}
fn photo(ui: &AppWindow, s: &Style) {
    let weak = ui.as_weak();
    let file = s.photo.clone();
    let blur = s.levels[13];
    let t = ui.global::<Theme>();
    if file.is_empty() {
        t.set_photo(Default::default());
        return;
    }
    t.set_status("Загрузка изображения…".into());
    std::thread::spawn(move || {
        let img = (|| {
            let mut rdr = image::ImageReader::open(&file).ok()?.with_guessed_format().ok()?;
            let mut limits = image::Limits::default();
            limits.max_alloc = Some(128 << 20);
            rdr.limits(limits);
            let img = rdr.decode().ok()?.thumbnail(1600, 1000);
            Some(if blur > 0 { img.blur(blur as f32) } else { img }.to_rgba8())
        })();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let t = ui.global::<Theme>();
            if t.get_wallpaper() != file || slint::Model::row_data(&t.get_levels(), 13) != Some(blur) {
                return;
            }
            if let Some(img) = img {
                t.set_status("Фон загружен".into());
                t.set_photo(slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
                    img.as_raw(),
                    img.width(),
                    img.height(),
                )))
            } else {
                t.set_status("Не удалось прочитать изображение".into())
            }
        });
    });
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
    photo(ui, &l.current);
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
                if persist(&l).is_err() {
                    t.set_status("Не удалось сохранить настройки".into());
                    return;
                }
                t.set_editing(false);
                app.invoke_account_action(
                    format!("theme:{}", ["light", "dark", "system"][l.current.mode as usize]).into(),
                );
            }
            "preset" => l.current = Style::preset(n),
            "reset" => l.current = Style::default(),
            "mode" if idx < 3 => l.current.mode = n,
            "slot" if idx < 11 => slot = idx,
            "clear" => l.current.colors[slot] = None,
            "hex" => {
                if let Some(p) = parse(v) {
                    l.current.colors[slot] = Some(p)
                } else {
                    msg = "Введите #RRGGBB или #RRGGBBAA"
                }
            }
            "channel" if idx < 7 => {
                ch[idx] = v
                    .parse::<i32>()
                    .unwrap_or(0)
                    .clamp(0, [255, 255, 255, 255, 359, 100, 100][idx]);
                let p = color(ch, idx >= 4);
                l.current.colors[slot] = Some(p);
                let c = channels(p);
                if idx >= 4 {
                    ch[..3].copy_from_slice(&c[..3]);
                } else {
                    ch = c
                }
                keep = true;
            }
            "remember" => {
                if let Some(p) = parse(&t.get_hex()) {
                    l.recent.retain(|x| *x != p);
                    l.recent.insert(0, p);
                    l.recent.truncate(8);
                }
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
            "export" if v.ends_with(".json") => {
                msg = if export_style(v, &l.current).is_ok() {
                    "Тема экспортирована"
                } else {
                    "Укажите новый доступный файл .json"
                }
            }
            "export" => msg = "Укажите путь с расширением .json",
            "import" => {
                if let Some(s) = read_style(v) {
                    l.current = s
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
        if cmd == "photo" || before != (l.current.photo.clone(), l.current.levels[13]) {
            let w = ui.as_weak();
            let s = l.current.clone();
            timer.start(
                slint::TimerMode::SingleShot,
                std::time::Duration::from_millis(180),
                move || {
                    if let Some(u) = w.upgrade() {
                        photo(&u, &s)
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
    fn rejects_invalid() {
        let mut s = Style::default();
        s.levels[10] = 0;
        assert!(!s.valid());
        s = Style::default();
        s.version = 2;
        assert!(!s.valid());
    }
}
