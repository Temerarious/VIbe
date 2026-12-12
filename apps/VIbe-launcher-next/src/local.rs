//! Addresses kept on this PC only: `%APPDATA%\VIbe\local.txt`, one
//! `name=value` a line (`#` begins a comment). Some builds' pages, their
//! source and the forge mods come from are written in the catalog as
//! `{name}`, and filled in from this file; a build with a name the file does
//! not give is not listed, and with no `forge` line the Mods page fetches
//! nothing. The file is never part of the repository.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// The file.
pub fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("VIbe").join("local.txt"))
}

/// The value of `name`, if the file gives one.
pub fn get(name: &str) -> Option<&'static str> {
    static READ: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    READ.get_or_init(load).get(name).copied()
}

#[cfg(not(test))]
fn load() -> HashMap<String, &'static str> {
    file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| parse(&t)).unwrap_or_default()
}

/// Tests run with fixed example values, whatever this PC's file holds.
#[cfg(test)]
fn load() -> HashMap<String, &'static str> {
    parse("forge=https://forge.example\nmandy-page=https://mandy.example/releases\nmandy-author=mandy-team\nechidna-pkg=echidna\n")
}

fn parse(text: &str) -> HashMap<String, &'static str> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_owned(), &*Box::leak(v.trim().trim_end_matches('/').to_owned().into_boxed_str())))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// `text` with each `{name}` the file gives filled in. `None` when one of
/// `names` is in it and the file does not give it; other braces (such as
/// `{game}`) are left as they are.
pub fn fill(text: &'static str, names: &[&str]) -> Option<&'static str> {
    let mut out = text.to_owned();
    let mut changed = false;
    for n in names {
        let token = format!("{{{n}}}");
        if out.contains(&token) {
            out = out.replace(&token, get(n)?);
            changed = true;
        }
    }
    Some(if changed { Box::leak(out.into_boxed_str()) } else { text })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_and_values_and_leaves_other_braces() {
        let m = parse("# a comment\n forge = https://x.example/ \nempty=\n=no name\n");
        assert_eq!(m.get("forge").copied(), Some("https://x.example"));
        assert_eq!(m.len(), 1);
        assert_eq!(fill("{forge}/a \"{game}\"", &["forge"]), Some("https://forge.example/a \"{game}\""));
        assert_eq!(fill("{missing}/a", &["missing"]), None);
        assert_eq!(fill("plain", &["forge"]), Some("plain"));
    }
}
