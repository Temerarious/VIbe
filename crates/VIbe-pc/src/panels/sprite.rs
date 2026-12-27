//! Pictures with soft shapes and real type (Windows' own Segoe UI through GDI),
//! for the compact F9 counter ([`super::hud`]). From VIbe's overlay.

use VIbe_overlay::Picture;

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
    Semibold = 600,
    Bold = 700,
}

/// `text` set in Segoe UI `px` pixels to the em; nothing if Windows cannot.
pub(crate) fn text(text: &str, px: f32, weight: Weight) -> Coverage {
    gdi::text(text, px, weight).unwrap_or(Coverage { w: 0, h: 0, a: Vec::new(), ascent: 0, advance: 0 })
}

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

    /// The picture to blend: each pixel's colour premultiplied by its
    /// coverage, and the coverage as alpha.
    pub(crate) fn picture(&self) -> Picture {
        let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
        let pixels = self.rgb.iter().zip(&self.a).map(|(rgb, &a)| rgb.map(|c| byte(c * a))).collect();
        let alpha = self.a.iter().map(|&a| byte(a * 255.0)).collect();
        Picture { width: self.w as u32, height: self.h as u32, pixels, alpha, corner: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_premultiplied_with_their_coverage_as_alpha() {
        let (w, h) = (40, 24);
        let mut paint = Paint::new(w, h);
        paint.round_rect([0.0, 0.0, w as f32, h as f32], 7.0, 0.5, |_| [200, 100, 50]);
        let picture = paint.picture();
        assert_eq!((picture.width, picture.height, picture.pixels.len(), picture.alpha.len()), (40, 24, w * h, w * h));
        // The corners are clear, the middle half covered and premultiplied.
        assert_eq!((picture.alpha[0], picture.pixels[0]), (0, [0, 0, 0]));
        let mid = (h / 2) * w + w / 2;
        assert_eq!((picture.alpha[mid], picture.pixels[mid]), (128, [100, 50, 25]));
    }
}
