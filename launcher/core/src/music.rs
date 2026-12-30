//! VIbe Music (github.com/Temerarious/VIbe-Music, GPL-3.0): the player's own
//! podcasts and radio stations. It is a mod of its own, which the store puts
//! into VISE's plugins folder; the launcher shows the page of its program,
//! `vibe-music.exe`, in Tools > VIbe Music.
//!
//! With `--serve` the program shows no window: it serves its page on
//! 127.0.0.1 only, writes the page's address with this session's token as the
//! one line of its output, and ends when its input, a pipe the launcher
//! holds, closes. It may be open while the game runs.

use std::{
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Stdio},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::config::Config;

/// Its id in the store.
pub const ID: &str = "vibe-music";
const START_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub installed: bool,
    pub url: Option<String>,
    pub port: Option<u16>,
}

struct Running {
    child: Child,
    /// The program ends once this closes.
    stdin: Option<ChildStdin>,
    url: String,
    port: u16,
}

#[derive(Clone, Default)]
pub struct Service {
    running: Arc<Mutex<Option<Running>>>,
}

fn program(config: &Config) -> Result<PathBuf> {
    Ok(crate::store::plugins_dir(config)?.join("vibe-music").join("vibe-music.exe"))
}

/// The port in the address the program writes, if it is one of its own.
fn port_of(url: &str) -> Option<u16> {
    let (port, token) = url.strip_prefix("http://127.0.0.1:")?.split_once("/#")?;
    (!token.is_empty() && token.bytes().all(|b| b.is_ascii_hexdigit())).then(|| port.parse().ok())?
}

impl Service {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Running>> {
        self.running.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn running(&self) -> bool {
        let mut guard = self.lock();
        let alive = guard.as_mut().is_some_and(|run| matches!(run.child.try_wait(), Ok(None)));
        if !alive {
            *guard = None;
        }
        alive
    }

    pub fn address(&self) -> Option<(String, u16)> {
        self.running();
        self.lock().as_ref().map(|r| (r.url.clone(), r.port))
    }

    pub fn status(&self, config: &Config) -> Status {
        self.running();
        let guard = self.lock();
        Status {
            installed: program(config).is_ok_and(|p| p.is_file()),
            url: guard.as_ref().map(|r| r.url.clone()),
            port: guard.as_ref().map(|r| r.port),
        }
    }

    /// Starts the program, whose page follows the launcher's look in `settings`.
    pub fn start(&self, config: &Config, settings: &Path) -> Result<()> {
        if self.running() {
            return Ok(());
        }
        let program = program(config)?;
        ensure!(program.is_file(), "Install VIbe Music first.");
        let folder = program.parent().context("VIbe Music's folder")?;
        let mut child = crate::process::command(&program)
            .arg("--serve")
            .arg("--data")
            .arg(folder)
            .arg("--launcher-config")
            .arg(settings)
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Starting VIbe Music")?;
        let stdin = child.stdin.take();
        let out = child.stdout.take().context("VIbe Music's output")?;
        let (send, line) = mpsc::channel();
        std::thread::spawn(move || {
            let mut first = String::new();
            let _ = BufReader::new(out.take(4096)).read_line(&mut first);
            let _ = send.send(first.trim().to_owned());
        });
        let url = line.recv_timeout(START_TIMEOUT).unwrap_or_default();
        let Some(port) = port_of(&url) else {
            let _ = child.kill();
            let _ = child.wait();
            let mut said = String::new();
            if let Some(err) = child.stderr.take() {
                let _ = err.take(2000).read_to_string(&mut said);
            }
            bail!("VIbe Music did not open its page. {}", said.trim());
        };
        *self.lock() = Some(Running { child, stdin, url, port });
        Ok(())
    }

    /// Lets the program go as the launcher closes.
    pub fn release(&self) {
        if let Some(mut run) = self.lock().take() {
            drop(run.stdin.take());
        }
    }

    /// Ends the program, so that its files can be replaced.
    pub fn stop(&self) {
        let run = self.lock().take();
        if let Some(mut run) = run {
            drop(run.stdin.take());
            let until = Instant::now() + Duration::from_secs(3);
            while Instant::now() < until {
                if !matches!(run.child.try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = run.child.kill();
            let _ = run.child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_page_is_shown() {
        assert_eq!(port_of("http://127.0.0.1:5123/#0a1b"), Some(5123));
        for other in ["", "http://127.0.0.1:5123/", "http://127.0.0.1:5123/#", "http://127.0.0.1:x/#0a", "http://127.0.0.1:1@example.com/#0a", "https://example.com/#0a"] {
            assert_eq!(port_of(other), None, "{other}");
        }
    }
}
