//! Only the stopped-server start path can publish an upgrade.
use super::{Manifest, UpdateOutcome, fabric_plan, paper};
use crate::core::{api_cache, groups, managed_fs, manifest, paths::LauncherPaths};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

fn candidates<'a>(current: &str, releases: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut versions: Vec<_> = releases
        .filter(|v| {
            v.starts_with("26.")
                && v.split('.').all(|p| p.parse::<u32>().is_ok())
                && paper::compare_versions(v, current).is_gt()
        })
        .collect();
    versions.sort_by(|a, b| paper::compare_versions(b, a));
    versions.dedup();
    versions
}

pub(super) async fn latest(paths: &LauncherPaths, current: &str) -> Result<Option<String>, String> {
    let releases = manifest::current_manifest(paths).await?;
    let key = format!(
        "{}:{}:{}",
        current,
        releases.latest.release,
        fabric_plan::SERVER_MODS.map(|(id, _)| id).join(",")
    );
    api_cache::daily("fabric_server_channel", &key, async {
        let versions = candidates(
            current,
            releases
                .versions
                .iter()
                .filter(|v| v.version_type == manifest::VersionType::Release)
                .map(|v| v.id.as_str()),
        );
        for version in versions {
            if fabric_plan::inspect(version).await?.complete() {
                return Ok(Some(version.to_owned()));
            }
        }
        Ok(None)
    })
    .await
}

