use std::sync::Arc;

use crate::{LauncherPaths, core};

#[tauri::command]
pub async fn fetch_cached_icon(
    url: Option<String>,
    project_id: Option<String>,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::icon_cache::IconData, String> {
    core::icon_cache::fetch_icon_data_url(url.as_deref(), project_id.as_deref(), &paths).await
}
