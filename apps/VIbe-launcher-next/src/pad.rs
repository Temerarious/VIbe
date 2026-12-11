//! Controllers for the launcher's own navigation: a pad moves through the
//! window as the arrow keys and Enter do, and the hints along the window's
//! foot show the buttons of the device last used (an Xbox pad, a PlayStation
//! pad, or the keyboard and mouse).
//!
//! On Windows the pads are read with gilrs (MIT or Apache-2.0), through the
//! system's own input APIs; elsewhere there are none and the launcher keeps
//! to the keyboard and mouse. Nothing here reaches the network or the title:
//! a run reads its controller in VIbe itself.

// Without pads (not Windows) the d-pad's state is never read.
#![cfg_attr(not(windows), allow(dead_code))]

use std::time::{Duration, Instant};

use eframe::egui;

/// What a pad asks of the launcher.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadEvent {
    Up,
    Down,
    Left,
    Right,
    /// A (cross).
    Accept,
    /// B (circle).
    Back,
    /// LB / RB (L1 / R1): the main tabs.
    TabPrev,
    TabNext,
    /// LT / RT (L2 / R2): a page's own tabs.
    SubPrev,
    SubNext,
    /// Menu (Options): launch.
    Start,
    /// Y (triangle): a title's options.
    Options,
}

/// The kind of device input last came from, for the hints' glyphs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Device {
    KeyboardMouse,
    Xbox,
    PlayStation,
    OtherPad,
}

/// Sony's USB vendor id.
const SONY: u16 = 0x054C;
/// A held direction repeats after this, then every [`REPEAT`].
const FIRST: Duration = Duration::from_millis(350);
const REPEAT: Duration = Duration::from_millis(110);
/// How far a stick goes before it counts as a direction.
const STICK: f32 = 0.6;

/// The kind of a pad from its name and vendor id.
pub fn kind_of(name: &str, vendor: Option<u16>) -> Device {
    let n = name.to_lowercase();
    if vendor == Some(SONY) {
        Device::PlayStation
    } else if vendor == Some(0x045E) || n.contains("xbox") || n.contains("xinput") || n.contains("x-box") {
        Device::Xbox
    } else if ["dualsense", "dualshock", "playstation", "ps4", "ps5", "wireless controller"].iter().any(|k| n.contains(k)) {
        Device::PlayStation
    } else {
        Device::OtherPad
    }
}

/// The repeat of a held direction, apart from where the input comes from.
#[derive(Default)]
struct Repeat {
    /// The direction held, when it started and when it last fired.
    held: Option<(PadEvent, Instant, Instant)>,
}

impl Repeat {
    /// The direction now held (none: let go); fires at once on a new one.
    fn set(&mut self, dir: Option<PadEvent>, now: Instant, out: &mut Vec<PadEvent>) {
        match (dir, self.held) {
            (None, _) => self.held = None,
            (Some(d), Some((h, _, _))) if d == h => {}
            (Some(d), _) => {
                self.held = Some((d, now, now));
                out.push(d);
            }
        }
    }

    /// The repeats due at `now`.
    fn tick(&mut self, now: Instant, out: &mut Vec<PadEvent>) {
        if let Some((d, start, last)) = &mut self.held {
            let due = if *last == *start { *start + FIRST } else { *last + REPEAT };
            if now >= due {
                *last = now;
                out.push(*d);
            }
        }
    }
}

/// The pads, and the device input last came from.
pub struct Pads {
    #[cfg(windows)]
    gilrs: Option<gilrs::Gilrs>,
    last: Device,
    repeat: Repeat,
    /// The d-pad's directions held, and the left stick's position.
    dpad: [bool; 4],
    stick: (f32, f32),
}

impl Default for Pads {
    fn default() -> Self {
        Pads::new()
    }
}

impl Pads {
    pub fn new() -> Pads {
        Pads {
            #[cfg(windows)]
            gilrs: gilrs::Gilrs::new().ok(),
            last: Device::KeyboardMouse,
            repeat: Repeat::default(),
            dpad: [false; 4],
            stick: (0.0, 0.0),
        }
    }

    /// The device input last came from.
    pub fn last_device(&self) -> Device {
        self.last
    }

    /// The keyboard or mouse was used: the hints show its keys.
    pub fn saw_keyboard_mouse(&mut self) {
        self.last = Device::KeyboardMouse;
    }

    /// Whether a direction is held (the window keeps repainting for its repeats).
    pub fn wants_more(&self) -> bool {
        self.repeat.held.is_some()
    }

    /// The pads connected now: each one's name and kind.
    pub fn connected(&self) -> Vec<(String, Device)> {
        #[cfg(windows)]
        if let Some(g) = &self.gilrs {
            return g
                .gamepads()
                .filter(|(_, p)| p.is_connected())
                .map(|(_, p)| (p.name().to_owned(), kind_of(p.name(), p.vendor_id())))
                .collect();
        }
        Vec::new()
    }

