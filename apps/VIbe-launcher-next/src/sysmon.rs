//! The PC's load for the activity graph beneath a build or a warm-up: the
//! processor, memory, and the graphics card where NVIDIA's own tool tells it.
//! A thread samples once a second and keeps the last two minutes.
//!
//! Windows: the processor from `GetSystemTimes`, memory from
//! `GlobalMemoryStatusEx`, the card from `nvidia-smi` (every two seconds,
//! with no window; none when it is not found). Elsewhere (the preview), from
//! `/proc`. Nothing here reaches the network.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// One sample, each a fraction from 0 to 1.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Sample {
    pub cpu: f32,
    pub mem: f32,
    /// The graphics card's use; none: not known.
    pub gpu: Option<f32>,
    /// The disk's busy time; none: not known.
    pub disk: Option<f32>,
}

/// How many samples are kept.
pub const KEPT: usize = 120;

pub struct Monitor {
    samples: Arc<Mutex<VecDeque<Sample>>>,
}

/// The processor's use between two readings of its (idle, total) time.
pub fn cpu_between(before: (u64, u64), after: (u64, u64)) -> f32 {
    let idle = after.0.saturating_sub(before.0);
    let total = after.1.saturating_sub(before.1);
    if total == 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / total as f64).clamp(0.0, 1.0) as f32
}

impl Monitor {
    /// Starts the sampling thread.
    pub fn start() -> Monitor {
        let samples = Arc::new(Mutex::new(VecDeque::with_capacity(KEPT)));
        let kept = Arc::clone(&samples);
        let _ = std::thread::Builder::new().name("pc load".into()).spawn(move || {
            let mut before = cpu_times();
            let mut gpu: Option<f32> = None;
            let mut gpu_alive = true;
            let mut tick = 0u64;
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let after = cpu_times();
                let cpu = match (before, after) {
                    (Some(b), Some(a)) => cpu_between(b, a),
                    _ => 0.0,
                };
                before = after;
                if gpu_alive && tick % 2 == 0 {
                    gpu = gpu_use();
                    // Not found the first time: not asked again.
                    if gpu.is_none() && tick == 0 {
                        gpu_alive = false;
                    }
                }
                tick += 1;
                let s = Sample { cpu, mem: mem_use().unwrap_or(0.0), gpu, disk: None };
                let mut q = kept.lock().unwrap_or_else(PoisonError::into_inner);
                if q.len() == KEPT {
                    q.pop_front();
                }
                q.push_back(s);
            }
        });
        Monitor { samples }
    }

    /// The samples kept, oldest first.
    pub fn history(&self) -> Vec<Sample> {
        self.samples.lock().unwrap_or_else(PoisonError::into_inner).iter().copied().collect()
    }

    /// The newest sample (all zero before the first).
    #[allow(dead_code)]
    pub fn latest(&self) -> Sample {
        self.samples.lock().unwrap_or_else(PoisonError::into_inner).back().copied().unwrap_or_default()
    }
}

/// The processor's (idle, total) time so far.
#[cfg(windows)]
fn cpu_times() -> Option<(u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    let ft = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    // SAFETY: fills three plain structures.
    unsafe {
        let (mut idle, mut kernel, mut user) = (std::mem::zeroed::<FILETIME>(), std::mem::zeroed::<FILETIME>(), std::mem::zeroed::<FILETIME>());
        if windows_sys::Win32::System::Threading::GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
            return None;
        }
        // Kernel time includes the idle time.
        Some((ft(idle), ft(kernel) + ft(user)))
    }
}

#[cfg(not(windows))]
fn cpu_times() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/stat").ok()?;
    let line = text.lines().next()?;
    let v: Vec<u64> = line.split_whitespace().skip(1).filter_map(|n| n.parse().ok()).collect();
    if v.len() < 4 {
        return None;
    }
    let idle = v[3] + v.get(4).copied().unwrap_or(0);
    Some((idle, v.iter().sum()))
}

/// The share of memory in use.
#[cfg(windows)]
fn mem_use() -> Option<f32> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: fills a plain structure whose size is set first.
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) == 0 {
            return None;
        }
        Some(m.dwMemoryLoad as f32 / 100.0)
    }
}

#[cfg(not(windows))]
fn mem_use() -> Option<f32> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let field = |name: &str| -> Option<f64> {
        text.lines().find(|l| l.starts_with(name))?.split_whitespace().nth(1)?.parse().ok()
    };
    let (total, avail) = (field("MemTotal:")?, field("MemAvailable:")?);
    (total > 0.0).then(|| (1.0 - avail / total).clamp(0.0, 1.0) as f32)
}

/// The first NVIDIA card's use, from `nvidia-smi`; none without it.
fn gpu_use() -> Option<f32> {
    let mut c = std::process::Command::new("nvidia-smi");
    c.args(["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c.output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_gpu(&String::from_utf8_lossy(&out.stdout))
}

/// The first line of `nvidia-smi`'s answer as a fraction.
fn parse_gpu(text: &str) -> Option<f32> {
    let v: f32 = text.lines().next()?.trim().parse().ok()?;
    Some((v / 100.0).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processor_use_is_the_busy_share_between_readings() {
        assert_eq!(cpu_between((100, 1000), (150, 1100)), 0.5);
        assert_eq!(cpu_between((100, 1000), (200, 1100)), 0.0);
        assert_eq!(cpu_between((100, 1000), (100, 1100)), 1.0);
        assert_eq!(cpu_between((5, 5), (5, 5)), 0.0);
        // A counter that went back reads as idle, never as more than all.
        assert_eq!(cpu_between((200, 1000), (100, 900)), 0.0);
    }

    #[test]
    fn nvidia_smi_answers_are_read() {
        assert_eq!(parse_gpu("37\n"), Some(0.37));
        assert_eq!(parse_gpu("100\n12\n"), Some(1.0));
        assert_eq!(parse_gpu("[N/A]"), None);
    }
}
