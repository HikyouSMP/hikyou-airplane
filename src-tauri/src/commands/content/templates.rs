use crate::{LauncherPaths, core::mods::template as mod_template};
use std::sync::Arc;

/// Presentation metadata never participates in the client's revision.
#[tauri::command]
pub async fn client_categories(
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<std::collections::BTreeMap<String, Vec<String>>, String> {
    use crate::core::cache;
    const KIND: &str = "client-mod-categories-v1";
    #[derive(serde::Deserialize)]
    struct Project {
        id: String,
        categories: Vec<String>,
    }
    let mut result = std::collections::BTreeMap::new();
    let mut missing = Vec::new();
    for entry in mod_template::snapshot(&paths)?.entries {
        if entry
            .loaders
            .is_some_and(|loaders| !loaders.iter().any(|s| s == "fabric"))
        {
            continue;
        }
        if let Some(db) = cache::get()
            && let Some(labels) = db.get::<Vec<String>>(KIND, &entry.project_id).await
        {
            result.insert(entry.project_id, labels);
        } else {
            missing.push(entry.project_id)
        }
    }
    if missing.is_empty() {
        return Ok(result);
    }
    let http = crate::http::builder()?
        .user_agent("HikyouAirplane/1.0")
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;
    for ids in missing.chunks(32) {
        let encoded = serde_json::to_string(ids).map_err(|e| e.to_string())?;
        let Ok(mut response) = http
            .get("https://api.modrinth.com/v2/projects")
            .query(&[("ids", encoded)])
            .send()
            .await
            .and_then(|r| r.error_for_status())
        else {
            break;
        };
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| "category_read_failed")? {
            if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
                return Err("category_response_limit".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        let projects: Vec<Project> =
            serde_json::from_slice(&bytes).map_err(|_| "category_response_invalid")?;
        for project in projects {
            if !ids.contains(&project.id) {
                continue;
            }
            if let Some(db) = cache::get()
                && db
                    .set(KIND, &project.id, &project.categories, 86400)
                    .await
                    .is_err()
            {
                log::warn!("Could not cache Mod categories");
            }
            result.insert(project.id, project.categories);
        }
    }
    Ok(result)
}

#[tauri::command]
pub fn get_mod_template(
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<mod_template::Snapshot, String> {
    mod_template::snapshot(&paths)
}
#[tauri::command]
pub fn save_mod_template(
    expected_revision: String,
    entries: Vec<mod_template::Entry>,
    folders: Vec<mod_template::Folder>,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<mod_template::Snapshot, String> {
    mod_template::save(&paths, &expected_revision, entries, folders)
}
#[tauri::command]
pub async fn preview_profile_mod_template(
    mc_version: String,
    loader: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<mod_template::Preview, String> {
    mod_template::preview(&paths, &mc_version, &loader).await
}
