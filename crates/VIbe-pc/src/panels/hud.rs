//! The compact F9 counter, the first of F9's sizes, as VIbe has it:
//! a small rounded card in the top left corner with the figures the
//! launcher shows while the game runs, in the same colours as its graph:
//! the frame rate and frame time, CPU, GPU, RAM, VRAM, the slowest
//! hundredth of the last minute's frames, and how long the game has run.

use VIbe_overlay::{Picture, Theme};

use super::sprite::{self, Paint, Rgb, Weight};

/// The launcher's graph colours (`launcher/src/vibe.css`, `--perf-*`).
const FPS: Rgb = [0xe8, 0x39, 0x4a];
const CPU: Rgb = [0x4f, 0x8c, 0xff];
const GPU: Rgb = [0x3c, 0xcf, 0x7a];
const RAM: Rgb = [0xf2, 0xb3, 0x3d];
const VRAM: Rgb = [0xb7, 0x7d, 0xff];

/// What the counter shows; `None` for a figure not known yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Figures {
    pub(crate) fps: Option<f32>,
    pub(crate) frame_ms: Option<f32>,
    /// The rate frame generation presents at, while it runs.
    pub(crate) shown_fps: Option<f32>,
    pub(crate) low_fps: Option<f32>,
    pub(crate) usage: Option<Usage>,
    pub(crate) session_s: Option<u64>,
}

/// What the PC does: the processor with the game and with everything, the
/// card (percent), and both memories.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Usage {
    pub(crate) cpu: Option<[f32; 2]>,
    pub(crate) gpu: Option<f32>,
    pub(crate) ram_gb: Option<[f32; 2]>,
    pub(crate) vram_gb: Option<[f32; 2]>,
}

/// What the card is drawn for: the picture's height, the size asked for and
/// how much it covers (percent).
#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawFor {
    pub(crate) height: u32,
    pub(crate) percent: f32,
    pub(crate) opacity: u32,
}

/// The card for an output (its size follows the output's height and the
/// F9 size asked for, 75 to 200; its fill lets the game through as F10's
/// Overlay Opacity asks).
pub(crate) fn draw(f: &Figures, t: &Theme, at: DrawFor) -> Picture {
    let u = (at.height as f32 / 1080.0).clamp(0.6, 3.0) * at.percent / 100.0;
    let fill = 0.94 * at.opacity as f32 / 100.0;
    let px = |v: f32| (v * u).round();
    let mut rows: Vec<(Rgb, &str, String)> = Vec::new();
    let pct = |v: f32| format!("{v:.0}%");
    if let Some(u) = &f.usage {
        rows.extend(u.cpu.map(|[own, pc]| (CPU, "CPU", format!("{}  PC {}", pct(own), pct(pc)))));
        rows.extend(u.gpu.map(|busy| (GPU, "GPU", pct(busy))));
        rows.extend(u.ram_gb.map(|[has, all]| (RAM, "RAM", format!("{has:.1} / {all:.0} GB"))));
        rows.extend(u.vram_gb.map(|[has, may]| (VRAM, "VRAM", format!("{has:.1} / {may:.1} GB"))));
    }
    let dim = t.muted.mix(t.bg, 0.25).0;
    rows.push((dim, "1% low", f.low_fps.map_or("-".into(), |v| format!("{v:.0} FPS"))));
    if let Some(s) = f.session_s {
        rows.push((dim, "Running", format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)));
    }

    let (w, row_h, pad) = (px(206.0), px(19.0), px(12.0));
    let head_h = px(36.0);
    let h = pad + head_h + px(4.0) + rows.len() as f32 * row_h + pad - px(4.0);
    let mut paint = Paint::new(w as usize, h as usize);
    paint.round_rect([0.0, 0.0, w, h], px(12.0), fill, |_| t.bg.0);
    paint.round_outline([0.0, 0.0, w, h], px(12.0), px(1.0).max(1.0), 0.8, t.line_strong.0);

    // The frame rate, large, with its unit, and the frame time at the right.
    let rate = f.fps.map_or("-".into(), |v| format!("{v:.0}"));
    let big = sprite::text(&rate, 26.0 * u, Weight::Bold);
    let unit = sprite::text("FPS", 11.0 * u, Weight::Semibold);
    let x = pad as isize - 2;
    let y = pad as isize - px(4.0) as isize;
    paint.text(&big, x, y, t.fg.0);
    let base = y + big.ascent as isize;
    let after = x + big.advance as isize + px(5.0) as isize;
    paint.text(&unit, after, base - unit.ascent as isize, FPS);
    if let Some(shown) = f.shown_fps {
        let fg = sprite::text(&format!("FG {shown:.0}"), 11.0 * u, Weight::Semibold);
        paint.text(&fg, after + unit.advance as isize + px(6.0) as isize, base - fg.ascent as isize, t.ok.0);
    }
    if let Some(ms) = f.frame_ms {
        let time = sprite::text(&format!("{ms:.1} ms"), 13.0 * u, Weight::Semibold);
        paint.text(&time, (w - pad) as isize - time.w as isize + 2, base - time.ascent as isize, t.muted.0);
    }
    // A hairline under the head.
    let rule = pad + head_h;
    paint.round_rect([pad, rule, w - 2.0 * pad, px(1.0).max(1.0)], 0.0, 0.7, |_| t.line.0);

    // The rows: a colour tick, the label, the value at the right.
    let mut y = rule + px(5.0);
    for (colour, label, value) in &rows {
        let l = sprite::text(label, 11.5 * u, Weight::Semibold);
        let v = sprite::text(value, 11.5 * u, Weight::Semibold);
        let mid = y + row_h / 2.0;
        paint.round_rect([pad, mid - px(1.5), px(8.0), px(3.0).max(2.0)], px(1.5), 1.0, |_| *colour);
        let text_y = (mid - l.h as f32 / 2.0).round() as isize;
        paint.text(&l, (pad + px(14.0)) as isize - 2, text_y, t.muted.0);
        paint.text(&v, (w - pad) as isize - v.w as isize + 2, text_y, t.fg.0);
        y += row_h;
    }
    paint.picture()
}
