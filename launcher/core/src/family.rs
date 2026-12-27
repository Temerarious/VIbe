//! A program and those it starts itself, as one: VIbe-2.0 opens the title once
//! from within itself to learn what it needs, and its shader maker works in a
//! process of its own. Stopping only the first would leave the others running.

use std::{io, path::Path, process::Child};

#[cfg(windows)]
mod job {
    use std::{ffi::c_void, os::windows::io::AsRawHandle, path::PathBuf, process::Child};

    use windows::{
        Win32::{
            Foundation::{CloseHandle, HANDLE},
            System::{
                JobObjects::{
                    AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_PROCESS_ID_LIST,
                    JobObjectBasicProcessIdList, QueryInformationJobObject, TerminateJobObject,
                },
                Threading::{
                    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
                },
            },
        },
        core::{PCWSTR, PWSTR},
    };

    /// Room for so many processes. The base has three at the most.
    const MOST: usize = 256;

    pub struct Job(HANDLE);
    // SAFETY: a job's handle may be used from any thread.
    unsafe impl Send for Job {}

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: our own handle. The processes in the job go on.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    impl Job {
        pub fn of(child: &Child) -> windows::core::Result<Job> {
            // SAFETY: plain calls with handles that live.
            unsafe {
                let job = Job(CreateJobObjectW(None, PCWSTR::null())?);
                AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle()))?;
                Ok(job)
            }
        }

        pub fn end(&self) -> windows::core::Result<()> {
            // SAFETY: our own handle.
            unsafe { TerminateJobObject(self.0, 1) }
        }

        /// The programs of the processes in it.
        pub fn programs(&self) -> Vec<PathBuf> {
            // The list's head is two numbers, then the ids.
            let mut list = vec![0usize; 1 + MOST];
            // SAFETY: the size is the buffer's, which is aligned for the ids.
            let read = unsafe {
                QueryInformationJobObject(
                    Some(self.0),
                    JobObjectBasicProcessIdList,
                    list.as_mut_ptr().cast::<c_void>(),
                    size_of_val(&list[..]) as u32,
                    None,
                )
            };
            if read.is_err() {
                return Vec::new();
            }
            // SAFETY: filled above.
            let count = unsafe { (*list.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>()).NumberOfProcessIdsInList };
            list[1..].iter().take(count as usize).filter_map(|id| program(*id as u32)).collect()
        }
    }

    fn program(id: u32) -> Option<PathBuf> {
        let mut name = [0u16; 1024];
        let mut length = name.len() as u32;
        // SAFETY: the handle is closed again, the length is the buffer's.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
            let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length);
            let _ = CloseHandle(process);
            read.ok()?;
        }
        Some(String::from_utf16_lossy(&name[..length as usize]).into())
    }
}

pub struct Family {
    #[cfg(windows)]
    job: job::Job,
}

#[cfg(windows)]
impl Family {
    pub fn of(child: &Child) -> io::Result<Family> {
        Ok(Family { job: job::Job::of(child).map_err(io::Error::other)? })
    }

    /// Ends all of them.
    pub fn end(&self) -> io::Result<()> {
        self.job.end().map_err(io::Error::other)
    }

    /// Whether `program` still runs in it. (Others, as a driver's helper, do
    /// not count: they may stay for long.)
    pub fn runs(&self, program: &Path) -> bool {
        self.job.programs().iter().any(|path| path.file_name() == program.file_name())
    }
}

#[cfg(not(windows))]
impl Family {
    pub fn of(_child: &Child) -> io::Result<Family> {
        Ok(Family {})
    }

    pub fn end(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn runs(&self, _program: &Path) -> bool {
        false
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_program_ends_with_those_it_started() {
        // One command prompt that waits for another one, which waits for ping.
        let mut child = crate::process::command("cmd.exe")
            .args(["/c", "cmd.exe /c ping -n 60 127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let family = Family::of(&child).unwrap();
        let ping = Path::new("PING.EXE");
        let wait = |wanted: bool| {
            let began = Instant::now();
            let now = || family.job.programs().iter().any(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(ping)));
            while now() != wanted && began.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(20));
            }
            now() == wanted
        };
        assert!(wait(true), "ping began");
        assert!(family.runs(Path::new("C:/elsewhere/cmd.exe")));
        family.end().unwrap();
        assert!(wait(false), "ping ended too");
        assert!(!child.wait().unwrap().success());
    }
}
