//! The lighting's job in two halves, which two threads record at the same time (`docs/PC_SYSTEM.md`, "The lighting in two halves").
//!
//! The engine records all of a frame's light in one job: what shades it, what bounces, what mirrors, what its rays found, and at last the lights
//! themselves, some hundred steps one behind the other. On the console that is nothing. On a PC it is by far the longest job (in a drive through the
//! busy-scene 10.7 of the 11.0 ms until a frame is recorded), and however many threads there are, no frame is done before it.
//!
//! The steps lean on each other, but on the card: one has it write what the next has it read. And the card runs the jobs' lists in the frame's order,
//! whoever recorded them, and when. So the job is queued twice, once right behind the other, and the two threads that take them go through the same
//! function. The first leaves it at [`CUT`], at the start of pass 0x45. The second repeats the setup for its own context but skips the
//! earlier [`STEPS`] that are already in the first list.
//!
//! Keep the conditional flag change at +0x15B4E8A with the later bind of table 4, which can read it. The former cut at +0x15B62DC also
//! repeated a conditional buffer update (+0x15B5532) and separated the light count and bindings (+0x15B57E3) from the later dispatches
//! (+0x15B64FF). Waiting for the count did not transfer the first thread's context.
//!
//! Off unless asked for (`VIbe_PC_JOB_HALVES=1`, or `turns` for whole and in halves by turns). The previous split made shadows too dark. With
//! this cut they are right, but it was no faster where it was measured (31 Dec, `docs/PC_SYSTEM.md`).
//!
//! The cut and what is kept together behind it are from Vodka Continued, by Sinkleberg (53cac857, GPL-3.0-or-later).
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};

/// The call that queues the job, and the function it is to.
const QUEUES: (usize, usize) = (0x200_E038, 0x4FF_02E0);
/// The job's function, as the engine names it: a jump to its code.
const JOB: usize = 0x15B_4AA0;
/// The steps in front of the cut that give the card work: the calls in the job's function, and the functions they are to. The last one is the cut
/// itself, the first step of the second half.
const STEPS: [(usize, usize); 11] = [
    (0x15B_4B76, 0x358_DF90), (0x15B_4B7B, 0x356_6BE0), (0x15B_4C21, 0x262_26F0), (0x15B_4C84, 0x262_4330), (0x15B_4CE7, 0x35D_4C60),
    (0x15B_4CEC, 0x33A_2280), (0x15B_4D4A, 0x262_45E0), (0x15B_4D83, 0x57_36A0), (0x15B_4D88, 0x359_B4A0), (0x15B_4D8D, 0x359_BC80),
    (0x15B_4DC1, 0x4FC_6C00),
];
const CUT: usize = STEPS.len() - 1;
/// Where the job's function puts back what it changed for its thread, and returns. It needs nothing for that but its place on the stack.
const ENDS: usize = 0x15B_6D84;

/// In the engine's record of a job: its function, and a number that the function is given beside its phase. The lighting's makes nothing of it.
const FUNCTION: usize = 8;
const NUMBER: usize = 0x18;

/// The job's number is zero for the whole job. The two records need only identify their own part.
const FIRST: u32 = 2;
const SECOND: u32 = 3;

/// Where the program is, once the job's calls are ours.
static BASE: AtomicUsize = AtomicUsize::new(0);
/// Whether the job is queued in halves now, and whether that changes with every stretch.
static ON: AtomicBool = AtomicBool::new(false);
static TURNS: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// What the calling thread records now.
    static HALF: Cell<Option<bool>> = const { Cell::new(None) };
}

/// What `VIbe_PC_JOB_HALVES` asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Asked {
    Whole,
    Halves,
    Turns,
}

impl Asked {
    fn of(value: Option<&str>) -> Asked {
        match value.map(str::trim) {
            None | Some("" | "0") => Asked::Whole,
            Some("1") => Asked::Halves,
            Some("turns") => Asked::Turns,
            Some(other) => {
                tracing::warn!("the engine: VIbe_PC_JOB_HALVES={other} says nothing: 0, 1 or turns");
                Asked::Whole
            }
        }
    }
}

/// From the next frame on the job is recorded in halves, or whole. (In halves only if the job's calls are ours: the program was started so.)
pub(crate) fn choose(on: bool) {
    if on && BASE.load(Acquire) == 0 {
        tracing::warn!("the engine: the lighting stays whole: halves need a start with VIbe_PC_JOB_HALVES=1");
    }
    ON.store(on && BASE.load(Acquire) != 0, Relaxed);
}

/// The log has a line about the frames since the last time.
pub(super) fn stretch_ends() {
    if TURNS.load(Relaxed) {
        choose(!ON.load(Relaxed));
    }
}

/// What to add to the log while the lighting is split.
pub(super) fn line() -> Option<&'static str> {
    ON.load(Relaxed).then_some("the lighting in halves")
}

/// Whether a job is the second half of the lighting (`Some(true)`), the first (`Some(false)`), or neither.
///
/// # Safety
/// `record` is what the engine queues a job with.
pub(super) unsafe fn which(record: usize) -> Option<bool> {
    let base = BASE.load(Acquire);
    // SAFETY: the caller's. Only the lighting job uses our numbers.
    unsafe {
        if base == 0 || ((record + FUNCTION) as *const usize).read() != base + JOB {
            return None;
        }
        match ((record + NUMBER) as *const u32).read() {
            FIRST => Some(false),
            SECOND => Some(true),
            _ => None,
        }
    }
}

