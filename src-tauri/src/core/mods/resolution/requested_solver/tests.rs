use super::constraints::mandatory_conflict;
use super::*;
use std::collections::HashMap;
use std::io::{Cursor, Write};

#[derive(Default)]
struct Fixtures {
    versions: BTreeMap<String, Vec<ModrinthVersion>>,
    candidates: BTreeMap<String, Arc<Candidate>>,
    aliases: BTreeMap<String, Vec<String>>,
    queried: Vec<String>,
    truncated: bool,
    failure: Option<String>,
}

fn jar(json: &str) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    writer
        .start_file::<_, ()>("fabric.mod.json", zip::write::FileOptions::default())
        .unwrap();
    writer.write_all(json.as_bytes()).unwrap();
    writer.finish().unwrap().into_inner()
}

impl Fixtures {
    fn add_bundle(&mut self, project: &str, id: &str, library: &str, predicate: &str) {
        let metadata = serde_json::json!({"id": project, "version": "1", "depends": {"fabric-api-base": predicate}});
        self.add(project, id, &metadata.to_string(), &[]);
        let mut metadata = metadata;
        metadata["jars"] = serde_json::json!([{"file":"nested/library.jar"}]);
        let library = jar(&format!(
            r#"{{"id":"fabric-api-base","version":"{library}"}}"#
        ));
        let bytes = crate::core::test_support::zip(
            &[
                ("fabric.mod.json", metadata.to_string().as_bytes()),
                ("nested/library.jar", &library),
            ],
            zip::CompressionMethod::Stored,
        );
        let candidate = Arc::get_mut(self.candidates.get_mut(id).unwrap()).unwrap();
        candidate.install.size_bytes = bytes.len() as u64;
        candidate.nodes.clear();
        collect_local_mods(
            &candidate.install.filename,
            &bytes,
            "fabric",
            0,
            &mut candidate.nodes,
        )
        .unwrap();
        candidate.install.bytes = Some(bytes);
    }

    fn add(&mut self, project: &str, id: &str, json: &str, deps: &[(&str, Option<&str>)]) {
        let filename = format!("{id}.jar");
        let bytes = jar(json);
        let version = ModrinthVersion {
            id: Some(id.into()),
            project_id: Some(project.into()),
            version_number: id.into(),
            version_type: Some("release".into()),
            game_versions: vec!["1.21.6".into()],
            loaders: vec!["fabric".into()],
            files: vec![ModrinthFile {
                url: String::new(),
                filename: filename.clone(),
                primary: true,
                hashes: HashMap::new(),
                size: Some(bytes.len() as u64),
            }],
            dependencies: vec![],
        };
        let mut nodes = Vec::new();
        collect_local_mods(&filename, &bytes, "fabric", 0, &mut nodes).unwrap();
        let candidate = Arc::new(Candidate {
            install: PendingModInstall {
                project_id: project.into(),
                filename,
                size_bytes: bytes.len() as u64,
                bytes: Some(bytes),
                version_id: Some(id.into()),
                version_number: Some(id.into()),
                hashes: HashMap::new(),
                advertised_size: None,
                game_versions: version.game_versions.clone(),
                loaders: version.loaders.clone(),
            },
            nodes,
            dependencies: deps
                .iter()
                .map(|(p, v)| ProjectDependency {
                    project: (*p).into(),
                    exact: v.map(str::to_string),
                    incompatible: false,
                })
                .collect(),
        });
        self.versions
            .entry(project.into())
            .or_default()
            .push(version);
        self.candidates.insert(id.into(), candidate);
    }
}

impl Source for Fixtures {
    fn truncated_catalog(&self) -> bool {
        self.truncated
    }
    async fn versions(
        &mut self,
        project: &str,
        exact: Option<&str>,
    ) -> Result<Vec<ModrinthVersion>, String> {
        self.queried.push(project.into());
        if let Some(error) = &self.failure {
            return Err(error.clone());
        }
        let versions = self
            .versions
            .get(project)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|v| exact.is_none_or(|id| v.id.as_deref() == Some(id)))
            .collect();
        let (versions, truncated) = compatible_candidate_window(versions, "1.21.6", "fabric");
        self.truncated |= truncated;
        Ok(versions)
    }
    async fn prepare(
        &mut self,
        _project: &str,
        version: &ModrinthVersion,
    ) -> Result<Option<Arc<Candidate>>, String> {
        Ok(self.candidates.get(version.id.as_deref().unwrap()).cloned())
    }
    async fn projects_for_mod(&mut self, id: &str) -> Result<Vec<String>, String> {
        Ok(self.aliases.get(id).cloned().unwrap_or_default())
    }
}

