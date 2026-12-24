use std::io::Write;
use std::time::{Duration, SystemTime};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::Converter;

/// Identifies one conversion result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheKey(blake3::Hash);

impl CacheKey {
    pub fn new(converter: &dyn Converter, input: &[u8]) -> Self {
        Self::for_version(converter.id(), converter.version(), input)
    }

    /// The same key for callers that consume their conversion in memory.
    pub fn for_version(id: &str, version: u32, input: &[u8]) -> Self {
        let mut h = blake3::Hasher::new();
        h.update(id.as_bytes());
        h.update(&[0]);
        h.update(&version.to_le_bytes());
        h.update(input);
        CacheKey(h.finalize())
    }

    /// The raw digest identifying this conversion.
    pub fn as_bytes(&self) -> &[u8; 32] {
        self.0.as_bytes()
    }

    pub fn to_hex(&self) -> String {
        self.0.to_hex().to_string()
    }
}

/// Content-addressed store under the user's cache directory.
#[derive(Debug, Clone)]
pub struct Cache {
    root: PathBuf,
}

impl Cache {
    /// Opens (creating) a cache at `root`. Refuses locations inside the repo.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        VIbe_core::ensure_outside_repo(&root)?;
        std::fs::create_dir_all(&root).with_context(|| format!("creating {}", root.display()))?;
        Ok(Cache { root })
    }

    pub fn path_for(&self, key: &CacheKey) -> PathBuf {
        let hex = key.to_hex();
        self.root.join(&hex[..2]).join(&hex[2..])
    }

    /// Returns the cached output for `input`, converting it first if needed.
    pub fn get_or_convert(&self, converter: &dyn Converter, input: &[u8]) -> Result<PathBuf> {
        let looking = VIbe_tracy::zone!("cache: look up");
        let key = CacheKey::new(converter, input);
        let path = self.path_for(&key);
        let found = path.is_file();
        drop(looking);
        if found {
            tracing::trace!(converter = converter.id(), key = %key.to_hex(), "cache: hit");
            touch(&path);
            return Ok(path);
        }
        let output = converter
            .convert(input)
            .with_context(|| format!("converter {} v{}", converter.id(), converter.version()))?;
        self.store(&key, &output)?;
        Ok(path)
    }

    /// Atomically publish a completed conversion. The caller retains its output
    /// even on failure. Adapted from VTLE by VTLE (nerofrizzy),
    /// GPL-3.0-or-later.
    pub fn store(&self, key: &CacheKey, output: &[u8]) -> Result<()> {
        let path = self.path_for(key);
        let _zone = VIbe_tracy::zone!("cache: write");
        let dir = path.parent().expect("hashed path has a parent");
        std::fs::create_dir_all(dir)?;
        // Write-then-rename so readers never see partial output.
        let tmp = tempfile_in(dir);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let written = file.write_all(output);
        drop(file);
        if let Err(error) = written.and_then(|()| std::fs::rename(&tmp, &path)) {
            let _ = std::fs::remove_file(&tmp);
            // Windows can refuse replacement while another writer's result
            // is open for reading. Only identical contents settle that race.
            if !std::fs::read(&path).is_ok_and(|bytes| bytes == output) {
                return Err(error.into());
            }
        }
        Ok(())
    }
}

/// How old an entry's date may grow before a hit sets it to now: the date
/// is when it was last used, give or take this, for [`Cache::prune`].
const TOUCH_AFTER: Duration = Duration::from_secs(6 * 3600);
/// Entries this new are never pruned (a warm-up may be writing them now).
const PRUNE_SPARES: Duration = Duration::from_secs(30 * 60);

/// Sets `path`'s date to now when it is older than [`TOUCH_AFTER`].
fn touch(path: &Path) {
    let now = SystemTime::now();
    let old = std::fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).unwrap_or_default() > TOUCH_AFTER);
    if old && let Ok(f) = std::fs::OpenOptions::new().write(true).open(path) {
        let _ = f.set_modified(now);
    }
}

/// What a prune did: entries and bytes kept, entries and bytes deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pruned {
    pub kept: u64,
    pub kept_bytes: u64,
    pub deleted: u64,
    pub deleted_bytes: u64,
}

