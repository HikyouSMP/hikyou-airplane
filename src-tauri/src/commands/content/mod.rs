pub mod history;
pub mod lifecycle;
pub mod mods;
pub mod templates;

fn notify_requests(app: &tauri::AppHandle, profile_id: &str) {
    notify_mod_change(app, "mods://requests-changed", profile_id);
}

fn notify_decisions(app: &tauri::AppHandle, profile_id: &str) {
    notify_mod_change(app, "mods://decisions-changed", profile_id);
    notify_requests(app, profile_id);
}

fn notify_mod_change(app: &tauri::AppHandle, event: &str, profile_id: &str) {
    use tauri::Emitter;
    if app
        .emit(event, serde_json::json!({ "profileId": profile_id }))
        .is_err()
    {
        log::warn!("[mods] Could not deliver {event}; reload the Mod list to refresh");
    }
}