    /// The direction the d-pad, else the left stick, holds now.
    fn direction(&self) -> Option<PadEvent> {
        let order = [PadEvent::Up, PadEvent::Down, PadEvent::Left, PadEvent::Right];
        if let Some(n) = self.dpad.iter().position(|&h| h) {
            return Some(order[n]);
        }
        let (x, y) = self.stick;
        if x.abs() < STICK && y.abs() < STICK {
            return None;
        }
        Some(if x.abs() > y.abs() {
            if x > 0.0 { PadEvent::Right } else { PadEvent::Left }
        } else if y > 0.0 {
            PadEvent::Up
        } else {
            PadEvent::Down
        })
    }

    /// What the pads asked since the last call; never waits.
    pub fn poll(&mut self) -> Vec<PadEvent> {
        let mut out = Vec::new();
        let now = Instant::now();
        #[cfg(windows)]
        {
            use gilrs::{Axis, Button, EventType};
            let mut events = Vec::new();
            if let Some(g) = &mut self.gilrs {
                while let Some(e) = g.next_event() {
                    let pad = g.gamepad(e.id);
                    events.push((kind_of(pad.name(), pad.vendor_id()), e.event));
                }
            }
            for (kind, event) in events {
                let mut used = true;
                match event {
                    EventType::ButtonPressed(b, _) => match b {
                        Button::South => out.push(PadEvent::Accept),
                        Button::East => out.push(PadEvent::Back),
                        Button::North => out.push(PadEvent::Options),
                        Button::LeftTrigger => out.push(PadEvent::TabPrev),
                        Button::RightTrigger => out.push(PadEvent::TabNext),
                        Button::LeftTrigger2 => out.push(PadEvent::SubPrev),
                        Button::RightTrigger2 => out.push(PadEvent::SubNext),
                        Button::Start => out.push(PadEvent::Start),
                        Button::DPadUp => self.dpad[0] = true,
                        Button::DPadDown => self.dpad[1] = true,
                        Button::DPadLeft => self.dpad[2] = true,
                        Button::DPadRight => self.dpad[3] = true,
                        _ => used = false,
                    },
                    EventType::ButtonReleased(b, _) => match b {
                        Button::DPadUp => self.dpad[0] = false,
                        Button::DPadDown => self.dpad[1] = false,
                        Button::DPadLeft => self.dpad[2] = false,
                        Button::DPadRight => self.dpad[3] = false,
                        _ => used = false,
                    },
                    EventType::AxisChanged(Axis::LeftStickX, v, _) => {
                        self.stick.0 = v;
                        used = v.abs() >= STICK;
                    }
                    EventType::AxisChanged(Axis::LeftStickY, v, _) => {
                        self.stick.1 = v;
                        used = v.abs() >= STICK;
                    }
                    _ => used = false,
                }
                if used {
                    self.last = kind;
                }
                let dir = self.direction();
                self.repeat.set(dir, now, &mut out);
            }
        }
        self.repeat.tick(now, &mut out);
        out
    }
}

/// The hint's text for `ev` on `device`. Every character is in egui's own
/// fonts.
pub fn prompt(device: Device, ev: PadEvent) -> &'static str {
    use PadEvent::*;
    match device {
        Device::PlayStation => match ev {
            Accept => "×",
            Back => "○",
            TabPrev => "L1",
            TabNext => "R1",
            SubPrev => "L2",
            SubNext => "R2",
            Options => "Δ",
            Start => "OPTIONS",
            Up | Down | Left | Right => "D-pad",
        },
        Device::Xbox | Device::OtherPad => match ev {
            Accept => "A",
            Back => "B",
            TabPrev => "LB",
            TabNext => "RB",
            SubPrev => "LT",
            SubNext => "RT",
            Options => "Y",
            Start => "☰",
            Up | Down | Left | Right => "D-pad",
        },
        Device::KeyboardMouse => match ev {
            Accept => "Enter",
            Back => "Esc",
            TabPrev => "Q",
            TabNext => "E",
            SubPrev => "1",
            SubNext => "3",
            Options => "F",
            Start => "Space",
            Up | Down | Left | Right => "Arrows",
        },
    }
}

/// The Xbox face buttons' colours.
fn xbox_face(ev: PadEvent) -> Option<egui::Color32> {
    Some(match ev {
        PadEvent::Accept => egui::Color32::from_rgb(76, 175, 80),
        PadEvent::Back => egui::Color32::from_rgb(220, 64, 52),
        PadEvent::Options => egui::Color32::from_rgb(240, 192, 40),
        _ => return None,
    })
}

