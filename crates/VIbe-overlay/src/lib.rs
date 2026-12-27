//! The in-game overlays, drawn on the processor: the F9 performance panel
//! ([`perf`]), the F10 settings ([`settings`]) and the notices at the top of
//! the picture ([`notice`]).
//!
//! Each panel is a plain value (a *view*) that its owner fills in. A view
//! says how large it is, draws itself into a [`Picture`] at any scale, and
//! the settings also say what lies under the pointer. Nothing here knows
//! about D3D12, windows, files or the game: `VIbe-gpu` blends the pictures
//! into the frame and `VIbe-hle` fills the settings.
//!
//! Lengths are in design units: pixels of a 1280 x 720 picture.

pub mod canvas;
pub mod geometry;
pub mod notice;
pub mod perf;
pub mod settings;
pub mod text;
pub mod theme;
pub mod widgets;

// VIbe's own pictures, shared with the launcher and the layer's start-up mark.
#[path = "../../../shared/art.rs"]
mod art;

/// VIbe's V, `n` pixels square, as an icon resource holds a picture: a bitmap
/// header of twice the height (the colour rows and the mask), BGRA rows from
/// the bottom up, and the 1-bit mask, all clear (the alpha decides).
pub fn icon(n: usize) -> Vec<u8> {
    let rgba = art::logo(n).rgba8();
    let mask = n.div_ceil(32) * 4 * n;
    let mut out = Vec::with_capacity(40 + n * n * 4 + mask);
    for word in [40u32, n as u32, 2 * n as u32, 1 | 32 << 16, 0, (n * n * 4 + mask) as u32, 0, 0, 0, 0] {
        out.extend(word.to_le_bytes());
    }
    for row in rgba.chunks_exact(n * 4).rev() {
        out.extend(row.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    out.resize(out.len() + mask, 0);
    out
}

pub use canvas::{Canvas, Picture};
pub use geometry::{Point, Rect, Size};
pub use notice::Notice;
pub use perf::PerfView;
pub use settings::SettingsView;
pub use theme::{Rgb, Theme};

/// A number with its thousands separated: "3,798".
pub fn count(value: u64) -> String {
    let mut digits = value.to_string();
    let mut end = digits.len();
    while end > 3 {
        end -= 3;
        digits.insert(end, ',');
    }
    digits
}

/// What holds the frame rate back, in words, and what helps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limiter {
    /// "GPU is the limit".
    pub headline: String,
    /// The figure behind it: "97% busy".
    pub figure: Option<String>,
    /// What to do: "Turn on frame generation or lower the upscaling mode".
    pub tip: Option<String>,
    /// A problem (memory), not only the current limit.
    pub urgent: bool,
}

/// A key and what it does: "F11", "Dismiss".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyHint {
    pub keys: Vec<String>,
    pub action: String,
}

/// The card's memory in use, against the target the layer aims to stay
/// under (or the budget where there is none).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Vram {
    pub used: u64,
    pub target: Option<u64>,
    pub budget: u64,
    /// What holds it, largest first. Drawn as segments of the bar.
    pub pools: Vec<Pool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pool {
    pub name: String,
    pub bytes: u64,
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_icon_has_its_header_colours_and_mask() {
        for n in [16usize, 48] {
            let bits = super::icon(n);
            assert_eq!(bits.len(), 40 + n * n * 4 + n.div_ceil(32) * 4 * n);
            assert_eq!((bits[0], bits[4] as usize, bits[8] as usize, bits[12], bits[14]), (40, n, 2 * n, 1, 32));
            // The V is there, and nothing in the lower corners.
            assert!(bits[40..40 + n * n * 4].chunks_exact(4).any(|p| p[3] > 200));
            assert_eq!(bits[43], 0);
        }
    }
}
