use std::sync::Arc;

use crate::{LauncherPaths, core};

#[tauri::command]
pub async fn get_version_manifest(
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::manifest::VersionManifest, String> {
    core::manifest::fetch_manifest(&paths).await
}

#[tauri::command]
pub async fn refresh_version_manifest(
    paths: tauri::State<'_, Arc<LauncherPaths>>,
    automatic: Option<bool>,
) -> Result<core::manifest::VersionManifest, String> {
    if automatic == Some(true) {
        return core::manifest::current_manifest(&paths).await;
    }
    core::manifest::refresh_manifest(&paths).await
}

#[tauri::command]
pub async fn get_fabric_versions(
    mc_version: String,
) -> Result<Vec<core::loaders::fabric::FabricLoaderVersion>, String> {
    core::loaders::fabric::fetch_loader_versions(&mc_version).await
}

#[tauri::command]
pub async fn get_quilt_versions(
    mc_version: String,
) -> Result<Vec<core::loaders::quilt::QuiltLoaderVersion>, String> {
    core::loaders::quilt::fetch_loader_versions(&mc_version).await
}

#[tauri::command]
pub async fn get_neoforge_versions(
    mc_version: String,
) -> Result<Vec<core::loaders::neoforge::NeoForgeVersion>, String> {
    core::loaders::neoforge::fetch_loader_versions(&mc_version).await
}

#[tauri::command]
pub async fn get_forge_versions(
    mc_version: String,
) -> Result<Vec<core::loaders::forge::ForgeVersion>, String> {
    core::loaders::forge::fetch_loader_versions(&mc_version).await
}
