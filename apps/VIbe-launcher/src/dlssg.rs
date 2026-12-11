//! The DLSSG SM86 package (a proxy `version.dll`, its settings file and its
//! `dlssg_sm86` folder) beside a build's `VIbe.exe`: it lets DLSS frame
//! generation run on RTX 30 and 20 cards, and can run DLSS upscaling on its
//! own INT8 kernels. Before each run the launcher writes the package's
//! settings file from the run options, so what the package does always
//! follows them: upscaling on INT8 kernels only with the "dlss-int8" group
//! ticked, otherwise upscaling is left to NVIDIA's own runtime untouched.

use std::path::{Path, PathBuf};

/// The run options' group that turns the INT8 upscaling on.
pub const GROUP: &str = "dlss-int8";

/// Where a copy of the package is taken from when a build has none:
/// `nvidia-sdk\DLSSG` in the repository, laid out as the package ships.
pub fn source(root: &Path) -> PathBuf {
    root.join("nvidia-sdk").join("DLSSG")
}

fn has_package(dir: &Path) -> bool {
    dir.join("version.dll").is_file() && dir.join("dlssg_sm86").is_dir()
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else if !target.is_file() || std::fs::metadata(&target)?.len() != e.metadata()?.len() {
            std::fs::copy(e.path(), &target)?;
        }
    }
    Ok(())
}

/// The package's settings for a run. Frame generation stays allowed (VIbe
/// asks for it only when the run options turn it on). `int8`: upscaling with
/// preset M (the one the title's DLSS mode already gets) pinned on every DLSS
/// mode and run on the package's INT8 kernels, with F7 to switch to NVIDIA's
/// own FP16 kernels in play for a side-by-side look, the package's timing
/// overlay, and a timing line per frame in `dlssg_sm86\logs`.
pub fn ini(int8: bool) -> String {
    let sr = if int8 { "M-INT8" } else { "Off" };
    let mut s = format!(
        "; Written by the VIbe launcher before each run, from the run options: edits here are replaced.\n\
         [General]\nEnabled=1\n\n\
         [FrameGeneration]\nEngine=DLSS\nMaxGeneratedFrames=5\n\n\
         [DLSSG]\nOptimized=1\nMode=Quality\nPreset=A\n\n\
         [SuperResolution]\nMode={sr}\n\n\
         [RayReconstruction]\nMode=Off\n\n\
         [Runtime]\nMode=Bundled\n\n\
         [Logging]\nLevel={level}\nFrameTiming={timing}\nDirectory=dlssg_sm86\\logs\n",
        level = if int8 { 2 } else { 1 },
        timing = u8::from(int8),
    );
    if int8 {
        s.push_str("\n[Debug]\nDebugHud=1\nToggleOfficialKey=F7\n");
    }
    s
}

/// Puts the package beside `exe` when it is missing and `source` has it, and
/// writes its settings for this run. Ok(None): done; Ok(Some(note)): the run
/// goes on, but the note says what is missing.
pub fn prepare(exe: &Path, source: &Path, int8: bool) -> Result<Option<String>, String> {
    let Some(dir) = exe.parent() else { return Ok(None) };
    if !has_package(dir) {
        if !int8 {
            return Ok(None); // nothing beside the build, and nothing asked of it
        }
        if !has_package(source) {
            return Ok(Some(format!(
                "DLSS upscaling on INT8 kernels is ticked, but the DLSSG SM86 package is neither beside {} nor in {}: \
                 this run uses NVIDIA's own kernels.",
                exe.display(),
                source.display()
            )));
        }
        std::fs::copy(source.join("version.dll"), dir.join("version.dll"))
            .and_then(|_| copy_dir(&source.join("dlssg_sm86"), &dir.join("dlssg_sm86")))
            .map_err(|e| format!("The DLSSG SM86 package could not be copied beside {}: {e}", exe.display()))?;
    }
    std::fs::write(dir.join("dlssg_sm86.ini"), ini(int8))
        .map_err(|e| format!("The DLSSG SM86 settings could not be written beside {}: {e}", exe.display()))?;
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int8_only_when_asked() {
        assert!(ini(true).contains("[SuperResolution]\nMode=M-INT8\n"));
        assert!(ini(true).contains("ToggleOfficialKey=F7"));
        assert!(ini(false).contains("[SuperResolution]\nMode=Off\n"));
        assert!(!ini(false).contains("DebugHud"));
        assert!(ini(false).contains("[General]\nEnabled=1\n"));
    }

    #[test]
    fn writes_beside_the_build() {
        let base = std::env::temp_dir().join(format!("VIbe-dlssg-{}", std::process::id()));
        let (src, build) = (base.join("src"), base.join("build"));
        std::fs::create_dir_all(src.join("dlssg_sm86").join("sr")).unwrap();
        std::fs::write(src.join("version.dll"), b"x").unwrap();
        std::fs::write(src.join("dlssg_sm86").join("sr").join("k.dll"), b"k").unwrap();
        std::fs::create_dir_all(&build).unwrap();
        let exe = build.join("VIbe.exe");
        // Not asked, nothing there: nothing is written.
        assert_eq!(prepare(&exe, &src, false), Ok(None));
        assert!(!build.join("dlssg_sm86.ini").exists());
        // Asked: the package is copied and the settings written.
        assert_eq!(prepare(&exe, &src, true), Ok(None));
        assert!(build.join("dlssg_sm86").join("sr").join("k.dll").is_file());
        assert!(std::fs::read_to_string(build.join("dlssg_sm86.ini")).unwrap().contains("M-INT8"));
        // Unticked later: the settings turn the INT8 kernels off again.
        assert_eq!(prepare(&exe, &src, false), Ok(None));
        assert!(std::fs::read_to_string(build.join("dlssg_sm86.ini")).unwrap().contains("Mode=Off"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
