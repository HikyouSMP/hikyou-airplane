//! Standard multiplayer clients have an independent namespace. Never infer
//! ownership from the presence (or absence) of an accessible folder.
use super::{
    managed_fs as fs,
    mods::runtime as mod_runtime,
    paths::LauncherPaths,
    profile::{self, Profile},
    running_processes,
};
use cap_std::fs::Dir;
use std::{io, path::Path};
use uuid::Uuid;

mod channel;
pub(crate) use channel::{VIA, available as channel_available, eligible_release, require_via};
pub(crate) mod options;
mod rotation;
mod slots;
pub(super) use slots::{publish, slot};

pub(super) const CURRENT: &str = "current";
pub(super) const PREVIOUS: &str = "previous";
const SLOT_PAIRS: [(&str, &str); 2] = [(CURRENT, "latest"), (PREVIOUS, "old")];
pub(crate) fn named_slot(name: &str) -> bool {
    SLOT_PAIRS
        .iter()
        .any(|&(role, legacy)| name == role || name == legacy)
}

pub const VERSIONS: &str = "client";
#[cfg(test)]
mod tests;
pub static CREATION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// Application-defined UUIDv8, with the HK namespace. Legacy IDs are random v4.
pub fn owns(id: &str) -> bool {
    Uuid::parse_str(id).is_ok_and(|u| u.get_version_num() == 8 && u.as_bytes().starts_with(b"HK"))
}
pub fn pack(id: &str) -> bool {
    Uuid::parse_str(id).is_ok_and(|u| u.get_version_num() == 8 && u.as_bytes().starts_with(b"MP"))
}
fn scoped_id(namespace: &[u8; 2]) -> String {
    let mut bytes = *Uuid::new_v4().as_bytes();
    bytes[..2].copy_from_slice(namespace);
    bytes[6] = (bytes[6] & 15) | 128;
    Uuid::from_bytes(bytes).to_string()
}
pub fn allocate_pack(paths: &LauncherPaths) -> Result<String, String> {
    let id = scoped_id(b"MP");
    let root = fs::root(&paths.root())?;
    let pack = Path::new("hosted-servers/modpacks").join(&id);
    if fs::inspect(&root, &pack)?.is_some() {
        return Err("pack_target_exists".into());
    }
    for part in ["client", "server"] {
        fs::directory(&root, &pack.join(part), true)?;
    }
    Ok(id)
}
pub fn designate(profile: &mut Profile, revision: String) {
    profile.id = scoped_id(b"HK");
    profile.main_revision = Some(revision);
    profile.name = format!("Minecraft {}", profile.mc_version);
}

pub(super) fn layout(paths: &LauncherPaths) -> Result<(), String> {
    let root = fs::root_or_create(&paths.root())?;
    for folder in [
        VERSIONS,
        "profiles/smart-profiles",
        "hosted-servers/modpacks",
    ] {
        fs::directory(&root, Path::new(folder), true)?;
    }
    slots::normalize(paths, None)?;
    Ok(())
}

fn copy_tree(src: &Dir, dst: &Dir, path: &Path, depth: u8, left: &mut usize) -> Result<(), String> {
    if depth > 64 || *left == 0 {
        return Err("client_copy_limit".into());
    }
    *left -= 1;
    let Some(meta) = fs::inspect(src, path)? else {
        return Ok(());
    };
    if meta.is_dir() {
        let dir = fs::directory(src, path, false)?;
        fs::directory(dst, path, true)?;
        for entry in dir.entries().map_err(|e| e.to_string())? {
            let name = entry.map_err(|e| e.to_string())?.file_name();
            if name == "session.lock" {
                continue;
            }
            copy_tree(src, dst, &path.join(name), depth + 1, left)?;
        }
        return Ok(());
    }
    let mut input = fs::read_file(src, path)?;
    fs::write_with(dst, path, false, |file| {
        let count = io::copy(&mut input, file).map_err(|e| e.to_string())?;
        if count != meta.len() {
            return Err("client_source_changed".into());
        }
        Ok(())
    })
}

