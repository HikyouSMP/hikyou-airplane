use tauri::{AppHandle, Manager};

pub fn fit_initial_size(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    if let Some(monitor) = window.current_monitor()? {
        let area = monitor
            .work_area()
            .size
            .to_logical::<f64>(monitor.scale_factor());
        let preferred = window
            .inner_size()?
            .to_logical::<f64>(window.scale_factor()?);
        let fit = |value: f64, limit: f64| value.min((limit / 8.).floor() * 8.);
        window.set_size(tauri::LogicalSize::new(
            fit(preferred.width, area.width - 64.).max(640.),
            fit(preferred.height, area.height - 96.).max(480.),
        ))?;
        window.center()?;
    }
    Ok(())
}

/// Main window is an ordinary window that stays in the tray when closed.
/// Shows, restores and focuses it (tray click, "Show", startup).
pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        log::warn!("[window] Show requested but main window was not found");
        return;
    };
    #[cfg(target_os = "macos")]
    activate_app_macos();
    if let Err(e) = window.unminimize() {
        log::warn!("[window] Failed to restore main window: {}", e);
    }
    if let Err(e) = window.show() {
        log::warn!("[window] Failed to show main window: {}", e);
    }
    if let Err(e) = window.set_focus() {
        log::warn!("[window] Failed to focus main window: {}", e);
    }
}

/// Closing the main window keeps the launcher in the tray (hosted servers keep running).
pub fn hide_on_close(window: &tauri::Window, event: &tauri::WindowEvent) {
    if window.label() != "main" {
        return;
    }
    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        if let Err(e) = window.hide() {
            log::warn!("[window] Failed to hide main window on close: {}", e);
        }
    }
}

#[cfg(target_os = "macos")]
pub fn activate_app_macos() {
    use std::os::raw::{c_char, c_void};

    #[link(name = "objc", kind = "dylib")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend(obj: *mut c_void, sel: *const c_void) -> *mut c_void;
    }

    unsafe {
        let cls = objc_getClass(c"NSApplication".as_ptr());
        let sel_shared = sel_registerName(c"sharedApplication".as_ptr());
        let ns_app = objc_msgSend(cls, sel_shared);
        let sel_activate = sel_registerName(c"activateIgnoringOtherApps:".as_ptr());
        type MsgSendBool = unsafe extern "C" fn(*mut c_void, *const c_void, u8) -> *mut c_void;
        let send: MsgSendBool = std::mem::transmute(
            objc_msgSend as unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void,
        );
        send(ns_app, sel_activate, 1u8);
    }
}

#[cfg(target_os = "windows")]
pub fn configure_windows_log_window(window: &tauri::WebviewWindow) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DWMSBT_MAINWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DwmSetWindowAttribute,
    };

    let tauri_hwnd = window
        .hwnd()
        .map_err(|e| format!("failed to get Log Inspector HWND: {}", e))?;
    let hwnd = HWND(tauri_hwnd.0);

    let dark_mode: u32 = 1;
    let backdrop = DWMSBT_MAINWINDOW;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        )
        .map_err(|e| format!("failed to set Log Inspector dark Mica mode: {}", e))?;

        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop as *const _ as *const c_void,
            std::mem::size_of_val(&backdrop) as u32,
        )
        .map_err(|e| format!("failed to set Log Inspector Mica backdrop: {}", e))?;
    }

    log::info!("Log Inspector Windows Mica backdrop configured");
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn configure_windows_log_window(_: &tauri::WebviewWindow) -> Result<(), String> {
    Ok(())
}
