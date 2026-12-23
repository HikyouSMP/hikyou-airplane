//! Mojang バージョンマニフェストの取得とキャッシュ管理

use crate::core::api_cache::{self, ReadMode};
use crate::core::paths::LauncherPaths;
use serde::{Deserialize, Serialize};

const MANIFEST_URL: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";
const VERSION_JSON_LIMIT: usize = 8 * 1024 * 1024;

// ────────────────────────────────────────────────────────────────────────────
// 型定義
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: VersionType,
    pub url: String,
    pub sha1: String,
    pub time: Option<String>,
    #[serde(rename = "releaseTime")]
    pub release_time: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum VersionType {
    Release,
    Snapshot,
    OldBeta,
    OldAlpha,
}

/// 特定バージョンのJSONから必要な情報
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(rename = "javaVersion")]
    pub java_version: Option<JavaVersion>,
    pub libraries: Vec<Library>,
    #[serde(rename = "assetIndex")]
    pub asset_index: AssetIndex,
    pub assets: String,
    pub downloads: VersionDownloads,
    /// 1.13+ の新形式引数
    pub arguments: Option<Arguments>,
    /// 1.12以前の旧形式引数 (スペース区切りの文字列)
    #[serde(rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    /// Publisher-provided logging configuration, also present on modern releases.
    pub logging: Option<LoggingConfig>,
}

