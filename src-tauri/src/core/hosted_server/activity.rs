//! A bounded projection of Paper's existing local log; no separate chat archive.
use crate::core::{groups::validate_player_name, managed_fs, paths::LauncherPaths};
use serde::Serialize;
mod translations;
use std::{
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Serialize)]
pub struct Event {
    time: String,
    kind: &'static str,
    player: String,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    japanese_title: Option<String>,
}

#[derive(Serialize)]
pub struct Snapshot {
    events: Vec<Event>,
    markers: Vec<Marker>,
    marker_error: bool,
    saved_positions: bool,
}
#[derive(Clone, Serialize, serde::Deserialize)]
pub struct Marker {
    pub(super) name: String,
    x: f64,
    z: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    yaw: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    activity: Option<PlayerActivity>,
}

#[derive(Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum PlayerActivity {
    Crafting,
    Trading,
}

pub(super) fn decode_frame(frame: &str) -> Option<Vec<Marker>> {
    if frame.len() > 4096 {
        return None;
    }
    let points: Vec<Marker> = serde_json::from_str(frame).ok()?;
    let mut names = std::collections::HashSet::new();
    (points.len() <= 32
        && points.iter().all(|p| {
            validate_player_name(&p.name).is_ok()
                && names.insert(p.name.to_ascii_lowercase())
                && p.x.abs() <= 30_000_000.0
                && p.z.abs() <= 30_000_000.0
                && p.yaw.is_some_and(f64::is_finite)
        }))
    .then_some(points)
}

#[test]
fn live_frames_are_bounded_and_complete() {
    let point = r#"{"name":"Kai","x":0,"z":-2,"yaw":90}"#;
    assert!(decode_frame(&format!("[{point}]")).is_some());
    assert!(decode_frame(&format!("[{point},{point}]")).is_none());
    assert!(decode_frame(&format!("[{}]", point.replace("-2", "30000001"))).is_none());
    assert!(decode_frame("[]").is_some());
    assert!(decode_frame("[{").is_none());
}

fn decode_markers(bytes: &[u8], now: i64) -> Result<Vec<Marker>, String> {
    #[derive(serde::Deserialize)]
    struct Feed {
        timestamp: i64,
        #[serde(default)]
        protected: bool,
        players: Vec<Player>,
    }
    #[derive(serde::Deserialize)]
    struct Player {
        world: String,
        #[serde(flatten)]
        point: Marker,
    }
    let feed: Feed = serde_json::from_slice(bytes).map_err(|_| "map_positions_invalid")?;
    if feed.protected || !(0..=15_000).contains(&now.saturating_sub(feed.timestamp)) {
        return Ok(vec![]);
    }
    let mut seen = std::collections::HashSet::new();
    Ok(feed
        .players
        .into_iter()
        .filter(|p| {
            p.world == "world"
                && validate_player_name(&p.point.name).is_ok()
                && p.point.x.abs() <= 30_000_000.0
                && p.point.z.abs() <= 30_000_000.0
                && seen.insert(p.point.name.to_ascii_lowercase())
        })
        .take(128)
        .map(|p| p.point)
        .collect())
}
fn markers(paths: &LauncherPaths, id: &str) -> Result<(Vec<Marker>, bool), String> {
    let (state, online) = super::runtime::snapshot(id)?;
    if state != super::runtime::State::Running {
        return Ok((vec![], false));
    }
    let root = managed_fs::root(&paths.root())?;
    let relative = format!("hosted-servers/{id}/plugins/dynmap/web/standalone/dynmap_world.json");
    let path = Path::new(&relative);
    if managed_fs::inspect(&root, path)?.is_none() {
        // Never bypass a configured map provider's hidden-player policy.
        let provider = format!("hosted-servers/{id}/plugins/dynmap");
        if managed_fs::inspect(&root, Path::new(&provider))?.is_some() {
            return Err("map_positions_unavailable".into());
        }
        if let Some(points) = super::runtime::positions(id)? {
            return Ok((points, false));
        }
        let server = super::map::descend(&root, &format!("hosted-servers/{id}"))?
            .ok_or("map_directory_unreadable")?;
        return Ok((
            saved_markers(&server, &online, &super::runtime::log(id))?,
            !online.is_empty(),
        ));
    }
    let mut bytes = Vec::new();
    managed_fs::read_file(&root, path)?
        .take(512 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "map_positions_unreadable")?;
    if bytes.len() > 512 * 1024 {
        return Err("map_positions_oversized".into());
    }
    Ok((
        decode_markers(&bytes, chrono::Utc::now().timestamp_millis())?,
        false,
    ))
}

