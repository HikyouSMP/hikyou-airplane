//! Requested roots are mandatory. Search is read-only; only a complete plan is committed.
//! Fabric metadata is checked directly (including nested jars and provided aliases).
//! Runtime predicates participate in search. Other loaders retain provider-only
//! dependency checks and JAR integrity checks, not a claim of native graph support.

mod constraints;
mod provider;
mod search;
pub(in crate::core::mods) mod verified_downloads;
use super::*;
use crate::core::mods::files::{ModMeta, load_meta_checked_in};
use crate::core::mods::intent::{DependencyEdge, Requirement, valid_project};
use search::Search;
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::sync::Arc;

const MAX_PROJECTS: usize = 128;
const MAX_REQUIREMENTS: usize = 4096;
const MAX_CANDIDATES: usize = 64;
const MAX_STATES: usize = 20_000;
const MAX_NODES: usize = 4096;
const MAX_EDGES: usize = 32768;
const MAX_PREPARED_BYTES: u64 = 512 * 1024 * 1024;

struct Candidate {
    install: PendingModInstall,
    nodes: Vec<LocalModNode>,
    dependencies: Vec<ProjectDependency>,
}

#[derive(Clone)]
struct ProjectDependency {
    project: String,
    exact: Option<String>,
    incompatible: bool,
}

struct FixedJar {
    owner: String,
    nodes: Vec<LocalModNode>,
}

struct RuntimeVersions {
    loader: String,
    loader_version: Option<String>,
    java_major: Option<u32>,
    bundled: Vec<LocalModNode>,
}

#[derive(Default)]
struct Snapshot {
    roots: BTreeSet<String>,
    disabled: BTreeSet<String>,
    disabled_ids: BTreeSet<String>,
    protected_files: BTreeSet<String>,
    fixed: Vec<FixedJar>,
    pinned: BTreeMap<String, Option<String>>,
    obsolete: BTreeSet<String>,
    meta: ModMeta,
    runtime: Option<RuntimeVersions>,
}

trait Source {
    fn warm_roots(
        &mut self,
        _: &BTreeSet<String>,
    ) -> impl Future<Output = Result<(), String>> + Send {
        std::future::ready(Ok(()))
    }
    fn truncated_catalog(&self) -> bool {
        false
    }
    fn versions(
        &mut self,
        project: &str,
        exact: Option<&str>,
    ) -> impl Future<Output = Result<Vec<ModrinthVersion>, String>> + Send;
    fn prepare(
        &mut self,
        project: &str,
        version: &ModrinthVersion,
    ) -> impl Future<Output = Result<Option<Arc<Candidate>>, String>> + Send;
    fn projects_for_mod(
        &mut self,
        id: &str,
    ) -> impl Future<Output = Result<Vec<String>, String>> + Send;
}

pub async fn canonical_modrinth_project_id(project: &str) -> Result<String, String> {
    crate::core::mods::catalog::project_id(project)
        .await?
        .ok_or_else(|| "provider project was not found".into())
}

fn compatible_candidate_window(
    versions: Vec<ModrinthVersion>,
    mc: &str,
    loader: &str,
) -> (Vec<ModrinthVersion>, bool) {
    let mut versions: Vec<_> = versions
        .into_iter()
        .filter(|version| crate::core::mods::modrinth::is_exact_modrinth_match(version, mc, loader))
        .collect();
    let truncated = versions.len() > MAX_CANDIDATES;
    versions.truncate(MAX_CANDIDATES);
    (versions, truncated)
}

fn limit(kind: &str) -> String {
    format!("mod_resolution_limit: {kind}; no partial solution accepted")
}

