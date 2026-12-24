//! Host-side panels blended over the completed back buffer, including frame
//! generation presents. While hidden, the present only reads one flag.
//! F9 and F10 share a drawing worker. The small notices fit around the
//! panels actually drawn on this frame.
//!
//! VIbe's own pictures share the same places and the same blending: the
//! compact F9 counter ([`hud`], F9's first size, in the panel's corner),
//! the pipelines' progress card ([`banner`], in the middle of the bottom)
//! and the start-up mark ([`splash`], in the middle). They are drawn with
//! real type ([`sprite`]) in the launcher's colours, which the F9 and F10
//! panels (`VIbe_overlay`) take from the same `VIbe_OVERLAY_THEME`.

pub mod advisor;
pub(crate) mod banner;
mod blend;
mod copy;
mod fit;
mod font;
pub(crate) mod hud;
pub mod perf;
mod places;
pub(crate) mod splash;
mod sprite;
mod strokes;

pub use perf::settings_stats;
pub use places::{SettingsTransform, hide, settings_point, settings_point_is_current, settings_transform, show_settings};
pub(crate) use copy::record;
pub(crate) use places::{hide_alert, hide_corner, menu_shown, progress_shown, show_notice, show_perf, shown};
use places::{Place, hide_drawn, show_drawn};

use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicU32, Ordering};

use VIbe_overlay::Theme;

/// The version of the running `VIbe.exe`, for the panels. Set once at start.
static VERSION: OnceLock<String> = OnceLock::new();

pub fn set_version(version: &str) {
    let _ = VERSION.set(version.to_owned());
}

pub fn version() -> &'static str {
    VERSION.get().map_or("", String::as_str)
}

static PANEL_PERCENT: AtomicU32 = AtomicU32::new(100);

/// Resize the F9 panel on its next drawing, within 75% to 200%.
pub fn ask_panel_scale(percent: u32) {
    PANEL_PERCENT.store(percent.clamp(75, 200), Ordering::Relaxed);
}

/// The requested F9 size before fitting the panel to the output.
pub fn panel_scale() -> u32 {
    PANEL_PERCENT.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum PanelPosition {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl PanelPosition {
    pub fn from_index(index: u32) -> Self {
        match index {
            1 => Self::TopRight,
            2 => Self::BottomLeft,
            3 => Self::BottomRight,
            _ => Self::TopLeft,
        }
    }
}

static POSITION: AtomicU32 = AtomicU32::new(0);
static MENU_PERCENT: AtomicU32 = AtomicU32::new(100);
static OPACITY: AtomicU32 = AtomicU32::new(80);

pub fn ask_panel_position(position: PanelPosition) {
    POSITION.store(position as u32, Ordering::Relaxed);
}

pub fn panel_position() -> PanelPosition {
    PanelPosition::from_index(POSITION.load(Ordering::Relaxed))
}

pub fn ask_menu_scale(percent: u32) {
    MENU_PERCENT.store(percent.clamp(75, 115), Ordering::Relaxed);
}

pub fn menu_scale() -> u32 {
    MENU_PERCENT.load(Ordering::Relaxed)
}

pub fn ask_overlay_opacity(percent: u32) {
    OPACITY.store(percent.clamp(40, 100), Ordering::Relaxed);
}

pub fn overlay_opacity() -> u32 {
    OPACITY.load(Ordering::Relaxed)
}

/// The launcher's colours (`launcher/src/theme.css`), handed over at the
/// game's start in `VIbe_OVERLAY_THEME`: one parse for every panel.
fn theme() -> &'static Theme {
    static THEME: OnceLock<Theme> = OnceLock::new();
    THEME.get_or_init(|| Theme::parse(&std::env::var("VIbe_OVERLAY_THEME").unwrap_or_default()))
}

/// The launcher's colours as VIbe's own pictures name them, after the
/// launcher's design tokens (`bg`, `bg-elevated`, `surface`, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Palette {
    bg: [u8; 3],
    bg_elevated: [u8; 3],
    surface: [u8; 3],
    surface_hover: [u8; 3],
    border: [u8; 3],
    border_strong: [u8; 3],
    fg: [u8; 3],
    fg_muted: [u8; 3],
    accent: [u8; 3],
    ok: [u8; 3],
}

impl From<&Theme> for Palette {
    fn from(t: &Theme) -> Self {
        Self {
            bg: t.bg.0,
            bg_elevated: t.panel.0,
            surface: t.surface.0,
            surface_hover: t.hover.0,
            border: t.line.0,
            border_strong: t.line_strong.0,
            fg: t.fg.0,
            fg_muted: t.muted.0,
            accent: t.accent.0,
            ok: t.ok.0,
        }
    }
}

fn palette() -> Palette {
    Palette::from(theme())
}

/// `a` moved by `t` (0 to 1) towards `b`.
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round().clamp(0.0, 255.0) as u8)
}

/// What a VIbe picture is drawn for: the output's size, the size asked for
/// its place (F9's for the counter, 75 to 200) and the overlay's opacity
/// (40 to 100).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DrawFor {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) percent: u32,
    pub(crate) opacity: u32,
}

/// Draws one of VIbe's pictures for an output (`None` if it cannot be
/// drawn for it).
pub(crate) type Drawer = Arc<dyn Fn(DrawFor) -> Option<VIbe_overlay::Picture> + Send + Sync>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_palette_takes_the_launchers_tokens_and_its_presets() {
        let custom = Palette::from(&Theme::parse("night-coast;bg=#101820;bg-elevated=#18222c;accent=#ff6a3d"));
        assert_eq!((custom.bg, custom.bg_elevated, custom.accent), ([0x10, 0x18, 0x20], [0x18, 0x22, 0x2c], [0xff, 0x6a, 0x3d]));
        // A preset by name, as the launcher's `backendPreset` gives it.
        assert_eq!(Palette::from(&Theme::parse("obsidian")).bg, [0x0c, 0x0c, 0x0c]);
        assert_eq!(Palette::from(&Theme::parse("")), Palette::from(&Theme::EMBER));
    }

    #[test]
    fn mix_moves_towards_the_second_colour() {
        assert_eq!(mix([0, 100, 200], [200, 100, 0], 0.5), [100, 100, 100]);
        assert_eq!(mix([10, 20, 30], [0, 0, 0], 0.0), [10, 20, 30]);
    }
}
