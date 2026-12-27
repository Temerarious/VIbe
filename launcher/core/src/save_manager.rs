//! Tools > Saves: the active profile's saves, and the backups of them.
//!
//! A backup is a whole copy of the saves beside them
//! (`<data>/<title>/saves-backup-<stamp>`, as a save import leaves), or one
//! save Save Garage kept before it changed it
//! (`%LOCALAPPDATA%\SaveGarage\VIbe\backups\<name>`, with an `info.json`
//! that says where it came from). Restoring and deleting a save keep a backup
//! of the current saves first; only deleting a backup is final.

use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::{
    config,
    save_import::{self, Slot, copy_tree, install_staged_saves, plain_dir, title_id, validate_staged_saves},
};

const BACKUP: &str = "saves-backup-";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    /// Its folder's name.
    pub id: String,
    pub path: PathBuf,
    /// When it was made, in seconds.
    pub made: u64,
    pub bytes: u64,
    pub slots: Vec<Slot>,
    /// Save Garage's copy of one save.
    pub save_garage: bool,
    /// Whether it can go back into the active profile's saves.
    pub restorable: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saves {
    pub path: PathBuf,
    pub bytes: u64,
    pub slots: Vec<Slot>,
    pub backups: Vec<Backup>,
}

/// Save Garage's `info.json`.
#[derive(Deserialize)]
struct Info {
    from: PathBuf,
    version: u64,
    #[serde(default)]
    made: u64,
}

/// What Save Garage itself calls its folder for PC saves. Started by the
/// launcher it uses `KEPT` (`savegarage_start.py`).
const EARLIER: &str = "vodka";
const KEPT: &str = "VIbe";

/// Save Garage's folder for PC saves: the one it chose and the backups.
pub fn save_garage_folder() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(local).join("SaveGarage").join(KEPT))
}

/// Where Save Garage keeps the saves it changed.
pub fn save_garage_backups() -> Option<PathBuf> {
    Some(backups_in(&save_garage_folder()?))
}

/// Its own folder counts until it was started from here once.
fn backups_in(kept: &Path) -> PathBuf {
    let earlier = kept.with_file_name(EARLIER);
    let dir = if !kept.exists() && plain_dir(&earlier) { earlier } else { kept.to_owned() };
    dir.join("backups")
}

/// Moves what is in Save Garage's own folder to `kept`. Nothing there is
/// replaced: what both have stays where it is.
pub fn adopt_earlier(kept: &Path) -> Result<()> {
    let earlier = kept.with_file_name(EARLIER);
    if !plain_dir(&earlier) {
        return Ok(());
    }
    move_missing(&earlier, kept, 1)
}

fn move_missing(from: &Path, to: &Path, depth: u32) -> Result<()> {
    if !to.try_exists()? {
        return fs::rename(from, to).with_context(|| format!("Moving {}", from.display()));
    }
    if depth == 0 || !plain_dir(from) || !plain_dir(to) {
        return Ok(());
    }
    for entry in save_import::entries(from) {
        let next = if entry.file_name() == "backups" { 1 } else { 0 };
        move_missing(&entry.path(), &to.join(entry.file_name()), next)?;
    }
    // Only goes when nothing is left in it.
    let _ = fs::remove_dir(from);
    Ok(())
}

fn title_dir(data_dir: &Path) -> Result<PathBuf> {
    config::validate_path("dataDir", data_dir)?;
    Ok(data_dir.join(title_id()))
}

fn folders(dir: &Path) -> Vec<(String, PathBuf)> {
    if !plain_dir(dir) {
        return Vec::new();
    }
    save_import::entries(dir)
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(_, path)| plain_dir(path))
        .collect()
}

fn size(dir: &Path) -> u64 {
    let mut bytes = 0;
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in save_import::entries(&dir) {
            if plain_dir(&entry.path()) {
                pending.push(entry.path());
            } else {
                bytes += entry.metadata().map_or(0, |m| m.len());
            }
        }
    }
    bytes
}

