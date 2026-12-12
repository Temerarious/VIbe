//! Jobs: builds, warm-ups, runs and tools, each a chain of steps on a thread
//! of its own, so several can go at once. Every step's output goes to a log
//! in `%LOCALAPPDATA%\VIbe\launcher\runs` (outside the repository: a run's
//! log can name the title's files) and is read as it comes for the progress
//! bars. Two limits keep jobs from fighting: one build at a time (Cargo locks
//! the build folder anyway), and one game at a time.
//!
//! Every VIbe program started here gets only the switches the launcher
//! worked out: the `VIbe_...` variables the launcher itself was started with
//! are left out, but for the paths `VIbe play` keeps too. Other programs (the
//! download script for NVIDIA's files, git for updates) run from the VIbe
//! folder in the same way, their output in a log of their own.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// One build at a time.
static BUILD: Mutex<()> = Mutex::new(());
/// Whether a game is running (one at a time).
pub static GAME: AtomicBool = AtomicBool::new(false);
/// The running game's process id (0: none).
static GAME_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Ends a running game as the launcher closes: `stops` are the jobs' stop
/// flags. Each job's own loop asks the game to close and ends it if it
/// has not within [`CLOSE_GRACE`]; this waits for that, a little longer,
/// then ends the process itself. Returns at once when no game runs.
pub fn end_game(stops: &[&Arc<AtomicBool>]) {
    if !GAME.load(Ordering::SeqCst) {
        return;
    }
    for s in stops {
        s.store(true, Ordering::SeqCst);
    }
    let begun = Instant::now();
    while GAME.load(Ordering::SeqCst) && begun.elapsed() < CLOSE_GRACE + Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let pid = GAME_PID.load(Ordering::SeqCst);
    if GAME.load(Ordering::SeqCst) && pid != 0 {
        let _ = command(Path::new("taskkill")).args(["/F", "/PID", &pid.to_string()]).status();
    }
}

/// How long a game asked to close has before it is ended: it suspends the
/// title (a second at most) and keeps its pipelines.
const CLOSE_GRACE: Duration = Duration::from_secs(6);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Waiting,
    Running,
    Done,
    Failed,
    Stopped,
}

/// What a step's bar shows.
#[derive(Clone, Default)]
pub struct Progress {
    /// 0..1, or `None` while it cannot be told (the bar then moves on its own).
    pub fraction: Option<f32>,
    pub eta: Option<Duration>,
    pub detail: String,
}

/// Which box of the status panel a step is shown in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Builds, tests and tools.
    Build,
    Warm,
    Game,
}

#[derive(Clone)]
pub struct Step {
    pub name: String,
    pub kind: Kind,
    /// The game's exit code, once it has ended.
    pub exit_code: Option<i32>,
    pub status: Status,
    pub started: Option<Instant>,
    pub ended: Option<Instant>,
    pub progress: Progress,
    pub log: Option<PathBuf>,
}

pub struct JobState {
    pub title: String,
    pub steps: Vec<Step>,
    /// The newest lines of output, for the output window.
    pub tail: VecDeque<String>,
    /// When the game's program was started, and its process (for the
    /// start-up splash, `crate::splash`).
    pub game: Option<(Instant, u32)>,
    /// Where the run's captures go, if it makes any.
    pub capture_dir: Option<PathBuf>,
}

#[derive(Clone)]
pub struct Job {
    pub state: Arc<Mutex<JobState>>,
    pub stop: Arc<AtomicBool>,
}

/// What the status panel shows of a job: its title, its steps, its newest
/// output and its capture folder.
pub type Snapshot = (String, Vec<Step>, Vec<String>, Option<PathBuf>);

impl Job {
    pub fn status(&self) -> Status {
        let s = lock(&self.state);
        if s.steps.iter().any(|x| x.status == Status::Failed) {
            Status::Failed
        } else if s.steps.iter().any(|x| x.status == Status::Stopped) {
            Status::Stopped
        } else if s.steps.iter().all(|x| x.status == Status::Done) {
            Status::Done
        } else if s.steps.iter().any(|x| x.status == Status::Running) {
            Status::Running
        } else {
            Status::Waiting
        }
    }

    pub fn title(&self) -> String {
        lock(&self.state).title.clone()
    }

    /// Whether a step of it waits or runs.
    pub fn busy(&self) -> bool {
        matches!(self.status(), Status::Running | Status::Waiting)
    }

