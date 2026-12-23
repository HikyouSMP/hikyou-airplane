use super::*;
use std::fs as disk;

#[tokio::test]
async fn legacy_archive_is_not_a_generation() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    let archive = temp.path().join("client/archive");
    disk::create_dir_all(&archive)?;
    disk::write(archive.join("save"), b"original")?;
    paths.ensure_dirs()?;
    let active = client("26.4");
    profile::save_profile(temp.path(), &active).await?;
    assert_eq!(catalog(&paths)?.len(), 1);
    retain(&paths, &active.id).await?;
    assert_eq!(disk::read(archive.join("save"))?, b"original");
    disk::create_dir(temp.path().join("client/unknown"))?;
    assert!(matches!(catalog(&paths), Err(e) if e == "invalid_client_directory"));
    Ok(())
}

#[tokio::test]
async fn missing_client_is_recreated_but_corrupt_metadata_blocks_creation()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    paths.ensure_dirs()?;
    let root = temp.path().join(VERSIONS);
    disk::remove_dir(&root)?;
    let mut next = client("26.4");
    inherit(&paths, &mut next).await?;
    assert!(root.is_dir());
    disk::create_dir(root.join("latest"))?;
    disk::write(root.join("latest/profile.json"), b"{")?;
    assert_eq!(
        inherit(&paths, &mut next).await.err().as_deref(),
        Some("invalid_client_metadata")
    );
    Ok(())
}
fn client(version: &str) -> Profile {
    let mut profile = Profile::new(
        "test".into(),
        version.into(),
        "fabric".into(),
        Some("test".into()),
    );
    designate(&mut profile, "test".into());
    profile
}

#[test]
fn recover_options_only_when_missing() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let paths = LauncherPaths::new(root.into());
    paths.ensure_dirs()?;
    let first = client("26.4");
    let game = paths.profile_game_dir(&first.id)?;
    disk::create_dir_all(&game)?;
    options::restore_missing(root, &first.id)?;
    let settings = b"version:1\nrenderDistance:18\nkey_key.jump:key.keyboard.space\n";
    disk::write(game.join("options.txt"), settings)?;
    options::checkpoint(root, &first.id)?;
    disk::write(game.join("options.txt"), b"truncated")?;
    assert!(options::checkpoint(root, &first.id).is_err());
    let next = client("26.4.1");
    let target = paths.profile_game_dir(&next.id)?;
    disk::create_dir_all(&target)?;
    options::restore_missing(root, &next.id)?;
    assert_eq!(disk::read(target.join("options.txt"))?, settings);
    disk::write(target.join("options.txt"), b"changed")?;
    options::restore_missing(root, &next.id)?;
    assert_eq!(disk::read(target.join("options.txt"))?, b"changed");
    options::restore_missing(root, "smart:latest-plus")?;
    assert!(
        !paths
            .smart_profiles()
            .join("latest-plus/.minecraft/options.txt")
            .exists()
    );
    Ok(())
}

#[tokio::test]
async fn generations_keep_distinct_versions_and_copy_independent_user_data()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    paths.ensure_dirs()?;
    let first = client("26.3");
    let game = paths.profile_game_dir(&first.id)?;
    assert!(game.starts_with(temp.path().join(VERSIONS)));
    for name in [
        "options.txt",
        "config/mod.toml",
        "saves/world/level.dat",
        "resourcepacks/r.zip",
        "shaderpacks/s.zip",
        "mods/user.jar",
        "saves/world/session.lock",
    ] {
        let file = game.join(name);
        disk::create_dir_all(file.parent().ok_or("missing parent")?)?;
        disk::write(file, b"original")?;
    }
    profile::save_profile(temp.path(), &first).await?;
    let mut second = client("26.4");
    inherit(&paths, &mut second).await?;
    let new_game = paths.profile_game_dir(&second.id)?;
    for name in [
        "options.txt",
        "config/mod.toml",
        "saves/world/level.dat",
        "resourcepacks/r.zip",
        "shaderpacks/s.zip",
    ] {
        assert_eq!(disk::read(new_game.join(name))?, b"original");
        disk::write(new_game.join(name), b"edited")?;
        assert_eq!(disk::read(game.join(name))?, b"original");
    }
    assert!(!new_game.join("saves/world/session.lock").exists());
    assert!(!new_game.join("mods/user.jar").exists());
    assert_eq!(
        disk::read(
            new_game
                .join("../imported")
                .join(&first.id)
                .join("mods/user.jar")
        )?,
        b"original"
    );
    assert!(copy_game(&paths, &first.id, &second.id).is_err());
    profile::save_profile(temp.path(), &second).await?;
    let third = client("26.5");
    profile::save_profile(temp.path(), &third).await?;
    retain(&paths, &third.id).await?;
    assert_eq!(disk::read_dir(temp.path().join(VERSIONS))?.count(), 2);
    assert!(new_game.is_dir());
    assert!(!game.exists());
    assert_eq!(disk::read(new_game.join("options.txt"))?, b"edited");
    Ok(())
}

