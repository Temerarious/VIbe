//! The pipelines' progress while they are being made (`crate::pipeline`):
//! a slim rounded card at the bottom middle of the picture, with the share
//! done, the count and a bar, drawn with real type ([`super::sprite`]).

use std::sync::Arc;

use super::sprite::{self, Paint, Weight};
use super::{Picture, blend, palette};

/// Shows the progress card for `made` of `of` pipelines from the next
/// present on, in place of the one shown. `note`: why fewer workers make
/// them now (low memory), said after the count.
pub(crate) fn show(made: u64, of: u64, note: Option<String>) {
    super::show_drawn(super::Place::Bottom, Arc::new(move |_, height| Some(draw(made, of, note.as_deref(), height))));
}

/// Hides the progress card from the next present on.
pub(crate) fn hide() {
    super::take_away(super::Place::Bottom);
}

/// `n` with a thin space between each three digits.
pub(super) fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The card for an output `height` pixels high (its size follows it, as
/// at 1080 rows).
pub(super) fn draw(made: u64, of: u64, note: Option<&str>, height: u32) -> Picture {
    let p = palette();
    let u = (height as f32 / 1080.0).clamp(0.6, 3.0);
    let px = |v: f32| (v * u).round();
    let (w, h) = (px(440.0), px(76.0));
    let mut paint = Paint::new(w as usize, h as usize);
    let top = blend(p.bg_elevated, p.surface, 0.35);
    paint.round_rect([0.0, 0.0, w, h], px(14.0), 0.97, |y| blend(top, p.bg, y as f32 / h));
    paint.round_outline([0.0, 0.0, w, h], px(14.0), px(1.0).max(1.0), 0.9, p.border_strong);

    let pct = if of == 0 { 100 } else { (made.min(of) * 100 / of) as u32 };
    let pad = px(18.0);
    let title = sprite::text("Compiling shaders", 15.0 * u, Weight::Semibold);
    let share = sprite::text(&format!("{pct}%"), 15.0 * u, Weight::Bold);
    let mut count = format!("{} of {} pipelines", grouped(made.min(of)), grouped(of));
    if let Some(note) = note {
        count.push_str(" \u{00b7} ");
        count.push_str(note);
    }
    let count = sprite::text(&count, 12.5 * u, Weight::Regular);
    let line1 = px(14.0) as isize;
    paint.text(&title, pad as isize - 2, line1, p.fg);
    paint.text(&share, (w - pad) as isize - share.w as isize + 2, line1, p.accent);
    paint.text(&count, pad as isize - 2, line1 + title.h as isize - 1, p.fg_muted);

    // The bar: a dim track, the share done in the accent, brighter on top.
    let (bx, by, bw, bh) = (pad, h - px(16.0), w - 2.0 * pad, px(5.0).max(3.0));
    paint.round_rect([bx, by, bw, bh], bh / 2.0, 1.0, |_| p.surface_hover);
    let done = bw * pct as f32 / 100.0;
    if done > 0.0 {
        let light = blend(p.accent, p.fg, 0.25);
        paint.round_rect([bx, by, done.max(bh), bh], bh / 2.0, 1.0, |y| {
            if (y as f32) < by + bh / 2.0 { light } else { p.accent }
        });
    }
    paint.picture(backing())
}

/// What a partly covered edge pixel is laid over: near black, as a shadow.
pub(super) fn backing() -> [u8; 3] {
    blend(palette().bg, [0, 0, 0], 0.6)
}
