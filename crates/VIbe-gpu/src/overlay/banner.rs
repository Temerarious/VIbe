//! The pipelines' progress while they are being made (`crate::pipeline`):
//! a slim rounded card at the bottom middle of the picture, with the share
//! done, the count and a bar, drawn with real type ([`super::sprite`]).

use std::sync::Arc;

use super::sprite::{self, Paint, Weight};
use super::{Picture, blend, palette};

/// Shows the progress card from the next present on, in place of the one
/// shown: `title`, what is being done (`crate::pipeline`'s activity, such
/// as "Loading shaders from cache..."), and `detail` under it; with `meter`,
/// the share of `made` of `of` pipelines and a bar. `note`: why fewer
/// workers make them now (low memory), said after the count.
pub(crate) fn show(title: &'static str, detail: Option<&'static str>, meter: bool, made: u64, of: u64, note: Option<String>) {
    let card = Card { title, detail, meter, made, of, note };
    super::show_drawn(super::Place::Bottom, Arc::new(move |_, height| Some(draw(&card, height))));
}

/// What the progress card says.
pub(super) struct Card {
    pub(super) title: &'static str,
    pub(super) detail: Option<&'static str>,
    pub(super) meter: bool,
    pub(super) made: u64,
    pub(super) of: u64,
    pub(super) note: Option<String>,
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
pub(super) fn draw(card: &Card, height: u32) -> Picture {
    let Card { title, detail, meter, made, of, ref note } = *card;
    let p = palette();
    let u = (height as f32 / 1080.0).clamp(0.6, 3.0);
    let px = |v: f32| (v * u).round();
    let (w, h) = (px(440.0), px(76.0));
    let mut paint = Paint::new(w as usize, h as usize);
    let top = blend(p.bg_elevated, p.surface, 0.35);
    paint.round_rect([0.0, 0.0, w, h], px(14.0), 0.97, |y| blend(top, p.bg, y as f32 / h));
    paint.round_outline([0.0, 0.0, w, h], px(14.0), px(1.0).max(1.0), 0.9, p.border_strong);

    let pct = if of == 0 { 100 } else { (u128::from(made.min(of)) * 100 / u128::from(of)) as u32 };
    let pad = px(18.0);
    // The activity's own words, without their trailing dots on the card.
    let title = sprite::text(title.trim_end_matches("..."), 15.0 * u, Weight::Semibold);
    let line1 = px(14.0) as isize;
    paint.text(&title, pad as isize - 2, line1, p.fg);
    if meter {
        let share = sprite::text(&format!("{pct}%"), 15.0 * u, Weight::Bold);
        paint.text(&share, (w - pad) as isize - share.w as isize + 2, line1, p.accent);
    }
    // Under it: the count, what else is being done, and why fewer workers.
    let count = meter.then(|| format!("{} of {} pipelines", grouped(made.min(of)), grouped(of)));
    let parts: Vec<&str> = [count.as_deref(), detail.map(|d| d.trim_end_matches("...")), note.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    if !parts.is_empty() {
        let line2 = sprite::text(&parts.join(" \u{00b7} "), 12.5 * u, Weight::Regular);
        paint.text(&line2, pad as isize - 2, line1 + title.h as isize - 1, p.fg_muted);
    }
    if !meter {
        return paint.picture(backing());
    }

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

#[cfg(test)]
mod tests {
    use super::{Card, draw, grouped};

    fn card(meter: bool, made: u64, of: u64) -> Card {
        Card { title: "Loading shaders from cache...", detail: Some("Compiling missing shaders..."), meter, made, of, note: None }
    }

    #[test]
    fn the_card_keeps_its_size_with_or_without_the_meter_and_for_extreme_counts() {
        let size = |c: &Card| {
            let p = draw(c, 1080);
            (p.width, p.height)
        };
        let normal = size(&card(true, 123_456, 654_321));
        assert_eq!(size(&card(true, u64::MAX, u64::MAX)), normal);
        assert_eq!(size(&card(false, 0, 0)), normal);
        let low = Card { note: Some("Low available RAM - up to 1 worker".into()), ..card(true, 17, 42) };
        assert_eq!(size(&low), normal);
        assert_eq!(grouped(123_456), "123,456");
    }
}
