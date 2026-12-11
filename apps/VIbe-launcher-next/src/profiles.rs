//! Ported from the older build's launcher (its `profiles.rs`).
//!
//! Controls profiles: how a keyboard and mouse, or a controller, reach the
//! title as its controller. Each profile is a small text file in
//! `%APPDATA%\VIbe\input\`, outside the repository; a run names the
//! one its options chose (`VIbe_INPUT_PROFILE`), and the layer reads it
//! (`VIbe-hle`, `gameinput/profile.rs`). Nothing here goes online.
//!
//! The file, one setting a line (`#` starts a comment):
//!
//! ```text
//! kind = keyboard-mouse          (or: controller)
//! key A = Space                  controller target = key or mouse button
//! key LS_UP = W                  stick directions are targets too
//! mouse = right-stick            (or: left-stick, off)
//! mouse_sensitivity = 1.0
//! mouse_invert_y = 0
//! button A = B                   controller: the A button acts as B
//! deadzone_left = 0.10
//! deadzone_right = 0.10
//! invert_right_y = 0
//! swap_sticks = 0
//! combo Ctrl+W = LB+RB          keys held together press several targets
//! combo LB+A = Y                 controller: buttons held together act as others
//! ```

use std::path::PathBuf;

/// What a profile reads input from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    KeyboardMouse,
    Controller,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::KeyboardMouse => "keyboard-mouse",
            Kind::Controller => "controller",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::KeyboardMouse => "Keyboard and mouse",
            Kind::Controller => "Controller",
        }
    }
}

/// Where the mouse's movement goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseTo {
    RightStick,
    LeftStick,
    Off,
}

impl MouseTo {
    pub const ALL: [MouseTo; 3] = [MouseTo::RightStick, MouseTo::LeftStick, MouseTo::Off];
    pub fn word(self) -> &'static str {
        match self {
            MouseTo::RightStick => "right-stick",
            MouseTo::LeftStick => "left-stick",
            MouseTo::Off => "off",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            MouseTo::RightStick => "Right stick (camera)",
            MouseTo::LeftStick => "Left stick",
            MouseTo::Off => "Off",
        }
    }
}

/// The controller's inputs a profile can drive, in the order the editor
/// shows them, with their file names and labels.
pub const TARGETS: &[(&str, &str)] = &[
    ("A", "A"),
    ("B", "B"),
    ("X", "X"),
    ("Y", "Y"),
    ("LB", "Left bumper"),
    ("RB", "Right bumper"),
    ("LT", "Left trigger"),
    ("RT", "Right trigger"),
    ("LS", "Left stick press"),
    ("RS", "Right stick press"),
    ("VIEW", "View"),
    ("MENU", "Menu"),
    ("DPAD_UP", "D-pad up"),
    ("DPAD_DOWN", "D-pad down"),
    ("DPAD_LEFT", "D-pad left"),
    ("DPAD_RIGHT", "D-pad right"),
    ("LS_UP", "Left stick up"),
    ("LS_DOWN", "Left stick down"),
    ("LS_LEFT", "Left stick left"),
    ("LS_RIGHT", "Left stick right"),
    ("RS_UP", "Right stick up"),
    ("RS_DOWN", "Right stick down"),
    ("RS_LEFT", "Right stick left"),
    ("RS_RIGHT", "Right stick right"),
];

/// The controller's buttons, for a controller profile's remapping.
pub const BUTTONS: &[&str] = &["A", "B", "X", "Y", "LB", "RB", "LS", "RS", "VIEW", "MENU", "DPAD_UP", "DPAD_DOWN", "DPAD_LEFT", "DPAD_RIGHT"];

/// Keys and mouse buttons a target can be bound to (names the layer knows).
/// F1 and F3 are left out: the layer's settings menu and stats panel use them.
pub const KEYS: &[&str] = &[
    "MouseLeft", "MouseRight", "MouseMiddle", "Mouse4", "Mouse5", "Space", "Enter", "Escape", "Tab", "Backspace", "Shift",
    "Ctrl", "Alt", "CapsLock", "Up", "Down", "Left", "Right", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L",
    "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
    "F2", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
];

