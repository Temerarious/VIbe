//! The switches a run and a warm-up get. The base set is read from this
//! repository, so the launcher and the scripts never drift apart: by default
//! the tested base of `scripts\play-base.ps1` (its `$settings` table), or
//! `VIbe play`'s own (the `SETTINGS` table of `apps\VIbe\src\play.rs`, with
//! the title's ray tracing). The run options are turned into switches as both
//! turn their own options into them; test groups and the user's own lines go
//! on top. Nothing here reads another project's settings or the F1 menu's
//! saved file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::settings::{Base, Console, DlssMode, DlssPreset, LaunchOptions, Picture, WindowMode};

/// A group of test switches the user can tick, several at once. An empty
/// value turns a switch off (it is not passed at all).
pub struct Group {
    pub id: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub vars: &'static [(&'static str, &'static str)],
    /// Read by the diagnostics build only.
    pub diag: bool,
}

pub const GROUPS: &[Group] = &[
    Group {
        id: "no-ray-tracing",
        label: "Without ray tracing",
        about: "Turns off VIbe_BVH_BUILDER: the title's own ray tracing (its structure builder and ray programs) does not \
                run; the light and reflection estimates stand in for it. Faster.",
        vars: &[("VIbe_BVH_BUILDER", "")],
        diag: false,
    },
    Group {
        id: "rt-in-shader",
        label: "Ray walks in shader code",
        about: "VIbe_RT_NATIVE=0: the title's ray walks are computed in shader code, as before, instead of by the PC's own \
                ray tracing (for cards without ray queries, or to compare).",
        vars: &[("VIbe_RT_NATIVE", "0")],
        diag: false,
    },
    Group {
        id: "no-water-light",
        label: "Water light off",
        about: "Turns off VIbe_WATER_LIGHT: the water's tiled light programs are left out (darker, bluer water).",
        vars: &[("VIbe_WATER_LIGHT", "")],
        diag: false,
    },
    Group {
        id: "no-light-estimate",
        label: "No light estimate",
        about: "Turns off VIbe_AMBIENT (0.8 by default): the title's own output where its rays find nothing (black indoors).",
        vars: &[("VIbe_AMBIENT", "")],
        diag: false,
    },
    Group {
        id: "no-reflection-estimate",
        label: "No reflection estimate",
        about: "Turns off VIbe_AMBIENT_SPECULAR: missed reflection rays keep the sky's light instead of the estimate from \
                the light on screen.",
        vars: &[("VIbe_AMBIENT_SPECULAR", "")],
        diag: false,
    },
    Group {
        id: "no-fog-cap",
        label: "No fog cap",
        about: "Turns off VIbe_AMBIENT_AIR (1.5 by default): the fog's light is not capped.",
        vars: &[("VIbe_AMBIENT_AIR", "")],
        diag: false,
    },
    Group {
        id: "run-left-out",
        label: "Run heat haze and decal defrag",
        about: "Empties VIbe_LEAVE_OUT: the two passes left out by default run (slower; the haze smears).",
        vars: &[("VIbe_LEAVE_OUT", "")],
        diag: false,
    },
    Group {
        id: "no-early-depth",
        label: "No early depth test",
        about: "Turns off VIbe_EARLY_DEPTH: pixel programs no longer keep the console's early depth test.",
        vars: &[("VIbe_EARLY_DEPTH", "")],
        diag: false,
    },
    Group {
        id: "pool-small-off",
        label: "Small textures apart",
        about: "VIbe_POOL_SMALL=0: each small texture in a 64 KiB place of its own, as before, instead of the 4 KiB places \
                that save the card's memory.",
        vars: &[("VIbe_POOL_SMALL", "0")],
        diag: false,
    },
    Group {
        id: "no-soft-views",
        label: "No soft views",
        about: "Turns off VIbe_SOFT_VIEWS: the title's page-mapping copies are made with Windows views again (the cut \
                freezes may come back).",
        vars: &[("VIbe_SOFT_VIEWS", "")],
        diag: false,
    },
    Group {
        id: "stats-panel",
        label: "Stats panel at start",
        about: "VIbe_PANEL=1: the F3 stats panel from the start.",
        vars: &[("VIbe_PANEL", "1")],
        diag: false,
    },
    Group {
        id: "no-fps-line",
        label: "No FPS line",
        about: "VIbe_FPS_LINE=0: no frame rate at the top of the window (the F1 menu turns it back on).",
        vars: &[("VIbe_FPS_LINE", "0")],
        diag: false,
    },
    Group {
        id: "mouse-capture",
        label: "Mouse capture",
        about: "VIbe_MOUSE_CAPTURE=1: the mouse is held in the game's window while it has the focus, and its movement goes \
                to the title.",
        vars: &[("VIbe_MOUSE_CAPTURE", "1")],
        diag: false,
    },
    Group {
        id: "english-keyboard",
        label: "English keyboard",
        about: "VIbe_IME_ENGLISH=1: the game's window switches to the US English keyboard layout, whatever the system's \
                input language.",
        vars: &[("VIbe_IME_ENGLISH", "1")],
        diag: false,
    },
    Group {
        id: "dred-light",
        label: "Device-removed data (light)",
        about: "VIbe_D3D12_DRED=light: after a device removal, which list the GPU stopped in, at which command, and the \
                pipelines that list binds. Diagnostics build only.",
        vars: &[("VIbe_D3D12_DRED", "light")],
        diag: true,
    },
    Group {
        id: "d3d12-debug",
        label: "D3D12 debug layer",
        about: "VIbe_D3D12_DEBUG=1: Microsoft's debug layer checks every call (much slower; needs Windows' Graphics Tools). \
                Diagnostics build only.",
        vars: &[("VIbe_D3D12_DEBUG", "1")],
        diag: true,
    },
    Group {
        id: "lock-hooks",
        label: "Count the title's locks",
        about: "VIbe_LOCK_HOOKS=1: hooks in the title's lock and unlock of memory the card reads; every 5 s the log says \
                how much of what the write watch found written the unlocks had told of. Counting only: nothing is copied \
                differently.",
        vars: &[("VIbe_LOCK_HOOKS", "1")],
        diag: false,
    },
    Group {
        id: "heap-hooks",
        label: "Count the title's heap statements (Experimental!)",
        about: "VIbe_HEAP_HOOKS=1: hooks in the title's write-back of memory and its enqueue of lists; every 5 s the log says \
                how much of what the write watch found written these had told of, beside the locks. Counting only: nothing \
                is copied differently. Three more hooks in the title's code: turn it off if a run does not start.",
        vars: &[("VIbe_HEAP_HOOKS", "1")],
        diag: false,
    },
    Group {
        id: "heap-view-windows",
        label: "Fit the heap views' windows (Experimental!)",
        about: "VIbe_HEAP_VIEW_WINDOW_KB=64: the copies of title memory that views in the view heaps ask for end near the \
                buffer each view reads, on a 64 KiB grid, instead of taking its whole 4 MiB. The textures the title places \
                beside those buffers are then neither copied nor watched with them. Other asks keep the 4 MiB windows.",
        vars: &[("VIbe_HEAP_VIEW_WINDOW_KB", "64")],
        diag: false,
    },
    Group {
        id: "send-from-read",
        label: "Send window bytes straight from where they were read (Experimental!)",
        about: "VIbe_SEND_FROM_READ=1: the card copies the changed bytes of windows on the card tile by tile straight from \
                the memory they were read into, instead of from a second copy in upload memory. Saves a copy on the CPU; \
                the card then reads that memory over the bus.",
        vars: &[("VIbe_SEND_FROM_READ", "1")],
        diag: false,
    },
    Group {
        id: "guard-first",
        label: "Ask about written title views on one thread before spreading refreshes over threads (Experimental!)",
        about: "VIbe_GUARD_FIRST=1: before a flush's refreshes go to several threads, the guards of the title's view memory \
                are asked on the submitting thread, one copy after another, so the threads do not queue on the guards' lock.",
        vars: &[("VIbe_GUARD_FIRST", "1")],
        diag: false,
    },
    Group {
        id: "keep-read-states",
        label: "Keep textures in the read state they are in (Experimental!)",
        about: "VIbe_KEEP_READ_STATES=1: a texture that is only read is not moved between read states from draw to draw; a \
                read its state does not allow moves it to both reads at once. Fewer waits on the card.",
        vars: &[("VIbe_KEEP_READ_STATES", "1")],
        diag: false,
    },
    Group {
        id: "same-user-data",
        label: "Send only changed draw constants (Experimental!)",
        about: "VIbe_SAME_USER_DATA=1: a draw's root constants are not sent again when the list already holds the same words.",
        vars: &[("VIbe_SAME_USER_DATA", "1")],
        diag: false,
    },
    Group {
        id: "shared-roots",
        label: "Share root signatures between pipelines (Experimental!)",
        about: "VIbe_SHARED_ROOTS=1: each shader stage's constants are rounded up to 8, 16, 32 or 64, so far more pipelines \
                share one root signature and the card keeps its bindings when the pipeline changes. The first run with it \
                makes the pipelines anew instead of loading them from the library.",
        vars: &[("VIbe_SHARED_ROOTS", "1")],
        diag: false,
    },
    Group {
        id: "scratch-card",
        label: "Keep draw constants in the card's memory (Experimental!)",
        about: "VIbe_SCRATCH_CARD=1: the lists' scratch memory (draw constants and the like) lies in the card's own \
                memory, which the CPU writes over a resizable BAR, instead of the PC's memory the card reads over the \
                bus. At most 192 MB. Needs resizable BAR on in the PC's firmware; the log says whether it is used.",
        vars: &[("VIbe_SCRATCH_CARD", "1")],
        diag: false,
    },
    Group {
        id: "gpu-ro-skip",
        label: "Leave read-only GPU memory out of shader writes (Experimental!)",
        about: "VIbe_GPU_RO_SKIP=1: memory the title made read-only to the GPU (its ring of constants inside the 174 MB \
                heap) is left out of what shaders are declared to write, so the constants the CPU writes there neither \
                wait for those shaders nor are compared and fetched back after them. The bytes the card reads are the same.",
        vars: &[("VIbe_GPU_RO_SKIP", "1")],
        diag: false,
    },
    Group {
        id: "shader-fixed-barriers",
        label: "Two more exact clean-ups of translated shaders (Experimental!)",
        about: "VIbe_SHADER_OPT=447: besides the usual clean-ups, a read of a buffer a program cannot change is made once \
                for the blocks below it (the host's tables of strides always; every buffer in a program that stores to \
                none), and of two barriers with nothing between them the one the other covers goes. The same values; \
                every shader is translated anew the first time.",
        vars: &[("VIbe_SHADER_OPT", "447")],
        diag: false,
    },
    Group {
        id: "clamp-fits",
        label: "Charge indirect records that all fit in one step (Experimental!)",
        about: "VIbe_CLAMP_FITS=1: the clamp of indirect records charges a group of records that all fit in what is \
                left of the list's budget in one step, without walking them one by one. The records come out the same.",
        vars: &[("VIbe_CLAMP_FITS", "1")],
        diag: false,
    },
    Group {
        id: "inplace",
        label: "Title buffers read where they lie (Experimental!)",
        about: "VIbe_INPLACE=2: a title buffer's memory is opened as the card's own and the card reads and writes the \
                title's bytes there, with no copy, no check for what changed and nothing copied back (the console's one \
                memory). The big buffers kept in the card's memory stay as they are. The log line \"title memory in place\" \
                says how many were placed and why the others were not.",
        vars: &[("VIbe_INPLACE", "2")],
        diag: false,
    },
    Group {
        id: crate::dlssg::GROUP,
        label: "DLSS upscaling on INT8 kernels (Experimental!)",
        about: "With DLSS on: the DLSSG SM86 package beside the build (copied from nvidia-sdk\\DLSSG when missing) runs \
                DLSS upscaling with preset M, the one the title already gets, on its INT8 kernels instead of NVIDIA's \
                FP16 ones; the scene's size is the same. F7 in play switches between the two for a side-by-side look; \
                the package's overlay shows its timings, and dlssg_sm86\\logs beside the build gets a line per frame. \
                Frame generation stays as the run options set it.",
        vars: &[("VIbe_DLSS_INT8", "1")],
        diag: false,
    },
    Group {
        id: "record-frame",
        label: "Record one frame for replay with F9",
        about: "VIbe_RECORD=1: in the game, F9 records the next whole frame's work for the card into the data folder's \
                replay folder, to be run again without the game and timed (docs\\replay.md). The game stands still for \
                some seconds while it is written; the capture is several GB. One per run: quit after the log says \
                \"frame recorder: the frame is captured\". Leave \"Save captured frames\" off. Diagnostics build only.",
        vars: &[("VIbe_RECORD", "1")],
        diag: true,
    },
    Group {
        id: "safe",
        label: "Safe mode",
        about: "Without the newer, faster ways (as scripts\\play.ps1 -Safe): VIbe_UNDER_WIDE=0 and VIbe_LAND_ECHO=0, and \
                no VIbe_THIN, VIbe_JOIN_PARTS or VIbe_UPLOAD_AHEAD. The first thing to try when something is wrong.",
        vars: &[
            ("VIbe_UNDER_WIDE", "0"),
            ("VIbe_LAND_ECHO", "0"),
            ("VIbe_THIN", ""),
            ("VIbe_JOIN_PARTS", ""),
            ("VIbe_UPLOAD_AHEAD", ""),
        ],
        diag: false,
    },
];

