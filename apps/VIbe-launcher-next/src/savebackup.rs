//! Save backups: copies of a title's saves kept in Vibe-Data, made by hand
//! or before each start, and put back when asked. A title's saves are where
//! VIbe keeps them: `<data folder>\<title id>\saves` (the id from the
//! title's `MicrosoftGame.config`). Putting a backup back first backs up the
//! saves there now, so nothing is ever lost by it.

use std::path::{Path, PathBuf};

/// One backup: its folder, when it was made (`YYYYMMDD-HHMMSS`), its label,
/// and its size.
#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    pub dir: PathBuf,
    pub stamp: String,
    pub label: String,
    pub bytes: u64,
}

/// The title id in a title's `MicrosoftGame.config` (in its folder or one
/// below it).
pub fn title_id(folder: &Path) -> Option<u32> {
    let mut look = vec![folder.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(folder) {
        look.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    for dir in look {
        let Ok(text) = std::fs::read_to_string(dir.join("MicrosoftGame.config")) else { continue };
        if let Some(id) = id_in(&text) {
            return Some(id);
        }
    }
    None
}

/// The `<TitleId>` of a manifest's text, comments skipped.
pub fn id_in(text: &str) -> Option<u32> {
    let at = text.find("<TitleId>")? + "<TitleId>".len();
    let rest = &text[at..];
    let end = rest.find("</TitleId>")?;
    let mut value = rest[..end].to_owned();
    while let (Some(a), Some(b)) = (value.find("<!--"), value.find("-->")) {
        if b < a {
            break;
        }
        value.replace_range(a..b + 3, "");
    }
    u32::from_str_radix(value.trim().trim_start_matches("0x"), 16).ok()
}

/// Where VIbe keeps a title's saves.
pub fn saves_dir(data_dir: &Path, id: u32) -> PathBuf {
    data_dir.join(format!("{id:08X}")).join("saves")
}

/// The folder a title's backups go in.
pub fn backups_dir(root: &Path, title: &str) -> PathBuf {
    root.join(crate::mods::safe(title))
}

/// Every file's size under `dir`.
pub fn size(dir: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(e.path()),
                Ok(_) => total += e.metadata().map(|m| m.len()).unwrap_or(0),
                Err(_) => {}
            }
        }
    }
    total
}

/// Copies `from` into `to` (made first), files and folders.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(to)?;
    let mut files = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            files += copy_tree(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), &target)?;
            files += 1;
        }
    }
    Ok(files)
}

/// Backs up `saves` into `backups` as `stamp`, with `label`. The number of
/// files copied.
pub fn back_up(saves: &Path, backups: &Path, stamp: &str, label: &str) -> Result<u64, String> {
    if !saves.is_dir() {
        return Err(format!("{} has no saves yet", saves.display()));
    }
    let mut dir = backups.join(stamp);
    let mut n = 2;
    while dir.exists() {
        dir = backups.join(format!("{stamp}-{n}"));
        n += 1;
    }
    let files = copy_tree(saves, &dir.join("saves")).map_err(|e| format!("the backup was not made: {e}"))?;
    let _ = std::fs::write(dir.join("label.txt"), label);
    Ok(files)
}

/// The backups of a title, newest first.
pub fn list(backups: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(backups) else { return Vec::new() };
    let mut all: Vec<Backup> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("saves").is_dir())
        .map(|dir| Backup {
            stamp: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            label: std::fs::read_to_string(dir.join("label.txt")).unwrap_or_default().trim().to_owned(),
            bytes: size(&dir.join("saves")),
            dir,
        })
        .collect();
    all.sort_by(|a, b| b.stamp.cmp(&a.stamp));
    all
}

/// Puts `backup` back as the title's saves: the saves there now are backed
/// up first (labelled so), then set aside, then the backup copied in.
pub fn restore(backup: &Backup, saves: &Path, backups: &Path, stamp: &str) -> Result<(), String> {
    if saves.is_dir() {
        back_up(saves, backups, stamp, &format!("Before putting back {}", backup.stamp))?;
        let aside = saves.with_file_name(format!("saves.replaced-{stamp}"));
        std::fs::rename(saves, &aside).map_err(|e| format!("the saves could not be set aside: {e}"))?;
        // The copy is safe in the backup just made: the set-aside one goes.
        let _ = std::fs::remove_dir_all(&aside);
    }
    copy_tree(&backup.dir.join("saves"), saves).map(|_| ()).map_err(|e| format!("the backup was not put back: {e}"))
}

/// A stamp as people read it: `2026-12-10 18:21`.
pub fn readable(stamp: &str) -> String {
    let s = stamp.as_bytes();
    if s.len() >= 13 && s[8] == b'-' {
        format!("{}-{}-{} {}:{}", &stamp[0..4], &stamp[4..6], &stamp[6..8], &stamp[9..11], &stamp[11..13])
    } else {
        stamp.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_title_id_past_comments() {
        assert_eq!(id_in("<Game><TitleId><!-- x -->639AA8DD</TitleId></Game>"), Some(0x639A_A8DD));
        assert_eq!(id_in("<Game></Game>"), None);
        assert_eq!(saves_dir(Path::new("d"), 0xAB), Path::new("d").join("000000AB").join("saves"));
    }

    #[test]
    fn backs_up_lists_and_puts_back() {
        let root = std::env::temp_dir().join(format!("vibe-saves-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (saves, backups) = (root.join("data").join("saves"), root.join("backups"));
        std::fs::create_dir_all(saves.join("Slot")).unwrap();
        std::fs::write(saves.join("Slot").join("1"), b"first").unwrap();
        assert_eq!(back_up(&saves, &backups, "20261210-180000", "Chapter 1"), Ok(1));
        std::fs::write(saves.join("Slot").join("1"), b"second").unwrap();
        back_up(&saves, &backups, "20261210-190000", "").unwrap();
        let all = list(&backups);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].stamp, "20261210-190000");
        assert_eq!(all[1].label, "Chapter 1");
        restore(&all[1], &saves, &backups, "20261210-200000").unwrap();
        assert_eq!(std::fs::read(saves.join("Slot").join("1")).unwrap(), b"first");
        // What was there before is a backup of its own.
        let after = list(&backups);
        assert_eq!(after.len(), 3);
        assert!(after[0].label.starts_with("Before putting back"));
        assert_eq!(readable("20261210-180000"), "2026-12-10 18:00");
        let _ = std::fs::remove_dir_all(&root);
    }
}