#[derive(Clone, Debug)]
pub struct Profile {
    pub name: String,
    pub kind: Kind,
    /// Keyboard and mouse: each target's key (empty: none).
    pub keys: Vec<(String, String)>,
    pub mouse: MouseTo,
    pub mouse_sensitivity: f32,
    pub mouse_invert_y: bool,
    /// Controller: each button's stand-in (`A` acts as `B`); same: unchanged.
    pub buttons: Vec<(String, String)>,
    pub deadzone_left: f32,
    pub deadzone_right: f32,
    pub invert_right_y: bool,
    pub swap_sticks: bool,
    /// Presses held together: each the inputs and the targets, both joined
    /// by `+`. Keyboard and mouse: keys and mouse buttons (`Ctrl+W`) that
    /// press several controller targets at once (`LB+RB`). Controller: buttons
    /// (`LB+A`) that act as other buttons (`Y`) while held together.
    pub combos: Vec<(String, String)>,
}

impl Profile {
    /// A keyboard and mouse layout of the common kind: WASD to move, the mouse
    /// for the camera, Space to jump, Shift to sprint, the mouse buttons to
    /// aim and fire.
    pub fn keyboard_mouse(name: &str) -> Profile {
        let keys = [
            ("A", "Space"),
            ("B", "C"),
            ("X", "R"),
            ("Y", "F"),
            ("LB", "Q"),
            ("RB", "E"),
            ("LT", "MouseRight"),
            ("RT", "MouseLeft"),
            ("LS", "Shift"),
            ("RS", "V"),
            ("VIEW", "Tab"),
            ("MENU", "Escape"),
            ("DPAD_UP", "Up"),
            ("DPAD_DOWN", "Down"),
            ("DPAD_LEFT", "Left"),
            ("DPAD_RIGHT", "Right"),
            ("LS_UP", "W"),
            ("LS_DOWN", "S"),
            ("LS_LEFT", "A"),
            ("LS_RIGHT", "D"),
            ("RS_UP", ""),
            ("RS_DOWN", ""),
            ("RS_LEFT", ""),
            ("RS_RIGHT", ""),
        ];
        Profile {
            name: name.to_owned(),
            kind: Kind::KeyboardMouse,
            keys: keys.iter().map(|(t, k)| ((*t).to_owned(), (*k).to_owned())).collect(),
            mouse: MouseTo::RightStick,
            mouse_sensitivity: 1.0,
            mouse_invert_y: false,
            buttons: BUTTONS.iter().map(|b| ((*b).to_owned(), (*b).to_owned())).collect(),
            deadzone_left: 0.10,
            deadzone_right: 0.10,
            invert_right_y: false,
            swap_sticks: false,
            combos: Vec::new(),
        }
    }

    /// A controller profile that changes nothing yet.
    pub fn controller(name: &str) -> Profile {
        Profile { kind: Kind::Controller, ..Profile::keyboard_mouse(name) }
    }

    /// The built-in layouts the run options offer beside one's own profiles:
    /// the common keyboard and mouse layout, and the controller unchanged.
    pub fn defaults() -> [Profile; 2] {
        [Profile::keyboard_mouse("Keyboard and mouse (default)"), Profile::controller("Controller (default)")]
    }

    /// The built-in layouts with the keyboard and mouse one's mouse
    /// sensitivity set (the one thing of a built-in layout that can be
    /// changed); 0 or out of range: its own, 1.
    pub fn defaults_with(sensitivity: f32) -> [Profile; 2] {
        let mut all = Profile::defaults();
        if sensitivity.is_finite() && sensitivity > 0.0 {
            all[0].mouse_sensitivity = sensitivity.clamp(0.05, 10.0);
        }
        all
    }