impl Cache {
    /// Keeps the most recently used entries up to `keep_bytes` and deletes
    /// the rest, the least recently used first, but none used or written in
    /// the last [`PRUNE_SPARES`] (another process may be using them). Left
    /// over staging files of a day or more go too. An entry deleted is made
    /// again when it is next asked for. Every translator and every set of
    /// its settings has entries of its own, so without this each change
    /// left a whole set of entries behind (about 1 GB each).
    pub fn prune(&self, keep_bytes: u64) -> Pruned {
        let now = SystemTime::now();
        let mut entries: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        let mut out = Pruned::default();
        let Ok(dirs) = std::fs::read_dir(&self.root) else { return out };
        for dir in dirs.flatten() {
            let name = dir.file_name();
            let name = name.to_string_lossy();
            if name.len() != 2 || !name.chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            let Ok(files) = std::fs::read_dir(dir.path()) else { continue };
            for f in files.flatten() {
                let Ok(meta) = f.metadata() else { continue };
                if !meta.is_file() {
                    continue;
                }
                let when = meta.modified().unwrap_or(now);
                let age = now.duration_since(when).unwrap_or_default();
                if f.file_name().to_string_lossy().starts_with(".tmp-") {
                    if age > Duration::from_secs(24 * 3600) && std::fs::remove_file(f.path()).is_ok() {
                        out.deleted += 1;
                        out.deleted_bytes += meta.len();
                    }
                    continue;
                }
                entries.push((when, meta.len(), f.path()));
            }
        }
        // The newest first.
        entries.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (when, bytes, path) in entries {
            let young = now.duration_since(when).unwrap_or_default() < PRUNE_SPARES;
            if young || out.kept_bytes + bytes <= keep_bytes {
                out.kept += 1;
                out.kept_bytes += bytes;
            } else if std::fs::remove_file(&path).is_ok() {
                out.deleted += 1;
                out.deleted_bytes += bytes;
            } else {
                out.kept += 1;
                out.kept_bytes += bytes;
            }
        }
        out
    }
}