#[derive(serde::Deserialize)]
struct SavedPlayer {
    #[serde(alias = "Dimension")]
    dimension: String,
    #[serde(alias = "Pos")]
    pos: [f64; 3],
    #[serde(alias = "Rotation")]
    rotation: Option<[f64; 2]>,
}

fn location(name: &str, player: SavedPlayer) -> Option<Marker> {
    let [x, _, z] = player.pos;
    if player.dimension != "minecraft:overworld"
        || !x.is_finite()
        || !z.is_finite()
        || x.abs() > 30_000_000.0
        || z.abs() > 30_000_000.0
    {
        return None;
    }
    Some(Marker {
        name: name.to_string(),
        x,
        z,
        activity: None,
        yaw: player.rotation.map(|r| r[0]).filter(|a| a.is_finite()),
    })
}

fn login_position(name: &str, log: &[String]) -> Option<Marker> {
    let prefix = format!("{name}[");
    let line = log
        .iter()
        .rev()
        .filter_map(|l| super::console::console_info(l))
        .find(|m| m.starts_with(&prefix) && m.contains("] logged in with entity id "))?;
    let (_, coords) = line.split_once(" at ([world]")?;
    let mut values = coords
        .strip_suffix(')')?
        .split(',')
        .map(|v| v.trim().parse::<f64>().ok());
    let pos = [values.next()??, values.next()??, values.next()??];
    if values.next().is_some() {
        return None;
    }
    location(
        name,
        SavedPlayer {
            dimension: "minecraft:overworld".into(),
            pos,
            rotation: None,
        },
    )
}

fn saved_markers(
    dir: &cap_std::fs::Dir,
    online: &[String],
    log: &[String],
) -> Result<Vec<Marker>, String> {
    use super::map::{decode, open};
    use flate2::read::GzDecoder;
    #[derive(serde::Deserialize)]
    struct Member {
        name: String,
        uuid: uuid::Uuid,
    }
    if online.is_empty() {
        return Ok(Vec::new());
    }
    let mut members = Vec::<Member>::new();
    if let Some(file) = open(dir, Path::new("whitelist.json"))? {
        if file
            .metadata()
            .map_err(|_| "map_positions_unreadable")?
            .len()
            > 1024 * 1024
        {
            return Err("map_positions_oversized".into());
        }
        members =
            serde_json::from_reader(file.take(1024 * 1024)).map_err(|_| "map_whitelist_invalid")?;
    }
    let mut points = Vec::new();
    for name in online.iter().take(32) {
        validate_player_name(name)?;
        let mut saved = None;
        if let Some(member) = members.iter().find(|m| m.name.eq_ignore_ascii_case(name)) {
            for folder in ["world/players/data", "world/playerdata"] {
                let path = format!("{folder}/{}.dat", member.uuid);
                if let Some(file) = open(dir, Path::new(&path))? {
                    saved = Some(decode::<SavedPlayer>(GzDecoder::new(
                        file.take(2 * 1024 * 1024),
                    ))?);
                    break;
                }
            }
        }
        let point = match saved {
            Some(data) => location(name, data),
            None => login_position(name, log),
        };
        if let Some(point) = point {
            points.push(point);
        }
    }
    Ok(points)
}

