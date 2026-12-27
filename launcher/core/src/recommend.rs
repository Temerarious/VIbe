//! Settings recommended for this PC's graphics card and processor, applied
//! when the launcher first starts and whenever the user asks (Recommended
//! for this PC). Built on The VTLE Project Umbrella's rules: the console profile and
//! texture detail by video memory (`crate::pcsetup::recommended_preset`),
//! the upscaler and frame generation by the card's maker and generation,
//! and the rendering threads by the processor's cores.

use serde::Serialize;

use crate::config::LaunchOptions;
use crate::hardware::Hardware;
use crate::settings::Values;

/// Who made the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
    Unknown,
}

/// The card's maker, from its PCI vendor id, else its name.
pub fn vendor(hw: &Hardware) -> Vendor {
    match hw.vendor_id {
        Some(0x10de) => return Vendor::Nvidia,
        Some(0x1002) => return Vendor::Amd,
        Some(0x8086) => return Vendor::Intel,
        _ => {}
    }
    let name = hw.gpu.as_deref().unwrap_or("").to_ascii_lowercase();
    if ["nvidia", "geforce", "rtx", "gtx"].iter().any(|w| name.contains(w)) {
        Vendor::Nvidia
    } else if name.contains("amd") || name.contains("radeon") {
        Vendor::Amd
    } else if name.contains("intel") || name.contains(" arc") {
        Vendor::Intel
    } else {
        Vendor::Unknown
    }
}

/// An NVIDIA RTX card's series (20, 30, 40, 50), from its name.
pub fn rtx_series(hw: &Hardware) -> Option<u32> {
    let name = hw.gpu.as_deref()?.to_ascii_uppercase();
    let at = name.find("RTX")?;
    let digits: String = name[at + 3..].trim_start().chars().take_while(char::is_ascii_digit).collect();
    let model: u32 = digits.parse().ok()?;
    // RTX 2060 .. RTX 5090; RTX A-series and the like have no model number here.
    (1000..10000).contains(&model).then_some(model / 100)
}

/// Whether the card traces rays in hardware: NVIDIA RTX, AMD RX 6000 and
/// later, Intel Arc.
pub fn ray_tracing(hw: &Hardware) -> bool {
    let name = hw.gpu.as_deref().unwrap_or("").to_ascii_uppercase();
    match vendor(hw) {
        Vendor::Nvidia => name.contains("RTX"),
        Vendor::Amd => ["RX 6", "RX 7", "RX 9"].iter().any(|s| name.contains(s)),
        Vendor::Intel => name.contains("ARC"),
        Vendor::Unknown => false,
    }
}

/// What is recommended, with the reason for each part.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    /// `series-s` or `series-x`.
    pub console: String,
    /// `hardware` or `off`.
    pub rt: String,
    pub subrender_workers: u8,
    /// The INT8 package makes the frames: on RTX 20 and 30, whose driver has no
    /// frame generation of its own.
    pub use_int8: bool,
    /// The settings file's values: upscaler, its mode, frame generation,
    /// texture detail.
    pub settings: Vec<(String, String)>,
    pub reasons: Vec<String>,
}

/// The recommendation for `hw`.
pub fn recommend(hw: &Hardware) -> Recommendation {
    let gb = hw.vram_bytes.map_or(0.0, |b| b as f64 / (1u64 << 30) as f64);
    let maker = vendor(hw);
    let mut r = Recommendation::default();
    let mut settings: Vec<(String, String)> = Vec::new();
    let mut set = |k: &str, v: &str| settings.push((k.to_owned(), v.to_owned()));
    // Console profile and texture detail, by video memory (the VTLE rule).
    let (console, texture) = crate::pcsetup::recommended_preset(gb).unwrap_or(("series-x", crate::settings::DEFAULT));
    r.console = console.to_owned();
    set("texture_detail", texture);
    // The upscaler the card does best, and how far it scales.
    let upscaler = match maker {
        Vendor::Nvidia if hw.gpu.as_deref().is_some_and(|n| n.to_ascii_uppercase().contains("RTX")) => "dlss",
        Vendor::Intel => "xess",
        _ => "fsr",
    };
    set("upscaler", upscaler);
    let mode = if gb >= 11.0 {
        "quality"
    } else if gb >= 7.0 {
        "balanced"
    } else {
        "performance"
    };
    set("upscaler_mode", mode);
    // Frame generation: the upscaler's own maker's; on RTX 20 and 30 with the
    // INT8 package. Not on cards under 8 GB, where its memory costs more than
    // it gives.
    let series = rtx_series(hw);
    let fg = gb >= 7.5 && maker != Vendor::Unknown;
    match (maker, series) {
        (Vendor::Nvidia, Some(s)) if fg => {
            set("frame_generator", "dlss");
            set("frame_generation", "2x");
            r.use_int8 = s < 40;
        }
        (_, _) if fg && maker != Vendor::Nvidia => {
            set("frame_generator", upscaler);
            set("frame_generation", "2x");
        }
        _ => set("frame_generation", "off"),
    }
    r.settings = settings;
    r.rt = if ray_tracing(hw) { "hardware" } else { "off" }.to_owned();
    r.subrender_workers = (hw.logical_cores / 2).clamp(2, 8) as u8;
    let card = hw.gpu.clone().unwrap_or_else(|| "this card".into());
    r.reasons.push(format!(
        "{card} with {gb:.0} GB of video memory: the {} profile, textures {}, {} at {mode}.",
        if r.console == "series-s" { "Series S" } else { "Series X" },
        if texture == crate::settings::DEFAULT { "as the profile has them".to_owned() } else { texture.to_owned() },
        upscaler.to_ascii_uppercase(),
    ));
    if r.settings.iter().any(|(k, v)| k == "frame_generation" && v == "2x") {
        r.reasons.push(format!(
            "Frame generation 2x ({}{}): smoother motion; it adds frames, not the game's own frame rate.",
            match upscaler { "dlss" => "DLSS", "xess" => "XeSS", _ => "FSR" },
            if r.use_int8 { ", with the INT8 package on this RTX card" } else { "" }
        ));
    }
    r.reasons.push(format!("{} rendering threads for {} processor threads.", r.subrender_workers, hw.logical_cores));
    if r.rt == "off" {
        r.reasons.push("Ray tracing off: this card does not trace rays in hardware.".into());
    }
    r
}