/// Path settings a run keeps from the launcher's own surroundings, as `VIbe
/// play` keeps them; every other `VIbe_...` variable the launcher was started
/// with is left out of a run.
pub const KEPT: &[&str] = &["VIbe_CONFIG", "VIbe_GAME_DIR", "VIbe_CACHE_DIR", "VIbe_DATA_DIR", "VIbe_STREAMLINE_DIR", "VIbe_LOG"];

/// Where `VIbe play`'s settings table is.
pub fn play_source(root: &Path) -> PathBuf {
    root.join("apps").join("VIbe").join("src").join("play.rs")
}

/// Where the file of a base set is.
pub fn base_source(root: &Path, which: Base) -> PathBuf {
    match which {
        Base::Tested => root.join("scripts").join("play-base.ps1"),
        Base::Play => play_source(root),
    }
}

/// The switches every run starts with, from the file of `which`; empty when
/// it is not found.
pub fn base(root: &Path, which: Base) -> Vec<(String, String)> {
    let Ok(text) = std::fs::read_to_string(base_source(root, which)) else { return Vec::new() };
    match which {
        Base::Tested => parse_script_settings(&text),
        Base::Play => parse_settings(&text),
    }
}

/// `VIbe play`'s own table, which `VIbe warm` makes its pipelines under.
pub fn play_table(root: &Path) -> Vec<(String, String)> {
    base(root, Base::Play)
}