/// A whole backup's stamp: nanoseconds since 1970.
fn stamp(name: &str) -> Option<u128> {
    name.strip_prefix(BACKUP).filter(|s| s.bytes().all(|b| b.is_ascii_digit()))?.parse().ok()
}

/// Save Garage's copy in `dir`: its version folder, and the container under
/// `saves` it came from (none when it is another profile's).
fn garage_copy(dir: &Path, saves: &Path) -> Option<(Info, PathBuf, Option<PathBuf>)> {
    let info: Info = serde_json::from_slice(&fs::read(dir.join("info.json")).ok()?).ok()?;
    let container = info.from.parent()?;
    let version = dir.join(container.file_name()?).join(format!("v{}", info.version));
    if !plain_dir(&version) {
        return None;
    }
    // `<saves>/<player>/<title>/<container>`: compare the resolved folders.
    let provider = container.parent().and_then(|p| fs::canonicalize(p).ok());
    let root = fs::canonicalize(saves).ok();
    let place = provider
        .zip(root)
        .filter(|(p, r)| p.strip_prefix(r).is_ok_and(|rest| rest.components().count() == 2))
        .and_then(|(p, _)| Some(p.join(container.file_name()?)));
    Some((info, version, place))
}

pub fn list(data_dir: &Path, garage: Option<&Path>) -> Result<Saves> {
    let title = title_dir(data_dir)?;
    let saves = title.join("saves");
    let mut backups: Vec<Backup> = folders(&title)
        .into_iter()
        .filter_map(|(id, path)| {
            let made = (stamp(&id)? / 1_000_000_000) as u64;
            let slots = save_import::slots(&path);
            let restorable = !slots.is_empty();
            Some(Backup { bytes: size(&path), id, path, made, slots, save_garage: false, restorable })
        })
        .collect();
    for (id, path) in garage.map(folders).unwrap_or_default() {
        let Some((info, version, place)) = garage_copy(&path, &saves) else { continue };
        let slot = save_import::container_slot(version.parent().unwrap_or(&path));
        backups.push(Backup {
            bytes: size(&path),
            id,
            made: info.made,
            restorable: slot.is_some() && place.is_some(),
            slots: slot.into_iter().collect(),
            path,
            save_garage: true,
        });
    }
    backups.sort_by(|a, b| b.made.cmp(&a.made).then_with(|| b.id.cmp(&a.id)));
    Ok(Saves { bytes: size(&saves), slots: save_import::slots(&saves), path: saves, backups })
}

/// Copies the current saves to a backup of their own.
pub fn back_up(data_dir: &Path) -> Result<PathBuf> {
    let title = title_dir(data_dir)?;
    let saves = title.join("saves");
    ensure!(plain_dir(&saves), "There are no saves to back up yet.");
    let staging = tempfile::tempdir_in(&title)?;
    let staged = staging.path().join("saves");
    copy_tree(&saves, &staged).context("Copying the saves")?;
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let backup = title.join(format!("{BACKUP}{now}"));
    ensure!(!backup.try_exists()?, "Backup already exists. Please try again.");
    fs::rename(&staged, &backup).context("Keeping the backup")?;
    Ok(backup)
}

fn find(data_dir: &Path, garage: Option<&Path>, id: &str, save_garage: bool) -> Result<Backup> {
    list(data_dir, garage)?
        .backups
        .into_iter()
        .find(|b| b.id == id && b.save_garage == save_garage)
        .context("That backup is gone. Refresh the list.")
}