/// Puts `r` in the launch options and the settings file's values.
pub fn apply(r: &Recommendation, launch: &mut LaunchOptions, values: &mut Values) {
    launch.console = r.console.clone();
    launch.rt = r.rt.clone();
    launch.subrender_workers = r.subrender_workers;
    if r.use_int8 && launch.dlss_int8 == "off" {
        launch.dlss_int8 = "auto-performance".into();
    }
    for (k, v) in &r.settings {
        values.insert(k.clone(), v.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, vendor_id: u32, gb: usize, cores: usize) -> Hardware {
        Hardware {
            gpu: Some(name.into()),
            vendor_id: Some(vendor_id),
            vram_bytes: Some(gb << 30),
            logical_cores: cores,
            os: "Windows 11".into(),
        }
    }

    fn value<'a>(r: &'a Recommendation, k: &str) -> Option<&'a str> {
        r.settings.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str())
    }

    #[test]
    fn rtx_3060_12_gb() {
        let r = recommend(&card("NVIDIA GeForce RTX 3060", 0x10de, 12, 16));
        assert_eq!(r.console, "series-x");
        assert_eq!(value(&r, "upscaler"), Some("dlss"));
        assert_eq!(value(&r, "upscaler_mode"), Some("quality"));
        assert_eq!(value(&r, "frame_generation"), Some("2x"));
        assert_eq!(value(&r, "frame_generator"), Some("dlss"));
        assert!(r.use_int8, "RTX 30 has DLSS frame generation from the INT8 package");
        let mut launch = LaunchOptions::default();
        apply(&r, &mut launch, &mut Values::new());
        assert_eq!(launch.dlss_int8, "auto-performance");
        launch.dlss_int8 = "m-perf".into();
        apply(&r, &mut launch, &mut Values::new());
        assert_eq!(launch.dlss_int8, "m-perf", "a mode the user chose stays");
        assert_eq!(r.rt, "hardware");
        assert_eq!(r.subrender_workers, 8);
    }

    #[test]
    fn rtx_4060_8_gb() {
        let r = recommend(&card("NVIDIA GeForce RTX 4060", 0x10de, 8, 12));
        assert_eq!(r.console, "series-s");
        assert_eq!(value(&r, "upscaler_mode"), Some("balanced"));
        assert!(!r.use_int8, "RTX 40 has its own frame generation");
        assert_eq!(r.subrender_workers, 6);
    }

    #[test]
    fn small_and_older_cards() {
        let r = recommend(&card("NVIDIA GeForce RTX 3050", 0x10de, 6, 8));
        assert_eq!(r.console, "series-s");
        assert_eq!(value(&r, "texture_detail"), Some("2 levels down"));
        assert_eq!(value(&r, "frame_generation"), Some("off"));
        let r = recommend(&card("NVIDIA GeForce GTX 1080 Ti", 0x10de, 11, 8));
        assert_eq!(value(&r, "upscaler"), Some("fsr"));
        assert_eq!(r.rt, "off");
        let r = recommend(&card("AMD Radeon RX 7800 XT", 0x1002, 16, 16));
        assert_eq!(value(&r, "upscaler"), Some("fsr"));
        assert_eq!(value(&r, "frame_generator"), Some("fsr"));
        assert_eq!(r.rt, "hardware");
        let r = recommend(&card("Intel(R) Arc(TM) B580 Graphics", 0x8086, 12, 16));
        assert_eq!((value(&r, "upscaler"), value(&r, "frame_generator")), (Some("xess"), Some("xess")));
        assert!(!r.use_int8);
    }

    #[test]
    fn what_is_recommended_can_be_chosen() {
        for (name, vendor) in [("NVIDIA GeForce RTX 3080", 0x10de), ("AMD Radeon RX 9070", 0x1002), ("Intel Arc A770", 0x8086)] {
            let r = recommend(&card(name, vendor, 16, 16));
            let changes: Values = r.settings.iter().cloned().collect();
            crate::settings::save(tempfile::tempdir().unwrap().path(), &changes).unwrap();
        }
    }

    #[test]
    fn rtx_series_from_names() {
        let s = |n: &str| rtx_series(&card(n, 0x10de, 8, 8));
        assert_eq!(s("NVIDIA GeForce RTX 2070 SUPER"), Some(20));
        assert_eq!(s("NVIDIA GeForce RTX 3060 Laptop GPU"), Some(30));
        assert_eq!(s("NVIDIA GeForce RTX 4090"), Some(40));
        assert_eq!(s("NVIDIA GeForce RTX 5070 Ti"), Some(50));
        assert_eq!(s("NVIDIA RTX A4000"), None);
        assert_eq!(s("NVIDIA GeForce GTX 1660"), None);
    }
}
