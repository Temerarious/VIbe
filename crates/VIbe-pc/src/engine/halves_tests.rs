//! A program of ours with the job's calls where the engine has them, whose steps only say that they were there.
use std::cell::RefCell;
use std::sync::{Mutex, OnceLock, PoisonError};

use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};

use super::*;

/// What the engine queues a job with.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Record {
    view: usize,
    job: usize,
    phase: usize,
    number: u32,
    kind: u32,
}

/// A step the job does in any case, in front of the cut and behind it.
const SAYS: usize = 0x36_9A50;
const SAID: [usize; 2] = [0x15B_4B21, 0x15B_64FA];
/// A conditional flag write, a shared update, the next bind of table 4 and the steps around the former handoff.
const FLAG: (usize, usize) = (0x15B_4E8A, 0xFE_46E0);
const TABLE: (usize, usize) = (0x15B_5787, 0x52D_22E0);
const UPDATE: (usize, usize) = (0x15B_5532, 0x25E_83D0);
const LIGHTS: (usize, usize) = (0x15B_57E3, 0x16C_8250);
const HISTORY: (usize, usize) = (0x15B_57F2, 0x35D_89F0);
const LATER: (usize, usize) = (0x15B_62DC, 0x357_1AA0);
const ASKS: (usize, usize) = (0x15B_64FF, 0x142_80C0);
const TAIL: [(usize, usize); 7] = [FLAG, UPDATE, TABLE, LIGHTS, HISTORY, LATER, ASKS];
/// The first call in the common epilogue.
const RESTORE: usize = 0x202_D380;
/// The job's code.
const CODE: usize = 0x15B_4AB0;

thread_local! {
    static LOG: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static QUEUE: RefCell<Vec<Record>> = const { RefCell::new(Vec::new()) };
}

extern "system" fn log(step: usize) {
    LOG.with_borrow_mut(|l| l.push(step));
}

extern "system" fn given(a: usize, b: usize, c: usize, d: usize) {
    assert_eq!([a, b, c, d], [11, 12, 13, 14]);
    log(STEPS[2].1);
}

extern "system" fn given_numbers(a: f64, b: f64, c: f64, d: f64) {
    assert_eq!([a, b, c, d], [1.5, 2.5, 3.5, 4.5]);
    log(STEPS[3].1);
}

extern "system" fn queue(phase: usize, kind: u32, job: usize, number: u32, viewless: u8) {
    assert_eq!((kind, viewless), (1, 0));
    QUEUE.with_borrow_mut(|q| q.push(Record { view: 0, job, phase, number, kind }));
}

