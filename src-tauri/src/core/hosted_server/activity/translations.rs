use super::*;
use std::{collections::HashMap, sync::Mutex, time::Instant};
type Titles = HashMap<String, String>;
struct Cached {
    version: String,
    checked: Instant,
    language: std::sync::Arc<Language>,
}
static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

fn japanese(paths: &LauncherPaths, version: &str) -> Option<Titles> {
    crate::core::groups::validate_version(version).ok()?;
    let meta = crate::core::manifest::cached_version_json(version, paths).ok()??;
    let index = meta.asset_index.id;
    if !index
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
    {
        return None;
    }
    let assets = managed_fs::root(&paths.assets()).ok()?;
    let file =
        managed_fs::read_file(&assets, &Path::new("indexes").join(format!("{index}.json"))).ok()?;
    let data: serde_json::Value = serde_json::from_reader(file.take(8 * 1024 * 1024)).ok()?;
    let hash = data["objects"]["minecraft/lang/ja_jp.json"]["hash"].as_str()?;
    if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let lang =
        managed_fs::read_file(&assets, &Path::new("objects").join(&hash[..2]).join(hash)).ok()?;
    serde_json::from_reader(lang.take(4 * 1024 * 1024)).ok()
}

fn load(paths: &LauncherPaths, version: &str) -> Option<Language> {
    crate::core::groups::validate_version(version).ok()?;
    let ja = japanese(paths, version);
    let versions = managed_fs::root(&paths.versions()).ok()?;
    let file = managed_fs::read_file(
        &versions,
        &Path::new(version).join(format!("{version}.jar")),
    )
    .ok()?;
    if file.metadata().ok()?.len() > 128 * 1024 * 1024 {
        return None;
    }
    let mut jar = zip::ZipArchive::new(file).ok()?;
    let english = jar.by_name("assets/minecraft/lang/en_us.json").ok()?;
    let en: Titles = serde_json::from_reader(english.take(4 * 1024 * 1024)).ok()?;
    Some(Language::compile(en, &ja.unwrap_or_default()))
}

#[derive(Default)]
pub(super) struct Language {
    rules: Vec<Rule>,
    names: Titles,
}
struct Rule {
    kind: &'static str,
    literals: Vec<String>,
    order: Vec<usize>,
    localized: Option<String>,
}

// Normalize positional and implicit Minecraft string arguments, never
// interpreting argument contents as formatting directives.
fn tokens(value: &str) -> Option<Vec<(&str, usize)>> {
    let mut rest = value;
    let mut out = Vec::new();
    while let Some((literal, tail)) = rest.split_once('%') {
        let (number, after) = if let Some(after) = tail.strip_prefix('s') {
            (out.len() + 1, after)
        } else {
            let (index, after) = tail.split_once("$s")?;
            (index.parse::<usize>().ok()?, after)
        };
        if !(1..=8).contains(&number) || out.len() >= 8 {
            return None;
        }
        out.push((literal, number));
        rest = after;
    }
    out.push((rest, 0));
    Some(out)
}

