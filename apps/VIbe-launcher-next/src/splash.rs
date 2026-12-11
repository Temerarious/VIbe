//! The start-up mark: once a title's window shows, the VIbe mark
//! (`crate::art::brand`) sits in the middle of the game's picture for three
//! seconds, fading in and out; nothing else is covered and nothing shows
//! before the game's window does.
//!
//! Its clock starts when the game's window first shows, so it is tied to the
//! window's start and not to when the user looks at it. It is one still
//! picture in a layered window of its own (per-pixel alpha, drawn by the
//! system), owned by the game's window: Windows keeps it just above that
//! window and moves it out of sight with it, so it never covers another
//! program. It follows the game window's picture, costs the game nothing
//! (a thread of its own), takes no clicks and no focus, has no taskbar
//! button, and is off with the launcher's setting "Show the VIbe mark over
//! the game as it starts". As the game's window shows, it is brought to the
//! front, again for a few seconds if Windows did not let it the first time.
//! It only draws and brings the window forward; it starts nothing and makes
//! no connection.

use std::time::{Duration, Instant};

/// How long the mark shows once the game's window does.
pub const SHOWN: Duration = Duration::from_secs(3);
/// Its fade in and out.
const FADE: Duration = Duration::from_millis(400);
/// How long the game's window is waited for (a first start translates its
/// shaders before it opens one).
pub const WAIT: Duration = Duration::from_secs(15 * 60);
/// How long the game's window is pushed to the front after it shows.
const PUSH: Duration = Duration::from_secs(5);

/// The mark's opacity, 0 to 255, `t` after the game's window first showed.
fn opacity(t: Duration) -> u8 {
    let edge = if t < FADE {
        t.as_secs_f32() / FADE.as_secs_f32()
    } else if t + FADE > SHOWN {
        SHOWN.saturating_sub(t).as_secs_f32() / FADE.as_secs_f32()
    } else {
        1.0
    };
    (edge.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The mark's height for a game window `h` pixels tall.
fn mark_height(h: i32) -> f32 {
    (h as f32 * 0.24).clamp(48.0, 640.0)
}

/// The picture as premultiplied BGRA, the way a layered window takes it.
fn bgra(p: &crate::art::Canvas) -> Vec<u8> {
    p.premultiplied_rgba8().as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [b, g, r, a]).collect()
}

/// Watches for the window of the title whose program (process `pid`) was
/// started now, on a thread of its own: brings it to the front when it shows,
/// and with `mark` shows the mark over it.
pub fn start(pid: u32, mark: bool) {
    let began = Instant::now();
    // The launcher, in front as Launch was pressed, lets the game take the
    // front when its window comes.
    // SAFETY: a plain call.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pid) };
    let _ = std::thread::Builder::new().name("start-up mark".into()).spawn(move || run(pid, began, mark));
}

/// Brings `hwnd` to the front; when Windows refuses a plain request, by
/// joining the input of the window in front for the moment, the way a
/// program the user just started is let to. Whether it is in front now.
fn to_front(hwnd: usize) -> bool {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SW_SHOW, SetForegroundWindow, ShowWindow,
    };
    let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;
    // SAFETY: plain calls on window handles and thread ids the system gave;
    // the input is detached again before returning.
    unsafe {
        let front = GetForegroundWindow();
        if front == hwnd {
            return true;
        }
        if SetForegroundWindow(hwnd) != 0 && GetForegroundWindow() == hwnd {
            return true;
        }
        let ours = GetCurrentThreadId();
        let theirs = if front.is_null() { 0 } else { GetWindowThreadProcessId(front, std::ptr::null_mut()) };
        let joined = theirs != 0 && theirs != ours && AttachThreadInput(theirs, ours, 1) != 0;
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        if joined {
            AttachThreadInput(theirs, ours, 0);
        }
        GetForegroundWindow() == hwnd
    }
}