    /// When this job's game was started, and its process, if it was.
    pub fn game(&self) -> Option<(Instant, u32)> {
        lock(&self.state).game
    }

    pub fn snapshot(&self) -> Snapshot {
        let s = lock(&self.state);
        (s.title.clone(), s.steps.clone(), s.tail.iter().cloned().collect(), s.capture_dir.clone())
    }
}

/// What a finished step tells the launcher to remember.
pub enum Learned {
    BuildUnits { key: String, units: u32 },
    Warmed { folder: PathBuf, seconds: f64, total: u64, signature: u64 },
}

/// What a step does.
pub enum Work {
    Build { key: String, args: Vec<String>, units_before: Option<u32> },
    Test { args: Vec<String> },
    /// `VIbe shaders <folder>`: every shader translated into the cache.
    /// `sig_env`: the switches that make the translation (the cache key);
    /// with `previous` the same and `always` off, the warm-up is skipped.
    Warm {
        folder: PathBuf,
        exe: PathBuf,
        env: BTreeMap<String, String>,
        sig_env: BTreeMap<String, String>,
        previous: Option<u64>,
        always: bool,
        seconds_before: Option<f64>,
        total_before: Option<u64>,
    },
    /// `VIbe warm <program>` with `VIbe play`'s options: every pipeline earlier
    /// runs wrote down, made ahead.
    Pipelines { exe: PathBuf, args: Vec<String>, env: BTreeMap<String, String> },
    /// `nsight`: started under Nsight Graphics instead (`crate::nsight`).
    Run { exe: PathBuf, program: PathBuf, console: String, env: BTreeMap<String, String>, seconds: u32, nsight: Option<crate::nsight::Run> },
    /// Another `VIbe` command, its output in the log and the output window.
    Tool { exe: PathBuf, args: Vec<String>, env: BTreeMap<String, String>, log: String },
    Copy { files: Vec<(PathBuf, PathBuf)> },
    /// A program other than VIbe's (a download script, git), from the VIbe
    /// folder, its output in the log and the output window. `alone`: it
    /// waits for a build to finish and holds the next one back while it runs
    /// (it changes the sources).
    Program { program: String, args: Vec<String>, log: String, alone: bool },
    /// A title started with an outside build (its start line), from its
    /// source folder, with the switches the title's options for that build
    /// give: watched as a game, as a VIbe run is.
    OutsideRun { program: String, args: Vec<String>, env: BTreeMap<String, String>, build: String },
}

pub struct Plan {
    pub title: String,
    pub root: PathBuf,
    pub steps: Vec<(String, Work)>,
    pub capture_dir: Option<PathBuf>,
}

/// Starts a job; what it learns comes back on `learned`.
pub fn start(plan: Plan, learned: Sender<Learned>) -> Job {
    let state = Arc::new(Mutex::new(JobState {
        title: plan.title.clone(),
        steps: plan
            .steps
            .iter()
            .map(|(name, work)| Step {
                name: name.clone(),
                kind: match work {
                    Work::Warm { .. } | Work::Pipelines { .. } => Kind::Warm,
                    Work::Run { .. } | Work::OutsideRun { .. } => Kind::Game,
                    _ => Kind::Build,
                },
                exit_code: None,
                status: Status::Waiting,
                started: None,
                ended: None,
                progress: Progress::default(),
                log: None,
            })
            .collect(),
        tail: VecDeque::new(),
        game: None,
        capture_dir: plan.capture_dir.clone(),
    }));
    let stop = Arc::new(AtomicBool::new(false));
    let (st, sp) = (state.clone(), stop.clone());
    std::thread::spawn(move || {
        let root = plan.root;
        for (i, (_, work)) in plan.steps.into_iter().enumerate() {
            if sp.load(Ordering::Relaxed) {
                lock(&st).steps[i].status = Status::Stopped;
                continue;
            }
            {
                let mut s = lock(&st);
                s.steps[i].status = Status::Running;
                s.steps[i].started = Some(Instant::now());
            }
            let ctx = Ctx { root: &root, state: &st, stop: &sp, step: i, learned: &learned };
            let outcome = ctx.run(work);
            let mut s = lock(&st);
            s.steps[i].ended = Some(Instant::now());
            s.steps[i].status = match outcome {
                Ok(()) => {
                    s.steps[i].progress.fraction = Some(1.0);
                    s.steps[i].progress.eta = None;
                    Status::Done
                }
                Err(e) if sp.load(Ordering::Relaxed) => {
                    s.steps[i].progress.detail = format!("stopped ({e})");
                    Status::Stopped
                }
                Err(e) => {
                    s.steps[i].progress.detail = e;
                    Status::Failed
                }
            };
            if s.steps[i].status != Status::Done {
                // Later steps depend on this one: they are not run.
                for later in s.steps.iter_mut().skip(i + 1) {
                    later.status = Status::Stopped;
                    later.progress.detail = "not run: an earlier step did not finish".into();
                }
                break;
            }
        }
    });
    Job { state, stop }
}

