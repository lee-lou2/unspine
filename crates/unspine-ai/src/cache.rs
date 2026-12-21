//! Content-addressed SHA-256 flat-file JSON cache with atomic writes.
//!
//! Entries live at `<root>/<first-2-hex>/<sha256>.json` and are written via a
//! unique same-directory temp file followed by `sync_all` + atomic rename, so
//! concurrent writers and abrupt crashes never expose partial JSON.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use unspine_core::AppError;
use unspine_core::error::Result;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Summary of entries currently stored in a [`DiskCache`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub entries: u64,
    pub total_bytes: u64,
}

/// Content-addressed flat-file JSON cache rooted at a local directory.
#[derive(Debug, Clone)]
pub struct DiskCache {
    root: PathBuf,
}

impl DiskCache {
    /// Creates a cache handle rooted at `root`. Directories are created lazily on write.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Returns the root directory of the cache.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Computes a deterministic SHA-256 hex key over length-framed byte slices.
    ///
    /// Length-prefixing each slice ensures `["ab", "c"]` and `["a", "bc"]` never collide.
    pub fn compute_key(parts: &[&[u8]]) -> String {
        let mut hasher = Sha256::new();
        for part in parts {
            hasher.update((part.len() as u64).to_le_bytes());
            hasher.update(part);
        }
        hex::encode(hasher.finalize())
    }

    /// Returns the on-disk path `<root>/<prefix>/<sha256>.json` for a validated key.
    pub fn path_for(&self, key: &str) -> Result<PathBuf> {
        let normalized = validate_key(key)?;
        let prefix = &normalized[..2];
        Ok(self.root.join(prefix).join(format!("{normalized}.json")))
    }

    /// Reads and deserializes a cached JSON value.
    ///
    /// Returns `Ok(None)` on cache miss. If an existing cache file is corrupted
    /// or cannot be deserialized into `T`, it is logged, evicted best-effort,
    /// and treated as a cache miss rather than failing the caller.
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let path = self.path_for(key)?;
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(AppError::Io(err)),
        };

        match serde_json::from_slice(&bytes) {
            Ok(value) => Ok(Some(value)),
            Err(err) => {
                tracing::warn!(
                    path = %path.display(),
                    error = %err,
                    "evicting corrupt or incompatible cache entry"
                );
                let _ = fs::remove_file(&path);
                Ok(None)
            }
        }
    }

    /// Serializes `value` as JSON and atomically persists it under `key`.
    pub fn put<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let path = self.path_for(key)?;
        let parent = path
            .parent()
            .ok_or_else(|| AppError::Config("cache path has no parent directory".to_string()))?;
        fs::create_dir_all(parent)?;

        let bytes = serde_json::to_vec(value)
            .map_err(|err| AppError::Other(format!("failed to serialize cache entry: {err}")))?;

        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("entry.json");
        let tmp_path = parent.join(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));

        let write_result =
            write_and_sync(&tmp_path, &bytes).and_then(|()| rename_atomic(&tmp_path, &path));
        if write_result.is_err() {
            let _ = fs::remove_file(&tmp_path);
        }
        write_result
    }

    /// Removes the entry for `key`, returning `true` if a file was deleted.
    pub fn remove(&self, key: &str) -> Result<bool> {
        let path = self.path_for(key)?;
        match fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(err) => Err(AppError::Io(err)),
        }
    }

    /// Counts stored `.json` entries and their total byte size on disk.
    pub fn stats(&self) -> Result<CacheStats> {
        let mut stats = CacheStats::default();
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(stats),
            Err(err) => return Err(AppError::Io(err)),
        };

        for shard in entries {
            let shard = shard?;
            if !shard.file_type()?.is_dir() {
                continue;
            }
            for item in fs::read_dir(shard.path())? {
                let item = item?;
                let meta = item.metadata()?;
                if meta.is_file() && item.path().extension().is_some_and(|e| e == "json") {
                    stats.entries += 1;
                    stats.total_bytes += meta.len();
                }
            }
        }
        Ok(stats)
    }

    /// Deletes all cached `.json` entries and leftover `.tmp` files under `root`.
    /// Returns the number of `.json` entries removed.
    pub fn clear(&self) -> Result<usize> {
        let mut removed = 0usize;
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(err) => return Err(AppError::Io(err)),
        };

        for shard in entries {
            let shard = shard?;
            if !shard.file_type()?.is_dir() {
                continue;
            }
            for item in fs::read_dir(shard.path())? {
                let item = item?;
                let path = item.path();
                if path.is_file() {
                    let is_json = path.extension().is_some_and(|e| e == "json");
                    let is_tmp = path.extension().is_some_and(|e| e == "tmp");
                    if is_json || is_tmp {
                        fs::remove_file(&path)?;
                        if is_json {
                            removed += 1;
                        }
                    }
                }
            }
            let _ = fs::remove_dir(shard.path());
        }
        Ok(removed)
    }

    /// Best-effort eviction of cached `.json` entries (and leftover `.tmp` files) under
    /// `root` whose modification time is at least `max_age` old.
    ///
    /// Walks nested subdirectories (including `decisions/<shard>/`) without following
    /// symlinks and prunes empty subdirectories afterwards while keeping `root` itself.
    /// When `max_age.is_zero()`, every `.json` and `.tmp` entry under `root` is removed
    /// immediately regardless of clock skew.
    ///
    /// Returns the number of `.json` entries removed.
    pub fn evict_older_than(&self, max_age: Duration) -> usize {
        let now = SystemTime::now();
        evict_dir_recursive(&self.root, now, max_age)
    }
}

