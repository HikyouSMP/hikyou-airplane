use super::*;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::PathBuf};

type Files = BTreeMap<PathBuf, [u8; 32]>;

fn scan(root: &Dir, path: &Path, files: &mut Files) -> Result<(), String> {
    if path.components().count() > 68 || files.len() > 500_000 {
        return Err("client_compare_limit".into());
    }
    let dir = if path.as_os_str().is_empty() {
        root.try_clone().map_err(|e| e.to_string())?
    } else {
        fs::directory(root, path, false)?
    };
    for entry in dir.entries().map_err(|e| e.to_string())? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        let child = path.join(name);
        let meta = fs::inspect(root, &child)?.ok_or("client_source_changed")?;
        if meta.is_dir() {
            scan(root, &child, files)?;
            continue;
        }
        let mut file = fs::read_file(root, &child)?;
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 32768];
        let mut length = 0u64;
        loop {
            let n = io::Read::read(&mut file, &mut buffer).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            length += n as u64;
            hash.update(&buffer[..n]);
        }
        if length != meta.len() {
            return Err("client_source_changed".into());
        }
        files.insert(child, hash.finalize().into());
    }
    Ok(())
}

// Compare against the handoff, not today's successor: the user is expected
// to change their settings in the new client.
fn digest(dir: &Dir) -> Result<[u8; 32], String> {
    let mut files = Files::new();
    scan(dir, Path::new(""), &mut files)?;
    let mut hash = Sha256::new();
    for (path, content) in files {
        hash.update(path.as_os_str().as_encoded_bytes());
        hash.update([0]);
        hash.update(content);
    }
    Ok(hash.finalize().into())
}

pub(super) fn record(
    root: &Dir,
    old: &Dir,
    new: &Dir,
    source: &str,
    target: &str,
) -> Result<(), String> {
    let mut copied = Files::new();
    scan(old, Path::new(""), &mut copied)?;
    let mut output = Files::new();
    scan(new, Path::new(""), &mut output)?;
    for (path, hash) in &copied {
        if path == Path::new("profile.json")
            || path.starts_with(".minecraft/logs")
            || path.starts_with(".minecraft/crash-reports")
            || path.file_name().is_some_and(|n| n == "session.lock")
        {
            continue;
        }
        if output.get(path) == Some(hash) {
            continue;
        }
        let dest = Path::new("imported").join(source).join(
            path.strip_prefix(".minecraft")
                .map_err(|_| "unknown_client_file")?,
        );
        if output.get(&dest) != Some(hash) {
            log::warn!("Uncopied client file; automatic rotation disabled for this generation");
            return Ok(());
        }
    }
    let mut proof = Sha256::new();
    for (path, content) in copied {
        proof.update(path.as_os_str().as_encoded_bytes());
        proof.update([0]);
        proof.update(content);
    }
    fs::write(
        root,
        &Path::new("state/client-handoffs").join(source).join(target),
        &proof.finalize(),
        false,
    )
}

fn remove_copied(root: &Dir, source: &str, kept: &[Profile]) -> Result<(), String> {
    use std::io::Read;
    let versions = fs::directory(root, Path::new(VERSIONS), false)?;
    let name = slots::resolve(&versions, source)?;
    let dir = fs::directory(&versions, Path::new(name), false)?;
    let actual = digest(&dir)?;
    for p in kept {
        let receipt = Path::new("state/client-handoffs").join(source).join(&p.id);
        if fs::inspect(root, &receipt)?.is_none() {
            continue;
        }
        let mut expected = Vec::new();
        fs::read_file(root, &receipt)?
            .take(33)
            .read_to_end(&mut expected)
            .map_err(|e| e.to_string())?;
        if expected.as_slice() != actual {
            continue;
        }
        drop(dir);
        versions.remove_dir_all(name).map_err(|e| e.to_string())?;
        fs::sync_dir(&versions)?;
        return Ok(());
    }
    // A receipt to an intermediate generation is not proof that the final
    // successor still has a copy. Retain the complete object outside discovery.
    drop(dir);
    if name != source || !owns(source) {
        return Err("client_not_confirmed_copied".into());
    }
    let recovery = fs::directory(root, Path::new("state/client-recovery"), true)?;
    fs::rename_new(&versions, name.as_ref(), &recovery, name.as_ref())
        .map_err(|_| "client_recovery_move_failed")?;
    fs::sync_dir(&recovery)?;
    fs::sync_dir(&versions)?;
    log::warn!("Retained an unverified generation in state/client-recovery");
    Ok(())
}

pub async fn retain(paths: &LauncherPaths, active: &str) -> Result<(), String> {
    let _rotation = CREATION.lock().await;
    retain_locked(paths, active).await
}

// Publication already owns CREATION; do not wait for the JVM to start.
pub(super) async fn retain_locked(paths: &LauncherPaths, active: &str) -> Result<(), String> {
    let mut clients = catalog(paths)?;
    if !clients.iter().any(|p| p.id == active) {
        return Err("main_client_missing".into());
    }
    clients.sort_by_key(|p| std::cmp::Reverse((p.id == active, p.created_at)));
    let mut kept = Vec::new();
    let mut old = Vec::new();
    for p in clients {
        if kept.len() < 2
            && !kept
                .iter()
                .any(|item: &Profile| item.mc_version == p.mc_version)
        {
            kept.push(p)
        } else {
            old.push(p)
        }
    }
    if old.is_empty() {
        return Ok(());
    }
    for p in old.into_iter().rev() {
        let _guard = mod_runtime::edit_guard(paths, &p.id).await?;
        let _lease = mod_runtime::play_lease(paths, &p.id)?;
        idle(paths, &p.id).await?;
        let paths = paths.clone();
        let keep = kept.clone();
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let root = fs::root(&paths.root())?;
            remove_copied(&root, &p.id, &keep)
        })
        .await
        .map_err(|e| e.to_string())??;
    }
    Ok(())
}
