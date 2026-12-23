async fn validate_fixture_runtime(
    game_dir: &std::path::Path,
    mc_version: &str,
    loader: &str,
    loader_version: Option<&str>,
    java_major: Option<u32>,
) -> Result<(), String> {
    super::validate_mod_set_with_known_runtime(
        game_dir,
        mc_version,
        loader,
        loader_version,
        java_major,
        Vec::new(),
    )
    .await
}
use super::{
    ModrinthFile, ModrinthVersion, artifact_is_usable_for_mc, artifact_satisfies_predicate,
    fabric_mod_json_has_invalid_wildcard_predicate, fabric_mod_json_incompatible_dependencies,
    fabric_mod_json_required_dependencies, is_active_mod_filename, is_exact_modrinth_match,
    modrinth_slug_candidates_for_mod_id, select_compatible_version, select_compatible_versions,
};
use std::io::{Cursor, Write};

fn version(
    version_number: &str,
    _version_type: &str,
    game_versions: &[&str],
    loaders: &[&str],
    filename: &str,
) -> ModrinthVersion {
    ModrinthVersion {
        id: None,
        project_id: None,
        version_number: version_number.to_string(),
        version_type: Some(_version_type.to_string()),
        game_versions: game_versions.iter().map(|v| v.to_string()).collect(),
        loaders: loaders.iter().map(|v| v.to_string()).collect(),
        files: vec![ModrinthFile {
            url: "https://example.invalid/mod.jar".to_string(),
            filename: filename.to_string(),
            primary: true,
            hashes: Default::default(),
            size: None,
        }],
        dependencies: vec![],
    }
}

