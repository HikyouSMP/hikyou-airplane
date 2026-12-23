//! Application setup and tray lifecycle wiring.

use std::sync::Arc;

use tauri::{
    Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

use super::{startup, window};
use crate::core::paths::LauncherPaths;
use crate::{core, logger};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let gate = Arc::new(startup::Gate::default());
    if !app.manage(gate.clone()) {
        return Err("startup gate already exists".into());
    }
    let result = configure(app).map_err(|error| logger::redact(format!("Startup failed: {error}")));
    gate.complete(result.clone())?;
    if let Err(message) = result {
        eprintln!("{message}");
        log::error!("{message}");
        let handle = app.handle().clone();
        app.dialog()
            .message(format!("{message}\n\nHikyou did not complete startup. Do not delete your profiles to repair this error.\nReport this diagnostic at https://github.com/HikyouSMP/hikyou-airplane/issues"))
            .title("Hikyou Airplane")
            .kind(MessageDialogKind::Error)
            .show(move |_| handle.exit(1));
    }
    Ok(())
}

fn configure(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_root = dirs::data_dir()
        .ok_or("startup.data_directory: could not resolve the data directory")?
        .join("hikyou")
        .join("hikyou-airplane");

    let paths = LauncherPaths::new(data_root);
    paths
        .ensure_dirs()
        .map_err(|e| format!("startup.directories: {e}"))?;

    logger::init(&paths);
    core::cache::init(&paths.cache_db()).map_err(|e| format!("startup.api_cache: {e}"))?;
    core::launcher_state::init(&paths.launcher_state_db())
        .map_err(|e| format!("startup.observed_state: {e}"))?;

    // No background mutation is started until all required startup resources exist.
    setup_tray(app)?;
    tauri::async_runtime::spawn_blocking(|| {
        let _ = crate::auth::crypto::diagnostics();
    });

    tauri::async_runtime::spawn(async {
        if let Some(cache) = core::cache::get()
            && let Err(error) = cache.prune_expired().await
        {
            log::warn!("[cache] Expiry cleanup failed: {error}");
        }
    });

    let paths = Arc::new(paths);
    tauri::async_runtime::spawn(core::java::maintain(paths.clone()));
    tauri::async_runtime::spawn(core::hosted_server::maintain_plugins(paths.clone()));
    tauri::async_runtime::spawn(core::mods::runtime::maintain(
        paths.clone(),
        app.handle().clone(),
    ));
    app.manage(paths);

    super::invitations::install(app.handle())?;
    show_main_window(app);
    configure_log_window(app);

    Ok(())
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

    let mut tray_builder = TrayIconBuilder::new();
    if let Some(icon) = app.default_window_icon() {
        tray_builder = tray_builder.icon(icon.clone());
    } else {
        log::warn!(
            "[tray] Default window icon is unavailable; tray icon will use platform fallback"
        );
    }

    tray_builder
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                window::show(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => window::show(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;

    Ok(())
}

fn show_main_window(app: &tauri::App) {
    if let Some(window) = app.get_webview_window("main")
        && let Err(error) = window::fit_initial_size(&window)
    {
        log::warn!("[window] Initial sizing failed: {error}");
    }
    window::show(app.handle());
}

fn configure_log_window(app: &tauri::App) {
    if let Some(window) = app.get_webview_window("game-log")
        && let Err(e) = window::configure_windows_log_window(&window)
    {
        log::warn!("[setup] Failed to apply Log Inspector backdrop: {}", e);
    }
}
