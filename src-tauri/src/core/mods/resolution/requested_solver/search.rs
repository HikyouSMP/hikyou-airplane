//! Read-only backtracking. Catalogs belong to one search, never to a branch.
use super::constraints::{Analysis, analyze, mandatory_conflict};
use super::{
    DependencyEdge, MAX_CANDIDATES, MAX_PROJECTS, MAX_STATES, ModrinthVersion, Selection, Snapshot,
    Source, limit,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    pin::Pin,
    sync::Arc,
};

enum Step {
    Complete(Vec<DependencyEdge>),
    Project(String, Option<String>),
    Providers(String, Vec<String>),
    Conflict(String),
}

pub(super) struct Search<'a, S> {
    source: &'a mut S,
    snapshot: &'a Snapshot,
    mc: &'a str,
    pub(super) states: usize,
    last_conflict: String,
    uncertain: Option<String>,
    catalogs: BTreeMap<String, Arc<[ModrinthVersion]>>,
    pub(super) nogoods: BTreeSet<Vec<(String, String)>>,
}

type SearchResult = Result<Option<(Selection, Vec<DependencyEdge>)>, String>;
type SearchFuture<'a> = Pin<Box<dyn Future<Output = SearchResult> + Send + 'a>>;

impl<'ctx, S: Source + Send> Search<'ctx, S> {
    pub(super) fn new(source: &'ctx mut S, snapshot: &'ctx Snapshot, mc: &'ctx str) -> Self {
        Self {
            source,
            snapshot,
            mc,
            states: 0,
            last_conflict: String::new(),
            uncertain: None,
            catalogs: BTreeMap::new(),
            nogoods: BTreeSet::new(),
        }
    }

    fn excluded(&self, selected: &Selection, project: &str, version: &ModrinthVersion) -> bool {
        self.nogoods.iter().any(|clause| {
            clause.iter().all(|(owner, id)| {
                if owner == project {
                    version.id.as_ref() == Some(id)
                } else {
                    selected
                        .get(owner)
                        .is_some_and(|c| c.install.version_id.as_ref() == Some(id))
                }
            })
        })
    }

    // Exact pins may be outside the newest-version window. Never satisfy them
    // by filtering a truncated catalog or cache them as a complete catalog.
    pub(super) async fn versions(
        &mut self,
        project: &str,
        exact: Option<&str>,
    ) -> Result<Arc<[ModrinthVersion]>, String> {
        if exact.is_none() {
            if let Some(found) = self.catalogs.get(project) {
                return Ok(found.clone());
            }
            if self.catalogs.len() >= MAX_PROJECTS {
                return Err(limit("projects"));
            }
        }
        let versions = self.source.versions(project, exact).await?;
        if versions.len() > MAX_CANDIDATES {
            return Err(limit("candidates per project"));
        }
        let versions: Arc<[_]> = versions.into();
        if exact.is_none() {
            self.catalogs.insert(project.into(), versions.clone());
        }
        Ok(versions)
    }

    async fn next_step(
        &mut self,
        selected: &Selection,
        analysis: Analysis,
    ) -> Result<Step, String> {
        // Exact provider constraints precede roots; guessed aliases come last.
        let pending = match analysis {
            Analysis::Conflict(error) => return Ok(Step::Conflict(error)),
            Analysis::Project(project, exact) => return Ok(Step::Project(project, exact)),
            Analysis::Complete(edges) => Step::Complete(edges),
            Analysis::Mod(id) => Step::Providers(id, Vec::new()),
        };
        let mut fewest = MAX_CANDIDATES + 1;
        let mut next = None;
        for project in &self.snapshot.roots {
            if selected.contains_key(project) {
                continue;
            }
            let versions = self.versions(project, None).await?;
            let available = versions
                .iter()
                .filter(|v| !self.excluded(selected, project, v))
                .count();
            if available == 0 {
                return Ok(Step::Conflict(format!(
                    "no compatible candidate for required project {project}"
                )));
            }
            if available < fewest {
                fewest = available;
                next = Some(project);
            }
        }
        if let Some(root) = next {
            return Ok(Step::Project(root.clone(), None));
        }
        let Step::Providers(id, _) = pending else {
            return Ok(pending);
        };
        let projects: Vec<_> = self
            .source
            .projects_for_mod(&id)
            .await?
            .into_iter()
            .filter(|p| !selected.contains_key(p) && !self.snapshot.pinned.contains_key(p))
            .collect();
        if projects.is_empty() {
            self.uncertain.get_or_insert_with(|| {
                format!("mod_resolution_unsupported: no verified provider mapping for {id}")
            });
            return Ok(Step::Conflict(format!("unresolved required Mod {id}")));
        }
        Ok(Step::Providers(id, projects))
    }