fn jar_with_fabric_mod_json(json: &str) -> Vec<u8> {
    let cursor = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(cursor);
    zip.start_file::<_, ()>("fabric.mod.json", zip::write::FileOptions::default())
        .unwrap();
    zip.write_all(json.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

fn local_game(mods: &[(&str, &str)]) -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir(temp.path().join("mods")).unwrap();
    for (name, json) in mods {
        std::fs::write(
            temp.path().join("mods").join(name),
            jar_with_fabric_mod_json(json),
        )
        .unwrap();
    }
    temp
}

#[tokio::test]
async fn dependency_versions_use_jar_metadata_instead_of_filenames() -> Result<(), String> {
    for (predicate, valid) in [
        (r#"">=0.9.1""#, true),
        (r#"">=1.0.0""#, false),
        (r#"[">=1.0.0",">=0.9.1"]"#, true),
    ] {
        let consumer =
            format!(r#"{{"id":"consumer","version":"1","depends":{{"library":{predicate}}}}}"#);
        let game = local_game(&[
            (
                "library-2.0.0.jar",
                r#"{"id":"library","version":"0.9.2+mc26.3"}"#,
            ),
            ("consumer.jar", &consumer),
        ]);
        let result = super::validate_mod_set(game.path(), "1.21.6", "fabric").await;
        if valid {
            result?;
        } else {
            assert!(result.is_err());
        }
    }
    Ok(())
}

#[tokio::test]
async fn modern_snapshot_uses_minecraft_normalized_namespace_only() {
    let game = local_game(&[(
        "a.jar",
        r#"{"id":"a","version":"1.0.0","depends":{"minecraft":"~26.3-","java":">=25","fabricloader":">=0.19.0"}}"#,
    )]);
    validate_fixture_runtime(
        game.path(),
        "26.3-snapshot-2",
        "fabric",
        Some("0.19.3"),
        Some(25),
    )
    .await
    .unwrap();
    assert!(
        super::local_minecraft_predicate_matches(
            "26.3-snapshot-2",
            &serde_json::json!("<26.3-alpha.3")
        )
        .unwrap()
    );
    assert!(
        !super::local_minecraft_predicate_matches("26.3-snapshot-2", &serde_json::json!(">=26.3"))
            .unwrap()
    );
    assert!(
        super::local_minecraft_predicate_matches(
            "25w45a",
            &serde_json::json!(["25w45a", ">=1.21.11"])
        )
        .unwrap()
    );
    assert!(
        super::local_minecraft_predicate_matches("25w45a", &serde_json::json!(">=1.21.11"))
            .is_err()
    );
    assert!(super::local_predicate_matches(Some("0.20.0"), &serde_json::json!("^0.19.0")).unwrap());
    assert!(
        super::local_predicate_matches(Some("26.3-rc.3"), &serde_json::json!("~26.3-rc.2"))
            .unwrap()
    );
}

#[tokio::test]
async fn missing_runtime_errors_are_classified_separately_from_incompatibility() {
    let game = local_game(&[(
        "a.jar",
        r#"{"id":"a","version":"1.0.0","depends":{"java":">=25","fabricloader":">=0.19.0"}}"#,
    )]);
    let unknown_java =
        validate_fixture_runtime(game.path(), "26.3", "fabric", Some("0.19.3"), None)
            .await
            .unwrap_err();
    assert_eq!(unknown_java, super::MISSING_JAVA_RUNTIME_ERROR);
    let unknown_loader = validate_fixture_runtime(game.path(), "26.3", "fabric", None, Some(25))
        .await
        .unwrap_err();
    assert_eq!(unknown_loader, super::MISSING_LOADER_RUNTIME_ERROR);
    let incompatible =
        validate_fixture_runtime(game.path(), "26.3", "fabric", Some("0.19.3"), Some(21))
            .await
            .unwrap_err();
    assert!(incompatible.contains("incompatible required dependency java"));
}

#[tokio::test]
async fn local_validation_requires_real_dependencies_and_compatible_versions() {
    let game = local_game(&[(
        "main.jar",
        r#"{"id":"main","version":"1.0.0","depends":{"library":">=2.0.0"}}"#,
    )]);
    let error = super::validate_mod_set(game.path(), "1.21.6", "fabric")
        .await
        .unwrap_err();
    assert!(error.contains("unresolved required dependency library"));
    std::fs::write(
        game.path().join("mods/library.jar"),
        jar_with_fabric_mod_json(r#"{"id":"library","version":"1.0.0"}"#),
    )
    .unwrap();
    assert!(
        super::validate_mod_set(game.path(), "1.21.6", "fabric")
            .await
            .unwrap_err()
            .contains("incompatible required dependency")
    );
    std::fs::write(
        game.path().join("mods/library.jar"),
        jar_with_fabric_mod_json(r#"{"id":"library","version":"2.1.0"}"#),
    )
    .unwrap();
    super::validate_mod_set(game.path(), "1.21.6", "fabric")
        .await
        .unwrap();
}

#[tokio::test]
async fn advisory_conflicts_do_not_reject_a_loadable_set() {
    let metadata = r#"{"id":"main","version":"1.0.0","conflicts":{"other":"*"}}"#;
    let game = local_game(&[
        ("main.jar", metadata),
        ("other.jar", r#"{"id":"other","version":"1.0.0"}"#),
    ]);
    assert!(
        fabric_mod_json_incompatible_dependencies(&jar_with_fabric_mod_json(metadata))
            .unwrap()
            .is_empty()
    );
    super::validate_mod_set(game.path(), "1.21.6", "fabric")
        .await
        .unwrap();
}

#[tokio::test]
async fn local_validation_rejects_conflicts_duplicates_and_wrong_minecraft() {
    let game = local_game(&[
        (
            "main.jar",
            r#"{"id":"main","version":"1.0.0","breaks":{"other":">=1.0.0"}}"#,
        ),
        ("other.jar", r#"{"id":"other","version":"2.0.0"}"#),
    ]);
    assert!(
        super::validate_mod_set(game.path(), "1.21.6", "fabric")
            .await
            .unwrap_err()
            .contains("incompatible dependency")
    );
    std::fs::write(
        game.path().join("mods/other.jar"),
        jar_with_fabric_mod_json(r#"{"id":"main","version":"2.0.0"}"#),
    )
    .unwrap();
    assert!(
        super::validate_mod_set(game.path(), "1.21.6", "fabric")
            .await
            .unwrap_err()
            .contains("duplicate mod id")
    );
    let wrong_mc = local_game(&[(
        "a.jar",
        r#"{"id":"a","version":"1.0.0","depends":{"minecraft":">=1.22"}}"#,
    )]);
    assert!(
        super::validate_mod_set(wrong_mc.path(), "1.21.6", "fabric")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn empty_and_optional_only_sets_do_not_require_fabric_api() {
    let empty = local_game(&[]);
    super::validate_mod_set(empty.path(), "1.21.6", "fabric")
        .await
        .unwrap();
    let optional = local_game(&[(
        "a.jar",
        r#"{"id":"a","version":"1.0.0","suggests":{"missing":"*"},"recommends":{"also_missing":"*"}}"#,
    )]);
    super::validate_mod_set(optional.path(), "1.21.6", "fabric")
        .await
        .unwrap();
}

#[tokio::test]
async fn required_modules_cannot_be_inferred_from_aggregate_name() {
    let game = local_game(&[
        (
            "main.jar",
            r#"{"id":"main","version":"1.0.0","depends":{"fabric-missing-module":"*"}}"#,
        ),
        ("api.jar", r#"{"id":"fabric-api","version":"1.0.0"}"#),
    ]);
    assert!(
        super::validate_mod_set(game.path(), "1.21.6", "fabric")
            .await
            .unwrap_err()
            .contains("fabric-missing-module")
    );
}

#[tokio::test]
async fn local_validation_reads_nested_jars_and_provided_aliases() {
    let game = local_game(&[(
        "main.jar",
        r#"{"id":"main","version":"1.0.0","depends":{"alias":["1.x",">=2.0.0"]}}"#,
    )]);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file::<_, ()>("fabric.mod.json", zip::write::FileOptions::default())
        .unwrap();
    zip.write_all(br#"{"id":"bundle","version":"1.0.0","jars":[{"file":"nested/library.jar"}]}"#)
        .unwrap();
    zip.start_file::<_, ()>("nested/library.jar", zip::write::FileOptions::default())
        .unwrap();
    zip.write_all(&jar_with_fabric_mod_json(
        r#"{"id":"library","version":"2.1.0","provides":["alias"]}"#,
    ))
    .unwrap();
    std::fs::write(
        game.path().join("mods/bundle.jar"),
        zip.finish().unwrap().into_inner(),
    )
    .unwrap();
    super::validate_mod_set(game.path(), "1.21.6", "fabric")
        .await
        .unwrap();
}

#[tokio::test]
async fn validator_rejects_linked_mod_directory() {
    let temp = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    crate::core::test_support::directory_link(outside.path(), &temp.path().join("mods"));
    assert!(
        super::validate_mod_set(temp.path(), "1.21.6", "fabric")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn strict_runtime_validation_checks_java_and_loader_versions() {
    let game = local_game(&[(
        "runtime.jar",
        r#"{"id":"runtime","version":"1.0.0","depends":{"java":">=21","fabricloader":">=0.17.0"}}"#,
    )]);
    super::validate_mod_set(game.path(), "1.21.6", "fabric")
        .await
        .unwrap();
    validate_fixture_runtime(game.path(), "1.21.6", "fabric", Some("0.17.3"), Some(21))
        .await
        .unwrap();
    for (loader, java) in [
        (Some("0.16.9"), Some(21)),
        (Some("0.17.3"), Some(17)),
        (None, Some(21)),
        (Some("0.17.3"), None),
    ] {
        assert!(
            validate_fixture_runtime(game.path(), "1.21.6", "fabric", loader, java)
                .await
                .is_err()
        );
    }
    let unsupported = local_game(&[(
        "a.jar",
        r#"{"id":"a","version":"1.0.0","depends":{"java":"unsupported-predicate"}}"#,
    )]);
    assert!(
        validate_fixture_runtime(
            unsupported.path(),
            "1.21.6",
            "fabric",
            Some("0.17.3"),
            Some(21)
        )
        .await
        .is_err()
    );
}

#[tokio::test]
async fn other_loaders_keep_integrity_checks_without_claiming_graph_support() {
    let game = local_game(&[]);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file::<_, ()>("META-INF/mods.toml", zip::write::FileOptions::default())
        .unwrap();
    zip.write_all(b"modLoader=\"javafml\"\n").unwrap();
    std::fs::write(
        game.path().join("mods/forge.jar"),
        zip.finish().unwrap().into_inner(),
    )
    .unwrap();
    assert!(!super::supports_dependency_validation("forge"));
    assert!(!super::supports_dependency_validation("neoforge"));
    assert!(!super::supports_dependency_validation("quilt"));
    assert!(super::supports_dependency_validation("fabric"));
    super::validate_mod_set(game.path(), "1.21.6", "forge")
        .await
        .unwrap();
    super::validate_mod_set(game.path(), "1.21.6", "neoforge")
        .await
        .unwrap();
    let error = validate_fixture_runtime(game.path(), "1.21.6", "forge", None, None)
        .await
        .unwrap_err();
    assert!(error.starts_with("dependency_validation_unsupported:"));
    std::fs::write(game.path().join("mods/forge.jar"), b"corrupt").unwrap();
    assert!(
        super::validate_mod_set(game.path(), "1.21.6", "forge")
            .await
            .is_err()
    );
    super::validate_mod_set(game.path(), "1.21.6", "vanilla")
        .await
        .unwrap();
}

#[tokio::test]
async fn non_fabric_integrity_checks_advertised_provider_targeting_and_hashes() {
    let game = local_game(&[("a.jar", r#"{"id":"a","version":"1.0.0"}"#)]);
    let bytes = std::fs::read(game.path().join("mods/a.jar")).unwrap();
    let meta = serde_json::json!({"a.jar": {"display_name":"A","project_id":"project","game_versions":["1.21.6"],"loaders":["forge"],"hashes":{"sha1":sha1_smol::Sha1::from(bytes.as_slice()).digest().to_string()}}});
    std::fs::write(
        game.path().join("mods/.mod_meta.json"),
        serde_json::to_vec(&meta).unwrap(),
    )
    .unwrap();
    super::validate_mod_set(game.path(), "1.21.6", "forge")
        .await
        .unwrap();
    assert!(
        super::validate_mod_set(game.path(), "1.20.1", "forge")
            .await
            .unwrap_err()
            .contains("targeting mismatch")
    );
    assert!(
        super::validate_mod_set(game.path(), "1.21.6", "neoforge")
            .await
            .unwrap_err()
            .contains("targeting mismatch")
    );
    std::fs::write(
        game.path().join("mods/a.jar"),
        jar_with_fabric_mod_json(r#"{"id":"a","version":"1.0.1"}"#),
    )
    .unwrap();
    assert!(
        super::validate_mod_set(game.path(), "1.21.6", "forge")
            .await
            .unwrap_err()
            .contains("hash mismatch")
    );
}

#[test]
fn rejects_neighbor_minecraft_versions() {
    let candidate = version(
        "mc1.21.8-0.7.3-fabric",
        "release",
        &["1.21.8"],
        &["fabric"],
        "sodium.jar",
    );

    assert!(!is_exact_modrinth_match(&candidate, "1.21.6", "fabric"));
}

#[test]
fn top_level_selection_prefers_release_before_beta() {
    let selected = select_compatible_version(
        vec![
            version(
                "mc1.21.6-1.0.1-beta",
                "beta",
                &["1.21.6"],
                &["fabric"],
                "newer-beta.jar",
            ),
            version(
                "mc1.21.6-1.0.0",
                "release",
                &["1.21.6"],
                &["fabric"],
                "older-release.jar",
            ),
            version(
                "mc1.21.8-1.0.0",
                "release",
                &["1.21.8"],
                &["fabric"],
                "wrong.jar",
            ),
        ],
        "1.21.6",
        "fabric",
    )
    .expect("exact compatible version");

    assert_eq!(selected.files[0].filename, "older-release.jar");
}

#[test]
fn dependency_selection_keeps_modrinth_newest_order() {
    let selected = select_compatible_versions(
        vec![
            version(
                "mc1.21.6-1.0.1-beta",
                "beta",
                &["1.21.6"],
                &["fabric"],
                "newer-beta.jar",
            ),
            version(
                "mc1.21.6-1.0.0",
                "release",
                &["1.21.6"],
                &["fabric"],
                "older-release.jar",
            ),
        ],
        "1.21.6",
        "fabric",
        false,
        &[],
    )
    .into_iter()
    .next()
    .expect("exact compatible dependency version");

    assert_eq!(selected.files[0].filename, "newer-beta.jar");
}

#[test]
fn dependency_selection_respects_minimum_version_predicate() {
    let selected = select_compatible_versions(
        vec![
            version(
                "0.9.0",
                "release",
                &["26.2"],
                &["fabric"],
                "sodium-fabric-0.9.0+mc26.2.jar",
            ),
            version(
                "0.9.1-beta.3",
                "beta",
                &["26.2"],
                &["fabric"],
                "sodium-fabric-0.9.1-beta.3+mc26.2.jar",
            ),
        ],
        "26.2",
        "fabric",
        false,
        &[">=0.9.1-beta.3".to_string()],
    )
    .into_iter()
    .next()
    .expect("version satisfying dependency predicate");

    assert_eq!(
        selected.files[0].filename,
        "sodium-fabric-0.9.1-beta.3+mc26.2.jar"
    );
}

#[test]
fn artifact_predicate_rejects_old_sodium_version() {
    assert!(!artifact_satisfies_predicate(
        "0.9.0+mc26.2",
        ">=0.9.1-beta.3"
    ));
    assert!(artifact_satisfies_predicate(
        "0.9.1-beta.3+mc26.2",
        ">=0.9.1-beta.3"
    ));
}

#[test]
fn version_predicates_handle_prerelease_and_upper_bounds() {
    assert!(artifact_satisfies_predicate("1.11.1+mc26.2", "<=1.11.1"));
    assert!(!artifact_satisfies_predicate("1.11.2+mc26.2", "<=1.11.1"));
    assert!(artifact_satisfies_predicate("0.9.1", ">=0.9.1-beta.3"));
    assert!(!artifact_satisfies_predicate(
        "0.9.1-beta.2",
        ">=0.9.1-beta.3"
    ));
}

#[test]
fn extracts_fabric_breaks_as_incompatible_dependencies() {
    let bytes = jar_with_fabric_mod_json(
        r#"{
          "schemaVersion": 1,
          "id": "sodium",
          "version": "0.9.1-beta.3+mc26.2",
          "breaks": {
            "iris": "<=1.11.1",
            "fabric-api": "<0.145.1"
          }
        }"#,
    );

    let dependencies = fabric_mod_json_incompatible_dependencies(&bytes).unwrap();
    assert!(dependencies.iter().any(|dependency| {
        dependency.mod_id == "iris" && dependency.predicate.as_deref() == Some("<=1.11.1")
    }));
}

#[test]
fn disabled_jars_are_not_part_of_active_mod_graph() {
    assert!(is_active_mod_filename("sodium-fabric-0.9.0+mc26.2.jar"));
    assert!(!is_active_mod_filename(
        "reeses-sodium-options-fabric-2.2.2+mc26.2.jar.disabled"
    ));
}

#[test]
fn rejects_artifact_that_explicitly_targets_another_minecraft_version() {
    let candidate = version(
        "mc1.21.8-2.0.0-fabric",
        "release",
        &["1.21.6", "1.21.7", "1.21.8"],
        &["fabric"],
        "example-fabric-2.0.0+mc1.21.8.jar",
    );

    assert!(!is_exact_modrinth_match(&candidate, "1.21.6", "fabric"));
}

#[test]
fn does_not_treat_library_version_numbers_as_minecraft_targets() {
    let candidate = version(
        "19.0.147+fabric",
        "release",
        &["1.21.6", "1.21.7", "1.21.8"],
        &["fabric"],
        "cloth-config-19.0.147-fabric.jar",
    );

    assert!(is_exact_modrinth_match(&candidate, "1.21.6", "fabric"));
}

#[test]
fn ignores_mod_version_suffix_when_file_also_contains_minecraft_version() {
    let candidate = version(
        "1.4.0-beta.1",
        "beta",
        &["1.21.6", "1.21.7", "1.21.8"],
        &["fabric"],
        "moreculling-fabric-1.21.6-1.4.0-beta.1.jar",
    );

    assert!(is_exact_modrinth_match(&candidate, "1.21.6", "fabric"));
}

#[test]
fn prefers_artifact_matching_requested_minecraft_version() {
    let selected = select_compatible_version(
        vec![
            version(
                "mc1.21.8-2.0.0-fabric",
                "release",
                &["1.21.6", "1.21.7", "1.21.8"],
                &["fabric"],
                "example-fabric-2.0.0+mc1.21.8.jar",
            ),
            version(
                "mc1.21.6-1.0.0-fabric",
                "release",
                &["1.21.6", "1.21.7", "1.21.8"],
                &["fabric"],
                "example-fabric-1.0.0+mc1.21.6.jar",
            ),
        ],
        "1.21.6",
        "fabric",
    )
    .expect("compatible version");

    assert_eq!(selected.version_number, "mc1.21.6-1.0.0-fabric");
}

#[test]
fn detects_fabric_dependency_wildcard_range_that_loader_rejects() {
    let bytes = jar_with_fabric_mod_json(
        r#"{
          "schemaVersion": 1,
          "id": "example",
          "version": "1.0.0",
          "depends": {
            "sodium": ">=0.3.x"
          }
        }"#,
    );

    assert!(fabric_mod_json_has_invalid_wildcard_predicate(&bytes).unwrap());
}

#[test]
fn accepts_fabric_dependency_plain_wildcard_predicate() {
    let bytes = jar_with_fabric_mod_json(
        r#"{
          "schemaVersion": 1,
          "id": "example",
          "version": "1.0.0",
          "depends": {
            "sodium": "0.3.x"
          }
        }"#,
    );

    assert!(!fabric_mod_json_has_invalid_wildcard_predicate(&bytes).unwrap());
}

#[test]
fn extracts_required_fabric_dependencies_from_mod_json() {
    let bytes = jar_with_fabric_mod_json(
        r#"{
          "schemaVersion": 1,
          "id": "example",
          "version": "1.0.0",
          "depends": {
            "fabricloader": ">=0.14.0",
            "minecraft": "1.16.x",
            "fabric": "*",
            "sodium": "*"
          }
        }"#,
    );

    assert_eq!(
        fabric_mod_json_required_dependencies(&bytes)
            .unwrap()
            .into_iter()
            .map(|dependency| dependency.mod_id)
            .collect::<Vec<_>>(),
        vec!["fabric".to_string(), "sodium".to_string()]
    );
}

#[test]
fn resolves_fabric_mod_id_to_fabric_api_slug_candidate() {
    assert_eq!(
        modrinth_slug_candidates_for_mod_id("fabric"),
        vec!["fabric-api", "fabric"]
    );
    assert_eq!(
        modrinth_slug_candidates_for_mod_id("sodium"),
        vec!["sodium"]
    );
}

#[test]
fn resolves_library_mod_id_acronym_slug_candidates() {
    let candidates = modrinth_slug_candidates_for_mod_id("yet_another_config_lib_v3");
    assert!(candidates.contains(&"yet-another-config-lib".to_string()));
    assert!(candidates.contains(&"yacl".to_string()));
}

#[test]
fn library_version_number_is_not_treated_as_minecraft_target() {
    assert!(artifact_is_usable_for_mc(
        "fabric-language-kotlin-1.13.12+kotlin.2.4.0.jar",
        "26.2"
    ));
    assert!(!artifact_is_usable_for_mc(
        "sodium-fabric-0.9.1+mc26.1.jar",
        "26.2"
    ));
    assert!(artifact_is_usable_for_mc(
        "sodium-fabric-0.9.1+mc26.2.jar",
        "26.2"
    ));
}