fn evict_dir_recursive(dir: &Path, now: SystemTime, max_age: Duration) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if ft.is_dir() {
            removed += evict_dir_recursive(&path, now, max_age);
            let _ = fs::remove_dir(&path);
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let is_json = path.extension().is_some_and(|e| e == "json");
        let is_tmp = path.extension().is_some_and(|e| e == "tmp");
        if !is_json && !is_tmp {
            continue;
        }
        let expired = if max_age.is_zero() {
            true
        } else {
            entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|mtime| now.duration_since(mtime).ok())
                .is_some_and(|age| age >= max_age)
        };
        if expired && fs::remove_file(&path).is_ok() && is_json {
            removed += 1;
        }
    }
    removed
}

fn validate_key(key: &str) -> Result<String> {
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppError::Config(format!(
            "invalid cache key: expected 64 hex chars, got len={}",
            key.len()
        )));
    }
    Ok(key.to_ascii_lowercase())
}

fn write_and_sync(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn rename_atomic(from: &Path, to: &Path) -> Result<()> {
    #[cfg(windows)]
    if to.exists() {
        let _ = fs::remove_file(to);
    }
    fs::rename(from, to)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct SamplePayload {
        page: u32,
        text: String,
    }

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static DIR_SEQ: AtomicU64 = AtomicU64::new(0);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let seq = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "unspine-cache-test-{label}-{}-{nanos}-{seq}",
                std::process::id()
            ));
            Self(path)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn compute_key_is_deterministic_and_length_framed() {
        let k1 = DiskCache::compute_key(&[b"ab", b"c"]);
        let k2 = DiskCache::compute_key(&[b"a", b"bc"]);
        let k1_again = DiskCache::compute_key(&[b"ab", b"c"]);

        assert_eq!(k1.len(), 64);
        assert!(
            k1.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_eq!(k1, k1_again);
        assert_ne!(k1, k2);
    }

    #[test]
    fn put_get_round_trip_uses_sharded_layout_and_leaves_no_tmp_files() {
        let dir = TempDirGuard::new("roundtrip");
        let cache = DiskCache::new(&dir.0);
        let key = DiskCache::compute_key(&[b"doc", b"page-1"]);
        let payload = SamplePayload {
            page: 1,
            text: "한글과 日本語 and English".to_string(),
        };

        assert_eq!(cache.get::<SamplePayload>(&key).expect("miss"), None);
        cache.put(&key, &payload).expect("put");

        let expected = dir.0.join(&key[..2]).join(format!("{key}.json"));
        assert!(expected.is_file());

        let loaded: Option<SamplePayload> = cache.get(&key).expect("get");
        assert_eq!(loaded.as_ref(), Some(&payload));

        // Verify no leftover temp files in shard directory.
        let files: Vec<_> = fs::read_dir(dir.0.join(&key[..2]))
            .expect("read shard")
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(files.len(), 1);
    }

    #[test]
    fn corrupt_entry_is_evicted_and_returns_none() {
        let dir = TempDirGuard::new("corrupt");
        let cache = DiskCache::new(&dir.0);
        let key = DiskCache::compute_key(&[b"bad"]);
        let path = cache.path_for(&key).expect("path");
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(&path, b"{truncated").expect("write corrupt");

        let got: Option<SamplePayload> = cache.get(&key).expect("get corrupt");
        assert_eq!(got, None);
        assert!(!path.exists());
    }

    #[test]
    fn rejects_invalid_and_traversal_keys() {
        let dir = TempDirGuard::new("invalid");
        let cache = DiskCache::new(&dir.0);

        assert!(cache.path_for("../etc/passwd").is_err());
        assert!(cache.path_for("abcd").is_err());
        assert!(cache.put("not-a-sha256", &1u32).is_err());
        assert!(cache.get::<u32>(&"z".repeat(64)).is_err());
    }

    #[test]
    fn uppercase_hex_key_normalizes_to_lowercase() {
        let dir = TempDirGuard::new("case");
        let cache = DiskCache::new(&dir.0);
        let lower = DiskCache::compute_key(&[b"case"]);
        let upper = lower.to_ascii_uppercase();

        cache.put(&upper, &42u32).expect("put upper");
        assert_eq!(cache.get::<u32>(&lower).expect("get lower"), Some(42));
    }

    #[test]
    fn stats_remove_and_clear_work() {
        let dir = TempDirGuard::new("stats");
        let cache = DiskCache::new(&dir.0);
        let k1 = DiskCache::compute_key(&[b"1"]);
        let k2 = DiskCache::compute_key(&[b"2"]);

        assert_eq!(cache.stats().expect("empty stats"), CacheStats::default());
        cache
            .put(
                &k1,
                &SamplePayload {
                    page: 1,
                    text: "a".into(),
                },
            )
            .expect("put1");
        cache
            .put(
                &k2,
                &SamplePayload {
                    page: 2,
                    text: "bb".into(),
                },
            )
            .expect("put2");

        let st = cache.stats().expect("stats");
        assert_eq!(st.entries, 2);
        assert!(st.total_bytes > 0);

        assert!(cache.remove(&k1).expect("remove k1"));
        assert!(!cache.remove(&k1).expect("remove k1 again"));
        assert_eq!(cache.stats().expect("stats after remove").entries, 1);

        assert_eq!(cache.clear().expect("clear"), 1);
        assert_eq!(cache.stats().expect("stats after clear").entries, 0);
    }

    #[tokio::test]
    async fn concurrent_puts_to_same_key_stay_valid() {
        let dir = TempDirGuard::new("concurrent");
        let cache = DiskCache::new(&dir.0);
        let key = DiskCache::compute_key(&[b"shared"]);

        let mut handles = Vec::new();
        for i in 0..16u32 {
            let c = cache.clone();
            let k = key.clone();
            handles.push(tokio::spawn(async move {
                c.put(
                    &k,
                    &SamplePayload {
                        page: i,
                        text: format!("payload-{i}"),
                    },
                )
            }));
        }

        for h in handles {
            h.await.expect("join").expect("put ok");
        }

        let got: SamplePayload = cache.get(&key).expect("get ok").expect("entry present");
        assert_eq!(got.text, format!("payload-{}", got.page));

        let shard_files: Vec<_> = fs::read_dir(dir.0.join(&key[..2]))
            .expect("read shard")
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(shard_files.len(), 1);
    }

    #[test]
    fn evict_older_than_purges_stale_vlm_and_decisions_entries_and_preserves_fresh() {
        let dir = TempDirGuard::new("evict");
        let cache = DiskCache::new(&dir.0);

        // Non-existent root is a safe no-op.
        assert_eq!(cache.evict_older_than(Duration::from_secs(60)), 0);

        let k_stale = DiskCache::compute_key(&[b"stale-vlm"]);
        let k_fresh = DiskCache::compute_key(&[b"fresh-vlm"]);
        cache
            .put(
                &k_stale,
                &SamplePayload {
                    page: 1,
                    text: "stale".into(),
                },
            )
            .expect("put stale");
        cache
            .put(
                &k_fresh,
                &SamplePayload {
                    page: 2,
                    text: "fresh".into(),
                },
            )
            .expect("put fresh");

        // Also seed a nested decisions/<shard>/<key>.json entry and a stale .tmp file.
        let k_dec = DiskCache::compute_key(&[b"stale-decisions"]);
        let dec_path = dir
            .0
            .join("decisions")
            .join(&k_dec[..2])
            .join(format!("{k_dec}.json"));
        fs::create_dir_all(dec_path.parent().expect("dec parent")).expect("mkdir dec");
        fs::write(&dec_path, br#"{"stale":true}"#).expect("write dec");

        let stale_path = cache.path_for(&k_stale).expect("stale path");
        let tmp_path = stale_path.with_extension("tmp");
        fs::write(&tmp_path, b"partial").expect("write tmp");

        let old_time = SystemTime::now() - Duration::from_secs(600);
        for p in [&stale_path, &dec_path, &tmp_path] {
            fs::OpenOptions::new()
                .write(true)
                .open(p)
                .expect("open for mtime")
                .set_modified(old_time)
                .expect("set_modified");
        }

        // Evict entries older than 60s -> stale VLM + stale decisions (.json) removed (count=2),
        // stale .tmp cleaned up, fresh VLM entry preserved.
        let evicted = cache.evict_older_than(Duration::from_secs(60));
        assert_eq!(evicted, 2);
        assert!(!stale_path.exists());
        assert!(!dec_path.exists());
        assert!(!tmp_path.exists());
        assert!(
            !dir.0.join("decisions").exists(),
            "empty decisions dir pruned"
        );
        assert!(
            cache
                .get::<SamplePayload>(&k_fresh)
                .expect("get fresh")
                .is_some()
        );

        // Duration::ZERO evicts all remaining entries immediately.
        let purged = cache.evict_older_than(Duration::ZERO);
        assert_eq!(purged, 1);
        assert_eq!(cache.stats().expect("stats").entries, 0);
        assert!(dir.0.exists(), "cache root directory itself should remain");
    }
}
