//! The signed-in local owner may admit themselves or one named guest through Paper.
use super::super::{
    groups::{Group, Member, Role},
    managed_fs,
    paths::LauncherPaths,
};
use cap_std::fs::Dir;
use serde::Deserialize;
use std::{io::Read, path::Path, time::Duration};
use uuid::Uuid;

fn owner(group: &Group, server: &str, account: &Member) -> Option<Uuid> {
    if !group.worlds.iter().any(|w| w.hosted_here && w.id == server) {
        return None;
    }
    group_owner(group, account)
}

pub(crate) fn group_owner(group: &Group, account: &Member) -> Option<Uuid> {
    let uuid = Uuid::parse_str(account.uuid.as_deref()?).ok()?;
    group
        .members
        .iter()
        .any(|member| {
            member.role == Role::Owner
                && member.uuid.as_deref().and_then(|s| Uuid::parse_str(s).ok()) == Some(uuid)
        })
        .then_some(uuid)
}

fn read(dir: &Dir, name: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    managed_fs::read_file(dir, Path::new(name))?
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "server_access_unreadable")?;
    if bytes.len() > 1024 * 1024 {
        return Err("server_access_oversized".into());
    }
    Ok(bytes)
}

#[derive(serde::Serialize, Default)]
pub struct Player {
    name: String,
    uuid: String,
    op: bool,
    allowed: bool,
    banned: bool,
}

// Only trust Paper's canonical, unambiguous serialization. Not a live reading.
pub fn saved_whitelist(path: &Path) -> Result<Option<bool>, String> {
    let dir = managed_fs::root(path)?;
    if managed_fs::inspect(&dir, Path::new("server.properties"))?.is_none() {
        return Ok(None);
    }
    let data = read(&dir, "server.properties")?;
    Ok(parse_whitelist(&String::from_utf8_lossy(&data)))
}

fn parse_whitelist(properties: &str) -> Option<bool> {
    let mut setting = None;
    for line in properties.lines().map(str::trim) {
        if line.starts_with(['#', '!']) {
            continue;
        }
        if line.ends_with('\\') || line.split(['=', ':', ' ']).next()?.contains('\\') {
            return None;
        }
        if line.starts_with("white-list") {
            if setting.is_some() {
                return None;
            }
            setting = Some(line.strip_prefix("white-list=")?.parse().ok()?);
        }
    }
    setting
}

#[test]
fn whitelist_setting_is_not_enforcement_or_an_assumed_default() {
    assert_eq!(
        parse_whitelist("enforce-whitelist=false\r\nwhite-list=true"),
        Some(true)
    );
    assert_eq!(parse_whitelist("white-list=false"), Some(false));
    assert_eq!(parse_whitelist("#white-list=true"), None);
    assert_eq!(parse_whitelist("white-list=true\nwhite-list=false"), None);
    assert_eq!(parse_whitelist("white-list=1"), None);
}

pub fn roster(path: &Path) -> Result<Vec<Player>, String> {
    #[derive(Deserialize)]
    struct Record {
        name: String,
        uuid: Uuid,
    }
    let dir = managed_fs::root(path)?;
    let mut players = std::collections::BTreeMap::<Uuid, Player>::new();
    for file in ["whitelist.json", "ops.json", "banned-players.json"] {
        if managed_fs::inspect(&dir, Path::new(file))?.is_none() {
            continue;
        }
        let records: Vec<Record> = serde_json::from_slice(&read(&dir, file)?)
            .map_err(|_| format!("invalid roster: {file}"))?;
        for record in records {
            super::super::groups::validate_player_name(&record.name)?;
            let player = players.entry(record.uuid).or_insert_with(|| Player {
                name: record.name,
                uuid: record.uuid.to_string(),
                ..Default::default()
            });
            match file {
                "ops.json" => player.op = true,
                "whitelist.json" => player.allowed = true,
                _ => player.banned = true,
            }
        }
    }
    Ok(players.into_values().collect())
}

