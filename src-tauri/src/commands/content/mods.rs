use std::sync::Arc;

use crate::{
    LauncherPaths, core,
    core::mods::sources::{ModSearchQuery, ModSource, ModpackInstallRequest},
};

#[tauri::command]
pub async fn search_modrinth(
    query: String,
    loader: String,
    mc_version: String,
) -> Result<Vec<core::mods::ModSearchResult>, String> {
    core::mods::sources::search_mods(
        ModSource::Modrinth,
        ModSearchQuery {
            query: &query,
            loader: &loader,
            mc_version: &mc_version,
        },
    )
    .await
}

#[tauri::command]
pub async fn install_modrinth_mod(
    profile_id: String,
    project_id: String,
    display_name: Option<String>,
    icon_url: Option<String>,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    core::mods::runtime::request_project(&paths, &profile_id, &project_id, display_name, icon_url)
        .await?;
    super::notify_requests(&app, &profile_id);
    Ok(())
}

#[tauri::command]
pub async fn search_modrinth_modpacks(
    query: String,
    mc_version: String,
) -> Result<Vec<core::mods::ModSearchResult>, String> {
    core::mods::sources::search_modpacks(ModSource::Modrinth, &query, &mc_version).await
}

#[tauri::command]
pub async fn get_modpack_versions(
    project_id: String,
) -> Result<Vec<core::mods::ModpackVersionInfo>, String> {
    core::mods::sources::get_modpack_versions(ModSource::Modrinth, &project_id).await
}

#[tauri::command]
pub async fn install_modpack_as_profile(
    project_id: String,
    mc_version: String,
    version_id: Option<String>,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<serde_json::Value, String> {
    let profile_id = core::main_client::allocate_pack(&paths)?;
    let game_dir = paths.checked_profile_game_dir(&profile_id)?;

    let result = core::mods::sources::install_modpack(
        ModSource::Modrinth,
        ModpackInstallRequest {
            game_dir: &game_dir,
            project_id: &project_id,
            mc_version: &mc_version,
            version_id: version_id.as_deref(),
        },
    )
    .await?;

    let mut profile = core::profile::Profile::new(
        result.profile_name.clone(),
        result.mc_version.clone(),
        result.loader.clone(),
        result.loader_version.clone(),
    );
    profile.id = profile_id.clone();
    core::profile::save_profile(&paths.root(), &profile).await?;
    core::mods::runtime::record(&paths, &profile_id).await?;

    Ok(serde_json::json!({
        "profile_id": profile_id,
        "name": result.profile_name,
        "mc_version": result.mc_version,
        "loader": result.loader,
        "mod_count": result.mods.len(),
    }))
}
