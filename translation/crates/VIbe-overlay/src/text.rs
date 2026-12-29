//! Segoe UI, the typeface of VIbe's launcher and of its other in-game
//! pictures: measuring, wrapping and drawing.
//!
//! The faces are read from Windows' fonts folder the first time text is
//! needed, so the repository holds no font files (its asset policy allows text
//! only; docs/asset-policy.md). Where a face is missing (Wine and Proton ship
//! no Segoe UI) the nearest of Tahoma and Arial stands in, and failing those
//! any face that loaded. With none at all, text takes no room and draws nothing.

use crate::canvas::Canvas;
use crate::geometry::Point;
use crate::theme::Rgb;
use ab_glyph::{Font, FontRef, GlyphId, point};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::LazyLock;

/// The faces of Segoe UI the overlays use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    /// Regular: running text.
    Regular,
    /// Semibold: values.
    SemiBold,
    /// Bold: group titles.
    Bold,
    /// Bold: headings.
    Heading,
    /// Bold italic: tabs and units.
    ItalicBold,
    /// Black italic: the mark and the large figures.
    ItalicBlack,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub face: Face,
    /// The em size, in design units.
    pub size: f32,
}

impl TextStyle {
    pub const fn new(face: Face, size: f32) -> Self {
        Self { face, size }
    }
}

/// One loaded face and the measures text is laid out by.
struct Loaded {
    font: FontRef<'static>,
    /// Font units per em.
    em: f32,
    /// The height of capitals, in ems.
    cap: f32,
    /// The widest digit's advance, in font units: every digit takes this
    /// much room (Segoe UI Semibold and Black Italic have proportional ones).
    figure: f32,
}

impl Loaded {
    fn new(bytes: &'static [u8]) -> Option<Self> {
        let font = FontRef::try_from_slice(bytes).ok()?;
        let em = font.units_per_em().filter(|em| *em > 0.0)?;
        // The top of H (outline bounds are in font units, y up).
        let cap = font.outline(font.glyph_id('H')).map_or(0.7 * em, |o| o.bounds.min.y) / em;
        let figure = ('0'..='9').map(|c| font.h_advance_unscaled(font.glyph_id(c))).fold(0.0, f32::max);
        Some(Self { font, em, cap, figure })
    }
}

impl Face {
    const ALL: [Face; 6] = [Face::Regular, Face::SemiBold, Face::Bold, Face::Heading, Face::ItalicBold, Face::ItalicBlack];

    /// The files to try in Windows' fonts folder, best first.
    fn files(self) -> &'static [&'static str] {
        match self {
            Face::Regular => &["segoeui.ttf", "tahoma.ttf", "arial.ttf"],
            Face::SemiBold => &["seguisb.ttf", "segoeuib.ttf", "tahomabd.ttf", "arialbd.ttf"],
            Face::Bold | Face::Heading => &["segoeuib.ttf", "tahomabd.ttf", "arialbd.ttf"],
            Face::ItalicBold => &["segoeuiz.ttf", "arialbi.ttf", "tahomabd.ttf"],
            Face::ItalicBlack => &["seguibli.ttf", "segoeuiz.ttf", "arialbi.ttf", "tahomabd.ttf"],
        }
    }

    fn loaded(self) -> Option<&'static Loaded> {
        static FACES: LazyLock<[Option<&'static Loaded>; 6]> = LazyLock::new(|| {
            let folder = std::env::var_os("SystemRoot")
                .or_else(|| std::env::var_os("WINDIR"))
                .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
                .join("Fonts");
            // Each file is read once and kept for the life of the process.
            let mut files: HashMap<&str, Option<&'static Loaded>> = HashMap::new();
            let mut load = |name: &'static str| {
                *files.entry(name).or_insert_with(|| {
                    let bytes = std::fs::read(folder.join(name)).ok()?;
                    let loaded = Loaded::new(Box::leak(bytes.into_boxed_slice()))?;
                    Some(&*Box::leak(Box::new(loaded)))
                })
            };
            let faces = Face::ALL.map(|face| face.files().iter().find_map(|name| load(name)));
            let any = faces.iter().flatten().next().copied();
            faces.map(|face| face.or(any))
        });
        FACES[self as usize]
    }

    #[cfg(test)]
    fn font(self) -> Option<&'static FontRef<'static>> {
        self.loaded().map(|loaded| &loaded.font)
    }

    /// Font units per em; any value where no face loaded, as text then has
    /// no advances.
    fn em(self) -> f32 {
        self.loaded().map_or(1000.0, |loaded| loaded.em)
    }

    /// The height of capitals, in ems.
    fn cap(self) -> f32 {
        self.loaded().map_or(0.7, |loaded| loaded.cap)
    }
}

