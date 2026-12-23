use super::{Manifest, fabric_plan::SERVER_MODS, paper};
use crate::core::{groups, managed_fs, paths::LauncherPaths};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Installation {
    loader: String,
    artifacts: BTreeMap<String, String>,
}

impl Installation {
    pub(super) fn validate(&self, manifest: &Manifest) -> Result<(), String> {
        if manifest.mc_version.split('.').next() != Some("26")
            || manifest.java_major != 25
            || manifest.paper_build != 0
            || !manifest.paper_sha256.is_empty()
            || !manifest.plugins.is_empty()
            || self.loader.is_empty()
            || !self.artifacts.contains_key("fabric-server-launch.jar")
            || !self.artifacts.contains_key("server.jar")
            || !self.artifacts.contains_key("mods/hikyou-presence.jar")
            || SERVER_MODS
                .iter()
                .any(|(project, _)| !self.artifacts.contains_key(&format!("mods/{project}.jar")))
        {
            return Err("invalid_fabric_installation".into());
        }
        for (path, hash) in &self.artifacts {
            if path.contains(['\\', ':'])
                || path.split('/').any(|p| matches!(p, "" | "." | ".."))
                || !path.ends_with(".jar")
                || hash.len() != 64
                || !hash.bytes().all(|c| c.is_ascii_hexdigit())
            {
                return Err("invalid_fabric_artifact".into());
            }
        }
        Ok(())
    }

    pub(super) fn verify(&self, root: &cap_std::fs::Dir) -> Result<(), String> {
        use std::io::Read;
        let mut properties = Vec::new();
        managed_fs::read_file(root, Path::new("server.properties"))?
            .take(65537)
            .read_to_end(&mut properties)
            .map_err(|_| "server_properties_unreadable")?;
        check_binding(&properties)?;
        let mods = managed_fs::directory(root, Path::new("mods"), false)?;
        for entry in mods.entries().map_err(|e| e.to_string())? {
            let name = entry
                .map_err(|e| e.to_string())?
                .file_name()
                .into_string()
                .map_err(|_| "invalid_mod_name")?;
            if !self.artifacts.contains_key(&format!("mods/{name}")) {
                return Err("unmanaged_fabric_mod".into());
            }
        }
        for (path, hash) in &self.artifacts {
            paper::verify_installed(
                root,
                Path::new(path),
                paper::jar_limit(),
                paper::Digest512Or256::Sha256(hash),
            )?;
        }
        Ok(())
    }
}

/// Offline registration only. Never replace the source world or its client binding.
pub fn register_copy(root: PathBuf, id: &str) -> Result<(), String> {
    let paths = LauncherPaths::new(root);
    let m = super::read_manifest(&paths, id)?;
    let dir = managed_fs::root(&super::dir(&paths, id)?)?;
    m.fabric
        .as_ref()
        .ok_or("expected_fabric_copy")?
        .verify(&dir)?;
    managed_fs::read_file(&dir, Path::new("world/level.dat"))?;
    if groups::list(&paths)?
        .iter()
        .any(|g| g.id == m.group_id && g.worlds.iter().any(|w| w.id == m.id && w.hosted_here))
    {
        return groups::set_world_version(&paths, &m.id, &m.mc_version);
    }
    groups::add_world(
        &paths,
        &m.group_id,
        groups::World {
            id: m.id,
            name: m.name,
            mc_version: m.mc_version,
            hosted_here: true,
            address: None,
            client_profile_id: None,
            client_template_revision: None,
            last_selected_at: None,
        },
    )?;
    Ok(())
}

fn check_binding(bytes: &[u8]) -> Result<(), String> {
    let mut settings = BTreeMap::new();
    let text = String::from_utf8_lossy(bytes);
    if bytes.len() > 65536 {
        return Err("server_properties_oversized".into());
    }
    for line in text.lines().map(str::trim_start) {
        if line.is_empty() || line.starts_with(['#', '!']) {
            continue;
        }
        let (key, value) = line.split_once('=').ok_or("ambiguous_server_properties")?;
        if !key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
            || line.contains('\r')
            || line.ends_with('\\')
            || settings.insert(key, value).is_some()
        {
            return Err("ambiguous_server_properties".into());
        }
    }
    for (key, value) in [
        ("server-ip", "127.0.0.1"),
        ("online-mode", "true"),
        ("enable-query", "false"),
        ("enable-rcon", "false"),
    ] {
        if settings.get(key) != Some(&value) {
            return Err("unsafe_fabric_binding".into());
        }
    }
    if settings
        .get("management-server-enabled")
        .is_some_and(|v| *v != "false")
    {
        return Err("unsafe_fabric_binding".into());
    }
    Ok(())
}

#[test]
fn fabric_requires_unambiguous_local_binding() -> Result<(), String> {
    let ok = "server-ip=127.0.0.1\nonline-mode=true\nenable-query=false\nenable-rcon=false\n";
    check_binding(ok.as_bytes())?;
    for extra in [
        "server-ip=",
        "server-ip:0.0.0.0",
        "server-\\u0069p=",
        "management-server-enabled=true",
    ] {
        assert!(check_binding(format!("{ok}{extra}").as_bytes()).is_err());
    }
    Ok(())
}
