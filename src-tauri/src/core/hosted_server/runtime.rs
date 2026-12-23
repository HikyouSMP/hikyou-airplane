//! Running hosted servers: one Java process per server, its console, state and stop.
//! State lives in memory; a launcher restart sees every server as stopped.
use super::super::paths::LauncherPaths;
use super::console::{self, Event, plain_line, read_console};
use serde::Serialize;
use std::{
    collections::{BTreeSet, HashMap, VecDeque},
    process::Stdio,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};
use tokio::{
    io::{AsyncWriteExt, BufReader},
    process::{ChildStdin, Command},
    sync::{Mutex as AsyncMutex, oneshot, watch},
};

const LOG_LINES: usize = 1000;
const MAX_LINE: usize = 4096;
const STOP_GRACE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Stopped,
    Preparing,
    Starting,
    Running,
    Stopping,
}

impl State {
    fn active(self) -> bool {
        !matches!(self, State::Stopped)
    }
}

#[derive(Default)]
struct Entry {
    state: Option<State>,
    assigned_port: Option<u16>,
    confirmed_port: Option<u16>,
    log: VecDeque<String>,
    players: BTreeSet<String>,
    whitelist: Option<bool>,
    positions: Option<(Instant, Vec<super::activity::Marker>)>,
    stdin: Option<Arc<AsyncMutex<ChildStdin>>>,
    kill: Option<oneshot::Sender<()>>,
    state_updates: Option<watch::Sender<State>>,
    opening_at: Option<Instant>,
    stop_after_ready: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct StateEvent<'a> {
    id: &'a str,
    state: State,
    detail: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LogEvent<'a> {
    id: &'a str,
    line: &'a str,
}

#[derive(Clone, Serialize)]
struct PresenceEvent<'a> {
    id: &'a str,
    players: Vec<String>,
}

fn table() -> &'static Mutex<HashMap<String, Entry>> {
    static TABLE: OnceLock<Mutex<HashMap<String, Entry>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with<T>(change: impl FnOnce(&mut HashMap<String, Entry>) -> T) -> Result<T, String> {
    let mut guard = table()
        .lock()
        .map_err(|_| "server_table_poisoned".to_string())?;
    Ok(change(&mut guard))
}

pub fn state(id: &str) -> State {
    with(|t| t.get(id).and_then(|e| e.state))
        .ok()
        .flatten()
        .unwrap_or(State::Stopped)
}

pub(super) fn running_session(id: &str) -> Result<watch::Receiver<State>, String> {
    with(|table| {
        table
            .get(id)
            .filter(|entry| entry.state == Some(State::Running))
            .and_then(|entry| entry.state_updates.as_ref().map(watch::Sender::subscribe))
    })?
    .ok_or_else(|| "server_not_running".into())
}

pub fn endpoint(id: &str) -> Result<Option<String>, String> {
    with(|table| {
        table
            .get(id)
            .filter(|e| e.state == Some(State::Running))
            .and_then(|e| e.confirmed_port)
            .map(|port| format!("127.0.0.1:{port}"))
    })
}

pub async fn verified_endpoint(id: &str) -> Result<String, String> {
    let address = endpoint(id)?.ok_or("server_not_running")?;
    let socket = tokio::time::timeout(
        Duration::from_secs(2),
        tokio::net::TcpStream::connect(&address),
    )
    .await
    .map_err(|_| "server_unreachable")?
    .map_err(|_| "server_unreachable")?;
    drop(socket);
    if endpoint(id)?.as_ref() != Some(&address) {
        return Err("server_restarted_retry_join".into());
    }
    Ok(address)
}

#[tokio::test]
async fn endpoint_tracks_only_the_live_session() -> Result<(), Box<dyn std::error::Error>> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let id = uuid::Uuid::new_v4().to_string();
    with(|table| {
        table.insert(
            id.clone(),
            Entry {
                state: Some(State::Running),
                confirmed_port: Some(port),
                ..Entry::default()
            },
        );
    })?;
    assert_eq!(
        verified_endpoint(&id).await?,
        listener.local_addr()?.to_string()
    );
    with(|table| {
        table.remove(&id);
    })?;
    assert!(verified_endpoint(&id).await.is_err());
    Ok(())
}