    pub(super) async fn resolve(
        mut self,
        loader: &str,
    ) -> Result<(Selection, Vec<DependencyEdge>), String> {
        let result = self.solve(BTreeMap::new()).await;
        log::debug!(
            "[mods] Resolution for Minecraft {}/{loader}: states={}, requested={}, learned_conflicts={}",
            self.mc,
            self.states,
            self.snapshot.roots.len(),
            self.nogoods.len()
        );
        let Some((selected, edges)) = result? else {
            if self.source.truncated_catalog() {
                return Err(limit("newest compatible candidate window"));
            }
            if let Some(error) = self.uncertain {
                return Err(error);
            }
            return Err(format!(
                "mod_resolution_unsatisfiable: {}; all requested roots retained",
                self.last_conflict
            ));
        };

        Ok((selected, edges))
    }

    pub(super) fn solve<'a>(&'a mut self, selected: Selection) -> SearchFuture<'a> {
        Box::pin(async move {
            tokio::task::yield_now().await;
            self.states += 1;
            if self.states > MAX_STATES || selected.len() > MAX_PROJECTS {
                let kind = if selected.len() > MAX_PROJECTS {
                    "projects"
                } else {
                    "search states"
                };
                return Err(format!(
                    "{}; states={}; projects={}; roots={}",
                    limit(kind),
                    self.states,
                    selected.len(),
                    self.snapshot.roots.len()
                ));
            }
            let analysis = match analyze(self.snapshot, &selected, self.mc) {
                Ok(analysis) => analysis,
                Err(error) if error.starts_with("mod_resolution_limit:") => return Err(error),
                Err(error) => {
                    self.uncertain.get_or_insert(error);
                    return Ok(None);
                }
            };
            let (choices, required_mod) = match self.next_step(&selected, analysis).await? {
                Step::Complete(edges) => return Ok(Some((selected, edges))),
                Step::Conflict(error) => {
                    self.last_conflict = error;
                    return Ok(None);
                }
                Step::Project(project, exact) => (vec![(project, exact)], None),
                Step::Providers(id, projects) => {
                    (projects.into_iter().map(|p| (p, None)).collect(), Some(id))
                }
            };
            for (project, exact) in choices {
                if self.snapshot.disabled.contains(&project) {
                    self.last_conflict = format!("required dependency {project} is disabled");
                    continue;
                }
                let versions = self.versions(&project, exact.as_deref()).await?;
                for version in versions.iter() {
                    if self.excluded(&selected, &project, version) {
                        continue;
                    }
                    if exact
                        .as_ref()
                        .is_some_and(|id| version.id.as_ref() != Some(id))
                    {
                        continue;
                    }
                    let Some(candidate) = self.source.prepare(&project, version).await? else {
                        continue;
                    };
                    if required_mod
                        .as_ref()
                        .is_some_and(|id| !candidate.nodes.iter().any(|node| node.ids.contains(id)))
                    {
                        self.last_conflict = format!(
                            "candidate for {project} does not provide the required Mod identity"
                        );
                        continue;
                    }
                    let filename = &candidate.install.filename;
                    if !self.snapshot.allows_destination(&project, filename)
                        || selected
                            .values()
                            .any(|c| c.install.filename.eq_ignore_ascii_case(filename))
                    {
                        self.last_conflict =
                            format!("candidate for {project} would overwrite another root");
                        continue;
                    }
                    let mut branch = selected.clone();
                    branch.insert(project.clone(), candidate);
                    if let Some((reason, clause)) =
                        mandatory_conflict(self.snapshot, &branch, self.mc)
                    {
                        self.last_conflict = reason;
                        self.nogoods.insert(clause);
                        continue;
                    }
                    if let Some(solution) = self.solve(branch).await? {
                        return Ok(Some(solution));
                    }
                }
                if self.last_conflict.is_empty() {
                    self.last_conflict =
                        format!("no compatible candidate for required project {project}");
                }
            }
            Ok(None)
        })
    }
}
