//! Ported from the older build's input layer (its
//! `gameinput/profile.rs`).
//!
//! Input profiles from the launcher's Controls tab (`VIbe_INPUT_PROFILE`:
//! the path of a profile file). A keyboard and mouse profile builds the
//! title's pad from keys, mouse buttons and the mouse's movement in place of
//! the fixed stand-in layout (`FALLBACK_BUTTONS`); a controller profile
//! remaps the host pads' buttons. Both can set the sticks' dead zones, invert
//! the right stick's up and down, and swap the sticks. Without the switch,
//! or with a file that cannot be read, input is as before.
//!
//! The file is plain text, one `name = value` a line (`#` starts a comment):
//! `kind = keyboard-mouse | controller`, `key <target> = <key>`,
//! `button <from> = <to>`, `mouse = right-stick | left-stick | off`,
//! `mouse_sensitivity`, `mouse_invert_y`, `deadzone_left`, `deadzone_right`,
//! `invert_right_y`, `swap_sticks`, and `combo <inputs> = <targets>` (names
//! joined by `+`): in a keyboard and mouse profile, keys and mouse buttons held
//! together (`combo Ctrl+W = LB+RB`) press every target named; in a controller
//! profile, buttons held together (`combo LB+A = Y`) act as the buttons named
//! instead while they are all held. Nothing here reaches the network.

use std::sync::{LazyLock, Mutex, PoisonError};

use super::{
    A, B, DOWN, KeyState, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, MouseState, PadState, RIGHT,
    RIGHT_SHOULDER, RIGHT_STICK, UP, VIEW, X, Y,
};

/// What a key or mouse button presses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Button(u32),
    LeftTrigger,
    RightTrigger,
    /// A stick (false: left) along an axis (false: x) towards a side.
    Stick { right: bool, y: bool, sign: f32 },
}

