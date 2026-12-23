//! Local groups (v2 MVP). Groups live only on this device until a sync service exists.
//!
//! Owner of `state/groups/groups.json`. A missing file means "no groups yet"; an
//! unreadable or malformed file blocks every change so it is never silently replaced.
use crate::core::paths::LauncherPaths;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Mutex};

const FORMAT: u32 = 1;
const MAX_BYTES: u64 = 1024 * 1024;
const MAX_GROUPS: usize = 64;
const MAX_MEMBERS: usize = 200;
const MAX_WORLDS: usize = 16;
const MAX_NAME_CHARS: usize = 40;

/// Serializes read-modify-write cycles within this process.
static WRITE: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    Manager,
    Member,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Member {
    pub name: String,
    pub uuid: Option<String>,
    /// Recorded only. Roles are not enforced until groups are synced by a backend service.
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct World {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    /// True when this device hosts the world (`hosted-servers/<id>`).
    pub hosted_here: bool,
    /// Join address for worlds hosted elsewhere (`host:port`). Hosted worlds use loopback.
    pub address: Option<String>,
    /// Local client profile used to join this world. Never deleted by group code.
    pub client_profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_template_revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_selected_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub members: Vec<Member>,
    pub worlds: Vec<World>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Store {
    format: u32,
    groups: Vec<Group>,
}

fn file(paths: &LauncherPaths) -> PathBuf {
    paths.state_dir().join("groups").join("groups.json")
}

fn load(paths: &LauncherPaths) -> Result<Store, String> {
    let path = file(paths);
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Store {
                format: FORMAT,
                groups: Vec::new(),
            });
        }
        Err(error) => return Err(format!("groups_unreadable: {error}")),
    };
    if !meta.is_file() {
        return Err("groups_unreadable: not a regular file".into());
    }
    if meta.len() > MAX_BYTES {
        return Err("groups_unreadable: file is too large".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("groups_unreadable: {e}"))?;
    let store: Store =
        serde_json::from_slice(&bytes).map_err(|e| format!("groups_corrupt: {e}"))?;
    if store.format != FORMAT {
        return Err(format!("groups_unsupported_format: {}", store.format));
    }
    validate_store(&store)?;
    Ok(store)
}

fn save(paths: &LauncherPaths, store: &Store) -> Result<(), String> {
    validate_store(store)?;
    let path = file(paths);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("groups_write_failed: {e}"))?;
    }
    let bytes = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    crate::core::atomic_file::write(&path, &bytes)
}

fn mutate<T>(
    paths: &LauncherPaths,
    change: impl FnOnce(&mut Store) -> Result<T, String>,
) -> Result<T, String> {
    let _guard = WRITE
        .lock()
        .map_err(|_| "groups_lock_poisoned".to_string())?;
    let mut store = load(paths)?;
    let value = change(&mut store)?;
    save(paths, &store)?;
    Ok(value)
}

pub fn list(paths: &LauncherPaths) -> Result<Vec<Group>, String> {
    Ok(load(paths)?.groups)
}

pub fn create(paths: &LauncherPaths, name: &str, owner: Member) -> Result<Group, String> {
    let name = clean_name(name)?;
    validate_member(&owner)?;
    mutate(paths, |store| {
        if store.groups.len() >= MAX_GROUPS {
            return Err("groups_limit".into());
        }
        let group = Group {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            created_at: Utc::now(),
            members: vec![Member {
                role: Role::Owner,
                ..owner
            }],
            worlds: Vec::new(),
        };
        store.groups.push(group.clone());
        Ok(group)
    })
}

pub fn rename(paths: &LauncherPaths, group_id: &str, name: &str) -> Result<Group, String> {
    let name = clean_name(name)?;
    mutate(paths, |store| {
        let group = find_mut(store, group_id)?;
        group.name = name;
        Ok(group.clone())
    })
}

pub fn add_world(paths: &LauncherPaths, group_id: &str, world: World) -> Result<Group, String> {
    validate_world(&world)?;
    mutate(paths, |store| {
        let group = find_mut(store, group_id)?;
        if group.worlds.iter().any(|w| w.id == world.id) {
            return Err("world_already_in_group".into());
        }
        if group.worlds.len() >= MAX_WORLDS {
            return Err("worlds_limit".into());
        }
        group.worlds.push(world);
        Ok(group.clone())
    })
}

