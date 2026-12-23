//! The webview never supplies executable paths, ports or certificates.
mod endpoint;
use super::{
    super::{
        groups::{Member, validate_player_name},
        paths::LauncherPaths,
    },
    access, runtime,
};
use endpoint::Endpoint;
use std::{process::Stdio, time::Duration};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    time::timeout,
};

static ROOM: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static LISTENING: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

pub fn listening(id: &str) -> bool {
    LISTENING
        .read()
        .is_ok_and(|active| active.as_deref() == Some(id))
}

struct Listener;
impl Drop for Listener {
    fn drop(&mut self) {
        if let Ok(mut active) = LISTENING.write() {
            *active = None;
        }
    }
}

pub fn configured() -> bool {
    Endpoint::resolve("host").is_some()
}

fn requester(line: &str) -> Result<&str, String> {
    if line == "approval ready" {
        return Err("relay_guest_outdated".into());
    }
    let player = line
        .strip_prefix("approval ready ")
        .ok_or("relay_unavailable")?;
    validate_player_name(player).map_err(|_| "relay_unavailable")?;
    Ok(player)
}

/// Waits for the paired guest once. The signed-in owner's approval also admits
/// the named player, so the whitelist follows that decision.
pub async fn listen(
    app: tauri::AppHandle,
    paths: &LauncherPaths,
    account: &Member,
    id: &str,
    name: &str,
) -> Result<(), String> {
    let _room = ROOM.try_lock().map_err(|_| "relay_busy")?;
    let mut command = Endpoint::command("host").await?;
    let mut changes = runtime::running_session(id)?;
    let address = runtime::verified_endpoint(id).await?;
    let port = address
        .strip_prefix("127.0.0.1:")
        .ok_or("relay_invalid_endpoint")?;
    command
        .env(
            "HIKYOU_RELAY_WORLD",
            uuid::Uuid::parse_str(id)
                .map_err(|_| "invalid_server_id")?
                .to_string(),
        )
        .arg(port)
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn().map_err(|_| "relay_start_failed")?;
    let mut reader = BufReader::new(child.stderr.take().ok_or("relay_pipe_failed")?).lines();
    let mut input = child.stdin.take().ok_or("relay_pipe_failed")?;
    *LISTENING.write().map_err(|_| "relay_busy")? = Some(id.to_owned());
    let _listener = Listener;
    let session = async {
        let line = timeout(Duration::from_secs(135), reader.next_line())
            .await
            .map_err(|_| "relay_timeout")?
            .map_err(|_| "relay_pipe_failed")?;
        let line = line.ok_or("relay_unavailable")?;
        let player = requester(&line)?;
        let (send, recv) = tokio::sync::oneshot::channel();
        app.dialog().message(format!("{player} さんが「{name}」への参加を求めています。許可すると、今回の参加を認めてホワイトリストに追加します。\n\n{player} wants to join {name}. Allowing admits them this time and adds them to the whitelist."))
            .title("Hikyou Airplane · Relay").buttons(MessageDialogButtons::YesNo)
            .show(move |answer| {let _=send.send(answer);});
        let allowed = matches!(timeout(Duration::from_secs(28), recv).await, Ok(Ok(true)));
        if !allowed {
            return Err("relay_declined".into());
        }
        if runtime::endpoint(id)?.as_ref() != Some(&address) {
            return Err("server_restarted_retry_join".into());
        }
        access::prepare(paths, id, account, Some(player)).await?;
        input
            .write_all(b"allow\n")
            .await
            .map_err(|_| "relay_pipe_failed")?;
        drop(input);
        let result = child.wait().await.map_err(|_| "relay_wait_failed")?;
        if !result.success() {
            return Err("relay_transfer_failed".into());
        }
        Ok(())
    };
    tokio::select! {
        biased;
        _ = changes.changed() => Err("relay_session_ended".into()),
        result = session => result,
    }
}

pub fn guest_configured() -> bool {
    Endpoint::resolve("guest").is_some()
}

static GUEST: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn game_address(line: &str) -> Result<String, String> {
    let port = line
        .strip_prefix("game ready ")
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|p| *p >= 1024)
        .ok_or("relay_failed")?;
    Ok(format!("127.0.0.1:{port}"))
}

pub async fn connect(id: &str, player: &str) -> Result<String, String> {
    validate_player_name(player)?;
    let lease = GUEST.try_lock().map_err(|_| "relay_busy")?;
    let id = uuid::Uuid::parse_str(id).map_err(|_| "invalid_server_id")?;
    let mut command = Endpoint::command("guest").await?;
    command
        .env("HIKYOU_RELAY_WORLD", id.to_string())
        .env("HIKYOU_RELAY_PLAYER", player)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn().map_err(|_| "relay_start_failed")?;
    let mut reader = BufReader::new(child.stderr.take().ok_or("relay_pipe_failed")?).lines();
    let line = timeout(Duration::from_secs(95), reader.next_line())
        .await
        .map_err(|_| "relay_timeout")?
        .map_err(|_| "relay_pipe_failed")?
        .ok_or("relay_failed")?;
    let address = game_address(&line)?;
    tokio::spawn(async move {
        let _lease = lease;
        let result = child.wait().await;
        drop(reader);
        if !matches!(result,Ok(s) if s.success()) {
            log::warn!("Relay guest disconnected before clean shutdown");
        }
    });
    Ok(address)
}

#[test]
fn only_guest_loopback_port_is_accepted() {
    assert_eq!(
        game_address("game ready 45678").as_deref(),
        Ok("127.0.0.1:45678")
    );
    for s in [
        "game ready 0",
        "game ready 65536",
        "game ready other:45678",
        "approval ready",
    ] {
        assert!(game_address(s).is_err());
    }
}

#[test]
fn approval_requires_one_named_player() {
    assert_eq!(requester("approval ready Player_1"), Ok("Player_1"));
    for line in [
        "approval ready",
        "approval ready @a",
        "approval ready a b",
        "game ready 45678",
    ] {
        assert!(requester(line).is_err());
    }
}