#[test]
fn roster_merges_by_uuid_and_rejects_bad_files() -> Result<(), Box<dyn std::error::Error>> {
    let folder = tempfile::tempdir()?;
    let data = serde_json::to_vec(&serde_json::json!([{"uuid":Uuid::new_v4(),"name":"Sky"}]))?;
    for file in ["whitelist.json", "ops.json"] {
        std::fs::write(folder.path().join(file), &data)?;
    }
    let list = roster(folder.path())?;
    assert!(matches!(list.as_slice(),[p] if p.op && p.allowed && !p.banned));
    std::fs::write(folder.path().join("ops.json"), b"invalid")?;
    assert!(roster(folder.path()).is_err());
    Ok(())
}

fn admitted(dir: &Dir, expected: Uuid) -> Result<bool, String> {
    #[derive(Deserialize)]
    struct Entry {
        uuid: Uuid,
    }
    if managed_fs::inspect(dir, Path::new("whitelist.json"))?.is_none() {
        return Ok(false);
    }
    let entries: Vec<Entry> = serde_json::from_slice(&read(dir, "whitelist.json")?)
        .map_err(|_| "server_whitelist_invalid")?;
    Ok(entries.iter().any(|entry| entry.uuid == expected))
}

#[derive(Deserialize)]
struct Identity {
    id: Uuid,
    name: String,
}