#[tokio::test]
async fn rotation_removes_verified_duplicate() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    paths.ensure_dirs()?;
    let mut active = String::new();
    for v in ["26.2", "26.3", "26.4"] {
        let p = client(v);
        if !active.is_empty() {
            copy_game(&paths, &active, &p.id)?;
        }
        profile::save_profile(temp.path(), &p).await?;
        let game = paths.profile_game_dir(&p.id)?;
        disk::create_dir_all(&game)?;
        disk::write(game.join("options.txt"), "same")?;
        publish(&paths, &p.id).await?;
        assert_eq!(
            paths.profile_game_dir(&p.id)?,
            temp.path().join("client/current/.minecraft")
        );
        if !active.is_empty() {
            assert_eq!(
                paths.profile_game_dir(&active)?,
                temp.path().join("client/previous/.minecraft")
            );
        }
        assert!(disk::read_dir(temp.path().join("client"))?.count() <= 2);
        active = p.id;
    }
    retain(&paths, &active).await?;
    paths.ensure_dirs()?;
    assert_eq!(
        paths.profile_game_dir(&active)?,
        temp.path().join("client/current/.minecraft")
    );
    assert_eq!(disk::read_dir(temp.path().join("client"))?.count(), 2);
    assert_eq!(catalog(&paths)?.len(), 2);
    assert!(!temp.path().join("client/archive").exists());
    Ok(())
}

#[tokio::test]
async fn pack_retirement_does_not_move_the_server() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    paths.ensure_dirs()?;
    let mut p = Profile::new("pack".into(), "26.4".into(), "fabric".into(), None);
    p.id = allocate_pack(&paths)?;
    let base = temp.path().join("hosted-servers/modpacks").join(&p.id);
    assert_eq!(
        paths.profile_game_dir(&p.id)?,
        base.join("client/.minecraft")
    );
    disk::write(base.join("server/world"), b"data")?;
    profile::save_profile(temp.path(), &p).await?;
    assert!(
        profile::list_profiles(temp.path())
            .await
            .iter()
            .any(|item| item.id == p.id)
    );
    crate::core::profile_lifecycle::retire(&paths, &p.id).await?;
    assert_eq!(disk::read(base.join("server/world"))?, b"data");
    crate::core::profile_lifecycle::restore(&paths, &p.id).await?;
    assert!(base.join("client/profile.json").is_file());
    Ok(())
}

#[test]
fn startup_leaves_legacy_smart_profiles_to_the_offline_migrator()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    let old = temp.path().join("smart-profiles/latest-plus/.minecraft");
    disk::create_dir_all(&old)?;
    disk::write(old.join("options.txt"), b"user")?;
    paths.ensure_dirs()?;
    paths.ensure_dirs()?;
    let new = paths.checked_profile_game_dir("smart:latest-plus")?;
    assert!(!new.join("options.txt").exists());
    assert_eq!(disk::read(old.join("options.txt"))?, b"user");
    Ok(())
}

#[test]
fn corrupt_main_metadata_is_not_an_empty_catalog() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    paths.ensure_dirs()?;
    let dir = temp.path().join(VERSIONS).join(client("26.4").id);
    disk::create_dir_all(&dir)?;
    disk::write(dir.join("profile.json"), b"{")?;
    assert!(catalog(&paths).is_err());
    Ok(())
}

#[tokio::test]
async fn missing_intermediate_never_discards_unverified_client()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    paths.ensure_dirs()?;
    let original = client("26.4.1");
    let active = client("26.4.1");
    for p in [&original, &active] {
        profile::save_profile(temp.path(), p).await?;
        let game = paths.profile_game_dir(&p.id)?;
        disk::create_dir_all(&game)?;
        disk::write(game.join("options.txt"), p.id.as_bytes())?;
    }
    publish(&paths, &active.id).await?;
    assert_eq!(
        disk::read_to_string(
            temp.path()
                .join("state/client-recovery")
                .join(&original.id)
                .join(".minecraft/options.txt")
        )?,
        original.id
    );
    assert_eq!(catalog(&paths)?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn interrupted_role_rename_preserves_settings() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let paths = LauncherPaths::new(temp.path().into());
    paths.ensure_dirs()?;
    let root = temp.path().join(VERSIONS);
    let a = client("26.3");
    let b = client("26.4");
    for p in [&a, &b] {
        profile::save_profile(temp.path(), p).await?;
        disk::write(root.join(&p.id).join("payload"), p.id.as_bytes())?;
    }
    disk::rename(root.join(&a.id), root.join("old"))?;
    disk::rename(root.join(&b.id), root.join("current"))?;
    paths.ensure_dirs()?;
    paths.ensure_dirs()?;
    assert_eq!(disk::read_to_string(root.join("previous/payload"))?, a.id);
    assert_eq!(disk::read_to_string(root.join("current/payload"))?, b.id);
    assert_eq!(disk::read_dir(root)?.count(), 2);
    Ok(())
}