enum Mark {
    Glyph(GlyphId),
    Arrow { left: bool },
    Nothing,
}

// Accumulate advances in font units. Rounding to output pixels only happens
// at paint time, so changing the output scale cannot change a line break.
#[derive(Clone, Copy)]
struct Pen {
    face: Option<&'static Loaded>,
    em: f32,
    unit: f32,
    tracking: f32,
    /// The last glyph, and whether it was a digit.
    previous: Option<(GlyphId, bool)>,
    advance: f32,
}

impl Pen {
    fn new(style: TextStyle) -> Self {
        let em = style.face.em();
        Self {
            face: style.face.loaded(),
            em,
            unit: style.size.max(0.0) / em,
            tracking: if style.face == Face::ItalicBlack { -0.01 * em } else { 0.0 },
            previous: None,
            advance: 0.0,
        }
    }

    fn width(&self) -> f32 {
        self.advance * self.unit
    }

    fn push(&mut self, c: char) -> (Mark, f32) {
        let Some(face) = self.face else {
            return (Mark::Nothing, 0.0);
        };
        let font = &face.font;
        // A face without ← and → (Tahoma, Arial) gets drawn ones.
        if matches!(c, '←' | '→') && font.glyph_id(c).0 == 0 {
            let x = self.width();
            self.previous = None;
            self.advance += self.em;
            return (Mark::Arrow { left: c == '←' }, x);
        }
        let mut id = font.glyph_id(c);
        if id.0 == 0 {
            id = font.glyph_id('?');
        }
        let digit = c.is_ascii_digit();
        if let Some((previous, after_digit)) = self.previous.replace((id, digit)) {
            // Figures never kern, so a changing number does not shift.
            if !(digit || after_digit) {
                self.advance += font.kern_unscaled(previous, id);
            }
            self.advance += self.tracking;
        }
        // A digit is centred in the widest digit's room.
        let own = font.h_advance_unscaled(id);
        let room = if digit { face.figure } else { own };
        let x = (self.advance + (room - own) / 2.0) * self.unit;
        self.advance += room;
        (Mark::Glyph(id), x)
    }
}

/// The width `text` takes, in design units. Digits are all equally wide,
/// so a changing figure does not move what stands beside it.
pub fn measure(text: &str, style: TextStyle) -> f32 {
    let mut pen = Pen::new(style);
    for c in text.chars() {
        pen.push(c);
    }
    pen.width()
}

/// `text` in lines no wider than `width`, broken at spaces. At most
/// `most` lines; the last ends in an ellipsis when text is left over.
pub fn wrap(text: &str, style: TextStyle, width: f32, most: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() && lines.len() < most && width > 0.0 {
        if lines.len() + 1 == most {
            let line = fit(rest, style, width);
            if !line.is_empty() {
                lines.push(line);
            }
            break;
        }

        let mut pen = Pen::new(style);
        let mut end = rest.len();
        let mut space = None;
        for (i, c) in rest.char_indices() {
            if c.is_whitespace() {
                space = Some(i);
            }
            pen.push(c);
            if pen.width() > width {
                // A single long word can span lines. Never split a UTF-8 character.
                end = space.unwrap_or(i);
                break;
            }
        }
        if end == 0 {
            if measure("…", style) <= width {
                lines.push("…".to_owned());
            }
            break;
        }
        lines.push(rest[..end].trim_end().to_owned());
        rest = rest[end..].trim_start();
    }
    lines
}

/// `text`, cut with an ellipsis to fit `width`.
pub fn fit(text: &str, style: TextStyle, width: f32) -> String {
    if measure(text, style) <= width {
        return text.to_owned();
    }
    let mut pen = Pen::new(style);
    let mut cut = None;
    for (i, c) in text.char_indices() {
        let mut ending = pen;
        ending.push('…');
        if ending.width() > width {
            break;
        }
        cut = Some(i);
        pen.push(c);
    }
    cut.map(|end| format!("{}…", text[..end].trim_end())).unwrap_or_default()
}

/// The baseline that centres capitals and digits of `style` on `middle`.
pub fn baseline(middle: f32, style: TextStyle) -> f32 {
    middle + style.size * (style.face.cap() * 0.5)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    face: Face,
    size_bits: u32,
    glyph: GlyphId,
    quarter: u8,
}

