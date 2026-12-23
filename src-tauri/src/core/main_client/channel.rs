//! Only promote the standard multiplayer channel after both providers publish.
//! Protocol compatibility with a particular host is a separate decision.
use super::*;
use crate::core::{loaders::fabric, manifest, mods::catalog as releases};

pub(crate) const VIA: &str = "rIC2XJV4";

pub(crate) fn require_via<'a>(
    id: &str,
    projects: impl Iterator<Item = (Option<&'a str>, bool)>,
) -> Result<(), String> {
    if super::owns(id)
        && !projects
            .into_iter()
            .any(|(project, enabled)| enabled && project == Some(VIA))
    {
        return Err("main_client_requires_viafabricplus".into());
    }
    Ok(())
}

#[test]
fn only_multiplayer_requires_enabled_via() -> Result<(), String> {
    let id = super::scoped_id(b"HK");
    assert!(require_via(&id, std::iter::empty()).is_err());
    assert!(require_via(&id, [(Some(VIA), false)].into_iter()).is_err());
    require_via(&id, [(Some(VIA), true)].into_iter())?;
    require_via("single", std::iter::empty())
}

pub(crate) async fn available(mc: &str) -> Result<bool, String> {
    let versions = releases::versions(VIA, Some(mc), "fabric").await?;
    if !versions
        .iter()
        .any(|v| releases::fabric_release(VIA, v, mc))
    {
        return Ok(false);
    }
    Ok(fabric::fetch_loader_versions(mc)
        .await?
        .iter()
        .any(|v| v.stable))
}

pub(crate) async fn eligible_release(paths: &LauncherPaths) -> Result<Option<String>, String> {
    let current = catalog(paths)?
        .into_iter()
        .filter(|p| p.last_launched_at.is_some())
        .max_by_key(|p| p.last_launched_at)
        .map(|p| p.mc_version);
    let check = async {
        let latest = manifest::current_manifest(paths).await?.latest.release;
        if current.as_ref() == Some(&latest) || available(&latest).await? {
            Ok::<_, String>(Some(latest))
        } else {
            Ok(current.clone())
        }
    };
    match tokio::time::timeout(std::time::Duration::from_secs(5), check).await {
        Ok(Ok(result)) => Ok(result),
        other => {
            log::warn!("[client] update check unavailable; retaining launched release");
            if current.is_some() {
                return Ok(current);
            }
            other.map_err(|_| "client_update_check_timeout".to_string())?
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::mods::modrinth;
    #[test]
    fn release_needs_exact_target_and_trusted_identity() -> Result<(), serde_json::Error> {
        let mut v: modrinth::ModrinthVersion = serde_json::from_value(serde_json::json!({
            "project_id":VIA,"id":"TestId","version_number":"1.0","version_type":"release",
            "loaders":["fabric"],"game_versions":["26.4.1"],"files":[{"filename":"via.jar",
            "primary":true,"url":"https://cdn.modrinth.com/x","hashes":{"sha512":"a".repeat(128)}}]
        }))?;
        assert!(releases::fabric_release(VIA, &v, "26.4.1"));
        assert!(!releases::fabric_release(VIA, &v, "26.4"));
        v.version_type = Some("beta".into());
        assert!(!releases::fabric_release(VIA, &v, "26.4.1"));
        v.version_type = Some("release".into());
        v.project_id = None;
        assert!(!releases::fabric_release(VIA, &v, "26.4.1"));
        Ok(())
    }
}
