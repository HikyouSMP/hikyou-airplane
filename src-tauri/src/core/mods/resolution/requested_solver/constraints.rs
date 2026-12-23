//! Evaluate provider constraints and Fabric identities for one immutable selection.
use super::super::local_graph;
use super::{
    DependencyEdge, LocalModNode, MAX_EDGES, ProjectDependency, Selection, Snapshot, limit,
    loader_bundle, local_predicate_matches, requirements,
};
use std::collections::{BTreeMap, HashMap};

enum ProviderMatch {
    Absent,
    UnknownVersion,
    Matches,
    Mismatch,
}

fn provider_match(
    snapshot: &Snapshot,
    selected: &Selection,
    dep: &ProjectDependency,
) -> ProviderMatch {
    let version = selected
        .get(&dep.project)
        .map(|candidate| &candidate.install.version_id)
        .or_else(|| snapshot.pinned.get(&dep.project));
    match (version, dep.exact.as_ref()) {
        (None, _) => ProviderMatch::Absent,
        (Some(None), Some(_)) => ProviderMatch::UnknownVersion,
        (Some(Some(actual)), Some(expected)) if actual != expected => ProviderMatch::Mismatch,
        _ => ProviderMatch::Matches,
    }
}

fn owned_nodes<'a>(
    snapshot: &'a Snapshot,
    selected: &'a Selection,
) -> impl Iterator<Item = (&'a str, &'a LocalModNode)> {
    snapshot
        .fixed
        .iter()
        .map(|fixed| (fixed.owner.as_str(), &fixed.nodes))
        .chain(
            selected
                .iter()
                .map(|(owner, candidate)| (owner.as_str(), &candidate.nodes)),
        )
        .flat_map(|(owner, nodes)| nodes.iter().map(move |node| (owner, node)))
}

pub(super) enum Analysis {
    Complete(Vec<DependencyEdge>),
    Project(String, Option<String>),
    Mod(String),
    Conflict(String),
}

use requirements::runtime_id;

fn check_runtime(
    snapshot: &Snapshot,
    mc: &str,
    id: &str,
    predicate: &serde_json::Value,
) -> Result<local_graph::RuntimeCheck, String> {
    let versions = snapshot
        .runtime
        .as_ref()
        .map(|runtime| requirements::Runtime {
            loader: &runtime.loader,
            loader_version: runtime.loader_version.as_deref(),
            java_major: runtime.java_major,
        });
    requirements::check(mc, versions, id, predicate)
}

pub(super) fn analyze(
    snapshot: &Snapshot,
    selected: &Selection,
    mc: &str,
) -> Result<Analysis, String> {
    let all: Vec<_> = owned_nodes(snapshot, selected).collect();
    let owners: HashMap<*const LocalModNode, &str> = all
        .iter()
        .map(|(owner, node)| (*node as *const LocalModNode, *owner))
        .collect();
    let input: Vec<_> = all.iter().map(|(_, node)| *node).collect();
    let runtime =
        |id: &str, predicate: &serde_json::Value| check_runtime(snapshot, mc, id, predicate);
    let nodes = match local_graph::select(&input, true, &snapshot.disabled_ids, &runtime)? {
        local_graph::Resolution::Selected(nodes) => nodes,
        local_graph::Resolution::Conflict(error) => return Ok(Analysis::Conflict(error)),
    };
    let nodes: Vec<_> = nodes
        .into_iter()
        .map(|node| {
            owners
                .get(&std::ptr::from_ref(node))
                .map(|owner| (*owner, node))
                .ok_or("Mod graph returned a node outside the current selection")
        })
        .collect::<Result<_, _>>()?;
    let mut edges = Vec::new();
    let mut missing = None;
    let mut available = BTreeMap::<&str, (&str, &LocalModNode)>::new();
    for &(owner, node) in &nodes {
        for id in &node.ids {
            available.insert(id, (owner, node));
        }
    }
    for (project, candidate) in selected {
        if snapshot.disabled.contains(project) {
            return Ok(Analysis::Conflict(format!(
                "required dependency {project} is disabled"
            )));
        }
        for dep in &candidate.dependencies {
            let status = provider_match(snapshot, selected, dep);
            if matches!(status, ProviderMatch::UnknownVersion) {
                return Err(format!(
                    "mod_resolution_unsupported: exact provider version is unknown for fixed project {}",
                    dep.project
                ));
            }
            let matches = matches!(status, ProviderMatch::Matches);
            if dep.incompatible {
                if matches {
                    return Ok(Analysis::Conflict(format!(
                        "incompatible provider dependency {}",
                        dep.project
                    )));
                }
                continue;
            }
            if snapshot.disabled.contains(&dep.project) {
                return Ok(Analysis::Conflict(format!(
                    "required dependency {} is disabled",
                    dep.project
                )));
            }
            if matches!(status, ProviderMatch::Mismatch) {
                return Ok(Analysis::Conflict(format!(
                    "exact version conflict for {}",
                    dep.project
                )));
            }
            if matches!(status, ProviderMatch::Absent) && missing.is_none() {
                missing = Some(Analysis::Project(dep.project.clone(), dep.exact.clone()));
            }
            edges.push(DependencyEdge {
                requester: project.clone(),
                dependency: dep.project.clone(),
                predicate: None,
                exact_version: dep.exact.clone(),
            });
        }
    }
    for &(owner, node) in &nodes {
        for (id, predicate) in &node.depends {
            if runtime_id(id) || id == "minecraft" {
                continue;
            }
            if let Some((provider, _)) = available.get(id.as_str()) {
                if *provider != owner
                    && *provider != loader_bundle::OWNER
                    && owner != loader_bundle::OWNER
                {
                    let predicate = Some(match predicate.as_str() {
                        Some(predicate) => predicate.to_string(),
                        None => serde_json::to_string(predicate).map_err(|e| e.to_string())?,
                    });
                    if predicate.as_ref().is_some_and(|p| p.len() > 4096) {
                        return Err(limit("predicate bytes"));
                    }
                    edges.push(DependencyEdge {
                        requester: owner.into(),
                        dependency: (*provider).into(),
                        predicate,
                        exact_version: None,
                    });
                }
            } else if missing.is_none() {
                missing = Some(Analysis::Mod(id.clone()));
            }
        }
        if edges.len() > MAX_EDGES {
            return Err(limit("graph edges"));
        }
    }
    if let Some(missing) = missing {
        return Ok(missing);
    }
    edges.sort_by(|a, b| {
        (&a.requester, &a.dependency, &a.predicate, &a.exact_version).cmp(&(
            &b.requester,
            &b.dependency,
            &b.predicate,
            &b.exact_version,
        ))
    });
    edges.dedup();
    Ok(Analysis::Complete(edges))
}