fn object_id(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

fn former_dependencies(
    requirements: &[Requirement],
    previous: &[DependencyEdge],
) -> Result<BTreeSet<String>, String> {
    if previous.len() > MAX_EDGES {
        return Err(limit("previous edges"));
    }
    let roots: BTreeSet<_> = requirements
        .iter()
        .filter_map(|r| r.project_id.as_deref())
        .collect();
    let mut former = BTreeSet::new();
    for edge in previous {
        if !valid_project(&edge.requester)
            || !valid_project(&edge.dependency)
            || edge
                .exact_version
                .as_deref()
                .is_some_and(|id| !valid_project(id))
            || edge.predicate.as_ref().is_some_and(|p| p.len() > 4096)
        {
            return Err("invalid previous dependency edge".into());
        }
        if !roots.contains(edge.dependency.as_str()) {
            former.insert(edge.dependency.clone());
        }
    }
    Ok(former)
}

fn snapshot(
    game_dir: &Path,
    requirements: &[Requirement],
    previous: &[DependencyEdge],
    mc: &str,
    loader: &str,
) -> Result<Snapshot, String> {
    if requirements.len() > MAX_REQUIREMENTS {
        return Err(limit("requested records"));
    }
    if requirements.iter().filter(|r| r.enabled).count() > MAX_PROJECTS {
        return Err(limit("requested roots"));
    }
    let mut state = Snapshot::default();
    let former = former_dependencies(requirements, previous)?;
    let mut local = BTreeMap::new();
    let mut identities = BTreeSet::new();
    for requirement in requirements {
        if !identities.insert(requirement.key()) {
            return Err("duplicate requested Mod identity".into());
        }
        match (
            &requirement.project_id,
            &requirement.object_id,
            &requirement.filename,
        ) {
            (Some(project), None, None) if valid_project(project) => {
                if requirement.enabled {
                    state.roots.insert(project.clone());
                } else {
                    state.disabled.insert(project.clone());
                }
            }
            (None, Some(id), Some(name))
                if id.len() == 64
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    && is_safe_filename(name) =>
            {
                let active = is_active_mod_filename(name);
                if !(active || name.ends_with(".jar.disabled")) || active != requirement.enabled {
                    return Err("local requested Mod state does not match staged filename".into());
                }
                local.insert(name.clone(), (id.clone(), requirement.enabled));
                state.protected_files.insert(name.clone());
            }
            _ => return Err("invalid requested Mod identity".into()),
        }
    }
    let Some(dir) = existing_mods(game_dir)? else {
        if !local.is_empty() {
            return Err("requested local Mod is missing from stage".into());
        }
        return Ok(state);
    };
    state.meta = load_meta_checked_in(&dir)?;
    let mut names = dir
        .entries()
        .map_err(|e| e.to_string())?
        .map(|entry| {
            entry
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .map_err(|e| e.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    names.sort();
    if names.len() > MAX_NODES {
        return Err(limit("staged files"));
    }
    let mut seen_local = BTreeSet::new();
    let mut total = 0u64;
    for name in names {
        let active = is_active_mod_filename(&name);
        if !active && !name.ends_with(".jar.disabled") {
            continue;
        }
        let bytes = read_mod_bytes_in(&dir, &name)?;
        total = total
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| limit("staged bytes"))?;
        if total > MAX_PREPARED_BYTES {
            return Err(limit("staged bytes"));
        }
        let entry = state.meta.get(&name);
        let project = entry
            .map(|e| e.project_id.as_str())
            .filter(|id| valid_project(id));
        let local_root = local.get(&name);
        if let Some((id, enabled)) = local_root {
            if object_id(&bytes) != *id || *enabled != active {
                return Err("requested local Mod identity changed".into());
            }
            seen_local.insert(name.clone());
        }
        if let Some(hashes) = entry.and_then(|e| e.hashes.as_ref()) {
            verify_mod_bytes(&bytes, hashes, None)?;
        }
        if local_root.is_none() && project.is_some_and(|id| state.disabled.contains(id)) && active {
            return Err("disabled requested project is active in stage".into());
        }
        // Explicit project roots may change versions; former dependencies may disappear.
        // An explicit local requirement always wins over cached project ownership.
        if local_root.is_none()
            && project.is_some_and(|p| state.roots.contains(p) || former.contains(p))
        {
            if project.is_some_and(|p| former.contains(p)) {
                state.obsolete.insert(name);
            }
            continue;
        }
        let mut nodes = Vec::new();
        if !active {
            // Disabled jars do not participate in the load graph. Inspect aliases
            // where possible, without requiring inactive jars to be Fabric mods.
            let _ = collect_local_mods(&name, &bytes, loader, 0, &mut nodes);
            state
                .disabled_ids
                .extend(nodes.iter().flat_map(|n| n.ids.iter().cloned()));
            if let Some(project) = project {
                state.disabled.insert(project.into());
            }
            state.protected_files.insert(name);
            continue;
        }
        check_mod_jar_structure(&name, &bytes)?;
        if supports_dependency_validation(loader) {
            collect_local_mods(&name, &bytes, loader, 0, &mut nodes)?;
        }
        if let Some(entry) = entry
            && ((!entry.game_versions.is_empty() && !entry.game_versions.iter().any(|v| v == mc))
                || (!entry.loaders.is_empty()
                    && !entry
                        .loaders
                        .iter()
                        .any(|v| v == loader || (loader == "quilt" && v == "fabric"))))
        {
            return Err("fixed Mod provider targeting mismatch".into());
        }
        let owner = local_root
            .map(|(id, _)| id.clone())
            .or_else(|| project.map(str::to_string))
            .unwrap_or_else(|| object_id(&bytes));
        if let Some(project) = project
            && state
                .pinned
                .insert(project.into(), entry.and_then(|e| e.version_id.clone()))
                .is_some()
        {
            return Err("multiple fixed files claim the same project".into());
        }
        state.protected_files.insert(name);
        state.fixed.push(FixedJar { owner, nodes });
    }
    if local.keys().any(|name| !seen_local.contains(name)) {
        return Err("requested local Mod is missing from stage".into());
    }
    Ok(state)
}

type Selection = BTreeMap<String, Arc<Candidate>>;

impl Snapshot {
    // Search and the final pre-write check must agree on ownership, including
    // case-only aliases on case-insensitive filesystems.
    fn allows_destination(&self, project: &str, filename: &str) -> bool {
        !self.pinned.contains_key(project)
            && !self
                .protected_files
                .iter()
                .any(|name| name.eq_ignore_ascii_case(filename))
            && !self.meta.iter().any(|(name, entry)| {
                if entry.project_id == project {
                    self.protected_files.contains(name)
                } else {
                    name.eq_ignore_ascii_case(filename)
                }
            })
    }
}

/// Reconcile a disposable stage only. The caller retains desired intent on error
/// Project roots must use canonical IDs (normalize legacy slugs before persisting).
/// Other loaders validate known provider constraints/integrity only; callers must
/// not represent those results as a validated Forge/Quilt native dependency graph.
pub async fn reconcile_requested_mods(
    game_dir: &Path,
    requirements: &[Requirement],
    previous_edges: &[DependencyEdge],
    mc_version: &str,
    loader: &str,
    loader_version: Option<&str>,
    java_major: Option<u32>,
) -> Result<Vec<DependencyEdge>, String> {
    if !matches!(loader, "fabric" | "quilt" | "forge" | "neoforge") {
        return Err(format!("unsupported Mod reconciliation loader: {loader}"));
    }
    #[cfg(test)]
    let setup = std::time::Instant::now();
    let mut provider = provider::Provider::new(game_dir, mc_version, loader)?;
    let bundled = loader_bundle::load(loader, loader_version).await?;
    #[cfg(test)]
    eprintln!("Loader + provider {:?}", setup.elapsed());
    reconcile_with_source_and_runtime(
        game_dir,
        requirements,
        previous_edges,
        mc_version,
        loader,
        &mut provider,
        Some(RuntimeVersions {
            loader: loader.into(),
            loader_version: loader_version.map(str::to_string),
            java_major,
            bundled,
        }),
    )
    .await
}

#[cfg(test)]
async fn reconcile_with_source<S: Source + Send>(
    game_dir: &Path,
    requirements: &[Requirement],
    previous: &[DependencyEdge],
    mc: &str,
    loader: &str,
    source: &mut S,
) -> Result<Vec<DependencyEdge>, String> {
    reconcile_with_source_and_runtime(game_dir, requirements, previous, mc, loader, source, None)
        .await
}

async fn reconcile_with_source_and_runtime<S: Source + Send>(
    game_dir: &Path,
    requirements: &[Requirement],
    previous: &[DependencyEdge],
    mc: &str,
    loader: &str,
    source: &mut S,
    mut runtime: Option<RuntimeVersions>,
) -> Result<Vec<DependencyEdge>, String> {
    let mut snapshot = snapshot(game_dir, requirements, previous, mc, loader)?;
    if let Some(runtime) = &mut runtime
        && !runtime.bundled.is_empty()
    {
        snapshot.fixed.push(FixedJar {
            owner: loader_bundle::OWNER.into(),
            nodes: std::mem::take(&mut runtime.bundled),
        });
    }
    snapshot.runtime = runtime;
    let start = std::time::Instant::now();
    let mut phase = "root catalogs";
    let (selected, edges) = tokio::time::timeout(std::time::Duration::from_secs(300), async {
        if snapshot.roots.len() > MAX_PROJECTS {
            return Err(limit("projects"));
        }
        source.warm_roots(&snapshot.roots).await?;
        log::debug!(
            "[mods] {} root catalogs in {:?}",
            snapshot.roots.len(),
            start.elapsed()
        );
        phase = "dependency search and artifact verification";
        Search::new(source, &snapshot, mc).resolve(loader).await
    })
    .await
    .map_err(|_| limit(&format!("wall time during {phase}")))??;
    log::debug!("[mods] verified graph in {:?}", start.elapsed());
    #[cfg(test)]
    eprintln!(
        "Graph including fetch and inspection: {:?}",
        start.elapsed()
    );
    validate_destinations(game_dir, &snapshot, &selected)?;
    // One existing transactional commit for the entire selected graph. Nothing
    // above this point writes files, including unsatisfiable/exhausted searches.
    if let Some(first) = selected.keys().next() {
        let root = requirements
            .iter()
            .find(|r| r.project_id.as_ref() == Some(first));
        commit_mod_install_plan(
            game_dir,
            first,
            root.and_then(|r| r.display_name.clone()),
            root.and_then(|r| r.icon_url.clone()),
            ModInstallPlan {
                installs: selected.values().map(|c| c.install.clone()).collect(),
            },
        )
        .await?;
    }
    if !snapshot.obsolete.is_empty() {
        let dir = managed_mods(game_dir)?;
        let mut meta = load_meta_checked_in(&dir)?;
        for name in &snapshot.obsolete {
            let Some(entry) = snapshot.meta.get(name) else {
                continue;
            };
            if selected.contains_key(&entry.project_id) || snapshot.protected_files.contains(name) {
                continue;
            }
            if inspect_mod_path(&dir, Path::new(name))?.is_some() {
                read_mod_file(&dir, Path::new(name))?;
                dir.remove_file(name).map_err(|e| e.to_string())?;
            }
            meta.remove(name);
        }
        replace_stage_metadata(&dir, &meta)?;
    }
    if supports_dependency_validation(loader)
        && let Some(runtime) = &snapshot.runtime
    {
        validate_mod_set_with_known_runtime(
            game_dir,
            mc,
            loader,
            runtime.loader_version.as_deref(),
            runtime.java_major,
            snapshot
                .fixed
                .iter()
                .filter(|jar| jar.owner == loader_bundle::OWNER)
                .flat_map(|jar| jar.nodes.iter().cloned())
                .collect(),
        )
        .await?;
    } else {
        validate_mod_set(game_dir, mc, loader).await?;
    }
    Ok(edges)
}

fn validate_destinations(
    game_dir: &Path,
    snapshot: &Snapshot,
    selected: &Selection,
) -> Result<(), String> {
    let dir = existing_mods(game_dir)?;
    let mut names = BTreeSet::new();
    for (project, candidate) in selected {
        if !names.insert(candidate.install.filename.to_ascii_lowercase())
            || !snapshot.allows_destination(project, &candidate.install.filename)
        {
            return Err("resolved plan would overwrite a fixed/local root".into());
        }
        if let Some(dir) = &dir
            && inspect_mod_path(dir, Path::new(&candidate.install.filename))?.is_some()
            && !snapshot
                .meta
                .get(&candidate.install.filename)
                .is_some_and(|e| e.project_id == *project)
        {
            return Err(
                "resolved artifact destination belongs to an unknown/different root".into(),
            );
        }
    }
    Ok(())
}

fn replace_stage_metadata(dir: &cap_std::fs::Dir, meta: &ModMeta) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(meta).map_err(|e| e.to_string())?;
    let name = ".mod_meta.json";
    let backup = format!(".mod-solver-meta-{}", uuid::Uuid::new_v4());
    let existed = inspect_mod_path(dir, Path::new(name))?.is_some();
    if existed {
        read_mod_file(dir, Path::new(name))?;
        dir.rename(name, dir, &backup)
            .map_err(|e| format!("stage metadata backup failed: {e}"))?;
    }
    // A confined exclusive create also works on Windows, where replacing an
    // existing cap-std destination with rename can fail with AccessDenied.
    if let Err(error) = managed_fs::write(dir, Path::new(name), &bytes, false) {
        if existed {
            dir.rename(&backup, dir, name)
                .map_err(|_| format!("{error}; stage metadata rollback failed"))?;
        }
        return Err(error);
    }
    if existed {
        dir.remove_file(&backup)
            .map_err(|e| format!("stage metadata backup cleanup failed: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
#[tokio::test]
#[ignore = "downloads public Modrinth artifacts into an isolated temporary directory; no accounts or game launch"]
async fn live_requested_mod_graph() {
    let game = tempfile::tempdir().unwrap();
    std::fs::create_dir(game.path().join("mods")).unwrap();
    let sodium = canonical_modrinth_project_id("sodium").await.unwrap();
    assert_eq!(sodium, "AANobbMI");
    let entity_culling = canonical_modrinth_project_id("entityculling")
        .await
        .unwrap();
    let requirements = vec![
        Requirement::project(&sodium, true, None, None, "user"),
        Requirement::project(&entity_culling, true, None, None, "user"),
    ];
    let edges = reconcile_requested_mods(
        game.path(),
        &requirements,
        &[],
        "1.21.1",
        "fabric",
        Some("0.19.5"),
        Some(21),
    )
    .await
    .unwrap();
    let installed = list_mods(game.path()).await;
    assert!(
        installed
            .iter()
            .any(|entry| entry.project_id.as_deref() == Some(&sodium))
    );
    assert!(
        installed
            .iter()
            .any(|entry| entry.project_id.as_deref() == Some(&entity_culling))
    );
    assert!(
        !edges.is_empty(),
        "fixture must exercise real required dependencies"
    );
    validate_mod_set_with_runtime(game.path(), "1.21.1", "fabric", Some("0.19.5"), Some(21))
        .await
        .unwrap();
    eprintln!(
        "public provider graph validated: {} roots, {} artifacts, {} dependency edges",
        requirements.len(),
        installed.len(),
        edges.len()
    );
}

#[tokio::test]
#[ignore = "downloads the complete default Mod recipe from public Modrinth into a temporary directory; no account or game launch"]
async fn live_default_requested_mod_graph() -> Result<(), Box<dyn std::error::Error>> {
    let game = crate::core::test_support::physical_tempdir();
    std::fs::create_dir(game.path().join("mods"))?;
    let projects: Vec<String> = match std::env::var("HIKYOU_TEST_REQUESTED_PROJECTS") {
        Ok(json) => serde_json::from_str(&json)?,
        Err(std::env::VarError::NotPresent) => {
            init_auto_mods(&game.path().join("auto-mods.json"), "unknown")
                .await?
                .into_iter()
                .filter(|entry| entry.enabled)
                .map(|entry| entry.project_id)
                .collect()
        }
        Err(error) => return Err(error.into()),
    };
    if projects.len() > MAX_PROJECTS || projects.iter().any(|project| !valid_project(project)) {
        return Err("invalid public-data test project list".into());
    }
    let mut requirements = Vec::new();
    for project in projects {
        let project = canonical_modrinth_project_id(&project).await?;
        requirements.push(Requirement::project(
            &project,
            true,
            None,
            None,
            "recommended",
        ));
    }
    assert!(
        requirements.len() > 10,
        "must exercise the full enabled default recipe"
    );
    let mc = std::env::var("HIKYOU_TEST_MC_VERSION").unwrap_or_else(|_| "1.21.1".into());
    let java = std::env::var("HIKYOU_TEST_JAVA_MAJOR")
        .ok()
        .map(|s| s.parse::<u32>())
        .transpose()?
        .unwrap_or(21);
    let edges = reconcile_requested_mods(
        game.path(),
        &requirements,
        &[],
        &mc,
        "fabric",
        Some("0.19.5"),
        Some(java),
    )
    .await?;
    validate_mod_set_with_runtime(game.path(), &mc, "fabric", Some("0.19.5"), Some(java)).await?;
    let installed = list_mods(game.path()).await;
    for requirement in &requirements {
        assert!(
            installed
                .iter()
                .any(|entry| entry.project_id == requirement.project_id),
            "a requested default Mod disappeared"
        );
    }
    eprintln!(
        "full public default graph validated: {} roots, {} artifacts, {} edges, Minecraft {}",
        requirements.len(),
        installed.len(),
        edges.len(),
        mc
    );
    Ok(())
}
