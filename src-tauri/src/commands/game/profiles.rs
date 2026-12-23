use std::sync::Arc;

use crate::{LauncherPaths, auth, core};

#[tauri::command]
pub async fn list_profiles(
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Vec<core::profile::Profile>, String> {
    Ok(core::profile::list_profiles(&paths.root()).await)
}

#[tauri::command]
pub async fn create_profile(
    name: String,
    mc_version: String,
    loader: String,
    loader_version: Option<String>,
    template_preview: Option<core::mods::template::Application>,
    main_client: Option<bool>,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::profile::Profile, String> {
    let mut profile = core::profile::Profile::new(name, mc_version, loader, loader_version);
    let _creation = if main_client == Some(true) {
        let guard = core::main_client::CREATION.lock().await;
        if profile.loader != "fabric" {
            return Err("invalid_main_loader".into());
        }
        let revision = template_preview
            .as_ref()
            .ok_or("main_template_required")?
            .revision
            .clone();
        core::main_client::designate(&mut profile, revision);
        Some(guard)
    } else {
        None
    };
    let intent = core::mods::template::creation_intent(
        &paths,
        &profile.id,
        &profile.mc_version,
        &profile.loader,
        template_preview,
    )
    .await?;
    if _creation.is_some() {
        let revision = profile
            .main_revision
            .as_deref()
            .ok_or("main_template_required")?;
        profile.main_revision = Some(core::mods::template::client_revision(revision, &intent)?);
        core::main_client::inherit(&paths, &mut profile).await?;
    }
    core::profile_creation::create(&paths, profile, intent).await
}

#[tauri::command]
pub async fn update_profile(
    id: String,
    name: Option<String>,
    memory_mb: Option<u32>,
    window_w: Option<u32>,
    window_h: Option<u32>,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::profile::Profile, String> {
    core::profile::update_profile(&paths.root(), &id, name, memory_mb, window_w, window_h).await
}

#[tauri::command]
pub async fn delete_profile(
    id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<(), String> {
    core::profile::delete_profile(&paths.root(), &id).await
}

#[tauri::command]
pub async fn restore_retired_profile(
    id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::profile::Profile, String> {
    core::profile_lifecycle::restore(&paths, &id).await
}

#[tauri::command]
pub async fn switch_account(uuid: String) -> Result<(), String> {
    auth::session::switch_account(uuid).await
}

#[tauri::command]
pub async fn delete_account_auth_cmd(uuid: String) -> Result<(), String> {
    auth::session::delete_account(uuid).await
}
