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
use std::{process::Stdio, sync::Arc, time::Duration};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::Notify,
    time::{Instant, timeout},
};

static ROOM: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
struct Active {
    world: String,
    stop: Arc<Notify>,
}

static LISTENING: std::sync::RwLock<Option<Active>> = std::sync::RwLock::new(None);

pub fn listening(id: &str) -> bool {
    LISTENING
        .read()
        .is_ok_and(|active| active.as_ref().is_some_and(|a| a.world == id))
}

/// Ends the wait. A guest who is already playing stays until they leave.
pub fn stop_listening(id: &str) -> Result<(), String> {
    let active = LISTENING.read().map_err(|_| "relay_busy")?;
    if let Some(active) = active.as_ref().filter(|a| a.world == id) {
        active.stop.notify_one();
    }
    Ok(())
}

struct Listener;
impl Drop for Listener {
    fn drop(&mut self) {
        if let Ok(mut active) = LISTENING.write() {
            *active = None;
        }
    }
}

// The relay keeps one unclaimed host for 120 seconds, even if that host went
// away, and refuses another meanwhile. Connecting itself fails within 30 seconds.
const REGISTRATION: Duration = Duration::from_secs(130);
const CONNECTED: Duration = Duration::from_secs(40);
const RETRY: Duration = Duration::from_secs(5);

static RETRY_UNTIL: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

fn retry_until(deadline: Instant) {
    match RETRY_UNTIL.lock() {
        Ok(mut until) => *until = Some(deadline),
        Err(_) => log::warn!("Relay registration state unavailable"),
    }
}

fn may_retry(now: Instant) -> bool {
    RETRY_UNTIL
        .lock()
        .is_ok_and(|until| until.is_some_and(|deadline| now < deadline))
}

/// Dropped while still waiting, the relay may hold the old registration.
struct Registration {
    started: Instant,
    open: bool,
}
impl Drop for Registration {
    fn drop(&mut self) {
        if self.open {
            retry_until(self.started + REGISTRATION);
        }
    }
}

#[derive(Debug, PartialEq)]
enum Round {
    Stopped,
    Unclaimed,
    Finished,
}

fn unanswered(waited: Duration) -> Result<Round, String> {
    if waited < CONNECTED {
        return Err("relay_unavailable".into());
    }
    Ok(Round::Unclaimed)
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

/// Keeps waiting for the paired guest until the world stops, the owner ends the
/// wait or a request is refused. Every guest needs a new decision; approval also
/// admits the named player, so the whitelist follows that decision.
pub async fn listen(
    app: tauri::AppHandle,
    paths: &LauncherPaths,
    account: &Member,
    id: &str,
    name: &str,
) -> Result<(), String> {
    let _room = ROOM.try_lock().map_err(|_| "relay_busy")?;
    let mut changes = runtime::running_session(id)?;
    let stop = Arc::new(Notify::new());
    *LISTENING.write().map_err(|_| "relay_busy")? = Some(Active {
        world: id.to_owned(),
        stop: Arc::clone(&stop),
    });
    let _listener = Listener;
    let session = async {
        loop {
            match round(&app, paths, account, id, name, &stop).await {
                Ok(Round::Stopped) => return Ok(()),
                Ok(Round::Unclaimed) => retry_until(Instant::now() + REGISTRATION),
                Ok(Round::Finished) => {}
                Err(error) if error == "relay_unavailable" && may_retry(Instant::now()) => {
                    tokio::select! {
                        _ = stop.notified() => return Ok(()),
                        _ = tokio::time::sleep(RETRY) => {}
                    }
                }
                Err(error) => return Err(error),
            }
        }
    };
    tokio::select! {
        biased;
        _ = changes.changed() => Err("relay_session_ended".into()),
        result = session => result,
    }
}

async fn round(
    app: &tauri::AppHandle,
    paths: &LauncherPaths,
    account: &Member,
    id: &str,
    name: &str,
    stop: &Notify,
) -> Result<Round, String> {
    let mut command = Endpoint::command("host").await?;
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
    let mut registration = Registration {
        started: Instant::now(),
        open: true,
    };
    let mut reader = BufReader::new(child.stderr.take().ok_or("relay_pipe_failed")?).lines();
    let mut input = child.stdin.take().ok_or("relay_pipe_failed")?;
    let line = tokio::select! {
        biased;
        _ = stop.notified() => return Ok(Round::Stopped),
        line = timeout(Duration::from_secs(135), reader.next_line()) => line,
    };
    let Ok(line) = line else {
        return Ok(Round::Unclaimed);
    };
    registration.open = false;
    let line = line.map_err(|_| "relay_pipe_failed")?.unwrap_or_default();
    if !line.starts_with("approval ready") {
        return unanswered(registration.started.elapsed());
    }
    let player = requester(&line)?;
    let (send, recv) = tokio::sync::oneshot::channel();
    app.dialog().message(format!("{player} さんが「{name}」への参加を求めています。許可すると、今回の参加を認めてホワイトリストに追加します。\n\n{player} wants to join {name}. Allowing admits them this time and adds them to the whitelist."))
        .title("Hikyou Airplane · Relay").buttons(MessageDialogButtons::YesNo)
        .show(move |answer| {let _=send.send(answer);});
    match timeout(Duration::from_secs(28), recv).await {
        Ok(Ok(true)) => {}
        Ok(_) => return Err("relay_declined".into()),
        Err(_) => return Err("relay_unanswered".into()),
    }
    if runtime::endpoint(id)?.as_ref() != Some(&address) {
        return Err("server_restarted_retry_join".into());
    }
    access::prepare(paths, id, account, Some(player)).await?;
    // From here only this guest is affected: they may have cancelled or lost
    // their connection, and can ask again.
    if input.write_all(b"allow\n").await.is_err() {
        log::warn!("Relay guest left before the decision");
        return Ok(Round::Finished);
    }
    drop(input);
    let result = child.wait().await.map_err(|_| "relay_wait_failed")?;
    if !result.success() {
        log::warn!("Relay guest session ended before clean shutdown");
    }
    Ok(Round::Finished)
}

pub fn guest_configured() -> bool {
    Endpoint::resolve("guest").is_some()
}

static GUEST: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

static CANCEL: Notify = Notify::const_new();

/// Ends a pending request so the guest can ask again at once.
pub fn cancel_connect() {
    CANCEL.notify_waiters();
}

fn game_address(line: &str) -> Result<String, String> {
    if line.starts_with("Error:") && line.contains("guest denied") {
        return Err("relay_denied".into());
    }
    let port = line
        .strip_prefix("game ready ")
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|p| *p >= 1024)
        .ok_or("relay_failed")?;
    Ok(format!("127.0.0.1:{port}"))
}

