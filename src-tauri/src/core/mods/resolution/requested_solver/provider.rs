//! Modrinth boundary: identities, verified artifacts and provider dependencies.
use super::super::{
    ModrinthFile, ModrinthVersion, PendingModInstall, check_mod_jar_structure, collect_local_mods,
    download_mod_bytes, existing_mods, fetch_modrinth_version_by_id, has_upstream_digest,
    inspect_mod_path, is_safe_filename, read_mod_bytes_in, select_compatible_file,
    supports_dependency_validation, verify_mod_bytes,
};
use super::verified_downloads;
use super::{
    Candidate, MAX_CANDIDATES, MAX_EDGES, MAX_NODES, MAX_PREPARED_BYTES, MAX_PROJECTS,
    ProjectDependency, Source, compatible_candidate_window, limit, valid_project,
};
use std::{collections::BTreeMap, path::Path, sync::Arc};

enum Artifact {
    Local(Vec<u8>),
    Download(Vec<u8>),
    Checked(Arc<verified_downloads::Checked>),
}
pub(super) struct Provider<'a> {
    client: reqwest::Client,
    game_dir: &'a Path,
    mc: &'a str,
    loader: &'a str,
    roots: BTreeMap<String, Vec<ModrinthVersion>>,
    prefetched: BTreeMap<verified_downloads::Key, Result<Artifact, String>>,
    exact: BTreeMap<String, ModrinthVersion>,
    prepared: BTreeMap<(String, String), Option<Arc<Candidate>>>,
    aliases: BTreeMap<String, Vec<String>>,
    bytes: u64,
    truncated: bool,
}

