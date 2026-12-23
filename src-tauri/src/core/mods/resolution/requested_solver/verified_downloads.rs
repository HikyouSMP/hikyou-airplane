//! Process-local reuse across disposable stages. Never cache local files,
//! decisions, failed downloads or weak-only identities.
use super::super::{LocalModNode, ModrinthFile};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

const LIMIT: usize = 64 * 1024 * 1024;
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key(String, Option<String>, u64, String);

pub(super) fn key(file: &ModrinthFile) -> Option<Key> {
    let digest = file.hashes.get("sha512")?;
    let size = file.size?;
    if digest.len() != 128
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        || size == 0
        || size > LIMIT as u64
    {
        return None;
    }
    Some(Key(
        digest.clone(),
        file.hashes.get("sha1").cloned(),
        size,
        file.filename.clone(),
    ))
}

pub(super) struct Checked {
    pub bytes: Arc<[u8]>,
    loader: String,
    pub nodes: Vec<LocalModNode>,
}
type Entries = VecDeque<(Key, Arc<Checked>)>;
static VERIFIED: Mutex<Entries> = Mutex::new(VecDeque::new());

pub(super) fn lookup(file: &ModrinthFile, loader: &str) -> Option<Arc<Checked>> {
    let key = key(file)?;
    let mut entries = VERIFIED.lock().ok()?;
    let index = entries
        .iter()
        .position(|(k, item)| k == &key && item.loader == loader)?;
    let entry = entries.remove(index)?;
    let bytes = entry.1.clone();
    entries.push_back(entry);
    Some(bytes)
}

pub(super) fn remember(file: &ModrinthFile, bytes: &[u8], loader: &str, nodes: &[LocalModNode]) {
    let Some(key) = key(file) else { return };
    let Ok(mut entries) = VERIFIED.lock() else {
        return;
    };
    if bytes.len() as u64 != key.2 || entries.iter().any(|(k, _)| k == &key) {
        return;
    }
    let mut used = entries.iter().map(|(_, b)| b.bytes.len()).sum::<usize>();
    while used + bytes.len() > LIMIT || entries.len() >= 128 {
        let Some((_, old)) = entries.pop_front() else {
            return;
        };
        used -= old.bytes.len();
    }
    entries.push_back((
        key,
        Arc::new(Checked {
            bytes: Arc::from(bytes),
            loader: loader.into(),
            nodes: nodes.to_vec(),
        }),
    ));
}

// Never trust a filename, sidecar or mtime alone. A changed on-disk byte
// must fall back to normal verification, even if the metadata is identical.
fn identical(
    name: &str,
    hashes: &std::collections::HashMap<String, String>,
    bytes: &[u8],
) -> Option<Arc<Checked>> {
    let sha512 = hashes.get("sha512")?;
    let hit = {
        let entries = VERIFIED.lock().ok()?;
        entries
            .iter()
            .find(|(key, _)| {
                key.0 == *sha512
                    && key.1.as_ref() == hashes.get("sha1")
                    && key.2 == bytes.len() as u64
                    && key.3 == name
            })?
            .1
            .clone()
    };
    (hit.bytes.as_ref() == bytes).then_some(hit)
}

pub(in crate::core::mods) fn verify_install(
    name: &str,
    bytes: &[u8],
    hashes: &std::collections::HashMap<String, String>,
    size: Option<u64>,
) -> Result<(), String> {
    if size == Some(bytes.len() as u64) && identical(name, hashes, bytes).is_some() {
        return Ok(());
    }
    super::super::verify_mod_bytes(bytes, hashes, size)
}

pub(in crate::core::mods::resolution) fn inspected(
    name: &str,
    loader: &str,
    hashes: &std::collections::HashMap<String, String>,
    bytes: &[u8],
) -> Option<Vec<LocalModNode>> {
    let hit = identical(name, hashes, bytes)?;
    (hit.loader == loader).then(|| hit.nodes.clone())
}

#[test]
fn only_matching_bytes_are_reusable() -> Result<(), String> {
    use sha2::{Digest, Sha512};
    let mut file = ModrinthFile {
        url: String::new(),
        filename: String::new(),
        primary: true,
        size: Some(3),
        hashes: Default::default(),
    };
    assert!(key(&file).is_none());
    file.hashes
        .insert("sha512".into(), hex::encode(Sha512::digest(b"jar")));
    remember(&file, b"jar", "fabric", &[]);
    assert!(lookup(&file, "quilt").is_none());
    let hit = lookup(&file, "fabric").ok_or("missing cached artifact")?;
    assert_eq!(&*hit.bytes, b"jar");
    assert!(inspected("", "fabric", &file.hashes, b"jar").is_some());
    assert!(inspected("", "fabric", &file.hashes, b"bad").is_none());
    assert!(verify_install("", b"bad", &file.hashes, Some(3)).is_err());
    assert!(verify_install("", b"jar", &file.hashes, Some(4)).is_err());
    file.hashes.insert("sha1".into(), "different".into());
    assert!(lookup(&file, "fabric").is_none());
    file.hashes.remove("sha1");
    file.size = Some(4);
    assert!(lookup(&file, "fabric").is_none());
    Ok(())
}