/// What presses it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Input {
    /// Virtual keys, any of them (Shift: either one).
    Keys(&'static [u8]),
    Key(u8),
    /// A bit of the mouse's buttons (left, right, middle, 4, 5).
    Mouse(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum MouseTo {
    RightStick,
    LeftStick,
    Off,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Profile {
    controller: bool,
    binds: Vec<(Input, Target)>,
    mouse: MouseTo,
    sensitivity: f32,
    invert_mouse_y: bool,
    /// Controller: each button bit and the bits it presses instead.
    remap: Vec<(u32, u32)>,
    deadzone_left: f32,
    deadzone_right: f32,
    invert_right_y: bool,
    swap_sticks: bool,
    /// Keyboard and mouse: inputs held together and the targets they press.
    chords: Vec<(Vec<Input>, Vec<Target>)>,
    /// Controller: button bits held together and the bits they act as.
    pad_chords: Vec<(u32, u32)>,
}

fn button(name: &str) -> Option<u32> {
    Some(match name {
        "A" => A,
        "B" => B,
        "X" => X,
        "Y" => Y,
        "LB" => LEFT_SHOULDER,
        "RB" => RIGHT_SHOULDER,
        "LS" => LEFT_STICK,
        "RS" => RIGHT_STICK,
        "VIEW" => VIEW,
        "MENU" => MENU,
        "DPAD_UP" => UP,
        "DPAD_DOWN" => DOWN,
        "DPAD_LEFT" => LEFT,
        "DPAD_RIGHT" => RIGHT,
        _ => return None,
    })
}

fn target(name: &str) -> Option<Target> {
    let stick = |right, y, sign| Some(Target::Stick { right, y, sign });
    match name {
        "LT" => Some(Target::LeftTrigger),
        "RT" => Some(Target::RightTrigger),
        "LS_UP" => stick(false, true, 1.0),
        "LS_DOWN" => stick(false, true, -1.0),
        "LS_LEFT" => stick(false, false, -1.0),
        "LS_RIGHT" => stick(false, false, 1.0),
        "RS_UP" => stick(true, true, 1.0),
        "RS_DOWN" => stick(true, true, -1.0),
        "RS_LEFT" => stick(true, false, -1.0),
        "RS_RIGHT" => stick(true, false, 1.0),
        b => button(b).map(Target::Button),
    }
}

/// A key's name as the Controls tab writes it. F1 and F3 are the layer's own.
fn input(name: &str) -> Option<Input> {
    Some(match name {
        "MouseLeft" => Input::Mouse(0x1),
        "MouseRight" => Input::Mouse(0x2),
        "MouseMiddle" => Input::Mouse(0x4),
        "Mouse4" => Input::Mouse(0x8),
        "Mouse5" => Input::Mouse(0x10),
        "Space" => Input::Key(0x20),
        "Enter" => Input::Key(0x0D),
        "Escape" => Input::Key(0x1B),
        "Tab" => Input::Key(0x09),
        "Backspace" => Input::Key(0x08),
        // The host reports left and right modifiers; scripted keys may say either.
        "Shift" => Input::Keys(&[0xA0, 0xA1, 0x10]),
        "Ctrl" => Input::Keys(&[0xA2, 0xA3, 0x11]),
        "Alt" => Input::Keys(&[0xA4, 0xA5, 0x12]),
        "CapsLock" => Input::Key(0x14),
        "Up" => Input::Key(0x26),
        "Down" => Input::Key(0x28),
        "Left" => Input::Key(0x25),
        "Right" => Input::Key(0x27),
        f if f.len() >= 2 && f.starts_with('F') => {
            let n: u8 = f[1..].parse().ok()?;
            if !(1..=12).contains(&n) || n == 1 || n == 3 {
                return None;
            }
            Input::Key(0x6F + n)
        }
        k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => {
            Input::Key(k.as_bytes()[0].to_ascii_uppercase())
        }
        _ => return None,
    })
}

impl Profile {
    pub(super) fn parse(text: &str) -> Profile {
        let mut p = Profile {
            controller: false,
            binds: Vec::new(),
            mouse: MouseTo::Off,
            sensitivity: 1.0,
            invert_mouse_y: false,
            remap: Vec::new(),
            deadzone_left: 0.0,
            deadzone_right: 0.0,
            invert_right_y: false,
            swap_sticks: false,
            chords: Vec::new(),
            pad_chords: Vec::new(),
        };
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((left, value)) = line.split_once('=') else { continue };
            let (left, value) = (left.trim(), value.trim());
            let num = |d: f32| value.parse::<f32>().ok().filter(|v| v.is_finite()).unwrap_or(d);
            let on = value == "1";
            match left.split_once(' ') {
                Some(("key", t)) => {
                    if let (Some(i), Some(t)) = (input(value), target(t.trim())) {
                        p.binds.push((i, t));
                    }
                }
                Some(("combo", inputs)) => {
                    let names = |side: &str| -> Vec<String> {
                        side.split('+').map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned).collect()
                    };
                    let (from, to) = (names(inputs), names(value));
                    if from.is_empty() || to.is_empty() {
                        continue;
                    }
                    // Keyboard form: every name known, or the combo is left out.
                    let keys: Option<Vec<Input>> = from.iter().map(|n| input(n)).collect();
                    let targets: Option<Vec<Target>> = to.iter().map(|n| target(n)).collect();
                    if let (Some(k), Some(t)) = (keys, targets) {
                        p.chords.push((k, t));
                    }
                    // Controller form: buttons only.
                    let bits = |list: &[String]| -> Option<u32> { list.iter().map(|n| button(n)).try_fold(0, |acc, b| Some(acc | b?)) };
                    if let (Some(f), Some(t)) = (bits(&from), bits(&to)) {
                        p.pad_chords.push((f, t));
                    }
                }
                Some(("button", from)) => {
                    if let (Some(f), Some(t)) = (button(from.trim()), button(value)) {
                        p.remap.retain(|(b, _)| *b != f);
                        p.remap.push((f, t));
                    }
                }
                _ => match left {
                    "kind" => p.controller = value == "controller",
                    "mouse" => {
                        p.mouse = match value {
                            "right-stick" => MouseTo::RightStick,
                            "left-stick" => MouseTo::LeftStick,
                            _ => MouseTo::Off,
                        }
                    }
                    "mouse_sensitivity" => p.sensitivity = num(1.0).clamp(0.05, 10.0),
                    "mouse_invert_y" => p.invert_mouse_y = on,
                    "deadzone_left" => p.deadzone_left = num(0.0).clamp(0.0, 0.9),
                    "deadzone_right" => p.deadzone_right = num(0.0).clamp(0.0, 0.9),
                    "invert_right_y" => p.invert_right_y = on,
                    "swap_sticks" => p.swap_sticks = on,
                    _ => {}
                },
            }
        }
        if p.controller {
            p.binds.clear();
            p.chords.clear();
            p.mouse = MouseTo::Off;
        } else {
            p.remap.clear();
            p.pad_chords.clear();
        }
        p
    }

    /// The host pad as the profile has it: buttons remapped (controller
    /// profiles), then the sticks.
    fn adjust(&self, mut pad: PadState) -> PadState {
        // Buttons held together that act as others: theirs go, the others
        // come, and are not remapped again.
        let mut raw = pad.buttons;
        let mut chorded = 0;
        for &(from, to) in &self.pad_chords {
            if from != 0 && raw & from == from {
                raw &= !from;
                chorded |= to;
            }
        }
        if !self.remap.is_empty() {
            let mut buttons = 0;
            for bit in (0..16).map(|n| 1u32 << n).filter(|b| raw & b != 0) {
                buttons |= self.remap.iter().find(|(f, _)| *f == bit).map_or(bit, |(_, t)| *t);
            }
            raw = buttons;
        }
        pad.buttons = raw | chorded;
        self.sticks(pad)
    }

    fn sticks(&self, mut pad: PadState) -> PadState {
        (pad.left_x, pad.left_y) = dead_zone(pad.left_x, pad.left_y, self.deadzone_left);
        (pad.right_x, pad.right_y) = dead_zone(pad.right_x, pad.right_y, self.deadzone_right);
        if self.invert_right_y {
            pad.right_y = -pad.right_y;
        }
        if self.swap_sticks {
            (pad.left_x, pad.left_y, pad.right_x, pad.right_y) = (pad.right_x, pad.right_y, pad.left_x, pad.left_y);
        }
        pad
    }

    /// The keyboard and mouse pad: keys and mouse buttons, and the mouse's
    /// motion `(dx, dy)` (already smoothed) on its stick.
    fn keyboard_pad(&self, keys: &[KeyState], mouse_buttons: u32, motion: (f32, f32)) -> PadState {
        let held = |i: Input| match i {
            Input::Key(vk) => keys.iter().any(|k| k.virtual_key == vk),
            Input::Keys(vks) => keys.iter().any(|k| vks.contains(&k.virtual_key)),
            Input::Mouse(bit) => mouse_buttons & bit != 0,
        };
        let mut pad = PadState::default();
        let chorded = self.chords.iter().filter(|(inputs, _)| inputs.iter().all(|i| held(*i))).flat_map(|(_, t)| t.iter().copied());
        let bound = self.binds.iter().filter(|(i, _)| held(*i)).map(|&(_, t)| t);
        for t in bound.chain(chorded) {
            match t {
                Target::Button(b) => pad.buttons |= b,
                Target::LeftTrigger => pad.left_trigger = 1.0,
                Target::RightTrigger => pad.right_trigger = 1.0,
                Target::Stick { right, y, sign } => {
                    let axis = match (right, y) {
                        (false, false) => &mut pad.left_x,
                        (false, true) => &mut pad.left_y,
                        (true, false) => &mut pad.right_x,
                        (true, true) => &mut pad.right_y,
                    };
                    *axis += sign;
                }
            }
        }
        let (mx, my) = motion;
        // Screen y grows downwards; a stick's up is positive.
        let my = if self.invert_mouse_y { my } else { -my };
        match self.mouse {
            MouseTo::RightStick => {
                pad.right_x += mx;
                pad.right_y += my;
            }
            MouseTo::LeftStick => {
                pad.left_x += mx;
                pad.left_y += my;
            }
            MouseTo::Off => {}
        }
        for v in [&mut pad.left_x, &mut pad.left_y, &mut pad.right_x, &mut pad.right_y] {
            *v = v.clamp(-1.0, 1.0);
        }
        pad
    }
}

/// A stick's reading with a round dead zone, the rest rescaled to reach 1.
fn dead_zone(x: f32, y: f32, zone: f32) -> (f32, f32) {
    let length = (x * x + y * y).sqrt();
    if zone <= 0.0 || length == 0.0 {
        return (x, y);
    }
    if length <= zone {
        return (0.0, 0.0);
    }
    let scale = ((length - zone) / (1.0 - zone)).min(1.0) / length;
    (x * scale, y * scale)
}

/// Mouse counts per poll (8 ms) that push the stick all the way, at
/// sensitivity 1: about 2500 counts a second.
const FULL_TILT: f32 = 20.0;
/// How much of the stick's last value a poll keeps: the title reads a frame
/// at a time, so a flick has to last more than one 8 ms poll to be seen.
const KEEP: f32 = 0.7;

/// A profile in use and the mouse's motion so far.
pub(super) struct Active {
    profile: Profile,
    last: Option<(i64, i64)>,
    motion: (f32, f32),
}

impl Active {
    pub(super) fn new(profile: Profile) -> Active {
        Active { profile, last: None, motion: (0.0, 0.0) }
    }

    /// The pad that stands in for the keyboard, or `None` for a controller
    /// profile (the fixed stand-in stays).
    pub(super) fn keyboard(&mut self, keys: &[KeyState], mouse: Option<&MouseState>) -> Option<PadState> {
        if self.profile.controller {
            return None;
        }
        let (dx, dy, buttons) = match (mouse, self.last) {
            (Some(m), Some((x, y))) => (m.position_x - x, m.position_y - y, m.buttons),
            (Some(m), None) => (0, 0, m.buttons),
            (None, _) => (0, 0, 0),
        };
        self.last = mouse.map(|m| (m.position_x, m.position_y));
        let push = |d: i64, kept: f32| {
            let now = (d as f32 * self.profile.sensitivity / FULL_TILT).clamp(-1.0, 1.0);
            let v = kept * KEEP + now * (1.0 - KEEP);
            if v.abs() < 0.002 { 0.0 } else { v }
        };
        self.motion = (push(dx, self.motion.0), push(dy, self.motion.1));
        Some(self.profile.keyboard_pad(keys, buttons, self.motion))
    }

    /// A host pad as the profile has it.
    pub(super) fn pad(&self, pad: PadState) -> PadState {
        self.profile.adjust(pad)
    }
}

/// The profile `VIbe_INPUT_PROFILE` names, read once.
pub(super) static ACTIVE: LazyLock<Option<Mutex<Active>>> = LazyLock::new(|| {
    let path = std::env::var_os("VIbe_INPUT_PROFILE")?;
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let profile = Profile::parse(&text);
            tracing::info!(path = %std::path::Path::new(&path).display(), ?profile, "input profile");
            Some(Mutex::new(Active::new(profile)))
        }
        Err(e) => {
            tracing::warn!(path = %std::path::Path::new(&path).display(), %e, "input profile not read; input as without one");
            None
        }
    }
});

