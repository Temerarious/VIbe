//! Starting a run under NVIDIA Nsight Graphics (Experimental!): its
//! command-line tool `ngfx.exe` starts VIbe with the tool injected, as
//! `livetrace.cmd` did by hand. F11 in the game takes a GPU trace (again
//! for each press) or a whole-frame capture. The game's output still comes
//! through `ngfx`, so the run's log is as complete as without it.
//!
//! Nothing is downloaded or installed: Nsight Graphics has to be installed
//! from NVIDIA already. The trace or capture goes to a folder of the run's
//! own under the data folder's `nsight` folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// What Nsight does in a run.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Mode {
    #[default]
    Off,
    /// GPU Trace Profiler: F11 traces the card's work for 0.7 s.
    Trace,
    /// Graphics Capture: F11 captures one whole frame.
    Capture,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Off => "Off",
            Mode::Trace => "GPU trace (F11)",
            Mode::Capture => "Frame capture (F11)",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Trace => "trace",
            Mode::Capture => "capture",
        }
    }
}

/// A run under Nsight: what is taken, with which `ngfx.exe`, for which card,
/// into which folder.
#[derive(Clone, Debug)]
pub struct Run {
    pub mode: Mode,
    pub ngfx: PathBuf,
    /// Nsight's name for the card's architecture; none: not known, and the
    /// trace is taken with Nsight's own metrics.
    pub arch: Option<&'static str>,
    pub out: PathBuf,
}

/// How long one trace lasts: as the live trace of 10 Dec, several frames at
/// the 70 to 100 ms the card takes now.
const TRACE_MS: u32 = 700;

/// The newest Nsight Graphics installed under Program Files.
pub fn find_ngfx() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramFiles").map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from);
    let dir = base.join("NVIDIA Corporation");
    let mut found: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(&dir)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let version = name.strip_prefix("Nsight Graphics")?.trim().to_owned();
            let exe = e.path().join("host").join("windows-desktop-nomad-x64").join("ngfx.exe");
            exe.is_file().then(|| (version_of(&version), exe))
        })
        .collect();
    found.sort();
    found.pop().map(|(_, exe)| exe)
}

/// "2026.4.0" as numbers, for finding the newest.
fn version_of(text: &str) -> Vec<u32> {
    text.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok()).collect()
}

/// Nsight's architecture name for the first NVIDIA card, from `nvidia-smi`.
pub fn architecture() -> Option<&'static str> {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new("nvidia-smi");
    c.args(["--query-gpu=name", "--format=csv,noheader"]).creation_flags(0x0800_0000);
    let out = c.output().ok()?;
    arch_of(String::from_utf8_lossy(&out.stdout).lines().next()?)
}

/// The architecture for a card's name, as Nsight lists them in its help.
fn arch_of(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_uppercase();
    let has = |s: &str| n.contains(s);
    if has("RTX 50") || has("BLACKWELL") || has("RTX PRO") {
        Some("Blackwell GB20x")
    } else if has("RTX 40") || has(" ADA") {
        Some("Ada")
    } else if has("RTX 30") || has("RTX A") || has(" A10") || has(" A40") {
        Some("Ampere GA10x")
    } else if has("RTX 20") || has("GTX 16") || has("TITAN RTX") || has("QUADRO RTX") {
        Some("Turing")
    } else {
        None
    }
}

/// The folder a run's traces or capture go to.
pub fn out_dir(data_root: Option<&Path>, mode: Mode, stamp: &str) -> PathBuf {
    let base = data_root.map_or_else(|| crate::settings::runs_dir().join("nsight"), |r| r.join("nsight"));
    base.join(format!("{}-{stamp}", mode.key()))
}

/// `ngfx.exe` starting `exe` with `args` and the switches `env`, set both on
/// the process and in `--env` (as `livetrace.cmd` passed them).
pub fn command(run: &Run, exe: &Path, dir: &Path, args: &[String], env: &BTreeMap<String, String>) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new(&run.ngfx);
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c.args(ngfx_args(run, exe, dir, args, env));
    c
}

