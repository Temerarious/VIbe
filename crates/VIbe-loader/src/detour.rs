//! Detours: our code in place of a title function, which stays callable.
//!
//! ```text
//! function:  jmp relay              ; E9 rel32, over its first instructions
//! relay:     jmp [rip+0]; <hook>    ; FF 25 00000000, imm64
//! original:  <the instructions the jump displaced>
//!            jmp [rip+0]; <function + their length>
//! ```
//!
//! The relay and the copy lie in a page of ours within reach of a 32-bit
//! jump of the function (as the TLS thunks do, [`crate::tls`]); the hook may
//! lie anywhere. Calling the original runs the function as it was: no
//! register is touched on either way, and from the end of the displaced
//! instructions on, the function's frame and unwind data are its own. The
//! copy itself has no unwind data: a walk of a thread caught in those few
//! instructions reads it as a leaf.
//!
//! There is no instruction decoder here. The caller names the displaced
//! bytes (whole instructions, five bytes or more, of the one build the hook
//! is for), and they are compared with the image before anything is
//! written, so another build is refused and not broken. A moved instruction
//! needs one thing changed, a RIP-relative displacement, and the caller says
//! where those lie. Relative branches and calls cannot be displaced, nor can
//! instructions another branch of the function jumps to.
//!
//! After a VTLE build's `detour.rs` (GPL-3.0-or-later, as VIbe; credit to the
//! VTLE Project teams):
//! the same layout and checks, only the detour and the plain patch.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// `jmp [rip+0]`, followed by the address.
const JUMP: [u8; 6] = [0xFF, 0x25, 0, 0, 0, 0];
const JUMP_LEN: usize = JUMP.len() + 8;
/// The most bytes a detour displaces: a five-byte jump can end inside an
/// instruction of up to fifteen.
const MAX_DISPLACED: usize = 19;
/// One detour's room in a page: the relay, the copy and the jump back.
const SLOT: usize = (JUMP_LEN + MAX_DISPLACED + JUMP_LEN).next_multiple_of(16);
const PAGE: usize = 0x1000;
/// How far from a function a page of an earlier detour may lie to serve it
/// too. A new page lies within 1 GiB (`crate::tls::near`), and a 32-bit
/// displacement reaches 2 GiB: the rest is for what the displaced
/// instructions address, elsewhere in the function's image.
const REACH: usize = 0x6000_0000;

/// Our pages and how much of each is used.
static PAGES: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

#[derive(Debug, thiserror::Error)]
pub enum DetourError {
    #[error("a detour displaces 5 to {MAX_DISPLACED} bytes and a patch as many as it replaces, not {0}")]
    Length(usize),
    #[error("a displacement at {0} is not inside the displaced bytes")]
    Displacement(usize),
    #[error("the code at {0:#x} is not the code the hook was written for")]
    OtherCode(usize),
    #[error("no free page near {0:#x}")]
    NoRoom(usize),
    #[error("{0:#x} is out of reach of a 32-bit displacement")]
    Reach(usize),
    #[error("the code at {0:#x} cannot be made writable")]
    Protect(usize),
}

