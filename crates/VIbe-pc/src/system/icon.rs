//! VIbe's V as the icon of the windows and of the program's file.
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, GetSystemMetrics, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, PostMessageW, SM_CXICON, SM_CXSMICON, WM_SETICON,
};

/// Gives a window of ours the icon, large and small. (Drawn by a thread of its own and posted: nobody waits for it. The icons stay as long as the process.)
pub(crate) fn give(window: HWND) {
    let window = window as usize;
    let drawn = std::thread::Builder::new().name("pc-icon".into()).spawn(move || {
        for (which, metric, usual) in [(ICON_BIG, SM_CXICON, 32), (ICON_SMALL, SM_CXSMICON, 16)] {
            // SAFETY: a plain question.
            let n = Some(unsafe { GetSystemMetrics(metric) }).filter(|&n| n > 0).unwrap_or(usual);
            let bits = VIbe_overlay::icon(n as usize);
            // SAFETY: a picture as icon resources hold it, as long as is said; the message has nothing but the icon in it. (If the window has gone, Windows says no.)
            unsafe {
                let icon = CreateIconFromResourceEx(bits.as_ptr(), bits.len() as u32, 1, 0x3_0000, n, n, LR_DEFAULTCOLOR);
                if !icon.is_null() {
                    PostMessageW(window as HWND, WM_SETICON, which as usize, icon as isize);
                }
            }
        }
    });
    if let Err(e) = drawn {
        tracing::debug!("window: no icon: {e}");
    }
}

/// The resources of a program with the icon in all usual sizes, as they lie in memory at `rva`.
pub(super) fn resources(rva: u32) -> Vec<u8> {
    const SIZES: [usize; 7] = [16, 24, 32, 48, 64, 128, 256];
    const ICON: u32 = 3;
    const GROUP: u32 = 14;
    let pictures = SIZES.map(VIbe_overlay::icon);
    // What names them all: for each its size, colours and number.
    let mut group: Vec<u8> = [0u16, 1, SIZES.len() as u16].iter().flat_map(|n| n.to_le_bytes()).collect();
    for (i, (n, bits)) in SIZES.iter().zip(&pictures).enumerate() {
        // (256 is written as nought.)
        group.extend([*n as u8, *n as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((bits.len() as u32).to_le_bytes());
        group.extend((i as u16 + 1).to_le_bytes());
    }
    let mut leaves: Vec<(u32, u32, &[u8])> = pictures.iter().enumerate().map(|(i, bits)| (ICON, i as u32 + 1, &bits[..])).collect();
    leaves.push((GROUP, 1, &group));

    // Three levels: the kind, the number, the language; then where each lies.
    let table = |entries: &[(u32, u32)]| -> Vec<u8> {
        let head = [0u32, 0, 0, (entries.len() as u32) << 16];
        head.into_iter().chain(entries.iter().flat_map(|&(id, at)| [id, at])).flat_map(u32::to_le_bytes).collect()
    };
    const DEEPER: u32 = 1 << 31;
    let long = |n: usize| 16 + 8 * n as u32;
    let kinds = [ICON, GROUP].map(|kind| leaves.iter().filter(|l| l.0 == kind).collect::<Vec<_>>());
    let (numbers, languages) = (long(2), long(2) + kinds.iter().map(|k| long(k.len())).sum::<u32>());
    let entries = languages + leaves.len() as u32 * long(1);
    let mut out = table(&[(ICON, DEEPER | numbers), (GROUP, DEEPER | (numbers + long(kinds[0].len())))]);
    let mut before = 0;
    for kind in &kinds {
        let rows: Vec<_> = kind.iter().zip(before..).map(|(l, i)| (l.1, DEEPER | (languages + i * long(1)))).collect();
        before += rows.len() as u32;
        out.extend(table(&rows));
    }
    for i in 0..leaves.len() as u32 {
        out.extend(table(&[(0x409, entries + 16 * i)]));
    }
    let mut at = entries + 16 * leaves.len() as u32;
    for (.., bits) in &leaves {
        out.extend([rva + at, bits.len() as u32, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
        at = (at + bits.len() as u32).next_multiple_of(8);
    }
    for (.., bits) in &leaves {
        out.extend_from_slice(bits);
        out.resize(out.len().next_multiple_of(8), 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, SendMessageW, WM_GETICON, WS_POPUP,
    };

    #[test]
    fn a_window_gets_both_icons() {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: a window of this thread that is never shown.
        unsafe {
            let window = CreateWindowExW(0, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), null_mut(), null());
            assert!(!window.is_null());
            give(window);
            let has = |which: u32| SendMessageW(window, WM_GETICON, which as usize, 0) != 0;
            let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !(has(ICON_BIG) && has(ICON_SMALL)) && std::time::Instant::now() < until {
                let mut message: MSG = std::mem::zeroed();
                while PeekMessageW(&mut message, window, 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(has(ICON_BIG) && has(ICON_SMALL));
            DestroyWindow(window);
        }
    }
}