fn tempfile_in(dir: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".tmp-{}-{n}", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::{Cache, CacheKey};
    use crate::Converter;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Reverses its input, counting the runs; fails on an empty input.
    struct Reverse {
        id: &'static str,
        version: u32,
        runs: AtomicUsize,
    }

    impl Reverse {
        fn new(id: &'static str, version: u32) -> Self {
            Reverse {
                id,
                version,
                runs: AtomicUsize::new(0),
            }
        }

        fn runs(&self) -> usize {
            self.runs.load(Ordering::Relaxed)
        }
    }

    impl Converter for Reverse {
        fn id(&self) -> &'static str {
            self.id
        }

        fn version(&self) -> u32 {
            self.version
        }

        fn convert(&self, input: &[u8]) -> anyhow::Result<Vec<u8>> {
            self.runs.fetch_add(1, Ordering::Relaxed);
            anyhow::ensure!(!input.is_empty(), "nothing to reverse");
            Ok(input.iter().rev().copied().collect())
        }
    }

    /// A fresh cache root outside the source tree, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("VIbe-cache-{name}-{}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Every file below `dir`, relative to it.
    fn files(dir: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut pending = vec![dir.to_path_buf()];
        while let Some(next) = pending.pop() {
            for entry in std::fs::read_dir(&next).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    found.push(path.strip_prefix(dir).unwrap().to_path_buf());
                }
            }
        }
        found
    }

    #[test]
    fn the_key_depends_on_the_converter_its_version_and_the_input() {
        let key = CacheKey::new(&Reverse::new("a", 1), b"input");
        assert_eq!(key, CacheKey::for_version("a", 1, b"input"));
        assert_eq!(key.0, blake3::hash(b"a\0\x01\0\0\0input"));
        assert_eq!(key, CacheKey::new(&Reverse::new("a", 1), b"input"));
        assert_ne!(key, CacheKey::new(&Reverse::new("b", 1), b"input"));
        assert_ne!(key, CacheKey::new(&Reverse::new("a", 2), b"input"));
        assert_ne!(key, CacheKey::new(&Reverse::new("a", 1), b"inpu"));
        // The id ends where the input begins.
        assert_ne!(
            CacheKey::new(&Reverse::new("ab", 1), b""),
            CacheKey::new(&Reverse::new("a", 1), b"b")
        );
        assert_eq!(key.to_hex().len(), 64);
    }

    #[test]
    fn failed_rename_cleans_up_and_the_next_store_can_publish() {
        let scratch = Scratch::new("rename");
        let cache = Cache::open(&scratch.0).unwrap();
        let reverse = Reverse::new("reverse", 1);
        let key = CacheKey::new(&reverse, b"input");
        let path = cache.path_for(&key);
        std::fs::create_dir_all(&path).unwrap();
        assert!(cache.get_or_convert(&reverse, b"input").is_err());
        assert!(files(&scratch.0).is_empty());
        std::fs::remove_dir(&path).unwrap();
        cache.store(&key, b"tupni").unwrap();
        assert_eq!(cache.get_or_convert(&reverse, b"input").unwrap(), path);
        assert_eq!(reverse.runs(), 1);
        assert_eq!(std::fs::read(path).unwrap(), b"tupni");
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_destination_only_counts_as_published_for_identical_bytes() {
        use std::os::windows::fs::OpenOptionsExt;

        let scratch = Scratch::new("locked");
        let cache = Cache::open(&scratch.0).unwrap();
        let key = CacheKey::for_version("reverse", 1, b"input");
        cache.store(&key, b"tupni").unwrap();
        let path = cache.path_for(&key);
        let _reader = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ without FILE_SHARE_DELETE
            .open(&path)
            .unwrap();
        cache.store(&key, b"tupni").unwrap();
        assert!(cache.store(&key, b"other").is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"tupni");
        assert_eq!(files(&scratch.0).len(), 1);
    }

    #[test]
    fn an_output_is_stored_under_its_key_and_converted_once() {
        let scratch = Scratch::new("once");
        let cache = Cache::open(&scratch.0).unwrap();
        let reverse = Reverse::new("reverse", 1);

        let path = cache.get_or_convert(&reverse, b"abc").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"cba");
        let hex = CacheKey::new(&reverse, b"abc").to_hex();
        assert_eq!(path, scratch.0.join(&hex[..2]).join(&hex[2..]));
        assert_eq!(path, cache.path_for(&CacheKey::new(&reverse, b"abc")));

        assert_eq!(cache.get_or_convert(&reverse, b"abc").unwrap(), path);
        assert_eq!(reverse.runs(), 1, "the second call is a hit");

        let other = cache.get_or_convert(&reverse, b"abd").unwrap();
        assert_ne!(other, path);
        assert_eq!(std::fs::read(&other).unwrap(), b"dba");
        // A new version converts again and leaves the old output alone.
        let newer = Reverse::new("reverse", 2);
        assert_ne!(cache.get_or_convert(&newer, b"abc").unwrap(), path);
        assert_eq!(newer.runs(), 1);
        assert_eq!(
            files(&scratch.0).len(),
            3,
            "outputs only, no temporary files"
        );
    }

    #[test]
    fn a_failed_conversion_stores_nothing_and_is_tried_again() {
        let scratch = Scratch::new("failed");
        let cache = Cache::open(&scratch.0).unwrap();
        let reverse = Reverse::new("reverse", 7);

        let error = cache.get_or_convert(&reverse, b"").unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            "converter reverse v7: nothing to reverse"
        );
        assert!(cache.get_or_convert(&reverse, b"").is_err());
        assert_eq!(reverse.runs(), 2);
        assert_eq!(files(&scratch.0), Vec::<PathBuf>::new());
    }

    #[test]
    fn an_empty_output_is_a_hit_too() {
        struct Nothing(AtomicUsize);
        impl Converter for Nothing {
            fn id(&self) -> &'static str {
                "nothing"
            }
            fn version(&self) -> u32 {
                0
            }
            fn convert(&self, _: &[u8]) -> anyhow::Result<Vec<u8>> {
                self.0.fetch_add(1, Ordering::Relaxed);
                Ok(Vec::new())
            }
        }
        let scratch = Scratch::new("empty");
        let cache = Cache::open(&scratch.0).unwrap();
        let nothing = Nothing(AtomicUsize::new(0));
        let path = cache.get_or_convert(&nothing, b"x").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"");
        assert_eq!(cache.get_or_convert(&nothing, b"x").unwrap(), path);
        assert_eq!(nothing.0.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn threads_converting_the_same_input_all_get_the_whole_output() {
        let scratch = Scratch::new("threads");
        let cache = Cache::open(&scratch.0).unwrap();
        let reverse = Reverse::new("reverse", 1);
        let input: Vec<_> = (0..=255u8).cycle().take(1 << 16).collect();
        let expected: Vec<_> = input.iter().rev().copied().collect();
        let start = std::sync::Barrier::new(8);

        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    start.wait();
                    let path = cache.get_or_convert(&reverse, &input).unwrap();
                    assert_eq!(std::fs::read(path).unwrap(), expected);
                });
            }
        });
        assert_eq!(files(&scratch.0).len(), 1);
    }

    #[test]
    fn a_cache_inside_the_source_tree_is_refused_and_not_created() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("VIbe-cache-test-refused");
        assert!(Cache::open(&root).is_err());
        assert!(!root.exists());
    }

    #[test]
    fn prune_keeps_the_newest_up_to_the_limit() {
        let dir = std::env::temp_dir().join(format!("vibe-prune-{}", std::process::id()));
        use std::time::{Duration, SystemTime};
        let cache = Cache { root: dir.clone() };
        let old = SystemTime::now() - Duration::from_secs(48 * 3600);
        for (i, age) in [3u64, 2, 1].iter().enumerate() {
            let sub = dir.join(format!("0{i}"));
            std::fs::create_dir_all(&sub).unwrap();
            let path = sub.join("entry");
            std::fs::write(&path, vec![0u8; 100]).unwrap();
            let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            f.set_modified(old - Duration::from_secs(age * 3600)).unwrap();
        }
        let p = cache.prune(250);
        assert_eq!((p.kept, p.deleted), (2, 1));
        assert!(!dir.join("00").join("entry").exists(), "the oldest goes");
        assert!(dir.join("02").join("entry").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