    /// Whether the layer has to capture the mouse: it moves a stick, or a
    /// mouse button is bound (the layer reads the buttons with the capture).
    pub fn uses_mouse(&self) -> bool {
        self.kind == Kind::KeyboardMouse
            && (self.mouse != MouseTo::Off || self.keys.iter().any(|(_, k)| k.starts_with("Mouse")))
    }

    pub fn to_text(&self) -> String {
        let mut t = String::from("# VIbe input profile (written by the launcher's Controls tab)\r\n");
        t.push_str(&format!("name = {}\r\nkind = {}\r\n", self.name, self.kind.word()));
        match self.kind {
            Kind::KeyboardMouse => {
                for (target, key) in self.keys.iter().filter(|(_, k)| !k.is_empty()) {
                    t.push_str(&format!("key {target} = {key}\r\n"));
                }
                t.push_str(&format!(
                    "mouse = {}\r\nmouse_sensitivity = {:.2}\r\nmouse_invert_y = {}\r\n",
                    self.mouse.word(),
                    self.mouse_sensitivity,
                    u8::from(self.mouse_invert_y)
                ));
            }
            Kind::Controller => {
                for (from, to) in self.buttons.iter().filter(|(f, t)| f != t) {
                    t.push_str(&format!("button {from} = {to}\r\n"));
                }
            }
        }
        t.push_str(&format!(
            "deadzone_left = {:.2}\r\ndeadzone_right = {:.2}\r\ninvert_right_y = {}\r\nswap_sticks = {}\r\n",
            self.deadzone_left,
            self.deadzone_right,
            u8::from(self.invert_right_y),
            u8::from(self.swap_sticks)
        ));
        for (inputs, targets) in self.combos.iter().filter(|(i, t)| !i.trim().is_empty() && !t.trim().is_empty()) {
            t.push_str(&format!("combo {} = {}\r\n", tidy(inputs), tidy(targets)));
        }
        t
    }

    pub fn from_text(text: &str) -> Profile {
        let mut p = Profile::keyboard_mouse("");
        // A keyboard profile starts from the default layout's targets, emptied.
        for (_, k) in &mut p.keys {
            k.clear();
        }
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((left, value)) = line.split_once('=') else { continue };
            let (left, value) = (left.trim(), value.trim());
            let num = |d: f32| value.parse::<f32>().ok().filter(|v| v.is_finite()).unwrap_or(d);
            let on = value == "1";
            match left.split_once(' ') {
                Some(("key", target)) => {
                    if let Some(slot) = p.keys.iter_mut().find(|(t, _)| t == target.trim()) {
                        slot.1 = value.to_owned();
                    }
                }
                Some(("combo", inputs)) => {
                    let (inputs, targets) = (tidy(inputs), tidy(value));
                    if !inputs.is_empty() && !targets.is_empty() {
                        p.combos.push((inputs, targets));
                    }
                }
                Some(("button", from)) => {
                    if let Some(slot) = p.buttons.iter_mut().find(|(f, _)| f == from.trim()) {
                        slot.1 = value.to_owned();
                    }
                }
                _ => match left {
                    "name" => p.name = value.to_owned(),
                    "kind" => p.kind = if value == "controller" { Kind::Controller } else { Kind::KeyboardMouse },
                    "mouse" => p.mouse = MouseTo::ALL.into_iter().find(|m| m.word() == value).unwrap_or(MouseTo::Off),
                    "mouse_sensitivity" => p.mouse_sensitivity = num(1.0).clamp(0.05, 10.0),
                    "mouse_invert_y" => p.mouse_invert_y = on,
                    "deadzone_left" => p.deadzone_left = num(0.1).clamp(0.0, 0.9),
                    "deadzone_right" => p.deadzone_right = num(0.1).clamp(0.0, 0.9),
                    "invert_right_y" => p.invert_right_y = on,
                    "swap_sticks" => p.swap_sticks = on,
                    _ => {}
                },
            }
        }
        p
    }
}

