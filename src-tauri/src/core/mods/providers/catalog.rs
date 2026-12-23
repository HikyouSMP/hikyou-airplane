//! Bounded provider observations. They never own selection or installation.
use crate::core::{mods::intent::valid_project, mods::modrinth::ModrinthVersion};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::time::Duration;

#[derive(Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub icon_url: Option<String>,
}

fn client() -> Result<reqwest::Client, String> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let client = crate::http::builder()?
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("HikyouAirplane/1.0")
        .build()
        .map_err(|_| "mod_catalog_client_failed".to_string())?;
    let _ = CLIENT.set(client.clone());
    Ok(client)
}

async fn body<T: DeserializeOwned>(
    request: reqwest::RequestBuilder,
    limit: usize,
) -> Result<T, String> {
    let response = request
        .send()
        .await
        .map_err(|_| "mod_catalog_unavailable")?;
    decode(response, limit).await
}

async fn decode<T: DeserializeOwned>(
    response: reqwest::Response,
    limit: usize,
) -> Result<T, String> {
    let mut response = response
        .error_for_status()
        .map_err(|_| "mod_catalog_http_failed")?;
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err("mod_catalog_too_large".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "mod_catalog_unavailable")?
    {
        if chunk.len() > limit.saturating_sub(bytes.len()) {
            return Err("mod_catalog_too_large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "mod_catalog_invalid".into())
}

pub async fn project(id: &str) -> Result<Project, String> {
    let value = lookup(id).await?.ok_or("mod_catalog_not_found")?;
    // Explicit catalogue requests require exact spelling, unlike legacy aliases.
    if value.id != id && value.slug != id {
        return Err("mod_catalog_identity_mismatch".into());
    }
    Ok(value)
}

pub(in crate::core) async fn project_id(id: &str) -> Result<Option<String>, String> {
    Ok(lookup(id).await?.map(|project| project.id))
}

#[cfg(test)]
pub(in crate::core) async fn cached_project_id(id: &str) -> Option<String> {
    let value = crate::core::cache::get()?
        .get::<Project>("mod-project-v1", id)
        .await?;
    validate_project(id, &value).ok()?;
    Some(value.id)
}

async fn lookup(id: &str) -> Result<Option<Project>, String> {
    if !valid_project(id) {
        return Err("mod_catalog_invalid_identity".into());
    }
    // Only a definitive 404 is a miss. Transport and validation failures
    // must not teach the solver that no provider exists.
    let value: Option<Project> = crate::core::api_cache::daily("mod-project-v1", id, async {
        let response = client()?
            .get(format!("https://api.modrinth.com/v2/project/{id}"))
            .send()
            .await
            .map_err(|_| "mod_catalog_unavailable")?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let value: Project = decode(response, 256 * 1024).await?;
        validate_project(id, &value)?;
        if value.id != id {
            crate::core::api_cache::remember("mod-project-v1", &value.id, &value).await;
        }
        Ok(Some(value))
    })
    .await?;
    if let Some(project) = &value {
        validate_project(id, project)?;
    }
    Ok(value)
}

fn validate_project(id: &str, value: &Project) -> Result<(), String> {
    if !valid_project(&value.id)
        || (value.id != id && !value.slug.eq_ignore_ascii_case(id))
        || value.title.trim().is_empty()
        || value.title.len() > 4096
    {
        return Err("mod_catalog_identity_mismatch".into());
    }
    Ok(())
}

#[test]
fn legacy_slug_normalization_requires_a_verified_project_identity() {
    let mut project = Project {
        id: "AANobbMI".into(),
        slug: "sodium".into(),
        title: "Sodium".into(),
        icon_url: None,
    };
    assert!(validate_project("sodium", &project).is_ok());
    assert!(validate_project("Sodium", &project).is_ok());
    assert!(validate_project("AANobbMI", &project).is_ok());
    assert!(validate_project("unrelated", &project).is_err());
    project.id = "../path".into();
    assert!(validate_project("sodium", &project).is_err());
}

pub(in crate::core) async fn root_catalogs(
    projects: std::collections::BTreeSet<String>,
    mc: &str,
    loader: &str,
) -> Result<std::collections::BTreeMap<String, Vec<ModrinthVersion>>, String> {
    use futures::{StreamExt, TryStreamExt, stream};
    if projects.iter().any(|id| !valid_project(id)) {
        return Err("invalid provider project identity".into());
    }
    stream::iter(projects)
        .map(|id| async move {
            let catalog = versions(&id, Some(mc), loader).await?;
            Ok::<_, String>((id, catalog))
        })
        .buffer_unordered(4)
        .try_collect()
        .await
}

pub(in crate::core) async fn versions(
    id: &str,
    mc: Option<&str>,
    loader: &str,
) -> Result<Vec<ModrinthVersion>, String> {
    if !valid_project(id) || !["fabric", "quilt", "forge", "neoforge"].contains(&loader) {
        return Err("mod_catalog_invalid_target".into());
    }
    let mut query = vec![
        (
            "loaders",
            serde_json::to_string(&[loader]).map_err(|e| e.to_string())?,
        ),
        ("include_changelog", "false".into()),
    ];
    if let Some(mc) = mc {
        if !crate::core::paths::is_safe_component(mc) {
            return Err("mod_catalog_invalid_target".into());
        }
        query.push((
            "game_versions",
            serde_json::to_string(&[mc]).map_err(|e| e.to_string())?,
        ));
    }
    let key = serde_json::to_string(&(id, mc, loader)).map_err(|e| e.to_string())?;
    let result = crate::core::api_cache::daily("mod-releases-v1", &key, async {
        let result: Vec<ModrinthVersion> = body(
            client()?
                .get(format!("https://api.modrinth.com/v2/project/{id}/version"))
                .query(&query),
            8 * 1024 * 1024,
        )
        .await?;
        validate_versions(&result, id, mc, loader)?;
        Ok(result)
    })
    .await?;
    validate_versions(&result, id, mc, loader)?;
    Ok(result)
}

fn validate_versions(
    result: &[ModrinthVersion],
    id: &str,
    mc: Option<&str>,
    loader: &str,
) -> Result<(), String> {
    if result.len() > 4096
        || result.iter().any(|v| {
            v.project_id.as_deref() != Some(id)
                || !v.loaders.iter().any(|l| l == loader)
                || mc.is_some_and(|mc| !v.game_versions.iter().any(|v| v == mc))
        })
    {
        return Err("mod_catalog_version_mismatch".into());
    }
    Ok(())
}

pub(in crate::core) fn fabric_release(project: &str, version: &ModrinthVersion, mc: &str) -> bool {
    version.project_id.as_deref() == Some(project)
        && version.version_type.as_deref() == Some("release")
        && version
            .id
            .as_deref()
            .is_some_and(crate::core::mods::intent::valid_project)
        && crate::core::mods::modrinth::is_exact_modrinth_match(version, mc, "fabric")
        && crate::core::mods::modrinth::select_compatible_file(version, mc).is_some_and(|file| {
            file.filename.ends_with(".jar")
                && file
                    .hashes
                    .get("sha512")
                    .is_some_and(|h| h.len() == 128 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        })
}