fn allocate_port() -> Result<u16, String> {
    // Papermc cannot inherit a socket. Reserve independently of the OS bind
    // until the child exits, and verify the port on its private output pipe.
    let socket = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "no_free_port")?;
    socket
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|_| "no_free_port".into())
}

pub fn log(id: &str) -> Vec<String> {
    with(|t| {
        t.get(id)
            .map(|e| e.log.iter().cloned().collect())
            .unwrap_or_default()
    })
    .unwrap_or_default()
}

pub fn snapshot(id: &str) -> Result<(State, Vec<String>), String> {
    with(|t| match t.get(id) {
        Some(entry) if entry.state == Some(State::Running) => {
            (State::Running, entry.players.iter().cloned().collect())
        }
        Some(entry) => (entry.state.unwrap_or(State::Stopped), Vec::new()),
        None => (State::Stopped, Vec::new()),
    })
}

fn set_state(app: &AppHandle, id: &str, state: State, detail: Option<String>) {
    let updated = with(|t| {
        let entry = t.entry(id.to_string()).or_default();
        if entry.state == Some(State::Stopping)
            && matches!(state, State::Starting | State::Preparing)
        {
            return false;
        }
        entry.state = Some(state);
        if let Some(updates) = &entry.state_updates {
            updates.send_replace(state);
        }
        if state == State::Stopped {
            entry.players.clear();
            entry.positions = None;
            entry.whitelist = None;
        }
        true
    });
    match updated {
        Ok(true) => {}
        Ok(false) => return,
        Err(error) => {
            log::error!("[hosted-server] {error}");
            return;
        }
    }
    if let Err(error) = app.emit("hosted-server://state", StateEvent { id, state, detail }) {
        log::warn!("[hosted-server] state event failed: {error}");
    }
}

pub(super) fn positions(id: &str) -> Result<Option<Vec<super::activity::Marker>>, String> {
    with(|table| {
        let entry = table.get(id)?;
        let (time, frame) = entry.positions.as_ref()?;
        (time.elapsed() < Duration::from_secs(3)).then(|| frame.clone())
    })
}

pub fn whitelist(id: &str) -> Result<Option<bool>, String> {
    with(|table| {
        let entry = table.get(id)?;
        let (at, _) = entry.positions.as_ref()?;
        if at.elapsed() >= Duration::from_secs(3) {
            return None;
        }
        entry.whitelist
    })
}

#[derive(serde::Deserialize)]
struct Frame {
    online: BTreeSet<String>,
    whitelist: bool,
    markers: serde_json::Value,
}

fn accept_frame(entry: &mut Entry, raw: &str) -> Result<bool, String> {
    if raw.len() > 32768 {
        return Err("presence frame oversized".into());
    }
    let frame: Frame = serde_json::from_str(raw).map_err(|_| "invalid presence frame")?;

    if frame.online.len() > 1024
        || frame
            .online
            .iter()
            .any(|n| super::super::groups::validate_player_name(n).is_err())
    {
        return Err("invalid presence roster".into());
    }
    let points =
        super::activity::decode_frame(&frame.markers.to_string()).ok_or("invalid positions")?;
    if points.iter().any(|p| !frame.online.contains(&p.name)) {
        return Err("inconsistent presence frame".into());
    }
    let changed = entry.players != frame.online;
    entry.players = frame.online;
    entry.whitelist = Some(frame.whitelist);
    entry.positions = Some((Instant::now(), points));
    Ok(changed)
}

#[test]
fn presence_does_not_require_a_text_join_message() -> Result<(), String> {
    let mut entry = Entry::default();
    let sample =
        r#"{"online":["Kai"],"whitelist":true,"markers":[{"name":"Kai","x":0,"z":0,"yaw":0}]}"#;
    assert_eq!(entry.confirmed_port, None);
    assert!(accept_frame(&mut entry, sample)?);
    assert_eq!(entry.confirmed_port, None);
    assert!(entry.players.contains("Kai"));
    assert!(entry.positions.as_ref().is_some_and(|(_, p)| p.len() == 1));
    assert!(accept_frame(
        &mut entry,
        r#"{"online":[],"markers":[],"whitelist":false}"#
    )?);
    assert!(entry.players.is_empty());
    Ok(())
}

