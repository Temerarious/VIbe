//! The VIbe launcher's backend, without a window of its own: the launcher's
//! pages call it, and it tells them what happens through [`AppHandle`]'s
//! events. Adapted from The VTLE Project Umbrella's launcher backend (GPL-3.0-or-later).
#![allow(non_snake_case)] // the crate is named after the project

pub mod bases;
pub mod bindings;
pub mod cleanup;
pub mod config;
pub mod cpu;
mod family;
mod github;
pub mod hardware;
pub mod local_base;
pub mod mod_settings;
pub mod mods;
pub mod music;
mod names;
pub mod oceanbridge;
pub mod pcsetup;
pub mod process;
pub mod profiles;
pub mod recommend;
pub mod runtimes;
pub mod save_import;
pub mod save_manager;
pub mod savegarage;
pub mod settings;
pub mod store;
pub mod title;
pub mod updater;
pub mod vibestation;
mod events;

pub use events::{AppHandle, Emitter, Event, Manager, Window};
/// For the launcher, which reads the events' payloads.
pub use serde_json;

use std::path::PathBuf;

/// `VIbe-BUILD-ID:<id>;` in the launcher's program, for
/// scripts/build-release.ps1 and the updater to check. The launcher keeps it
/// (`std::hint::black_box`).
#[used]
pub static BUILD_ID: &str = concat!("VIbe-BUILD-ID:", env!("VIbe_BUILD_ID"), ";");

/// Where the launcher keeps its settings (`launcher-config.json`) and, unless
/// a portable install keeps them beside it, the title's data and the cache:
/// `%APPDATA%\app.temerarious.vibe`. The installer can fill it from the
/// VTLE launcher's own folder on first install.
pub fn home() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .filter(|v| !v.is_empty())
        .map(|dir| PathBuf::from(dir).join("app.temerarious.vibe"))
}
