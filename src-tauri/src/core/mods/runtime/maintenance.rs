//! Background policy: no notification for a skipped check, no publication on failure.
use super::{PREPARATION_REQUESTED, migrate_smart, mod_intent, recipe, refresh_smart, workspace};
use crate::core::{
    mods::repository::{ModRepository, ModRevision},
    paths::LauncherPaths,
    profile, running_processes,
};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::Emitter;

const POLL: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(300);

#[derive(Default)]
struct Attempts(HashMap<String, (Instant, String)>);

impl Attempts {
    fn begin(&mut self, id: &str, signature: String, now: Instant) -> bool {
        if self.0.get(id).is_some_and(|(then, previous)| {
            previous == &signature && now.duration_since(*then) < RETRY
        }) {
            return false;
        }
        self.0.insert(id.to_owned(), (now, signature));
        true
    }
}

async fn check_profile(
    paths: &LauncherPaths,
    id: &str,
    startup: bool,
    attempts: &mut Attempts,
) -> Result<Option<ModRevision>, String> {
    let smart = profile::is_smart_profile_ref(id);
    if !smart && running_processes::is_active(id) {
        return Ok(None);
    }
    let desired = mod_intent::load(&paths.root(), id)?
        .map(|intent| intent.fingerprint())
        .transpose()?
        .unwrap_or_default();
    let workspace = workspace::fingerprint(&paths.checked_profile_game_dir(id)?)?;
    let signature = format!("{}:{desired}:{workspace}", recipe()?);
    if !attempts.begin(id, signature, Instant::now()) {
        return Ok(None);
    }
    let repo = ModRepository::new(&paths.root());
    if smart && repo.head(id)?.is_none() {
        migrate_smart(paths, id).await?;
    }
    let mut repair = false;
    if startup
        && let Some(head) = repo.head(id)?
        && let Err(error) = tokio::task::spawn_blocking(move || repo.verify(&head))
            .await
            .map_err(|e| e.to_string())?
    {
        log::warn!("[mods] Stored revision needs repair: {error}");
        repair = true;
    }
    refresh_smart(paths, id, repair).await.map(Some)
}

pub(crate) fn notify_prepared(
    app: &tauri::AppHandle,
    id: &str,
    mc_version: &str,
    loader: &str,
    loader_version: Option<&str>,
    resolved_at: &str,
) {
    if let Err(error) = app.emit("mods://prepared", serde_json::json!({
        "profileId": id,
        "resolved": { "mcVersion": mc_version, "loader": loader, "loaderVersion": loader_version, "resolvedAt": resolved_at }
    })) {
        log::warn!("[mods] Prepared event failed: {error}");
    }
}

pub async fn maintain(paths: Arc<LauncherPaths>, app: tauri::AppHandle) {
    let mut attempts = Attempts::default();
    let mut startup = true;
    loop {
        if let Err(error) = crate::core::profile_creation::recover(&paths).await {
            log::warn!("[mods] Profile initialization recovery failed: {error}");
        }
        let settings = match crate::core::settings_store::read(&paths.root()) {
            Ok(settings) => settings,
            Err(error) => {
                log::warn!("[mods] Maintenance blocked by unreadable settings: {error}");
                tokio::time::sleep(POLL).await;
                continue;
            }
        };
        for profile in profile::list_profiles(&paths.root()).await {
            let enabled = match profile.smart_key.as_deref() {
                Some("latest-plus") => settings
                    .pointer("/game/latestReleasePlus")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(true),
                Some("snapshot-plus") => settings
                    .pointer("/game/snapshotPlus")
                    .and_then(|value| value.as_bool())
                    .unwrap_or(false),
                _ => true,
            };
            if !enabled {
                continue;
            }
            match check_profile(&paths, &profile.id, startup, &mut attempts).await {
                Ok(None) => continue,
                Ok(Some(revision)) => notify_prepared(
                    &app,
                    &profile.id,
                    &revision.target.mc_version,
                    &revision.target.loader,
                    revision.target.loader_version.as_deref(),
                    &revision.created_at,
                ),
                Err(error) => {
                    log::warn!(
                        "[mods] Background preparation for {} failed; any completed revision remains unchanged: {error}",
                        profile.id
                    );
                    let _ = app.emit(
                        "mods://requests-changed",
                        serde_json::json!({ "profileId": profile.id }),
                    );
                }
            }
            let _ = app.emit(
                "mods://decisions-changed",
                serde_json::json!({ "profileId": profile.id }),
            );
        }
        startup = false;
        tokio::select! {
            _ = tokio::time::sleep(POLL) => {},
            _ = PREPARATION_REQUESTED.notified() => {},
        }
    }
}

#[test]
fn retries_are_scoped_to_profile_and_input() {
    let mut attempts = Attempts::default();
    let now = Instant::now();
    assert!(attempts.begin("a", "1".into(), now));
    assert!(!attempts.begin("a", "1".into(), now + POLL));
    assert!(attempts.begin("b", "1".into(), now + POLL));
    assert!(attempts.begin("a", "2".into(), now + POLL));
    assert!(attempts.begin("a", "2".into(), now + POLL + RETRY));
}