/// バージョン JSON の logging フィールド
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LoggingConfig {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LoggingClient {
    /// JVM 引数テンプレート。例: "-Dlog4j.configurationFile=${path}"
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LoggingFile {
    pub id: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

/// バージョン JSON の arguments フィールド
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<ArgumentValue>,
    #[serde(default)]
    pub jvm: Vec<ArgumentValue>,
}

impl Arguments {
    /// Only the official multiplayer binding. Do not enable the separate
    /// Quick Play history file or forward arbitrary feature-gated arguments.
    pub(crate) fn multiplayer_quick_play(&self) -> Option<&[String]> {
        self.game.iter().find_map(|arg| {
            let ArgumentValue::Conditional(arg) = arg else {
                return None;
            };
            let [rule] = arg.rules.as_slice() else {
                return None;
            };
            let features = rule.features.as_ref()?;
            let StringOrVec::Multiple(binding) = &arg.value else {
                return None;
            };
            (rule.os.is_none()
                && matches!(rule.action, RuleAction::Allow)
                && features.len() == 1
                && features.get("is_quick_play_multiplayer") == Some(&true)
                && binding == &["--quickPlayMultiplayer", "${quickPlayMultiplayer}"])
                .then_some(binding.as_slice())
        })
    }
}

/// 引数要素: 単純な文字列か、ルール付き条件引数
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(untagged)]
pub enum ArgumentValue {
    Simple(String),
    Conditional(ConditionalArgument),
}

/// ルール付き条件引数 (デモモード、カスタム解像度など)
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConditionalArgument {
    pub rules: Vec<LibraryRule>,
    pub value: StringOrVec,
}

/// 条件引数の値: 単一または複数文字列
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(untagged)]
pub enum StringOrVec {
    Single(String),
    Multiple(Vec<String>),
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct JavaVersion {
    pub component: String,
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibraryDownloads>,
    pub rules: Option<Vec<LibraryRule>>,
    /// natives classifierのOS別マッピング
    /// 例: {"windows": "natives-windows", "osx": "natives-osx"}
    pub natives: Option<std::collections::HashMap<String, String>>,
    /// extractフィールド (除外パターンなど、基本無視でOK)
    pub extract: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LibraryRule {
    pub action: RuleAction,
    pub os: Option<OsRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<std::collections::BTreeMap<String, bool>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Disallow,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OsRule {
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LibraryDownloads {
    pub artifact: Option<LibraryArtifact>,
    /// ネイティブライブラリのclassifier別ダウンロード情報
    /// 例: {"natives-windows": {...}, "natives-linux": {...}}
    pub classifiers: Option<std::collections::HashMap<String, LibraryArtifact>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LibraryArtifact {
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AssetIndex {
    pub id: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VersionDownloads {
    pub client: DownloadEntry,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DownloadEntry {
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

impl Library {
    pub fn is_allowed_on_current_os(&self) -> bool {
        let rules = match &self.rules {
            None => return true,
            Some(r) => r,
        };

        let current_os = match std::env::consts::OS {
            "windows" => "windows",
            "macos" => "osx",
            "linux" => "linux",
            _ => return true,
        };

        let has_allow_rule = rules.iter().any(|r| matches!(r.action, RuleAction::Allow));
        let mut allowed = !has_allow_rule;

        for rule in rules {
            let os_matches = rule
                .os
                .as_ref()
                .and_then(|os| os.name.as_deref())
                .map(|name| name == current_os)
                .unwrap_or(true);

            match rule.action {
                RuleAction::Allow => {
                    if os_matches {
                        allowed = true;
                    }
                }
                RuleAction::Disallow => {
                    if os_matches {
                        allowed = false;
                    }
                }
            }
        }

        allowed
    }

    /// 現在の OS 向け natives classifier 名を返す
    /// 例: Windows なら "natives-windows"
    pub fn native_classifier(&self) -> Option<&str> {
        let natives = self.natives.as_ref()?;
        let os_key = match std::env::consts::OS {
            "windows" => "windows",
            "macos" => "osx",
            "linux" => "linux",
            _ => return None,
        };
        natives.get(os_key).map(|s| s.as_str())
    }

    /// 現在の OS 向け natives JAR のダウンロード情報を返す
    pub fn native_artifact(&self) -> Option<&LibraryArtifact> {
        let classifier = self.native_classifier()?;
        self.downloads
            .as_ref()?
            .classifiers
            .as_ref()?
            .get(classifier)
    }
}

// ────────────────────────────────────────────────────────────────────────────
// 公開関数
// ────────────────────────────────────────────────────────────────────────────

async fn load_manifest(paths: &LauncherPaths, mode: ReadMode) -> Result<VersionManifest, String> {
    api_cache::document(
        "mojang-manifest",
        &paths.versions().join("version_manifest_v2.json"),
        mode,
        fetch_manifest_from_api(),
    )
    .await
}

pub async fn fetch_manifest(paths: &LauncherPaths) -> Result<VersionManifest, String> {
    load_manifest(paths, ReadMode::PreferLocal).await
}

pub async fn current_manifest(paths: &LauncherPaths) -> Result<VersionManifest, String> {
    load_manifest(paths, ReadMode::IfDue).await
}

pub async fn refresh_manifest(paths: &LauncherPaths) -> Result<VersionManifest, String> {
    load_manifest(paths, ReadMode::Manual).await
}

pub async fn fetch_version_json(
    entry: &VersionEntry,
    paths: &LauncherPaths,
) -> Result<VersionJson, String> {
    let digest = crate::core::manifest_artifact::digest(&entry.sha1)?;
    let root = crate::core::managed_fs::root_or_create(&paths.root())?;
    let bytes = crate::core::manifest_artifact::load(
        &root,
        &version_object(&digest),
        &entry.url,
        &digest,
        None,
        VERSION_JSON_LIMIT,
    )
    .await
    .map_err(|error| {
        format!("Minecraft version metadata could not be verified; connect and retry: {error}")
    })?;
    parse_version(&bytes, entry)
}

fn version_object(digest: &str) -> std::path::PathBuf {
    format!("meta/versions/manifest-objects/{digest}.json").into()
}

pub(in crate::core) fn cached_version_json(
    version: &str,
    paths: &LauncherPaths,
) -> Result<Option<VersionJson>, String> {
    use std::io::Read;
    let root = crate::core::managed_fs::root(&paths.root())?;
    let path = std::path::Path::new("meta/versions/version_manifest_v2.json");
    if crate::core::managed_fs::inspect(&root, path)?.is_none() {
        return Ok(None);
    }
    let index: VersionManifest = serde_json::from_reader(
        crate::core::managed_fs::read_file(&root, path)?.take(VERSION_JSON_LIMIT as u64),
    )
    .map_err(|_| "could not read the cached Mojang version index")?;
    let Some(entry) = index.versions.iter().find(|entry| entry.id == version) else {
        return Ok(None);
    };
    let digest = crate::core::manifest_artifact::digest(&entry.sha1)?;
    crate::core::manifest_artifact::cached(
        &root,
        &version_object(&digest),
        &digest,
        None,
        VERSION_JSON_LIMIT,
    )?
    .map(|bytes| parse_version(&bytes, entry))
    .transpose()
}

fn parse_version(bytes: &[u8], entry: &VersionEntry) -> Result<VersionJson, String> {
    let version_json: VersionJson =
        serde_json::from_slice(bytes).map_err(|e| format!("failed to parse version JSON: {e}"))?;
    if version_json.id != entry.id {
        return Err("Mojang version metadata does not match the requested version".into());
    }
    Ok(version_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplayer_quick_play_requires_the_publisher_feature() -> Result<(), serde_json::Error> {
        let shape = |feature: &str, action: &str| {
            serde_json::from_value::<Arguments>(serde_json::json!({"game":[{
                "rules":[{"action":action,"features":{(feature):true}}],
                "value":["--quickPlayMultiplayer","${quickPlayMultiplayer}"]
            }]}))
        };
        assert!(
            shape("is_quick_play_multiplayer", "allow")?
                .multiplayer_quick_play()
                .is_some()
        );
        assert!(
            shape("is_quick_play_multiplayer", "disallow")?
                .multiplayer_quick_play()
                .is_none()
        );
        assert!(
            shape("is_quick_play_singleplayer", "allow")?
                .multiplayer_quick_play()
                .is_none()
        );
        assert!(
            serde_json::from_str::<Arguments>("{}")?
                .multiplayer_quick_play()
                .is_none()
        );
        Ok(())
    }

    #[tokio::test]
    async fn publishing_a_new_digest_does_not_reuse_the_same_versions_old_bytes()
    -> Result<(), String> {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let paths = LauncherPaths::new(temp.path().to_path_buf());
        let root = crate::core::managed_fs::root(temp.path())?;
        let entry = |java| {
            let raw = serde_json::to_vec(&serde_json::json!({
                "id":"same-version", "mainClass":"Main", "libraries":[], "assets":"example",
                "javaVersion":{"majorVersion":java, "component":"example"},
                "assetIndex":{"id":"example", "url":"unused", "sha1":"unused"},
                "downloads":{"client":{"url":"unused", "sha1":"unused", "size":1}}
            }))
            .map_err(|e| e.to_string())?;
            let sha1 = sha1_smol::Sha1::from(&raw).digest().to_string();
            Ok::<_, String>((
                VersionEntry {
                    id: "same-version".into(),
                    version_type: VersionType::Release,
                    url: "http://127.0.0.1:1".into(),
                    sha1,
                    time: None,
                    release_time: None,
                },
                raw,
            ))
        };
        let (old, old_bytes) = entry(17)?;
        let (next, next_bytes) = entry(21)?;
        crate::core::managed_fs::write(&root, &version_object(&old.sha1), &old_bytes, true)?;
        assert_eq!(
            fetch_version_json(&old, &paths)
                .await?
                .java_version
                .map(|v| v.major_version),
            Some(17)
        );
        assert!(fetch_version_json(&next, &paths).await.is_err());
        crate::core::managed_fs::write(&root, &version_object(&next.sha1), &next_bytes, true)?;
        assert_eq!(
            fetch_version_json(&next, &paths)
                .await?
                .java_version
                .map(|v| v.major_version),
            Some(21)
        );
        Ok(())
    }
}

async fn fetch_manifest_from_api() -> Result<VersionManifest, String> {
    let client = crate::http::client()?;
    let res = client
        .get(MANIFEST_URL)
        .send()
        .await
        .map_err(|e| format!("manifest request failed: {}", e))?;

    if !res.status().is_success() {
        return Err(format!("failed to fetch manifest: {}", res.status()));
    }

    res.json()
        .await
        .map_err(|e| format!("failed to parse manifest: {}", e))
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AssetIndexFile {
    pub objects: std::collections::HashMap<String, AssetObject>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}
