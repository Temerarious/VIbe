//! Drawn overlays: pictures with soft shapes and real type (Windows' own
//! Segoe UI through GDI), for the pipelines' banner, the compact F9
//! counter and the start-up mark, where the panels of `super` are grids
//! of the layer's own bitmap font.
//!
//! The overlay copies its pictures into the back buffer
//! (`CopyTextureRegion`), which cannot blend, so a drawn picture is opaque
//! where it is kept and not copied at all elsewhere: [`Paint::picture`]
//! keeps each pixel at least half covered, its colour laid over a dark
//! backing by its coverage, and [`boxes`] cuts the kept pixels into the
//! fewest rectangles to copy. Rounded corners and lettering without a
//! panel behind it are made that way; their outer edge is hard, softened
//! by the dark backing.

use super::Picture;

/// How much of each pixel `text` covers, white on nothing: `w` x `h`, rows
/// top to bottom, with `ascent` pixels above the baseline and the next
/// text's place `advance` pixels to the right (drawn at the same top left).
pub(crate) struct Coverage {
    pub(crate) w: usize,
    pub(crate) h: usize,
    pub(crate) a: Vec<u8>,
    pub(crate) ascent: usize,
    pub(crate) advance: usize,
}

/// A font weight, as GDI counts them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Weight {
    Regular = 400,
    Semibold = 600,
    Bold = 700,
}

/// `text` set in Segoe UI `px` pixels to the em, or, where GDI or the
/// font is missing, in the overlay's own glyphs at about that size.
#[cfg_attr(not(windows), allow(unused_variables))]
pub(crate) fn text(text: &str, px: f32, weight: Weight) -> Coverage {
    #[cfg(windows)]
    if let Some(c) = gdi::text(text, px, weight) {
        return c;
    }
    fallback(text, px)
}

/// The overlay's bitmap glyphs (10 x 18 after smoothing), scaled to about
/// `px` to the em.
fn fallback(text: &str, px: f32) -> Coverage {
    const GW: usize = 12;
    const GH: usize = 18;
    let k = (px / 14.0).max(0.5);
    let n = text.chars().count().max(1);
    let (w, h) = (((n * GW) as f32 * k).ceil() as usize, (GH as f32 * k).ceil() as usize);
    let mut a = vec![0u8; w * h];
    for (i, c) in text.chars().enumerate() {
        if c == ' ' {
            continue;
        }
        let glyph = super::font::glyph(c);
        let left = (i * GW) as f32 * k;
        let right = (((i + 1) * GW) as f32 * k).ceil() as usize;
        for y in 0..h {
            for x in left as usize..right.min(w) {
                let gx = (x as f32 - left) / k;
                if gx < 0.0 {
                    continue;
                }
                let (gx, gy) = (gx as usize, (y as f32 / k) as usize);
                if gx < glyph[0].len() && gy < glyph.len() && glyph[gy][gx] {
                    a[y * w + x] = 255;
                }
            }
        }
    }
    Coverage { w, h, a, ascent: (14.0 * k) as usize, advance: ((n * GW) as f32 * k) as usize }
}

#[cfg(windows)]
mod gdi {
    use super::{Coverage, Weight};
    use windows_sys::Win32::Foundation::SIZE;
    use windows_sys::Win32::Graphics::Gdi::*;

    pub(super) fn text(text: &str, px: f32, weight: Weight) -> Option<Coverage> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        if wide.is_empty() {
            return None;
        }
        let face: Vec<u16> = "Segoe UI".encode_utf16().chain([0]).collect();
        // SAFETY: a memory DC and a DIB of our own, released below; every
        // pointer handed over points at a live local.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let font = CreateFontW(
                -(px.round().max(1.0) as i32),
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                u32::from(DEFAULT_CHARSET),
                u32::from(OUT_TT_PRECIS),
                u32::from(CLIP_DEFAULT_PRECIS),
                u32::from(ANTIALIASED_QUALITY),
                (DEFAULT_PITCH | FF_SWISS) as u32,
                face.as_ptr(),
            );
            if font.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old_font = SelectObject(dc, font);
            let mut size = SIZE { cx: 0, cy: 0 };
            let mut metrics: TEXTMETRICW = std::mem::zeroed();
            let measured = GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut size) != 0
                && GetTextMetricsW(dc, &mut metrics) != 0;
            // A pixel either side for the anti-aliasing and any overhang.
            let pad = 2;
            let (w, h) = (size.cx + 2 * pad, metrics.tmHeight + 2 * pad);
            let mut out = None;
            if measured && w > 0 && h > 0 {
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                };
                let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
                let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
                if !bitmap.is_null() && !bits.is_null() {
                    let old_bitmap = SelectObject(dc, bitmap);
                    SetBkMode(dc, TRANSPARENT as _);
                    SetTextColor(dc, 0x00FF_FFFF);
                    TextOutW(dc, pad, pad, wide.as_ptr(), wide.len() as i32);
                    GdiFlush();
                    // White on black: each channel is the coverage.
                    let pixels = std::slice::from_raw_parts(bits.cast::<[u8; 4]>(), (w * h) as usize);
                    let a = pixels.iter().map(|p| p[0].max(p[1]).max(p[2])).collect();
                    out = Some(Coverage {
                        w: w as usize,
                        h: h as usize,
                        a,
                        ascent: (pad + metrics.tmAscent) as usize,
                        advance: size.cx as usize,
                    });
                    SelectObject(dc, old_bitmap);
                }
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
            }
            SelectObject(dc, old_font);
            DeleteObject(font);
            DeleteDC(dc);
            out
        }
    }
}

