//! Яндекс Музыка RS — неофициальный клиент Яндекс Музыки. Точка входа: один экземпляр
//! на пользователя, выбор рендерера, запуск окна.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gui;
mod i18n;
mod platform;
mod sprites;
mod vibe;
mod yandex_id;

/// С `panic = "abort"` и без консоли паника закрывает приложение без следа. Пишем в log.txt
/// поток, сообщение и место: стек в сборке со `strip` — одни адреса.
fn log_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        yamusic_core::config::log(format!("паника в потоке «{}»: {}", thread.name().unwrap_or("без имени"), info.to_string().replace('\n', " ")));
        default(info);
    }));
}

fn main() -> Result<(), slint::PlatformError> {
    // Диагностический запуск без общего профиля, мьютекса и автозапуска.
    let isolated = std::env::args().any(|a| a == "--isolated");
    if isolated {
        let path = std::env::temp_dir().join(format!("LUMA-check-{}", std::process::id()));
        if std::fs::create_dir(&path).is_err() { return Ok(()); }
        yamusic_core::config::init(path.clone(), path, yamusic_core::config::Secrets::noop());
    } else {
        platform::init_config();
    }
    log_panics();
    platform::init_process();
    // После обновления старая версия ещё закрывается: ждём её до 15 секунд.
    let after_update = std::env::args().any(|a| a == platform::update::AFTER_UPDATE);
    let mut claimed = isolated || platform::sys::claim_instance();
    for _ in 0..60 {
        if claimed || !after_update {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        claimed = platform::sys::claim_instance();
    }
    if !claimed {
        // Второй запуск просто показывает уже открытое окно.
        platform::sys::wake_existing();
        return Ok(());
    }
    // Slint выбирает поверхность один раз до создания окна. У Skia есть программный
    // резерв при ошибке инициализации GPU. В лёгком режиме экономим память драйвера.
    let cfg = yamusic_core::config::Config::load();
    let software = cfg.mode == "lite" || std::env::args().any(|a| a == "--software");
    let renderer = if software { "skia-software" } else { "skia" };
    slint::BackendSelector::new().backend_name("winit".into()).renderer_name(renderer.into()).select()?;
    // По app_id (Wayland) и WM_CLASS (X11) окружение находит .desktop и значок.
    #[cfg(target_os = "linux")]
    slint::set_xdg_app_id("yamusic-rs")?;
    if !isolated {
        if after_update { platform::update::cleanup(); }
        platform::sys::refresh_autostart();
    }
    let start_hidden = std::env::args().any(|a| a == "--tray");
    gui::run(start_hidden, cfg)
}
