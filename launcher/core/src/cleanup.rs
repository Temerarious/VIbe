//! The shader cache's size, and its clean-up from the Download manager.
//!
//! Only files the layer names itself are ever deleted: translated shaders
//! (`shaders/<2 hex>/<62 hex>`), compiled pipelines
//! (`pipelines/blobs/<2 hex>/<30 hex>`) and the lists that say which
//! pipelines a build has ready (`warm-manifest-v2-*.bin`). The recorded lists
//! of pipelines beside them stay, so that Prepare Shaders can make everything
//! again. Links are never followed.
//!
//! "Old" shaders are those not used in the day before the newest use: the
//! layer sets an entry's date when it uses it. A pipeline's date is when it
//! was made, so for pipelines the lists decide: old is what an earlier list
//! names and the newest one does not. A pipeline that no list names may still
//! be in use, and is only deleted with everything else.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use crate::{config::validate_path, save_import::linked};

const LIST: &str = "warm-manifest-v2-";
/// The graphics pipelines the layer's lists have ever named.
const HISTORY: &str = "gc-graphics-v1.bin";
const DAY: Duration = Duration::from_secs(24 * 3600);
/// No list comes near this; anything larger is not one.
const MAX_LIST: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Amount {
    pub files: u64,
    pub bytes: u64,
}