/// Puts a backup's saves back. The current saves become a backup first.
pub fn restore(data_dir: &Path, garage: Option<&Path>, id: &str, save_garage: bool) -> Result<()> {
    let backup = find(data_dir, garage, id, save_garage)?;
    ensure!(backup.restorable, "This backup holds no save that can go back into this profile.");
    let title = title_dir(data_dir)?;
    let staging = tempfile::tempdir_in(&title)?;
    if !save_garage {
        let staged = staging.path().join("saves");
        copy_tree(&backup.path, &staged).context("Copying the backup")?;
        validate_staged_saves(&staged)?;
        install_staged_saves(&staged, &title)?;
        return Ok(());
    }
    let (_, version, place) = garage_copy(&backup.path, &title.join("saves")).context("That backup is gone. Refresh the list.")?;
    let place = place.context("This backup belongs to another profile.")?;
    let name = place.file_name().context("Unnamed save")?;
    // Checked as the layer will read it: in a container of the same name.
    let container = staging.path().join(name);
    fs::create_dir(&container)?;
    let staged = container.join("v1");
    copy_tree(&version, &staged).context("Copying the backup")?;
    ensure!(save_import::container_slot(&container).is_some(), "This backup is damaged and cannot be restored.");
    back_up(data_dir)?;
    fs::create_dir_all(&place)?;
    // Above every version there is, a torn one too, so that it is the current one.
    let next = save_import::highest_version(&place)?.checked_add(1).context("No version number left")?;
    fs::rename(&staged, place.join(format!("v{next}"))).context("Restoring the save")?;
    Ok(())
}

/// Deletes a backup for good.
pub fn delete_backup(data_dir: &Path, garage: Option<&Path>, id: &str, save_garage: bool) -> Result<()> {
    let backup = find(data_dir, garage, id, save_garage)?;
    fs::remove_dir_all(&backup.path).with_context(|| format!("Deleting {}", backup.path.display()))
}