pub fn snapshot(paths: &LauncherPaths, id: &str) -> Result<Snapshot, String> {
    let events = recent(paths, id)?;
    let (markers, saved_positions, marker_error) = match markers(paths, id) {
        Ok((points, saved)) => (points, saved, false),
        Err(_) => (vec![], false, true),
    };
    Ok(Snapshot {
        events,
        markers,
        marker_error,
        saved_positions,
    })
}

#[test]
fn reads_saved_overworld_coordinates_only_for_online_players()
-> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;
    #[derive(Serialize)]
    #[serde(rename_all = "PascalCase")]
    struct Fixture {
        dimension: String,
        pos: Vec<f64>,
        rotation: Vec<f32>,
    }
    let temp = tempfile::tempdir()?;
    let dir = managed_fs::root(temp.path())?;
    let id = uuid::Uuid::new_v4();
    std::fs::write(
        temp.path().join("whitelist.json"),
        format!(r#"[{{"name":"Ren","uuid":"{id}"}}]"#),
    )?;
    let data = temp.path().join("world/players/data");
    std::fs::create_dir_all(&data)?;
    for dimension in ["minecraft:overworld", "minecraft:the_nether"] {
        let nbt = fastnbt::to_bytes(&Fixture {
            dimension: dimension.into(),
            pos: vec![4.0, 60.0, -5.0],
            rotation: vec![30.0, 0.0],
        })?;
        let mut out = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        out.write_all(&nbt)?;
        std::fs::write(data.join(format!("{id}.dat")), out.finish()?)?;
        assert!(saved_markers(&dir, &[], &[])?.is_empty());
        let points = saved_markers(&dir, &["Ren".into()], &[])?;
        assert_eq!(
            points.first().map(|p| (p.x, p.z, p.yaw)),
            (dimension == "minecraft:overworld").then_some((4.0, -5.0, Some(30.0)))
        );
    }
    Ok(())
}

#[test]
fn paper_login_markers_require_overworld_and_real_log_prefix() {
    let line =
        "[12:00:00 INFO]: Ren[/127.0.0.1:1] logged in with entity id 5 at ([world]1.5, 64, -2)";
    assert_eq!(
        login_position("Ren", &[line.into()]).map(|p| (p.x, p.z)),
        Some((1.5, -2.0))
    );
    for invalid in [
        line.replace("[world]", "[world_nether]"),
        line.replace("Ren", "<Alex> Ren"),
        line.replace("1.5", "NaN"),
    ] {
        assert!(login_position("Ren", &[invalid]).is_none());
    }
}