// Only mandatory top-level nodes can prove a conflict that adding another
// project cannot repair. Nested candidates must not produce learned clauses.
pub(super) fn mandatory_conflict(
    snapshot: &Snapshot,
    selected: &Selection,
    mc: &str,
) -> Option<(String, Vec<(String, String)>)> {
    let roots: Vec<_> = owned_nodes(snapshot, selected)
        .filter(|(_, node)| node.depth == 0)
        .collect();
    let clause = |owners: &[&str]| -> Option<Vec<(String, String)>> {
        let mut clause = Vec::new();
        for &owner in owners {
            if let Some(candidate) = selected.get(owner) {
                clause.push((owner.to_string(), candidate.install.version_id.clone()?));
            }
        }
        clause.sort();
        clause.dedup();
        Some(clause)
    };
    let mut providers = BTreeMap::new();
    for &(owner, node) in &roots {
        for id in &node.ids {
            if let Some((other, _)) = providers.insert(id, (owner, node)) {
                return Some((
                    format!("duplicate mandatory Mod identity {id}"),
                    clause(&[owner, other])?,
                ));
            }
        }
    }
    for &(owner, node) in &roots {
        for (id, predicate) in &node.depends {
            if matches!(
                check_runtime(snapshot, mc, id, predicate),
                Ok(local_graph::RuntimeCheck::Matches(false))
            ) || snapshot.disabled_ids.contains(id)
            {
                return Some((
                    format!("mandatory Mod runtime/disabled dependency conflict for {id}"),
                    clause(&[owner])?,
                ));
            }
            if let Some(&(provider, provided)) = providers.get(id)
                && local_predicate_matches(provided.version.as_deref(), predicate) == Ok(false)
            {
                return Some((
                    format!("mandatory Mod dependency conflict for {id}"),
                    clause(&[owner, provider])?,
                ));
            }
        }
        for (id, predicate) in &node.incompatible {
            if matches!(
                check_runtime(snapshot, mc, id, predicate),
                Ok(local_graph::RuntimeCheck::Matches(true))
            ) {
                return Some((
                    format!("mandatory Mod breaks runtime {id}"),
                    clause(&[owner])?,
                ));
            }
            if let Some(&(provider, provided)) = providers.get(id)
                && local_predicate_matches(provided.version.as_deref(), predicate) == Ok(true)
            {
                return Some((
                    format!("mandatory Mod breaks dependency {id}"),
                    clause(&[owner, provider])?,
                ));
            }
        }
    }
    for (owner, candidate) in selected {
        for dependency in &candidate.dependencies {
            if !dependency.incompatible && snapshot.disabled.contains(&dependency.project) {
                return Some((
                    format!("required dependency {} is disabled", dependency.project),
                    clause(&[owner])?,
                ));
            }
            // Missing or unknown versions cannot prove a permanent conflict.
            let reason = match provider_match(snapshot, selected, dependency) {
                ProviderMatch::Matches if dependency.incompatible => {
                    "incompatible provider dependency"
                }
                ProviderMatch::Mismatch if !dependency.incompatible => "exact version conflict for",
                _ => continue,
            };
            return Some((
                format!("{reason} {}", dependency.project),
                clause(&[owner, &dependency.project])?,
            ));
        }
    }
    None
}