fn run(pid: u32, began: Instant, mark: bool) {
    use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
    use windows_sys::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, ReleaseDC, SelectObject,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SW_HIDE,
        SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
    };
    // The game's window first; nothing shows before it. The mark's clock
    // starts as it shows.
    let (_, game_hwnd) = loop {
        if let Some(found) = pid_window(pid) {
            break found;
        }
        if began.elapsed() > WAIT {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let appeared = Instant::now();
    let mut in_front = to_front(game_hwnd);
    if !mark {
        // Only the push to the front, for a few seconds.
        while !in_front && appeared.elapsed() < PUSH {
            std::thread::sleep(Duration::from_millis(250));
            match pid_window(pid) {
                Some((_, hwnd)) => in_front = to_front(hwnd),
                None => return,
            }
        }
        return;
    }
    let class: Vec<u16> = "VIbeStartUpMark\0".encode_utf16().collect();
    /// The picture drawn for one height, selected into a memory DC.
    struct Drawn {
        height: i32,
        w: i32,
        h: i32,
        dc: HDC,
        bitmap: HBITMAP,
        old: HGDIOBJ,
    }
    // SAFETY: a window class, window and GDI objects of this thread's, used
    // and let go of here before the thread ends.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: module, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        // Owned by the game's window (a pop-up's parent is its owner): kept
        // just above it, and never above other programs.
        let hwnd: HWND = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            game_hwnd as HWND,
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        let screen_dc = GetDC(std::ptr::null_mut());
        let mut drawn: Option<Drawn> = None;
        let release = |d: Drawn| {
            SelectObject(d.dc, d.old);
            DeleteObject(d.bitmap);
            DeleteDC(d.dc);
        };
        let mut visible = false;
        loop {
            let t = appeared.elapsed();
            if t >= SHOWN {
                break;
            }
            let (x, y, w, h, _) = match pid_window(pid) {
                Some((found, hwnd_now)) => {
                    if !in_front && t < PUSH {
                        in_front = to_front(hwnd_now);
                    }
                    found
                }
                // The game's window is gone.
                None => break,
            };
            let height = mark_height(h) as i32;
            if drawn.as_ref().is_none_or(|d| d.height != height) {
                if let Some(d) = drawn.take() {
                    release(d);
                }
                let p = crate::art::brand(height as f32);
                let (pw, ph) = (p.w as i32, p.h as i32);
                let dc = CreateCompatibleDC(screen_dc);
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pw,
                    biHeight: -ph,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                };
                let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
                let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
                if bitmap.is_null() || bits.is_null() {
                    DeleteDC(dc);
                    break;
                }
                let px = bgra(&p);
                std::ptr::copy_nonoverlapping(px.as_ptr(), bits.cast::<u8>(), px.len());
                let old = SelectObject(dc, bitmap);
                drawn = Some(Drawn { height, w: pw, h: ph, dc, bitmap, old });
            }
            let Some(d) = &drawn else { break };
            let at = POINT { x: x + (w - d.w) / 2, y: y + (h - d.h) / 2 };
            let size = SIZE { cx: d.w, cy: d.h };
            let from = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: opacity(t), AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, screen_dc, &at, &size, d.dc, &from, 0, &blend, ULW_ALPHA);
            if !visible {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                visible = true;
            }
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        if visible {
            ShowWindow(hwnd, SW_HIDE);
        }
        if let Some(d) = drawn.take() {
            release(d);
        }
        ReleaseDC(std::ptr::null_mut(), screen_dc);
        DestroyWindow(hwnd);
    }
}

/// A window's client area on the screen (left, top, width, height) and
/// whether it is the one in front.
type Placed = (i32, i32, i32, i32, bool);

/// The client area, on the screen in pixels, of the largest visible top-level
/// window of process `pid` (the game's), if it has one yet, and whether that
/// window is the one in front; and the window.
fn pid_window(pid: u32) -> Option<(Placed, usize)> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClientRect, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    };
    struct Found {
        pid: u32,
        best: Option<(i32, i32, i32, i32, HWND)>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> i32 {
        // SAFETY: `lparam` is the `Found` passed below, alive for the call.
        let found = unsafe { &mut *(lparam as *mut Found) };
        let mut owner = 0u32;
        // SAFETY: plain queries on a window the system just named.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner != found.pid || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
                return 1;
            }
            let mut rc: RECT = std::mem::zeroed();
            if GetClientRect(hwnd, &mut rc) == 0 {
                return 1;
            }
            let mut corner = POINT { x: 0, y: 0 };
            if ClientToScreen(hwnd, &mut corner) == 0 {
                return 1;
            }
            let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
            if w >= 320 && h >= 200 && found.best.is_none_or(|b| w * h > b.2 * b.3) {
                found.best = Some((corner.x, corner.y, w, h, hwnd));
            }
        }
        1
    }
    let mut found = Found { pid, best: None };
    // SAFETY: the callback reads `found` only during the call; then a plain query.
    unsafe {
        EnumWindows(Some(each), &mut found as *mut Found as LPARAM);
        let front = GetForegroundWindow();
        found.best.map(|(x, y, w, h, hwnd)| ((x, y, w, h, hwnd == front), hwnd as usize))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    #[test]
    fn the_mark_fades_in_holds_and_fades_out_within_three_seconds() {
        use super::{SHOWN, opacity};
        assert_eq!(opacity(Duration::ZERO), 0);
        assert!(opacity(Duration::from_millis(200)) > 100 && opacity(Duration::from_millis(200)) < 155);
        assert_eq!(opacity(Duration::from_millis(1500)), 255);
        assert!(opacity(SHOWN - Duration::from_millis(200)) < 155);
        assert_eq!(opacity(SHOWN), 0);
        assert_eq!(SHOWN, Duration::from_secs(3));
    }

    #[test]
    fn the_picture_is_handed_over_as_premultiplied_bgra() {
        let p = crate::art::brand(60.0);
        let out = super::bgra(&p);
        assert_eq!(out.len(), p.w * p.h * 4);
        // Transparent around the mark, so the game shows through.
        assert_eq!(out[3], 0);
        // Premultiplied: no channel above its alpha.
        assert!(out.as_chunks::<4>().0.iter().all(|px| px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]));
    }
}
