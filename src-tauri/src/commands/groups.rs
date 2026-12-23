//! v2 MVP commands: groups, invites, hosted Paper servers and player skins.
//! Every input is validated here or in the owning core module; the UI is not trusted.
use std::sync::Arc;

use crate::{LauncherPaths, auth, core};
use core::groups::{Group, Member, Role, World};

async fn me() -> Result<Option<Member>, String> {
    let Some(auth) = auth::load_optional_auth().await? else {
        return Ok(None);
    };
    let public = auth.to_public();
    let name = public.username.ok_or("account_name_missing")?;
    core::groups::validate_player_name(&name)?;
    let uuid = public.uuid.ok_or("account_uuid_missing")?;
    core::groups::validate_uuid(&uuid)?;
    Ok(Some(Member {
        name,
        uuid: Some(uuid),
        role: Role::Member,
    }))
}

#[tauri::command]
pub async fn list_groups(
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Vec<Group>, String> {
    core::groups::list(&paths)
}

#[tauri::command]
pub async fn create_group(
    name: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Group, String> {
    let owner = me().await?.ok_or("sign_in_required")?;
    core::groups::create(&paths, &name, owner)
}

#[tauri::command]
pub async fn rename_group(
    group_id: String,
    name: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Group, String> {
    core::groups::rename(&paths, &group_id, &name)
}

#[tauri::command]
pub async fn set_group_world_profile(
    group_id: String,
    world_id: String,
    profile_id: String,
    mc_version: String,
    revision: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Group, String> {
    core::groups::set_client_profile(
        &paths,
        &group_id,
        &world_id,
        &profile_id,
        &mc_version,
        &revision,
    )
}

/// Creates a Paper server owned by this device and adds it to the group as a world.
/// `eula_accepted` must reflect an explicit user action in the creation form.
#[tauri::command]
pub async fn create_hosted_world(
    group_id: String,
    name: String,
    memory_mb: u32,
    eula_accepted: bool,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Group, String> {
    let account = me().await?.ok_or("sign_in_required")?;
    let groups = core::groups::list(&paths)?;
    let group = groups
        .iter()
        .find(|g| g.id == group_id)
        .ok_or("group_not_found")?;
    core::hosted_server::access::group_owner(group, &account).ok_or("server_owner_required")?;
    let manifest =
        core::hosted_server::create(&paths, &group_id, &name, memory_mb, eula_accepted).await?;
    core::groups::add_world(
        &paths,
        &group_id,
        World {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            mc_version: manifest.mc_version.clone(),
            hosted_here: true,
            address: None,
            client_profile_id: None,
            client_template_revision: None,
            last_selected_at: None,
        },
    )
}

#[tauri::command]
pub async fn list_hosted_servers(
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Vec<core::hosted_server::Listed>, String> {
    core::hosted_server::list(&paths)
}

#[tauri::command]
pub async fn get_hosted_server_map(
    center: Option<[i32; 2]>,
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Option<core::hosted_server::map::Preview>, String> {
    use tokio::sync::Semaphore;
    static READERS: Semaphore = Semaphore::const_new(2);
    let permit = READERS.try_acquire().map_err(|_| "map_reader_busy")?;
    let paths = Arc::clone(paths.inner());
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        core::hosted_server::map::load(&paths, &server_id, center)
    })
    .await
    .map_err(|_| "map_reader_failed".to_string())?
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostedEntry {
    client_release: Option<String>,
    mc_version: String,
    address: String,
    update_warning: Option<String>,
}

#[tauri::command]
pub async fn open_hosted_entry(
    server_id: String,
    allow_start: bool,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
    app: tauri::AppHandle,
) -> Result<HostedEntry, String> {
    use core::hosted_server::runtime::{self, State};
    let manifest = core::hosted_server::read_manifest(&paths, &server_id)?;
    let account = me().await?.ok_or("sign_in_required")?;
    let groups = core::groups::list(&paths)?;
    let group = groups
        .iter()
        .find(|g| {
            g.id == manifest.group_id
                && g.worlds
                    .iter()
                    .any(|world| world.id == server_id && world.hosted_here)
        })
        .ok_or("group_not_found")?;
    let update_warning = if runtime::snapshot(&server_id)?.0 == State::Stopped && allow_start {
        core::hosted_server::access::group_owner(group, &account).ok_or("server_owner_required")?;
        runtime::start(&paths, &app, &server_id).await?.warning
    } else {
        None
    };
    runtime::wait_until_ready(&server_id).await?;
    core::hosted_server::access::prepare(&paths, &server_id, &account, None).await?;
    if runtime::snapshot(&server_id)?.0 != State::Running {
        return Err("server_not_running".into());
    }
    let manifest = core::hosted_server::read_manifest(&paths, &server_id)?;
    let address = runtime::endpoint(&server_id)?.ok_or("server_not_running")?;
    let client_release = core::main_client::eligible_release(&paths).await?;
    Ok(HostedEntry {
        client_release,
        mc_version: manifest.mc_version,
        address,
        update_warning,
    })
}

async fn require_host(paths: &LauncherPaths, id: &str) -> Result<Member, String> {
    let account = me().await?.ok_or("sign_in_required")?;
    let manifest = core::hosted_server::read_manifest(paths, id)?;
    let groups = core::groups::list(paths)?;
    let group = groups
        .iter()
        .find(|g| g.id == manifest.group_id && g.worlds.iter().any(|w| w.id == id && w.hosted_here))
        .ok_or("group_not_found")?;
    core::hosted_server::access::group_owner(group, &account).ok_or("server_owner_required")?;
    Ok(account)
}

#[tauri::command]
pub async fn fabric_migration_plan(
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::hosted_server::fabric_plan::Plan, String> {
    require_host(&paths, &server_id).await?;
    let server = core::hosted_server::read_manifest(&paths, &server_id)?;
    core::hosted_server::fabric_plan::inspect(&server.mc_version).await
}

#[tauri::command]
pub async fn hosted_history(
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::hosted_server::access::History, String> {
    require_host(&paths, &server_id).await?;
    let path = core::hosted_server::dir(&paths, &server_id)?;
    tokio::task::spawn_blocking(move || core::hosted_server::access::history(&path))
        .await
        .map_err(|_| "history_unreadable")?
}

#[derive(serde::Serialize)]
pub struct Roster {
    players: Vec<core::hosted_server::access::Player>,
    whitelist: Option<bool>,
    saved: bool,
}

#[tauri::command]
pub async fn hosted_roster(
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Roster, String> {
    require_host(&paths, &server_id).await?;
    let path = core::hosted_server::dir(&paths, &server_id)?;
    let live = core::hosted_server::runtime::whitelist(&server_id)?;
    tokio::task::spawn_blocking(move || {
        let players = core::hosted_server::access::roster(&path)?;
        let whitelist = match live {
            Some(value) => Some(value),
            None => core::hosted_server::access::saved_whitelist(&path)?,
        };
        Ok(Roster {
            players,
            whitelist,
            saved: live.is_none(),
        })
    })
    .await
    .map_err(|_| "roster_unreadable")?
}

#[tauri::command]
pub async fn send_hosted_command(
    server_id: String,
    line: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<(), String> {
    require_host(&paths, &server_id).await?;
    core::hosted_server::runtime::command(&server_id, &line).await
}

#[tauri::command]
pub async fn stop_hosted_server(
    server_id: String,
    app: tauri::AppHandle,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<(), String> {
    require_host(&paths, &server_id).await?;
    core::hosted_server::runtime::stop(&app, &server_id).await
}

#[tauri::command]
pub async fn get_hosted_server_log(
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Vec<String>, String> {
    require_host(&paths, &server_id).await?;
    Ok(core::hosted_server::runtime::log(&server_id))
}

/// Local owner-only view of public game events; never relay raw console output.
#[tauri::command]
pub async fn get_hosted_activity(
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::hosted_server::activity::Snapshot, String> {
    let account = me().await?.ok_or("sign_in_required")?;
    let paths = Arc::clone(paths.inner());
    tokio::task::spawn_blocking(move || {
        let manifest = core::hosted_server::read_manifest(&paths, &server_id)?;
        let groups = core::groups::list(&paths)?;
        let group = groups
            .iter()
            .find(|g| {
                g.id == manifest.group_id
                    && g.worlds.iter().any(|w| w.id == server_id && w.hosted_here)
            })
            .ok_or("group_not_found")?;
        core::hosted_server::access::group_owner(group, &account).ok_or("server_owner_required")?;
        core::hosted_server::activity::snapshot(&paths, &server_id)
    })
    .await
    .map_err(|_| "activity_unreadable")?
}

#[tauri::command]
pub async fn create_invite(
    group_id: String,
    world_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<core::invite::Link, String> {
    let groups = core::groups::list(&paths)?;
    let group = groups
        .iter()
        .find(|g| g.id == group_id)
        .ok_or("group_not_found")?;
    let world = group
        .worlds
        .iter()
        .find(|w| w.id == world_id)
        .ok_or("world_not_found")?;
    let inviter = me().await?.ok_or("sign_in_required")?;
    let invite = core::invite::Invite {
        format: core::invite::FORMAT.into(),
        group: core::invite::InviteGroup {
            id: group.id.clone(),
            name: group.name.clone(),
        },
        world: core::invite::InviteWorld {
            id: world.id.clone(),
            name: world.name.clone(),
            mc_version: world.mc_version.clone(),
            address: if world.hosted_here {
                None
            } else {
                world.address.clone()
            },
        },
        inviter: Some(core::invite::InviteMember {
            name: inviter.name.clone(),
            uuid: inviter.uuid.clone(),
        }),
        members: Vec::new(),
        issued_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    };
    if world.hosted_here {
        core::hosted_server::access::group_owner(group, &inviter).ok_or("server_owner_required")?;
    }
    let link = core::invite::to_link(&invite)?;
    core::invite::record_issued(&paths, &link)?;
    Ok(link)
}

/// Reads an untrusted invite link for preview. Nothing is saved.
#[tauri::command]
pub async fn preview_invite(link: String) -> Result<core::invite::Link, String> {
    core::invite::parse_link(&link)
}

#[tauri::command]
pub async fn accept_invite(
    link: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Group, String> {
    let parsed = core::invite::parse_link(&link)?;
    if parsed.invite.world.address.is_some() || !relay_guest_configured() {
        return Err("relay_not_configured".into());
    }
    let mut invite = parsed.invite;
    invite.members.clear();
    core::groups::accept_invite(
        &paths,
        &invite,
        Some(me().await?.ok_or("sign_in_required")?),
    )
}

#[tauri::command]
pub async fn get_player_skin(uuid: String) -> Result<Option<String>, String> {
    core::player_faces::skin_data_url(&uuid).await
}

#[tauri::command]
pub fn relay_configured() -> bool {
    core::hosted_server::relay::configured()
}

#[tauri::command]
pub async fn listen_for_relay_guest(
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let owner = require_host(&paths, &server_id).await?;
    let server = core::hosted_server::read_manifest(&paths, &server_id)?;
    core::hosted_server::relay::listen(app, &paths, &owner, &server_id, &server.name).await
}

#[tauri::command]
pub async fn stop_relay_listening(
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<(), String> {
    require_host(&paths, &server_id).await?;
    core::hosted_server::relay::stop_listening(&server_id)
}

#[tauri::command]
pub fn cancel_relay_guest() {
    core::hosted_server::relay::cancel_connect()
}

#[tauri::command]
pub fn relay_guest_configured() -> bool {
    core::hosted_server::relay::guest_configured()
}

#[tauri::command]
pub async fn relay_guest_release(
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<Option<String>, String> {
    core::main_client::eligible_release(&paths).await
}

#[tauri::command]
pub async fn connect_relay_guest(
    server_id: String,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
) -> Result<String, String> {
    let account = me().await?.ok_or("sign_in_required")?;
    let groups = core::groups::list(&paths)?;
    let world = groups
        .iter()
        .flat_map(|g| &g.worlds)
        .find(|w| w.id == server_id)
        .ok_or("world_not_found")?;
    if world.hosted_here {
        require_host(&paths, &server_id).await?;
        if !relay_configured() || !core::hosted_server::relay::listening(&server_id) {
            return Err("relay_not_listening".into());
        }
    } else if world.address.is_some() {
        return Err("world_not_found".into());
    }
    core::hosted_server::relay::connect(&server_id, &account.name).await
}

#[tauri::command]
pub fn take_browser_invitation() -> Result<Option<String>, String> {
    crate::desktop::invitations::take()
}

#[tauri::command]
pub async fn invite_skin(inviter_id: String) -> Result<String, String> {
    let user = me().await?.ok_or("sign_in_required")?;
    if user.uuid.as_deref() != Some(&inviter_id) {
        return Err("invite_account_changed".into());
    }
    core::player_faces::ticket(&inviter_id).await
}
