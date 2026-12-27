//! The rules' table as text, with the words it takes from the title's programs spelled out. `VIbe_OWN_PROGRAMS`: a folder
//! with the programs of the player's own copy, as `.bin` files; nothing of theirs is in this source.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::Path;

use fidelity_shader::{Container, FourCC, emit, native_programs};

pub fn programs() -> HashMap<(usize, u64), Vec<u8>> {
    let folder = std::env::var_os("VIbe_OWN_PROGRAMS").into_iter().filter_map(|folder| std::fs::read_dir(folder).ok());
    let files = folder.flatten().flatten().filter_map(|file| std::fs::read(file.path()).ok());
    let all = files.filter_map(|file| native_programs(Container::parse(&file).ok()?.part(FourCC::DXIL)?.data).ok());
    all.flatten().map(|p| ((p.code.len(), emit::code_key(&p.code)), p.code)).collect()
}

fn field(rule: &str, name: &str) -> Option<u64> {
    let value = rule.split(&format!("{name}: ")).nth(1)?.split(',').next()?.trim().replace('_', "");
    value.strip_prefix("0x").map_or_else(|| value.parse().ok(), |hex| u64::from_str_radix(hex, 16).ok())
}

/// `emit/by_hash/code.rs`. (Without the programs it is as it stands there.)
pub fn table() -> String {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/emit/by_hash/code.rs")).unwrap();
    let programs = programs();
    let mut rules = text.split("Code {");
    let mut all = rules.next().unwrap().to_owned();
    for rule in rules {
        all += "Code {";
        let title = field(rule, "len").zip(field(rule, "fnv")).and_then(|(len, fnv)| programs.get(&(len as usize, fnv)));
        let Some(((title, from), (head, list))) = title.zip(field(rule, "from")).zip(rule.split_once("words: &[")) else {
            all += rule;
            continue;
        };
        let word = |at: usize| format!("0x{:08X}, ", u32::from_le_bytes(title[at..at + 4].try_into().unwrap()));
        let (mut at, mut inside) = (from as usize, true);
        all += head;
        all += "words: &[";
        for line in list.split_inclusive('\n') {
            let code = line.split("//").next().unwrap().trim();
            let given = |name: &str| code.strip_prefix(name)?.strip_suffix("),").map(str::to_owned);
            if let Some(n) = given("keep(").filter(|_| inside) {
                (0..n.parse::<usize>().unwrap()).for_each(|i| all += &word(at + 4 * i));
                all += "\n";
                at += 4 * n.parse::<usize>().unwrap();
            } else if let Some(place) = given("own(0x").filter(|_| inside) {
                all += &word(usize::from_str_radix(&place, 16).unwrap());
                all += "\n";
                at += 4;
            } else {
                at += 4 * code.matches("0x").count();
                inside &= !code.contains(']');
                all += line;
            }
        }
    }
    all
}

/// As in `emit/by_hash.rs`.
pub const fn keep(n: u32) -> u32 {
    0xC7AB_0000 | n
}

pub const fn own(at: u32) -> u32 {
    0xC7AC_0000 | at / 4
}

pub fn spelled(words: &[u32], from: usize, title: &[u8]) -> Vec<u32> {
    let word = |at: usize| u32::from_le_bytes(title[at..at + 4].try_into().unwrap());
    let mut all = Vec::new();
    for &w in words {
        match w >> 16 {
            0xC7AB => (0..w & 0xFFFF).for_each(|_| all.push(word(from + 4 * all.len()))),
            0xC7AC => all.push(word((w & 0xFFFF) as usize * 4)),
            _ => all.push(w),
        }
    }
    all
}

/// The code of the program whose rules are kept under `fnv`.
pub fn code_of(fnv: &str) -> Vec<u8> {
    let fnv = u64::from_str_radix(fnv.trim_start_matches("0x").replace('_', "").as_str(), 16).unwrap();
    programs().into_iter().find(|(key, _)| key.1 == fnv).expect("the title's programs").1
}

/// Its words from byte `from` up to `to`.
pub fn stretch(code: &[u8], from: usize, to: usize) -> Vec<u32> {
    code[from..to].chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect()
}
