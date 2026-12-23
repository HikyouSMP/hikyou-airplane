//! Public provider metadata only. Keep credentials, executables and game state
//! outside this cache. Fetch callbacks must not recursively acquire cache locks.
use super::cache::{self, DiskCache};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    future::Future,
    hash::{DefaultHasher, Hash, Hasher},
};
use tokio::sync::Mutex;

pub const DAY: i64 = 24 * 60 * 60;
pub const RETRY: i64 = 60 * 60;

#[derive(Clone, Copy)]
pub enum Policy {
    Catalogue,
    Search,
}

impl Policy {
    fn ttl(self) -> i64 {
        match self {
            Self::Catalogue => DAY,
            Self::Search => 300,
        }
    }

    fn retry(self) -> i64 {
        match self {
            Self::Catalogue => RETRY,
            Self::Search => 15,
        }
    }
}

type Entry<T> = (T, Option<String>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReadMode {
    PreferLocal,
    IfDue,
    Manual,
}

// Bound the lock set even for arbitrary search strings. The SQLite mutex
// is never held across network I/O.
fn lock(namespace: &str, key: &str) -> &'static Mutex<()> {
    static LOCKS: [Mutex<()>; 64] = [const { Mutex::const_new(()) }; 64];
    let mut hash = DefaultHasher::new();
    (namespace, key).hash(&mut hash);
    &LOCKS[hash.finish() as usize % LOCKS.len()]
}