impl Amount {
    fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Part {
    pub all: Amount,
    pub old: Amount,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Usage {
    pub shaders: Part,
    pub pipelines: Part,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Old,
    Everything,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Cleaned {
    pub deleted: Amount,
    /// Files that could not be deleted (in use, or not ours to delete).
    pub kept: u64,
}

struct Entry {
    path: PathBuf,
    bytes: u64,
    old: bool,
}

type Key = [u8; 16];

fn plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !linked(&m))
}

fn hex(s: &str, digits: usize) -> bool {
    s.len() == digits && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The files in `root`'s two-digit folders whose names `ours` accepts.
fn sharded(root: &Path, ours: impl Fn(&str) -> bool) -> io::Result<Vec<(String, PathBuf, fs::Metadata)>> {
    let mut out = Vec::new();
    if !plain_dir(root) {
        return Ok(out);
    }
    for shard in fs::read_dir(root)? {
        let shard = shard?;
        let Ok(prefix) = shard.file_name().into_string() else { continue };
        if !hex(&prefix, 2) || !plain_dir(&shard.path()) {
            continue;
        }
        for file in fs::read_dir(shard.path())? {
            let file = file?;
            let Ok(name) = file.file_name().into_string() else { continue };
            // DirEntry::metadata does not follow links.
            let Ok(meta) = file.metadata() else { continue };
            if ours(&name) && meta.is_file() && !linked(&meta) {
                out.push((prefix.clone() + &name, file.path(), meta));
            }
        }
    }
    Ok(out)
}

fn shaders(cache: &Path) -> io::Result<Vec<Entry>> {
    let files = sharded(&cache.join("shaders"), |name| hex(name, 62) || name.starts_with(".tmp-"))?;
    let used = |meta: &fs::Metadata| meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let newest = files.iter().map(|(_, _, meta)| used(meta)).max();
    let cutoff = newest.and_then(|t| t.checked_sub(DAY));
    Ok(files
        .into_iter()
        .map(|(_, path, meta)| Entry { path, bytes: meta.len(), old: cutoff.is_some_and(|c| used(&meta) < c) })
        .collect())
}

/// The pipelines a list names: a tag and the build's identity (its file
/// name), then sorted records of two 16-byte keys, then a digest.
fn listed(path: &Path, identity: &str) -> Option<HashSet<Key>> {
    let bytes = fs::read(path).ok()?;
    let body = bytes.get(..bytes.len().checked_sub(32)?)?;
    let (header, records) = body.split_at_checked(40)?;
    let named: String = header[8..].iter().map(|b| format!("{b:02x}")).collect();
    let (records, tail) = records.as_chunks::<32>();
    let sorted = records.windows(2).all(|w| w[0][..16] < w[1][..16]);
    (header.starts_with(b"VICMAN02") && named == identity && tail.is_empty() && sorted && !records.is_empty())
        .then(|| records.iter().map(|r| *r.last_chunk().unwrap()).collect())
}

fn history(path: &Path) -> HashSet<Key> {
    let small = fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !linked(&m) && m.len() <= MAX_LIST);
    let bytes = if small { fs::read(path).unwrap_or_default() } else { Vec::new() };
    let keys = bytes.strip_prefix(b"VICGFX01").and_then(|b| b.get(..b.len().checked_sub(32)?));
    keys.map_or_else(HashSet::new, |keys| keys.as_chunks::<16>().0.iter().copied().collect())
}

fn key(name: &str) -> Option<Key> {
    let mut key = [0; 16];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(name.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(key)
}

/// The lists first, so that a clean-up cut short leaves no list naming
/// pipelines that are gone.
fn pipelines(cache: &Path) -> io::Result<Vec<Entry>> {
    let root = cache.join("pipelines").join("blobs");
    if !plain_dir(&cache.join("pipelines")) || !plain_dir(&root) {
        return Ok(Vec::new());
    }
    let mut lists = Vec::new();
    for file in fs::read_dir(&root)? {
        let file = file?;
        let Ok(name) = file.file_name().into_string() else { continue };
        let Some(identity) = name.strip_prefix(LIST).and_then(|n| n.strip_suffix(".bin")) else { continue };
        let Ok(meta) = file.metadata() else { continue };
        if hex(identity, 64) && meta.is_file() && !linked(&meta) && meta.len() <= MAX_LIST {
            let made = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            lists.push((made, identity.to_owned(), file.path(), meta.len()));
        }
    }
    lists.sort_unstable_by(|a, b| b.cmp(a));
    // Without a sound newest list nothing can be told to be old.
    let current = lists.first().and_then(|(_, identity, path, _)| listed(path, identity));
    let mut earlier = HashSet::new();
    if current.is_some() {
        earlier = history(&root.join(HISTORY));
        for (_, identity, path, _) in &lists[1..] {
            earlier.extend(listed(path, identity).unwrap_or_default());
        }
    }
    // An earlier list whose pipelines are all still current costs nothing
    // and serves its own settings: only one that loses some goes.
    let mut out: Vec<Entry> = Vec::with_capacity(lists.len());
    for (i, (_, identity, path, bytes)) in lists.into_iter().enumerate() {
        let old = i > 0
            && current.as_ref().is_some_and(|c| listed(&path, &identity).is_none_or(|l| !l.is_subset(c)));
        out.push(Entry { path, bytes, old });
    }
    for (name, path, meta) in sharded(&root, |name| hex(name.strip_suffix(".bin").unwrap_or(name), 30))? {
        let old = key(&name).is_some_and(|k| earlier.contains(&k) && current.as_ref().is_some_and(|c| !c.contains(&k)));
        out.push(Entry { path, bytes: meta.len(), old });
    }
    Ok(out)
}

fn part(entries: &[Entry]) -> Part {
    let mut part = Part::default();
    for entry in entries {
        part.all.add(entry.bytes);
        if entry.old {
            part.old.add(entry.bytes);
        }
    }
    part
}

pub fn usage(cache: &Path) -> Result<Usage> {
    validate_path("cacheDir", cache)?;
    Ok(Usage { shaders: part(&shaders(cache)?), pipelines: part(&pipelines(cache)?) })
}

/// Deletes the cache's old entries, or all of them. The caller makes sure
/// that neither the title nor a shader preparation runs.
pub fn clean(cache: &Path, scope: Scope) -> Result<Cleaned> {
    validate_path("cacheDir", cache)?;
    ensure!(plain_dir(cache), "The cache folder does not exist yet. Prepare shaders first.");
    let mut entries = shaders(cache)?;
    entries.extend(pipelines(cache)?);
    let mut done = Cleaned::default();
    for entry in entries.into_iter().filter(|e| e.old || scope == Scope::Everything) {
        match fs::remove_file(&entry.path) {
            Ok(()) => done.deleted.add(entry.bytes),
            Err(_) => done.kept += 1,
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: &[u8], days_old: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - DAY * days_old as u32).unwrap();
    }

    fn blob(cache: &Path, n: u8) -> PathBuf {
        cache.join("pipelines/blobs").join(format!("{n:02x}")).join("00".repeat(15))
    }

    fn list(cache: &Path, identity: u8, names: &[u8], days_old: u64) -> PathBuf {
        let mut bytes = b"VICMAN02".to_vec();
        bytes.extend([identity; 32]);
        for n in names {
            let mut record = [0; 32];
            (record[0], record[16]) = (*n, *n);
            bytes.extend(record);
        }
        bytes.extend([0; 32]);
        let path = cache.join("pipelines/blobs").join(format!("{LIST}{}.bin", format!("{identity:02x}").repeat(32)));
        write(&path, &bytes, days_old);
        path
    }

    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let cache = temp.path().join("cache");
        write(&cache.join("shaders/ab").join("0".repeat(62)), &[1; 10], 0);
        write(&cache.join("shaders/cd").join("1".repeat(62)), &[1; 20], 3);
        for n in 1..=4 {
            write(&blob(&cache, n), &[n; 100], 9);
        }
        // Not the layer's own names: never touched.
        for other in ["shaders/ab/notes.txt", "shaders/readme", "pipelines/created-pipelines.bin", "images/x.dll", "bases/b/shaders/ab/x"] {
            write(&cache.join(other), b"keep", 30);
        }
        (temp, cache)
    }

    fn others_stay(cache: &Path) {
        for other in ["shaders/ab/notes.txt", "shaders/readme", "pipelines/created-pipelines.bin", "images/x.dll", "bases/b/shaders/ab/x"] {
            assert!(cache.join(other).is_file(), "{other}");
        }
    }

    #[test]
    fn old_entries_go_and_everything_still_in_use_stays() {
        let (_temp, cache) = fixture();
        let same = list(&cache, 1, &[1], 2);
        let past = list(&cache, 2, &[1, 2], 1);
        let current = list(&cache, 3, &[1, 3], 0);
        let usage = usage(&cache).unwrap();
        assert_eq!(usage.shaders.all, Amount { files: 2, bytes: 30 });
        assert_eq!(usage.shaders.old, Amount { files: 1, bytes: 20 });
        assert_eq!((usage.pipelines.all.files, usage.pipelines.old.files), (7, 2));
        let done = clean(&cache, Scope::Old).unwrap();
        assert_eq!((done.deleted.files, done.kept), (3, 0));
        // 4 is in no list: it may be a pipeline the lists do not cover.
        assert_eq!([1, 2, 3, 4].map(|n| blob(&cache, n).exists()), [true, false, true, true]);
        assert!(same.exists() && !past.exists() && current.exists());
        others_stay(&cache);
        assert_eq!(clean(&cache, Scope::Old).unwrap(), Cleaned::default());
    }

    #[test]
    fn a_damaged_or_missing_newest_list_makes_no_pipeline_old() {
        let (_temp, cache) = fixture();
        assert_eq!(usage(&cache).unwrap().pipelines.old, Amount::default());
        list(&cache, 2, &[1, 2], 1);
        let current = list(&cache, 3, &[1, 3], 0);
        fs::write(&current, b"VICMAN02").unwrap();
        assert_eq!(usage(&cache).unwrap().pipelines.old, Amount::default());
    }

    #[test]
    fn everything_goes_but_the_recorded_lists_and_other_files() {
        let (_temp, cache) = fixture();
        list(&cache, 3, &[1, 3], 0);
        assert_eq!(clean(&cache, Scope::Everything).unwrap().deleted.files, 7);
        assert_eq!(usage(&cache).unwrap(), Usage::default());
        others_stay(&cache);
    }

    #[test]
    fn a_missing_cache_is_empty_and_relative_paths_are_refused() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("none");
        assert_eq!(usage(&missing).unwrap(), Usage::default());
        assert!(clean(&missing, Scope::Everything).is_err());
        assert!(!missing.exists());
        assert!(clean(Path::new("cache"), Scope::Everything).is_err());
    }
}