fn ngfx_args(run: &Run, exe: &Path, dir: &Path, args: &[String], env: &BTreeMap<String, String>) -> Vec<String> {
    let activity = match run.mode {
        Mode::Trace => "GPU Trace Profiler",
        Mode::Capture | Mode::Off => "Graphics Capture",
    };
    let mut a: Vec<String> = vec![
        "--activity".into(),
        activity.into(),
        "--exe".into(),
        exe.display().to_string(),
        "--dir".into(),
        dir.display().to_string(),
        "--args".into(),
        args.iter().map(|s| quote(s)).collect::<Vec<_>>().join(" "),
        "--env".into(),
        env_text(env),
        "--output-dir".into(),
        run.out.display().to_string(),
        "--no-timeout".into(),
    ];
    match run.mode {
        Mode::Trace => {
            a.extend(["--start-after-hotkey", "--max-duration-ms"].map(String::from));
            a.push(TRACE_MS.to_string());
            if let Some(arch) = run.arch {
                // Turing has no "Top-Level Triage" set: Nsight's default there.
                if arch != "Turing" {
                    a.extend(["--architecture".into(), arch.into(), "--metric-set-name".into(), "Top-Level Triage".into()]);
                }
            }
            a.extend(["--real-time-shader-profiler", "--set-gpu-clocks", "unaltered", "--auto-export", "--keep-going"].map(String::from));
        }
        Mode::Capture | Mode::Off => {
            a.extend(["--hotkey-capture", "--frame-count", "1"].map(String::from));
        }
    }
    a
}

/// An argument for `--args`: quoted when it holds a space.
fn quote(s: &str) -> String {
    if s.contains(' ') || s.is_empty() { format!("\"{s}\"") } else { s.to_owned() }
}

/// `"FOO=1; BAR=0; "`. A value with a `;` cannot be written there: it
/// reaches the game from the process's own environment only.
fn env_text(env: &BTreeMap<String, String>) -> String {
    env.iter().filter(|(k, v)| !k.contains(';') && !v.contains(';')).map(|(k, v)| format!("{k}={v}; ")).collect()
}

/// The game's process id in `ngfx`'s line "Launched process: VIbe.exe (pid: 14324)".
pub fn launched_pid(line: &str) -> Option<u32> {
    let rest = &line[line.find("Launched process:")?..];
    let at = rest.find("(pid:")? + 5;
    rest[at..].trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// Whether process `pid` still runs, and its exit code once it has ended.
pub fn exit_code(pid: u32) -> Option<Option<i32>> {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: a handle opened, read and closed here.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        if !ok {
            return None;
        }
        Some((code != STILL_ACTIVE as u32).then_some(code as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_get_nsights_architecture_names() {
        assert_eq!(arch_of("NVIDIA GeForce RTX 3060"), Some("Ampere GA10x"));
        assert_eq!(arch_of("NVIDIA GeForce RTX 4090"), Some("Ada"));
        assert_eq!(arch_of("NVIDIA GeForce RTX 5080"), Some("Blackwell GB20x"));
        assert_eq!(arch_of("NVIDIA GeForce GTX 1660 SUPER"), Some("Turing"));
        assert_eq!(arch_of("NVIDIA GeForce GTX 1080"), None);
    }

    #[test]
    fn reads_the_games_process_id() {
        assert_eq!(launched_pid("Launched process: VIbe.exe (pid: 14324)"), Some(14324));
        assert_eq!(launched_pid("Launching process..."), None);
    }

    #[test]
    fn newest_version_sorts_last() {
        let mut v = [version_of("2026.4.0"), version_of("2025.5.1"), version_of("2026.10.0")];
        v.sort();
        assert_eq!(v[2], vec![2026, 10, 0]);
    }

    #[test]
    fn a_trace_waits_for_f11_and_keeps_going() {
        let run = Run { mode: Mode::Trace, ngfx: "ngfx.exe".into(), arch: Some("Ampere GA10x"), out: r"D:\out".into() };
        let env = BTreeMap::from([("VIbe_A".to_owned(), "1".to_owned()), ("VIbe_B".to_owned(), "x;y".to_owned())]);
        let args = ["run".to_owned(), r"C:\Games\a b\t.exe".to_owned(), "--execute".to_owned()];
        let a = ngfx_args(&run, Path::new("VIbe.exe"), Path::new(r"C:\VIbe"), &args, &env);
        let at = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].clone());
        assert_eq!(at("--activity").as_deref(), Some("GPU Trace Profiler"));
        assert_eq!(at("--args").as_deref(), Some(r#"run "C:\Games\a b\t.exe" --execute"#));
        assert_eq!(at("--env").as_deref(), Some("VIbe_A=1; "));
        assert_eq!(at("--metric-set-name").as_deref(), Some("Top-Level Triage"));
        assert!(a.iter().any(|x| x == "--start-after-hotkey") && a.iter().any(|x| x == "--keep-going"));
    }

    #[test]
    fn a_capture_takes_one_frame_on_f11() {
        let run = Run { mode: Mode::Capture, ngfx: "ngfx.exe".into(), arch: None, out: r"D:\out".into() };
        let a = ngfx_args(&run, Path::new("VIbe.exe"), Path::new("."), &[], &BTreeMap::new());
        assert!(a.windows(2).any(|w| w[0] == "--activity" && w[1] == "Graphics Capture"));
        assert!(a.windows(2).any(|w| w[0] == "--frame-count" && w[1] == "1"));
        assert!(!a.iter().any(|x| x == "--architecture"));
    }
}
