//! Retain one last-known-good options file outside the replaceable client tree.
use super::{fs, owns, profile};
use std::{io::Read, path::Path};

const SAVED: &str = "state/client-options/options.txt";
const LIMIT: u64 = 1024 * 1024;

fn transfer(root: &Path, id: &str, restore: bool) -> Result<(), String> {
    if !owns(id) {
        return Ok(());
    }
    let options = profile::relative_dir(root, id)?.join(".minecraft/options.txt");
    let root = fs::root(root)?;
    let saved = Path::new(SAVED);
    let (source, target) = if restore {
        if fs::inspect(&root, &options)?.is_some() {
            return Ok(());
        }
        (saved, options.as_path())
    } else {
        (options.as_path(), saved)
    };
    if fs::inspect(&root, source)?.is_none() {
        return Ok(());
    }
    let mut data = String::new();
    fs::read_file(&root, source)?
        .take(LIMIT + 1)
        .read_to_string(&mut data)
        .map_err(|_| "client_options_read_failed")?;
    if data.len() > LIMIT as usize
        || data.contains('\0')
        || !data.lines().any(|s| s.starts_with("version:"))
        || !data.lines().any(|s| s.starts_with("renderDistance:"))
        || !data.lines().any(|s| s.starts_with("key_"))
    {
        return Err("invalid_client_options".into());
    }
    fs::write(&root, target, data.as_bytes(), !restore)
}

pub(crate) fn restore_missing(root: &Path, id: &str) -> Result<(), String> {
    transfer(root, id, true)
}

pub(crate) fn checkpoint(root: &Path, id: &str) -> Result<(), String> {
    transfer(root, id, false)
}

/// ViaFabricPlus can persist a localized label that getClosest cannot restore.
/// Airplane owns this one field only for managed multiplayer quick-play.
pub(crate) fn init_protocol(game: &Path) -> Result<(), String> {
    const AUTO_DETECT: &str = "version_title.viafabricplus.auto_detect";
    let root = fs::root(game)?;
    let dir = fs::directory(&root, Path::new("config/viafabricplus"), true)?;
    let path = Path::new("settings.json");
    let exists = fs::inspect(&dir, path)?.is_some();
    let mut settings = serde_json::json!({});
    if exists {
        let mut bytes = Vec::new();
        fs::read_file(&dir, path)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "via_settings_read_failed")?;
        if bytes.len() as u64 > LIMIT {
            return Err("via_settings_oversized".into());
        }
        settings = serde_json::from_slice(&bytes).map_err(|_| "invalid_via_settings")?;
        if !settings.is_object() {
            return Err("invalid_via_settings".into());
        }
        if settings.get("selected-protocol-version").is_some() {
            return Ok(());
        }
        if let Some(selected) = settings.get("selected_protocol_version") {
            if !selected.is_string() {
                return Err("invalid_via_settings".into());
            }
            if selected == AUTO_DETECT {
                return Ok(());
            }
        }
    }
    settings["selected_protocol_version"] = AUTO_DETECT.into();
    fs::write(
        &dir,
        path,
        &serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?,
        exists,
    )
}

#[test]
fn protocol_quick_play_restores_auto_after_localized_save() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::tempdir()?;
    init_protocol(root.path())?;
    let path = root.path().join("config/viafabricplus/settings.json");
    assert!(std::fs::read_to_string(&path)?.contains("version_title.viafabricplus.auto_detect"));
    std::fs::write(
        &path,
        r#"{"selected_protocol_version":"a","native_protocol_version":"a","custom":1}"#,
    )?;
    init_protocol(root.path())?;
    let result: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(result["custom"], 1);
    assert_eq!(
        result["selected_protocol_version"],
        "version_title.viafabricplus.auto_detect"
    );
    for name in ["Auto Detect (1.7+ servers)", "自動検出", "26.4.1"] {
        let saved = serde_json::json!({"selected_protocol_version":name,"native_protocol_version":"26.4.1","favorite_protocol_versions":["26.3"]});
        std::fs::write(&path, serde_json::to_vec(&saved)?)?;
        init_protocol(root.path())?;
        let next: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        assert_eq!(
            next["selected_protocol_version"],
            "version_title.viafabricplus.auto_detect"
        );
        assert_eq!(
            next["favorite_protocol_versions"],
            saved["favorite_protocol_versions"]
        );
    }
    std::fs::write(&path, "{")?;
    assert!(init_protocol(root.path()).is_err());
    assert_eq!(std::fs::read_to_string(&path)?, "{");
    Ok(())
}