pub fn set_client_profile(
    paths: &LauncherPaths,
    group_id: &str,
    world_id: &str,
    profile_id: &str,
    mc_version: &str,
    revision: &str,
) -> Result<Group, String> {
    if !crate::core::main_client::owns(profile_id) {
        return Err("main_client_required".into());
    }
    let root = crate::core::managed_fs::root(&paths.root())?;
    let path = crate::core::profile::relative_dir(&paths.root(), profile_id)?.join("profile.json");
    let client: crate::core::profile::Profile =
        serde_json::from_reader(crate::core::managed_fs::read_file(&root, &path)?)
            .map_err(|e| e.to_string())?;
    let intent = crate::core::mods::intent::load(&paths.root(), profile_id)?
        .ok_or("main_client_intent_missing")?;
    let expected = crate::core::mods::template::client_revision(revision, &intent)?;
    if client.id != profile_id
        || client.main_revision.as_deref() != Some(expected.as_str())
        || client.loader != "fabric"
    {
        return Err("main_client_mismatch".into());
    }
    validate_version(mc_version)?;
    if crate::core::mods::template::snapshot(paths)?.revision != revision {
        return Err("template_preview_changed".into());
    }
    mutate(paths, |store| {
        let group = find_mut(store, group_id)?;
        let world = group
            .worlds
            .iter_mut()
            .find(|w| w.id == world_id)
            .ok_or("world_not_found")?;
        world.last_selected_at = Some(Utc::now());
        world.client_profile_id = Some(profile_id.to_string());
        world.client_template_revision = Some(revision.to_string());
        world.mc_version = mc_version.to_string();
        Ok(group.clone())
    })
}

/// Updates the Minecraft version of a world hosted here after its server was upgraded.
pub fn set_world_version(
    paths: &LauncherPaths,
    world_id: &str,
    mc_version: &str,
) -> Result<(), String> {
    validate_version(mc_version)?;
    mutate(paths, |store| {
        for group in &mut store.groups {
            for world in group.worlds.iter_mut().filter(|w| w.id == world_id) {
                world.mc_version = mc_version.to_string();
            }
        }
        Ok(())
    })
}

/// Joins (or updates) a group from a verified invite. Existing members and worlds are kept.
pub fn accept_invite(
    paths: &LauncherPaths,
    invite: &crate::core::invite::Invite,
    me: Option<Member>,
) -> Result<Group, String> {
    let world = World {
        id: invite.world.id.clone(),
        name: clean_name(&invite.world.name)?,
        mc_version: invite.world.mc_version.clone(),
        hosted_here: false,
        address: invite.world.address.clone(),
        client_profile_id: None,
        client_template_revision: None,
        last_selected_at: None,
    };
    validate_world(&world)?;
    let mut incoming: Vec<Member> = invite
        .members
        .iter()
        .map(|m| Member {
            name: m.name.clone(),
            uuid: m.uuid.clone(),
            role: Role::Member,
        })
        .collect();
    if let Some(me) = me {
        validate_member(&me)?;
        incoming.push(Member {
            role: Role::Member,
            ..me
        });
    }
    for member in &incoming {
        validate_member(member)?;
    }
    let group_name = clean_name(&invite.group.name)?;
    mutate(paths, |store| {
        if store.groups.iter().any(|g| {
            (g.id == invite.group.id && g.worlds.iter().any(|w| w.hosted_here))
                || g.worlds.iter().any(|w| {
                    w.id == world.id
                        && (g.id != invite.group.id || w.hosted_here || w.address.is_some())
                })
        }) {
            return Err("invite_world_conflict".into());
        }
        if !store.groups.iter().any(|g| g.id == invite.group.id) {
            if store.groups.len() >= MAX_GROUPS {
                return Err("groups_limit".into());
            }
            store.groups.push(Group {
                id: invite.group.id.clone(),
                name: group_name,
                created_at: Utc::now(),
                members: Vec::new(),
                worlds: Vec::new(),
            });
        }
        let group = find_mut(store, &invite.group.id)?;
        for member in incoming {
            let known = group.members.iter().any(|m| {
                m.name.eq_ignore_ascii_case(&member.name)
                    || (m.uuid.is_some() && m.uuid == member.uuid)
            });
            if !known && group.members.len() < MAX_MEMBERS {
                group.members.push(member);
            }
        }
        let room = group.worlds.len() < MAX_WORLDS;
        match group.worlds.iter_mut().find(|w| w.id == world.id) {
            // The local host keeps its own record; a remote world gets the newer address/version.
            Some(existing) if !existing.hosted_here => {
                existing.address = world.address.clone();
                existing.mc_version = world.mc_version.clone();
            }
            Some(_) => {}
            None if room => group.worlds.push(world),
            None => return Err("worlds_limit".into()),
        }
        Ok(group.clone())
    })
}