/// An RGB colour.
pub(crate) type Rgb = [u8; 3];

/// A picture being drawn: straight colour and coverage per pixel.
pub(crate) struct Paint {
    pub(crate) w: usize,
    pub(crate) h: usize,
    rgb: Vec<[f32; 3]>,
    a: Vec<f32>,
}

impl Paint {
    pub(crate) fn new(w: usize, h: usize) -> Self {
        Self { w, h, rgb: vec![[0.0; 3]; w * h], a: vec![0.0; w * h] }
    }

    /// `colour` over pixel `i` at `alpha`.
    fn over(&mut self, i: usize, colour: Rgb, alpha: f32) {
        if alpha <= 0.0 {
            return;
        }
        let under = self.a[i];
        let out = alpha + under * (1.0 - alpha);
        let rgb = &mut self.rgb[i];
        for c in 0..3 {
            rgb[c] = (f32::from(colour[c]) * alpha + rgb[c] * under * (1.0 - alpha)) / out;
        }
        self.a[i] = out;
    }

    /// A rectangle with corners of radius `r`, its edges anti-aliased,
    /// filled with `colour(y)` (y from the top of the picture).
    pub(crate) fn round_rect(&mut self, rect: [f32; 4], r: f32, alpha: f32, colour: impl Fn(usize) -> Rgb) {
        self.round_shape(rect, r, None, alpha, colour);
    }

    /// The outline, `width` wide, of [`Self::round_rect`]'s shape.
    pub(crate) fn round_outline(&mut self, rect: [f32; 4], r: f32, width: f32, alpha: f32, colour: Rgb) {
        self.round_shape(rect, r, Some(width), alpha, |_| colour);
    }

    fn round_shape(&mut self, [x, y, w, h]: [f32; 4], r: f32, ring: Option<f32>, alpha: f32, colour: impl Fn(usize) -> Rgb) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let (cx, cy, hx, hy) = (x + w / 2.0, y + h / 2.0, w / 2.0 - r, h / 2.0 - r);
        let distance = |px: f32, py: f32| {
            let (qx, qy) = ((px - cx).abs() - hx, (py - cy).abs() - hy);
            let outside = qx.max(0.0).hypot(qy.max(0.0));
            outside + qx.max(qy).min(0.0) - r
        };
        let (x0, y0) = (x.floor().max(0.0) as usize, y.floor().max(0.0) as usize);
        let (x1, y1) = (((x + w).ceil() as usize).min(self.w), ((y + h).ceil() as usize).min(self.h));
        for py in y0..y1 {
            let c = colour(py);
            for px in x0..x1 {
                let d = distance(px as f32 + 0.5, py as f32 + 0.5);
                let mut cover = (0.5 - d).clamp(0.0, 1.0);
                if let Some(width) = ring {
                    cover -= (0.5 - (d + width)).clamp(0.0, 1.0);
                }
                self.over(py * self.w + px, c, cover * alpha);
            }
        }
    }

    /// `text` in `colour`, its top left corner at (`x`, `y`).
    pub(crate) fn text(&mut self, text: &Coverage, x: isize, y: isize, colour: Rgb) {
        for ty in 0..text.h {
            let py = y + ty as isize;
            if !(0..self.h as isize).contains(&py) {
                continue;
            }
            for tx in 0..text.w {
                let px = x + tx as isize;
                let a = text.a[ty * text.w + tx];
                if a == 0 || !(0..self.w as isize).contains(&px) {
                    continue;
                }
                self.over(py as usize * self.w + px as usize, colour, f32::from(a) / 255.0);
            }
        }
    }

    /// A dark halo `radius` pixels around `text` (at the same place), so
    /// lettering with nothing behind it reads over any picture.
    pub(crate) fn halo(&mut self, text: &Coverage, x: isize, y: isize, radius: usize, colour: Rgb, alpha: f32) {
        let r = radius as isize;
        for ty in -r..text.h as isize + r {
            let py = y + ty;
            if !(0..self.h as isize).contains(&py) {
                continue;
            }
            for tx in -r..text.w as isize + r {
                let px = x + tx;
                if !(0..self.w as isize).contains(&px) {
                    continue;
                }
                // The strongest coverage within the radius, softened with distance.
                let mut best = 0.0f32;
                for dy in -r..=r {
                    for dx in -r..=r {
                        let (sx, sy) = (tx + dx, ty + dy);
                        if !(0..text.w as isize).contains(&sx) || !(0..text.h as isize).contains(&sy) {
                            continue;
                        }
                        let a = f32::from(text.a[sy as usize * text.w + sx as usize]) / 255.0;
                        let fall = 1.0 - ((dx * dx + dy * dy) as f32).sqrt() / (r as f32 + 1.0);
                        best = best.max(a * fall.max(0.0));
                    }
                }
                if best > 0.0 {
                    self.over(py as usize * self.w + px as usize, colour, (best * 1.6).min(1.0) * alpha);
                }
            }
        }
    }

    /// Straight RGBA rows (`w` x `h`), their top left corner at (`x`, `y`).
    pub(crate) fn image(&mut self, rgba: &[u8], w: usize, h: usize, x: isize, y: isize) {
        for iy in 0..h {
            let py = y + iy as isize;
            if !(0..self.h as isize).contains(&py) {
                continue;
            }
            for ix in 0..w {
                let px = x + ix as isize;
                if !(0..self.w as isize).contains(&px) {
                    continue;
                }
                let p = &rgba[(iy * w + ix) * 4..(iy * w + ix) * 4 + 4];
                self.over(py as usize * self.w + px as usize, [p[0], p[1], p[2]], f32::from(p[3]) / 255.0);
            }
        }
    }

    /// The picture to copy: each pixel at least half covered kept, laid
    /// over `backing` by its coverage; the others left out.
    pub(crate) fn picture(&self, backing: Rgb) -> Picture {
        let mut pixels = Vec::with_capacity(self.w * self.h);
        let mut mask = Vec::with_capacity(self.w * self.h);
        for (rgb, &a) in self.rgb.iter().zip(&self.a) {
            mask.push(a >= 0.5);
            pixels.push(std::array::from_fn(|c| {
                (rgb[c] * a + f32::from(backing[c]) * (1.0 - a)).round().clamp(0.0, 255.0) as u8
            }));
        }
        Picture { width: self.w as u32, height: self.h as u32, pixels, mask: Some(mask) }
    }
}