/// The `VIbe_X = 'value'` pairs (several to a line, `;` between them) of the
/// `$settings = @{ ... }` table in `play-base.ps1`'s text, up to the `}` that
/// ends it; `#` starts a comment.
pub fn parse_script_settings(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut lines = text.lines().skip_while(|l| !l.trim_start().starts_with("$settings = @{"));
    let _ = lines.next();
    for line in lines {
        let line = line.split('#').next().unwrap_or("").trim();
        if line == "}" {
            break;
        }
        for pair in line.split(';') {
            let Some((name, value)) = pair.split_once('=') else { continue };
            let (name, value) = (name.trim(), value.trim());
            let Some(value) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) else { continue };
            if is_switch(name) {
                out.push((name.to_owned(), value.to_owned()));
            }
        }
    }
    out
}

/// The `--set` lines that make `VIbe warm` (which starts from `VIbe play`'s
/// `table` and its own options) make its pipelines under the switches of a
/// run (`run`): every switch of the run whose value differs, and every one
/// of the table the run goes without, turned off. `--set` cannot take a
/// switch away, only give it a value, so off is: empty for the translator's
/// switches (`translator`; its cache key takes empty and not there as the
/// same, and those read here count only `1` as on), `0` for the others (off
/// to every switch that counts a value as on, and no part of the key). Paths
/// and the F1 menu's own values are left to `VIbe warm`.
pub fn warm_sets(table: &[(String, String)], run: &BTreeMap<String, String>, translator: &BTreeSet<String>) -> Vec<String> {
    let skip = |n: &str| KEPT.contains(&n) || n.starts_with("VIbe_MENU_");
    let table: BTreeMap<&str, &str> = table.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    let mut out = Vec::new();
    for (n, v) in run {
        if !skip(n) && table.get(n.as_str()) != Some(&v.as_str()) {
            out.push(format!("{n}={v}"));
        }
    }
    for n in table.keys() {
        if !skip(n) && !run.contains_key(*n) {
            out.push(if translator.contains(*n) { format!("{n}=") } else { format!("{n}=0") });
        }
    }
    out
}

