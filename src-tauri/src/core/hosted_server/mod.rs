//! Locally hosted Paper servers for groups (v2 MVP).
//!
//! Owner of `hosted-servers/<id>/`. `server.json` is written last and marks a complete
//! server; a creation that fails before then leaves only a staging folder that holds no
//! world and is removed. Worlds are user assets: version upgrades copy them to
//! `backups/` first and never delete them. Servers listen on loopback only until a relay exists.
pub mod access;
pub mod fabric_plan;
mod fabric_runtime;
mod fabric_update;
pub mod relay;
pub use fabric_runtime::register_copy;
pub mod activity;
mod console;
pub mod map;
pub mod paper;
pub mod runtime;

use super::paths::LauncherPaths;
use paper::Digest512Or256;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FORMAT: &str = "hikyou-hosted-server/0";
const MANIFEST: &str = "server.json";
const MAX_MANIFEST: u64 = 64 * 1024;
const WORLD_DIRS: [&str; 3] = ["world", "world_nether", "world_the_end"];

pub const MIN_MEMORY_MB: u32 = 1024;
pub const MAX_MEMORY_MB: u32 = 32 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plugin {
    #[serde(default)]
    pub game_versions: Vec<String>,
    pub project: String,
    pub version: String,
    pub file_name: String,
    pub sha512: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub id: String,
    pub group_id: String,
    pub name: String,
    pub mc_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<fabric_runtime::Installation>,
    #[serde(default)]
    pub paper_build: u32,
    #[serde(default)]
    pub paper_sha256: String,
    pub java_major: u32,
    #[serde(default, skip_serializing)]
    pub port: u16,
    pub memory_mb: u32,
    pub plugins: Vec<Plugin>,
    pub eula_accepted_at: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum Listed {
    Ok {
        manifest: Box<Manifest>,
        address: String,
        state: runtime::State,
        players: Vec<String>,
    },
    Unreadable {
        id: String,
        reason: String,
    },
}

pub fn root(paths: &LauncherPaths) -> PathBuf {
    paths.root().join("hosted-servers")
}

fn checked_id(id: &str) -> Result<(), String> {
    uuid::Uuid::parse_str(id)
        .map(|_| ())
        .map_err(|_| "invalid_server_id".into())
}

pub fn dir(paths: &LauncherPaths, id: &str) -> Result<PathBuf, String> {
    checked_id(id)?;
    Ok(root(paths).join(id))
}

pub fn read_manifest(paths: &LauncherPaths, id: &str) -> Result<Manifest, String> {
    let path = dir(paths, id)?.join(MANIFEST);
    let meta = std::fs::symlink_metadata(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "server_not_found".to_string(),
        _ => format!("server_unreadable: {e}"),
    })?;
    if !meta.is_file() || meta.len() > MAX_MANIFEST {
        return Err("server_unreadable: invalid manifest file".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("server_unreadable: {e}"))?;
    decode_manifest(&bytes, id)
}

fn decode_manifest(bytes: &[u8], id: &str) -> Result<Manifest, String> {
    let manifest: Manifest =
        serde_json::from_slice(bytes).map_err(|e| format!("server_corrupt: {e}"))?;
    validate(&manifest)?;
    if manifest.id != id {
        return Err("server_corrupt: id mismatch".into());
    }
    Ok(manifest)
}

fn write_manifest(dir: &Path, manifest: &Manifest) -> Result<(), String> {
    validate(manifest)?;
    let bytes = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    super::atomic_file::write(&dir.join(MANIFEST), &bytes)
}

fn validate(m: &Manifest) -> Result<(), String> {
    let bad = |what: &str| Err(format!("server_corrupt: {what}"));
    if m.format != FORMAT {
        return bad("format");
    }
    checked_id(&m.id)?;
    uuid::Uuid::parse_str(&m.group_id).map_err(|_| "server_corrupt: group id")?;
    super::groups::clean_name(&m.name)?;
    super::groups::validate_version(&m.mc_version)?;
    if (m.port != 0 && m.port < 1024) || !(MIN_MEMORY_MB..=MAX_MEMORY_MB).contains(&m.memory_mb) {
        return bad("port or memory");
    }
    if let Some(fabric) = &m.fabric {
        fabric.validate(m)?;
    }
    let mut projects = std::collections::BTreeSet::new();
    let mut files = std::collections::BTreeSet::new();
    if m.plugins.len() > paper::MANAGED_PLUGINS.len() + 1 {
        return bad("plugins");
    }
    for plugin in &m.plugins {
        let name_ok = plugin.file_name.ends_with(".jar")
            && !plugin.file_name.contains(['/', '\\'])
            && !plugin.file_name.starts_with('.');
        if (!paper::MANAGED_PLUGINS.contains(&plugin.project.as_str())
            && plugin.project != "viabackwards")
            || !name_ok
            || !projects.insert(&plugin.project)
            || !files.insert(plugin.file_name.to_ascii_lowercase())
            || plugin.file_name.eq_ignore_ascii_case("HikyouPresence.jar")
        {
            return bad("plugin");
        }
    }
    Ok(())
}

pub fn list(paths: &LauncherPaths) -> Result<Vec<Listed>, String> {
    let root = root(paths);
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("servers_unreadable: {error}")),
    };
    let mut listed = Vec::new();
    for entry in entries.take(256) {
        let entry = entry.map_err(|e| format!("servers_unreadable: {e}"))?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || checked_id(&name).is_err() {
            continue;
        }
        listed.push(match read_manifest(paths, &name) {
            Ok(manifest) => {
                let (state, players) = runtime::snapshot(&manifest.id)?;
                Listed::Ok {
                    address: runtime::endpoint(&manifest.id)?.unwrap_or_default(),
                    state,
                    players,
                    manifest: Box::new(manifest),
                }
            }
            Err(reason) => Listed::Unreadable { id: name, reason },
        });
    }
    listed.sort_by(|a, b| match (a, b) {
        (Listed::Ok { manifest: x, .. }, Listed::Ok { manifest: y, .. }) => {
            x.created_at.cmp(&y.created_at)
        }
        _ => std::cmp::Ordering::Equal,
    });
    Ok(listed)
}