impl<'a> Provider<'a> {
    pub(super) fn new(
        game_dir: &'a Path,
        mc_version: &'a str,
        loader: &'a str,
    ) -> Result<Self, String> {
        let client = crate::http::builder()?
            .user_agent("HikyouAirplane/1.0")
            .timeout(std::time::Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            game_dir,
            mc: mc_version,
            loader,
            roots: BTreeMap::new(),
            prefetched: BTreeMap::new(),
            exact: BTreeMap::new(),
            prepared: BTreeMap::new(),
            aliases: BTreeMap::new(),
            bytes: 0,
            truncated: false,
        })
    }

    async fn artifact(&self, file: &ModrinthFile) -> Result<Artifact, String> {
        let reservation = file.size.unwrap_or(crate::core::mods::files::MAX_MOD_BYTES);
        if reservation > MAX_PREPARED_BYTES.saturating_sub(self.bytes) {
            return Err(limit("prepared bytes"));
        }
        if let Some(dir) = existing_mods(self.game_dir)?
            && inspect_mod_path(&dir, Path::new(&file.filename))?.is_some()
        {
            let bytes = read_mod_bytes_in(&dir, &file.filename)?;
            if verify_mod_bytes(&bytes, &file.hashes, file.size).is_ok() {
                return Ok(Artifact::Local(bytes));
            }
        }
        let url = url::Url::parse(&file.url).map_err(|_| "invalid provider artifact URL")?;
        if url.scheme() != "https"
            || url.host_str() != Some("cdn.modrinth.com")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("untrusted provider artifact URL".into());
        }
        if let Some(hit) = verified_downloads::lookup(file, self.loader) {
            return Ok(Artifact::Checked(hit));
        }
        #[cfg(test)]
        let start = std::time::Instant::now();
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|_| "provider artifact download failed")?;
        let bytes = download_mod_bytes(response, file.size).await?;
        #[cfg(test)]
        eprintln!("CDN: {} bytes in {:?}", bytes.len(), start.elapsed());
        verify_mod_bytes(&bytes, &file.hashes, file.size)?;
        Ok(Artifact::Download(bytes))
    }

    async fn prefetch_roots(&mut self) {
        use futures::{StreamExt, stream};
        let mut batch = BTreeMap::new();
        let mut remaining = 64 * 1024 * 1024u64;
        for (project, versions) in &self.roots {
            let Some(v) = versions.iter().find(|v| {
                crate::core::mods::modrinth::is_exact_modrinth_match(v, self.mc, self.loader)
            }) else {
                return;
            };
            if v.project_id.as_ref() != Some(project) || !v.id.as_deref().is_some_and(valid_project)
            {
                return;
            }
            let Some(file) = select_compatible_file(v, self.mc) else {
                return;
            };
            let Some(hash) = verified_downloads::key(file) else {
                continue;
            };
            let Some(size) = file.size.filter(|s| *s > 0 && *s <= remaining) else {
                continue;
            };
            if is_safe_filename(&file.filename)
                && file.filename.ends_with(".jar")
                && has_upstream_digest(file)
            {
                remaining -= size;
                batch.insert(hash, file.clone());
            }
        }
        let provider = &*self;
        self.prefetched = stream::iter(batch)
            .map(|(hash, file)| async move { (hash, provider.artifact(&file).await) })
            .buffer_unordered(4)
            .collect()
            .await;
    }

    async fn dependencies(
        &mut self,
        version: &ModrinthVersion,
    ) -> Result<Vec<ProjectDependency>, String> {
        let mut dependencies = Vec::new();
        if version.dependencies.len() > MAX_EDGES {
            return Err(limit("provider dependencies"));
        }
        for dep in &version.dependencies {
            match dep.dependency_type.as_str() {
                "optional" | "embedded" => continue,
                "required" | "incompatible" => {}
                _ => return Err("unsupported provider dependency kind".into()),
            }
            let mut pid = dep.project_id.clone();
            if let Some(exact) = &dep.version_id {
                let resolved = self.exact_version(exact).await?;
                if pid
                    .as_ref()
                    .is_some_and(|pid| Some(pid) != resolved.project_id.as_ref())
                {
                    return Err("provider dependency version project mismatch".into());
                }
                pid = resolved.project_id;
            }
            let project = pid
                .filter(|id| valid_project(id))
                .ok_or("provider dependency project missing or invalid")?;
            dependencies.push(ProjectDependency {
                project,
                exact: dep.version_id.clone(),
                incompatible: dep.dependency_type == "incompatible",
            });
        }
        dependencies.sort_by(|a, b| {
            (&a.project, &a.exact, a.incompatible).cmp(&(&b.project, &b.exact, b.incompatible))
        });

        Ok(dependencies)
    }

    async fn exact_version(&mut self, id: &str) -> Result<ModrinthVersion, String> {
        if !valid_project(id) {
            return Err("invalid provider version identity".into());
        }
        if let Some(version) = self.exact.get(id) {
            return Ok(version.clone());
        }
        if self.exact.len() >= MAX_PROJECTS * MAX_CANDIDATES {
            return Err(limit("exact versions"));
        }
        let version = fetch_modrinth_version_by_id(&self.client, id).await?;
        self.exact.insert(id.into(), version.clone());
        Ok(version)
    }
}

