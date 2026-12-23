//! Resolve and stage direct server releases. Only a live boot verifies the complete mod set.
use crate::core::{loaders::fabric, mods::catalog};
use serde::Serialize;
use std::collections::BTreeMap;

pub(super) const SERVER_MODS: [(&str, &str); 7] = [
    ("xGdtZczs", "Polymer"),
    ("P7dR8mSH", "Fabric API"),
    ("gvQqBUqZ", "Lithium"),
    ("uXXizFIs", "FerriteCore"),
    ("fQEb0iXm", "Krypton"),
    ("QwxR6Gcd", "Debugify"),
    ("l6YH9Als", "spark"),
];

#[derive(Serialize)]
pub struct Plan {
    minecraft: String,
    loader: Option<String>,
    releases: BTreeMap<String, String>,
    missing: Vec<String>,
}

impl Plan {
    pub(super) fn complete(&self) -> bool {
        self.loader.is_some() && self.missing.is_empty() && self.releases.len() == SERVER_MODS.len()
    }
}

pub async fn inspect(mc: &str) -> Result<Plan, String> {
    resolve(mc).await.map(|(plan, _)| plan)
}

async fn resolve(
    mc: &str,
) -> Result<
    (
        Plan,
        BTreeMap<String, crate::core::mods::modrinth::ModrinthFile>,
    ),
    String,
> {
    let mut files = BTreeMap::new();
    crate::core::groups::validate_version(mc)?;
    let projects = SERVER_MODS.iter().map(|(id, _)| id.to_string()).collect();
    let (loaders, versions) = tokio::try_join!(
        fabric::fetch_loader_versions(mc),
        catalog::root_catalogs(projects, mc, "fabric")
    )?;
    let mut plan = Plan {
        minecraft: mc.into(),
        loader: loaders.into_iter().find(|l| l.stable).map(|l| l.version),
        releases: BTreeMap::new(),
        missing: vec![],
    };
    if plan.loader.is_none() {
        plan.missing.push("Fabric Loader".into());
    }
    for (id, name) in SERVER_MODS {
        let candidates = versions.get(id).ok_or("fabric_catalog_missing")?;
        match candidates
            .iter()
            .find(|v| catalog::fabric_release(id, v, mc))
        {
            Some(release) => {
                let file = crate::core::mods::modrinth::select_compatible_file(release, mc)
                    .ok_or("fabric_file_missing")?;
                files.insert(id.into(), file.clone());
                plan.releases
                    .insert(id.into(), release.id.clone().ok_or("fabric_id_missing")?);
            }
            None => plan.missing.push(name.into()),
        }
    }
    Ok((plan, files))
}

pub async fn stage_mods(mc: &str, destination: &std::path::Path) -> Result<Plan, String> {
    use super::paper;
    let (plan, files) = resolve(mc).await?;
    if !plan.missing.is_empty() {
        return Err(format!("fabric_incomplete: {:?}", plan.missing));
    }
    std::fs::create_dir(destination).map_err(|e| e.to_string())?;
    let staging = tempfile::tempdir_in(destination).map_err(|e| e.to_string())?;
    for (project, file) in files {
        if !file.url.starts_with("https://cdn.modrinth.com/data/") {
            return Err("fabric_untrusted_origin".into());
        }
        paper::download_verified(
            &file.url,
            &staging.path().join(format!("{project}.jar")),
            file.size.ok_or("fabric_size_missing")?,
            paper::plugin_limit(),
            paper::Digest512Or256::Sha512(file.hashes.get("sha512").ok_or("fabric_hash_missing")?),
        )
        .await?;
    }
    std::fs::rename(staging.path(), destination.join("mods")).map_err(|e| e.to_string())?;
    super::super::atomic_file::write(
        &destination.join("plan.json"),
        &serde_json::to_vec(&plan).map_err(|e| e.to_string())?,
    )?;
    Ok(plan)
}

#[cfg(test)]
#[tokio::test]
#[ignore = "queries Fabric and Modrinth catalogs"]
async fn live_server_plan() -> Result<(), String> {
    let mc = std::env::var("HIKYOU_TEST_MC_VERSION").map_err(|e| e.to_string())?;
    let plan = inspect(&mc).await?;
    assert_eq!(
        plan.releases.len() + plan.missing.len(),
        SERVER_MODS.len() + usize::from(plan.loader.is_none())
    );
    eprintln!(
        "Fabric {mc} loader {:?}, available {}, missing {:?}",
        plan.loader,
        plan.releases.len(),
        plan.missing
    );
    Ok(())
}