fn push_line(app: &AppHandle, id: &str, line: String) {
    let line = plain_line(&line);
    // A terminal may redraw its prompt immediately before stdout.
    let line = line.trim_start_matches(['>', ' ']);
    if let Some(frame) = line.trim_start().strip_prefix("HIKYOU_MAP_2:") {
        let update = with(|table| -> Result<Option<Vec<String>>, String> {
            let Some(entry) = table.get_mut(id) else {
                return Ok(None);
            };
            if !matches!(entry.state, Some(State::Starting | State::Running)) {
                return Ok(None);
            }
            Ok(accept_frame(entry, frame)?.then(|| entry.players.iter().cloned().collect()))
        })
        .and_then(|result| result);
        match update {
            Ok(Some(players)) => {
                if let Err(e) = app.emit("hosted-server://presence", PresenceEvent { id, players })
                {
                    log::warn!("presence event: {e}")
                }
            }
            Err(e) => log::warn!("[presence] {e}"),
            Ok(None) => {}
        }
        return;
    }
    if line.contains("HIKYOU_MAP_") {
        return;
    }
    let event = console::event(line);
    if let Some(port) = console::paper_port(line) {
        let _ = with(|table| {
            if let Some(entry) = table.get_mut(id)
                && entry.state == Some(State::Starting)
                && entry.assigned_port == Some(port)
            {
                entry.confirmed_port = Some(port);
            }
        });
    }
    let line: String = line.chars().take(MAX_LINE).collect();
    let presence = with(|t| {
        let entry = t.entry(id.to_string()).or_default();
        if entry.log.len() >= LOG_LINES {
            entry.log.pop_front();
        }
        entry.log.push_back(line.clone());
        if entry.state != Some(State::Running) {
            return None;
        }
        let Event::Player(name, joined) = event.as_ref()? else {
            return None;
        };
        let (name, joined) = (*name, *joined);
        let changed = if joined {
            entry.players.insert(name.into())
        } else {
            entry.players.remove(name)
        };
        changed.then(|| entry.players.iter().cloned().collect())
    });
    if let Ok(Some(players)) = presence {
        let _ = app.emit("hosted-server://presence", PresenceEvent { id, players });
    }
    let _ = app.emit("hosted-server://log", LogEvent { id, line: &line });
    if event == Some(Event::Ready) {
        mark_ready(app, id);
    }
}

fn mark_ready(app: &AppHandle, id: &str) {
    let transition = with(|table| {
        let entry = table.get_mut(id)?;
        if entry.state == Some(State::Stopping) && std::mem::take(&mut entry.stop_after_ready) {
            if let Some(stdin) = entry.stdin.clone() {
                tokio::spawn(request_save_stop(stdin));
            }
            return None;
        }
        if entry.state != Some(State::Starting) || entry.confirmed_port.is_none() {
            return None;
        }
        entry.state = Some(State::Running);
        if let Some(updates) = &entry.state_updates {
            updates.send_replace(State::Running);
        }
        Some(entry.opening_at.take())
    });
    if let Ok(Some(timer)) = transition {
        if let Some(timer) = timer {
            log::info!(
                "[hosted-server] Paper ready in {} ms",
                timer.elapsed().as_millis()
            );
        }
        if let Err(error) = app.emit(
            "hosted-server://state",
            StateEvent {
                id,
                state: State::Running,
                detail: None,
            },
        ) {
            log::warn!("[hosted-server] ready event failed: {error}");
        }
    }
}

/// Observe the current state and later changes without a frontend polling loop.
pub async fn wait_until_ready(id: &str) -> Result<(), String> {
    let mut updates = with(|table| {
        let entry = table.entry(id.to_owned()).or_default();
        let state = entry.state.unwrap_or(State::Stopped);
        entry
            .state_updates
            .get_or_insert_with(|| watch::channel(state).0)
            .subscribe()
    })?;
    tokio::time::timeout(Duration::from_secs(300), wait_ready(&mut updates))
        .await
        .map_err(|_| "server_start_timeout")?
}