/// A combo's side as it is written: its names joined by `+`, without
/// spaces or empty names.
pub fn tidy(side: &str) -> String {
    side.split('+').map(str::trim).filter(|n| !n.is_empty()).collect::<Vec<_>>().join("+")
}

/// `%APPDATA%\VIbe\input`.
pub fn folder() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("VIbe").join("input"))
}

/// A profile's file: its name with what a file name cannot hold left out.
pub fn file(name: &str) -> Option<PathBuf> {
    let safe: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).collect();
    let safe = safe.trim();
    (!safe.is_empty()).then(|| folder().map(|f| f.join(format!("{safe}.txt")))).flatten()
}

/// Every profile in the folder, by name.
pub fn load_all() -> Vec<Profile> {
    let Some(dir) = folder() else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut all: Vec<Profile> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            let mut profile = Profile::from_text(&text);
            if profile.name.is_empty() {
                profile.name = p.file_stem()?.to_string_lossy().into_owned();
            }
            Some(profile)
        })
        .collect();
    all.sort_by_key(|p| p.name.to_lowercase());
    all
}

pub fn save(p: &Profile) -> Result<PathBuf, String> {
    let path = file(&p.name).ok_or("a profile needs a name with a letter or digit in it")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, p.to_text()).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Writes a built-in layout where a run reads it: `defaults<kind>.txt`
/// under the profiles' folder, apart from one's own profiles (which
/// [`load_all`] lists and [`prune`] tidies).
pub fn save_default(p: &Profile) -> Result<PathBuf, String> {
    let dir = folder().ok_or("no %APPDATA% folder")?.join("defaults");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.txt", p.kind.word()));
    std::fs::write(&path, p.to_text()).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Removes the profile files whose profile (by the name written in it, or
/// the file's own name) is not one of `names`: one renamed or deleted in the
/// editor. Only `.txt` files of the profiles' own folder.
pub fn prune(names: &[String]) {
    let Some(dir) = folder() else { return };
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if !p.extension().is_some_and(|x| x == "txt") {
            continue;
        }
        let named = std::fs::read_to_string(&p).ok().map(|t| Profile::from_text(&t).name).filter(|n| !n.is_empty());
        let name = named.or_else(|| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_default();
        if !names.contains(&name) {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub fn delete(name: &str) {
    if let Some(path) = file(name) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_reads_back_as_written() {
        let mut p = Profile::keyboard_mouse("Mine");
        p.mouse_sensitivity = 1.75;
        p.mouse_invert_y = true;
        let q = Profile::from_text(&p.to_text());
        assert_eq!(q.name, "Mine");
        assert_eq!(q.kind, Kind::KeyboardMouse);
        assert_eq!(q.keys, p.keys);
        assert!((q.mouse_sensitivity - 1.75).abs() < 1e-6 && q.mouse_invert_y);
        let mut c = Profile::controller("Pad");
        c.buttons[0].1 = "B".into();
        c.buttons[1].1 = "A".into();
        let d = Profile::from_text(&c.to_text());
        assert_eq!(d.kind, Kind::Controller);
        assert_eq!(&d.buttons[..2], &c.buttons[..2]);
    }

    #[test]
    fn combos_read_back_as_written() {
        let mut p = Profile::keyboard_mouse("Combos");
        p.combos.push(("Ctrl + W".into(), "LB+ RB".into()));
        p.combos.push(("".into(), "A".into()));
        let text = p.to_text();
        assert!(text.contains("combo Ctrl+W = LB+RB\r\n"));
        let q = Profile::from_text(&text);
        assert_eq!(q.combos, vec![("Ctrl+W".to_owned(), "LB+RB".to_owned())]);
        let mut c = Profile::controller("Pad");
        c.combos.push(("LB+A".into(), "Y".into()));
        assert_eq!(Profile::from_text(&c.to_text()).combos, c.combos);
        assert!(Profile::keyboard_mouse("x").combos.is_empty());
    }
}
