//! VIbe's own marks in the game: the start-up mark (the VIbe logo with
//! its lines beneath it, in the middle of the picture
//! for five seconds from the first present; `VIbe_SPLASH=0` turns it off)
//! and the window's icon (the VIbe V, as the launcher's).
//!
//! Both are drawn by the launcher's own picture code (`shared/art.rs`, plain std,
//! no picture files in the repository), on threads of their own so that no
//! present waits for them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

// The shared picture code; this crate's tests draw blank stand-ins of the
// same sizes, so that they stay quick.
#[cfg(not(test))]
#[path = "../../../../shared/art.rs"]
mod art;

#[cfg(test)]
mod art {
    pub struct Canvas {
        pub w: usize,
        pub h: usize,
    }

    impl Canvas {
        pub fn rgba8(&self) -> Vec<u8> {
            vec![0; self.w * self.h * 4]
        }
    }

    pub fn logo(size: usize) -> Canvas {
        Canvas { w: size, h: size }
    }

    pub fn brand(height: f32) -> Canvas {
        Canvas { w: (height * 1.3) as usize, h: height as usize }
    }
}

use VIbe_overlay::Picture;

use super::sprite::{self, Coverage, Paint, Weight};
use super::{Place, hide_drawn, mix, palette, show_drawn, strokes};

/// How long the mark shows.
const SHOWN_FOR: Duration = Duration::from_secs(5);

static STARTED: AtomicBool = AtomicBool::new(false);

/// At each present, with the output's size: the first one starts the
/// mark. After that, one atomic read.
pub(crate) fn frame(width: u32, height: u32) {
    if STARTED.load(Ordering::Relaxed) || STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let off = std::env::var("VIbe_SPLASH")
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"));
    if off || width == 0 || height == 0 {
        return;
    }
    let spawned = std::thread::Builder::new().name("VIbe-splash".into()).spawn(move || {
        // Drawn here, once, for this output; a different size later (a
        // resize within the five seconds) draws it again at the present.
        let first = Arc::new((height, draw(height)));
        let drawn = first.clone();
        show_drawn(
            Place::Splash,
            Arc::new(move |at| Some(if at.height == drawn.0 { drawn.1.clone() } else { draw(at.height) })),
        );
        std::thread::sleep(SHOWN_FOR);
        hide_drawn(Place::Splash);
    });
    if let Err(error) = spawned {
        tracing::debug!(%error, "start-up mark: no thread to draw it");
    }
}

/// The mark for an output `height` pixels high: the logo about a sixth of
/// it, the lines beneath it, each centred.
fn draw(height: u32) -> Picture {
    let p = palette();
    let u = (height as f32 / 1080.0).clamp(0.5, 3.0);
    let brand = art::brand(180.0 * u);
    let brand_rgba = brand.rgba8();
    // The motto, its "VI" in the accent as the logo has it.
    let size = 34.0 * u;
    let parts = [("The Sweet Taste of ", p.fg), ("VI", p.accent), ("ctory", p.fg)];
    let motto: Vec<_> = parts.iter().map(|(t, c)| (sprite::text(t, size, Weight::Semibold), *c)).collect();
    let motto_w = motto.iter().map(|(t, _)| t.advance).sum::<usize>() + motto.last().map_or(0, |(t, _)| t.w - t.advance);
    let motto_h = motto.iter().map(|(t, _)| t.h).max().unwrap_or(0);
    let lower = [(stroked(false, 21.0 * u), p.fg), (stroked(true, 21.0 * u), p.accent)];
    let (lower_w, lower_h) = (lower[0].0.w, lower[0].0.h);
    let halo = (3.0 * u).round().max(2.0) as usize;
    let gap = (6.0 * u).round() as usize;
    let w = brand.w.max(motto_w + 2 * halo).max(lower_w + 2 * halo) + 2;
    let h = brand.h + gap + motto_h + gap + lower_h + 2 * halo;
    let mut paint = Paint::new(w, h);
    paint.image(&brand_rgba, brand.w, brand.h, ((w - brand.w) / 2) as isize, 0);
    let y = (brand.h + gap + halo) as isize;
    let mut pieces = Vec::new();
    let mut x = ((w - motto_w) / 2) as isize;
    for (t, colour) in &motto {
        pieces.push((t, x, y, *colour));
        x += t.advance as isize;
    }
    let (x, y) = (((w - lower_w) / 2) as isize, y + (motto_h + gap) as isize);
    pieces.extend(lower.iter().map(|(t, colour)| (t, x, y, *colour)));
    // Every halo first, so that none darkens the lettering beside it.
    let shade = mix(p.bg, [0, 0, 0], 0.7);
    for &(t, x, y, _) in &pieces {
        paint.halo(t, x, y, halo, shade, 0.85);
    }
    for &(t, x, y, colour) in &pieces {
        paint.text(t, x, y, colour);
    }
    paint.picture()
}

