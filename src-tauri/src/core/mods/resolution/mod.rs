#[cfg(test)]
mod fabric_oracle;
mod loader_bundle;
mod local_graph;
mod requested_solver;
pub(super) use requested_solver::verified_downloads::verify_install;
mod requirements;
pub use requested_solver::{canonical_modrinth_project_id, reconcile_requested_mods};

pub use crate::core::mods::files::{ModFile, list_mods, remove_mod, toggle_mod};
#[cfg(test)]
use crate::core::mods::metadata::{
    fabric_mod_json_has_invalid_wildcard_predicate, fabric_mod_json_incompatible_dependencies,
};
#[cfg(test)]
use crate::core::mods::modrinth::{
    is_exact_modrinth_match, modrinth_slug_candidates_for_mod_id, select_compatible_version,
};
pub use crate::core::mods::packs::{
    ModpackVersionInfo, get_modpack_versions, install_modpack, search_modpacks,
};
#[cfg(test)]
pub use crate::core::mods::recommendations::init_auto_mods;
pub use crate::core::mods::recommendations::{AutoMod, load_auto_mods};
use crate::core::{
    managed_fs,
    mods::files::{
        inspect_mod_path, is_safe_filename, load_meta, managed_mods, mods_dir, read_mod_file,
        save_meta,
    },
};
use crate::core::{
    mods::installer::{
        ModInstallPlan, PendingModInstall, commit_mod_install_plan, disable_mod_file,
    },
    mods::metadata::{mod_jar_is_loadable_for_loader, read_installed_mod_manifest},
    mods::modrinth::{
        ModrinthFile, ModrinthVersion, compare_release_versions, download_mod_bytes,
        fetch_modrinth_version_by_id, minecraft_version_satisfies_fabric_predicate,
        normalize_minecraft_version_for_fabric, select_compatible_file, verify_mod_bytes,
    },
};
#[cfg(test)]
use crate::core::{
    mods::metadata::fabric_mod_json_required_dependencies,
    mods::modrinth::{
        artifact_is_usable_for_mc, artifact_satisfies_predicate, select_compatible_versions,
    },
};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;

// ── キャッシュ定数 ─────────────────────────────────────────────────────────────
const CACHE_MOD_SEARCH: &str = "modrinth_mod_search";

// ── 公開型 ────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModSearchResult {
    pub project_id: String,
    pub title: String,
    pub description: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub slug: String,
}

// ── Modrinth 検索 ─────────────────────────────────────────────────────────────

pub(in crate::core) async fn search_projects(
    namespace: &str,
    query: &str,
    facets: &str,
) -> Result<Vec<ModSearchResult>, String> {
    #[derive(Deserialize)]
    struct Response {
        hits: Vec<ModSearchResult>,
    }
    let alias = serde_json::to_string(&(query, facets)).map_err(|e| e.to_string())?;
    let request = crate::http::client()?
        .get("https://api.modrinth.com/v2/search")
        .header(reqwest::header::USER_AGENT, "HikyouAirplane/1.0")
        .query(&[("query", query), ("facets", facets), ("limit", "12")]);
    crate::core::api_cache::json(
        crate::core::api_cache::Policy::Search,
        namespace,
        &alias,
        request,
        |response: Response| response.hits,
    )
    .await
}

