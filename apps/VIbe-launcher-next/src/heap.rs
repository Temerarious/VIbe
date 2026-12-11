//! NVIDIA's shader heap, as the run options show and set it.
//!
//! The driver keeps every pipeline's compiled code in a heap of 512 MiB
//! unless a profile of its own says otherwise; `VIbe nv-profile` reads and
//! writes that (see `apps/VIbe/src/nvprofile.rs`). Reading needs no rights.
//! Writing needs an administrator: the program is started through Windows'
//! own prompt, which the user answers. It is a setting of the driver, not of
//! a run: it stays until it is changed here again.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};

/// The sizes offered, MiB (as `VIbe nv-profile --mb` takes them).
pub const SIZES_MB: [u32; 2] = [1024, 2048];

/// What is asked of the driver.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    /// The heap at this many MiB.
    Size(u32),
    /// Our profile taken away: the driver's own 512 MiB.
    Own,
}

/// What `VIbe nv-profile` said.
struct Read {
    /// The heap in MiB; none: the driver's own.
    size: Result<Option<u32>, String>,
    /// What was asked before reading, if anything.
    asked: Option<Ask>,
}

#[derive(Default)]
pub struct Heap {
    /// The heap now, MiB; none: the driver's own, or not read.
    pub size: Option<u32>,
    /// What the row says beside its buttons.
    pub text: String,
    /// Read once since the launcher started.
    read: bool,
    rx: Option<Receiver<Read>>,
}

fn hidden(mut c: Command) -> Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

/// The heap of `VIbe.exe` in a report of `VIbe nv-profile`: MiB, or none
/// for the driver's own. None when no line says it.
pub fn parse(report: &str) -> Option<Option<u32>> {
    let line = report.lines().find(|l| l.to_ascii_lowercase().starts_with("vibe.exe:"))?;
    let rest = line.split_once("shader heap ")?.1;
    if rest.starts_with("not set") {
        return Some(None);
    }
    let mb = rest.split_once(" MiB")?.0.trim().parse().ok()?;
    Some(Some(mb))
}

/// PowerShell's line that starts `exe nv-profile` with `ask` through
/// Windows' prompt for an administrator, and waits for it.
pub fn elevated(exe: &Path, ask: Ask) -> String {
    let quoted = exe.display().to_string().replace('\'', "''");
    let args = match ask {
        Ask::Size(mb) => format!("'nv-profile','--mb','{mb}'"),
        Ask::Own => "'nv-profile','--remove'".to_owned(),
    };
    format!("Start-Process -FilePath '{quoted}' -ArgumentList {args} -Verb RunAs -Wait -WindowStyle Hidden")
}

fn work(exe: &Path, asked: Option<Ask>) -> Read {
    if let Some(ask) = asked {
        // Declined or failed: the reading below says what the driver has.
        let _ = hidden(Command::new("powershell.exe")).args(["-NoProfile", "-NonInteractive", "-Command", &elevated(exe, ask)]).status();
    }
    let size = match hidden(Command::new(exe)).arg("nv-profile").output() {
        Ok(out) => {
            let said = String::from_utf8_lossy(&out.stdout);
            parse(&said).ok_or_else(|| {
                let err = String::from_utf8_lossy(&out.stderr);
                err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("VIbe nv-profile said nothing").trim().to_owned()
            })
        }
        Err(e) => Err(format!("{}: {e}", exe.display())),
    };
    Read { size, asked }
}

impl Heap {
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    fn start(&mut self, exe: PathBuf, asked: Option<Ask>) {
        if self.busy() {
            return;
        }
        if !exe.is_file() {
            self.text = "Build VIbe first: its program reads and sets this.".into();
            return;
        }
        self.text = match asked {
            Some(_) => "Windows asks for permission…".into(),
            None => "Reading…".into(),
        };
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(work(&exe, asked));
        });
    }

    /// Reads the heap, the first time the row is shown.
    pub fn read_once(&mut self, exe: PathBuf) {
        if !self.read {
            self.read = true;
            self.start(exe, None);
        }
    }

    /// Asks the driver for `ask` (Windows' prompt), then reads again.
    pub fn set(&mut self, exe: PathBuf, ask: Ask) {
        self.start(exe, Some(ask));
    }

    /// Takes what a reading said, when it is there.
    pub fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let Ok(read) = rx.try_recv() else { return };
        self.rx = None;
        self.text = said(&read);
        self.size = read.size.unwrap_or(None);
    }
}

fn said(read: &Read) -> String {
    let size = match &read.size {
        Ok(size) => *size,
        Err(e) => return e.clone(),
    };
    let now = match size {
        Some(mb) => format!("Now {mb} MB"),
        None => "Now the driver's own 512 MB".to_owned(),
    };
    let done = match read.asked {
        None => return now,
        Some(Ask::Size(mb)) => size == Some(mb),
        Some(Ask::Own) => size.is_none(),
    };
    if done { format!("{now}. The next run has it.") } else { format!("{now}: not changed (was Windows' prompt declined?)") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_is_read() {
        assert_eq!(parse("VIbe.exe: in no profile, shader heap not set (the driver's 512 MiB)\n"), Some(None));
        assert_eq!(parse("VIbe.exe: profile \"VIbe (shader heap)\", shader heap 2048 MiB (0x80000000)"), Some(Some(2048)));
        assert_eq!(parse("other.exe: in no profile\nvibe.exe: profile \"X\", shader heap 1024 MiB (0x40000000)"), Some(Some(1024)));
        assert_eq!(parse("VIbe.exe: profile \"X\", shader heap not set (the driver's 512 MiB)"), Some(None));
        assert_eq!(parse("Error: nvapi64.dll is not on this PC"), None);
    }

    #[test]
    fn the_elevated_line_quotes_the_path() {
        let line = elevated(Path::new("D:\\It's\\VIbe.exe"), Ask::Size(1024));
        assert_eq!(
            line,
            "Start-Process -FilePath 'D:\\It''s\\VIbe.exe' -ArgumentList 'nv-profile','--mb','1024' -Verb RunAs -Wait -WindowStyle Hidden"
        );
        assert!(elevated(Path::new("VIbe.exe"), Ask::Own).contains("'nv-profile','--remove'"));
    }

    #[test]
    fn what_is_said_after_a_change() {
        let read = |size, asked| Read { size: Ok(size), asked };
        assert_eq!(said(&read(None, None)), "Now the driver's own 512 MB");
        assert_eq!(said(&read(Some(2048), Some(Ask::Size(2048)))), "Now 2048 MB. The next run has it.");
        assert_eq!(said(&read(None, Some(Ask::Size(1024)))), "Now the driver's own 512 MB: not changed (was Windows' prompt declined?)");
        assert_eq!(said(&read(None, Some(Ask::Own))), "Now the driver's own 512 MB. The next run has it.");
        assert_eq!(said(&Read { size: Err("no NVIDIA driver".into()), asked: None }), "no NVIDIA driver");
    }
}