/// The local time as `yyyyMMdd-HHmmss`, for the logs' names.
pub fn stamp() -> String {
    // SAFETY: fills a plain structure.
    let t = unsafe {
        let mut t = std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

struct Ctx<'a> {
    root: &'a Path,
    state: &'a Arc<Mutex<JobState>>,
    stop: &'a Arc<AtomicBool>,
    step: usize,
    learned: &'a Sender<Learned>,
}

/// A started process: its lines (both streams) come on `lines`.
struct Proc {
    child: Child,
    lines: Receiver<String>,
}

fn command(program: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new(program);
    // No console window of its own (the game makes its own window).
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

/// A VIbe program with exactly the switches `env`: those the launcher was
/// started with are left out, but for the paths `VIbe play` keeps too.
fn vibe(exe: &Path, root: &Path, env: &BTreeMap<String, String>) -> Command {
    let mut c = command(exe);
    for (k, _) in std::env::vars_os() {
        if let Some(k) = k.to_str()
            && k.starts_with("VIbe_")
            && !crate::switches::KEPT.contains(&k)
        {
            c.env_remove(k);
        }
    }
    c.current_dir(root).envs(env);
    c
}

fn spawn(mut c: Command) -> Result<Proc, String> {
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("could not start: {e}"))?;
    let (tx, rx) = channel();
    if let Some(out) = child.stdout.take() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
    }
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
    }
    Ok(Proc { child, lines: rx })
}

/// The number before `key` in a line, read back to the first character that
/// is not part of a number.
pub fn number_before(line: &str, key: &str) -> Option<f64> {
    let at = line.find(key)?;
    let head = line[..at].trim_end();
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(0, |i| i + 1);
    head[start..].parse().ok()
}

/// `VIbe warm`'s progress lines, "pipelines: 1000 of 4000, 12 s": the phase,
/// the count and the phase's total.
pub fn phase_count(line: &str) -> Option<(&str, u64, u64)> {
    let (phase, rest) = line.split_once(": ")?;
    if phase.is_empty() || !phase.bytes().all(|b| b.is_ascii_lowercase() || b == b' ') {
        return None;
    }
    let (count, rest) = rest.split_once(" of ")?;
    let (of, rest) = rest.split_once(", ")?;
    rest.ends_with(" s").then_some(())?;
    Some((phase, count.trim().parse().ok()?, of.trim().parse().ok()?))
}

fn eta(elapsed: Duration, fraction: f32) -> Option<Duration> {
    (fraction > 0.02 && fraction < 1.0).then(|| elapsed.mul_f32((1.0 - fraction) / fraction))
}