pub async fn search_modrinth(
    query: &str,
    loader: &str,
    mc_version: &str,
) -> Result<Vec<ModSearchResult>, String> {
    // ローダー・バージョンが空の場合はフィルターをスキップ（自動導入Mod設定画面用）
    let facets = {
        let mut parts = vec![r#"["project_type:mod"]"#.to_string()];
        if !loader.is_empty() {
            let lf = match loader {
                "fabric" => "fabric",
                "quilt" => "quilt",
                "forge" => "forge",
                "neoforge" => "neoforge",
                _ => "fabric",
            };
            parts.push(format!(r#"["categories:{}"]"#, lf));
        }
        if !mc_version.is_empty() {
            parts.push(format!(r#"["versions:{}"]"#, mc_version));
        }
        parts.push(
            r#"["client_side:required","client_side:optional","client_side:unsupported"]"#
                .to_string(),
        );
        format!("[{}]", parts.join(","))
    };
    search_projects(CACHE_MOD_SEARCH, query, &facets).await
}

pub(in crate::core) fn auto_mod_applies_to_loader_and_version(
    mod_def: &AutoMod,
    mc_version: &str,
    loader: &str,
) -> bool {
    mod_def.enabled
        && !mod_def.tags.iter().any(|tag| tag == "unsupported-gpu")
        && (mod_def.loaders.is_empty() || mod_def.loaders.iter().any(|item| item == loader))
        && auto_mod_version_allowed(mod_def, mc_version)
}

fn auto_mod_version_allowed(mod_def: &AutoMod, mc_version: &str) -> bool {
    if let Some(min) = &mod_def.min_mc_version
        && compare_release_versions(mc_version, min) == Some(std::cmp::Ordering::Less)
    {
        return false;
    }
    if let Some(max) = &mod_def.max_mc_version
        && compare_release_versions(mc_version, max) == Some(std::cmp::Ordering::Greater)
    {
        return false;
    }
    true
}

pub async fn quarantine_unloadable_mods(
    game_dir: &Path,
    mc_version: &str,
    loader: &str,
) -> Result<Vec<String>, String> {
    if loader != "fabric" && loader != "quilt" {
        return Ok(Vec::new());
    }

    let root = managed_fs::root(game_dir)?;
    if inspect_mod_path(&root, Path::new("mods"))?.is_none() {
        return Ok(Vec::new());
    }
    let confined = managed_mods(game_dir)?;
    let dir = mods_dir(game_dir);
    let entries = confined.entries().map_err(|e| e.to_string())?;
    let mut meta = load_meta(game_dir).await;
    let mut quarantined = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || !name.ends_with(".jar") || !is_safe_filename(&name) {
            continue;
        }

        let bytes = read_mod_bytes_in(&confined, &name)?;

        let manifest = read_installed_mod_manifest(&bytes).ok().flatten();
        let incompatible_minecraft = manifest
            .as_ref()
            .and_then(|manifest| manifest.minecraft_predicates.as_ref())
            .is_some_and(|predicates| {
                !predicates.iter().any(|predicate| {
                    local_minecraft_predicate_matches(
                        mc_version,
                        &serde_json::Value::String(predicate.clone()),
                    )
                    .unwrap_or(true)
                })
            });

        if incompatible_minecraft {
            if disable_mod_file(&dir, &mut meta, &name).await {
                log::warn!(
                    "[mods] Disabled mod that does not support Minecraft {}: {}",
                    mc_version,
                    name
                );
                quarantined.push(name);
            }
            continue;
        }

        if mod_jar_is_loadable_for_loader(&bytes, loader) {
            continue;
        }

        if disable_mod_file(&dir, &mut meta, &name).await {
            log::warn!(
                "[mods] Disabled mod with incompatible loader metadata: {}",
                name
            );
            quarantined.push(name);
        }
    }

    // Required dependency failures belong to validate_mod_set, not quarantine.
    save_meta(game_dir, &meta).await;

    Ok(quarantined)
}

fn read_mod_bytes_in(dir: &cap_std::fs::Dir, filename: &str) -> Result<Vec<u8>, String> {
    crate::core::mods::files::read_bounded(
        read_mod_file(dir, Path::new(filename))?,
        crate::core::mods::files::MAX_MOD_BYTES,
    )
}

fn has_upstream_digest(file: &ModrinthFile) -> bool {
    file.hashes.contains_key("sha512") || file.hashes.contains_key("sha1")
}

#[derive(Clone)]
struct LocalModNode {
    filename: String,
    id: String,
    ids: Vec<String>,
    version: Option<String>,
    depends: serde_json::Map<String, serde_json::Value>,
    incompatible: serde_json::Map<String, serde_json::Value>,
    digest: String,
    depth: usize,
    parent_digest: Option<String>,
}

fn collect_local_mods(
    filename: &str,
    bytes: &[u8],
    loader: &str,
    depth: usize,
    nodes: &mut Vec<LocalModNode>,
) -> Result<(), String> {
    collect_local_mods_inner(filename, bytes, loader, depth, None, nodes)
}

fn collect_local_mods_inner(
    filename: &str,
    bytes: &[u8],
    loader: &str,
    depth: usize,
    parent_digest: Option<&str>,
    nodes: &mut Vec<LocalModNode>,
) -> Result<(), String> {
    if depth > 16 || nodes.len() >= 4096 {
        return Err("mod nesting limit exceeded".to_string());
    }
    let mut jar = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("invalid mod JAR {filename}: {e}"))?;
    let metadata = match jar.by_name("fabric.mod.json") {
        Ok(entry) => crate::core::mods::files::read_bounded(entry, 8 * 1024 * 1024)?,
        Err(_) => {
            return Err(format!(
                "unsupported or missing Fabric metadata in {filename} ({loader}); cannot validate dependency graph"
            ));
        }
    };
    let json = crate::core::mods::metadata::parse_fabric_metadata(&metadata)
        .map_err(|e| format!("invalid metadata in {filename}: {e}"))?;
    match json.get("environment").and_then(|v| v.as_str()) {
        Some("server") => return Ok(()),
        None | Some("client" | "*") => {}
        _ => return Err(format!("unsupported mod environment in {filename}")),
    }
    let id = json
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("missing mod id in {filename}"))?;
    if !mod_jar_is_loadable_for_loader(bytes, loader) {
        return Err(format!("unloadable mod: {filename}"));
    }
    let mut ids = vec![id.to_string()];
    if let Some(provides) = json.get("provides").and_then(|v| v.as_array()) {
        for provided in provides {
            ids.push(
                provided
                    .as_str()
                    .ok_or("invalid provided mod id")?
                    .to_string(),
            );
        }
    }
    ids.sort();
    ids.dedup();
    let depends = json
        .get("depends")
        .map(|v| {
            v.as_object()
                .cloned()
                .ok_or("invalid required dependencies")
        })
        .transpose()?
        .unwrap_or_default();
    let incompatible = json
        .get("breaks")
        .map(|value| {
            value
                .as_object()
                .cloned()
                .ok_or("invalid incompatible dependencies")
        })
        .transpose()?
        .unwrap_or_default();
    let digest = {
        use sha2::{Digest, Sha512};
        hex::encode(Sha512::digest(bytes))
    };
    nodes.push(LocalModNode {
        filename: filename.to_string(),
        id: id.to_string(),
        ids,
        version: json
            .get("version")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        depends,
        incompatible,
        digest: digest.clone(),
        depth,
        parent_digest: parent_digest.map(str::to_string),
    });
    if let Some(nested) = json.get("jars").and_then(|v| v.as_array()) {
        for entry in nested {
            let name = entry
                .get("file")
                .and_then(|v| v.as_str())
                .ok_or("invalid nested JAR entry")?;
            let mut bytes = Vec::new();
            jar.by_name(name)
                .map_err(|e| format!("missing nested JAR {name}: {e}"))?
                .take(128 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > 128 * 1024 * 1024 {
                return Err("nested mod JAR is too large".to_string());
            }
            collect_local_mods_inner(
                &format!("{filename}!{name}"),
                &bytes,
                loader,
                depth + 1,
                Some(&digest),
                nodes,
            )?;
        }
    }
    Ok(())
}

fn local_predicate_matches(
    version: Option<&str>,
    predicate: &serde_json::Value,
) -> Result<bool, String> {
    match predicate {
        serde_json::Value::String(predicate) => {
            if predicate == "*" || predicate.is_empty() {
                return Ok(true);
            }
            let version = version.ok_or("dependency version is unknown")?;
            if version == predicate {
                return Ok(true);
            }
            if !local_version_syntax_supported(version)
                || !local_predicate_syntax_supported(predicate)
            {
                return Err(format!(
                    "unsupported dependency predicate {predicate:?} for {version:?}"
                ));
            }
            minecraft_version_satisfies_fabric_predicate(version, predicate).ok_or_else(|| {
                format!("unsupported dependency predicate {predicate:?} for {version:?}")
            })
        }
        serde_json::Value::Array(predicates) => {
            let mut unknown = None;
            for predicate in predicates {
                match local_predicate_matches(version, predicate) {
                    Ok(true) => return Ok(true),
                    Ok(false) => {}
                    Err(error) => unknown = Some(error),
                }
            }
            match unknown {
                Some(error) => Err(error),
                None => Ok(false),
            }
        }
        _ => Err("invalid dependency predicate".to_string()),
    }
}

fn local_minecraft_predicate_matches(
    version: &str,
    predicate: &serde_json::Value,
) -> Result<bool, String> {
    if predicate
        .as_str()
        .is_some_and(|p| p == version || p == "*" || p.is_empty())
    {
        return Ok(true);
    }
    if let Some(predicates) = predicate.as_array() {
        let mut unknown = None;
        for predicate in predicates {
            match local_minecraft_predicate_matches(version, predicate) {
                Ok(true) => return Ok(true),
                Ok(false) => {}
                Err(error) => unknown = Some(error),
            }
        }
        return match unknown {
            Some(error) => Err(error),
            None => Ok(false),
        };
    }
    let normalized = normalize_minecraft_version_for_fabric(version)
        .ok_or_else(|| format!("unsupported Minecraft version namespace: {version}; normalized release target is required"))?;
    local_predicate_matches(Some(&normalized), predicate)
}

fn local_version_syntax_supported(version: &str) -> bool {
    let version = version.split('+').next().unwrap_or(version);
    let (release, pre) = version
        .split_once('-')
        .map_or((version, None), |(r, p)| (r, Some(p)));
    !release.is_empty()
        && release
            .split('.')
            .all(|part| !part.is_empty() && part.parse::<u16>().is_ok())
        && pre.is_none_or(|p| {
            p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        })
}

fn local_predicate_syntax_supported(predicate: &str) -> bool {
    predicate.split_whitespace().all(|clause| {
        let bound = [">=", "<=", ">", "<", "=", "~", "^"]
            .into_iter()
            .find_map(|op| clause.strip_prefix(op))
            .unwrap_or(clause);
        let bound = bound
            .strip_suffix(".x")
            .or_else(|| bound.strip_suffix(".*"))
            .unwrap_or(bound);
        local_version_syntax_supported(bound)
    })
}

/// Whether this module can validate a loader's complete local mod graph.
/// Forge/NeoForge and Quilt-native metadata retain native-loader dependency enforcement.
pub fn supports_dependency_validation(loader: &str) -> bool {
    loader == "fabric"
}

pub const MISSING_JAVA_RUNTIME_ERROR: &str = "mod_validation_runtime_missing:java";
pub const MISSING_LOADER_RUNTIME_ERROR: &str = "mod_validation_runtime_missing:loader";

fn check_runtime_version_known(
    id: &str,
    version: Option<&str>,
    predicate: &serde_json::Value,
) -> Result<(), String> {
    if version.is_some() || local_predicate_matches(None, predicate).is_ok() {
        return Ok(());
    }
    match id {
        "java" => Err(MISSING_JAVA_RUNTIME_ERROR.to_string()),
        "fabricloader" | "fabric-loader" | "quilt_loader" | "quilt-loader" => {
            Err(MISSING_LOADER_RUNTIME_ERROR.to_string())
        }
        _ => Ok(()),
    }
}

/// Check local integrity and advertised targeting, plus the Fabric graph where supported.
/// Java/loader version predicates are skipped by this compatibility wrapper.
/// Vanilla checks confinement/known hashes but does not load or target-check stored JARs.
/// For Forge/NeoForge/Quilt, success only means
/// JAR integrity and known provider targeting, NOT a validated dependency graph.
pub async fn validate_mod_set(
    game_dir: &Path,
    mc_version: &str,
    loader: &str,
) -> Result<(), String> {
    validate_mod_set_inner(game_dir, mc_version, loader, None, Vec::new()).await
}

/// Strict ready-set validation including actual Java and loader versions.
/// Missing runtime versions fail if a declared predicate needs them. Unsupported
/// loader metadata returns `dependency_validation_unsupported`, never graph-ready.
pub async fn validate_mod_set_with_runtime(
    game_dir: &Path,
    mc_version: &str,
    loader: &str,
    loader_version: Option<&str>,
    java_major: Option<u32>,
) -> Result<(), String> {
    let bundled = loader_bundle::load(loader, loader_version).await?;
    validate_mod_set_with_known_runtime(
        game_dir,
        mc_version,
        loader,
        loader_version,
        java_major,
        bundled,
    )
    .await
}

async fn validate_mod_set_with_known_runtime(
    game_dir: &Path,
    mc_version: &str,
    loader: &str,
    loader_version: Option<&str>,
    java_major: Option<u32>,
    bundled: Vec<LocalModNode>,
) -> Result<(), String> {
    if !supports_dependency_validation(loader) {
        return Err(format!("dependency_validation_unsupported: {loader}"));
    }
    validate_mod_set_inner(
        game_dir,
        mc_version,
        loader,
        Some((loader_version, java_major)),
        bundled,
    )
    .await
}

fn existing_mods(game_dir: &Path) -> Result<Option<cap_std::fs::Dir>, String> {
    let root = managed_fs::root(game_dir)?;
    if inspect_mod_path(&root, Path::new("mods"))?.is_none() {
        return Ok(None);
    }
    managed_mods(game_dir).map(Some)
}

async fn validate_mod_set_inner(
    game_dir: &Path,
    mc_version: &str,
    loader: &str,
    runtime: Option<(Option<&str>, Option<u32>)>,
    mut bundled: Vec<LocalModNode>,
) -> Result<(), String> {
    let Some(dir) = existing_mods(game_dir)? else {
        return Ok(());
    };
    let meta = crate::core::mods::files::load_meta_checked_in(&dir)?;
    let mut nodes = Vec::new();
    for entry in dir.entries().map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_active_mod_filename(&name) {
            continue;
        }
        let bytes = read_mod_bytes_in(&dir, &name)?;
        let hashes = meta.get(&name).and_then(|entry| entry.hashes.as_ref());
        let checked = hashes.and_then(|hashes| {
            requested_solver::verified_downloads::inspected(&name, loader, hashes, &bytes)
        });
        if checked.is_none()
            && let Some(hashes) = hashes
        {
            verify_mod_bytes(&bytes, hashes, None)?;
        }
        if loader == "vanilla" {
            continue;
        }
        if checked.is_none() {
            check_mod_jar_structure(&name, &bytes)?;
        }
        if let Some(entry) = meta.get(&name) {
            if !entry.game_versions.is_empty()
                && !entry.game_versions.iter().any(|v| v == mc_version)
            {
                return Err(format!("provider Minecraft targeting mismatch: {name}"));
            }
            if !entry.loaders.is_empty()
                && !entry
                    .loaders
                    .iter()
                    .any(|v| v == loader || (loader == "quilt" && v == "fabric"))
            {
                return Err(format!("provider loader targeting mismatch: {name}"));
            }
        }
        if supports_dependency_validation(loader) {
            if let Some(cached) = checked {
                nodes.extend(cached);
            } else {
                collect_local_mods(&name, &bytes, loader, 0, &mut nodes)?;
            }
        }
    }
    let runtime_matches = |id: &str, predicate: &serde_json::Value| {
        // In an editable folder a local jar can provide a Quilt alias.
        if loader != "quilt" && matches!(id, "quilt_loader" | "quilt-loader") {
            return Ok(local_graph::RuntimeCheck::NotRuntime);
        }
        let versions = runtime.map(|(loader_version, java_major)| requirements::Runtime {
            loader,
            loader_version,
            java_major,
        });
        requirements::check(mc_version, versions, id, predicate)
    };
    nodes.append(&mut bundled);
    let input: Vec<_> = nodes.iter().collect();
    match local_graph::select(&input, false, &Default::default(), &runtime_matches)? {
        local_graph::Resolution::Selected(_) => Ok(()),
        local_graph::Resolution::Conflict(error) => Err(error),
    }
}

fn check_mod_jar_structure(filename: &str, bytes: &[u8]) -> Result<(), String> {
    let mut jar = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("invalid mod JAR {filename}: {e}"))?;
    let mut total = 0u64;
    for index in 0..jar.len() {
        let mut entry = jar.by_index(index).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let remaining = 512 * 1024 * 1024u64 - total;
        let read = std::io::copy(
            &mut entry.by_ref().take(remaining + 1),
            &mut std::io::sink(),
        )
        .map_err(|e| format!("corrupt mod JAR {filename}: {e}"))?;
        total += read;
        if total > 512 * 1024 * 1024 {
            return Err(format!("mod JAR expansion limit exceeded: {filename}"));
        }
    }
    Ok(())
}

fn is_active_mod_filename(name: &str) -> bool {
    !name.starts_with('.')
        && name.ends_with(".jar")
        && !name.ends_with(".jar.disabled")
        && is_safe_filename(name)
}

// ── ModPack インストール結果 ───────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModpackInstallResult {
    pub profile_name: String,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub mods: Vec<ModFile>,
}

#[cfg(test)]
mod tests;