fn properties(name: &str, port: u16) -> String {
    // The MOTD is user text; keep it to one line without escapes that Java properties would interpret.
    let motd: String = name
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '\\' | '§'))
        .collect();
    let motd = motd
        .chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_string()
            } else {
                format!("\\u{:04x}", c as u32)
            }
        })
        .collect::<String>();
    format!(
        "# Written by Hikyou Airplane. Loopback only until the Hikyou relay is connected.\n\
         server-ip=127.0.0.1\nserver-port={port}\nonline-mode=true\nmotd={motd}\n\
         enable-rcon=false\nenable-query=false\nmax-players=20\nwhite-list=true\n"
    )
}

fn eula_text(accepted_at: &str) -> String {
    format!(
        "# Accepted by the user in Hikyou Airplane at {accepted_at}\n\
         # https://aka.ms/MinecraftEULA\neula=true\n"
    )
}

/// Creates a complete server or nothing. `eula_accepted` must come from an explicit user action.
pub async fn create(
    paths: &LauncherPaths,
    group_id: &str,
    name: &str,
    memory_mb: u32,
    eula_accepted: bool,
) -> Result<Manifest, String> {
    if !eula_accepted {
        return Err("eula_required".into());
    }
    uuid::Uuid::parse_str(group_id).map_err(|_| "invalid_group_id")?;
    let name = super::groups::clean_name(name)?;
    if !(MIN_MEMORY_MB..=MAX_MEMORY_MB).contains(&memory_mb) {
        return Err("invalid_memory".into());
    }
    let release = paper::latest_stable().await?;
    let id = uuid::Uuid::new_v4().to_string();
    let staging = root(paths).join(format!(".staging-{id}"));
    std::fs::create_dir_all(staging.join("plugins"))
        .map_err(|e| format!("server_write_failed: {e}"))?;
    let result = populate(&staging, &id, group_id, &name, memory_mb, &release).await;
    let manifest = match result {
        Ok(manifest) => manifest,
        Err(error) => {
            // The staging folder never contains a world, so removing it loses no user data.
            let _ = std::fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    let final_dir = dir(paths, &id)?;
    if let Err(error) = std::fs::rename(&staging, &final_dir) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("server_write_failed: {error}"));
    }
    log::info!(
        "[hosted-server] Created {} on Paper {} build {}",
        id,
        manifest.mc_version,
        manifest.paper_build
    );
    Ok(manifest)
}

