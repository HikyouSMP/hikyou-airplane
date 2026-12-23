pub(in crate::core) mod archive;
pub(crate) mod atomic_file;
pub mod cache;
pub mod launcher_state;
pub(in crate::core) mod managed_fs;
pub mod paths;
pub(crate) mod settings_store;

// Move only recognized files, without following links or replacing an existing credential.
// The newest layout wins: an older copy is set aside in `accounts/replaced`, never deleted.
// Each rename is independently recoverable on the next call.
pub(crate) fn account_directory(
    root: &std::path::Path,
    accepts: fn(&str) -> bool,
) -> Result<std::path::PathBuf, String> {
    use managed_fs as fs;
    use std::path::Path;
    let base = fs::root_or_create(root)?;
    let accounts = fs::directory(&base, Path::new("accounts"), true)?;
    let minecraft = fs::directory(&accounts, Path::new("minecraft"), true)?;
    let mut pending = std::collections::BTreeMap::new();
    let mut replaced = Vec::new();
    for source in [&accounts, &base] {
        for item in source.entries().map_err(|_| "accounts_unreadable")? {
            let name = item.map_err(|_| "account_entry_unreadable")?.file_name();
            if !name.to_str().is_some_and(accepts) {
                continue;
            }
            let path = Path::new(&name);
            let current = fs::inspect(&minecraft, path)?;
            if !fs::inspect(source, path)?.is_some_and(|m| m.is_file())
                || current.as_ref().is_some_and(|m| !m.is_file())
            {
                return Err("account_migration_conflict".into());
            }
            if current.is_some() || pending.contains_key(&name) {
                replaced.push((name, source));
            } else {
                pending.insert(name, source);
            }
        }
    }
    if !replaced.is_empty() {
        let archive = fs::directory(&accounts, Path::new("replaced"), true)?;
        for (name, source) in replaced {
            let kept = format!("{}-{}", uuid::Uuid::new_v4(), name.to_string_lossy());
            fs::rename_new(source, &name, &archive, kept.as_ref())
                .map_err(|_| "account_migration_failed")?;
            fs::sync_dir(&archive)?;
            fs::sync_dir(source)?;
            log::warn!("[accounts] Set aside an older copy of a saved account");
        }
    }
    for (name, source) in pending {
        fs::rename_new(source, &name, &minecraft, &name).map_err(|_| "account_migration_failed")?;
        fs::sync_dir(&minecraft)?;
        fs::sync_dir(source)?;
    }
    Ok(root.join("accounts").join("minecraft"))
}
