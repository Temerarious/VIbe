//! How the game runs, in a corner of the picture, as VIbe's F9 shows it: a small card ([`super::hud`]), or all there is (`VIbe_overlay::perf`).
use std::time::Duration;

use VIbe_overlay::perf::{Cpu, FrameGeneration, Full, Lows, PerfView, Pipelines};
use VIbe_overlay::{Limiter, Picture, Size, Theme, Vram, count};

use super::hud;

/// The numbers. Whatever is not known has no line.
#[derive(Clone, Default, Debug)]
pub(super) struct Figures {
    /// How long a frame took on average in the last second (milliseconds, as all of them here).
    pub(super) frame: Option<f32>,
    /// So many frames the screen gets for one of the engine's, where some are generated between them, and who does that.
    pub(super) shown: Option<(f32, &'static str)>,
    /// ... on average the slowest hundredth of the frames of the last minute, the slowest thousandth, and the longest.
    pub(super) slow: Option<[f32; 3]>,
    /// The frames of the last seconds, one after the other.
    pub(super) last: Vec<f32>,
    /// The size drawn at, and the one it is made to.
    pub(super) sizes: Option<([u32; 2], [u32; 2])>,
    /// How busy the graphics card is (percent), and its memory: what the game has of it, and what it may have.
    pub(super) card: Option<f32>,
    pub(super) card_memory: Option<[u64; 2]>,
    /// How busy the processor is: with the game, with everything.
    pub(super) processor: Option<[f32; 2]>,
    /// Ordinary memory: what the game has, and all of the PC's.
    pub(super) memory: Option<[u64; 2]>,
    /// Pipelines: those there are, and those being made.
    pub(super) made: u64,
    pub(super) waiting: u64,
    /// The most frames a second there may be.
    pub(super) cap: Option<f32>,
    /// How long the game has run.
    pub(super) runs: Duration,
}

/// So much time the graph shows (milliseconds).
const GRAPH: f32 = 12_000.0;
/// From here on the card is what holds the frames back (percent).
const BUSY: f32 = 85.0;
/// So many pipelines at once are what one waits for.
const MANY: u64 = 10;

fn gb(bytes: u64) -> f32 {
    (bytes as f64 / f64::from(1 << 30)) as f32
}

impl Figures {
    /// What the times of the last minute's frames say, the oldest first.
    pub(super) fn of_frames(times: &[f32]) -> Figures {
        // (The frame that goes beyond it still counts: one longer than all of it is all there is to say.)
        let within = |most: f32| {
            let mut gone = 0.0;
            times.iter().rev().take_while(|&&t| {
                let before = gone;
                gone += t;
                before < most
            }).count()
        };
        let back = |n: usize| &times[times.len() - n..];
        let mean = |of: &[f32]| of.iter().sum::<f32>() / of.len() as f32;
        let recent = back(within(1000.0));
        let mut sorted = times.to_vec();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let slowest = |part: usize| mean(&sorted[..sorted.len().div_ceil(part)]);
        Figures {
            frame: (!recent.is_empty()).then(|| mean(recent)),
            slow: (!sorted.is_empty()).then(|| [slowest(100), slowest(1000), sorted[0]]),
            last: back(within(GRAPH)).to_vec(),
            ..Figures::default()
        }
    }

    pub(super) fn rate(&self) -> Option<f32> {
        self.frame.filter(|&ms| ms > 0.0).map(|ms| 1000.0 / ms)
    }

    /// Frames a second on the screen, where some are generated.
    fn on_screen(&self) -> Option<f32> {
        Some(self.rate()? * self.shown?.0)
    }

    /// The small card, for a picture as high as this.
    pub(super) fn small(&self, theme: &Theme, at: hud::DrawFor) -> Picture {
        let figures = hud::Figures {
            fps: self.rate(),
            frame_ms: self.frame,
            shown_fps: self.on_screen(),
            low_fps: self.slow.map(|s| 1000.0 / s[0].max(0.001)),
            usage: Some(hud::Usage {
                cpu: self.processor,
                gpu: self.card,
                ram_gb: self.memory.map(|m| m.map(gb)),
                vram_gb: self.card_memory.map(|m| m.map(gb)),
            }),
            session_s: Some(self.runs.as_secs()),
        };
        hud::draw(&figures, theme, at)
    }