#[test]
fn only_projects_current_public_overworld_markers() -> Result<(), String> {
    let data = br#"{"timestamp":100,"players":[{"world":"world","name":"Alex","x":0,"z":2},
        {"world":"world","name":"alex","x":0,"z":1},
        {"world":"-hidden-player-","name":"Hidden","x":0,"z":0},
        {"world":"world_nether","name":"Sam","x":0,"z":0}]}"#;
    assert_eq!(decode_markers(data, 110)?.len(), 1);
    assert!(decode_markers(data, 20_000)?.is_empty());
    assert!(decode_markers(br#"{"timestamp":100,"protected":true,"players":[{"world":"world","name":"Alex","x":1,"z":1}]}"#,110)?.is_empty());
    Ok(())
}

#[cfg(test)]
fn event(line: &str) -> Option<Event> {
    let lang = translations::Language::compile(
        [
            ("death.attack.drown".into(), "%1$s drowned".into()),
            (
                "chat.type.advancement.task".into(),
                "%s has made the advancement %s".into(),
            ),
            (
                "chat.type.advancement.challenge".into(),
                "%s has completed the challenge %s".into(),
            ),
            (
                "chat.type.advancement.goal".into(),
                "%s has reached the goal %s".into(),
            ),
        ]
        .into(),
        &Default::default(),
    );
    parse_event(line, &lang)
}

fn parse_event(line: &str, lang: &translations::Language) -> Option<Event> {
    let (time, rest) = line.strip_prefix('[')?.split_once("] [")?;
    if time.len() != 8
        || !time.bytes().enumerate().all(|(i, b)| {
            if i == 2 || i == 5 {
                b == b':'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return None;
    }
    let (thread, msg) = rest.split_once("/INFO]: ")?;
    if thread != "Server thread" && !thread.starts_with("Async Chat Thread") {
        return None;
    }
    if msg.len() > 2048 || msg.chars().any(char::is_control) {
        return None;
    }
    let mut localized = None;
    let (kind, player, text) = if let Some(chat) = msg.strip_prefix('<') {
        let (name, body) = chat.split_once("> ")?;
        ("chat", name, body)
    } else {
        if thread != "Server thread" {
            return None;
        }
        // Newer Paper labels public system messages. Do not broaden chat parsing
        // to command feedback or private system messages.
        let public = msg.strip_prefix("System chat: ").unwrap_or(msg);
        let (kind, name, translation) = lang.classify(public)?;
        localized = translation;
        (kind, name, public)
    };
    validate_player_name(player).ok()?;
    Some(Event {
        japanese_title: localized,
        time: time.into(),
        kind,
        player: player.into(),
        text: text.into(),
    })
}

pub fn recent(paths: &LauncherPaths, id: &str) -> Result<Vec<Event>, String> {
    super::checked_id(id)?;
    let root = managed_fs::root(&paths.root())?;
    let relative = format!("hosted-servers/{id}/logs/latest.log");
    let path = Path::new(&relative);
    if managed_fs::inspect(&root, path)?.is_none() {
        return Ok(Vec::new());
    }
    let mut file = managed_fs::read_file(&root, path)?;
    let length = file.metadata().map_err(|_| "activity_unreadable")?.len();
    let start = length.saturating_sub(128 * 1024);
    file.seek(SeekFrom::Start(start))
        .map_err(|_| "activity_unreadable")?;
    let mut bytes = Vec::new();
    file.take(length - start)
        .read_to_end(&mut bytes)
        .map_err(|_| "activity_unreadable")?;
    let mut lines = bytes.split_inclusive(|&b| b == b'\n');
    if start > 0 {
        lines.next();
    }
    let language = translations::language(paths, &super::read_manifest(paths, id)?.mc_version)?;
    let mut events = std::collections::VecDeque::new();
    for line in lines {
        if line.ends_with(b"\n")
            && let Ok(line) = std::str::from_utf8(line)
            && let Some(item) = parse_event(line.trim_end_matches(['\r', '\n']), &language)
        {
            if events.len() == 32 {
                events.pop_front();
            }
            events.push_back(item);
        }
    }
    Ok(events.into())
}

#[test]
fn paper_system_advancements_are_public_activity() {
    for body in [
        "has made the advancement [Monster Hunter]",
        "has completed the challenge [Test]",
        "has reached the goal [Test]",
    ] {
        let line = format!("[14:52:06] [Server thread/INFO]: System chat: Alex {body}");
        assert!(
            matches!(event(&line), Some(item) if item.kind=="advancement" && item.player=="Alex" && item.text==format!("Alex {body}"))
        );
    }
}

#[test]
fn excludes_private_console_and_plugin_messages() {
    for text in [
        "A whispers to you: secret",
        "A issued server command: /msg B secret",
        "[Plugin] <A> hello",
        "System chat: [Alex: Revoked 12 advancements from Alex]",
        "System chat: <Alex> private",
        "A[/127.0.0.1] logged in",
    ] {
        assert!(event(&format!("[12:00:00] [Server thread/INFO]: {text}")).is_none());
    }
    assert_eq!(
        event("[12:00:00] [Server thread/INFO]: <Alex> Bob died").map(|e| e.kind),
        Some("chat")
    );
    assert_eq!(
        event("[12:00:00] [Server thread/INFO]: Bob drowned").map(|e| e.kind),
        Some("death")
    );
}