async fn populate(
    staging: &Path,
    id: &str,
    group_id: &str,
    name: &str,
    memory_mb: u32,
    release: &paper::PaperRelease,
) -> Result<Manifest, String> {
    paper::download_verified(
        &release.url,
        &staging.join("paper.jar"),
        release.size,
        paper::jar_limit(),
        Digest512Or256::Sha256(&release.sha256),
    )
    .await?;
    let plugins = install_plugins(&staging.join("plugins"), &release.version, &[]).await?;
    let now = chrono::Utc::now().to_rfc3339();
    let port = 0;
    super::atomic_file::write(&staging.join("eula.txt"), eula_text(&now).as_bytes())?;
    super::atomic_file::write(
        &staging.join("server.properties"),
        properties(name, port).as_bytes(),
    )?;
    let manifest = Manifest {
        format: FORMAT.into(),
        id: id.into(),
        group_id: group_id.into(),
        name: name.into(),
        mc_version: release.version.clone(),
        fabric: None,
        paper_build: release.build,
        paper_sha256: release.sha256.clone(),
        java_major: release.java_major,
        port,
        memory_mb,
        plugins,
        eula_accepted_at: now.clone(),
        created_at: now,
    };
    write_manifest(staging, &manifest)?;
    Ok(manifest)
}

const PRESENCE: &[u8] = include_bytes!("../../../presence/presence.jar");

fn check_installed_plugins(paths: &LauncherPaths, manifest: &Manifest) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let root = super::managed_fs::root(&dir(paths, &manifest.id)?)?;
    for plugin in &manifest.plugins {
        if let Err(error) = paper::verify_installed(
            &root,
            &Path::new("plugins").join(&plugin.file_name),
            paper::plugin_limit(),
            Digest512Or256::Sha512(&plugin.sha512),
        ) {
            log::warn!(
                "[plugins] {} installed file check failed: {error}",
                plugin.project
            );
        }
    }
    let digest = hex::encode(Sha256::digest(PRESENCE));
    paper::verify_installed(
        &root,
        Path::new("plugins/HikyouPresence.jar"),
        65536,
        Digest512Or256::Sha256(&digest),
    )
}

/// Read-only. The stopped-server start path owns jar changes.
pub async fn maintain_plugins(paths: std::sync::Arc<LauncherPaths>) {
    use std::time::Duration;
    loop {
        let source = paths.clone();
        match tokio::task::spawn_blocking(move || list(&source)).await {
            Ok(Ok(servers)) => {
                for server in servers {
                    let Listed::Ok { manifest, .. } = server else {
                        continue;
                    };
                    if manifest.fabric.is_some() {
                        if let Err(e) = fabric_update::latest(&paths, &manifest.mc_version).await {
                            log::warn!("[fabric] release check failed: {e}");
                        }
                        continue;
                    }
                    let source = paths.clone();
                    let installed = manifest.clone();
                    match tokio::task::spawn_blocking(move || {
                        check_installed_plugins(&source, &installed)
                    })
                    .await
                    {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => {
                            log::warn!("[plugins] server or bundled plugin check failed: {error}")
                        }
                        Err(_) => log::warn!("[plugins] installed file check interrupted"),
                    }
                    for project in paper::MANAGED_PLUGINS {
                        match paper::plugin_release(project, &manifest.mc_version).await {
                            Ok(release) => {
                                if !manifest
                                    .plugins
                                    .iter()
                                    .any(|p| p.project == project && p.sha512 == release.sha512)
                                {
                                    log::info!(
                                        "[plugins] {project} update available for Minecraft {}",
                                        manifest.mc_version
                                    );
                                }
                            }
                            Err(error) => {
                                log::warn!("[plugins] {project} metadata check failed: {error}")
                            }
                        }
                    }
                }
            }
            _ => log::warn!("[plugins] failed to enumerate managed servers"),
        }
        tokio::time::sleep(Duration::from_secs(u64::from(paper::PLUGIN_CHECK_SECONDS))).await;
    }
}

/// Only replace managed artifacts.
async fn install_plugins(
    plugin_dir: &Path,
    mc_version: &str,
    previous: &[Plugin],
) -> Result<Vec<Plugin>, String> {
    let mut releases = Vec::new();
    for project in paper::MANAGED_PLUGINS {
        releases.push(paper::plugin_release(project, mc_version).await?);
    }
    apply_releases(plugin_dir, previous, releases).await
}

