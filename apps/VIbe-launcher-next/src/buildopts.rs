//! The settings a title shows for an outside build, made from that build's
//! own files: the options its program's `play --help` lists (clap's layout:
//! `  -s, --name <VALUE>  what it does [default: x] [possible values: a, b]`),
//! and the switches its source reads from the environment (`var("NAME")`,
//! `var_os("NAME")`). Nothing is guessed beyond what those files say; an
//! option's place (Graphics or Build Options) goes by the words in its name
//! and description.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One option a build offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Opt {
    /// `--name` for a command-line option, the variable's name for a switch.
    pub key: String,
    /// Takes a value (`--name <VALUE>`, every switch); else a plain flag.
    pub value: bool,
    pub about: String,
    /// Its possible values, when listed.
    pub values: Vec<String>,
    pub default: String,
    /// Shown under Graphics rather than Build Options.
    pub graphics: bool,
    /// A switch read from the environment, not a command-line option.
    pub env: bool,
}

const GRAPHICS: &[&str] = &[
    "dlss", "fsr", "xess", "res", "resolution", "fps", "frame", "framegen", "scale", "fullscreen", "window", "texture", "aniso",
    "ray", "rt", "hdr", "vsync", "shadow", "quality", "upscal", "render", "picture", "4k", "1080", "1440", "preset", "sharp",
];

fn is_graphics(key: &str, about: &str) -> bool {
    let words: Vec<String> = format!("{key} {about}")
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    words.iter().any(|w| GRAPHICS.iter().any(|g| w == g || (g.len() > 3 && w.starts_with(g))))
}

/// The bracketed notes clap adds at a description's end.
fn notes(about: &str) -> (String, String, Vec<String>) {
    let mut text = about.to_owned();
    let mut default = String::new();
    let mut values = Vec::new();
    while let Some(open) = text.rfind('[') {
        let Some(close) = text[open..].find(']').map(|c| open + c) else { break };
        let inner = text[open + 1..close].to_owned();
        if let Some(d) = inner.strip_prefix("default: ") {
            default = d.trim().to_owned();
        } else if let Some(v) = inner.strip_prefix("possible values: ") {
            values = v.split(',').map(|x| x.trim().to_owned()).filter(|x| !x.is_empty()).collect();
        } else {
            break;
        }
        text.replace_range(open..=close, "");
        text = text.trim_end().to_owned();
    }
    (text.trim().to_owned(), default, values)
}

/// The options in a program's `--help` text.
pub fn parse_help(text: &str) -> Vec<Opt> {
    let mut out: Vec<Opt> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if trimmed.starts_with('-') && indent > 0 {
            // `-s, --name <VALUE>   about` or `--name   about`.
            let (head, about) = match trimmed.find("  ") {
                Some(at) => (&trimmed[..at], trimmed[at..].trim()),
                None => (trimmed, ""),
            };
            let Some(long) = head.split([',', ' ']).map(str::trim).find(|p| p.starts_with("--")) else { continue };
            let long = long.split('=').next().unwrap_or(long);
            if matches!(long, "--help" | "--version") || long.len() < 3 {
                continue;
            }
            let value = head.contains('<') || head.contains('=');
            let (about, default, values) = notes(about);
            out.push(Opt { key: long.to_owned(), value, graphics: is_graphics(long, &about), about, values, default, env: false });
        } else if indent > 6
            && !trimmed.is_empty()
            && let Some(last) = out.last_mut()
        {
            // A description's next line.
            let joined = format!("{} {}", last.about, trimmed);
            let (about, default, values) = notes(&joined);
            last.about = about;
            if !default.is_empty() {
                last.default = default;
            }
            if !values.is_empty() {
                last.values = values;
            }
            last.graphics = is_graphics(&last.key, &last.about);
        } else if !trimmed.is_empty() && indent == 0 && !out.is_empty() && trimmed.ends_with(':') {
            // A new heading (Options:, Arguments:) ends the description.
        }
    }
    out
}

/// The switch names a build's source reads (`var("NAME")`, `var_os("NAME")`),
/// in its `.rs` files, at most 4000 files deep.
pub fn env_switches(source: &Path) -> Vec<String> {
    let mut found = BTreeSet::new();
    let mut stack = vec![source.to_path_buf()];
    let mut seen = 0;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !name.starts_with('.') && name != "target" && name != "node_modules" {
                    stack.push(p);
                }
            } else if name.ends_with(".rs") {
                seen += 1;
                if seen > 4000 {
                    return found.into_iter().collect();
                }
                if let Ok(text) = std::fs::read_to_string(&p) {
                    found.extend(read_vars(&text));
                }
            }
        }
    }
    found.into_iter().collect()
}