/// A line without terminal colour codes.
pub fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl Ctx<'_> {
    fn set(&self, f: impl FnOnce(&mut Step)) {
        f(&mut lock(self.state).steps[self.step]);
    }
    fn elapsed(&self) -> Duration {
        lock(self.state).steps[self.step].started.map_or(Duration::ZERO, |s| s.elapsed())
    }
    fn log_file(&self, kind: &str) -> Result<(PathBuf, std::fs::File), String> {
        let dir = crate::settings::runs_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(format!("{kind}-{}.txt", stamp()));
        let file = std::fs::File::create(&path).map_err(|e| format!("log: {e}"))?;
        self.set(|s| s.log = Some(path.clone()));
        Ok((path, file))
    }
    fn keep(&self, line: &str) {
        let mut s = lock(self.state);
        s.tail.push_back(line.to_owned());
        while s.tail.len() > 400 {
            s.tail.pop_front();
        }
    }

    /// Feeds each line to `on_line` until the process ends; stops it when
    /// asked (`graceful`: closes the game's window first, as closing it by
    /// hand would, then ends it after [`CLOSE_GRACE`]). `limit`: ends it after that long.
    fn follow(
        &self,
        mut p: Proc,
        log: &mut std::fs::File,
        graceful: bool,
        limit: Option<Duration>,
        mut on_line: impl FnMut(&Ctx, &str),
        mut on_tick: impl FnMut(&Ctx),
    ) -> Result<i32, String> {
        let begun = Instant::now();
        let mut closing: Option<Instant> = None;
        let mut timed_out = false;
        let mut killed = false;
        loop {
            match p.lines.recv_timeout(Duration::from_millis(200)) {
                Ok(line) => {
                    let line = plain(&line);
                    let _ = writeln!(log, "{line}");
                    on_line(self, &line);
                    if !line.starts_with('{') {
                        self.keep(&line);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    // Both streams closed: the process is ending.
                    let status = p.child.wait().map_err(|e| e.to_string())?;
                    if timed_out {
                        let _ = writeln!(log, "LAUNCHER: closed the game after {} s", limit.map_or(0, |l| l.as_secs()));
                    }
                    if self.stop.load(Ordering::Relaxed) {
                        return Err("stopped".into());
                    }
                    return Ok(status.code().unwrap_or(-1));
                }
            }
            on_tick(self);
            let over = limit.is_some_and(|l| begun.elapsed() >= l);
            if (self.stop.load(Ordering::Relaxed) || over) && closing.is_none() {
                timed_out = over && !self.stop.load(Ordering::Relaxed);
                closing = Some(Instant::now());
                if graceful {
                    // The game's own process: under Nsight not the child.
                    let pid = Some(GAME_PID.load(Ordering::SeqCst)).filter(|&g| g != 0 && GAME.load(Ordering::SeqCst)).unwrap_or(p.child.id());
                    let _ = command(Path::new("taskkill")).args(["/PID", &pid.to_string()]).status();
                } else {
                    let _ = p.child.kill();
                }
            }
            if closing.is_some_and(|c| c.elapsed() > CLOSE_GRACE) && !killed {
                killed = true;
                let _ = writeln!(log, "LAUNCHER: the game did not close within {} s; ended it", CLOSE_GRACE.as_secs());
                let game = GAME_PID.load(Ordering::SeqCst);
                if graceful && game != 0 && game != p.child.id() {
                    let _ = command(Path::new("taskkill")).args(["/F", "/PID", &game.to_string()]).status();
                }
                let _ = p.child.kill();
            }
        }
    }

    fn run(&self, work: Work) -> Result<(), String> {
        match work {
            Work::Build { key, args, units_before } => self.build(&key, &args, units_before),
            Work::Test { args } => self.test(&args),
            Work::Warm { folder, exe, env, sig_env, previous, always, seconds_before, total_before } => {
                if !exe.is_file() {
                    return Err(format!("{} is missing: build it first", exe.display()));
                }
                // Worked out now, after any build before it in the chain.
                let signature = crate::switches::signature(&sig_env, &exe);
                if !always && previous == Some(signature) {
                    self.set(|s| s.progress.detail = "up to date for this build and these switches: skipped".into());
                    return Ok(());
                }
                self.warm(folder, &exe, &env, seconds_before, total_before, signature)
            }
            Work::Pipelines { exe, args, env } => {
                if !exe.is_file() {
                    return Err(format!("{} is missing: build it first", exe.display()));
                }
                self.pipelines(&exe, &args, &env)
            }
            Work::Run { exe, program, console, env, seconds, nsight } => {
                if !exe.is_file() {
                    return Err(format!("{} is missing: build it first", exe.display()));
                }
                self.game(&exe, &program, &console, &env, seconds, nsight.as_ref())
            }
            Work::Tool { exe, args, env, log } => {
                if !exe.is_file() {
                    return Err(format!("{} is missing: build it first", exe.display()));
                }
                self.tool(&exe, &args, &env, &log)
            }
            Work::Copy { files } => {
                for (from, to) in files {
                    if let Some(d) = to.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    std::fs::copy(&from, &to).map_err(|e| format!("{}: {e}", from.display()))?;
                }
                Ok(())
            }
            Work::Program { program, args, log, alone } => {
                let _one = alone.then(|| {
                    self.set(|s| s.progress.detail = "waiting for a build to finish".into());
                    lock(&BUILD)
                });
                self.program(&program, &args, &log)
            }
            Work::OutsideRun { program, args, env, build } => self.outside_game(&program, &args, &env, &build),
        }
    }

    fn build(&self, key: &str, args: &[String], units_before: Option<u32>) -> Result<(), String> {
        self.set(|s| s.progress.detail = "waiting for another build to finish".into());
        let _one = lock(&BUILD);
        self.set(|s| s.progress.detail = "starting".into());
        let (_, mut log) = self.log_file(&format!("build-{key}"))?;
        let mut c = command(Path::new("cargo"));
        // Cargo reports each build unit as a JSON line (fresh or rebuilt), and
        // the warnings and errors as plain text on the other stream.
        c.args(args).arg("--message-format=json-render-diagnostics").current_dir(self.root);
        let mut units = 0u32;
        let mut rebuilt = 0u32;
        let mut errors = 0u32;
        let code = self.follow(
            spawn(c)?,
            &mut log,
            false,
            None,
            |ctx, line| {
                if line.contains("\"reason\":\"compiler-artifact\"") {
                    units += 1;
                    if line.contains("\"fresh\":false") {
                        rebuilt += 1;
                    }
                } else if line.starts_with("error") {
                    errors += 1;
                }
                let f = units_before.map(|t| (units as f32 / t.max(1) as f32).min(0.99));
                let el = ctx.elapsed();
                ctx.set(|s| {
                    s.progress.fraction = f;
                    s.progress.eta = f.and_then(|f| eta(el, f));
                    s.progress.detail = format!(
                        "{units}{} build units ({rebuilt} rebuilt){}",
                        units_before.map_or(String::new(), |t| format!(" of about {t}")),
                        if errors > 0 { format!(", {errors} errors") } else { String::new() }
                    );
                });
            },
            |_| {},
        )?;
        if code != 0 {
            return Err(format!("the build failed (exit code {code}); see its log"));
        }
        let _ = self.learned.send(Learned::BuildUnits { key: key.to_owned(), units });
        Ok(())
    }

    fn test(&self, args: &[String]) -> Result<(), String> {
        self.set(|s| s.progress.detail = "waiting for another build to finish".into());
        let _one = lock(&BUILD);
        let (_, mut log) = self.log_file("tests")?;
        let mut c = command(Path::new("cargo"));
        c.args(args).current_dir(self.root);
        let (mut passed, mut failed) = (0u32, 0u32);
        let code = self.follow(
            spawn(c)?,
            &mut log,
            false,
            None,
            |ctx, line| {
                if line.starts_with("test ") && line.ends_with(" ok") {
                    passed += 1;
                } else if line.starts_with("test ") && line.ends_with("FAILED") {
                    failed += 1;
                }
                ctx.set(|s| s.progress.detail = format!("{passed} passed, {failed} failed"));
            },
            |_| {},
        )?;
        if code == 0 { Ok(()) } else { Err(format!("{failed} tests failed (exit code {code}); see its log")) }
    }

    fn warm(
        &self,
        folder: PathBuf,
        exe: &Path,
        env: &BTreeMap<String, String>,
        seconds_before: Option<f64>,
        total_before: Option<u64>,
        signature: u64,
    ) -> Result<(), String> {
        let (_, mut log) = self.log_file("warm")?;
        let jobs = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1));
        // `VIbe shaders <folder>`: every shader translated into the cache.
        let mut c = vibe(exe, self.root, env);
        c.arg("shaders").arg(&folder).args(["--jobs", &jobs.to_string()]);
        // Shared by the two closures below (one counts, the other shows).
        let done = std::cell::Cell::new(0u64);
        let failed = std::cell::Cell::new(0u64);
        let total = std::cell::Cell::new(None::<u64>);
        let code = self.follow(
            spawn(c)?,
            &mut log,
            false,
            None,
            |_, line| {
                // "12000 shaders in the cache, 84 s", then at the end
                // "25753 shaders in the cache, 232 do not translate, 210 s".
                if let Some(n) = number_before(line, "shaders in the cache") {
                    done.set(n as u64);
                    if let Some(f) = number_before(line, "do not translate") {
                        failed.set(f as u64);
                        total.set(Some(n as u64));
                    }
                }
            },
            |ctx| {
                let el = ctx.elapsed();
                let (done, failed) = (done.get(), failed.get());
                // Shaders counted over the last warm-up's count; before the first
                // count (the files are read first), the time over the last one's.
                let f = match (total_before, seconds_before) {
                    (Some(t), _) if done > 0 => Some((done as f32 / t.max(1) as f32).min(0.99)),
                    (_, Some(s)) => Some((el.as_secs_f32() / s.max(1.0) as f32).min(0.95)),
                    _ => None,
                };
                let left = match (f, seconds_before) {
                    (Some(f), _) if done > 0 => eta(el, f),
                    (Some(_), Some(s)) => Some(Duration::from_secs_f64(s).saturating_sub(el)),
                    _ => None,
                };
                let what = if done == 0 { "reading the title's files".to_owned() } else { format!("{done} shaders") };
                ctx.set(|s| {
                    s.progress.fraction = f;
                    s.progress.eta = left;
                    s.progress.detail = format!(
                        "{what}{}{}",
                        total_before.map_or(String::new(), |t| format!(" of about {t}")),
                        if failed > 0 { format!(", {failed} do not translate") } else { String::new() }
                    );
                });
            },
        )?;
        let (done, total) = (done.get(), total.get());
        let _ = writeln!(log, "EXIT CODE: {code}");
        if code != 0 {
            return Err(format!("the warm-up failed (exit code {code}); see its log"));
        }
        let seconds = self.elapsed().as_secs_f64();
        let _ = self.learned.send(Learned::Warmed { folder, seconds, total: total.unwrap_or(done), signature });
        Ok(())
    }

    /// `VIbe warm`: its phases each count to their own total ("pipelines:
    /// 1000 of 4000, 12 s"), shown on one bar with the phase's name.
    fn pipelines(&self, exe: &Path, args: &[String], env: &BTreeMap<String, String>) -> Result<(), String> {
        let (_, mut log) = self.log_file("pipelines")?;
        let _ = writeln!(log, "VIbe warm {}", args.join(" "));
        let mut c = vibe(exe, self.root, env);
        c.arg("warm").args(args);
        let phase = std::cell::RefCell::new((String::new(), 0u64, 0u64, Instant::now()));
        let note = std::cell::RefCell::new(String::new());
        let code = self.follow(
            spawn(c)?,
            &mut log,
            false,
            None,
            |_, line| {
                let line = line.trim();
                if let Some((name, n, of)) = phase_count(line) {
                    let mut p = phase.borrow_mut();
                    if p.0 != name {
                        *p = (name.to_owned(), n, of, Instant::now());
                    } else {
                        (p.1, p.2) = (n, of);
                    }
                } else if line.contains(" to make, ") || line.starts_with("static samplers:") || line.contains("into the library") {
                    *note.borrow_mut() = line.chars().take(120).collect();
                }
            },
            |ctx| {
                let p = phase.borrow();
                let (fraction, left, what) = if p.2 > 0 {
                    let f = (p.1 as f32 / p.2 as f32).min(1.0);
                    (Some(f.min(0.99)), eta(p.3.elapsed(), f), format!("{}: {} of {}", p.0, p.1, p.2))
                } else {
                    let n = note.borrow();
                    (None, None, if n.is_empty() { "looking at what earlier runs made".to_owned() } else { n.clone() })
                };
                ctx.set(|s| {
                    s.progress.fraction = fraction;
                    s.progress.eta = left;
                    s.progress.detail = what;
                });
            },
        )?;
        let _ = writeln!(log, "EXIT CODE: {code}");
        if code == 0 { Ok(()) } else { Err(format!("VIbe warm failed (exit code {code}); see its log")) }
    }

    fn game(&self, exe: &Path, program: &Path, console: &str, env: &BTreeMap<String, String>, seconds: u32, nsight: Option<&crate::nsight::Run>) -> Result<(), String> {
        if GAME.swap(true, Ordering::SeqCst) {
            return Err("another game is running".into());
        }
        struct Release;
        impl Drop for Release {
            fn drop(&mut self) {
                GAME_PID.store(0, Ordering::SeqCst);
                GAME.store(false, Ordering::SeqCst);
            }
        }
        let _release = Release;
        let (path, mut log) = self.log_file("run")?;
        let stamp = path.file_stem().map(|s| s.to_string_lossy().trim_start_matches("run-").to_owned()).unwrap_or_default();
        let _ = writeln!(log, "VIbe Launcher run {stamp} with {} ({console})", exe.display());
        let _ = writeln!(log, "title: {}", program.display());
        let _ = writeln!(log, "switches:");
        for (n, v) in env {
            let _ = writeln!(log, "{n}={v}");
        }
        let mut c = vibe(exe, self.root, env);
        let args = ["run".to_owned(), program.display().to_string(), "--execute".to_owned(), "--console".to_owned(), console.to_owned()];
        if let Some(n) = nsight {
            // Nsight starts VIbe with the same switches: on its own process
            // (inherited) and in its --env.
            let mut nc = crate::nsight::command(n, exe, self.root, &args, env);
            for (k, _) in std::env::vars_os() {
                if let Some(k) = k.to_str()
                    && k.starts_with("VIbe_")
                    && !crate::switches::KEPT.contains(&k)
                {
                    nc.env_remove(k);
                }
            }
            nc.current_dir(self.root).envs(env);
            c = nc;
            let _ = writeln!(log, "nsight: {} into {} ({}); F11 in the game takes it", n.mode.label(), n.out.display(), n.arch.unwrap_or("architecture not known"));
            let _ = writeln!(log, "nsight: {}", n.ngfx.display());
        } else {
            c.args(&args);
        }
        let limit = (seconds > 0).then(|| Duration::from_secs(u64::from(seconds)));
        let proc = spawn(c)?;
        lock(self.state).game = Some((Instant::now(), proc.child.id()));
        GAME_PID.store(proc.child.id(), Ordering::SeqCst);
        // Under Nsight the game is a process of ngfx's: its id, once ngfx says it.
        let game_pid = std::cell::Cell::new(0u32);
        let warnings = std::cell::Cell::new(0u32);
        let code = self.follow(
            proc,
            &mut log,
            true,
            limit,
            |ctx, line| {
                if nsight.is_some()
                    && game_pid.get() == 0
                    && let Some(pid) = crate::nsight::launched_pid(line)
                {
                    game_pid.set(pid);
                    GAME_PID.store(pid, Ordering::SeqCst);
                    if let Some(g) = lock(ctx.state).game.as_mut() {
                        g.1 = pid;
                    }
                }
                if line.contains(" WARN ") || line.contains(" ERROR ") {
                    warnings.set(warnings.get() + 1);
                }
            },
            |ctx| {
                let el = ctx.elapsed();
                let (f, eta) = match limit {
                    Some(l) => (Some((el.as_secs_f32() / l.as_secs_f32()).min(1.0)), Some(l.saturating_sub(el))),
                    None => (None, None),
                };
                let (mins, secs) = (el.as_secs() / 60, el.as_secs() % 60);
                let w = warnings.get();
                ctx.set(|s| {
                    s.progress.fraction = f;
                    s.progress.eta = eta;
                    s.progress.detail = format!(
                        "running {mins}:{secs:02}{}",
                        if w > 0 { format!("; {w} warnings in the log") } else { String::new() }
                    );
                });
            },
        );
        let code = match code {
            Ok(c) => c,
            Err(e) => {
                let _ = writeln!(log, "RUN EXIT CODE: stopped");
                return Err(e);
            }
        };
        // Nsight can end before the game: the game is waited for, its code
        // the run's.
        let code = match (nsight, game_pid.get()) {
            (Some(_), pid) if pid != 0 => {
                let _ = writeln!(log, "nsight: ngfx ended with code {code}");
                self.wait_game(pid, &mut log).unwrap_or(code)
            }
            _ => code,
        };
        let _ = writeln!(log, "RUN EXIT CODE: {code}");
        self.set(|s| s.exit_code = Some(code));
        // A timed run ends by being closed, which is not a failure.
        if code == 0 || limit.is_some() { Ok(()) } else { Err(format!("the game ended with code {code:#x}; see its log")) }
    }

    /// A game left running after Nsight ended: waited for (asked to close,
    /// then ended, when the job is stopped). Its exit code, if it could be read.
    fn wait_game(&self, pid: u32, log: &mut std::fs::File) -> Option<i32> {
        let mut closing: Option<Instant> = None;
        let mut told = false;
        loop {
            match crate::nsight::exit_code(pid) {
                Some(None) => {}
                Some(Some(code)) => return Some(code),
                None => return None,
            }
            if !told {
                told = true;
                let _ = writeln!(log, "nsight: the game runs on (pid {pid}); its further output is not in this log");
            }
            if self.stop.load(Ordering::Relaxed) && closing.is_none() {
                closing = Some(Instant::now());
                let _ = command(Path::new("taskkill")).args(["/PID", &pid.to_string()]).status();
            }
            if closing.is_some_and(|c| c.elapsed() > CLOSE_GRACE) {
                let _ = command(Path::new("taskkill")).args(["/F", "/PID", &pid.to_string()]).status();
                closing = Some(Instant::now());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// A title started by an outside build: one game at a time, its process
    /// watched like a VIbe run's, its output in the run's log.
    fn outside_game(&self, program: &str, args: &[String], env: &BTreeMap<String, String>, build: &str) -> Result<(), String> {
        if GAME.swap(true, Ordering::SeqCst) {
            return Err("another game is running".into());
        }
        struct Release;
        impl Drop for Release {
            fn drop(&mut self) {
                GAME_PID.store(0, Ordering::SeqCst);
                GAME.store(false, Ordering::SeqCst);
            }
        }
        let _release = Release;
        let (_, mut log) = self.log_file("run")?;
        let _ = writeln!(log, "VIbe Launcher run with {build}: {program} {}", args.join(" "));
        for (n, v) in env {
            let _ = writeln!(log, "{n}={v}");
        }
        let mut c = command(Path::new(program));
        c.args(args).current_dir(self.root).envs(env);
        let proc = spawn(c)?;
        lock(self.state).game = Some((Instant::now(), proc.child.id()));
        GAME_PID.store(proc.child.id(), Ordering::SeqCst);
        let code = self.follow(proc, &mut log, true, None, |_, _| {}, |ctx| {
            let el = ctx.elapsed();
            ctx.set(|s| s.progress.detail = format!("running {}:{:02} with {build}", el.as_secs() / 60, el.as_secs() % 60));
        })?;
        let _ = writeln!(log, "RUN EXIT CODE: {code}");
        self.set(|s| s.exit_code = Some(code));
        if code == 0 { Ok(()) } else { Err(format!("the game ended with code {code:#x}; see its log")) }
    }

    /// Another VIbe command: the time it has taken and its newest line.
    fn tool(&self, exe: &Path, args: &[String], env: &BTreeMap<String, String>, kind: &str) -> Result<(), String> {
        let (_, mut log) = self.log_file(kind)?;
        let _ = writeln!(log, "VIbe {}", args.join(" "));
        let mut c = vibe(exe, self.root, env);
        c.args(args);
        self.follow_lines(c, &mut log)
    }

    /// A program other than VIbe's, from the VIbe folder: the time it has
    /// taken and its newest line. It is asked nothing (git, for one, is told
    /// not to ask at the console, which no one would see).
    fn program(&self, program: &str, args: &[String], kind: &str) -> Result<(), String> {
        let (_, mut log) = self.log_file(kind)?;
        let _ = writeln!(log, "{program} {}", args.join(" "));
        let mut c = command(Path::new(program));
        c.args(args).current_dir(self.root).env("GIT_TERMINAL_PROMPT", "0");
        self.follow_lines(c, &mut log)
    }

    /// Runs `c` to its end, showing the time it has taken and its newest line.
    fn follow_lines(&self, c: Command, log: &mut std::fs::File) -> Result<(), String> {
        let last = std::cell::RefCell::new(String::new());
        let code = self.follow(
            spawn(c)?,
            log,
            false,
            None,
            |_, line| {
                if !line.trim().is_empty() {
                    *last.borrow_mut() = line.trim().chars().take(110).collect();
                }
            },
            |ctx| {
                let el = ctx.elapsed().as_secs();
                let last = last.borrow();
                ctx.set(|s| s.progress.detail = format!("{el} s{}{}", if last.is_empty() { "" } else { ": " }, last));
            },
        )?;
        let _ = writeln!(log, "EXIT CODE: {code}");
        let last = last.into_inner();
        match (code, last.is_empty()) {
            (0, _) => Ok(()),
            (_, true) => Err(format!("exit code {code}; see its log")),
            (_, false) => Err(format!("exit code {code} ({last}); see its log")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_counts_of_vibes_own_lines() {
        assert_eq!(number_before("12000 shaders in the cache, 84 s", "shaders in the cache"), Some(12000.0));
        let end = "25753 shaders in the cache, 232 do not translate, 210 s";
        assert_eq!(number_before(end, "do not translate"), Some(232.0));
        assert_eq!(phase_count("pipelines: 1000 of 4000, 12 s"), Some(("pipelines", 1000, 4000)));
        assert_eq!(phase_count("shaders: 48 of 960, 3 s"), Some(("shaders", 48, 960)));
        assert_eq!(phase_count("verify: 3 pipelines without static samplers were not loaded"), None);
        assert_eq!(phase_count("pipeline 12 abc: crashed"), None);
        assert_eq!(plain("\u{1b}[32mINFO\u{1b}[0m ok"), "INFO ok");
    }
}
