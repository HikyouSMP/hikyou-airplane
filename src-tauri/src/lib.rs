use crate::core::paths::LauncherPaths;

mod auth;
mod commands;
mod core;
pub use core::hosted_server::fabric_plan::stage_mods as stage_fabric_mods;
pub use core::hosted_server::register_copy;
mod desktop;
mod http;
mod logger;
use desktop::{lifecycle, startup};

include!("../app_commands.rs");

macro_rules! command_handler {
    ($($module:ident::$command:ident [$($role:ident),*]),* $(,)?) => {
        tauri::generate_handler![$(commands::$module::$command),*]
    };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> Result<(), String> {
    use tauri::Manager;
    let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool =
        application_commands!(command_handler);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            desktop::window::show(app)
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(lifecycle::setup)
        .on_window_event(|window, event| {
            auth::on_window_event(window, event);
            desktop::window::hide_on_close(window, event);
        })
        .invoke_handler(move |invoke| {
            let ready = invoke
                .message
                .webview_ref()
                .app_handle()
                .try_state::<std::sync::Arc<startup::Gate>>()
                .ok_or_else(|| "startup is not complete".to_string())
                .and_then(|gate| gate.require_ready());
            if let Err(error) = ready {
                invoke.resolver.reject(error);
                return true;
            }
            handler(invoke)
        })
        .build(tauri::generate_context!())
        .map_err(|error| logger::redact(format!("Application framework startup failed: {error}")))?
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Hosted servers are separate Java processes; ask them to save and stop.
                let app = app.clone();
                tauri::async_runtime::block_on(core::hosted_server::runtime::stop_all(
                    &app,
                    std::time::Duration::from_secs(20),
                ));
            }
        });
    Ok(())
}