/// The calling thread records a job from now on, until it says [`ends`].
///
/// # Safety
/// `record` is what the engine queues a job with.
pub(super) unsafe fn begins(record: usize) {
    // SAFETY: the caller's.
    HALF.set(unsafe { which(record) });
}

pub(super) fn ends() {
    HALF.set(None);
}

/// In place of the engine's call that queues the job: `(phase, kind, function, number, whether it waits for no view)`.
extern "system" fn queued(phase: usize, kind: u32, job: usize, number: u32, viewless: u8) {
    // SAFETY: the function the call was to, with its arguments.
    let queue = unsafe { std::mem::transmute::<usize, extern "system" fn(usize, u32, usize, u32, u8)>(BASE.load(Acquire) + QUEUES.1) };
    if !ON.load(Relaxed) {
        return queue(phase, kind, job, number, viewless);
    }
    for half in [FIRST, SECOND] {
        queue(phase, kind, job, half, viewless);
    }
}

/// In place of the calls of [`STEPS`]: r11 has the step's number. Whatever the step is given it gets.
#[unsafe(naked)]
extern "system" fn a_step() {
    core::arch::naked_asm!(
        "sub rsp, 0x88",
        "mov [rsp + 0x20], rcx",
        "mov [rsp + 0x28], rdx",
        "mov [rsp + 0x30], r8",
        "mov [rsp + 0x38], r9",
        "movups [rsp + 0x40], xmm0",
        "movups [rsp + 0x50], xmm1",
        "movups [rsp + 0x60], xmm2",
        "movups [rsp + 0x70], xmm3",
        "mov ecx, r11d",
        "lea rdx, [rsp + 0x88]",
        "call {goes}",
        "mov rcx, [rsp + 0x20]",
        "mov rdx, [rsp + 0x28]",
        "mov r8, [rsp + 0x30]",
        "mov r9, [rsp + 0x38]",
        "movups xmm0, [rsp + 0x40]",
        "movups xmm1, [rsp + 0x50]",
        "movups xmm2, [rsp + 0x60]",
        "movups xmm3, [rsp + 0x70]",
        "add rsp, 0x88",
        "jmp rax",
        goes = sym goes,
    )
}

#[unsafe(naked)]
extern "system" fn nothing() {
    core::arch::naked_asm!("ret")
}

/// Where the call of a step leads on the calling thread. `back`: where it returns to.
extern "system" fn goes(step: usize, back: *mut usize) -> usize {
    let base = BASE.load(Acquire);
    match HALF.get() {
        Some(true) if step < CUT => nothing as *const () as usize,
        Some(false) if step == CUT => {
            // SAFETY: the call's own return address. The stack is as it is at every call in the job.
            unsafe { back.write(base + ENDS) };
            nothing as *const () as usize
        }
        _ => base + STEPS[step].1,
    }
}

/// The bytes of a call from one place in the program to another.
fn call((from, to): (usize, usize)) -> [u8; 5] {
    let mut bytes = [0xE8; 5];
    bytes[1..].copy_from_slice(&(to as i32 - (from as i32 + 5)).to_le_bytes());
    bytes
}

/// # Safety
/// See [`super::install`].
unsafe fn put(base: usize) -> Result<(), String> {
    let not = |rva: usize, e: VIbe_loader::DetourError| format!("the engine: the lighting's job in halves at +{rva:#x}: {e}");
    BASE.store(base, Release);
    for (k, step) in STEPS.iter().enumerate() {
        // mov r11d, k; mov rax, a_step; jmp rax
        let mut stub = vec![0x41, 0xBB];
        stub.extend((k as u32).to_le_bytes());
        stub.extend([0x48, 0xB8]);
        stub.extend((a_step as *const () as u64).to_le_bytes());
        stub.extend([0xFF, 0xE0]);
        // SAFETY: by contract; the bytes are compared. What is called gets the arguments, and keeps what a function keeps.
        unsafe { VIbe_loader::call_stub(base + step.0, &call(*step), &stub) }.map_err(|e| not(step.0, e))?;
    }
    // SAFETY: as above.
    unsafe { VIbe_loader::call_site(base + QUEUES.0, &call(QUEUES), queued as *const () as usize) }.map_err(|e| not(QUEUES.0, e))
}

/// # Safety
/// See [`super::install`].
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    match Asked::of(std::env::var("VIbe_PC_JOB_HALVES").ok().as_deref()) {
        Asked::Whole => {
            tracing::info!("the engine: the lighting's job stays whole");
            return Ok(());
        }
        Asked::Halves => {}
        Asked::Turns => TURNS.store(true, Relaxed),
    }
    // SAFETY: by contract.
    unsafe { put(base)? };
    choose(true);
    tracing::info!("the engine: two threads record the lighting{}", if TURNS.load(Relaxed) { ", and one, by turns" } else { "" });
    Ok(())
}

#[cfg(test)]
#[path = "halves_tests.rs"]
mod tests;