impl Source for Provider<'_> {
    async fn warm_roots(
        &mut self,
        roots: &std::collections::BTreeSet<String>,
    ) -> Result<(), String> {
        self.roots =
            crate::core::mods::catalog::root_catalogs(roots.clone(), self.mc, self.loader).await?;
        self.prefetch_roots().await;
        Ok(())
    }

    fn truncated_catalog(&self) -> bool {
        self.truncated
    }
    async fn versions(
        &mut self,
        project: &str,
        exact: Option<&str>,
    ) -> Result<Vec<ModrinthVersion>, String> {
        if !valid_project(project) {
            return Err("invalid provider project identity".into());
        }
        let versions = if let Some(id) = exact {
            vec![self.exact_version(id).await?]
        } else if let Some(versions) = self.roots.remove(project) {
            versions
        } else {
            crate::core::mods::catalog::versions(project, Some(self.mc), self.loader).await?
        };
        for version in &versions {
            if version.project_id.as_deref() != Some(project)
                || !version.id.as_deref().is_some_and(valid_project)
            {
                return Err("provider version project/identity mismatch".into());
            }
        }
        let (versions, truncated) = compatible_candidate_window(versions, self.mc, self.loader);
        self.truncated |= truncated;
        Ok(versions)
    }

    async fn prepare(
        &mut self,
        project: &str,
        version: &ModrinthVersion,
    ) -> Result<Option<Arc<Candidate>>, String> {
        let id = version
            .id
            .as_deref()
            .ok_or("provider version identity missing")?;
        let key = (project.to_string(), id.to_string());
        if let Some(candidate) = self.prepared.get(&key) {
            return Ok(candidate.clone());
        }
        if self.prepared.len() >= MAX_PROJECTS * MAX_CANDIDATES {
            return Err(limit("prepared candidates"));
        }
        let Some(file) = select_compatible_file(version, self.mc).cloned() else {
            return Ok(None);
        };
        if !is_safe_filename(&file.filename)
            || !file.filename.ends_with(".jar")
            || !has_upstream_digest(&file)
        {
            return Err("provider artifact has unsafe filename or no supported digest".into());
        }
        let artifact = if let Some(cached) =
            verified_downloads::key(&file).and_then(|k| self.prefetched.remove(&k))
        {
            cached?
        } else {
            self.artifact(&file).await?
        };
        let (bytes, checked, downloaded) = match artifact {
            Artifact::Local(bytes) => (bytes, None, false),
            Artifact::Download(bytes) => (bytes, None, true),
            Artifact::Checked(hit) => (hit.bytes.to_vec(), Some(hit.nodes.clone()), false),
        };
        self.bytes = self
            .bytes
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| limit("prepared bytes"))?;
        if self.bytes > MAX_PREPARED_BYTES {
            return Err(limit("prepared bytes"));
        }
        let nodes = if let Some(nodes) = checked {
            nodes
        } else {
            let started = std::time::Instant::now();
            let mut nodes = Vec::new();
            let inspected = check_mod_jar_structure(&file.filename, &bytes).and_then(|()| {
                if supports_dependency_validation(self.loader) {
                    collect_local_mods(&file.filename, &bytes, self.loader, 0, &mut nodes)?;
                    if nodes.is_empty() {
                        return Err("no client Mod metadata".to_string());
                    }
                }
                Ok(())
            });
            if let Err(error) = inspected {
                log::debug!("[mods] Rejected provider candidate {project}/{id}: {error}");
                self.prepared.insert(key, None);
                return Ok(None);
            }
            if downloaded {
                verified_downloads::remember(&file, &bytes, self.loader, &nodes);
            }
            #[cfg(test)]
            eprintln!("Inspection: {:?}", started.elapsed());
            log::debug!("[mods] archive inspection {:?}", started.elapsed());
            nodes
        };
        let dependencies = self.dependencies(version).await?;
        let candidate = Arc::new(Candidate {
            install: PendingModInstall {
                project_id: project.into(),
                filename: file.filename,
                size_bytes: bytes.len() as u64,
                bytes: Some(bytes),
                version_id: version.id.clone(),
                version_number: Some(version.version_number.clone()),
                hashes: file.hashes,
                advertised_size: file.size,
                game_versions: version.game_versions.clone(),
                loaders: version.loaders.clone(),
            },
            nodes,
            dependencies,
        });
        self.prepared.insert(key, Some(candidate.clone()));
        Ok(Some(candidate))
    }

    async fn projects_for_mod(&mut self, id: &str) -> Result<Vec<String>, String> {
        if let Some(projects) = self.aliases.get(id) {
            return Ok(projects.clone());
        }
        if !valid_project(id) {
            return Err("unsupported required mod identity".into());
        }
        if self.aliases.len() >= MAX_NODES {
            return Err(limit("mod aliases"));
        }
        // Resolve canonical IDs, not search hits with unverified artifact downloads.
        // A guessed slug is only a hint: the selected JAR must actually provide id.
        let mut projects = Vec::new();
        let slugs = crate::core::mods::modrinth::modrinth_slug_candidates_for_mod_id(id);
        if slugs.len() > 32 {
            return Err(limit("project aliases"));
        }
        for slug in slugs {
            let Some(project) = crate::core::mods::catalog::project_id(&slug).await? else {
                continue;
            };
            if !projects.contains(&project) {
                projects.push(project);
            }
        }
        self.aliases.insert(id.into(), projects.clone());
        Ok(projects)
    }
}