async fn apply_releases(
    plugin_dir: &Path,
    previous: &[Plugin],
    releases: Vec<paper::PluginRelease>,
) -> Result<Vec<Plugin>, String> {
    std::fs::create_dir_all(plugin_dir).map_err(|e| format!("server_write_failed: {e}"))?;
    let root = super::managed_fs::root(plugin_dir)?;
    let stage =
        tempfile::tempdir_in(plugin_dir).map_err(|e| format!("plugin_staging_failed: {e}"))?;
    let mut installed = Vec::new();
    let mut staged = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for release in releases {
        // Keep the original path stable. Paper loads every jar in plugins/,
        // so a failed second download must not leave two versions installed.
        let old = previous.iter().find(|p| p.project == release.project);
        let name = old.map_or(&release.file_name, |p| &p.file_name);
        if !names.insert(name.to_ascii_lowercase())
            || name.eq_ignore_ascii_case("HikyouPresence.jar")
        {
            return Err("plugin_filename_conflict".into());
        }
        let path = Path::new(name);
        let mut ready = false;
        if super::managed_fs::inspect(&root, path)?.is_some() {
            let owner = old.ok_or("plugin_filename_conflict")?;
            let verify = |hash: &str| {
                paper::verify_installed(
                    &root,
                    path,
                    paper::plugin_limit(),
                    Digest512Or256::Sha512(hash),
                )
            };
            ready = verify(&release.sha512).is_ok();
            if !ready {
                verify(&owner.sha512).map_err(|_| "plugin_local_changes")?;
            }
        }
        if !ready {
            let next = stage.path().join(name);
            paper::download_verified(
                &release.url,
                &next,
                release.size,
                paper::plugin_limit(),
                Digest512Or256::Sha512(&release.sha512),
            )
            .await?;
            staged.push((next, plugin_dir.join(name)));
        }
        installed.push(Plugin {
            game_versions: release.game_versions,
            project: release.project,
            version: release.version,
            file_name: name.clone(),
            sha512: release.sha512,
        });
    }
    for (next, target) in staged {
        std::fs::rename(next, target).map_err(|e| format!("plugin_publish_failed: {e}"))?;
    }
    Ok(installed)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOutcome {
    pub manifest: Manifest,
    /// Set when the newest release could not be checked or installed; the current files are used.
    pub warning: Option<String>,
    pub upgraded_from: Option<String>,
    pub backup: Option<String>,
}

// Retire only a verified legacy installation. An interrupted rename can be
// resumed without a network request, including when Paper is offline.
fn retire_backwards(server: &Path, manifest: &mut Manifest) -> Result<(), String> {
    let Some(old) = manifest
        .plugins
        .iter()
        .find(|p| p.project == "viabackwards")
    else {
        return Ok(());
    };
    let root = super::managed_fs::root(server)?;
    let jar = Path::new("plugins").join(&old.file_name);
    let disabled = jar.with_extension("jar.disabled");
    if super::managed_fs::inspect(&root, &jar)?.is_some() {
        paper::verify_installed(
            &root,
            &jar,
            paper::plugin_limit(),
            Digest512Or256::Sha512(&old.sha512),
        )
        .map_err(|_| "plugin_local_changes:viabackwards")?;
        if super::managed_fs::inspect(&root, &disabled)?.is_some() {
            return Err("plugin_filename_conflict:viabackwards".into());
        }
        root.rename(&jar, &root, &disabled)
            .map_err(|_| "plugin_retirement_failed")?;
    }
    manifest.plugins.retain(|p| p.project != "viabackwards");
    write_manifest(server, manifest)
}

/// Brings a stopped server to the newest stable Paper (and Via) before start.
/// A failed check is a usable fallback (start with current files), reported as a warning.
pub async fn ensure_current(paths: &LauncherPaths, id: &str) -> Result<UpdateOutcome, String> {
    let mut manifest = read_manifest(paths, id)?;
    if manifest.fabric.is_some() {
        let warning = match fabric_update::update(paths, &manifest).await {
            Ok(Some(result)) => return Ok(result),
            Ok(None) => None,
            Err(e) => {
                if e == "server_start_cancelled"
                    || e == "fabric_restore_required"
                    || read_manifest(paths, id)? != manifest
                {
                    return Err(e);
                }
                log::warn!("[fabric] using verified installed build: {e}");
                Some(e)
            }
        };
        return Ok(UpdateOutcome {
            manifest,
            warning,
            upgraded_from: None,
            backup: None,
        });
    }
    retire_backwards(&dir(paths, id)?, &mut manifest)?;
    match update(paths, &manifest).await {
        Ok(outcome) => Ok(outcome),
        Err(error) => {
            log::warn!(
                "[hosted-server] Update check failed; starting the installed build: {error}"
            );
            Ok(UpdateOutcome {
                manifest,
                warning: Some(error),
                upgraded_from: None,
                backup: None,
            })
        }
    }
}

async fn refresh_plugins(
    server_dir: &Path,
    manifest: &Manifest,
    warning: Option<String>,
) -> Result<UpdateOutcome, String> {
    let plugins = install_plugins(
        &server_dir.join("plugins"),
        &manifest.mc_version,
        &manifest.plugins,
    )
    .await?;
    let mut current = manifest.clone();
    if plugins != current.plugins {
        current.plugins = plugins;
        write_manifest(server_dir, &current)?;
    }
    Ok(UpdateOutcome {
        manifest: current,
        warning,
        upgraded_from: None,
        backup: None,
    })
}

async fn update(paths: &LauncherPaths, manifest: &Manifest) -> Result<UpdateOutcome, String> {
    let server_dir = dir(paths, &manifest.id)?;
    let latest = match paper::latest_stable().await {
        Ok(release) => release,
        Err(error) => return refresh_plugins(&server_dir, manifest, Some(error)).await,
    };
    let same_version = latest.version == manifest.mc_version;
    let newer = paper::compare_versions(&latest.version, &manifest.mc_version)
        == std::cmp::Ordering::Greater;
    let target = if same_version || newer {
        latest
    } else {
        // The newest supported line is older than this server (should not happen); stay on this version.
        match paper::latest_build_for(&manifest.mc_version).await {
            Ok(Some(release)) => release,
            Ok(None) => return refresh_plugins(&server_dir, manifest, None).await,
            Err(error) => return refresh_plugins(&server_dir, manifest, Some(error)).await,
        }
    };
    if target.version == manifest.mc_version && target.build <= manifest.paper_build {
        return refresh_plugins(&server_dir, manifest, None).await;
    }
    let mut backup = None;
    if target.version != manifest.mc_version {
        // Do not strand the last working client on an older protocol.
        if !super::main_client::channel_available(&target.version).await? {
            return refresh_plugins(
                &server_dir,
                manifest,
                Some("waiting_for_client_release".into()),
            )
            .await;
        }
        // Upgrading a world is one-way. Keep a copy first; without one, do not upgrade.
        backup = Some(backup_worlds(&server_dir, &manifest.mc_version)?);
    }
    let next = server_dir.join("paper.jar.next");
    paper::download_verified(
        &target.url,
        &next,
        target.size,
        paper::jar_limit(),
        Digest512Or256::Sha256(&target.sha256),
    )
    .await?;
    let plugins = install_plugins(
        &server_dir.join("plugins"),
        &target.version,
        &manifest.plugins,
    )
    .await?;
    std::fs::rename(&next, server_dir.join("paper.jar"))
        .map_err(|e| format!("server_write_failed: {e}"))?;
    let updated = Manifest {
        mc_version: target.version.clone(),
        paper_build: target.build,
        paper_sha256: target.sha256.clone(),
        java_major: target.java_major,
        plugins,
        ..manifest.clone()
    };
    write_manifest(&server_dir, &updated)?;
    let upgraded_from =
        (updated.mc_version != manifest.mc_version).then(|| manifest.mc_version.clone());
    if upgraded_from.is_some() {
        super::groups::set_world_version(paths, &updated.id, &updated.mc_version)?;
    }
    log::info!(
        "[hosted-server] Updated {} to Paper {} build {}",
        updated.id,
        updated.mc_version,
        updated.paper_build
    );
    Ok(UpdateOutcome {
        manifest: updated,
        warning: None,
        upgraded_from,
        backup,
    })
}

/// Copies the world folders to `backups/<time>-<version>/`. Links are refused, not followed.
fn backup_worlds(server_dir: &Path, version: &str) -> Result<String, String> {
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let name = format!("{stamp}-{version}");
    let dest_root = server_dir.join("backups").join(&name);
    let staging = server_dir.join("backups").join(format!(".partial-{name}"));
    std::fs::create_dir_all(&staging).map_err(|e| format!("backup_failed: {e}"))?;
    for world in WORLD_DIRS {
        let source = server_dir.join(world);
        match std::fs::symlink_metadata(&source) {
            Ok(meta) if meta.is_dir() => copy_tree(&source, &staging.join(world), 0)?,
            Ok(_) => return Err(format!("backup_failed: {world} is not a folder")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("backup_failed: {error}")),
        }
    }
    std::fs::rename(&staging, &dest_root).map_err(|e| format!("backup_failed: {e}"))?;
    Ok(name)
}

fn copy_tree(source: &Path, dest: &Path, depth: usize) -> Result<(), String> {
    if depth > 32 {
        return Err("backup_failed: folder nesting is too deep".into());
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("backup_failed: {e}"))?;
    for entry in std::fs::read_dir(source).map_err(|e| format!("backup_failed: {e}"))? {
        let entry = entry.map_err(|e| format!("backup_failed: {e}"))?;
        let kind = entry
            .file_type()
            .map_err(|e| format!("backup_failed: {e}"))?;
        let target = dest.join(entry.file_name());
        if kind.is_symlink() {
            return Err("backup_failed: the world contains a link".into());
        } else if kind.is_dir() {
            copy_tree(&entry.path(), &target, depth + 1)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|e| format!("backup_failed: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    pub(super) fn manifest(id: &str) -> Manifest {
        Manifest {
            format: FORMAT.into(),
            id: id.into(),
            group_id: uuid::Uuid::new_v4().to_string(),
            name: "いつもの村".into(),
            mc_version: "26.3".into(),
            fabric: None,
            paper_build: 263,
            paper_sha256: "0".repeat(64),
            java_major: 25,
            port: 0,
            memory_mb: 2048,
            plugins: vec![],
            eula_accepted_at: "2026-11-27T00:00:00Z".into(),
            created_at: "2026-11-27T00:00:00Z".into(),
        }
    }

    #[test]
    fn manifest_round_trips_and_list_reports_unreadable() -> TestResult {
        let dir_path = tempfile::tempdir()?;
        let paths = LauncherPaths::new(dir_path.path().to_path_buf());
        let id = uuid::Uuid::new_v4().to_string();
        let server = dir(&paths, &id)?;
        std::fs::create_dir_all(&server)?;
        let written = manifest(&id);
        write_manifest(&server, &written)?;
        assert_eq!(read_manifest(&paths, &id)?, written);
        let broken = uuid::Uuid::new_v4().to_string();
        std::fs::create_dir_all(dir(&paths, &broken)?)?;
        std::fs::write(dir(&paths, &broken)?.join(MANIFEST), b"{")?;
        std::fs::create_dir_all(root(&paths).join(".staging-x"))?;
        let listed = list(&paths)?;
        assert_eq!(listed.len(), 2);
        assert!(
            listed
                .iter()
                .any(|l| matches!(l, Listed::Unreadable { id, .. } if *id == broken))
        );
        Ok(())
    }

    #[test]
    fn rejects_invalid_manifests_and_ids() -> TestResult {
        let id = uuid::Uuid::new_v4().to_string();
        let mut bad = manifest(&id);
        bad.port = 80;
        assert!(validate(&bad).is_err());
        let mut bad = manifest(&id);
        bad.plugins.push(Plugin {
            game_versions: vec![],
            project: "evil".into(),
            version: "1".into(),
            file_name: "x.jar".into(),
            sha512: String::new(),
        });
        assert!(validate(&bad).is_err());
        let mut bad = manifest(&id);
        bad.plugins.push(Plugin {
            game_versions: vec![],
            project: "viaversion".into(),
            version: "1".into(),
            file_name: "../x.jar".into(),
            sha512: String::new(),
        });
        assert!(validate(&bad).is_err());
        assert!(dir(&LauncherPaths::new(PathBuf::from(".")), "../etc").is_err());
        Ok(())
    }

    #[tokio::test]
    async fn only_retire_verified_backwards() -> TestResult {
        use sha2::{Digest, Sha512};
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let mut server = manifest(&uuid::Uuid::new_v4().to_string());
        server.plugins.push(Plugin {
            game_versions: vec![],
            project: "viabackwards".into(),
            version: "5.13.0".into(),
            file_name: "ViaBackwards.jar".into(),
            sha512: hex::encode(Sha512::digest(b"managed")),
        });
        validate(&server)?;
        std::fs::create_dir(dir.join("plugins"))?;
        let jar = dir.join("plugins/ViaBackwards.jar");
        std::fs::write(&jar, b"edited")?;
        assert!(retire_backwards(dir, &mut server).is_err());
        assert_eq!(std::fs::read(&jar)?, b"edited");
        std::fs::write(&jar, b"managed")?;
        let mut interrupted = server.clone();
        retire_backwards(dir, &mut server)?;
        retire_backwards(dir, &mut interrupted)?;
        assert!(server.plugins.is_empty() && interrupted.plugins.is_empty());
        assert!(!jar.exists());
        assert_eq!(
            std::fs::read(jar.with_extension("jar.disabled"))?,
            b"managed"
        );
        Ok(())
    }

    #[tokio::test]
    async fn plugin_refresh_resumes_only_known_files() -> Result<(), String> {
        use sha2::{Digest, Sha512};
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let jar = dir.path().join("managed.jar");
        let release = paper::PluginRelease {
            game_versions: vec!["26.3".into(), "26.4.1".into()],
            project: "viaversion".into(),
            version: "5.13.2".into(),
            url: String::new(),
            sha512: hex::encode(Sha512::digest(b"updated")),
            file_name: "managed.jar".into(),
            size: 7,
        };
        let previous = [Plugin {
            game_versions: Vec::new(),
            project: release.project.clone(),
            file_name: release.file_name.clone(),
            version: "5.13.0".into(),
            sha512: hex::encode(Sha512::digest(b"previous")),
        }];
        std::fs::write(&jar, b"local").map_err(|e| e.to_string())?;
        assert_eq!(
            apply_releases(dir.path(), &[], vec![release.clone()])
                .await
                .err()
                .as_deref(),
            Some("plugin_filename_conflict")
        );
        assert_eq!(
            apply_releases(dir.path(), &previous, vec![release.clone()])
                .await
                .err()
                .as_deref(),
            Some("plugin_local_changes")
        );
        assert_eq!(std::fs::read(&jar).map_err(|e| e.to_string())?, b"local");
        std::fs::write(&jar, b"updated").map_err(|e| e.to_string())?;
        let updated = apply_releases(dir.path(), &previous, vec![release]).await?;
        assert!(updated.iter().any(|p| p.version == "5.13.2"));
        Ok(())
    }

    #[tokio::test]
    async fn create_requires_eula_consent() {
        let paths = LauncherPaths::new(PathBuf::from("unused"));
        let group = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            create(&paths, &group, "a", 2048, false)
                .await
                .err()
                .as_deref(),
            Some("eula_required")
        );
    }

    #[test]
    fn properties_are_loopback_and_escape_the_motd() {
        let text = properties("村\\n§a", 25570);
        assert!(text.contains("server-ip=127.0.0.1\n"));
        assert!(text.contains("server-port=25570\n"));
        assert!(text.contains("white-list=true\n"));
        assert!(text.contains("motd=\\u6751na\n"));
    }

    #[test]
    fn backup_copies_worlds_and_refuses_nothing_else() -> TestResult {
        let dir_path = tempfile::tempdir()?;
        let server = dir_path.path();
        std::fs::create_dir_all(server.join("world/region"))?;
        std::fs::write(server.join("world/level.dat"), b"level")?;
        std::fs::write(server.join("world/region/r.0.0.mca"), b"region")?;
        let name = backup_worlds(server, "26.3")?;
        let copied = server.join("backups").join(&name).join("world");
        assert_eq!(std::fs::read(copied.join("level.dat"))?, b"level");
        assert_eq!(std::fs::read(copied.join("region/r.0.0.mca"))?, b"region");
        assert!(server.join("world/level.dat").exists());
        Ok(())
    }
}
