//! Cold starts and tray reactivation share one pending preview, never an auto-launch.
use crate::core::invite;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tauri_plugin_deep_link::DeepLinkExt;

static PENDING: Mutex<Option<String>> = Mutex::new(None);

pub fn take() -> Result<Option<String>, String> {
    Ok(PENDING
        .lock()
        .map_err(|_| "invite_queue_unavailable")?
        .take())
}

fn deliver(app: &AppHandle, url: &str) {
    let Ok(link) = invite::from_protocol(url) else {
        return;
    };
    if let Ok(mut pending) = PENDING.lock() {
        *pending = Some(link.url);
    } else {
        log::error!("Invitation queue unavailable");
        return;
    }
    super::window::show(app);
    if app.emit_to("main", "airplane://invitation", ()).is_err() {
        log::warn!("Invitation retained for next view mount");
    }
}

pub fn install(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.clone();
    app.deep_link().on_open_url(move |event| {
        if let [url] = event.urls().as_slice() {
            deliver(&handle, url.as_str())
        }
    });
    if let Some(urls) = app.deep_link().get_current()?
        && let [url] = urls.as_slice()
    {
        deliver(app, url.as_str())
    }
    Ok(())
}
