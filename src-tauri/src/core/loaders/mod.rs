pub mod fabric;
pub mod forge;
pub mod neoforge;
pub mod quilt;

use super::{java::selection::Overrides, manifest::VersionJson, paths::LauncherPaths};

pub async fn apply(
    vanilla: VersionJson,
    loader: &str,
    version: Option<&str>,
    paths: &LauncherPaths,
    overrides: &Overrides,
    legacy_java: Option<&str>,
) -> Result<VersionJson, String> {
    let required = |name: &str| {
        version
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| format!("loader_version is required to launch {name}"))
    };
    match loader {
        "vanilla" => Ok(vanilla),
        "fabric" => fabric::build_fabric_version_json(&vanilla, required("Fabric")?, paths).await,
        "quilt" => quilt::build_quilt_version_json(&vanilla, required("Quilt")?, paths).await,
        "neoforge" => {
            neoforge::build_neoforge_version_json(
                &vanilla,
                required("NeoForge")?,
                paths,
                overrides,
                legacy_java,
            )
            .await
        }
        "forge" => {
            forge::build_forge_version_json(
                &vanilla,
                required("Forge")?,
                paths,
                overrides,
                legacy_java,
            )
            .await
        }
        _ => Err("Unsupported Minecraft loader".to_string()),
    }
}

// Installer metadata is version-specific, unlike the daily release index.
fn loader_json_is_fresh(path: &std::path::Path) -> bool {
    const TTL: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);
    path.metadata()
        .and_then(|meta| meta.modified())
        .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age < TTL))
}

// Forge family ordering: compare numeric parts with missing components padded by zero.
fn version_cmp_desc(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| {
        s.split(['.', '-'])
            .filter_map(|p| p.parse::<u64>().ok())
            .collect::<Vec<_>>()
    };
    let pa = parse(a);
    let pb = parse(b);
    for i in 0..pa.len().max(pb.len()) {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        if va != vb {
            return vb.cmp(&va);
        }
    }
    std::cmp::Ordering::Equal
}