/// The `("VIbe_X", "value"),` lines of the `const SETTINGS` table in
/// `play.rs`'s text, up to the `];` that ends it.
pub fn parse_settings(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut lines = text.lines().skip_while(|l| !l.trim_start().starts_with("const SETTINGS"));
    let _ = lines.next();
    for line in lines {
        let line = line.trim();
        if line.starts_with("];") {
            break;
        }
        let Some(rest) = line.strip_prefix("(\"") else { continue };
        let Some((name, rest)) = rest.split_once('"') else { continue };
        let Some(value) = rest.trim_start_matches([',', ' ']).strip_prefix('"').and_then(|v| v.split_once('"')).map(|(v, _)| v)
        else {
            continue;
        };
        if is_switch(name) {
            out.push((name.to_owned(), value.to_owned()));
        }
    }
    out
}

/// A `VIbe_` name: the prefix, then capitals, digits and underscores.
pub fn is_switch(name: &str) -> bool {
    name.strip_prefix("VIbe_")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'))
}

/// Where NVIDIA's files are looked for when no folder was chosen, in order:
/// where `VIbe get-dlss` puts them, then the repository's `nvidia-sdk`
/// (`Get-NVIDIA-DLSS.cmd`), as `VIbe play` looks.
pub fn default_nvidia_dirs(root: Option<&Path>) -> Vec<PathBuf> {
    let tail = |p: PathBuf| p.join("nvidia-sdk").join("Streamline").join("bin").join("x64");
    crate::settings::local_home().map(tail).into_iter().chain(root.map(|r| tail(r.to_path_buf()))).collect()
}