fn copy_game(paths: &LauncherPaths, source: &str, target: &str) -> Result<(), String> {
    let root = fs::root(&paths.root())?;
    let source_dir = profile::relative_dir(&paths.root(), source)?;
    let target_dir = profile::relative_dir(&paths.root(), target)?;
    let src = fs::directory(&root, &source_dir.join(".minecraft"), false)?;
    if fs::inspect(&root, &target_dir.join(".minecraft"))?.is_some() {
        return Err("client_target_exists".into());
    }
    let dst = fs::directory(&root, &target_dir.join(".minecraft"), true)?;
    let mut left = 500_000;
    let carry = [
        "options.txt",
        "optionsof.txt",
        "optionsshaders.txt",
        "servers.dat",
        "resourcepacks",
        "shaderpacks",
        "config",
        "defaultconfigs",
        "saves",
        "screenshots",
        "schematics",
        "XaeroWaypoints",
        "XaeroWorldMap",
        "journeymap",
    ];
    for path in carry {
        copy_tree(&src, &dst, Path::new(path), 0, &mut left)?;
    }
    // Executables are not configuration. Preserve local objects outside the
    // loader's scan path; the new intent resolves compatible managed jars.
    let old = fs::directory(&root, &source_dir, false)?;
    let new = fs::directory(&root, &target_dir, false)?;
    copy_tree(&old, &new, Path::new("imported"), 0, &mut left)?;
    for entry in src.entries().map_err(|e| e.to_string())? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        if let Some(value) = name.to_str()
            && (carry.contains(&value) || matches!(value, "logs" | "crash-reports"))
        {
            continue;
        }
        let backup = fs::directory(&new, &Path::new("imported").join(source), true)?;
        copy_tree(&src, &backup, Path::new(&name), 0, &mut left)?;
    }
    if owns(source) {
        rotation::record(&root, &old, &new, source, target)?;
    }
    Ok(())
}

async fn idle(paths: &LauncherPaths, id: &str) -> Result<(), String> {
    if running_processes::is_active(id) || mod_runtime::surviving_game(paths, id, false).await? {
        return Err("close_minecraft_before_client_update".into());
    }
    Ok(())
}

// Never treat a corrupt client as an empty catalogue on update or rotation.
fn catalog(paths: &LauncherPaths) -> Result<Vec<Profile>, String> {
    use std::io::Read;
    let root = fs::root(&paths.root())?;
    let versions = fs::directory(&root, Path::new(VERSIONS), false)?;
    let mut result = Vec::new();
    for entry in versions.entries().map_err(|e| e.to_string())? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        let id = name.to_str().ok_or("invalid_client_directory")?;
        // The old layout placed its archive beside versions, not inside it.
        // Never enumerate, rotate or delete that historical data.
        if id == "archive" {
            fs::directory(&versions, Path::new(id), false)?;
            continue;
        }
        let named = named_slot(id);
        if !named && !owns(id) {
            return Err("invalid_client_directory".into());
        }
        let json = Path::new(id).join("profile.json");
        if fs::inspect(&versions, &json)?.is_none() {
            if named {
                return Err("invalid_client_metadata".into());
            }
            continue;
        }
        let file = fs::read_file(&versions, &json)?;
        if file.metadata().map_err(|e| e.to_string())?.len() > 1_048_576 {
            return Err("client_metadata_limit".into());
        }
        let p: Profile =
            serde_json::from_reader(file.take(1_048_577)).map_err(|_| "invalid_client_metadata")?;
        if (!named && p.id != id)
            || !owns(&p.id)
            || p.main_revision.as_deref().is_none_or(str::is_empty)
            || p.loader != "fabric"
        {
            return Err("main_client_mismatch".into());
        }
        if result.iter().any(|other: &Profile| other.id == p.id) {
            return Err("client_layout_conflict".into());
        }
        result.push(p);
    }
    Ok(result)
}

pub async fn inherit(paths: &LauncherPaths, next: &mut Profile) -> Result<(), String> {
    let root = fs::root(&paths.root())?;
    fs::directory(&root, Path::new(VERSIONS), true)?;
    let clients = catalog(paths)?;
    if clients
        .iter()
        .any(|p| p.mc_version == next.mc_version && p.main_revision == next.main_revision)
    {
        return Err("client_already_created_retry".into());
    }
    // World bindings are references, not proof that a copy source still exists.
    let Some(source) = clients
        .iter()
        .max_by_key(|p| (p.last_launched_at, p.created_at))
    else {
        return Ok(());
    };
    profile::validate_profile_id(&source.id)?;
    let _guard = mod_runtime::edit_guard(paths, &source.id).await?;
    let _lease = mod_runtime::play_lease(paths, &source.id)?;
    idle(paths, &source.id).await?;
    next.memory_mb = source.memory_mb;
    next.window_w = source.window_w;
    next.window_h = source.window_h;
    let (paths, id, target) = (paths.clone(), source.id.clone(), next.id.clone());
    tokio::task::spawn_blocking(move || copy_game(&paths, &id, &target))
        .await
        .map_err(|e| e.to_string())?
}

pub use rotation::retain;