fn roots(projects: &[&str]) -> Snapshot {
    Snapshot {
        roots: projects.iter().map(|p| (*p).into()).collect(),
        ..Snapshot::default()
    }
}

async fn solve(
    fixture: &mut Fixtures,
    snapshot: &Snapshot,
) -> Option<(Selection, Vec<DependencyEdge>)> {
    Search::new(fixture, snapshot, "1.21.6")
        .solve(BTreeMap::new())
        .await
        .unwrap()
}

fn request(project: &str, enabled: bool) -> Requirement {
    Requirement::project(project, enabled, None, None, "user")
}

fn local_request(name: &str, bytes: &[u8]) -> Requirement {
    Requirement {
        project_id: None,
        object_id: Some(object_id(bytes)),
        filename: Some(name.into()),
        enabled: true,
        display_name: None,
        icon_url: None,
        origin: "imported".into(),
    }
}

fn edge(requester: &str, dependency: &str) -> DependencyEdge {
    DependencyEdge {
        requester: requester.into(),
        dependency: dependency.into(),
        predicate: None,
        exact_version: None,
    }
}

fn stage(files: &[(&str, &str, Option<&str>)]) -> tempfile::TempDir {
    let game = tempfile::tempdir().unwrap();
    std::fs::create_dir(game.path().join("mods")).unwrap();
    let mut meta = serde_json::Map::new();
    for (name, json, project) in files {
        std::fs::write(game.path().join("mods").join(name), jar(json)).unwrap();
        if let Some(project) = project {
            meta.insert(
                (*name).into(),
                serde_json::json!({"project_id": project, "display_name": project}),
            );
        }
    }
    std::fs::write(
        game.path().join("mods/.mod_meta.json"),
        serde_json::to_vec(&meta).unwrap(),
    )
    .unwrap();
    game
}