/// Runs `f` on the profile in use, if there is one.
pub(super) fn with<T>(f: impl FnOnce(&mut Active) -> T) -> Option<T> {
    let active = ACTIVE.as_ref()?;
    Some(f(&mut active.lock().unwrap_or_else(PoisonError::into_inner)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(vk: u8) -> KeyState {
        KeyState { virtual_key: vk, ..Default::default() }
    }

    const KM: &str = "kind = keyboard-mouse\r\nkey LS_UP = W\r\nkey LS_LEFT = A\r\nkey A = Space\r\n\
                      key LS = Shift\r\nkey RT = MouseLeft\r\nkey LT = MouseRight\r\nmouse = right-stick\r\n\
                      mouse_sensitivity = 1.00\r\nmouse_invert_y = 0\r\n";

    #[test]
    fn keys_and_mouse_buttons_press_their_targets() {
        let p = Profile::parse(KM);
        let pad = p.keyboard_pad(&[key(b'W'), key(b'A'), key(0x20), key(0xA1)], 0x1, (0.0, 0.0));
        assert_eq!(pad.left_y, 1.0);
        assert_eq!(pad.left_x, -1.0);
        assert_eq!(pad.buttons, A | LEFT_STICK);
        assert_eq!((pad.right_trigger, pad.left_trigger), (1.0, 0.0));
    }

    #[test]
    fn mouse_motion_moves_the_camera_stick_and_fades() {
        let mut a = Active::new(Profile::parse(KM));
        let at = |x, y| MouseState { position_x: x, position_y: y, ..Default::default() };
        assert_eq!(a.keyboard(&[], Some(&at(0, 0))).unwrap().right_x, 0.0);
        let moved = a.keyboard(&[], Some(&at(20, -20))).unwrap();
        assert!(moved.right_x > 0.0 && moved.right_y > 0.0, "{moved:?}");
        let mut still = moved;
        for _ in 0..40 {
            still = a.keyboard(&[], Some(&at(20, -20))).unwrap();
        }
        assert_eq!((still.right_x, still.right_y), (0.0, 0.0));
    }

    #[test]
    fn controller_profiles_remap_and_shape_the_sticks() {
        let p = Profile::parse(
            "kind = controller\nbutton A = B\nbutton B = A\ndeadzone_left = 0.20\ninvert_right_y = 1\nswap_sticks = 0\n",
        );
        let pad = p.adjust(PadState { buttons: A | X, left_x: 0.1, right_y: 0.5, ..Default::default() });
        assert_eq!(pad.buttons, B | X);
        assert_eq!(pad.left_x, 0.0);
        assert_eq!(pad.right_y, -0.5);
        let swapped = Profile::parse("kind = controller\nswap_sticks = 1\n")
            .adjust(PadState { left_x: 0.3, right_y: -0.4, ..Default::default() });
        assert_eq!((swapped.left_y, swapped.right_x), (-0.4, 0.3));
    }

    #[test]
    fn keys_held_together_press_every_target_of_their_combo() {
        let p = Profile::parse("kind = keyboard-mouse\ncombo Ctrl + W = LB+RB+LT\ncombo Q+Nope = A\n");
        assert_eq!(p.chords.len(), 1, "a combo with an unknown name is left out");
        let alone = p.keyboard_pad(&[key(b'W')], 0, (0.0, 0.0));
        assert_eq!(alone.buttons, 0);
        let both = p.keyboard_pad(&[key(0xA2), key(b'W')], 0, (0.0, 0.0));
        assert_eq!(both.buttons, LEFT_SHOULDER | RIGHT_SHOULDER);
        assert_eq!(both.left_trigger, 1.0);
        let mouse = Profile::parse("combo MouseLeft+MouseRight = Y\n").keyboard_pad(&[], 0x3, (0.0, 0.0));
        assert_eq!(mouse.buttons, Y);
    }

    #[test]
    fn buttons_held_together_act_as_their_combo() {
        let p = Profile::parse("kind = controller\nbutton X = B\ncombo LB+A = Y\n");
        assert_eq!(p.adjust(PadState { buttons: LEFT_SHOULDER | A | X, ..Default::default() }).buttons, Y | B);
        assert_eq!(p.adjust(PadState { buttons: A, ..Default::default() }).buttons, A);
        let k = Profile::parse("kind = keyboard-mouse\ncombo LB+A = Y\n");
        assert!(k.pad_chords.is_empty(), "keyboard profiles leave the pads' buttons alone");
    }

    #[test]
    fn unknown_names_and_the_layers_own_keys_are_ignored() {
        let p = Profile::parse("key A = F1\nkey B = F3\nkey X = Nope\nkey NOPE = W\nkey Y = F2\n");
        assert_eq!(p.binds, vec![(Input::Key(0x71), Target::Button(Y))]);
    }
}