async fn wait_ready(updates: &mut watch::Receiver<State>) -> Result<(), String> {
    loop {
        match *updates.borrow_and_update() {
            State::Running => return Ok(()),
            State::Stopping => return Err("server_start_cancelled".into()),
            State::Stopped => return Err("server_not_running".into()),
            State::Starting | State::Preparing => {}
        }
        updates
            .changed()
            .await
            .map_err(|_| "server_state_unavailable")?;
    }
}

#[tokio::test]
async fn wait_for_ready_is_event_driven_and_stop_is_a_failure() -> Result<(), String> {
    let (sender, mut states) = watch::channel(State::Preparing);
    sender.send_replace(State::Stopping);
    assert_eq!(
        wait_ready(&mut states).await.err().as_deref(),
        Some("server_start_cancelled")
    );
    sender.send_replace(State::Preparing);
    let (result, ()) = tokio::join!(wait_ready(&mut states), async {
        tokio::task::yield_now().await;
        sender.send_replace(State::Running);
    });
    result?;
    sender.send_replace(State::Stopped);
    assert_eq!(
        wait_ready(&mut states).await.err().as_deref(),
        Some("server_not_running")
    );
    Ok(())
}

/// Updates (if possible) and starts a stopped server. Returns once Java is spawned.
pub async fn start(
    paths: &LauncherPaths,
    app: &AppHandle,
    id: &str,
) -> Result<super::UpdateOutcome, String> {
    let claimed = with(|t| {
        let entry = t.entry(id.to_string()).or_default();
        if entry.state.is_some_and(State::active) {
            return false;
        }
        entry.assigned_port = None;
        entry.confirmed_port = None;
        entry.state = Some(State::Preparing);
        entry.opening_at = Some(Instant::now());
        entry.stop_after_ready = false;
        entry.state_updates = Some(watch::channel(State::Preparing).0);
        entry.log.clear();
        true
    })?;
    if !claimed {
        return Err("server_already_running".into());
    }
    set_state(app, id, State::Preparing, None);
    match spawn(paths, app, id).await {
        Ok(outcome) => Ok(outcome),
        Err(error) => {
            set_state(
                app,
                id,
                State::Stopped,
                (error != "server_start_cancelled").then(|| error.clone()),
            );
            Err(error)
        }
    }
}