    /// All there is.
    pub(super) fn whole(&self) -> PerfView {
        PerfView {
            version: "VIbe-2.0".into(),
            fps: self.rate(),
            frame_ms: self.frame,
            frames_ms: self.last.clone(),
            frame_generation: self.on_screen().zip(self.shown).map(|(fps, (ratio, by))| FrameGeneration { backend: by.into(), ratio, fps }),
            render: self.sizes,
            lows: self.slow.map(|[one_percent_ms, tenth_percent_ms, longest_ms]| Lows { one_percent_ms, tenth_percent_ms, longest_ms }),
            limiter: self.limiter(),
            full: Some(Box::new(Full {
                gpu_percent: self.card,
                cpu: self.processor.map(|[own, pc]| Cpu { own, pc, busiest_thread: None }),
                ram: self.memory.map_or(0, |m| m[0]),
                ram_total: self.memory.map_or(0, |m| m[1]),
                vram: self.card_memory.map(|[used, budget]| Vram { used, budget, ..Vram::default() }),
                pipelines: Pipelines { ready: self.made, making: self.waiting, queued: 0 },
                ..Full::default()
            })),
        }
    }

    /// What holds the frames back, as far as these numbers tell.
    pub(super) fn limiter(&self) -> Option<Limiter> {
        let says = |headline: String, figure: Option<String>, tip: &str, urgent| Some(Limiter { headline, figure, tip: Some(tip.into()), urgent });
        // (Beyond what Windows gives the game, the card's memory is swapped, and frames stop for it.)
        if let Some([has, may]) = self.card_memory.filter(|[has, may]| *may > 0 && has > may) {
            return says("VRAM is full".into(), Some(format!("{:.1} of {:.1} GB", gb(has), gb(may))), "Lower the texture detail or the upscaling mode", true);
        }
        if self.waiting >= MANY {
            return says("Preparing shaders".into(), Some(format!("{} left", count(self.waiting))), "Stutters should ease when this finishes", false);
        }
        if let Some(cap) = self.cap.filter(|cap| self.rate().is_some_and(|rate| rate >= 0.95 * cap)) {
            return says(format!("Capped at {cap:.0} FPS"), None, "The frame rate limit in F10 sets this", false);
        }
        let busy = self.card.filter(|&busy| busy >= BUSY)?;
        says("GPU is the limit".into(), Some(format!("{busy:.0}% busy")), "Lower the upscaling mode for more frames", false)
    }
}

/// Where a panel as large as this goes (as VIbe has it): its scale, and how far it stays from the edges.
pub(super) fn fits(size: Size, [width, height]: [u32; 2], wanted: f32) -> Option<(f32, u32)> {
    /// The size of its text beside the picture's, and the smallest it is made for letters of eleven texels.
    const OF: f32 = 0.64;
    const LEAST: f32 = 11.0 / 13.5;
    let unit = height as f32 / 720.0;
    let inset = (11.0 * unit).round() as u32;
    let room = [width.checked_sub(2 * inset)? as f32 / size.width, height.checked_sub(2 * inset)? as f32 / size.height];
    let scale = (OF * unit * wanted).max(LEAST).min(room[0]).min(room[1]);
    (scale >= 0.5).then_some((scale, inset))
}

/// The scale of the settings for a picture of this size, in the middle of which they are (as VIbe has them); none: there is no room.
pub(super) fn fits_settings([width, height]: [u32; 2]) -> Option<f32> {
    let size = VIbe_overlay::settings::SIZE;
    let base = (width as f32 / 1600.0).min(height as f32 / 900.0);
    let margin = 2.0 * (12.0 * base).round();
    let scale = base.min((width as f32 - margin) / size.width).min((height as f32 - margin) / size.height);
    (scale > 0.2).then_some(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_second_and_the_slowest_frames_of_a_minute() {
        // A minute of sixty a second, of which three frames are late, then a second of a hundred.
        let mut times = vec![1000.0 / 60.0; 3600];
        (times[7], times[900], times[1800]) = (300.0, 60.0, 90.0);
        times.extend([10.0; 100]);
        let f = Figures::of_frames(&times);
        assert_eq!(f.frame, Some(10.0));
        let [hundredth, thousandth, longest] = f.slow.unwrap();
        // Thirty-seven of 3700, and four.
        let usual = 1000.0 / 60.0;
        assert!((hundredth - (450.0 + 34.0 * usual) / 37.0).abs() < 1e-2, "{hundredth}");
        assert!((thousandth - (450.0 + usual) / 4.0).abs() < 1e-2, "{thousandth}");
        assert_eq!(longest, 300.0);
        // A second of a hundred, and eleven of sixty.
        assert!(f.last.len().abs_diff(100 + 660) <= 1, "{}", f.last.len());
        // One frame longer than a second is the last second's; and before the first there is nothing.
        assert_eq!(Figures::of_frames(&[5.0, 2000.0]).frame, Some(2000.0));
        let none = Figures::of_frames(&[]);
        assert!(none.frame.is_none() && none.slow.is_none() && none.last.is_empty());
    }

    #[test]
    fn generated_frames_are_counted_beside_the_engines() {
        let mut f = Figures::of_frames(&[25.0; 100]);
        assert_eq!((f.on_screen(), f.whole().frame_generation), (None, None));
        f.shown = Some((3.0, "FSR"));
        let all = f.whole();
        assert_eq!((all.fps, all.frame_generation), (Some(40.0), Some(FrameGeneration { backend: "FSR".into(), ratio: 3.0, fps: 120.0 })));
    }

    #[test]
    fn what_holds_the_frames_back_is_said_worst_first() {
        let mut f = Figures::of_frames(&[20.0; 100]);
        let headline = |f: &Figures| f.limiter().map(|l| (l.headline, l.urgent));
        assert_eq!(headline(&f), None);
        f.card = Some(97.4);
        assert_eq!(headline(&f), Some(("GPU is the limit".into(), false)));
        f.cap = Some(50.0);
        assert_eq!(headline(&f), Some(("Capped at 50 FPS".into(), false)));
        f.cap = Some(120.0);
        assert_eq!(headline(&f), Some(("GPU is the limit".into(), false)));
        f.waiting = 12;
        assert_eq!(headline(&f), Some(("Preparing shaders".into(), false)));
        f.card_memory = Some([11 << 30, 10 << 30]);
        assert_eq!(headline(&f), Some(("VRAM is full".into(), true)));
    }

    #[test]
    fn both_are_drawn_with_everything_and_with_nothing() {
        let theme = Theme::EMBER;
        let mut f = Figures::of_frames(&[48.0; 300]);
        let draws = |f: &Figures| {
            let small = f.small(&theme, hud::DrawFor { height: 1440, percent: 100.0, opacity: 80 });
            let all = f.whole();
            let (scale, inset) = fits(all.size(), [2560, 1440], 1.0).unwrap();
            assert_eq!((scale, inset), (1.28, 22));
            let whole = all.draw_with_opacity(&theme, scale, 80);
            for p in [&small, &whole] {
                assert_eq!((p.pixels.len(), p.alpha.len()), ((p.width * p.height) as usize, (p.width * p.height) as usize));
                assert!(p.pixels.iter().zip(&p.alpha).all(|(c, &a)| c.iter().all(|&c| c <= a.saturating_add(1))), "not multiplied by how much it covers");
            }
            [small.height, whole.height]
        };
        let few = draws(&f);
        (f.card, f.card_memory, f.processor, f.memory) = (Some(97.0), Some([9 << 30, 10 << 30]), Some([41.0, 55.0]), Some([13 << 30, 32 << 30]));
        f.sizes = Some(([1712, 960], [2560, 1440]));
        let all = draws(&f);
        assert!(all[0] > few[0] && all[1] > few[1]);
        draws(&Figures::default());
        // A picture that is too small has none.
        assert_eq!(fits(f.whole().size(), [200, 100], 1.0), None);
        assert_eq!(fits(f.whole().size(), [0, 0], 1.0), None);
    }

    /// Both as pictures to look at: `VIbe_TEST_PICTURES=<folder>`.
    #[test]
    #[ignore = "writes pictures"]
    fn pictures_of_both() {
        let folder = std::env::var("VIbe_TEST_PICTURES").unwrap();
        let times: Vec<f32> = (0..1800).map(|i| if i % 211 == 0 { 71.0 } else { 38.0 + (i * 37 % 13) as f32 }).collect();
        let mut f = Figures::of_frames(&times);
        (f.card, f.card_memory, f.processor, f.memory) = (Some(97.0), Some([9_300 << 20, 10_900 << 20]), Some([41.0, 55.0]), Some([13 << 30, 32 << 30]));
        (f.sizes, f.made, f.runs, f.cap) = (Some(([1712, 960], [2560, 1440])), 83_489, Duration::from_secs(754), Some(120.0));
        let view = f.whole();
        let scale = fits(view.size(), [2560, 1440], 1.0).unwrap().0;
        for (name, p) in [
            ("small", f.small(&Theme::EMBER, hud::DrawFor { height: 1440, percent: 100.0, opacity: 80 })),
            ("whole", view.draw_with_opacity(&Theme::EMBER, scale, 80)),
        ] {
            // (Over a grey picture.)
            let mut out = format!("P6 {} {} 255\n", p.width, p.height).into_bytes();
            out.extend(p.pixels.iter().zip(&p.alpha).flat_map(|(c, &a)| c.map(|c| c.saturating_add((110 * u32::from(255 - a) / 255) as u8))));
            std::fs::write(format!("{folder}/{name}.ppm"), out).unwrap();
        }
    }
}