/// Whether NVIDIA's Streamline loader is in the folder (VIbe checks its signature).
pub fn has_nvidia_files(dir: &Path) -> bool {
    dir.join("sl.interposer.dll").is_file()
}

/// The folder with NVIDIA's files for a run: the one chosen, else the first
/// default one that has them; and whether it has them.
pub fn nvidia_dir(o: &LaunchOptions, root: Option<&Path>) -> (PathBuf, bool) {
    if let Some(d) = &o.nvidia_dir {
        return (d.clone(), has_nvidia_files(d));
    }
    let dirs = default_nvidia_dirs(root);
    match dirs.iter().find(|d| has_nvidia_files(d)) {
        Some(d) => (d.clone(), true),
        None => (dirs.into_iter().next().unwrap_or_default(), false),
    }
}

/// The output's width the scene is scaled from: the picture's on the Model
/// X profile.
pub fn output_width(o: &LaunchOptions) -> u32 {
    if o.console == Console::ModelX && o.picture == Picture::Output4k { 3840 } else { 2560 }
}

/// The Resolution scale as `VIbe_SCENE_SCALE` takes it: the nearest share
/// that gives a scene width of a multiple of 128 pixels (other widths leave
/// black tiles on the ground), within the layer's 0.34 to 0.99. None: the
/// DLSS mode's own ratio (the scale is 0, or DLSS is off or DLAA).
pub fn scene_scale(o: &LaunchOptions) -> Option<f32> {
    if o.scene_scale == 0 || matches!(o.dlss, DlssMode::Off | DlssMode::Dlaa) {
        return None;
    }
    let out = output_width(o) as f32;
    let width = (f32::from(o.scene_scale) / 100.0 * out / 128.0).round() * 128.0;
    let (least, most) = ((0.34 * out / 128.0).ceil() * 128.0, (0.99 * out / 128.0).floor() * 128.0);
    Some(width.clamp(least, most) / out)
}

/// The switches the run options set, as `VIbe play` sets them for the same
/// options: the picture size (Model X only), DLSS and frame generation where
/// NVIDIA's files are (`streamline`), the frame rate cap, fullscreen, and the
/// F1 menu's `VIbe_MENU_...` values so it shows these choices.
pub fn from_options(o: &LaunchOptions, streamline: Option<&Path>) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    let mut set = |k: &str, val: &str| v.push((k.to_owned(), val.to_owned()));
    let model_s = o.console == Console::ModelS;
    if !model_s && let Some(name) = o.picture.env() {
        set(name, "1");
    }
    let (mut dlss_on, mut framegen_x) = (false, None);
    if o.dlss != DlssMode::Off
        && let Some(dir) = streamline
    {
        dlss_on = true;
        set("VIbe_DLSS", "1");
        set("VIbe_DLSS_MODE", o.dlss.arg());
        set("VIbe_STREAMLINE_DIR", &dir.display().to_string());
        if o.dlss_preset != DlssPreset::Default {
            set("VIbe_DLSS_PRESET", o.dlss_preset.env());
        }
        let on = (2..=6).contains(&o.framegen);
        if on {
            framegen_x = Some(o.framegen);
        } else if o.framegen_ready {
            framegen_x = Some(0); // ready, off: the F1 menu turns it on
        }
        if let Some(x) = framegen_x {
            set("VIbe_FRAMEGEN", "1");
            set("VIbe_FRAMEGEN_X", &x.to_string());
            // Frame generation takes 1.5 to 2 GB of the card's memory: on from the
            // start, the textures are left a fifth less; ready but off, a little less.
            // The layer holds this back only on a card that runs frame generation.
            set("VIbe_FRAMEGEN_ROOM_PERCENT", if on { "80" } else { "86" });
        }
    }
    if dlss_on
        && let Some(scale) = scene_scale(o)
    {
        set("VIbe_SCENE_SCALE", &format!("{scale:.4}"));
    }
    if let Some(side) = o.texture_quality.texture_side() {
        set("VIbe_GFX_TEXTURE_SIDE", &side.to_string());
    }
    if let Some(most) = o.texture_filtering.anisotropy() {
        set("VIbe_GFX_ANISO", &most.to_string());
    }
    let fps = o.fps.clamp(1, 1000);
    set("VIbe_FRAME_INTERVAL_US", &(1_000_000.0 / f64::from(fps)).round().to_string());
    if o.stream_budget_mb > 0 {
        set("VIbe_STREAM_BUDGET_MB", &o.stream_budget_mb.to_string());
    }
    if o.window == WindowMode::Fullscreen {
        set("VIbe_FULLSCREEN", "1");
    }
    set("VIbe_MENU_CONSOLE", o.console.arg());
    set("VIbe_MENU_RES", o.picture.arg());
    set("VIbe_MENU_DLSS", if dlss_on { o.dlss.arg() } else { "off" });
    set("VIbe_MENU_FRAMEGEN", &framegen_x.unwrap_or(0).to_string());
    set("VIbe_MENU_FPS", &fps.to_string());
    v
}