/// The lower line's strokes with the accent, or those without, their
/// capitals about 0.7 `px` high: how much of each pixel the round pen covers.
fn stroked(accent: bool, px: f32) -> Coverage {
    let k = px / 1000.0;
    let (w, h) = ((f32::from(strokes::SIZE.0) * k).ceil() as usize, (f32::from(strokes::SIZE.1) * k).ceil() as usize);
    let r = strokes::PEN * k / 2.0;
    let mut a = vec![0u8; w * h];
    for (_, points) in strokes::STROKES.iter().filter(|(hot, _)| *hot == accent) {
        for s in points.windows(2) {
            let [(x0, y0), (x1, y1)] = [s[0], s[1]].map(|(x, y)| (f32::from(x) * k, f32::from(y) * k));
            let (dx, dy) = (x1 - x0, y1 - y0);
            let along = (dx * dx + dy * dy).max(1e-6);
            let reach = r + 1.0;
            let cols = (x0.min(x1) - reach).max(0.0) as usize..((x0.max(x1) + reach).ceil() as usize).min(w);
            for y in (y0.min(y1) - reach).max(0.0) as usize..((y0.max(y1) + reach).ceil() as usize).min(h) {
                for x in cols.clone() {
                    let (px, py) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
                    let t = ((px * dx + py * dy) / along).clamp(0.0, 1.0);
                    let away = (px - t * dx).hypot(py - t * dy);
                    let cover = ((r + 0.5 - away).clamp(0.0, 1.0) * 255.0) as u8;
                    let at = &mut a[y * w + x];
                    *at = (*at).max(cover);
                }
            }
        }
    }
    Coverage { w, h, a, ascent: (860.0 * k) as usize, advance: w }
}

/// Gives the window `hwnd` the VIbe V as its icon, big and small, from
/// a thread of its own (posted, so the window's thread is never waited
/// on). The icons live as long as the process.
#[cfg(windows)]
pub(crate) fn set_window_icon(hwnd: usize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, GetSystemMetrics, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, PostMessageW, SM_CXICON,
        SM_CXSMICON, WM_SETICON,
    };
    static SET: AtomicBool = AtomicBool::new(false);
    if hwnd == 0 || SET.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new().name("VIbe-icon".into()).spawn(move || {
        // SAFETY: plain metric queries.
        let sizes = unsafe { [(ICON_BIG, GetSystemMetrics(SM_CXICON)), (ICON_SMALL, GetSystemMetrics(SM_CXSMICON))] };
        for (kind, n) in sizes {
            let n = if n > 0 { n as usize } else if kind == ICON_BIG { 32 } else { 16 };
            let bits = icon_image(n);
            // SAFETY: an icon image of `bits.len()` bytes in the format
            // icon resources hold; the window is ours (posting to a window
            // that has gone is harmless).
            unsafe {
                let icon = CreateIconFromResourceEx(bits.as_ptr(), bits.len() as u32, 1, 0x0003_0000, n as i32, n as i32, LR_DEFAULTCOLOR);
                if !icon.is_null() {
                    PostMessageW(hwnd as _, WM_SETICON, kind as usize, icon as isize);
                }
            }
        }
    });
    if let Err(error) = spawned {
        tracing::debug!(%error, "window icon: no thread to draw it");
    }
}

#[cfg(not(windows))]
pub(crate) fn set_window_icon(_hwnd: usize) {}

/// The logo `n` pixels square as an icon resource holds a picture (as the
/// launcher's `build.rs` writes its icon file): a bitmap header of twice
/// the height (the colour rows and the mask), BGRA rows from the bottom
/// up, and the 1-bit mask, all clear (the alpha decides).
fn icon_image(n: usize) -> Vec<u8> {
    let rgba = art::logo(n).rgba8();
    let mask_row = n.div_ceil(32) * 4;
    let mut out = Vec::with_capacity(40 + n * n * 4 + mask_row * n);
    out.extend(40u32.to_le_bytes());
    out.extend((n as i32).to_le_bytes());
    out.extend((2 * n as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(((n * n * 4 + mask_row * n) as u32).to_le_bytes());
    out.extend([0u8; 16]);
    for y in (0..n).rev() {
        for x in 0..n {
            let p = &rgba[(y * n + x) * 4..(y * n + x) * 4 + 4];
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    out.extend(std::iter::repeat_n(0u8, mask_row * n));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_mark_fits_its_picture_at_every_size() {
        for height in [540, 1080, 2160] {
            let picture = super::draw(height);
            let (w, h) = (picture.width as usize, picture.height as usize);
            assert_eq!(picture.alpha.len(), w * h);
            // Lettering in both colours, and none of it cut off at the edges.
            for accent in [false, true] {
                let line = super::stroked(accent, 21.0 * height as f32 / 1080.0);
                assert!(line.a.iter().any(|&a| a > 200));
                assert!(line.a[..line.w].iter().chain(&line.a[line.a.len() - line.w..]).all(|&a| a == 0));
                assert!(line.a.chunks(line.w).all(|row| row[0] == 0 && row[line.w - 1] == 0));
            }
        }
    }

    #[test]
    fn icon_images_have_their_header_colour_rows_and_mask() {
        let bits = super::icon_image(16);
        assert_eq!(bits.len(), 40 + 16 * 16 * 4 + 4 * 16);
        assert_eq!(i32::from_le_bytes(bits[8..12].try_into().unwrap()), 32);
    }
}