#[derive(Default)]
struct Mask {
    left: i32,
    top: i32,
    width: usize,
    coverage: Vec<u8>,
}

impl Mask {
    fn rasterize(key: Key) -> Self {
        let Some(font) = key.face.loaded().map(|loaded| &loaded.font) else {
            return Self::default();
        };
        // ab_glyph's scale is ascent minus descent, not the em size.
        let scale = f32::from_bits(key.size_bits) * font.height_unscaled() / key.face.em();
        let glyph = key.glyph.with_scale_and_position(scale, point(f32::from(key.quarter) * 0.25, 0.0));
        let Some(outline) = font.outline_glyph(glyph) else {
            return Self::default(); // Spaces.
        };
        let bounds = outline.px_bounds();
        let width = bounds.width() as usize;
        let mut coverage = vec![0; width * bounds.height() as usize];
        outline.draw(|x, y, alpha| {
            coverage[y as usize * width + x as usize] = (alpha * 255.0).round() as u8;
        });
        Self { left: bounds.min.x as i32, top: bounds.min.y as i32, width, coverage }
    }

    fn paint(&self, canvas: &mut Canvas, x: i32, y: i32, colour: Rgb) {
        if self.width == 0 {
            return;
        }
        if canvas.translucent() {
            for (dy, row) in self.coverage.chunks_exact(self.width).enumerate() {
                let row_y = y.saturating_add(self.top + dy as i32);
                for (dx, &alpha) in row.iter().enumerate() {
                    if alpha != 0 {
                        canvas.back_glyph(x + self.left + dx as i32, row_y, alpha);
                    }
                }
            }
        }
        for (dy, row) in self.coverage.chunks_exact(self.width).enumerate() {
            let row_y = y.saturating_add(self.top + dy as i32);
            for (dx, &alpha) in row.iter().enumerate() {
                if alpha != 0 {
                    canvas.blend(x + self.left + dx as i32, row_y, colour, f32::from(alpha) / 255.0);
                }
            }
        }
    }
}

// The drawing worker reuses masks across panels and colours. Bound both
// memory at high resolutions and the number of tiny masks after resizes.
#[derive(Default)]
struct Cache {
    masks: HashMap<Key, Mask>,
    order: VecDeque<Key>,
    bytes: usize,
}

