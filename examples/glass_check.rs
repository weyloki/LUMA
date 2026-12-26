//! Visual regression harness. Uses the production window and an isolated configuration.
slint::include_modules!();
#[path = "../src/gui/glass.rs"]
mod glass;
#[path = "../src/gui/icons.rs"]
mod icons;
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
    let dir = std::path::PathBuf::from("target/glass-qa");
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
    app.set_smooth(false);
    app.set_page(Page::Trends);
    app.set_landing_title("Для вас и Тренды".into());
    glass::bind(&ui, || true);
    ui.show()?;
    let weak = ui.as_weak();
    let timer = Timer::default();
    let i = std::cell::Cell::new(0usize);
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
                a.set_sleep_minutes(30);
                a.set_sleep_left("29:45".into());
                a.set_visualizer(true);
                a.set_has_track(true);
                a.set_title("LUMA".into());
                a.set_duration(185.);
                a.set_position(75.);
                a.set_cover(t.get_photo());
                a.set_cover_big(t.get_photo());
                a.set_spectrum(slint::ModelRc::from(std::rc::Rc::new(slint::VecModel::from(
                    (0..20).map(|i| 0.1 + ((i * 13 + 7) % 17) as f32 / 20.).collect::<Vec<_>>(),
                ))));
                a.set_page(Page::Settings);
            }
            10 => {
                save("settings");
                a.set_classic(true);
            }
            11 => {
                save("settings-classic");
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
                slint::quit_event_loop().unwrap();
            }
            _ => {}
        }
    });
    slint::run_event_loop()
}
