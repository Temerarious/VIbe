//! The title's id, read from its manifest (`MicrosoftGame.config` beside the
//! executable, `Game/TitleId`) as the layer reads it (`VIbe-hle` `runtime`).
//! The layer keeps the title's data, saves and settings in a folder of that
//! name under the data directory, so the launcher learns the id from the
//! game folder rather than knowing it.

use std::path::Path;
use std::sync::RwLock;

/// Used before a game folder is known (and in tests): a folder name only.
const UNKNOWN: &str = "title";

static ID: RwLock<String> = RwLock::new(String::new());

/// The id in a manifest's text: eight hex digits, upper case.
pub fn from_manifest(text: &str) -> Option<String> {
    let start = text.find("<TitleId>")? + "<TitleId>".len();
    let end = start + text[start..].find("</TitleId>")?;
    let id = text[start..end].trim();
    (id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_ascii_uppercase())
}

/// Reads the id from `game_dir`'s manifest and keeps it; false when the
/// folder has none.
pub fn learn(game_dir: &Path) -> bool {
    let Some(id) = std::fs::read_to_string(game_dir.join("MicrosoftGame.config"))
        .ok()
        .and_then(|text| from_manifest(&text))
    else {
        return false;
    };
    if let Ok(mut kept) = ID.write() {
        *kept = id;
    }
    true
}

/// The title's folder name under a data directory.
pub fn id() -> String {
    ID.read()
        .ok()
        .filter(|id| !id.is_empty())
        .map(|id| id.clone())
        .unwrap_or_else(|| UNKNOWN.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_id_from_a_manifest() {
        let text = "<Game><Identity Name=\"x\"/><TitleId>1a2b3c4d</TitleId></Game>";
        assert_eq!(from_manifest(text).as_deref(), Some("1A2B3C4D"));
        assert_eq!(from_manifest("<Game><TitleId>nothex!!</TitleId></Game>"), None);
        assert_eq!(from_manifest("<Game/>"), None);
    }
}