/// Deletes one of the current saves, after a backup of all of them.
pub fn delete_save(data_dir: &Path, path: &Path) -> Result<()> {
    let saves = title_dir(data_dir)?.join("saves");
    if !save_import::slots(&saves).iter().any(|slot| slot.path == path) {
        bail!("That save is gone. Refresh the list.");
    }
    back_up(data_dir)?;
    fs::remove_dir_all(path).with_context(|| format!("Deleting {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_import::save_layout::{container_dir, manifest};

    const PLAYER: &str = "player/title";

    fn version(dir: &Path, name: &str, n: u64, body: &[u8]) {
        let version = dir.join(format!("v{n}"));
        fs::create_dir_all(&version).unwrap();
        fs::write(version.join("0"), body).unwrap();
        fs::write(version.join("manifest"), manifest(name, "A test save", &["save"])).unwrap();
    }

    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let provider = data.join(title_id()).join("saves").join(PLAYER);
        version(&container_dir(&provider, "SARC0000"), "SARC0000", 3, b"first");
        version(&container_dir(&provider, "SARC0001"), "SARC0001", 1, b"second");
        version(&container_dir(&provider, "Player"), "Player", 1, b"player");
        let garage = temp.path().join("garage");
        (temp, data, garage)
    }

    fn container(data: &Path, name: &str) -> PathBuf {
        container_dir(&data.join(title_id()).join("saves").join(PLAYER), name)
    }

    fn garage_backup(garage: &Path, from: &Path, name: &str, body: &[u8]) {
        let dir = garage.join(format!("20260101-000000-{name}-v2"));
        version(&dir.join(from.file_name().unwrap()), name, 2, body);
        let info = serde_json::json!({ "from": from.join("v2"), "version": 2, "slot": name, "made": 5 });
        fs::write(dir.join("info.json"), info.to_string()).unwrap();
    }

    #[test]
    fn a_deleted_save_comes_back_from_its_backup() {
        let (_temp, data, garage) = fixture();
        let before = list(&data, Some(&garage)).unwrap();
        assert_eq!(before.slots.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["SARC0000", "SARC0001"]);
        assert_eq!(before.slots[0].title, "A test save");
        assert!(before.backups.is_empty());
        delete_save(&data, &before.slots[1].path).unwrap();
        let after = list(&data, None).unwrap();
        assert_eq!((after.slots.len(), after.backups.len(), after.backups[0].slots.len()), (1, 1, 2));
        restore(&data, None, &after.backups[0].id, false).unwrap();
        let restored = list(&data, None).unwrap();
        // The saves replaced are a backup too, and the one restored is kept.
        assert_eq!((restored.slots.len(), restored.backups.len()), (2, 2));
        assert!(container(&data, "Player").join("v1/0").is_file());
        delete_backup(&data, None, &after.backups[0].id, false).unwrap();
        assert_eq!(list(&data, None).unwrap().backups.len(), 1);
    }

    #[test]
    fn save_garage_backups_return_as_the_newest_version() {
        let (_temp, data, garage) = fixture();
        let place = container(&data, "SARC0000");
        garage_backup(&garage, &place, "SARC0000", b"older");
        let backup = list(&data, Some(&garage)).unwrap().backups.remove(0);
        assert!(backup.save_garage && backup.restorable);
        assert_eq!((backup.made, backup.slots[0].name.as_str()), (5, "SARC0000"));
        restore(&data, Some(&garage), &backup.id, true).unwrap();
        assert_eq!(fs::read(place.join("v4/0")).unwrap(), b"older");
        assert_eq!(fs::read(place.join("v3/0")).unwrap(), b"first");
        assert_eq!(list(&data, None).unwrap().backups.len(), 1);
        delete_backup(&data, Some(&garage), &backup.id, true).unwrap();
        assert!(!backup.path.exists());
    }

    #[test]
    fn backups_move_to_the_folder_of_our_name() {
        let temp = tempfile::tempdir().unwrap();
        let (kept, earlier) = (temp.path().join(KEPT), temp.path().join(EARLIER));
        let put = |file: PathBuf, text: &str| {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        let read = |file: PathBuf| fs::read_to_string(file).unwrap();
        // Nothing yet: nothing to do, and nothing made.
        adopt_earlier(&kept).unwrap();
        assert!(!kept.exists());
        put(earlier.join("folder.json"), "chosen");
        put(earlier.join("backups/one/info.json"), "one");
        assert_eq!(backups_in(&kept), earlier.join("backups"));
        adopt_earlier(&kept).unwrap();
        assert!(!earlier.exists());
        assert_eq!(backups_in(&kept), kept.join("backups"));
        assert_eq!(read(kept.join("folder.json")), "chosen");
        // Save Garage started on its own since: its new backups come too, and
        // nothing here is replaced.
        put(earlier.join("folder.json"), "other");
        put(earlier.join("backups/one/info.json"), "changed");
        put(earlier.join("backups/two/info.json"), "two");
        adopt_earlier(&kept).unwrap();
        assert_eq!(read(kept.join("folder.json")), "chosen");
        assert_eq!(read(kept.join("backups/one/info.json")), "one");
        assert_eq!(read(kept.join("backups/two/info.json")), "two");
        assert_eq!(read(earlier.join("backups/one/info.json")), "changed");
    }

    #[test]
    fn another_profiles_save_garage_backup_is_listed_but_not_restored() {
        let (temp, data, garage) = fixture();
        let other = container_dir(&temp.path().join("other").join(PLAYER), "SARC0000");
        fs::create_dir_all(&other).unwrap();
        garage_backup(&garage, &other, "SARC0000", b"other");
        let backup = list(&data, Some(&garage)).unwrap().backups.remove(0);
        assert!(!backup.restorable);
        assert!(restore(&data, Some(&garage), &backup.id, true).is_err());
        assert_eq!(fs::read(container(&data, "SARC0000").join("v3/0")).unwrap(), b"first");
    }

    #[test]
    fn only_listed_folders_can_be_deleted() {
        let (_temp, data, garage) = fixture();
        let title = data.join(title_id());
        fs::create_dir_all(title.join("saves-backup-mine")).unwrap();
        fs::create_dir_all(garage.join("no-info")).unwrap();
        for id in ["saves", "..", "saves-backup-mine", "", "no-info"] {
            assert!(delete_backup(&data, Some(&garage), id, false).is_err());
            assert!(delete_backup(&data, Some(&garage), id, true).is_err());
        }
        assert!(delete_save(&data, &title).is_err());
        assert!(delete_save(&data, &container(&data, "Player")).is_err());
        assert_eq!(list(&data, None).unwrap().slots.len(), 2);
        assert!(title.join("saves-backup-mine").is_dir() && garage.join("no-info").is_dir());
    }
}
