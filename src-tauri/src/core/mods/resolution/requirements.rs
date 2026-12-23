use super::{
    check_runtime_version_known, local_graph::RuntimeCheck, local_minecraft_predicate_matches,
    local_predicate_matches,
};
use serde_json::Value;

pub(super) struct Runtime<'a> {
    pub loader: &'a str,
    pub loader_version: Option<&'a str>,
    pub java_major: Option<u32>,
}

pub(super) fn runtime_id(id: &str) -> bool {
    matches!(
        id,
        "java" | "fabricloader" | "fabric-loader" | "quilt_loader" | "quilt-loader"
    )
}

pub(super) fn check(
    mc: &str,
    runtime: Option<Runtime<'_>>,
    id: &str,
    predicate: &Value,
) -> Result<RuntimeCheck, String> {
    if id == "minecraft" {
        return local_minecraft_predicate_matches(mc, predicate).map(RuntimeCheck::Matches);
    }
    if !runtime_id(id) {
        return Ok(RuntimeCheck::NotRuntime);
    }
    let Some(runtime) = runtime else {
        return Ok(RuntimeCheck::Unchecked);
    };
    let java;
    let version = match id {
        "java" => {
            java = runtime.java_major.map(|v| v.to_string());
            java.as_deref()
        }
        "quilt_loader" | "quilt-loader" if runtime.loader != "quilt" => {
            return Ok(RuntimeCheck::Matches(false));
        }
        _ => runtime.loader_version,
    };
    check_runtime_version_known(id, version, predicate)?;
    local_predicate_matches(version, predicate).map(RuntimeCheck::Matches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_versions_are_distinct_from_unchecked_and_local_dependencies() {
        let predicate = serde_json::json!(">=21");
        let runtime = Runtime {
            loader: "fabric",
            loader_version: None,
            java_major: None,
        };
        assert!(check("26.3", Some(runtime), "java", &predicate).is_err());
        assert!(matches!(
            check("26.3", None, "java", &predicate),
            Ok(RuntimeCheck::Unchecked)
        ));
        assert!(matches!(
            check("26.3", None, "sodium", &predicate),
            Ok(RuntimeCheck::NotRuntime)
        ));
    }
}