fn find_mut<'a>(store: &'a mut Store, group_id: &str) -> Result<&'a mut Group, String> {
    store
        .groups
        .iter_mut()
        .find(|g| g.id == group_id)
        .ok_or_else(|| "group_not_found".to_string())
}

pub(crate) fn clean_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err("invalid_name".into());
    }
    Ok(name.to_string())
}

pub(crate) fn validate_player_name(name: &str) -> Result<(), String> {
    let ok = (1..=16).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if ok {
        Ok(())
    } else {
        Err("invalid_player_name".into())
    }
}

pub(crate) fn validate_uuid(uuid: &str) -> Result<(), String> {
    uuid::Uuid::parse_str(uuid)
        .map(|_| ())
        .map_err(|_| "invalid_player_uuid".into())
}

pub(crate) fn validate_version(version: &str) -> Result<(), String> {
    let ok = (1..=32).contains(&version.len())
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b));
    if ok {
        Ok(())
    } else {
        Err("invalid_minecraft_version".into())
    }
}

fn validate_member(member: &Member) -> Result<(), String> {
    validate_player_name(&member.name)?;
    if let Some(uuid) = &member.uuid {
        validate_uuid(uuid)?;
    }
    Ok(())
}

fn validate_world(world: &World) -> Result<(), String> {
    uuid::Uuid::parse_str(&world.id).map_err(|_| "invalid_world_id")?;
    clean_name(&world.name)?;
    validate_version(&world.mc_version)?;
    if let Some(address) = &world.address {
        crate::core::invite::validate_address(address)?;
    }
    if let Some(profile) = &world.client_profile_id {
        crate::core::profile::validate_profile_ref(profile)?;
    }
    Ok(())
}

fn validate_store(store: &Store) -> Result<(), String> {
    if store.groups.len() > MAX_GROUPS {
        return Err("groups_corrupt: too many groups".into());
    }
    for group in &store.groups {
        uuid::Uuid::parse_str(&group.id).map_err(|_| "groups_corrupt: invalid group id")?;
        clean_name(&group.name).map_err(|_| "groups_corrupt: invalid group name")?;
        if group.members.len() > MAX_MEMBERS || group.worlds.len() > MAX_WORLDS {
            return Err("groups_corrupt: group is too large".into());
        }
        for member in &group.members {
            validate_member(member).map_err(|e| format!("groups_corrupt: {e}"))?;
        }
        for world in &group.worlds {
            validate_world(world).map_err(|e| format!("groups_corrupt: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn me() -> Member {
        Member {
            name: "Steve_1".into(),
            uuid: None,
            role: Role::Member,
        }
    }

    fn world(id: &str) -> World {
        World {
            id: id.into(),
            name: "いつもの村".into(),
            mc_version: "26.3".into(),
            hosted_here: true,
            address: None,
            client_profile_id: None,
            client_template_revision: None,
            last_selected_at: None,
        }
    }

    #[test]
    fn missing_file_is_empty_and_create_persists() -> TestResult {
        let dir = tempfile::tempdir()?;
        let paths = LauncherPaths::new(dir.path().to_path_buf());
        assert!(list(&paths)?.is_empty());
        let group = create(&paths, "  友達  ", me())?;
        assert_eq!(group.name, "友達");
        assert_eq!(group.members[0].role, Role::Owner);
        let id = uuid::Uuid::new_v4().to_string();
        add_world(&paths, &group.id, world(&id))?;
        let listed = list(&paths)?;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].worlds[0].id, id);
        assert!(add_world(&paths, &group.id, world(&id)).is_err());
        Ok(())
    }

    #[test]
    fn corrupt_file_blocks_changes_and_is_kept() -> TestResult {
        let dir = tempfile::tempdir()?;
        let paths = LauncherPaths::new(dir.path().to_path_buf());
        let path = file(&paths);
        std::fs::create_dir_all(path.parent().ok_or("no parent")?)?;
        std::fs::write(&path, b"{not json")?;
        assert!(list(&paths).is_err());
        assert!(create(&paths, "a", me()).is_err());
        assert_eq!(std::fs::read(&path)?, b"{not json");
        Ok(())
    }

    #[test]
    fn rejects_invalid_names_and_members() -> TestResult {
        let dir = tempfile::tempdir()?;
        let paths = LauncherPaths::new(dir.path().to_path_buf());
        assert!(create(&paths, "", me()).is_err());
        assert!(create(&paths, &"x".repeat(41), me()).is_err());
        assert!(create(&paths, "a\u{7}", me()).is_err());
        let bad = Member {
            name: "bad name".into(),
            uuid: None,
            role: Role::Member,
        };
        assert!(create(&paths, "a", bad).is_err());
        Ok(())
    }
}