impl Language {
    pub(super) fn compile(en: Titles, ja: &Titles) -> Self {
        let mut result = Self::default();
        for (key, text) in en {
            let kind = if key.starts_with("death.") {
                "death"
            } else if key.starts_with("chat.type.advancement.") {
                "advancement"
            } else {
                if (key.starts_with("advancements.") && key.ends_with(".title")
                    || key.starts_with("entity.minecraft.")
                    || key.starts_with("item.minecraft."))
                    && let Some(local) = ja.get(&key)
                {
                    result.names.insert(text, local.clone());
                }
                continue;
            };
            let Some(fields) = tokens(&text) else {
                continue;
            };
            if fields.len() < 2
                || !fields[0].0.is_empty()
                || !fields[1].0.starts_with(' ')
                || !fields.iter().any(|(_, i)| *i == 1)
            {
                continue;
            }
            let order = fields[..fields.len() - 1].iter().map(|(_, n)| *n).collect();
            let literals = fields
                .into_iter()
                .skip(1)
                .map(|(s, _)| s.to_owned())
                .collect();
            result.rules.push(Rule {
                order,
                kind,
                literals,
                localized: ja.get(&key).cloned(),
            });
        }
        result
            .rules
            .sort_by_key(|r| std::cmp::Reverse(r.literals.iter().map(String::len).sum::<usize>()));
        result
    }
    pub(super) fn classify<'a>(
        &self,
        body: &'a str,
    ) -> Option<(&'static str, &'a str, Option<String>)> {
        self.rules.iter().find_map(|rule| {
            let mut args = [""; 9];
            let mut rest = body;
            for (step, (&number, sep)) in rule.order.iter().zip(&rule.literals).enumerate() {
                let (arg, tail) = if step + 1 == rule.order.len() {
                    (rest.strip_suffix(sep)?, "")
                } else {
                    rest.split_once(sep)?
                };
                if arg.is_empty() || (!args[number].is_empty() && args[number] != arg) {
                    return None;
                }
                args[number] = arg;
                rest = tail;
            }
            let player = args[1];
            validate_player_name(player).ok()?;
            let translated = rule
                .localized
                .as_deref()
                .and_then(tokens)
                .and_then(|parts| {
                    let mut out = String::new();
                    for (literal, index) in parts {
                        out.push_str(literal);
                        if index == 0 {
                            continue;
                        }
                        let arg = args[index];
                        if arg.is_empty() {
                            return None;
                        }
                        if index == 1 {
                            out.push_str(player);
                            continue;
                        }
                        let inner = arg.strip_prefix('[').and_then(|v| v.strip_suffix(']'));
                        if let Some(name) = inner.and_then(|k| self.names.get(k)) {
                            out.push_str(&format!("「{name}」"));
                        } else {
                            out.push_str(self.names.get(arg).map_or(arg, String::as_str));
                        }
                    }
                    Some(out)
                });
            Some((rule.kind, player, translated))
        })
    }
}

pub(super) fn language(
    paths: &LauncherPaths,
    version: &str,
) -> Result<std::sync::Arc<Language>, String> {
    let mut cache = CACHE.lock().map_err(|_| "activity_language_unavailable")?;
    if let Some(c) = cache.as_ref()
        && c.version == version
        && (!c.language.rules.is_empty() || c.checked.elapsed().as_secs() < 60)
    {
        return Ok(c.language.clone());
    }
    let language = std::sync::Arc::new(load(paths, version).unwrap_or_else(|| {
        log::debug!("Local language files unavailable; displaying chat only");
        Language::default()
    }));
    *cache = Some(Cached {
        version: version.into(),
        checked: Instant::now(),
        language: language.clone(),
    });
    Ok(language)
}

#[test]
fn new_language_keys_do_not_require_parser_changes() {
    let entries = [
        (
            "death.attack.custom",
            "%1$s stumbled over %2$s using %3$s",
            "%1$sは%3$sで%2$sにつまずいた",
        ),
        (
            "chat.type.advancement.custom",
            "%s obtained %s",
            "%1$sは%2$sを取得した",
        ),
        ("advancements.custom.title", "River", "川"),
        (
            "death.attack.reordered",
            "%2$s surprised %1$s",
            "%1$sは%2$sに驚いた",
        ),
    ];
    let lang = Language::compile(
        entries
            .iter()
            .map(|(k, e, _)| (k.to_string(), e.to_string()))
            .collect(),
        &entries
            .iter()
            .map(|(k, _, j)| (k.to_string(), j.to_string()))
            .collect(),
    );
    assert_eq!(
        lang.classify("Alex stumbled over Kai using [Tool]"),
        Some((
            "death",
            "Alex",
            Some("Alexは[Tool]でKaiにつまずいた".into())
        ))
    );
    assert_eq!(
        lang.classify("Alex obtained [River]"),
        Some(("advancement", "Alex", Some("Alexは「川」を取得した".into())))
    );
    assert_eq!(
        lang.classify("A mob surprised Alex"),
        Some(("death", "Alex", Some("AlexはA mobに驚いた".into())))
    );
    assert_eq!(lang.classify("whispers to you: obtained [River]"), None);
}
