use std::{sync::Arc, time::Instant};

use tauri::AppHandle;

use crate::core::launcher::record_stage;
use crate::{LauncherPaths, auth, core};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LaunchRequest {
    version: String,
    memory_mb: Option<u32>,
    loader_type: Option<String>,
    loader_version: Option<String>,
    profile_id: Option<String>,
    event_profile_id: Option<String>,
    window_width: Option<u32>,
    window_height: Option<u32>,
    jvm_flags_override: Option<String>,
    jvm_tuning_mode: Option<String>,
    jvm_tuning_modules: Option<String>,
    jdk_override: Option<String>,
    java_overrides: Option<core::java::selection::Overrides>,
    max_concurrent_downloads: Option<u32>,
    quick_play_multiplayer: Option<String>,
    hosted_server_id: Option<String>,
}

#[tauri::command]
pub async fn launch_game(
    request: LaunchRequest,
    paths: tauri::State<'_, Arc<LauncherPaths>>,
    app: AppHandle,
) -> Result<Option<core::mods::runtime::PreparedProfile>, String> {
    let LaunchRequest {
        version,
        memory_mb,
        loader_type,
        loader_version,
        profile_id,
        event_profile_id,
        window_width,
        window_height,
        jvm_flags_override,
        jvm_tuning_mode,
        jvm_tuning_modules,
        jdk_override,
        java_overrides,
        max_concurrent_downloads,
        quick_play_multiplayer,
        hosted_server_id,
    } = request;
    // Join a server directly after startup (Minecraft 1.20+). Only `host:port` is accepted.
    if let Some(address) = quick_play_multiplayer.as_deref() {
        core::invite::validate_address(address)?;
    }
    if let Some(pid) = profile_id.as_deref() {
        core::profile::validate_profile_ref(pid)?;
    }
    if let Some(event_pid) = event_profile_id.as_deref()
        && event_pid.contains(['/', '\\'])
    {
        return Err("invalid event profile id".to_string());
    }
    let launch_key = event_profile_id
        .as_deref()
        .or(profile_id.as_deref())
        .unwrap_or(&version)
        .to_string();
    let launch_guard = core::running_processes::LaunchGuard::begin(launch_key)?;
    let cancellation = launch_guard.cancellation();
    let launch_timer = Instant::now();
    let mut stage_timer = Instant::now();
    let mut launch_metrics: Vec<(&'static str, u128)> = Vec::new();
    let reservation = match profile_id.as_deref() {
        Some(id) => Some(core::mods::runtime::reserve_launch(&paths, id, &launch_guard).await?),
        None => None,
    };
    let prepared = reservation.as_ref().map(|slot| &slot.prepared);
    let version = prepared
        .as_ref()
        .map(|p| p.mc_version().to_string())
        .unwrap_or(version);
    let loader_type = prepared
        .as_ref()
        .map(|p| p.loader().to_string())
        .or(loader_type);
    let loader_version = prepared
        .as_ref()
        .and_then(|p| p.loader_version().map(str::to_string))
        .or(loader_version);
    record_stage(&mut launch_metrics, &mut stage_timer, "mod_revision");

    let mut observer = if let (Some(prepared), Some(id)) = (prepared, profile_id.as_deref()) {
        match core::mods::health::begin(&paths.root(), id, prepared.revision_id()).await {
            Ok(observer) => Some(observer),
            Err(error) => {
                log::warn!("[launch] Outcome recording unavailable: {error}");
                None
            }
        }
    } else {
        None
    };
    let result = async {

    let manifest = cancellation
        .run(core::manifest::fetch_manifest(&paths))
        .await?;
    record_stage(&mut launch_metrics, &mut stage_timer, "manifest");

    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == version || (version == "latest" && v.id == manifest.latest.release))
        .ok_or(format!("Version '{}' was not found", version))?
        .clone();

    let vanilla_json = cancellation
        .run(core::manifest::fetch_version_json(
            &entry, &paths,
        ))
        .await?;
    if quick_play_multiplayer.is_some() && vanilla_json.arguments.as_ref()
        .and_then(core::manifest::Arguments::multiplayer_quick_play).is_none() {
        return Err("quick_play_not_supported: This Minecraft version does not declare direct multiplayer entry. Use its in-game Multiplayer menu instead.".into());
    }
    record_stage(&mut launch_metrics, &mut stage_timer, "version_json");

    let java_overrides = java_overrides.unwrap_or_default();
    let loader = loader_type.as_deref().unwrap_or("vanilla");
    let version_json = cancellation.run(core::loaders::apply(
        vanilla_json, loader, loader_version.as_deref(), &paths,
        &java_overrides, jdk_override.as_deref(),
    )).await?;
    record_stage(&mut launch_metrics, &mut stage_timer, "loader_profile");

    let max_dl = max_concurrent_downloads.unwrap_or(16) as usize;
    cancellation
        .run(core::downloader::download_version_files(
            &version_json,
            &paths,
            &app,
            max_dl,
        ))
        .await?;
    record_stage(&mut launch_metrics, &mut stage_timer, "libraries");

    cancellation
        .run(core::assets::download_assets(
            &version_json.asset_index,
            &paths,
            &app,
        ))
        .await?;
    record_stage(&mut launch_metrics, &mut stage_timer, "assets");

    // Authentication data is secret-bearing. Resolve it only after all work
    // that does not need it, immediately before argument construction/spawn.
    let auth = cancellation.run(auth::ensure_fresh_auth(&app)).await?;
    record_stage(&mut launch_metrics, &mut stage_timer, "auth");

    let pre_launch_elapsed_ms = launch_timer.elapsed().as_millis();

    let request = core::launcher::LaunchRequest {
            version_id: &entry.id,
            version_json: &version_json,
            auth: &auth,
            paths: &paths,
            memory_max_mb: memory_mb.unwrap_or(2048),
            profile_id: profile_id.as_deref(),
            event_profile_id: event_profile_id.as_deref(),
            window_width,
            window_height,
            quick_play_multiplayer: quick_play_multiplayer.as_deref(),
            hosted_server_id: hosted_server_id.as_deref(),
            jvm_flags_override: jvm_flags_override.as_deref(),
            jvm_tuning_mode: jvm_tuning_mode.as_deref(),
            jvm_tuning_modules: jvm_tuning_modules.as_deref(),
            jdk_override: jdk_override.as_deref(),
            java_overrides: &java_overrides,
            pre_launch_metrics: launch_metrics,
            pre_launch_elapsed_ms,
            cancellation,
            mod_revision: prepared.map(|p| p.revision_id()),
            prepared_mods: prepared,
            mod_leases: reservation.iter().flat_map(|slot| slot.leases()).collect(),
        };
    core::launcher::launch(&request, &app, &mut observer).await?;
    drop(auth);
    log::info!(
        "[launch] Java process prepared in {} ms; total pre-spawn time {} ms",
        stage_timer.elapsed().as_millis(),
        launch_timer.elapsed().as_millis()
    );

    if let Some(pid) = profile_id.as_deref() {
        let resolved = core::profile::ResolvedTarget {
            mc_version: entry.id.clone(),
            loader: loader.to_string(),
            loader_version: loader_version.clone(),
            resolved_at: chrono::Utc::now(),
        };
        if let Err(e)=core::profile::touch_launched_with_resolved(&paths.root(), pid, Some(resolved)).await {
            log::warn!("Could not record launch: {e}");
        } else if core::main_client::owns(pid) {
            let paths=paths.inner().clone();
            let active=pid.to_owned();
            tauri::async_runtime::spawn(async move {
                if let Err(e)=core::main_client::retain(&paths,&active).await {
                    log::warn!("Client archive deferred: {e}");
                }
            });
        }
        if core::profile::is_smart_profile_ref(pid)
            && let Ok(Some(current)) = core::mods::runtime::ready(&paths, pid)
        {
            core::mods::runtime::notify_prepared(
                &app, pid, current.mc_version(), current.loader(),
                current.loader_version(), &chrono::Utc::now().to_rfc3339(),
            );
        }
    }

    cancellation.check()?;
    Ok(())
    }.await;
    // After spawn the child supervisor owns the observer, including on late cancellation.
    if let Err(error) = &result
        && let Some(observer) = &mut observer
    {
        observer
            .preparation_failed(
                error == core::running_processes::LAUNCH_CANCELLED_ERROR
                    || cancellation.check().is_err(),
            )
            .await;
    }
    result.map(|()| reservation.map(|slot| slot.prepared))
}

#[tauri::command]
pub async fn stop_game(profile_id: String) -> Result<(), String> {
    if profile_id.contains(['/', '\\']) {
        return Err("invalid profile id".to_string());
    }
    core::running_processes::stop(&profile_id).await
}