impl Cache {
    fn paint(&mut self, key: Key, canvas: &mut Canvas, x: i32, y: i32, colour: Rgb) {
        if let Some(mask) = self.masks.get(&key) {
            mask.paint(canvas, x, y, colour);
            return;
        }
        let mask = Mask::rasterize(key);
        mask.paint(canvas, x, y, colour);
        while self.order.len() >= 4096 || self.bytes + mask.coverage.len() > 4 * 1024 * 1024 {
            let Some(old) = self.order.pop_front() else { return };
            self.bytes -= self.masks.remove(&old).unwrap().coverage.len();
        }
        self.bytes += mask.coverage.len();
        self.order.push_back(key);
        self.masks.insert(key, mask);
    }
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

// Drawn ← and → for faces that have only ↑ and ↓: a shaft and a flared tip.
fn arrow(canvas: &mut Canvas, at: Point, size: f32, cap: f32, left: bool, colour: Rgb) {
    let shape = [(0.04, -0.04), (0.77, -0.04), (0.71, -0.18), (0.76, -0.18),
                 (0.96, 0.0), (0.76, 0.18), (0.71, 0.18), (0.77, 0.04), (0.04, 0.04)];
    let points = shape.map(|(x, y)| {
        let x = if left { 1.0 - x } else { x };
        Point::new(at.x + x * size, at.y + (y - cap * 0.5) * size)
    });
    canvas.polygon(&points, colour);
}

/// Draws `text` with its baseline's left end at `at`; its width.
pub(crate) fn draw(canvas: &mut Canvas, at: Point, text: &str, style: TextStyle, colour: Rgb) -> f32 {
    let scale = canvas.scale();
    let pixels = style.size * scale;
    // Reject invalid sizes before allocating raster buffers.
    if !(pixels > 0.0 && pixels <= 1024.0 && at.x.is_finite() && at.y.is_finite()) {
        return measure(text, style);
    }
    let y = (at.y * scale).round() as i32;
    let mut pen = Pen::new(style);
    CACHE.with_borrow_mut(|cache| {
        for c in text.chars() {
            let (mark, offset) = pen.push(c);
            let x = at.x + offset;
            match mark {
                Mark::Glyph(glyph) => {
                    let quarters = (x * scale * 4.0).round() as i32;
                    let key = Key {
                        face: style.face,
                        size_bits: pixels.to_bits(),
                        glyph,
                        quarter: quarters.rem_euclid(4) as u8,
                    };
                    cache.paint(key, canvas, quarters.div_euclid(4), y, colour);
                }
                Mark::Arrow { left } => {
                    arrow(canvas, Point::new(x, at.y), style.size, style.face.cap(), left, colour);
                }
                Mark::Nothing => {}
            }
        }
    });
    pen.width()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Size;
    use Face::*;

    const FACES: [Face; 6] = [Regular, SemiBold, Bold, Heading, ItalicBold, ItalicBlack];
    const BODY: TextStyle = TextStyle::new(Regular, 14.5);
    const WHITE: Rgb = Rgb([255; 3]);

    #[test]
    fn numbers_stay_put_and_letters_kern() {
        for face in FACES {
            let style = TextStyle::new(face, 15.5);
            for digit in 0..=9 {
                assert_eq!(measure(&format!("1{digit}.7 ms"), style), measure("10.7 ms", style));
            }
            assert!(measure("To", style) < measure("T", style) + measure("o", style));
            for c in "×°…’“”–↑↓".chars() {
                assert_ne!(face.font().unwrap().glyph_id(c).0, 0);
            }
        }
    }

    #[test]
    fn draw_keeps_design_advances_at_every_scale() {
        let sample = "AV 61 FPS ↑↓←→ 1280×720 65° café…";
        for scale in [0.82, 1.0, 1.375, 3.0] {
            let mut canvas = Canvas::new(Size::new(320.0, 64.0), scale, Rgb::default());
            for face in FACES {
                for size in [0.25, 13.5, 50.0, 128.0] {
                    let style = TextStyle::new(face, size);
                    let at = Point::new(-0.25, baseline(24.0, style));
                    assert_eq!(canvas.text(at, sample, style, WHITE), measure(sample, style));
                }
            }
        }
    }

    #[test]
    fn capitals_and_digits_centre_on_the_requested_row() {
        for face in FACES {
            let style = TextStyle::new(face, 32.0);
            let mut canvas = Canvas::new(Size::new(80.0, 48.0), 1.0, Rgb::default());
            canvas.text(Point::new(5.0, baseline(24.0, style)), "H0", style, WHITE);
            let picture = canvas.finish(0.0);
            let mut ink = picture.pixels.chunks_exact(80).enumerate()
                .filter(|(_, row)| row.iter().any(|p| p[0] > 127));
            let top = ink.next().unwrap().0;
            let bottom = ink.next_back().unwrap().0 + 1;
            assert!((top + bottom).abs_diff(48) <= 2);
        }
    }

    #[test]
    fn wrap_and_fit_respect_both_limits() {
        let width = measure("GPU in use", BODY);
        assert_eq!(wrap("GPU in use now", BODY, width, 2), ["GPU in use", "now"]);
        let lines = wrap("GPU in use with frame generation enabled", BODY, width, 2);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('…'));
        assert!(lines.iter().all(|line| measure(line, BODY) <= width));
        let word = "résolution×résolution";
        let lines = wrap(word, BODY, width, 10);
        assert_eq!(lines.concat(), word);
        assert!(lines.iter().all(|line| measure(line, BODY) <= width));
        assert_eq!(fit("café now", BODY, measure("café…", BODY)), "café…");
        assert_eq!(fit(word, BODY, measure("…", BODY)), "…");
        assert_eq!(fit("GPU", BODY, 0.5), "");
        assert!(wrap("GPU", BODY, width, 0).is_empty());
    }

    #[test]
    fn empty_text_and_visible_fallbacks() {
        assert_eq!(measure("", BODY), 0.0);
        assert!(fit("", BODY, 20.0).is_empty());
        assert!(wrap("", BODY, 20.0, 1).is_empty());
        let render = |text| {
            let mut canvas = Canvas::new(Size::new(30.0, 30.0), 1.0, Rgb::default());
            canvas.text(Point::new(5.0, 20.0), text, BODY, WHITE);
            canvas.finish(0.0).pixels
        };
        assert_eq!(render("🐈"), render("?"));
        assert_ne!(render("🐈"), render(""));
        assert_ne!(render("←"), render("→"));
        assert_ne!(render("→"), render("?"));
    }
}