/// For public JSON documents that other offline readers require as files.
/// Only the failed request cooldown is stored in SQLite.
pub async fn document<T: Serialize + DeserializeOwned>(
    key: &str,
    path: &std::path::Path,
    mode: ReadMode,
    fetch: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let _guard = lock("document", key).lock().await;
    if mode != ReadMode::Manual {
        match std::fs::metadata(path) {
            Ok(meta) => {
                let fresh = meta
                    .modified()
                    .map_err(|e| e.to_string())?
                    .elapsed()
                    .is_ok_and(|age| age.as_secs() < DAY as u64);
                if (mode == ReadMode::PreferLocal || fresh)
                    && let Ok(data) =
                        serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
                {
                    return Ok(data);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
        if let Some(store) = cache::get()
            && store.get::<bool>("retry:document", key).await == Some(true)
        {
            return Err(format!("{key}: metadata check deferred after failure"));
        }
    }
    let result = fetch.await;
    if let Some(store) = cache::get()
        && let Err(error) = store
            .set("retry:document", key, &result.is_err(), RETRY)
            .await
    {
        log::warn!("[cache] Failed to record document cooldown: {error}");
    }
    let value = result?;
    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    super::atomic_file::write(path, &bytes)?;
    Ok(value)
}

/// Seed an alias learned from the same validated response without issuing
/// another request or recursively entering the request coordinator.
pub async fn remember<T: Serialize>(namespace: &str, key: &str, value: &T) {
    if let Some(store) = cache::get()
        && let Err(error) = store.set(namespace, key, value, DAY).await
    {
        log::warn!("[cache] Failed to store {namespace} alias: {error}");
    }
}

async fn resolve<T, F, Fut>(
    store: Option<&DiskCache>,
    policy: Policy,
    namespace: &str,
    key: &str,
    conditional: bool,
    fetch: F,
) -> Result<T, String>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce(Option<Entry<T>>) -> Fut,
    Fut: Future<Output = Result<Entry<T>, String>>,
{
    let Some(store) = store else {
        return fetch(None).await.map(|v| v.0);
    };
    let _guard = lock(namespace, key).lock().await;
    if let Some(value) = store.get::<T>(namespace, key).await {
        return Ok(value);
    }
    let retry = format!("retry:{namespace}");
    if store.get::<bool>(&retry, key).await == Some(true) {
        return Err(format!(
            "{namespace}: metadata check deferred after failure"
        ));
    }
    let stale = if conditional {
        store.get_stale_with_etag(namespace, key).await
    } else {
        None
    };
    let result = fetch(stale).await;
    let saved = match &result {
        Ok((value, etag)) => {
            store
                .set_with_etag(namespace, key, value, policy.ttl(), etag.as_deref())
                .await
        }
        Err(_) => store.set(&retry, key, &true, policy.retry()).await,
    };
    if let Err(error) = saved {
        log::warn!("[cache] Failed to persist {namespace}: {error}");
    }
    result.map(|v| v.0)
}

pub async fn daily<T: Serialize + DeserializeOwned>(
    namespace: &str,
    key: &str,
    fetch: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    resolve(
        cache::get().map(AsRef::as_ref),
        Policy::Catalogue,
        namespace,
        key,
        false,
        |_| async { fetch.await.map(|value| (value, None)) },
    )
    .await
}

/// Conditional GET. Only cache the provider-specific projection, not the
/// complete response or the request headers.
pub async fn json<T: Serialize + DeserializeOwned, Wire: DeserializeOwned>(
    policy: Policy,
    namespace: &str,
    key: &str,
    request: reqwest::RequestBuilder,
    project: impl FnOnce(Wire) -> T,
) -> Result<T, String> {
    resolve(
        cache::get().map(AsRef::as_ref),
        policy,
        namespace,
        key,
        true,
        |stale| async move {
            let request = match &stale {
                Some((_, Some(tag))) => request.header(reqwest::header::IF_NONE_MATCH, tag),
                _ => request,
            };
            let response = request
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
                .map_err(|e| format!("{namespace}: {}", e.without_url()))?;
            if response.status() == reqwest::StatusCode::NOT_MODIFIED {
                return stale.ok_or_else(|| format!("{namespace}: missing cached response"));
            }
            let etag = response
                .headers()
                .get(reqwest::header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let wire = response
                .json::<Wire>()
                .await
                .map_err(|_| format!("{namespace}: invalid response"))?;
            Ok((project(wire), etag))
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn document_refresh_preserves_local_copy_on_error()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("versions.json");
        let key = "fixture-versions";
        document(key, &path, ReadMode::PreferLocal, async { Ok(1u32) }).await?;
        assert_eq!(
            document(key, &path, ReadMode::IfDue, async { Ok(2u32) }).await?,
            1
        );
        assert_eq!(
            document(key, &path, ReadMode::Manual, async { Ok(2u32) }).await?,
            2
        );
        assert!(
            document::<u32>(key, &path, ReadMode::Manual, async {
                Err("offline".into())
            })
            .await
            .is_err()
        );
        assert_eq!(
            document(key, &path, ReadMode::PreferLocal, async { Ok(3u32) }).await?,
            2
        );
        Ok(())
    }

    #[tokio::test]
    async fn misses_coalesce_and_survive_restart() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("metadata.db");
        let calls = AtomicUsize::new(0);
        let get = |store| {
            resolve(
                Some(store),
                Policy::Catalogue,
                "fixture",
                "same",
                false,
                |_| async {
                    calls.fetch_add(1, Ordering::Relaxed);
                    tokio::task::yield_now().await;
                    Ok((42u32, None))
                },
            )
        };
        let first = DiskCache::new(&file)?;
        let (a, b) = tokio::join!(get(&first), get(&first));
        assert_eq!((a?, b?), (42, 42));
        let reopened = DiskCache::new(&file)?;
        assert_eq!(get(&reopened).await?, 42);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(Policy::Catalogue.ttl(), 86400);
        assert_eq!(Policy::Search.ttl(), 300);
        Ok(())
    }

    #[tokio::test]
    async fn failure_is_not_a_success_and_stale_tag_survives()
    -> Result<(), Box<dyn std::error::Error>> {
        let store = DiskCache::new(std::path::Path::new(":memory:"))?;
        store
            .set_with_etag("search", "a", &17u32, -1, Some("etag"))
            .await?;
        let failure = resolve(
            Some(&store),
            Policy::Search,
            "search",
            "a",
            true,
            |stale: Option<Entry<u32>>| async move {
                assert_eq!(stale, Some((17, Some("etag".into()))));
                Err("synthetic failure".into())
            },
        )
        .await;
        assert_eq!(failure.err().as_deref(), Some("synthetic failure"));
        let retry = resolve(
            Some(&store),
            Policy::Search,
            "search",
            "a",
            true,
            |_| async { Ok((99u32, None)) },
        )
        .await;
        assert!(retry.is_err());
        assert_eq!(
            store.get_stale_with_etag::<u32>("search", "a").await,
            Some((17, Some("etag".into())))
        );
        let other = resolve(
            Some(&store),
            Policy::Search,
            "search",
            "b",
            true,
            |_| async { Ok((23u32, None)) },
        )
        .await?;
        assert_eq!(other, 23);
        Ok(())
    }
}