async fn spawn(
    paths: &LauncherPaths,
    app: &AppHandle,
    id: &str,
) -> Result<super::UpdateOutcome, String> {
    let outcome = super::ensure_current(paths, id).await?;
    let manifest = &outcome.manifest;
    let server_dir = super::dir(paths, id)?;
    let verify_dir = server_dir.clone();
    let expected = manifest.clone();
    let verify = async move {
        tokio::task::spawn_blocking(move || {
            use super::paper::{self, Digest512Or256};
            use std::path::Path;
            use super::super::managed_fs;
            let root = managed_fs::root(&verify_dir)?;
            if let Some(fabric) = &expected.fabric {
                return fabric.verify(&root);
            }
            paper::verify_installed(
                &root,
                Path::new("paper.jar"),
                paper::jar_limit(),
                Digest512Or256::Sha256(&expected.paper_sha256),
            )?;
            for plugin in &expected.plugins {
                let path = Path::new("plugins").join(&plugin.file_name);
                paper::verify_installed(
                    &root,
                    &path,
                    paper::plugin_limit(),
                    Digest512Or256::Sha512(&plugin.sha512),
                )?;
            }
            let plugin = Path::new("plugins/HikyouPresence.jar");
            let bundled = super::PRESENCE;
            if managed_fs::inspect(&root,plugin)?.is_none() {
                managed_fs::write(&root,plugin,bundled,false)?;
            }
            use std::io::Read;
            use sha2::{Digest,Sha256};
            let read_plugin=|| -> Result<Vec<u8>,String>{
                let mut bytes=Vec::new();
                managed_fs::read_file(&root,plugin)?.take(65537)
                    .read_to_end(&mut bytes).map_err(|e|e.to_string())?;
                Ok(bytes)
            };
            let mut bytes=read_plugin()?;
            if matches!(hex::encode(Sha256::digest(&bytes)).as_str(),"568bfd8c1fec20bcc97153a37e67e9af7e63a1eef1205a636d2953a33aad75dd"|"7cb391552a428557d75bc4bd7eb4ed2e277b68db6d215ef294422ab21c17e01f"|"9a26934a11f24764edd9abdcb7e08c956e60506e1e2e5e76bf4aa5422b015973") {
                managed_fs::write(&root,plugin,bundled,true)?;
                bytes=read_plugin()?;
            }
            if bytes.as_slice()!=bundled {
                return Err("HikyouPresence.jar differs from bundled plugin; move the conflicting plugin before starting".to_string());
            }
            Ok::<_, String>(())
        })
        .await
        .map_err(|_| "server_artifact_verification_failed")?
    };
    let (_, java) = tokio::try_join!(
        verify,
        super::super::java::get_or_install_java(manifest.java_major, paths)
    )?;
    let mut command = Command::new(&java.path);
    command.env("HIKYOU_LOCAL_MAP", "1");
    command
        .arg(format!("-Xms{}M", manifest.memory_mb.min(1024)))
        .arg(format!("-Xmx{}M", manifest.memory_mb))
        .args([
            "-Dfile.encoding=UTF-8",
            "-Dstdout.encoding=UTF-8",
            "-Dstderr.encoding=UTF-8",
            "-Dterminal.jline=false",
        ])
        .arg("-jar")
        .arg(if manifest.fabric.is_some() {
            "fabric-server-launch.jar"
        } else {
            "paper.jar"
        })
        .arg("--nogui")
        .current_dir(&server_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(false);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    if state(id) == State::Stopping {
        return Err("server_start_cancelled".into());
    }
    let port = with(|table| -> Result<u16, String> {
        for _ in 0..16 {
            let port = allocate_port()?;
            if table
                .values()
                .any(|e| e.assigned_port == Some(port) && e.state.is_some_and(State::active))
            {
                continue;
            }
            let entry = table.get_mut(id).ok_or("server_start_cancelled")?;
            if entry.state != Some(State::Preparing) {
                return Err("server_start_cancelled".into());
            }
            entry.assigned_port = Some(port);
            return Ok(port);
        }
        Err("no_free_port".into())
    })??;
    if manifest.fabric.is_none() {
        command.args(["--host", "127.0.0.1"]);
    }
    command.arg("--port").arg(port.to_string());
    let mut child = command
        .spawn()
        .map_err(|e| format!("server_spawn_failed: {e}"))?;
    let stdin = child
        .stdin
        .take()
        .ok_or("server_spawn_failed: no console input")?;
    let (kill_tx, kill_rx) = oneshot::channel();
    with(|t| {
        let entry = t.entry(id.to_string()).or_default();
        entry.stdin = Some(Arc::new(AsyncMutex::new(stdin)));
        entry.kill = Some(kill_tx);
    })?;
    set_state(app, id, State::Starting, outcome.warning.clone());
    log::info!(
        "[hosted-server] Started {} ({} {})",
        id,
        if manifest.fabric.is_some() {
            "Fabric"
        } else {
            "Paper"
        },
        manifest.mc_version
    );
    for reader in [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let app = app.clone();
        let id = id.to_string();
        tokio::spawn(async move {
            if let Err(error) =
                read_console(BufReader::new(reader), |line| push_line(&app, &id, line)).await
            {
                log::error!("[hosted-server] Console read failed: {error}");
                push_line(&app, &id, format!("Console read failed: {error}"));
            }
        });
    }
    let app = app.clone();
    let id_owned = id.to_string();
    let lease = java.lease.clone();
    tokio::spawn(async move {
        let status = tokio::select! {
            status = child.wait() => status,
            _ = kill_rx => {
                if let Err(error) = child.kill().await {
                    log::warn!("[hosted-server] kill failed: {error}");
                }
                child.wait().await
            }
        };
        drop(lease);
        let detail = match status {
            Ok(status) if status.success() && state(&id_owned) == State::Starting => {
                Some("server_exited_before_ready".into())
            }
            Ok(status) if status.success() => None,
            Ok(status) => Some(format!(
                "exit {}",
                status.code().map_or("signal".into(), |c| c.to_string())
            )),
            Err(error) => Some(format!("wait failed: {error}")),
        };
        let _ = with(|t| {
            if let Some(entry) = t.get_mut(&id_owned) {
                entry.confirmed_port = None;
                entry.assigned_port = None;
                entry.stdin = None;
                entry.kill = None;
            }
        });
        log::info!(
            "[hosted-server] Stopped {id_owned} ({})",
            detail.as_deref().unwrap_or("clean")
        );
        set_state(&app, &id_owned, State::Stopped, detail);
    });
    Ok(outcome)
}

async fn request_save_stop(stdin: Arc<AsyncMutex<ChildStdin>>) {
    let mut stdin = stdin.lock().await;
    if let Err(error) = stdin.write_all(b"stop\n").await {
        log::warn!("stop command failed: {error}");
    }
    if let Err(error) = stdin.flush().await {
        log::warn!("stop flush failed: {error}");
    }
}

/// Asks the server to save and stop; kills it if it has not exited after a grace period.
pub async fn stop(app: &AppHandle, id: &str) -> Result<(), String> {
    let request = with(|t| {
        let entry = t.get_mut(id).ok_or("server_not_running")?;
        if entry.state == Some(State::Stopping) {
            return Ok::<_, String>(None);
        }
        let ready = match entry.state {
            Some(State::Running) => true,
            Some(State::Starting | State::Preparing) => false,
            _ => return Err("server_not_running".into()),
        };
        entry.stop_after_ready = !ready;
        entry.state = Some(State::Stopping);
        if let Some(tx) = &entry.state_updates {
            tx.send_replace(State::Stopping);
        }
        let _ = app.emit(
            "hosted-server://state",
            StateEvent {
                id,
                state: State::Stopping,
                detail: None,
            },
        );
        Ok(Some((
            entry.stdin.clone().filter(|_| ready),
            entry.state_updates.clone(),
        )))
    })??;
    let Some((stdin, instance)) = request else {
        return Ok(());
    };
    let id = id.to_owned();
    tokio::spawn(async move {
        tokio::time::sleep(STOP_GRACE).await;
        if let Ok(Some(kill)) = with(|t| {
            let e = t.get_mut(&id)?;
            if e.state != Some(State::Stopping)
                || !e.state_updates.as_ref()?.same_channel(instance.as_ref()?)
            {
                return None;
            }
            e.kill.take()
        }) {
            let _ = kill.send(());
        }
    });
    if let Some(stdin) = stdin {
        request_save_stop(stdin).await;
    }
    Ok(())
}

/// Called when the launcher exits: ask every server to stop, wait briefly, then kill the rest.
pub async fn stop_all(app: &AppHandle, wait: Duration) {
    let ids: Vec<String> = with(|t| {
        t.iter()
            .filter(|(_, e)| matches!(e.state, Some(State::Starting | State::Running)))
            .map(|(id, _)| id.clone())
            .collect()
    })
    .unwrap_or_default();
    for id in &ids {
        let _ = stop(app, id).await;
    }
    let deadline = tokio::time::Instant::now() + wait;
    while tokio::time::Instant::now() < deadline && ids.iter().any(|id| state(id) != State::Stopped)
    {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    for id in ids.iter().filter(|id| state(id) != State::Stopped) {
        if let Ok(Some(kill)) = with(|t| t.get_mut(id).and_then(|e| e.kill.take())) {
            let _ = kill.send(());
        }
    }
}

/// Sends one console command to a running server (MVP: used for `say`/`list` style commands).
pub async fn command(id: &str, line: &str) -> Result<(), String> {
    if line.len() > 1024
        || line.encode_utf16().count() > 256
        || line.chars().any(char::is_control)
        || line.trim().is_empty()
    {
        return Err("invalid_console_command".into());
    }
    let stdin = with(|t| {
        t.get(id)
            .filter(|e| e.state == Some(State::Running))
            .and_then(|e| e.stdin.clone())
    })?
    .ok_or("server_not_running")?;
    let mut stdin = stdin.lock().await;
    stdin
        .write_all(format!("{}\n", line.trim()).as_bytes())
        .await
        .map_err(|e| format!("console_write_failed: {e}"))?;
    stdin
        .flush()
        .await
        .map_err(|e| format!("console_write_failed: {e}"))
}
