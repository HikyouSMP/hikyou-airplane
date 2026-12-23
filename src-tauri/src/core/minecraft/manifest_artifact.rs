use crate::core::managed_fs;
use cap_std::fs::Dir;
use std::{io::Read, path::Path, time::Duration};

pub(in crate::core) fn digest(value: &str) -> Result<String, String> {
    if value.len() != 40 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid SHA-1 in Mojang metadata".into());
    }
    Ok(value.to_ascii_lowercase())
}

fn matches(bytes: &[u8], expected: &str, size: Option<u64>) -> bool {
    size.is_none_or(|n| n == bytes.len() as u64)
        && sha1_smol::Sha1::from(bytes).digest().to_string() == expected
}

pub(in crate::core) async fn load(
    root: &Dir,
    path: &Path,
    url: &str,
    expected: &str,
    size: Option<u64>,
    limit: usize,
) -> Result<Vec<u8>, String> {
    if size.is_some_and(|n| n == 0 || n > limit as u64) {
        return Err("invalid artifact size in Mojang metadata".into());
    }
    if let Some(bytes) = cached(root, path, expected, size, limit)? {
        return Ok(bytes);
    }

    let mut response = crate::http::client()?
        .get(url)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("could not fetch Mojang artifact: {}", e.without_url()))?;
    let mut bytes = Vec::new();
    let maximum = size.map_or(limit, |n| n as usize);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "incomplete Mojang artifact")?
    {
        if chunk.len() > maximum.saturating_sub(bytes.len()) {
            return Err("Mojang artifact exceeds the expected size".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    if !matches(&bytes, expected, size) {
        return Err("Mojang artifact failed SHA-1 or size verification".into());
    }
    managed_fs::write(root, path, &bytes, true)?;
    Ok(bytes)
}

pub(in crate::core) fn cached(
    root: &Dir,
    path: &Path,
    expected: &str,
    size: Option<u64>,
    limit: usize,
) -> Result<Option<Vec<u8>>, String> {
    if let Some(metadata) = managed_fs::inspect(root, path)? {
        let mut bytes = Vec::new();
        let file = managed_fs::read_file(root, path)?;
        if metadata.len() <= limit as u64 {
            file.take(limit as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "unable to read the cached Mojang artifact")?;
            if bytes.len() <= limit && matches(&bytes, expected, size) {
                return Ok(Some(bytes));
            }
        }
        log::warn!("[launch] Mojang artifact cache failed verification");
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn verified_cache_is_offline_and_corrupt_cache_is_never_returned() -> Result<(), String> {
        let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
        let root = managed_fs::root(directory.path())?;
        let path = Path::new("test/artifact");
        let expected = sha1_smol::Sha1::from(b"official").digest().to_string();
        managed_fs::write(&root, path, b"official", true)?;
        assert_eq!(
            load(&root, path, "http://127.0.0.1:1", &expected, Some(8), 16).await?,
            b"official"
        );
        managed_fs::write(&root, path, b"changed!", true)?;
        assert!(
            load(&root, path, "http://127.0.0.1:1", &expected, Some(8), 16)
                .await
                .is_err()
        );
        assert_eq!(
            std::fs::read(directory.path().join(path)).map_err(|e| e.to_string())?,
            b"changed!"
        );
        Ok(())
    }
}
