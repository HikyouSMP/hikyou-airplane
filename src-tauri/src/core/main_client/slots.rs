use super::*;
use std::io::Read;

// A path is a role, not an identity. Recovery can rediscover each generation
// from its profile after any individual rename, without a second index.
pub(super) fn resolve<'a>(dir: &Dir, id: &'a str) -> Result<&'a str, String> {
    for name in SLOT_PAIRS
        .into_iter()
        .flat_map(|(role, legacy)| [role, legacy])
    {
        if fs::inspect(dir, Path::new(name))?.is_none() {
            continue;
        }
        let file = fs::read_file(dir, &Path::new(name).join("profile.json"))?;
        let p: Profile =
            serde_json::from_reader(file.take(1_048_576)).map_err(|_| "invalid_client_metadata")?;
        if p.id == id {
            return Ok(name);
        }
    }
    Ok(id)
}

pub(crate) fn slot<'a>(root: &Path, id: &'a str) -> Result<&'a str, String> {
    let base = fs::root(root)?;
    resolve(&fs::directory(&base, Path::new(VERSIONS), false)?, id)
}

pub(super) fn normalize(paths: &LauncherPaths, active: Option<&str>) -> Result<(), String> {
    let mut clients = catalog(paths)?;
    clients.sort_by_key(|p| std::cmp::Reverse((Some(p.id.as_str()) == active, p.created_at)));
    let Some(first) = clients.first() else {
        return Ok(());
    };
    let second = clients.iter().find(|p| p.mc_version != first.mc_version);
    let root = fs::root(&paths.root())?;
    let dir = fs::directory(&root, Path::new(VERSIONS), false)?;
    for (role, legacy) in SLOT_PAIRS {
        if fs::inspect(&dir, Path::new(role))?.is_some()
            && fs::inspect(&dir, Path::new(legacy))?.is_some()
        {
            return Err("client_layout_conflict".into());
        }
    }
    let mut moves = Vec::new();
    let mut leases = Vec::new();
    for p in &clients {
        let from = resolve(&dir, &p.id)?;
        let to = if p.id == first.id {
            CURRENT
        } else if second.is_some_and(|v| v.id == p.id) {
            PREVIOUS
        } else {
            &p.id
        };
        if from == to {
            continue;
        }
        leases.push(mod_runtime::play_lease(paths, &p.id)?);
        if running_processes::is_active(&p.id) {
            return Err("close_minecraft_before_client_update".into());
        }
        moves.push((from, p.id.as_str(), to));
    }
    if moves.is_empty() {
        return Ok(());
    }
    use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};
    let system = System::new_with_specifics(
        RefreshKind::nothing()
            .with_processes(ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always)),
    )
    .map_err(|_| "process_inspection_failed")?;
    let base = paths.root().join(VERSIONS);
    let canonical = base.canonicalize().map_err(|e| e.to_string())?;
    if system.processes().values().any(|p| {
        p.cmd().windows(2).any(|a| {
            a[0] == "--gameDir"
                && (Path::new(&a[1]).starts_with(&base)
                    || Path::new(&a[1])
                        .canonicalize()
                        .is_ok_and(|v| v.starts_with(&canonical)))
        })
    }) {
        return Err("close_minecraft_before_client_update".into());
    }
    for &(from, id, _) in &moves {
        if from != id {
            fs::rename_new(&dir, from.as_ref(), &dir, id.as_ref()).map_err(|e| e.to_string())?;
        }
    }
    for &(_, id, to) in &moves {
        if id != to {
            fs::rename_new(&dir, id.as_ref(), &dir, to.as_ref()).map_err(|e| e.to_string())?;
        }
    }
    fs::sync_dir(&dir)
}

pub(crate) async fn publish(paths: &LauncherPaths, id: &str) -> Result<(), String> {
    let mut guards = Vec::new();
    let mut ids = catalog(paths)?
        .into_iter()
        .map(|p| p.id)
        .collect::<Vec<_>>();
    ids.sort();
    for key in ids {
        guards.push(mod_runtime::edit_guard(paths, &key).await?);
        idle(paths, &key).await?;
    }
    normalize(paths, Some(id))?;
    drop(guards);
    rotation::retain_locked(paths, id).await
}
