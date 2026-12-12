//! VIbe Launcher: a window for testing this build of VIbe, over its own
//! programs. It keeps a library of titles (list, grid or gallery, with names,
//! covers and notes the user sets), starts runs with the console profile,
//! picture, DLSS and test switches chosen, and runs builds, shader warm-ups
//! and VIbe's own checks with progress bars instead of console windows. Its
//! switches are VIbe's own: the base set is read from `VIbe play`'s table in
//! this repository. It starts other programs only (VIbe's own, the script
//! that downloads NVIDIA's files, and git for updates) and holds none of
//! VIbe's code.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(non_snake_case)] // the crate is named VIbe_launcher, after the project

#[cfg(windows)]
mod art;
#[cfg(windows)]
mod banner;
#[cfg(windows)]
mod dlssg;
#[cfg(windows)]
mod jobs;
#[cfg(windows)]
mod builds;
/// A title's mods: kept, placed into a build's mods folder, fetched from sites.
#[cfg(windows)]
mod heap;
#[cfg(windows)]
mod mods;
/// Addresses kept on this PC only (`%APPDATA%\VIbe\local.txt`).
#[cfg(windows)]
mod local;
#[cfg(windows)]
mod profiles;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod splash;
#[cfg(windows)]
mod switches;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod update;

#[cfg(windows)]
fn main() -> eframe::Result<()> {
    if forward_to_newer() {
        return Ok(());
    }
    let logo = art::logo(128);
    let icon = eframe::egui::IconData { rgba: logo.rgba8(), width: logo.w as u32, height: logo.h as u32 };
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("VIbe Launcher")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([820.0, 520.0])
        .with_icon(icon);
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("VIbe Launcher", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))
}

/// An installed copy starts the launcher built in the VIbe folder when that
/// one is newer, so the installed program is always the current one, as
/// `VIbe-Launcher.cmd` is. True when it did.
#[cfg(windows)]
fn forward_to_newer() -> bool {
    if std::env::var_os("VIbe_LAUNCHER_FORWARDED").is_some() {
        return false;
    }
    let (Ok(me), Some(root)) = (std::env::current_exe(), settings::installed_root()) else {
        return false;
    };
    let built = root.join("target").join("release").join("VIbe-launcher.exe");
    if built == me {
        return false;
    }
    let time = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match (time(&built), time(&me)) {
        (Some(b), Some(m)) if b > m => {
            std::process::Command::new(&built).env("VIbe_LAUNCHER_FORWARDED", "1").current_dir(&root).spawn().is_ok()
        }
        _ => false,
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("VIbe Launcher runs on Windows only, as VIbe does.");
}