/// The kept pixels of a `w` x `h` mask as rectangles `[x0, y0, x1, y1)`:
/// each row's runs, a run merged into the one above it where both rows'
/// runs are the same, so a rounded panel is a few rectangles and a mark
/// some hundreds. `None` when every pixel is kept (one copy of the whole).
pub(crate) fn boxes(mask: &[bool], w: usize, h: usize) -> Option<Vec<[u32; 4]>> {
    if mask.iter().all(|&m| m) {
        return None;
    }
    let runs_of = |y: usize| {
        let row = &mask[y * w..(y + 1) * w];
        let mut runs = Vec::new();
        let mut x = 0;
        while x < w {
            if row[x] {
                let start = x;
                while x < w && row[x] {
                    x += 1;
                }
                runs.push((start as u32, x as u32));
            } else {
                x += 1;
            }
        }
        runs
    };
    let mut out: Vec<[u32; 4]> = Vec::new();
    // The rectangles still growing down: their place in `out`, and the
    // runs of the row they last took.
    let mut open: Vec<usize> = Vec::new();
    let mut previous: Vec<(u32, u32)> = Vec::new();
    for y in 0..h {
        let runs = runs_of(y);
        if runs == previous && !runs.is_empty() {
            for &i in &open {
                out[i][3] = y as u32 + 1;
            }
            continue;
        }
        open.clear();
        for &(x0, x1) in &runs {
            open.push(out.len());
            out.push([x0, y as u32, x1, y as u32 + 1]);
        }
        previous = runs;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_cover_exactly_the_kept_pixels() {
        let (w, h) = (40, 24);
        let mut paint = Paint::new(w, h);
        paint.round_rect([0.0, 0.0, w as f32, h as f32], 7.0, 1.0, |_| [10, 20, 30]);
        let picture = paint.picture([0, 0, 0]);
        let mask = picture.mask.as_ref().unwrap();
        let boxes = boxes(mask, w, h).unwrap();
        // A rounded panel: a handful of rectangles, not one per row.
        assert!(boxes.len() < 20, "{}", boxes.len());
        let mut covered = vec![0u8; w * h];
        for [x0, y0, x1, y1] in boxes {
            for y in y0..y1 {
                for x in x0..x1 {
                    covered[y as usize * w + x as usize] += 1;
                }
            }
        }
        for i in 0..w * h {
            assert_eq!(covered[i], u8::from(mask[i]), "pixel {i}");
        }
        // The corners are cut, the middle kept.
        assert!(!mask[0] && mask[(h / 2) * w + w / 2]);
    }

    #[test]
    fn a_full_mask_is_one_copy() {
        assert_eq!(boxes(&[true; 12], 4, 3), None);
    }
}