/// A button's glyph, centred on `center` and `height` tall: a round face
/// button (Xbox A, B, Y in their colours; PlayStation cross, circle and
/// triangle drawn as outlines), else a key cap with its name. The rect it took.
pub fn paint_prompt(p: &egui::Painter, center: egui::Pos2, device: Device, ev: PadEvent, height: f32) -> egui::Rect {
    let ink = egui::Color32::from_gray(235);
    let r = height / 2.0;
    let round = matches!(ev, PadEvent::Accept | PadEvent::Back | PadEvent::Options);
    match device {
        Device::Xbox | Device::OtherPad if round => {
            let face = xbox_face(ev).unwrap_or(ink);
            p.circle_filled(center, r, egui::Color32::from_gray(28));
            p.circle_stroke(center, r - 1.0, egui::Stroke::new(1.5_f32, face));
            p.text(center, egui::Align2::CENTER_CENTER, prompt(device, ev), egui::FontId::proportional(height * 0.62), face);
            egui::Rect::from_center_size(center, egui::vec2(height, height))
        }
        Device::PlayStation if round => {
            p.circle_filled(center, r, egui::Color32::from_gray(28));
            let s = r * 0.45;
            let stroke = egui::Stroke::new((height * 0.09).max(1.5), match ev {
                PadEvent::Accept => egui::Color32::from_rgb(120, 160, 240),
                PadEvent::Back => egui::Color32::from_rgb(236, 92, 96),
                _ => egui::Color32::from_rgb(64, 200, 170),
            });
            match ev {
                PadEvent::Accept => {
                    p.line_segment([center + egui::vec2(-s, -s), center + egui::vec2(s, s)], stroke);
                    p.line_segment([center + egui::vec2(-s, s), center + egui::vec2(s, -s)], stroke);
                }
                PadEvent::Back => {
                    p.circle_stroke(center, s, stroke);
                }
                _ => {
                    let pts = [center + egui::vec2(0.0, -s * 1.1), center + egui::vec2(s, s * 0.7), center + egui::vec2(-s, s * 0.7)];
                    p.add(egui::Shape::closed_line(pts.to_vec(), stroke));
                }
            }
            egui::Rect::from_center_size(center, egui::vec2(height, height))
        }
        _ => {
            let text = prompt(device, ev);
            let font = egui::FontId::proportional(height * 0.52);
            let galley = p.layout_no_wrap(text.to_owned(), font, ink);
            let w = (galley.size().x + height * 0.6).max(height);
            let rect = egui::Rect::from_center_size(center, egui::vec2(w, height));
            p.rect_filled(rect, height * 0.22, egui::Color32::from_gray(36));
            p.rect_stroke(rect, height * 0.22, egui::Stroke::new(1.0_f32, egui::Color32::from_gray(120)), egui::StrokeKind::Inside);
            p.galley(rect.center() - galley.size() / 2.0, galley, ink);
            rect
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_come_from_names_and_vendors() {
        assert_eq!(kind_of("Xbox Wireless Controller", Some(0x045E)), Device::Xbox);
        assert_eq!(kind_of("DualSense Wireless Controller", None), Device::PlayStation);
        assert_eq!(kind_of("Some pad", Some(SONY)), Device::PlayStation);
        assert_eq!(kind_of("8BitDo", Some(0x2DC8)), Device::OtherPad);
    }

    #[test]
    fn a_held_direction_fires_then_repeats() {
        let mut r = Repeat::default();
        let mut out = Vec::new();
        let t0 = Instant::now();
        r.set(Some(PadEvent::Down), t0, &mut out);
        assert_eq!(out, vec![PadEvent::Down]);
        r.set(Some(PadEvent::Down), t0 + Duration::from_millis(10), &mut out);
        r.tick(t0 + Duration::from_millis(200), &mut out);
        assert_eq!(out.len(), 1, "no repeat before the first delay");
        r.tick(t0 + FIRST, &mut out);
        assert_eq!(out.len(), 2);
        r.tick(t0 + FIRST + Duration::from_millis(50), &mut out);
        assert_eq!(out.len(), 2);
        r.tick(t0 + FIRST + REPEAT, &mut out);
        assert_eq!(out.len(), 3);
        r.set(None, t0 + FIRST + REPEAT, &mut out);
        r.tick(t0 + Duration::from_secs(5), &mut out);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn every_hint_has_text() {
        use PadEvent::*;
        for d in [Device::KeyboardMouse, Device::Xbox, Device::PlayStation, Device::OtherPad] {
            for e in [Up, Down, Left, Right, Accept, Back, TabPrev, TabNext, SubPrev, SubNext, Start, Options] {
                assert!(!prompt(d, e).is_empty());
            }
        }
    }
}

/// The width `paint_prompt` takes for a glyph `height` tall, to lay hints out
/// before drawing them.
pub fn prompt_width(p: &egui::Painter, device: Device, ev: PadEvent, height: f32) -> f32 {
    let round = matches!(ev, PadEvent::Accept | PadEvent::Back | PadEvent::Options);
    match device {
        Device::Xbox | Device::OtherPad | Device::PlayStation if round => height,
        _ => {
            let galley = p.layout_no_wrap(prompt(device, ev).to_owned(), egui::FontId::proportional(height * 0.52), egui::Color32::WHITE);
            (galley.size().x + height * 0.6).max(height)
        }
    }
}