/// The names in `var("NAME")` and `var_os("NAME")` calls of `text`.
pub fn read_vars(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for call in ["var(\"", "var_os(\""] {
        let mut rest = text;
        while let Some(at) = rest.find(call) {
            rest = &rest[at + call.len()..];
            let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            let good = name.len() > 2
                && name.contains('_')
                && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                && rest[name.len()..].starts_with('"');
            // The system's own, which no build's option is.
            let system = ["LOCALAPPDATA", "APPDATA", "USERPROFILE", "PROGRAMFILES", "CARGO_MANIFEST_DIR", "PATH"];
            if good && !system.iter().any(|s| name == *s || name.starts_with("CARGO_")) {
                out.push(name);
            }
        }
    }
    out
}

/// Every option a build offers: its `--help` options, then its switches.
pub fn options(help: &str, switches: &[String]) -> Vec<Opt> {
    let mut all = parse_help(help);
    for s in switches {
        all.push(Opt {
            key: s.clone(),
            value: true,
            about: String::new(),
            values: Vec::new(),
            default: String::new(),
            graphics: is_graphics(s, ""),
            env: true,
        });
    }
    all
}

/// The arguments and switches the values set give: a flag set to "1" is
/// passed, a value option with a value is passed with it, a switch with a
/// value is set. Options left empty are not passed.
pub fn args(opts: &[Opt], values: &BTreeMap<String, String>) -> (Vec<String>, BTreeMap<String, String>) {
    let (mut args, mut env) = (Vec::new(), BTreeMap::new());
    for o in opts {
        let Some(v) = values.get(&o.key).map(|v| v.trim()).filter(|v| !v.is_empty()) else { continue };
        match (o.env, o.value) {
            (true, _) => {
                env.insert(o.key.clone(), v.to_owned());
            }
            (false, true) => {
                args.push(o.key.clone());
                args.push(v.to_owned());
            }
            (false, false) => {
                if v == "1" {
                    args.push(o.key.clone());
                }
            }
        }
    }
    (args, env)
}

/// A build's program, for `play --help`: the first word of its start line
/// when that is a program in its source, else `target\release\<crate>.exe`
/// from its build line's `-p <crate>`.
pub fn program(source: &Path, run: &str, build: &[&str]) -> Option<std::path::PathBuf> {
    if let Some(first) = crate::builds::split(run).into_iter().next()
        && first.to_lowercase().ends_with(".exe")
    {
        let p = source.join(&first);
        if p.is_file() {
            return Some(p);
        }
    }
    for line in build {
        let words = crate::builds::split(line);
        if let Some(at) = words.iter().position(|w| w == "-p")
            && let Some(name) = words.get(at + 1)
        {
            let p = source.join("target").join("release").join(format!("{name}.exe"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP: &str = "Starts a title\n\nUsage: darner.exe play [OPTIONS] <GAME>\n\nArguments:\n  <GAME>  The title's program\n\n\
Options:\n      --res <RES>          Picture size [default: 1440p] [possible values: 1080p, 1440p, 4k]\n  \
-s, --model-s            Run as the smaller console\n      --dlss <MODE>        NVIDIA upscaling\n                           \
(needs the SDK) [possible values: off, quality]\n      --trace              Write a trace\n  -h, --help               Print help\n";

    #[test]
    fn reads_claps_options_with_their_values_and_places() {
        let all = parse_help(HELP);
        let keys: Vec<&str> = all.iter().map(|o| o.key.as_str()).collect();
        assert_eq!(keys, ["--res", "--model-s", "--dlss", "--trace"]);
        assert_eq!(all[0].values, ["1080p", "1440p", "4k"]);
        assert_eq!(all[0].default, "1440p");
        assert!(all[0].value && all[0].graphics);
        assert!(!all[1].value);
        assert_eq!(all[2].about, "NVIDIA upscaling (needs the SDK)");
        assert_eq!(all[2].values, ["off", "quality"]);
        assert!(all[2].graphics && !all[3].graphics);
    }

    #[test]
    fn finds_the_switches_a_source_reads() {
        let text = r#"let a = std::env::var("DARNER_DLSS"); let b = var_os("DARNER_TRACE_DIR"); var("LOCALAPPDATA"); var("lower_x"); var(name)"#;
        assert_eq!(read_vars(text), ["DARNER_DLSS", "DARNER_TRACE_DIR"]);
    }

    #[test]
    fn values_become_arguments_and_switches() {
        let mut all = parse_help(HELP);
        all.extend(options("", &["DARNER_DLSS".into()]));
        let set: BTreeMap<String, String> = [("--res", "4k"), ("--model-s", "1"), ("--trace", "0"), ("--dlss", ""), ("DARNER_DLSS", "1")]
            .into_iter()
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
            .collect();
        let (args, env) = args(&all, &set);
        assert_eq!(args, ["--res", "4k", "--model-s"]);
        assert_eq!(env.get("DARNER_DLSS").map(String::as_str), Some("1"));
    }
}
