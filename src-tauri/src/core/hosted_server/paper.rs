//! Remote metadata for hosted servers: PaperMC Fill v3 and Modrinth.
//! Responses are untrusted; every download is size-capped and hash-verified before use.
use serde::Deserialize;
use sha2::{Digest, Sha256, Sha512};
use std::{collections::BTreeMap, path::Path};

const FILL: &str = "https://fill.papermc.io/v3/projects/paper";
const MODRINTH: &str = "https://api.modrinth.com/v2/project";
const MAX_JSON: usize = 4 * 1024 * 1024;
const MAX_JAR: u64 = 256 * 1024 * 1024;
const MAX_PLUGIN: u64 = 32 * 1024 * 1024;
pub const MANAGED_PLUGINS: [&str; 1] = ["viaversion"];
pub const PLUGIN_CHECK_SECONDS: u32 = super::super::api_cache::DAY as u32;

#[derive(Clone, Debug)]
pub struct PaperRelease {
    pub version: String,
    pub build: u32,
    pub java_major: u32,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct PluginRelease {
    pub game_versions: Vec<String>,
    pub project: String,
    pub version: String,
    pub url: String,
    pub sha512: String,
    pub file_name: String,
    pub size: u64,
}

fn client() -> Result<reqwest::Client, String> {
    crate::http::builder()?
        .user_agent(format!(
            "HikyouAirplane/{} (https://github.com/HikyouSMP/hikyou-launcher)",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| format!("http_client_failed: {e}"))
}

async fn paper_metadata<T: for<'de> Deserialize<'de> + serde::Serialize>(
    client: &reqwest::Client,
    url: &str,
) -> Result<T, String> {
    super::super::api_cache::daily("paper-fill-v3", url, json(client, url)).await
}

async fn json<T: for<'de> Deserialize<'de>>(
    client: &reqwest::Client,
    url: &str,
) -> Result<T, String> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("metadata_unreachable: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("metadata_http_{}", response.status().as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|len| len > MAX_JSON as u64)
    {
        return Err("metadata_too_large".into());
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("metadata_unreachable: {e}"))?;
    if bytes.len() > MAX_JSON {
        return Err("metadata_too_large".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| format!("metadata_invalid: {e}"))
}

#[derive(Deserialize, serde::Serialize)]
struct Project {
    versions: BTreeMap<String, Vec<String>>,
}
#[derive(Deserialize, serde::Serialize)]
struct VersionInfo {
    version: VersionBody,
}
#[derive(Deserialize, serde::Serialize)]
struct VersionBody {
    support: Support,
    java: Java,
}
#[derive(Deserialize, serde::Serialize)]
struct Support {
    status: String,
}
#[derive(Deserialize, serde::Serialize)]
struct Java {
    version: JavaVersion,
}
#[derive(Deserialize, serde::Serialize)]
struct JavaVersion {
    minimum: u32,
}
#[derive(Deserialize, serde::Serialize)]
struct Build {
    id: u32,
    channel: String,
    downloads: BTreeMap<String, Download>,
}
#[derive(Deserialize, serde::Serialize)]
struct Download {
    checksums: Checksums,
    size: u64,
    url: String,
}
#[derive(Deserialize, serde::Serialize)]
struct Checksums {
    sha256: String,
}

/// Release versions only (no `-rc`, `-pre`, snapshots), newest first.
fn release_versions(project: &Project) -> Vec<String> {
    let mut all: Vec<String> = project
        .versions
        .values()
        .flatten()
        .filter(|v| !v.contains('-') && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        .cloned()
        .collect();
    all.sort_by(|a, b| compare_versions(b, a));
    all.dedup();
    all
}

pub(super) fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |v: &str| {
        v.split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    parse(a).cmp(&parse(b))
}

/// The newest supported Minecraft version with a STABLE Paper build.
pub async fn latest_stable() -> Result<PaperRelease, String> {
    let client = client()?;
    let project: Project = paper_metadata(&client, FILL).await?;
    for version in release_versions(&project).into_iter().take(6) {
        let info: VersionInfo =
            paper_metadata(&client, &format!("{FILL}/versions/{version}")).await?;
        if info.version.support.status != "SUPPORTED" {
            continue;
        }
        if let Some(release) =
            stable_build(&client, &version, info.version.java.version.minimum).await?
        {
            return Ok(release);
        }
    }
    Err("paper_no_stable_release".into())
}

pub(super) fn verify_installed(
    root: &cap_std::fs::Dir,
    path: &Path,
    limit: u64,
    expected: Digest512Or256<'_>,
) -> Result<(), String> {
    use std::io::Read;
    let file = super::super::managed_fs::read_file(root, path)?;
    fn sum<D: Digest>(file: std::fs::File, limit: u64) -> Result<String, String> {
        let mut file = file.take(limit + 1);
        let mut buffer = [0u8; 32 * 1024];
        let mut size = 0;
        let mut digest = D::new();
        loop {
            let read = file
                .read(&mut buffer)
                .map_err(|_| "server_artifact_unreadable")?;
            if read == 0 {
                break;
            }
            size += read as u64;
            if size > limit {
                return Err("server_artifact_oversized".into());
            }
            digest.update(&buffer[..read]);
        }
        if size == 0 {
            return Err("server_artifact_empty".into());
        }
        Ok(digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect())
    }
    let (actual, expected) = match expected {
        Digest512Or256::Sha256(expected) => (sum::<Sha256>(file, limit)?, expected),
        Digest512Or256::Sha512(expected) => (sum::<Sha512>(file, limit)?, expected),
    };
    if actual != expected {
        return Err("server_artifact_mismatch".into());
    }
    Ok(())
}

/// The newest STABLE build for one Minecraft version (same-version updates).
pub async fn latest_build_for(version: &str) -> Result<Option<PaperRelease>, String> {
    super::super::groups::validate_version(version)?;
    let client = client()?;
    let info: VersionInfo = paper_metadata(&client, &format!("{FILL}/versions/{version}")).await?;
    stable_build(&client, version, info.version.java.version.minimum).await
}

async fn stable_build(
    client: &reqwest::Client,
    version: &str,
    java_major: u32,
) -> Result<Option<PaperRelease>, String> {
    let builds: Vec<Build> = paper_metadata(
        client,
        &format!("{FILL}/versions/{version}/builds?channel=STABLE"),
    )
    .await?;
    let Some(build) = builds
        .into_iter()
        .filter(|b| b.channel == "STABLE")
        .max_by_key(|b| b.id)
    else {
        return Ok(None);
    };
    let download = build
        .downloads
        .get("server:default")
        .ok_or("paper_download_missing")?;
    if !download.url.starts_with("https://") {
        return Err("paper_download_insecure".into());
    }
    if download.checksums.sha256.len() != 64
        || !download
            .checksums
            .sha256
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
    {
        return Err("paper_checksum_invalid".into());
    }
    if download.size == 0 || download.size > MAX_JAR {
        return Err("paper_download_too_large".into());
    }
    if !(8..=64).contains(&java_major) {
        return Err("paper_java_requirement_invalid".into());
    }
    Ok(Some(PaperRelease {
        version: version.to_string(),
        build: build.id,
        java_major,
        url: download.url.clone(),
        sha256: download.checksums.sha256.to_ascii_lowercase(),
        size: download.size,
    }))
}

#[derive(Deserialize, serde::Serialize)]
struct ModrinthVersion {
    game_versions: Vec<String>,
    version_number: String,
    version_type: String,
    files: Vec<ModrinthFile>,
}
#[derive(Deserialize, serde::Serialize)]
struct ModrinthFile {
    url: String,
    filename: String,
    primary: bool,
    size: u64,
    hashes: BTreeMap<String, String>,
}

/// Cache the catalogue per project, not per world or Minecraft version.
/// Reapply target filtering and artifact validation even on disk hits.
pub async fn plugin_release(project: &str, mc_version: &str) -> Result<PluginRelease, String> {
    if !MANAGED_PLUGINS.contains(&project) {
        return Err("plugin_not_allowed".into());
    }
    super::super::groups::validate_version(mc_version)?;
    let versions = super::super::api_cache::daily("paper-plugin-releases-v1", project, async {
        let client = client()?;
        let url = format!("{MODRINTH}/{project}/version?loaders=%5B%22paper%22%5D");
        json(&client, &url).await
    })
    .await?;
    select_release(versions, project, mc_version)
}

fn select_release(
    versions: Vec<ModrinthVersion>,
    project: &str,
    mc_version: &str,
) -> Result<PluginRelease, String> {
    let version = versions
        .into_iter()
        .find(|v| v.version_type == "release" && v.game_versions.iter().any(|v| v == mc_version))
        .ok_or_else(|| format!("plugin_unavailable:{project}"))?;
    let file = version
        .files
        .into_iter()
        .find(|f| f.primary)
        .ok_or_else(|| format!("plugin_unavailable:{project}"))?;
    let sha512 = file
        .hashes
        .get("sha512")
        .cloned()
        .ok_or("plugin_checksum_missing")?;
    let name_ok = file.filename.ends_with(".jar")
        && file.filename.len() <= 128
        && file
            .filename
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b));
    if !name_ok || !file.url.starts_with("https://cdn.modrinth.com/") || file.size > MAX_PLUGIN {
        return Err("plugin_download_invalid".into());
    }
    Ok(PluginRelease {
        game_versions: version.game_versions,
        project: project.to_string(),
        version: version.version_number,
        url: file.url,
        sha512: sha512.to_ascii_lowercase(),
        file_name: file.filename,
        size: file.size,
    })
}

pub enum Digest512Or256<'a> {
    Sha256(&'a str),
    Sha512(&'a str),
}

/// Downloads to `dest` only after the declared size, the size cap and the checksum all pass.
pub async fn download_verified(
    url: &str,
    dest: &Path,
    size: u64,
    max: u64,
    digest: Digest512Or256<'_>,
) -> Result<(), String> {
    if size == 0 || size > max {
        return Err("download_too_large".into());
    }
    let client = client()?;
    let mut response = client
        .get(url)
        .timeout(std::time::Duration::from_secs(600))
        .send()
        .await
        .map_err(|e| format!("download_failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("download_http_{}", response.status().as_u16()));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("download_failed: {e}"))?
    {
        bytes.extend_from_slice(&chunk);
        if bytes.len() as u64 > size {
            return Err("download_size_mismatch".into());
        }
    }
    if bytes.len() as u64 != size {
        return Err("download_size_mismatch".into());
    }
    let ok = match digest {
        Digest512Or256::Sha256(expected) => hex::encode(Sha256::digest(&bytes)) == expected,
        Digest512Or256::Sha512(expected) => hex::encode(Sha512::digest(&bytes)) == expected,
    };
    if !ok {
        return Err("download_checksum_mismatch".into());
    }
    super::super::atomic_file::write(dest, &bytes)
}

pub(super) const fn jar_limit() -> u64 {
    MAX_JAR
}
pub(super) const fn plugin_limit() -> u64 {
    MAX_PLUGIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn daily_managed_plugins_only() {
        assert_eq!(PLUGIN_CHECK_SECONDS, 86400);
        assert!(plugin_release("viabackwards", "26.3").await.is_err());
    }

    #[test]
    fn installed_build_must_match_the_published_manifest() -> Result<(), String> {
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let root = super::super::super::managed_fs::root(directory.path())?;
        let path = Path::new("paper.jar");
        let bytes = b"synthetic Paper build";
        let expected = hex::encode(Sha256::digest(bytes));
        super::super::super::managed_fs::write(&root, path, bytes, false)?;
        verify_installed(&root, path, 1024, Digest512Or256::Sha256(&expected))?;
        super::super::super::managed_fs::write(&root, path, b"different build", true)?;
        assert_eq!(
            verify_installed(&root, path, 1024, Digest512Or256::Sha256(&expected))
                .err()
                .as_deref(),
            Some("server_artifact_mismatch")
        );
        Ok(())
    }

    #[test]
    fn picks_release_versions_newest_first() {
        let mut versions = BTreeMap::new();
        versions.insert(
            "1.21".into(),
            vec!["1.21.11".into(), "1.21.11-rc3".into(), "1.21.9".into()],
        );
        versions.insert("26.3".into(), vec!["26.3".into(), "26.3-rc-3".into()]);
        versions.insert("26.1".into(), vec!["26.1.2".into()]);
        let ordered = release_versions(&Project { versions });
        assert_eq!(ordered, vec!["26.3", "26.1.2", "1.21.11", "1.21.9"]);
    }

    #[test]
    fn compares_numerically() {
        assert_eq!(
            compare_versions("1.21.10", "1.21.9"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            compare_versions("26.1", "1.21.11"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(compare_versions("26.3", "26.3"), std::cmp::Ordering::Equal);
    }
}