// A bridge that no game has used yet. The host approved it once, so a launch that
// stopped early (first-run Mod setup) must get the same address, not ask again.
// The approval named one player, so another account must ask for itself.
struct Bridge {
    world: uuid::Uuid,
    player: String,
    address: String,
}

static UNUSED: std::sync::Mutex<Option<Bridge>> = std::sync::Mutex::new(None);

fn unused_address(slot: Option<&Bridge>, world: uuid::Uuid, player: &str) -> Option<String> {
    slot.filter(|b| b.world == world && b.player == player)
        .map(|b| b.address.clone())
}

fn set_unused(value: Option<Bridge>) -> Result<(), String> {
    *UNUSED.lock().map_err(|_| "relay_busy")? = value;
    Ok(())
}

pub async fn connect(id: &str, player: &str) -> Result<String, String> {
    validate_player_name(player)?;
    let id = uuid::Uuid::parse_str(id).map_err(|_| "invalid_server_id")?;
    if let Some(address) = unused_address(
        UNUSED.lock().map_err(|_| "relay_busy")?.as_ref(),
        id,
        player,
    ) {
        return Ok(address);
    }
    let lease = GUEST.try_lock().map_err(|_| "relay_busy")?;
    let cancelled = CANCEL.notified();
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
    let line = tokio::select! {
        biased;
        _ = cancelled => {
            // The lease must outlive the process, so a retry cannot overlap it.
            child.kill().await.map_err(|_| "relay_wait_failed")?;
            return Err("relay_cancelled".into());
        }
        line = timeout(Duration::from_secs(95), reader.next_line()) => line,
    };
    let line = line
        .map_err(|_| "relay_timeout")?
        .map_err(|_| "relay_pipe_failed")?
        .ok_or("relay_failed")?;
    let address = game_address(&line)?;
    set_unused(Some(Bridge {
        world: id,
        player: player.to_owned(),
        address: address.clone(),
    }))?;
    tokio::spawn(async move {
        let _lease = lease;
        // The bridge accepts one login; after it the address cannot be reused.
        while let Ok(Some(line)) = reader.next_line().await {
            if line == "game login"
                && let Err(error) = set_unused(None)
            {
                log::warn!("Relay guest state unavailable: {error}");
            }
        }
        let result = child.wait().await;
        if let Err(error) = set_unused(None) {
            log::warn!("Relay guest state unavailable: {error}");
        }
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
fn a_refusal_is_not_a_connection_failure() {
    assert_eq!(
        game_address("Error: \"guest denied\""),
        Err("relay_denied".into())
    );
    assert_eq!(
        game_address("Error: Elapsed(())"),
        Err("relay_failed".into())
    );
}

#[test]
fn an_expired_wait_is_not_a_connection_failure() {
    assert_eq!(unanswered(REGISTRATION), Ok(Round::Unclaimed));
    assert_eq!(
        unanswered(Duration::from_secs(3)),
        Err("relay_unavailable".into())
    );
}

#[test]
fn an_abandoned_wait_allows_retries_until_the_relay_forgets_it() {
    let started = Instant::now();
    drop(Registration {
        started,
        open: true,
    });
    assert!(may_retry(started + Duration::from_secs(60)));
    assert!(!may_retry(started + REGISTRATION));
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

#[test]
fn an_unused_bridge_is_reused_only_for_its_own_world_and_player() {
    let world = uuid::Uuid::from_u128(1);
    let other = uuid::Uuid::from_u128(2);
    let bridge = Bridge {
        world,
        player: "Player_1".into(),
        address: "127.0.0.1:45678".into(),
    };
    assert_eq!(
        unused_address(Some(&bridge), world, "Player_1").as_deref(),
        Some("127.0.0.1:45678")
    );
    assert_eq!(unused_address(Some(&bridge), other, "Player_1"), None);
    assert_eq!(unused_address(Some(&bridge), world, "Player_2"), None);
    assert_eq!(unused_address(None, world, "Player_1"), None);
}