/// The ticked groups' switches.
pub fn from_groups(o: &LaunchOptions) -> Vec<(String, String)> {
    GROUPS
        .iter()
        .filter(|g| o.groups.contains(g.id))
        .flat_map(|g| g.vars.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())))
        .collect()
}

/// The user's own lines, `NAME=VALUE` each, or `set NAME=VALUE` as in a
/// script (blank lines and `#` comments skipped).
pub fn custom(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.get(..4) {
            Some(set) if set.eq_ignore_ascii_case("set ") => l[4..].trim_start(),
            _ => l,
        })
        .filter_map(|l| l.split_once('='))
        .map(|(n, v)| (n.trim().to_owned(), v.trim().to_owned()))
        .filter(|(n, _)| !n.is_empty())
        .collect()
}

/// Later entries win, as `set` does.
pub fn merge(layers: &[Vec<(String, String)>]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for layer in layers {
        for (n, v) in layer {
            out.insert(n.clone(), v.clone());
        }
    }
    // An empty value turns a switch off: VIbe takes a variable that is there
    // and not `0` as on, so an empty one must not be passed at all.
    out.retain(|_, v| !v.is_empty());
    out
}

/// A short fingerprint of switches and a file's size and time: what a
/// warm-up was made with.
pub fn signature(vars: &BTreeMap<String, String>, exe: &Path) -> u64 {
    // FNV-1a, 64 bits: enough to tell two sets apart, no library needed.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |bytes: &[u8]| {
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for (n, v) in vars {
        eat(n.as_bytes());
        eat(b"=");
        eat(v.as_bytes());
        eat(b"\n");
    }
    if let Ok(m) = std::fs::metadata(exe) {
        eat(&m.len().to_le_bytes());
        if let Ok(t) = m.modified()
            && let Ok(d) = t.duration_since(std::time::UNIX_EPOCH)
        {
            eat(&d.as_secs().to_le_bytes());
        }
    }
    // TOML keeps signed 64-bit numbers: the top bit is dropped.
    h & 0x7fff_ffff_ffff_ffff
}

/// The `"VIbe_..."` names in the translator's source: the switches its cache
/// key is made of (as `crates\VIbe-shader\build.rs` finds them).
pub fn translator_switches(root: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut dirs = vec![root.join("crates").join("VIbe-shader").join("src")];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "rs")
                && let Ok(text) = std::fs::read_to_string(&p)
            {
                names.extend(quoted_switches(&text));
            }
        }
    }
    names
}