fn tool(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

async fn prepare(
    paths: &LauncherPaths,
    old: &Manifest,
    version: &str,
    work: &Path,
) -> Result<Manifest, String> {
    let source = super::dir(paths, &old.id)?;
    managed_fs::root(&source)?;
    let python = tool("HIKYOU_FABRIC_PYTHON").ok_or("fabric_update_python_missing")?;
    let jdk = tool("HIKYOU_FABRIC_JDK")
        .or_else(|| tool("JAVA_HOME"))
        .ok_or("fabric_update_jdk_missing")?;
    if !python.is_file()
        || !jdk
            .join("bin")
            .join(format!("javac{}", std::env::consts::EXE_SUFFIX))
            .is_file()
    {
        return Err("fabric_update_tools_missing".into());
    }
    let stage = work.join("runtime");
    let dest = work.join("install");
    let scripts = work.join("scripts");
    let presence = work.join("src-tauri/presence/fabric");
    fs::create_dir_all(&presence)
        .and_then(|_| fs::create_dir(&scripts))
        .and_then(|_| fs::create_dir(&dest))
        .map_err(|e| e.to_string())?;
    macro_rules! bundle {
        ($($name:literal),+) => {$(fs::write(scripts.join($name),include_bytes!(concat!("../../../../scripts/",$name))).map_err(|e|e.to_string())?;)+}
    }
    bundle!(
        "prepare_fabric.py",
        "install_fabric_stage.py",
        "stage_fabric.py",
        "build_fabric_presence.py",
        "upgrade_fabric.py"
    );
    fs::write(
        presence.join("FabricPresence.java"),
        include_bytes!("../../../presence/fabric/FabricPresence.java"),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        presence.join("fabric.mod.json"),
        include_bytes!("../../../presence/fabric/fabric.mod.json"),
    )
    .map_err(|e| e.to_string())?;
    fabric_plan::stage_mods(version, &stage).await?;
    let mut cmd = tokio::process::Command::new(python);
    cmd.current_dir(work).arg("-I").arg("-c")
        .arg("import sys;sys.path.insert(0,sys.argv[1]);from prepare_fabric import auto;auto(*sys.argv[2:])")
        .arg(scripts).arg(&stage).arg(&dest).arg(jdk).arg(source)
        .kill_on_drop(true).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let status = tokio::time::timeout(Duration::from_secs(900), cmd.status())
        .await
        .map_err(|_| "fabric_update_timeout")?
        .map_err(|_| "fabric_update_tool_failed")?;
    if !status.success() {
        return Err("fabric_update_preflight_failed".into());
    }
    let install = serde_json::from_slice(
        &fs::read(stage.join("installation.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let next = Manifest {
        mc_version: version.into(),
        fabric: Some(install),
        ..old.clone()
    };
    super::write_manifest(&dest, &next)?;
    Ok(next)
}

fn publish(
    paths: &LauncherPaths,
    old: &Manifest,
    next: &Manifest,
    dest: &Path,
) -> Result<String, String> {
    let live = super::dir(paths, &old.id)?;
    if super::read_manifest(paths, &old.id)? != *old {
        return Err("fabric_source_changed".into());
    }
    for (manifest, path) in [(old, live.as_path()), (next, dest)] {
        manifest
            .fabric
            .as_ref()
            .ok_or("not_fabric")?
            .verify(&managed_fs::root(path)?)?;
    }
    let backup_root = paths.root().join("fabric-backups");
    managed_fs::directory(
        &managed_fs::root(&paths.root())?,
        Path::new("fabric-backups"),
        true,
    )?;
    let name = format!("{}-{}-{}", old.id, old.mc_version, uuid::Uuid::new_v4());
    let backup = backup_root.join(&name);
    if super::runtime::state(&old.id) == super::runtime::State::Stopping {
        return Err("server_start_cancelled".into());
    }
    fs::rename(&live, &backup).map_err(|_| "fabric_backup_failed")?;
    if fs::rename(dest, &live).is_err() {
        fs::rename(&backup, &live).map_err(|_| "fabric_restore_required")?;
        return Err("fabric_publish_failed".into());
    }
    if groups::set_world_version(paths, &next.id, &next.mc_version).is_err() {
        fs::rename(&live, dest)
            .and_then(|_| fs::rename(&backup, &live))
            .map_err(|_| "fabric_restore_required")?;
        return Err("fabric_group_update_failed".into());
    }
    Ok(name)
}

pub(super) async fn update(
    paths: &LauncherPaths,
    old: &Manifest,
) -> Result<Option<UpdateOutcome>, String> {
    let Some(version) = latest(paths, &old.mc_version).await? else {
        return Ok(None);
    };
    let work = tempfile::Builder::new()
        .prefix(".fabric-")
        .tempdir_in(super::root(paths))
        .map_err(|e| e.to_string())?;
    let next = prepare(paths, old, &version, work.path()).await?;
    let source = old.clone();
    let root = paths.root();
    let backup = tokio::task::spawn_blocking(move || {
        publish(
            &LauncherPaths::new(root),
            &source,
            &next,
            &work.path().join("install"),
        )
    })
    .await
    .map_err(|_| "fabric_publish_interrupted")??;
    Ok(Some(UpdateOutcome {
        manifest: super::read_manifest(paths, &old.id)?,
        warning: None,
        upgraded_from: Some(old.mc_version.clone()),
        backup: Some(backup),
    }))
}

#[test]
fn newest_first_without_downgrades() {
    assert_eq!(
        candidates(
            "26.3",
            [
                "26.4", "26.10", "26.3", "26.4.1", "26.5-rc1", "26.2", "26.4"
            ]
            .into_iter()
        ),
        vec!["26.10", "26.4.1", "26.4"]
    );
}

#[tokio::test]
#[ignore = "requires network, Python and JDK 25"]
async fn live_fabric_preflight() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().to_owned());
    let mut old = super::tests::manifest(&uuid::Uuid::new_v4().to_string());
    old.paper_build = 0;
    old.paper_sha256.clear();
    let src = super::dir(&paths, &old.id)?;
    fs::create_dir_all(src.join("world"))?;
    fs::write(src.join("world/level.dat"), b"test-only")?;
    fs::write(src.join("server.properties"), super::properties("probe", 0))?;
    let next = prepare(&paths, &old, "26.4", temp.path()).await?;
    let dest = temp.path().join("install");
    assert_eq!(fs::read(dest.join("world/level.dat"))?, b"test-only");
    next.fabric
        .ok_or("missing installation")?
        .verify(&managed_fs::root(&dest)?)?;
    Ok(())
}