async fn current_identity(owner_id: Uuid, guest: Option<&str>) -> Result<Identity, String> {
    let url = match guest {
        None => format!(
            "https://sessionserver.mojang.com/session/minecraft/profile/{}",
            owner_id.simple()
        ),
        Some(name) => {
            super::super::groups::validate_player_name(name)?;
            format!("https://api.minecraftservices.com/minecraft/profile/lookup/name/{name}")
        }
    };
    let mut response = crate::http::client()?
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| "minecraft_identity_unavailable")?;
    if !response.status().is_success() {
        return Err("minecraft_identity_unavailable".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "minecraft_identity_unavailable")?
    {
        if bytes.len() + chunk.len() > 64 * 1024 {
            return Err("minecraft_identity_invalid".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let identity: Identity =
        serde_json::from_slice(&bytes).map_err(|_| "minecraft_identity_invalid")?;
    if guest.map_or(identity.id != owner_id, |name| {
        !name.eq_ignore_ascii_case(&identity.name)
    }) {
        return Err("minecraft_identity_invalid".into());
    }
    Ok(identity)
}

// No namespace: Fabric rejects the Bukkit-only `minecraft:` prefix.
fn allow_command(name: &str) -> Result<String, String> {
    super::super::groups::validate_player_name(name)?;
    Ok(format!("whitelist add {name}"))
}

pub async fn prepare(
    paths: &LauncherPaths,
    server: &str,
    account: &Member,
    guest: Option<&str>,
) -> Result<(), String> {
    let manifest = super::read_manifest(paths, server)?;
    let groups = super::super::groups::list(paths)?;
    let group = groups
        .iter()
        .find(|g| g.id == manifest.group_id)
        .ok_or("group_not_found")?;
    let root = managed_fs::root(&paths.root())?;
    let dir = managed_fs::directory(&root, Path::new(&format!("hosted-servers/{server}")), false)?;
    if super::runtime::state(server) != super::runtime::State::Running {
        return Err("server_not_running".into());
    }
    let Some(uuid) = owner(group, server, account) else {
        if guest.is_some() {
            return Err("server_owner_required".into());
        }
        let uuid = account
            .uuid
            .as_deref()
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or("server_admission_unconfirmed")?;
        return if admitted(&dir, uuid)? {
            Ok(())
        } else {
            Err("server_admission_unconfirmed".into())
        };
    };
    if guest.is_none() && admitted(&dir, uuid)? {
        return Ok(());
    }
    let identity = current_identity(uuid, guest).await?;
    if admitted(&dir, identity.id)? {
        return Ok(());
    }
    let command = allow_command(&identity.name)?;
    super::runtime::command(server, &command).await?;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if admitted(&dir, identity.id)? {
            return Ok(());
        }
    }
    Err("server_admission_unconfirmed".into())
}

#[test]
fn only_one_literal_player_can_be_added() {
    assert_eq!(
        allow_command("Player_1").as_deref(),
        Ok("whitelist add Player_1")
    );
    for invalid in ["", "@a", "a b", "user\nstop", "user/2", "abcdefghijklmnopq"] {
        assert!(allow_command(invalid).is_err());
    }
}

#[test]
fn authority_requires_matching_local_world_and_owner_uuid() {
    use super::super::groups::World;
    let id = Uuid::new_v4();
    let mut account = Member {
        uuid: Some(id.simple().to_string()),
        name: "Owner".into(),
        role: Role::Member,
    };
    let mut group = Group {
        id: "group".into(),
        name: "group".into(),
        created_at: chrono::Utc::now(),
        members: vec![Member {
            uuid: Some(id.to_string()),
            name: "OldName".into(),
            role: Role::Owner,
        }],
        worlds: vec![World {
            id: "world".into(),
            name: "world".into(),
            hosted_here: true,
            mc_version: "26.3".into(),
            address: None,
            client_profile_id: None,
            client_template_revision: None,
            last_selected_at: None,
        }],
    };
    assert_eq!(owner(&group, "world", &account), Some(id));
    assert_eq!(owner(&group, "other", &account), None);
    group.worlds[0].hosted_here = false;
    assert_eq!(owner(&group, "world", &account), None);
    group.worlds[0].hosted_here = true;
    account.name = "OldName".into();
    account.uuid = Some(Uuid::new_v4().to_string());
    assert_eq!(owner(&group, "world", &account), None);
    group.members[0].role = Role::Member;
    account.uuid = Some(id.to_string());
    assert_eq!(owner(&group, "world", &account), None);
}

#[test]
fn confirmation_checks_uuid_and_distinguishes_missing_from_corrupt()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let root = managed_fs::root(dir.path())?;
    let id = Uuid::new_v4();
    let file = dir.path().join("whitelist.json");
    assert!(!admitted(&root, id)?);
    std::fs::write(&file, b"broken")?;
    assert!(admitted(&root, id).is_err());
    std::fs::write(
        &file,
        serde_json::to_vec(&serde_json::json!([{"uuid":id, "name":"OldName"}]))?,
    )?;
    assert!(admitted(&root, id)?);
    assert!(!admitted(&root, Uuid::new_v4())?);
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Visit {
    uuid: Uuid,
    name: String,
    last_played: i64,
}

#[derive(serde::Serialize)]
pub struct History {
    visits: Vec<Visit>,
    skipped: usize,
}

// A vanilla server records names only in its cache; an unreadable cache is an error.
fn cached_names(dir: &Dir) -> Result<std::collections::HashMap<Uuid, String>, String> {
    #[derive(Deserialize)]
    struct Cached {
        name: String,
        uuid: Uuid,
    }
    if managed_fs::inspect(dir, Path::new("usercache.json"))?.is_none() {
        return Ok(Default::default());
    }
    let entries: Vec<Cached> = serde_json::from_slice(&read(dir, "usercache.json")?)
        .map_err(|_| "history_names_invalid")?;
    Ok(entries.into_iter().map(|e| (e.uuid, e.name)).collect())
}

// Player data is evidence of a visit; whitelist membership is not. Paper stores the
// name and time inside. Fabric does not: the file is last saved when the player leaves.
pub fn history(path: &Path) -> Result<History, String> {
    #[derive(Deserialize)]
    struct Data {
        bukkit: Option<Bukkit>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Bukkit {
        last_known_name: String,
        last_played: i64,
    }

    let root = managed_fs::root(path)?;
    let names = cached_names(&root)?;
    let mut by_id = std::collections::BTreeMap::<Uuid, Visit>::new();
    let mut skipped = 0;
    let mut scanned = 0;
    for folder in ["world/players/data", "world/playerdata"] {
        let Some(dir) = super::map::descend(&root, folder)? else {
            continue;
        };
        for item in dir.entries().map_err(|_| "history_unreadable")? {
            scanned += 1;
            if scanned > 8192 {
                return Err("history_too_large".into());
            }
            let file = item.map_err(|_| "history_unreadable")?.file_name();
            let Some(id) = file
                .to_str()
                .and_then(|f| f.strip_suffix(".dat"))
                .and_then(|id| Uuid::parse_str(id).ok())
            else {
                continue;
            };
            let data = managed_fs::read_file(&dir, Path::new(&file)).and_then(|reader| {
                let saved = reader.metadata().and_then(|m| m.modified()).ok();
                super::map::decode::<Data>(flate2::read::GzDecoder::new(
                    reader.take(2 * 1024 * 1024),
                ))
                .map(|data| (data.bukkit, saved))
            });
            let visit = match data {
                Ok((Some(bukkit), _)) => Some(bukkit),
                Ok((None, saved)) => names.get(&id).zip(saved).map(|(name, saved)| Bukkit {
                    last_known_name: name.clone(),
                    last_played: chrono::DateTime::<chrono::Utc>::from(saved).timestamp_millis(),
                }),
                Err(_) => None,
            };
            let Some(bukkit) = visit else {
                skipped += 1;
                continue;
            };
            if super::super::groups::validate_player_name(&bukkit.last_known_name).is_err()
                || bukkit.last_played <= 0
                || bukkit.last_played > chrono::Utc::now().timestamp_millis() + 60000
            {
                skipped += 1;
                continue;
            }
            if by_id
                .get(&id)
                .is_none_or(|prev| prev.last_played < bukkit.last_played)
            {
                by_id.insert(
                    id,
                    Visit {
                        uuid: id,
                        name: bukkit.last_known_name,
                        last_played: bukkit.last_played,
                    },
                );
            }
        }
    }
    let mut visits: Vec<_> = by_id.into_values().collect();
    visits.sort_by_key(|v| std::cmp::Reverse(v.last_played));
    Ok(History { visits, skipped })
}

#[test]
fn history_reads_only_real_visits_and_reports_invalid_data()
-> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    let temp = tempfile::tempdir()?;
    let id = Uuid::new_v4();
    for (folder, at) in [("world/playerdata", 100_i64), ("world/players/data", 200)] {
        let dir = temp.path().join(folder);
        std::fs::create_dir_all(&dir)?;
        let bytes = fastnbt::to_bytes(
            &serde_json::json!({"bukkit":{"lastKnownName":"Kai","lastPlayed":at}}),
        )?;
        let file = std::fs::File::create(dir.join(format!("{id}.dat")))?;
        let mut writer = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        writer.write_all(&bytes)?;
        writer.finish()?;
    }
    std::fs::write(
        temp.path()
            .join(format!("world/playerdata/{}.dat", Uuid::new_v4())),
        b"broken",
    )?;
    let result = history(temp.path())?;
    assert_eq!(result.skipped, 1);
    assert_eq!(result.visits.len(), 1);
    assert_eq!(result.visits.first().map(|v| v.last_played), Some(200));
    Ok(())
}

#[test]
fn fabric_history_uses_the_name_cache_and_save_time() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("world/players/data");
    std::fs::create_dir_all(&dir)?;
    let (known, unknown) = (Uuid::new_v4(), Uuid::new_v4());
    let bytes = fastnbt::to_bytes(&serde_json::json!({"DataVersion":1}))?;
    for id in [known, unknown] {
        let file = std::fs::File::create(dir.join(format!("{id}.dat")))?;
        let mut writer = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
        writer.write_all(&bytes)?;
        writer.finish()?;
    }
    let cache = temp.path().join("usercache.json");
    std::fs::write(
        &cache,
        serde_json::to_vec(
            &serde_json::json!([{"name":"Kai","uuid":known,"expiresOn":"2027-01-01"}]),
        )?,
    )?;
    let result = history(temp.path())?;
    assert_eq!(result.skipped, 1);
    assert!(matches!(result.visits.as_slice(), [v] if v.name == "Kai" && v.last_played > 0));
    std::fs::write(cache, b"broken")?;
    assert!(history(temp.path()).is_err());
    Ok(())
}