fn contents(game: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(game.join("mods"))
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn runtime_conflicts_do_not_multiply_unrelated_root_versions() -> Result<(), String> {
    for condition in [
        serde_json::json!({"depends":{"minecraft":"<1.21"}}),
        serde_json::json!({"depends":{"java":">=26"}}),
        serde_json::json!({"depends":{"fabricloader":">=0.20"}}),
        serde_json::json!({"breaks":{"java":"<=25"}}),
    ] {
        let mut fixture = Fixtures::default();
        let mut projects = Vec::new();
        for index in 0..15 {
            let project = format!("a{index:02}");
            for version in [2, 1] {
                fixture.add(
                    &project,
                    &format!("{project}v{version}"),
                    &format!(r#"{{"id":"{project}","version":"{version}"}}"#),
                    &[],
                );
            }
            projects.push(project);
        }
        for version in [3, 2, 1] {
            let mut metadata = condition.clone();
            metadata["id"] = serde_json::json!("z");
            metadata["version"] = serde_json::json!(version.to_string());
            fixture.add("z", &format!("z{version}"), &metadata.to_string(), &[]);
        }
        projects.push("z".into());
        let mut snapshot = roots(&projects.iter().map(String::as_str).collect::<Vec<_>>());
        snapshot.runtime = Some(RuntimeVersions {
            loader: "fabric".into(),
            loader_version: Some("0.19.5".into()),
            java_major: Some(25),
            bundled: Vec::new(),
        });
        let mut search = Search::new(&mut fixture, &snapshot, "1.21.6");
        assert!(search.solve(BTreeMap::new()).await?.is_none());
        assert!(
            search.states < 100,
            "fixed runtime conflict explored {} states",
            search.states
        );
        eprintln!(
            "fixed constraint {condition}: states={}, learned_conflicts={}",
            search.states,
            search.nogoods.len()
        );
        assert!(!search.nogoods.is_empty());
    }
    Ok(())
}

#[tokio::test]
async fn provider_conflicts_are_learned_without_discarding_requested_roots() -> Result<(), String> {
    let mut fixture = Fixtures::default();
    fixture.add("a", "a2", r#"{"id":"a","version":"2"}"#, &[]);
    fixture.add("a", "a1", r#"{"id":"a","version":"1"}"#, &[]);
    let mut projects = vec!["a".to_string()];
    for index in 0..15 {
        let project = format!("b{index:02}");
        for version in [2, 1] {
            fixture.add(
                &project,
                &format!("{project}v{version}"),
                &format!(r#"{{"id":"{project}","version":"{version}"}}"#),
                &[],
            );
        }
        projects.push(project);
    }
    for version in [3, 2, 1] {
        fixture.add(
            "z",
            &format!("z{version}"),
            &format!(r#"{{"id":"z","version":"{version}"}}"#),
            &[("a", Some("a1"))],
        );
    }
    projects.push("z".into());
    let snapshot = roots(&projects.iter().map(String::as_str).collect::<Vec<_>>());
    let mut search = Search::new(&mut fixture, &snapshot, "1.21.6");
    let (selected, _) = search
        .solve(BTreeMap::new())
        .await?
        .ok_or("valid provider graph rejected")?;
    assert_eq!(selected.len(), 17);
    assert_eq!(selected["a"].install.version_id.as_deref(), Some("a1"));
    assert!(
        search.states < 100,
        "provider conflict explored {} states",
        search.states
    );
    Ok(())
}

#[tokio::test]
async fn unknown_fixed_provider_version_is_not_a_proven_conflict() -> Result<(), String> {
    let local_json = r#"{"id":"b","version":"1"}"#;
    for incompatible in [false, true] {
        let game = stage(&[("b.jar", local_json, Some("b"))]);
        let before = contents(game.path());
        let requirements = [request("a", true), local_request("b.jar", &jar(local_json))];
        let mut fixture = Fixtures::default();
        fixture.add(
            "a",
            "a1",
            r#"{"id":"a","version":"1"}"#,
            &[("b", Some("b1"))],
        );
        fixture
            .candidates
            .get_mut("a1")
            .and_then(Arc::get_mut)
            .ok_or("fixture candidate is not unique")?
            .dependencies
            .first_mut()
            .ok_or("fixture dependency missing")?
            .incompatible = incompatible;
        let mut state = snapshot(game.path(), &requirements, &[], "1.21.6", "fabric")?;
        assert_eq!(state.pinned.get("b"), Some(&None));
        assert_eq!(state.fixed[0].owner, object_id(&jar(local_json)));
        let candidate = fixture
            .candidates
            .get("a1")
            .cloned()
            .ok_or("fixture missing")?;
        let selected = BTreeMap::from([("a".into(), candidate)]);
        assert!(mandatory_conflict(&state, &selected, "1.21.6").is_none());
        let error = reconcile_with_source(
            game.path(),
            &requirements,
            &[],
            "1.21.6",
            "fabric",
            &mut fixture,
        )
        .await
        .err()
        .ok_or("unknown exact provenance was accepted")?;
        assert!(error.starts_with("mod_resolution_unsupported:"), "{error}");
        assert_eq!(contents(game.path()), before);
        for known in ["b1", "b2"] {
            state.pinned.insert("b".into(), Some(known.into()));
            let conflict = mandatory_conflict(&state, &selected, "1.21.6");
            assert_eq!(conflict.is_some(), (known == "b1") == incompatible);
        }
    }
    Ok(())
}

#[tokio::test]
async fn small_graphs_match_independent_exhaustive_enumeration() -> Result<(), String> {
    // The reference model evaluates integer assignments directly, not analyze()
    // or the production predicate parser. Every project remains mandatory.
    for seed in 0u32..64 {
        let projects = ["a", "b", "c", "d"];
        let mut fixture = Fixtures::default();
        let mut rules = Vec::new();
        for (index, project) in projects.iter().enumerate() {
            let target = (index + 1 + (seed as usize % 3)) % projects.len();
            let mut variants = Vec::new();
            for version in [2u32, 1] {
                let breaking = (seed >> index) & 1 == 1;
                let high = (seed >> ((index + version as usize) % 6)) & 1 == 1;
                let predicate = if high { ">=2" } else { "<=1" };
                let mut metadata = serde_json::json!({"id":project, "version":version.to_string()});
                metadata[if breaking { "breaks" } else { "depends" }] =
                    serde_json::json!({ projects[target]: predicate });
                fixture.add(
                    project,
                    &format!("{project}{version}"),
                    &metadata.to_string(),
                    &[],
                );
                variants.push((target, high, breaking));
            }
            rules.push(variants);
        }
        let valid = |mask: usize| {
            rules.iter().enumerate().all(|(index, variants)| {
                let version = 1 + ((mask >> index) & 1);
                let (target, high, breaking) = variants[2 - version];
                let target_is_high = (mask >> target) & 1 == 1;
                (target_is_high == high) != breaking
            })
        };
        let possible = (0..16).any(valid);
        let snapshot = roots(&projects);
        let mut search = Search::new(&mut fixture, &snapshot, "1.21.6");
        let result = search.solve(BTreeMap::new()).await?;
        assert_eq!(result.is_some(), possible, "constraint graph {seed}");
        if let Some((selected, _)) = result {
            assert_eq!(selected.len(), projects.len());
            let mut mask = 0;
            for (index, project) in projects.iter().enumerate() {
                let version = selected
                    .get(*project)
                    .and_then(|candidate| candidate.nodes.first())
                    .and_then(|node| node.version.as_deref())
                    .ok_or("selected version missing")?;
                match version {
                    "1" => {}
                    "2" => mask |= 1 << index,
                    _ => return Err("unexpected fixture version".into()),
                }
            }
            assert!(valid(mask), "invalid solution for graph {seed}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn learned_mandatory_conflicts_prune_unrelated_version_combinations() {
    let mut f = Fixtures::default();
    f.add("a", "a2", r#"{"id":"sodium","version":"2"}"#, &[]);
    f.add("a", "a1", r#"{"id":"sodium","version":"1"}"#, &[]);
    f.add(
        "z",
        "z2",
        r#"{"id":"addon","version":"2","depends":{"sodium":"<2"}}"#,
        &[],
    );
    f.add(
        "z",
        "z1",
        r#"{"id":"addon","version":"1","depends":{"sodium":"<2"}}"#,
        &[],
    );
    let mut projects = vec!["a".to_string(), "z".to_string()];
    for index in 0..15 {
        let project = format!("b{index:02}");
        for version in [2, 1] {
            f.add(
                &project,
                &format!("{project}v{version}"),
                &format!(r#"{{"id":"{project}","version":"{version}"}}"#),
                &[],
            );
        }
        projects.push(project);
    }
    let snapshot = roots(&projects.iter().map(String::as_str).collect::<Vec<_>>());
    let mut search = Search::new(&mut f, &snapshot, "1.21.6");
    let (selected, _) = search.solve(BTreeMap::new()).await.unwrap().unwrap();
    assert_eq!(selected.len(), 17);
    assert_eq!(selected["a"].install.version_id.as_deref(), Some("a1"));
    assert!(
        search.states < 100,
        "unrelated roots must not produce exponential exploration: {}",
        search.states
    );
    assert!(!search.nogoods.is_empty());
}

#[tokio::test]
async fn bundled_api_versions_resolve_and_pass_the_final_validator() {
    let game = stage(&[]);
    let mut f = Fixtures::default();
    f.add_bundle("a", "a1", "1", ">=1");
    f.add_bundle("b", "b1", "2", ">=2");
    let requirements = [request("a", true), request("b", true)];
    reconcile_with_source(game.path(), &requirements, &[], "1.21.6", "fabric", &mut f)
        .await
        .unwrap();
    validate_mod_set_with_known_runtime(
        game.path(),
        "1.21.6",
        "fabric",
        Some("0.19.5"),
        Some(21),
        Vec::new(),
    )
    .await
    .unwrap();
    assert_eq!(list_mods(game.path()).await.len(), 2);
    assert_eq!(f.queried, ["a", "b"]);
}

#[tokio::test]
async fn loader_owned_library_is_resolved_without_becoming_a_requested_project() {
    let game = stage(&[]);
    let zip = crate::core::test_support::zip;
    let child = jar(r#"{"id":"mixinextras","version":"5"}"#);
    let loader = zip(
        &[
            (
                "fabric.mod.json",
                br#"{"id":"fabricloader","version":"1","jars":[{"file":"lib.jar"}]}"#,
            ),
            ("lib.jar", &child),
        ],
        zip::CompressionMethod::Stored,
    );
    let bundled = loader_bundle::inspect("1", &loader).unwrap();
    let mut f = Fixtures::default();
    f.add(
        "a",
        "a1",
        r#"{"id":"a","version":"1","depends":{"mixinextras":">=5"}}"#,
        &[],
    );
    let edges = reconcile_with_source_and_runtime(
        game.path(),
        &[request("a", true)],
        &[],
        "1.21.6",
        "fabric",
        &mut f,
        Some(RuntimeVersions {
            loader: "fabric".into(),
            loader_version: Some("1".into()),
            java_major: Some(21),
            bundled: bundled.clone(),
        }),
    )
    .await
    .unwrap();
    assert!(
        edges.is_empty(),
        "Loader ownership must not become a user project edge"
    );
    assert_eq!(f.queried, ["a"]);
    assert_eq!(list_mods(game.path()).await.len(), 1);
    validate_mod_set_with_known_runtime(
        game.path(),
        "1.21.6",
        "fabric",
        Some("1"),
        Some(21),
        bundled,
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn alternative_candidate_yields_one_solution_for_all_required_roots() {
    let mut f = Fixtures::default();
    f.add(
        "a",
        "a2",
        r#"{"id":"a","version":"2"}"#,
        &[("lib", Some("lib2"))],
    );
    f.add(
        "a",
        "a1",
        r#"{"id":"a","version":"1"}"#,
        &[("lib", Some("lib1"))],
    );
    f.add(
        "b",
        "b1",
        r#"{"id":"b","version":"1"}"#,
        &[("lib", Some("lib1"))],
    );
    f.add("lib", "lib2", r#"{"id":"lib","version":"2"}"#, &[]);
    f.add("lib", "lib1", r#"{"id":"lib","version":"1"}"#, &[]);
    let (selected, edges) = solve(&mut f, &roots(&["a", "b"])).await.unwrap();
    assert_eq!(selected["a"].install.version_id.as_deref(), Some("a1"));
    assert_eq!(selected["b"].install.version_id.as_deref(), Some("b1"));
    assert_eq!(selected["lib"].install.version_id.as_deref(), Some("lib1"));
    assert_eq!(edges.len(), 2);
    assert!(
        edges
            .iter()
            .all(|e| e.exact_version.as_deref() == Some("lib1"))
    );
}

#[tokio::test]
async fn unsatisfiable_exact_versions_retain_all_roots_and_do_not_mutate_stage() {
    let game = stage(&[
        ("a.jar", r#"{"id":"a","version":"0"}"#, Some("a")),
        ("b.jar", r#"{"id":"b","version":"0"}"#, Some("b")),
    ]);
    let before = contents(game.path());
    let requirements = vec![request("a", true), request("b", true)];
    let mut f = Fixtures::default();
    f.add(
        "a",
        "a1",
        r#"{"id":"a","version":"1"}"#,
        &[("lib", Some("lib1"))],
    );
    f.add(
        "b",
        "b1",
        r#"{"id":"b","version":"1"}"#,
        &[("lib", Some("lib2"))],
    );
    f.add("lib", "lib1", r#"{"id":"lib","version":"1"}"#, &[]);
    f.add("lib", "lib2", r#"{"id":"lib","version":"2"}"#, &[]);
    let error = reconcile_with_source(game.path(), &requirements, &[], "1.21.6", "fabric", &mut f)
        .await
        .unwrap_err();
    assert!(error.contains("exact version conflict"), "{error}");
    assert_eq!(contents(game.path()), before);
    assert_eq!(requirements.len(), 2);
    assert!(requirements.iter().all(|r| r.enabled));
}

#[tokio::test]
async fn disabled_dependency_is_rejected_without_enabling_or_downloading_it() {
    let game = stage(&[("b.jar.disabled", r#"{"id":"b","version":"1"}"#, Some("b"))]);
    let before = contents(game.path());
    let mut f = Fixtures::default();
    f.add("a", "a1", r#"{"id":"a","version":"1"}"#, &[("b", None)]);
    let error = reconcile_with_source(
        game.path(),
        &[request("a", true), request("b", false)],
        &[],
        "1.21.6",
        "fabric",
        &mut f,
    )
    .await
    .unwrap_err();
    assert!(error.contains("disabled"), "{error}");
    assert_eq!(f.queried, vec!["a"]);
    assert_eq!(contents(game.path()), before);
}

#[tokio::test]
async fn jar_predicates_breaks_and_later_root_providers_drive_backtracking() {
    let mut f = Fixtures::default();
    f.add(
        "a",
        "a2",
        r#"{"id":"a","version":"2","depends":{"alias":["1.x",">=2"]},"breaks":{"b":">=2"}}"#,
        &[],
    );
    f.add(
        "a",
        "a1",
        r#"{"id":"a","version":"1","depends":{"alias":["1.x",">=2"]}}"#,
        &[],
    );
    f.add(
        "b",
        "b2",
        r#"{"id":"b","version":"2","provides":["alias"]}"#,
        &[],
    );
    let (selected, edges) = solve(&mut f, &roots(&["a", "b"])).await.unwrap();
    assert_eq!(selected.len(), 2);
    assert_eq!(selected["a"].install.version_id.as_deref(), Some("a1"));
    assert!(edges.iter().any(|e| e.requester == "a"
        && e.dependency == "b"
        && e.predicate.as_deref() == Some(r#"["1.x",">=2"]"#)));
    assert!(!f.queried.iter().any(|p| p == "alias"));
}

#[tokio::test]
async fn fixed_local_root_constrains_candidates_and_uses_object_id_in_edges() {
    let game = stage(&[(
        "local.jar",
        r#"{"id":"local","version":"1","depends":{"a":"1.x"}}"#,
        Some("backfilled"),
    )]);
    let bytes = std::fs::read(game.path().join("mods/local.jar")).unwrap();
    let before = contents(game.path());
    let snapshot = snapshot(
        game.path(),
        &[local_request("local.jar", &bytes), request("a", true)],
        &[],
        "1.21.6",
        "fabric",
    )
    .unwrap();
    let mut f = Fixtures::default();
    f.add("a", "a2", r#"{"id":"a","version":"2"}"#, &[]);
    f.add("a", "a1", r#"{"id":"a","version":"1.2"}"#, &[]);
    let (selected, edges) = solve(&mut f, &snapshot).await.unwrap();
    assert_eq!(selected["a"].install.version_id.as_deref(), Some("a1"));
    assert_eq!(
        edges,
        vec![DependencyEdge {
            requester: object_id(&bytes),
            dependency: "a".into(),
            predicate: Some("1.x".into()),
            exact_version: None
        }]
    );
    assert_eq!(contents(game.path()), before);
}

#[tokio::test]
async fn alternative_project_hints_must_actually_provide_the_required_id() {
    let game = stage(&[(
        "local.jar",
        r#"{"id":"local","version":"1","depends":{"alias":"*"}}"#,
        None,
    )]);
    let snapshot = snapshot(game.path(), &[], &[], "1.21.6", "fabric").unwrap();
    let mut f = Fixtures::default();
    f.aliases
        .insert("alias".into(), vec!["wrong".into(), "correct".into()]);
    f.add("wrong", "wrong1", r#"{"id":"wrong","version":"1"}"#, &[]);
    f.add(
        "correct",
        "correct1",
        r#"{"id":"provider","version":"1","provides":["alias"]}"#,
        &[],
    );
    let (selected, edges) = solve(&mut f, &snapshot).await.unwrap();
    assert_eq!(
        selected.keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["correct"]
    );
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].dependency, "correct");
}

#[tokio::test]
async fn absent_disabled_project_is_not_fetched_as_a_dependency() {
    let game = stage(&[]);
    let before = contents(game.path());
    let mut f = Fixtures::default();
    f.add("a", "a1", r#"{"id":"a","version":"1"}"#, &[("b", None)]);
    let error = reconcile_with_source(
        game.path(),
        &[request("a", true), request("b", false)],
        &[],
        "1.21.6",
        "fabric",
        &mut f,
    )
    .await
    .unwrap_err();
    assert!(error.contains("disabled"));
    assert_eq!(f.queried, vec!["a"]);
    assert_eq!(contents(game.path()), before);
}

#[tokio::test]
async fn java_and_exact_loader_versions_participate_in_cross_root_backtracking() {
    let mut f = Fixtures::default();
    f.add(
        "a",
        "a2",
        r#"{"id":"a","version":"2","depends":{"java":">=26","fabricloader":">=0.19"}}"#,
        &[],
    );
    f.add(
        "a",
        "a1",
        r#"{"id":"a","version":"1","depends":{"java":">=25","fabricloader":">=0.18"}}"#,
        &[],
    );
    f.add(
        "b",
        "b1",
        r#"{"id":"b","version":"1","depends":{"a":"*","java":">=25"}}"#,
        &[],
    );
    for (java, loader) in [(25, "0.19"), (26, "0.18")] {
        let mut snapshot = roots(&["a", "b"]);
        snapshot.runtime = Some(RuntimeVersions {
            loader: "fabric".into(),
            loader_version: Some(loader.into()),
            java_major: Some(java),
            bundled: Vec::new(),
        });
        let (selected, edges) = solve(&mut f, &snapshot).await.unwrap();
        assert_eq!(selected["a"].install.version_id.as_deref(), Some("a1"));
        assert!(selected.contains_key("b"));
        assert!(
            edges
                .iter()
                .any(|e| e.requester == "b" && e.dependency == "a")
        );
    }
}

#[tokio::test]
async fn runtime_breaks_and_missing_runtime_are_not_ignored() {
    let mut f = Fixtures::default();
    f.add(
        "a",
        "a2",
        r#"{"id":"a","version":"2","breaks":{"java":"<=25"}}"#,
        &[],
    );
    f.add(
        "a",
        "a1",
        r#"{"id":"a","version":"1","depends":{"java":">=25"}}"#,
        &[],
    );
    let mut snapshot = roots(&["a"]);
    snapshot.runtime = Some(RuntimeVersions {
        loader: "fabric".into(),
        loader_version: Some("0.18".into()),
        java_major: Some(25),
        bundled: Vec::new(),
    });
    assert_eq!(
        solve(&mut f, &snapshot).await.unwrap().0["a"]
            .install
            .version_id
            .as_deref(),
        Some("a1")
    );
    snapshot.runtime.as_mut().unwrap().java_major = None;
    assert!(solve(&mut f, &snapshot).await.is_none());
}

#[tokio::test]
async fn historic_catalog_is_filtered_then_windowed_and_exhaustion_is_not_unsatisfiable() {
    let game = stage(&[]);
    let before = contents(game.path());
    let mut f = Fixtures::default();
    for n in 0..65 {
        f.add(
            "a",
            &format!("a{n}"),
            r#"{"id":"a","version":"1","depends":{"unmapped":"*"}}"#,
            &[],
        );
    }
    // A 65th compatible version is outside the supported newest-first window.
    let error = reconcile_with_source(
        game.path(),
        &[request("a", true)],
        &[],
        "1.21.6",
        "fabric",
        &mut f,
    )
    .await
    .unwrap_err();
    assert!(error.starts_with("mod_resolution_limit:"), "{error}");
    assert_eq!(contents(game.path()), before);
    let mut versions = f.versions["a"].clone();
    let mut wrong = versions[0].clone();
    wrong.game_versions = vec!["1.20.1".into()];
    versions.insert(0, wrong);
    let (window, truncated) = compatible_candidate_window(versions, "1.21.6", "fabric");
    assert!(truncated);
    assert_eq!(window.len(), 64);
    assert_eq!(window[0].id.as_deref(), Some("a0"));
    assert_eq!(window[63].id.as_deref(), Some("a63"));
}

#[tokio::test]
async fn provider_failures_and_unknown_predicates_are_not_proven_unsatisfiable() {
    let game = stage(&[]);
    let before = contents(game.path());
    let mut f = Fixtures {
        failure: Some("provider network failed".into()),
        ..Fixtures::default()
    };
    let error = reconcile_with_source(
        game.path(),
        &[request("a", true)],
        &[],
        "1.21.6",
        "fabric",
        &mut f,
    )
    .await
    .unwrap_err();
    assert_eq!(error, "provider network failed");
    f.failure = None;
    f.add(
        "a",
        "a1",
        r#"{"id":"a","version":"1","depends":{"java":"unknown syntax"}}"#,
        &[],
    );
    let error = reconcile_with_source_and_runtime(
        game.path(),
        &[request("a", true)],
        &[],
        "1.21.6",
        "fabric",
        &mut f,
        Some(RuntimeVersions {
            loader: "fabric".into(),
            loader_version: Some("0.18".into()),
            java_major: Some(25),
            bundled: Vec::new(),
        }),
    )
    .await
    .unwrap_err();
    assert!(
        !error.starts_with("mod_resolution_unsatisfiable:"),
        "{error}"
    );
    assert!(!error.starts_with("mod_resolution_limit:"), "{error}");
    assert_eq!(contents(game.path()), before);
}

#[tokio::test]
async fn non_fabric_loaders_keep_integrity_without_claiming_native_graph_support() {
    let game = stage(&[(
        "local.jar",
        r#"{"id":"local","version":"1","depends":{"missing":"*","java":">=999"}}"#,
        None,
    )]);
    let bytes = std::fs::read(game.path().join("mods/local.jar")).unwrap();
    let before = contents(game.path());
    for loader in ["forge", "neoforge", "quilt"] {
        assert!(!supports_dependency_validation(loader));
        let edges = reconcile_requested_mods(
            game.path(),
            &[local_request("local.jar", &bytes)],
            &[],
            "1.21.6",
            loader,
            Some("1"),
            Some(25),
        )
        .await
        .unwrap();
        assert!(edges.is_empty());
        assert_eq!(contents(game.path()), before);
    }
}

#[tokio::test]
async fn removes_only_former_transitives_not_roots_disabled_or_unknown_legacy() {
    let root_json = r#"{"id":"root","version":"1"}"#;
    let root_bytes = jar(root_json);
    let game = stage(&[
        ("root.jar", root_json, Some("root")),
        ("dep.jar", r#"{"id":"dep","version":"1"}"#, Some("dep")),
        (
            "disabled.jar.disabled",
            r#"{"id":"disabled","version":"1"}"#,
            Some("disabled"),
        ),
        ("legacy.jar", r#"{"id":"legacy","version":"1"}"#, None),
    ]);
    let requirements = vec![
        local_request("root.jar", &root_bytes),
        request("disabled", false),
    ];
    let previous = vec![
        edge("old", "dep"),
        edge("old", "root"),
        edge("old", "disabled"),
    ];
    let mut f = Fixtures::default();
    let edges = reconcile_with_source(
        game.path(),
        &requirements,
        &previous,
        "1.21.6",
        "fabric",
        &mut f,
    )
    .await
    .unwrap();
    let after = contents(game.path());
    assert!(edges.is_empty());
    assert_eq!(after["root.jar"], root_bytes);
    assert!(after.contains_key("legacy.jar"));
    assert!(after.contains_key("disabled.jar.disabled"));
    assert!(!after.contains_key("dep.jar"));
    assert!(f.queried.is_empty());
    assert!(
        !load_meta_checked_in(&managed_mods(game.path()).unwrap())
            .unwrap()
            .contains_key("dep.jar")
    );
}

#[tokio::test]
async fn exhausted_search_fails_closed() {
    let mut f = Fixtures::default();
    let snapshot = roots(&["a"]);
    let mut search = Search::new(&mut f, &snapshot, "1.21.6");
    search.states = MAX_STATES;
    let error = search.solve(BTreeMap::new()).await;
    assert!(matches!(error, Err(message) if message.starts_with("mod_resolution_limit:")));
    assert!(f.queried.is_empty());
}

#[tokio::test]
async fn unsupported_loader_and_noncanonical_previous_edges_fail_before_mutation() {
    let game = stage(&[]);
    let before = contents(game.path());
    assert!(
        reconcile_requested_mods(game.path(), &[], &[], "1.21.6", "unknown", None, None)
            .await
            .unwrap_err()
            .starts_with("unsupported Mod reconciliation loader:")
    );
    let mut f = Fixtures::default();
    assert!(
        reconcile_with_source(
            game.path(),
            &[],
            &[edge("a", "../dep")],
            "1.21.6",
            "fabric",
            &mut f
        )
        .await
        .is_err()
    );
    assert_eq!(contents(game.path()), before);
}

#[tokio::test]
async fn catalog_is_shared_but_exact_queries_do_not_replace_it() -> Result<(), String> {
    let mut source = Fixtures::default();
    source.add("a", "v1", r#"{"id":"a","version":"1"}"#, &[]);
    let snapshot = roots(&["a"]);
    let mut search = Search::new(&mut source, &snapshot, "1.21.6");
    let versions = search.versions("a", None).await?;
    assert_eq!(versions.len(), 1);
    assert!(search.versions("a", Some("missing")).await?.is_empty());
    assert!(Arc::ptr_eq(&versions, &search.versions("a", None).await?));
    assert_eq!(source.queried, ["a", "a"]);
    Ok(())
}