/// Puts `hook` in place of the function at `target`, whose first bytes are
/// `displaced`, and stores in `original` what to call for the function as
/// it was (same signature), before the first call can reach the hook.
/// `rip_relative` holds the offsets in `displaced` of the 32-bit
/// displacements of RIP-relative operands. On an error the function is as
/// it was.
///
/// # Safety
/// `target` is the start of a function in mapped code whose first
/// `displaced.len()` bytes are whole instructions that no branch targets and
/// that hold no relative branch; `hook` has the function's signature and
/// lives as long as the process; no thread is executing those bytes (the
/// write over them is not atomic: detours go in before the title runs).
pub unsafe fn detour(
    target: usize,
    displaced: &[u8],
    rip_relative: &[usize],
    hook: usize,
    original: &AtomicUsize,
) -> Result<(), DetourError> {
    let len = displaced.len();
    if !(5..=MAX_DISPLACED).contains(&len) {
        return Err(DetourError::Length(len));
    }
    if let Some(&at) = rip_relative.iter().find(|&&at| at + 4 > len) {
        return Err(DetourError::Displacement(at));
    }
    // SAFETY: mapped code, by contract.
    if unsafe { std::slice::from_raw_parts(target as *const u8, len) } != displaced {
        return Err(DetourError::OtherCode(target));
    }
    let mut pages = PAGES.lock().unwrap_or_else(|e| e.into_inner());
    let serves = |&(page, used): &(usize, usize)| page.abs_diff(target) <= REACH && used + SLOT <= PAGE;
    let index = match pages.iter().position(serves) {
        Some(index) => index,
        None => {
            let page = crate::tls::near(target, 0).map_err(|_| DetourError::NoRoom(target))?;
            pages.push((page as usize, 0));
            pages.len() - 1
        }
    };
    let (page, used) = pages[index];
    let relay = page + used;
    let copy = relay + JUMP_LEN;

    let mut code = Vec::with_capacity(SLOT);
    code.extend_from_slice(&JUMP);
    code.extend_from_slice(&(hook as u64).to_le_bytes());
    code.extend_from_slice(displaced);
    for &at in rip_relative {
        // The operand is where it was; the instruction is not.
        let field = JUMP_LEN + at;
        let old = i32::from_le_bytes(code[field..field + 4].try_into().expect("four bytes"));
        let aimed = (target + at + 4).wrapping_add_signed(old as isize);
        let new = i32::try_from(aimed as i64 - (copy + at + 4) as i64).map_err(|_| DetourError::Reach(aimed))?;
        code[field..field + 4].copy_from_slice(&new.to_le_bytes());
    }
    code.extend_from_slice(&JUMP);
    code.extend_from_slice(&((target + len) as u64).to_le_bytes());
    let jump = i32::try_from(relay as i64 - (target + 5) as i64).map_err(|_| DetourError::Reach(relay))?;

    // SAFETY: our page, executable whenever a detour in it can run (other
    // slots of it may be running now); then the function's first bytes, by
    // contract, made writable for the jump and given their protection back.
    unsafe {
        let mut old = 0u32;
        if VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err(DetourError::Protect(page));
        }
        std::ptr::copy_nonoverlapping(code.as_ptr(), relay as *mut u8, code.len());
        VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READ, &mut old);
        FlushInstructionCache(GetCurrentProcess(), relay as *const _, code.len());
        pages[index].1 = used + SLOT;
        original.store(copy, Ordering::Release);

        if VirtualProtect(target as *const _, len, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err(DetourError::Protect(target));
        }
        let entry = std::slice::from_raw_parts_mut(target as *mut u8, len);
        // The jump, and traps over what is left of the last instruction.
        entry[0] = 0xE9;
        entry[1..5].copy_from_slice(&jump.to_le_bytes());
        entry[5..].fill(0xCC);
        VirtualProtect(target as *const _, len, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), target as *const _, len);
    }
    tracing::trace!(
        target = format_args!("{target:#x}"),
        relay = format_args!("{relay:#x}"),
        hook = format_args!("{hook:#x}"),
        "detour: placed"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Code of ours at a page near this crate's code: `bytes`, executable.
    fn code(bytes: &[u8]) -> usize {
        let page = crate::tls::near(code as *const () as usize, 0).expect("a page") as usize;
        // SAFETY: our fresh page, written then made executable.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), page as *mut u8, bytes.len());
            let mut old = 0u32;
            assert_ne!(VirtualProtect(page as *const _, PAGE, PAGE_EXECUTE_READ, &mut old), 0);
        }
        page
    }

    type Unary = extern "system" fn(u64) -> u64;

    static PLUS_ONE: AtomicUsize = AtomicUsize::new(0);

    /// In place of `x + 1`: ten times what the original gives.
    extern "system" fn times_ten(x: u64) -> u64 {
        // SAFETY: the original's address, set before the detour was placed.
        let original: Unary = unsafe { std::mem::transmute(PLUS_ONE.load(Ordering::Acquire)) };
        original(x) * 10
    }

    #[test]
    fn the_hook_runs_and_the_original_stays_callable() {
        // mov rax, rcx; add rax, 1; ret
        let target = code(&[0x48, 0x89, 0xC8, 0x48, 0x83, 0xC0, 0x01, 0xC3]);
        // SAFETY: our function, whose first seven bytes are two whole
        // instructions; no other thread runs it.
        unsafe { detour(target, &[0x48, 0x89, 0xC8, 0x48, 0x83, 0xC0, 0x01], &[], times_ten as Unary as usize, &PLUS_ONE) }
            .expect("placed");
        // SAFETY: the function, now entered through the hook.
        let f: Unary = unsafe { std::mem::transmute(target) };
        assert_eq!(f(5), 60);
    }

    static ADDRESS: AtomicUsize = AtomicUsize::new(0);

    extern "system" fn same(x: u64) -> u64 {
        // SAFETY: as above.
        let original: Unary = unsafe { std::mem::transmute(ADDRESS.load(Ordering::Acquire)) };
        original(x)
    }

    #[test]
    fn a_rip_relative_operand_still_names_what_it_named() {
        // lea rax, [rip + 0x100]; ret
        let target = code(&[0x48, 0x8D, 0x05, 0x00, 0x01, 0x00, 0x00, 0xC3]);
        // SAFETY: our function.
        let f: Unary = unsafe { std::mem::transmute(target) };
        let before = f(0);
        assert_eq!(before, (target + 7 + 0x100) as u64);
        // SAFETY: our function; the displacement lies at offset 3.
        unsafe { detour(target, &[0x48, 0x8D, 0x05, 0x00, 0x01, 0x00, 0x00], &[3], same as Unary as usize, &ADDRESS) }
            .expect("placed");
        assert_eq!(f(0), before);
    }

    #[test]
    fn other_code_is_refused_and_left_as_it_was() {
        let bytes = [0x48, 0x89, 0xC8, 0x48, 0x83, 0xC0, 0x01, 0xC3];
        let target = code(&bytes);
        let unused = AtomicUsize::new(0);
        // SAFETY: the comparison fails before anything is written.
        let placed = unsafe { detour(target, &[0x48, 0x89, 0xC8, 0x48, 0x83, 0xC0, 0x02], &[], same as Unary as usize, &unused) };
        assert!(matches!(placed, Err(DetourError::OtherCode(_))));
        // SAFETY: our page, readable.
        assert_eq!(unsafe { std::slice::from_raw_parts(target as *const u8, bytes.len()) }, bytes);
        assert_eq!(unused.load(Ordering::Relaxed), 0);
    }
}