/// Where the program is; the job's calls are ours in it.
fn program() -> usize {
    static AT: OnceLock<usize> = OnceLock::new();
    *AT.get_or_init(|| {
        // SAFETY: room of our own; every piece of it is there before something is written into it.
        let base = unsafe { VirtualAlloc(None, 0x530_0000, MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
        assert_ne!(base, 0);
        let write = |rva: usize, bytes: &[u8]| unsafe {
            assert!(!VirtualAlloc(Some((base + rva) as *const _), bytes.len(), MEM_COMMIT, PAGE_EXECUTE_READWRITE).is_null());
            ((base + rva) as *mut u8).copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        };
        // jmp there
        let leads = |rva: usize, to: usize| write(rva, &[&[0x48, 0xB8][..], &to.to_le_bytes(), &[0xFF, 0xE0]].concat());
        // mov ecx, itself; jmp log
        let says = |rva: usize| {
            write(rva, &[&[0xB9][..], &(rva as u32).to_le_bytes()].concat());
            leads(rva + 5, log as *const () as usize);
        };
        for step in STEPS.into_iter().chain(TAIL) {
            says(step.1);
        }
        says(SAYS);
        says(RESTORE);
        leads(STEPS[2].1, given as *const () as usize);
        leads(STEPS[3].1, given_numbers as *const () as usize);
        leads(QUEUES.1, queue as *const () as usize);
        // Our job saves its phase above the shadow space. Phase zero skips the two conditional updates.
        let away = |from: usize, to: usize| (to as i32 - (from as i32 + 5)).to_le_bytes();
        write(JOB, &[&[0xE9][..], &away(JOB, CODE)].concat());
        write(CODE, &vec![0x90; ENDS - CODE]);
        write(CODE, &[0x48, 0x81, 0xEC, 0xA8, 0, 0, 0]);
        write(CODE + 7, &[0x89, 0x4C, 0x24, 0x38]); // mov [rsp + 56], ecx
        for at in [FLAG.0, UPDATE.0] {
            // cmp dword ptr [rsp + 56], 0; je past the call
            write(at - 7, &[0x83, 0x7C, 0x24, 0x38, 0, 0x74, 5]);
        }
        write(ENDS, &call((ENDS, RESTORE)));
        write(ENDS + 5, &[0x48, 0x81, 0xC4, 0xA8, 0, 0, 0, 0xC3]);
        for (from, to) in STEPS.into_iter().chain(SAID.map(|at| (at, SAYS))).chain(TAIL) {
            write(from, &call((from, to)));
        }
        // mov rcx, 11; mov rdx, 12; mov r8, 13; mov r9, 14
        write(STEPS[2].0 - 28, &[0x48, 0xC7, 0xC1, 11, 0, 0, 0, 0x48, 0xC7, 0xC2, 12, 0, 0, 0, 0x49, 0xC7, 0xC0, 13, 0, 0, 0, 0x49, 0xC7, 0xC1, 14, 0, 0, 0]);
        // mov rax, a number; movq xmm0 to xmm3, rax
        let numbers: Vec<u8> = [1.5f64, 2.5, 3.5, 4.5].iter().zip(0u8..).flat_map(|(n, k)| [&[0x48, 0xB8][..], &n.to_le_bytes(), &[0x66, 0x48, 0x0F, 0x6E, 0xC0 + 8 * k]].concat()).collect();
        write(STEPS[3].0 - numbers.len(), &numbers);
        // What queues it: sub rsp, 40; lea r8, job; mov edx, 1; xor r9d, r9d; mov byte ptr [rsp + 32], 0; the call; add rsp, 40; ret
        let begin = QUEUES.0 - 24;
        let job = (JOB as i32 - (begin as i32 + 11)).to_le_bytes();
        write(begin, &[&[0x48, 0x83, 0xEC, 0x28, 0x4C, 0x8D, 0x05][..], &job, &[0xBA, 1, 0, 0, 0, 0x45, 0x31, 0xC9, 0xC6, 0x44, 0x24, 0x20, 0]].concat());
        write(QUEUES.0, &[&call(QUEUES)[..], &[0x48, 0x83, 0xC4, 0x28, 0xC3]].concat());
        // SAFETY: a program with these calls, of which nothing runs yet.
        unsafe { put(base) }.unwrap();
        base
    })
}

/// What the render thread queues for a phase.
fn frame(phase: usize, halves: bool) -> Vec<Record> {
    let base = program();
    choose(halves);
    // SAFETY: the function written above.
    unsafe { std::mem::transmute::<usize, extern "system" fn(usize)>(base + QUEUES.0 - 24)(phase) };
    QUEUE.take()
}

/// What a recording thread does with a job: the steps it came to.
fn record(r: &Record) -> Vec<usize> {
    // SAFETY: a record of a job of the program above.
    unsafe {
        begins(std::ptr::from_ref(r) as usize);
        std::mem::transmute::<usize, extern "system" fn(usize, u32)>(r.job)(r.phase, r.number);
    }
    ends();
    let mut log = LOG.take();
    assert_eq!(log.pop(), Some(RESTORE));
    log
}

/// One at a time: whether the job is queued in halves holds for all.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// All of the steps, in the job's order.
fn all() -> Vec<usize> {
    let mut all: Vec<_> = STEPS.into_iter().chain(SAID.map(|at| (at, SAYS))).chain(TAIL).collect();
    all.sort_unstable();
    all.into_iter().map(|(_, step)| step).collect()
}

#[test]
fn the_calls_are_in_the_job_and_in_order() {
    assert!(STEPS.is_sorted_by_key(|s| s.0) && STEPS[0].0 > CODE);
    assert_eq!(STEPS[CUT], (0x15B_4DC1, 0x4FC_6C00));
    assert!(STEPS[CUT].0 < FLAG.0 && TAIL.is_sorted_by_key(|s| s.0) && ASKS.0 < ENDS);
    // As the disassembler has two of them.
    assert_eq!((call(STEPS[CUT]), call(QUEUES)), ([0xE8, 0x3A, 0x1E, 0xA1, 0x03], [0xE8, 0xA3, 0x22, 0xFE, 0x02]));
}

#[test]
fn whole_it_does_all_of_its_steps() {
    let _alone = alone();
    let jobs = frame(7, false);
    assert_eq!((jobs.len(), jobs[0].phase, jobs[0].number, jobs[0].kind), (1, 7, 0, 1));
    // SAFETY: a record as the engine's.
    assert_eq!(unsafe { which(std::ptr::from_ref(&jobs[0]) as usize) }, None);
    assert_eq!(record(&jobs[0]), all());
}

#[test]
fn two_halves_do_what_the_whole_does() {
    let _alone = alone();
    for _ in 0..3 {
        let jobs = frame(9, true);
        assert_eq!((jobs.len(), jobs[0].phase, jobs[1].phase), (2, 9, 9));
        // SAFETY: records as the engine's.
        assert_eq!([0, 1].map(|k| unsafe { which(std::ptr::from_ref(&jobs[k]) as usize) }), [Some(false), Some(true)]);
        let (first, second) = (record(&jobs[0]), record(&jobs[1]));
        // What the job says in front of the cut both say; everything else is done once, and the first half's comes first.
        let cut = all().iter().position(|&s| s == STEPS[CUT].1).unwrap();
        assert_eq!(first, all()[..cut]);
        assert_eq!(second, [&[SAYS][..], &all()[cut..]].concat());
    }
}

#[test]
fn changing_turns_does_not_relabel_queued_jobs() {
    let _alone = alone();
    let jobs = frame(7, true);
    assert_eq!(line(), Some("the lighting in halves"));
    TURNS.store(true, Relaxed);
    stretch_ends();
    assert_eq!(line(), None);
    let second = record(&jobs[1]);
    let first = record(&jobs[0]);
    assert_eq!([&first[..], &second[1..]].concat(), all());
    stretch_ends();
    TURNS.store(false, Relaxed);
    assert_eq!(line(), Some("the lighting in halves"));
    choose(false);
}

#[test]
fn the_lighting_stays_whole_unless_asked() {
    for whole in [None, Some(""), Some("  "), Some("0"), Some(" 0 "), Some("yes"), Some("Turns")] {
        assert_eq!(Asked::of(whole), Asked::Whole, "{whole:?}");
    }
    assert_eq!([Some("1"), Some(" 1 "), Some("turns"), Some(" turns ")].map(Asked::of), [Asked::Halves, Asked::Halves, Asked::Turns, Asked::Turns]);
}

#[test]
fn the_buffer_is_updated_once_and_the_light_bindings_stay_with_their_reader() {
    let _alone = alone();
    let jobs = frame(3, true);
    let (first, second) = std::thread::scope(|scope| {
        let other = scope.spawn(|| record(&jobs[1]));
        (record(&jobs[0]), other.join().unwrap())
    });
    let tail = TAIL.map(|call| call.1);
    let relevant = |log: &[usize]| log.iter().copied().filter(|step| tail.contains(step)).collect::<Vec<_>>();
    assert_eq!(first.iter().chain(&second).filter(|&&step| step == UPDATE.1).count(), 1);
    assert!(relevant(&first).is_empty());
    assert_eq!(relevant(&second), tail);
}

#[test]
fn skipping_optional_updates_still_binds_the_table_and_runs_both_epilogues() {
    let _alone = alone();
    let whole = record(&frame(0, false)[0]);
    let jobs = frame(0, true);
    let first = record(&jobs[0]);
    let second = record(&jobs[1]);
    assert!(!whole.contains(&FLAG.1) && !whole.contains(&UPDATE.1));
    assert!(!first.contains(&STEPS[CUT].1));
    assert_eq!(second[..3], [SAYS, STEPS[CUT].1, TABLE.1]);
    assert_eq!([&first[..], &second[1..]].concat(), whole);
}

#[test]
fn only_our_lighting_records_are_split() {
    let _alone = alone();
    let mut job = frame(4, false)[0];
    for number in [0, 1, 4, u32::MAX] {
        job.number = number;
        assert_eq!(record(&job), all());
    }
    job.job = program() + CODE;
    for number in [FIRST, SECOND] {
        job.number = number;
        assert_eq!(record(&job), all());
    }
}
