//! Visual regression harness. Uses the production window and an isolated configuration.
slint::include_modules!();
#[path = "../src/gui/glass.rs"]
mod glass;
#[path = "../src/gui/icons.rs"]
mod icons;
#[path = "../src/gui/live.rs"]
mod live;
#[path = "../src/sprites.rs"]
mod sprites;
use slint::{ComponentHandle, Timer, TimerMode};
use yamusic_core::{config, data::assets::Source};

fn click(ui: &AppWindow, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    ui.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window().dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn main() -> Result<(), slint::PlatformError> {
    let dir = std::path::PathBuf::from("target/glass-qa-130");
    std::fs::create_dir_all(&dir).unwrap();
    config::init(dir.clone(), "yamusic-rs".into(), config::Secrets::noop());
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("skia-software".into())
        .select()?;
    let mut assets = Source::web();
    sprites::register_fonts(&mut assets);
    let ui = AppWindow::new()?;
    if let Some(s) = sprites::Sprite::load(&mut assets) {
        icons::set_icons(&ui, &s);
    }
    let app = ui.global::<App>();
    ui.global::<T>().set_lang("ru".into());
    app.set_app_name("LUMA · UI check".into());
    app.on_format_time(|s| {
        let seconds = s as u64;
        format!("{}:{:02}", seconds / 60, seconds % 60).into()
    });
    app.set_smooth(false);
    // Проверяем кнопки без аккаунта, создания плейлистов и записи настроек плеера.
    let actions = ui.as_weak();
    app.on_library_action(move |name, index| {
        let u = actions.unwrap();
        let a = u.global::<App>();
        match name.as_str() {
            "stats" => a.set_library_panel(1),
            "mix" => a.set_library_panel(2),
            "queue" => a.set_library_panel(3),
            "avoid" => a.set_no_repeats(index == 1),
            _ => {}
        }
    });
    app.set_page(Page::Trends);
    app.set_landing_title("Для вас и Тренды".into());
    glass::bind(&ui, || true);
    ui.show()?;
    let weak = ui.as_weak();
    let timer = Timer::default();
    let i = std::cell::Cell::new(0usize);
    let mut motion = live::Motion::default();
    let mut paused_frame = slint::Image::default();
    timer.start(TimerMode::Repeated, std::time::Duration::from_millis(670), move || {
        let u = weak.unwrap();
        let t = u.global::<Theme>();
        let a = u.global::<App>();
        let n = i.get();
        i.set(n + 1);
        let save = |name: &str| {
            let p = u.window().take_snapshot().unwrap();
            image::save_buffer(
                dir.join(format!("{name}.png")),
                p.as_bytes(),
                p.width(),
                p.height(),
                image::ColorType::Rgba8,
            )
            .unwrap();
        };
        match n {
            0 => {
                t.invoke_action("open".into(), "".into(), 0);
                t.invoke_action("preset".into(), "".into(), 0);
                t.set_base_dark(false);
                t.set_editing(false);
                t.invoke_action("photo".into(), "docs/logo.png".into(), 0);
                u.window().set_size(slint::LogicalSize::new(960., 640.));
            }
            1 => {
                assert!(t.get_photo().size().width > 0);
                save("pearl");
                t.set_editing(true);
                t.invoke_action("preset".into(), "".into(), 1);
            }
            2 => {
                save("editor");
                click(&u, 695., 98.);
                t.invoke_action("photo".into(), "docs/live.gif".into(), 0);
            }
            3 => {
                assert!(t.get_frame_ms() > 0 && !t.get_photo_loading());
                paused_frame = t.get_photo();
                save("background");
            }
            4 => {
                assert_eq!(t.get_photo(), paused_frame);
                a.set_smooth(true);
            }
            5 => {
                assert_ne!(t.get_photo(), paused_frame);
                save("animated");
                click(&u, 789., 98.);
            }
            6 => {
                save("colors");
                t.invoke_action("slot".into(), "".into(), 0);
                t.invoke_action("hex".into(), "#FFFFFF80".into(), 0);
                click(&u, 725., 308.);
                let sample = t.get_sample();
                assert!(sample.red() > 245 && sample.green() < 100 && sample.blue() < 100);
                assert_eq!(sample.alpha(), 128);
                t.invoke_action("remember".into(), "".into(), 0);
                click(&u, 849., 145.);
            }
            7 => {
                save("color-slots");
                click(&u, 882., 98.);
                t.invoke_action("photo".into(), "docs/logo.png".into(), 0);
            }
            8 => {
                save("effects");
                a.set_smooth(false);
                assert_eq!(t.get_frame_ms(), 0);
                assert!(!t.get_photo_loading() && !t.get_photo_error());
                t.invoke_action("hex".into(), "#AB91FA".into(), 0);
                assert_eq!(t.get_hex().as_str(), "#AB91FAFF");
                t.invoke_action("save".into(), "QA".into(), 0);
                t.invoke_action("apply".into(), "".into(), 0);
                t.set_base_dark(true);
                a.set_page(Page::Wave);
            }
            9 => {
                assert!(!t.get_editing());
                save("wave");
                click(&u, 846., 545.);
                assert!(a.get_no_repeats());
                a.set_sleep_minutes(30);
                a.set_sleep_left("29:45".into());
                a.set_visualizer(true);
                a.set_has_track(true);
                assert!(!a.get_spectrum_visible());
                a.set_title("LUMA".into());
                a.set_duration(185.);
                a.set_position(75.);
                a.set_cover(t.get_photo());
                a.set_cover_big(t.get_photo());
                a.set_spectrum(slint::ModelRc::from(std::rc::Rc::new(slint::VecModel::from(
                    (0..20).map(|i| 0.1 + ((i * 13 + 7) % 17) as f32 / 20.).collect::<Vec<_>>(),
                ))));
                a.set_page(Page::Settings);
                assert!(a.get_spectrum_visible());
            }
            10 => {
                save("settings");
                click(&u, 680., 140.);
                assert!(a.get_global_open());
                a.set_global_open(false);
                click(&u, 350., 140.);
                assert_eq!(a.get_library_panel(), 3);
                a.set_library_panel(0);
                click(&u, 610., 214.);
                assert!(!a.get_no_repeats());
                a.set_classic(true);
                assert!(!a.get_spectrum_visible());
            }
            11 => {
                save("settings-classic");
                click(&u, 740., 245.);
                assert!(a.get_global_open());
                a.set_global_open(false);
                click(&u, 380., 245.);
                assert_eq!(a.get_library_panel(), 3);
                a.set_library_panel(0);
                a.set_donate_shown(false);
            }
            12 => {
                save("settings-classic-hidden");
                a.set_classic(false);
            }
            13 => {
                save("settings-hidden");
                a.set_mini(true);
                u.window().set_size(slint::LogicalSize::new(360., 98.));
            }
            14 => {
                save("mini");
                a.set_mini(false);
                a.set_logged_out(true);
                u.window().set_size(slint::LogicalSize::new(1050., 700.));
            }
            15 => {
                save("login");
                a.set_logged_out(false);
                a.set_fullscreen(true);
                assert!(a.get_spectrum_visible());
            }
            16 => {
                save("fullscreen");
                let reloaded = AppWindow::new().unwrap();
                glass::bind(&reloaded, || true);
                assert!(slint::Model::row_count(&reloaded.global::<Theme>().get_saved()) > 0);
                assert_eq!(reloaded.global::<Theme>().get_wallpaper().as_str(), "docs/logo.png");
                let rt = reloaded.global::<Theme>();
                rt.invoke_action("open".into(), "".into(), 0);
                rt.invoke_action("reset".into(), "".into(), 0);
                rt.invoke_action("cancel".into(), "".into(), 0);
                assert_eq!(rt.get_wallpaper().as_str(), "docs/logo.png");
                t.invoke_action("open".into(), "".into(), 0);
                t.invoke_action("live".into(), "1".into(), 0);
                assert!(t.get_live_on());
                t.set_editing(false);
                a.set_smooth(true);
                a.set_playing(true);
                assert!(a.get_spectrum_visible());
                assert!(t.get_live_animated());
                t.invoke_action("live".into(), "0".into(), 3);
                assert!(!t.get_live_animated());
                t.invoke_action("live".into(), "45".into(), 3);
                t.set_track(slint::Color::from_rgb_u8(30, 170, 151));
                motion.tick(&a, &t, true, &[0.6; 20]);
            }
            17 => {
                motion.tick(&a, &t, true, &[0.3; 20]);
                assert!(t.get_live_frame().size().width > 0);
                save("fullscreen-wave");
                t.set_track(slint::Color::from_rgb_u8(201, 117, 251));
                a.set_classic(true);
                t.invoke_action("live".into(), "2".into(), 0);
                motion.tick(&a, &t, true, &[0.3; 20]);
            }
            18 => {
                assert!(a.get_spectrum_visible());
                save("fullscreen-classic");
                let previous = t.get_live_frame();
                motion.tick(&a, &t, false, &[0.; 20]);
                assert_eq!(t.get_live_frame(), previous);
                a.set_smooth(false);
                motion.tick(&a, &t, true, &[0.; 20]);
                a.set_fullscreen(false);
                a.set_page(Page::Collection);
                a.set_library_panel(1);
                a.set_stat_dates("21.12.2026 — 27.12.2026".into());
                a.set_stat_since("21.12.2026".into());
                a.set_stat_time("1:14:25".into());
                a.set_stat_count(17);
                let ranking = std::rc::Rc::new(slint::VecModel::from(vec![
                    slint::SharedString::from("Первый трек  ·  Аврора   ×5"),
                    slint::SharedString::from("Второй трек  ·  Орбита   ×3"),
                ]));
                a.set_rank_tracks(ranking.clone().into());
                a.set_mix_rows(ranking.into());
                a.set_rank_artists(std::rc::Rc::new(slint::VecModel::from(vec![
                    slint::SharedString::from("Аврора   ×5"),
                    slint::SharedString::from("Орбита   ×3"),
                ])).into());
                a.set_activity(std::rc::Rc::new(slint::VecModel::from(vec![0.4f32, 0.6, 0.28, 1., 0.78, 0., 0.])).into());
            }
            19 => {
                save("stats");
                a.set_classic(false);
                a.set_library_panel(2);
                t.set_base_dark(false);
                t.invoke_action("live".into(), "3".into(), 0);
                motion.tick(&a, &t, true, &[0.; 20]);
            }
            20 => {
                save("mix-tracks");
                a.set_mix_rows(Default::default());
            }
            21 => {
                save("mix");
                a.set_library_panel(3);
                a.set_copy_title("LUMA".into());
                a.set_copy_has_history(true);
                a.set_copy_count(12);
            }
            22 => {
                save("copy");
                a.set_library_panel(0);
                let labels = ["P", "B", "N", "K", "U", "D", "M"]
                    .map(|key| slint::SharedString::from(format!("Ctrl+Alt+{key}")));
                a.set_global_labels(std::rc::Rc::new(slint::VecModel::from(labels.to_vec())).into());
                a.set_global_open(true);
            }
            23 => {
                save("global");
                a.set_global_open(false);
                t.invoke_action("cancel".into(), "".into(), 0);
                assert!(!t.get_live_on());
                assert_eq!(t.get_wallpaper().as_str(), "docs/logo.png");
                a.set_fullscreen(true);
                a.set_smooth(false);
                a.set_fs_mode(1);
                u.window().set_size(slint::LogicalSize::new(960., 640.));
            }
            24 => {
                save("fullscreen-queue");
                a.set_fs_mode(2);
                a.set_lyrics_scrolled(true);
                a.set_lyrics(std::rc::Rc::new(slint::VecModel::from(vec![LyricLine {
                    text: "Текст песни".into(), time: 0.,
                }])).into());
            }
            25 => {
                save("fullscreen-lyrics");
                a.set_fs_mode(0);
                t.set_base_dark(true);
                t.set_track(slint::Color::from_rgb_u8(90, 191, 149));
                u.window().set_size(slint::LogicalSize::new(1300., 896.));
            }
            26 => {
                save("fullscreen-large");
                a.set_fullscreen(false);
                a.set_page(Page::Collection);
                u.window().set_size(slint::LogicalSize::new(960., 640.));
            }
            27 => {
                save("collection");
                click(&u, 100., 338.);
                assert_eq!(a.get_library_panel(), 1);
                a.set_library_panel(0);
                click(&u, 100., 376.);
                assert_eq!(a.get_library_panel(), 2);
                a.set_library_panel(0);
                a.set_classic(true);
            }
            28 => {
                save("collection-classic");
                click(&u, 100., 400.);
                assert_eq!(a.get_library_panel(), 1);
                a.set_library_panel(0);
                click(&u, 100., 440.);
                assert_eq!(a.get_library_panel(), 2);
                a.set_library_panel(0);
                a.set_page(Page::Wave);
            }
            29 => {
                save("radio-classic");
                click(&u, 810., 168.);
                assert!(a.get_no_repeats());
                slint::quit_event_loop().unwrap();
            }
            _ => {}
        }
    });
    slint::run_event_loop()
}