/// Every `"VIbe_NAME"` in a text.
fn quoted_switches(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("\"VIbe_") {
        let tail = &rest[at + 1..];
        // Past the `VIbe_` prefix (which has small letters), the name is in capitals.
        let prefix = "VIbe_".len();
        let end = tail[prefix..]
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
            .map_or(tail.len(), |e| e + prefix);
        if tail[end..].starts_with('"') && end > prefix {
            out.push(tail[..end].to_owned());
        }
        rest = &tail[end..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graphics_options_become_switches() {
        let dir = Path::new("x");
        let mut o = LaunchOptions::default();
        let get = |v: &[(String, String)], k: &str| v.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        // Epic and no scale: nothing is set.
        let v = from_options(&o, Some(dir));
        assert_eq!((get(&v, "VIbe_SCENE_SCALE"), get(&v, "VIbe_GFX_TEXTURE_SIDE"), get(&v, "VIbe_GFX_ANISO")), (None, None, None));
        o.scene_scale = 58;
        o.texture_quality = crate::settings::Quality::Medium;
        o.texture_filtering = crate::settings::Quality::Low;
        let v = from_options(&o, Some(dir));
        // 58 % of 2560 is 1484.8: the nearest multiple of 128 is 1536.
        assert_eq!(get(&v, "VIbe_SCENE_SCALE").as_deref(), Some("0.6000"));
        assert_eq!(get(&v, "VIbe_GFX_TEXTURE_SIDE").as_deref(), Some("1024"));
        assert_eq!(get(&v, "VIbe_GFX_ANISO").as_deref(), Some("1"));
        // Without NVIDIA's files, or with DLAA, the scale is left out.
        assert_eq!(get(&from_options(&o, None), "VIbe_SCENE_SCALE"), None);
        o.dlss = DlssMode::Dlaa;
        assert_eq!(get(&from_options(&o, Some(dir)), "VIbe_SCENE_SCALE"), None);
        // The ends stay inside what the layer takes.
        o.dlss = DlssMode::Quality;
        o.scene_scale = 100;
        assert_eq!(scene_scale(&o), Some(2432.0 / 2560.0));
        o.scene_scale = 10;
        assert_eq!(scene_scale(&o), Some(896.0 / 2560.0));
    }

    use crate::settings::{Base, LaunchOptions, Picture};

    fn find<'a>(v: &'a [(String, String)], k: &str) -> Option<&'a str> {
        v.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }

    #[test]
    fn reads_the_play_settings_table_and_nothing_after_it() {
        let text = "const FETCH: &str = \"x\";\n\
                    const SETTINGS: &[(&str, &str)] = &[\n\
                    \x20   // Submission\n\
                    \x20   (\"VIbe_THIN\", \"1\"),\n\
                    \x20   (\"VIbe_SOFT_VIEWS\", \"copies\"),\n\
                    \x20   (\"VIbe_LEAVE_OUT\", \"02384a60fda6f2d0,731a39171b568298\"),\n\
                    ];\n\
                    const KEPT: &[&str] = &[\n\
                    \x20   (\"VIbe_NOT_THIS\", \"1\"),\n\
                    ];\n";
        let s = parse_settings(text);
        assert_eq!(
            s,
            vec![
                ("VIbe_THIN".to_owned(), "1".to_owned()),
                ("VIbe_SOFT_VIEWS".to_owned(), "copies".to_owned()),
                ("VIbe_LEAVE_OUT".to_owned(), "02384a60fda6f2d0,731a39171b568298".to_owned()),
            ]
        );
    }

    #[test]
    fn reads_this_repositorys_own_play_settings() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let s = base(&root, Base::Play);
        assert!(s.len() > 20, "{} settings", s.len());
        assert!(s.iter().all(|(n, _)| is_switch(n)));
        assert_eq!(find(&s, "VIbe_THIN"), Some("1"));
    }

    #[test]
    fn reads_the_scripts_settings_table_and_nothing_after_it() {
        let text = "param([string]$Exe)\n\
                    $more = @{ VIbe_NOT_THIS = '1' }\n\
                    $settings = @{\n\
                    \x20   # Submission\n\
                    \x20   VIbe_THIN = '1'; VIbe_JOIN_PARTS = '8'\n\
                    \x20   VIbe_SOFT_VIEWS = 'copies'   # kept\n\
                    \x20   VIbe_LEAVE_OUT = '02384a60fda6f2d0,731a39171b568298'\n\
                    \x20   NotASwitch = '1'\n\
                    }\n\
                    if ($x) { $settings.VIbe_NATIVE_1440P = '1' }\n";
        let s = parse_script_settings(text);
        let names: Vec<&str> = s.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["VIbe_THIN", "VIbe_JOIN_PARTS", "VIbe_SOFT_VIEWS", "VIbe_LEAVE_OUT"]);
        assert_eq!(find(&s, "VIbe_SOFT_VIEWS"), Some("copies"));
        assert_eq!(find(&s, "VIbe_LEAVE_OUT"), Some("02384a60fda6f2d0,731a39171b568298"));
    }

    #[test]
    fn the_tested_base_is_this_repositorys_play_base_with_the_titles_rays() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let s = base(&root, Base::Tested);
        assert!(s.len() > 20, "{} settings", s.len());
        assert!(s.iter().all(|(n, _)| is_switch(n)));
        assert_eq!(find(&s, "VIbe_THIN"), Some("1"));
        assert_eq!(find(&s, "VIbe_CARD_AWAKE"), Some("1"));
        // The title's own ray tracing, answered by the PC's ray queries, is in
        // the tested base since 8 December 2026; the structure builder of
        // VIbe play's table is not.
        assert_eq!(find(&s, "VIbe_RT_NATIVE"), Some("1"));
        assert_eq!(find(&s, "VIbe_BVH_BUILDER"), None);
        assert_eq!(find(&base(&root, Base::Play), "VIbe_BVH_BUILDER"), Some("1"));
    }

    #[test]
    fn warm_is_told_every_difference_from_the_play_table() {
        let pair = |n: &str, v: &str| (n.to_owned(), v.to_owned());
        let table = vec![
            pair("VIbe_THIN", "1"),
            pair("VIbe_CARD_AWAKE", "0"),
            pair("VIbe_RT_NATIVE", "1"),
            pair("VIbe_BVH_BUILDER", "1"),
        ];
        let run = merge(&[vec![
            pair("VIbe_THIN", "1"),
            pair("VIbe_CARD_AWAKE", "1"),
            pair("VIbe_AMBIENT", "0.8"),
            pair("VIbe_CACHE_DIR", "D:\\cache"),
            pair("VIbe_MENU_DLSS", "quality"),
        ]]);
        let translator: BTreeSet<String> = ["VIbe_RT_NATIVE".to_owned()].into();
        let sets = warm_sets(&table, &run, &translator);
        assert_eq!(sets, ["VIbe_AMBIENT=0.8", "VIbe_CARD_AWAKE=1", "VIbe_BVH_BUILDER=0", "VIbe_RT_NATIVE="]);
    }

    #[test]
    fn options_become_the_switches_play_sets() {
        let dir = Path::new("D:\\nv");
        let o = LaunchOptions::default();
        let v = from_options(&o, Some(dir));
        assert_eq!(find(&v, "VIbe_NATIVE_1440P"), Some("1"));
        assert_eq!(find(&v, "VIbe_DLSS_MODE"), Some("quality"));
        assert_eq!(find(&v, "VIbe_FRAMEGEN_X"), Some("0"));
        assert_eq!(find(&v, "VIbe_FRAMEGEN_ROOM_PERCENT"), Some("86"));
        assert_eq!(find(&v, "VIbe_TEXTURE_ROOM_PERCENT"), None, "held for every card before");
        assert_eq!(find(&v, "VIbe_FRAME_INTERVAL_US"), Some("1000"));
        assert_eq!(find(&v, "VIbe_STREAM_BUDGET_MB"), None, "the title's own");
        assert_eq!(find(&v, "VIbe_MENU_DLSS"), Some("quality"));
        // Without NVIDIA's files: the title's own upscaling, as play does.
        let v = from_options(&o, None);
        assert_eq!(find(&v, "VIbe_DLSS"), None);
        assert_eq!(find(&v, "VIbe_MENU_DLSS"), Some("off"));
        let o = LaunchOptions {
            console: Console::ModelS,
            picture: Picture::From1080To1440,
            framegen: 3,
            fps: 60,
            stream_budget_mb: 3000,
            window: WindowMode::Fullscreen,
            dlss_preset: DlssPreset::K,
            ..LaunchOptions::default()
        };
        let v = from_options(&o, Some(dir));
        assert_eq!(find(&v, "VIbe_RENDER_1080P"), None, "Model S picks its own size");
        assert_eq!(find(&v, "VIbe_FRAMEGEN_X"), Some("3"));
        assert_eq!(find(&v, "VIbe_FRAMEGEN_ROOM_PERCENT"), Some("80"));
        assert_eq!(find(&v, "VIbe_FRAME_INTERVAL_US"), Some("16667"));
        assert_eq!(find(&v, "VIbe_STREAM_BUDGET_MB"), Some("3000"));
        assert_eq!(find(&v, "VIbe_FULLSCREEN"), Some("1"));
        assert_eq!(find(&v, "VIbe_DLSS_PRESET"), Some("k"));
        assert_eq!(find(&v, "VIbe_MENU_CONSOLE"), Some("model-s"));
    }

    #[test]
    fn custom_lines_take_a_set_in_front_and_win() {
        let lines = custom("set VIbe_CARD_AWAKE=turns\nSET VIbe_A=1\n# a note\nVIbe_B = 2\n\nset  VIbe_C=3");
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], ("VIbe_CARD_AWAKE".to_owned(), "turns".to_owned()));
        let env = merge(&[vec![("VIbe_CARD_AWAKE".to_owned(), "1".to_owned())], lines]);
        assert_eq!(env.get("VIbe_CARD_AWAKE").map(String::as_str), Some("turns"));
        assert_eq!(custom("settle=1"), vec![("settle".to_owned(), "1".to_owned())]);
    }

    #[test]
    fn an_empty_value_turns_a_switch_off() {
        let env = merge(&[vec![("VIbe_THIN".to_owned(), "1".to_owned())], vec![("VIbe_THIN".to_owned(), String::new())]]);
        assert!(!env.contains_key("VIbe_THIN"));
    }

    #[test]
    fn groups_are_this_projects_own_switches() {
        let mut ids = BTreeSet::new();
        for g in GROUPS {
            assert!(ids.insert(g.id), "{} twice", g.id);
            assert!(g.vars.iter().all(|(n, _)| is_switch(n)), "{}", g.id);
        }
    }

    #[test]
    fn finds_the_quoted_switch_names() {
        let names = quoted_switches("a(\"VIbe_RT_NATIVE\") b \"VIbe_\" c \"VIbe_x\" d \"VIbe_HOST_WAVE\"");
        assert_eq!(names, vec!["VIbe_RT_NATIVE".to_owned(), "VIbe_HOST_WAVE".to_owned()]);
    }
}
