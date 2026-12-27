//! Panels of ours over the picture (`docs/PC_RENDER.md`, "Panels"): how the game runs (F9) and the player's settings (F10).
//!
//! A thread of its own has them. It hears the keys from the window, reads the pads while the menu is open, does what the player wants, and paints a
//! panel anew when something on it has changed. The renderer asks with every picture what lies over it: a look at one number as long as nothing does.
pub(crate) mod controls;
mod figures;
mod groups;
mod hud;
mod load;
mod menu;
mod page;
mod paint;
mod sprite;
pub(crate) mod waiting;

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::*};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use VIbe_input::{mnk, pad};
use VIbe_game::settings::{Setting, Target};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VSC_TO_VK_EX, MapVirtualKeyW};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, HTCLIENT, IDC_ARROW, LoadCursorW, SetCursor, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_SETCURSOR, WM_SYSCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::{render, settings};
use figures::Figures;
use load::Load;
use menu::{Act, Counts, Do, Head, Is, Item, Leaf, Look, Menu, Mouse, Runs};

/// A panel as it lies over a picture.
pub(crate) struct Pane {
    /// Its upper left corner in the picture.
    pub(crate) at: [u32; 2],
    pub(crate) size: [u32; 2],
    /// Row by row: blue in the lowest byte, green, red, and how much it covers. The colours are multiplied by that.
    pub(crate) texels: Vec<u32>,
}

/// The menu is open.
static OPEN: AtomicBool = AtomicBool::new(false);
/// How much there is of the figures: none, how fast the game runs, all.
static FIGURES: AtomicU8 = AtomicU8::new(0);
/// The size of the pictures the panels lie over: width, height.
static PICTURE: AtomicU64 = AtomicU64::new(0);
/// Something lies over them.
static ANY: AtomicBool = AtomicBool::new(false);
/// The menu waits for a key or a mouse button, whichever it is.
static LISTENS: AtomicBool = AtomicBool::new(false);
/// Where the mouse went last, if the thread has not looked yet: the button is held, and the place in the picture (parts of its size).
static MOVED: Mutex<Option<([f32; 2], bool)>> = Mutex::new(None);
static PANES: Mutex<Vec<Arc<Pane>>> = Mutex::new(Vec::new());
static THREAD: OnceLock<Sender<Event>> = OnceLock::new();
/// When the panels began, which is when the game did.
static BEGAN: OnceLock<Instant> = OnceLock::new();

/// What the thread hears of.
enum Event {
    /// The menu was opened or closed, there are more or fewer figures, or the picture has another size.
    Changed,
    /// A key went down while the menu is open; again and again as long as it is held.
    Key { vk: u8, again: bool },
    /// The mouse went somewhere: [`MOVED`].
    Moved,
    /// It did something else, at this place of the picture (parts of its size).
    Mouse { at: [f32; 2], what: Mouse },
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn tell(event: Event) {
    if let Some(thread) = THREAD.get() {
        let _ = thread.send(event);
    }
}

/// Begins the thread that has the panels. Without it there are none, and the game runs as well.
pub fn install() {
    BEGAN.get_or_init(Instant::now);
    let (say, heard) = channel();
    match std::thread::Builder::new().name("pc-panels".into()).spawn(move || Panels::default().run(&heard)) {
        Ok(_) => _ = THREAD.set(say),
        Err(e) => tracing::warn!("panels: there are none: {e}"),
    }
    let begins = std::env::var("VIbe_PERF_OVERLAY").unwrap_or_default();
    let figures = match begins.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => 0,
        "mini" | "small" | "simple" => 1,
        _ => 2,
    };
    FIGURES.store(figures, Relaxed);
    if figures > 0 {
        tell(Event::Changed);
    }
}

/// The menu is open: pads, keys and the mouse are its own.
pub fn open() -> bool {
    OPEN.load(Relaxed)
}

/// What lies over a picture of this size.
pub(crate) fn over(size: [u32; 2]) -> Vec<Arc<Pane>> {
    let picture = u64::from(size[0]) << 32 | u64::from(size[1]);
    if PICTURE.load(Relaxed) != picture {
        PICTURE.store(picture, Relaxed);
        tell(Event::Changed);
    }
    if ANY.load(Acquire) { lock(&PANES).clone() } else { Vec::new() }
}

/// Whom a message for the game's window is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum For {
    /// The game and Windows.
    Windows,
    /// It belongs to a panel, and nothing comes of it.
    Nobody,
    /// More or fewer figures.
    Figures,
    /// The menu opens or closes.
    Opening,
    /// A key that went down for the menu.
    Menu,
}

/// ... with the menu `open` or not.
fn meant(message: u32, wparam: usize, lparam: isize, open: bool) -> For {
    const ALT: isize = 1 << 29;
    const F4: usize = 0x73;
    const F9: usize = 0x78;
    const F10: usize = 0x79;
    match (wparam, message) {
        (F9 | F10, WM_KEYUP | WM_SYSKEYUP) => For::Nobody,
        (F9, WM_KEYDOWN | WM_SYSKEYDOWN) => For::Figures,
        (F10, WM_KEYDOWN | WM_SYSKEYDOWN) => For::Opening,
        // (Windows closes the window for it, and that ends the game.)
        (F4, WM_SYSKEYDOWN) if lparam & ALT != 0 => For::Windows,
        (_, WM_KEYUP | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR) if open => For::Nobody,
        (_, WM_KEYDOWN | WM_SYSKEYDOWN) if open => For::Menu,
        _ => For::Windows,
    }
}

/// What the mouse does over the open menu. True: nobody else hears of it. (The others are to know which buttons are up again.)
fn mouse(window: HWND, message: u32, wparam: usize, lparam: isize) -> bool {
    const LEFT_HELD: usize = 1;
    if message == WM_SETCURSOR {
        let inside = lparam as u32 & 0xffff == HTCLIENT;
        if inside {
            // SAFETY: plain calls on the window's thread; the cursor is the system's.
            unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW)) };
        }
        return inside;
    }
    if LISTENS.load(Relaxed) {
        return false;
    }
    // (The place of the wheel's message is one on the screen; nobody asks for it.)
    let what = match message {
        WM_MOUSEWHEEL => Mouse::Wheel(-f32::from((wparam >> 16) as u16 as i16) / 120.0),
        WM_MOUSEMOVE => Mouse::Moves { held: wparam & LEFT_HELD != 0 },
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => Mouse::Down,
        WM_LBUTTONUP => Mouse::Up,
        _ => return false,
    };
    let mut room = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: a plain question about the game's window, with room for the answer.
    if unsafe { GetClientRect(window, &mut room) } == 0 || room.right <= 0 || room.bottom <= 0 {
        return false;
    }
    let part = |n: isize, of: i32| f32::from(n as u16 as i16) / of as f32;
    let at = [part(lparam, room.right), part(lparam >> 16, room.bottom)];
    if let Mouse::Moves { held } = what {
        // (The thread paints for some of them and passes over the others.)
        if lock(&MOVED).replace((at, held)).is_none() {
            tell(Event::Moved);
        }
        return false;
    }
    tell(Event::Mouse { at, what });
    what != Mouse::Up
}

/// A message for the game's window. True: it was for a panel, and Windows has nothing more to do with it.
pub(crate) fn message(window: HWND, message: u32, wparam: usize, lparam: isize) -> bool {
    const STILL_DOWN: isize = 1 << 30;
    if THREAD.get().is_none() {
        return false;
    }
    if open() && mouse(window, message, wparam, lparam) {
        return true;
    }
    let again = lparam & STILL_DOWN != 0;
    match meant(message, wparam, lparam, open()) {
        For::Windows => return false,
        For::Figures if !again => {
            FIGURES.store((FIGURES.load(Relaxed) + 1) % 3, Relaxed);
            tell(Event::Changed);
        }
        For::Opening if !again => {
            OPEN.fetch_xor(true, Relaxed);
            tell(Event::Changed);
        }
        For::Menu => tell(Event::Key { vk: which(wparam, lparam), again }),
        For::Nobody | For::Figures | For::Opening => {}
    }
    true
}

/// The key that went down: of those there are two of, which one.
fn which(wparam: usize, lparam: isize) -> u8 {
    const EXTENDED: isize = 1 << 24;
    const SHIFT: usize = 0x10;
    const CONTROL: usize = 0x11;
    const ALT: usize = 0x12;
    let right = lparam & EXTENDED != 0;
    match wparam {
        // SAFETY: a plain question.
        SHIFT => match unsafe { MapVirtualKeyW((lparam >> 16 & 0xff) as u32, MAPVK_VSC_TO_VK_EX) } {
            0xa1 => 0xa1,
            _ => 0xa0,
        },
        CONTROL => 0xa2 + u8::from(right),
        ALT => 0xa4 + u8::from(right),
        other => other as u8,
    }
}

/// What a key wants of the menu. (Held down, only the ones that go somewhere do it again.)
fn wanted(vk: u8, again: bool) -> Option<Do> {
    let what = match vk {
        0x26 => Do::Up,
        0x28 => Do::Down,
        0x25 => Do::Left,
        0x27 => Do::Right,
        0x0d => Do::Enter,
        0x1b => Do::Back,
        0x21 => Do::LeafBefore,
        0x22 | 0x09 => Do::LeafAfter,
        0x2e => Do::Usual,
        _ => return None,
    };
    (!again || matches!(what, Do::Up | Do::Down | Do::Left | Do::Right)).then_some(what)
}

/// The pads as the menu uses them: what goes down counts, and a direction that is held counts again and again.
#[derive(Default)]
struct Pads {
    held: Option<u32>,
    again: Option<(u32, Instant)>,
}

impl Pads {
    const DIRECTIONS: u32 = pad::UP | pad::DOWN | pad::LEFT | pad::RIGHT;
    const FIRST: Duration = Duration::from_millis(350);
    const EVERY: Duration = Duration::from_millis(90);

    /// The buttons that are pressed; the left stick is the four of the cross as well.
    fn buttons(now: &pad::PadState) -> u32 {
        let far = |v: f32, less: u32, more: u32| match v {
            ..=-0.6 => less,
            0.6.. => more,
            _ => 0,
        };
        now.buttons | far(now.left_y, pad::DOWN, pad::UP) | far(now.left_x, pad::LEFT, pad::RIGHT)
    }

    fn read(&mut self, buttons: u32, now: Instant) -> Option<Do> {
        // (What is held while the menu opens was meant for the game.)
        let before = self.held.replace(buttons).unwrap_or(buttons);
        let new = buttons & !before;
        let mut what = new;
        if new & Self::DIRECTIONS != 0 {
            self.again = Some((new & Self::DIRECTIONS, now + Self::FIRST));
        } else if let Some((which, at)) = self.again {
            if buttons & which == 0 {
                self.again = None;
            } else if now >= at {
                self.again = Some((which, now + Self::EVERY));
                what |= which;
            }
        }
        let all = [
            (pad::UP, Do::Up),
            (pad::DOWN, Do::Down),
            (pad::LEFT, Do::Left),
            (pad::RIGHT, Do::Right),
            (pad::A, Do::Enter),
            (pad::B, Do::Back),
            (pad::X, Do::Usual),
            (pad::LEFT_SHOULDER, Do::LeafBefore),
            (pad::RIGHT_SHOULDER, Do::LeafAfter),
        ];
        all.iter().find(|(button, _)| what & button != 0).map(|&(_, what)| what)
    }
}

/// All settings as the menu shows them: the pages and groups of [`groups::TABS`], and behind them whatever has no place there.
fn leaves() -> Vec<Leaf> {
    let options = settings::shown().iter().map(item).collect();
    arrange(options, controls::items())
}

fn arrange(options: Vec<Item>, controls: Vec<Item>) -> Vec<Leaf> {
    const NOTE: &str = "Console settings that were never tested on PC. Some do nothing, and some can break the picture.";
    let mut left: [Vec<Item>; 2] = [options, controls];
    let mut leaves = Vec::new();
    for (page, tab) in groups::TABS.iter().enumerate() {
        let (mut heads, mut items) = (Vec::new(), Vec::new());
        for group in tab.groups {
            if page == groups::ADVANCED && group.title == groups::OVERRIDES {
                heads.push(Head { before: items.len(), title: "Engine overrides", note: Some(NOTE), major: true });
            }
            let before = items.len();
            for &(key, name) in group.keys {
                let found = left.iter_mut().find_map(|of| of.iter().position(|item| item.key == key).map(|at| of.remove(at)));
                items.extend(found.map(|item| if name.is_empty() { item } else { Item { label: name, ..item } }));
            }
            if items.len() > before {
                heads.push(Head { before, title: group.title, note: None, major: false });
            }
        }
        let rest = match page {
            groups::ADVANCED => std::mem::take(&mut left[0]),
            groups::KEYS => std::mem::take(&mut left[1]),
            _ => Vec::new(),
        };
        if !rest.is_empty() {
            heads.push(Head { before: items.len(), title: "More", note: None, major: false });
            items.extend(rest);
        }
        leaves.push(Leaf { name: tab.name, heads, items });
    }
    leaves
}

/// What the menu says of an option. (The table is the earlier program's, too, and tells of its upscalers.)
fn about(of: &Setting) -> &'static str {
    match of.target {
        Target::UpscalerScale => "How much of the picture is drawn before DLSS, FSR or XeSS makes it whole: less is faster, native is all of it (DLAA). The game's own upscaler does not go by it.",
        Target::RayReconstruction => "NVIDIA's model takes the noise out of reflections, shadows and light while it makes the picture large, in the place of DLSS. It works only while DLSS is the upscaler and needs nvngx_dlssd.dll. It has to be on when the game starts: PLAY.cmd asks for it every time.",
        _ => of.about,
    }
}

fn item(o: &settings::Shown) -> Item {
    use VIbe_game::settings::When;
    let of = o.def;
    // (What it is if it is left alone may be one of its choices, something else, or known to the engine only.)
    let usual = of.choices.iter().position(|c| c.text == o.usual).map(|at| at + 1);
    let first = if o.usual.is_empty() { "Game".into() } else { groups::called(of, &o.usual) };
    let is = match &o.fixed {
        Some((value, by)) => Is::Fixed { value: groups::called(of, value), by },
        None => {
            let all = std::iter::once(first.clone()).chain(of.choices.iter().map(|c| groups::called(of, c.text))).collect();
            Is::One { of: all, at: o.pick.map_or(0, |pick| pick + 1) }
        }
    };
    let steps: Vec<usize> = usual.is_none().then_some(0).into_iter().chain(groups::order(of).into_iter().filter(|&at| usual == Some(at + 1) || o.pick == Some(at) || settings::offered(of, at)).map(|at| at + 1)).collect();
    let look = match of.choices {
        [off, on] if usual.is_some() && (off.text, on.text) == ("off", "on") => Look::Switch,
        _ if groups::is_slider(of.key) => Look::Slider,
        _ => Look::Steps,
    };
    let counts = match of.when {
        When::Now => Counts::Now,
        When::Reset => Counts::Anew,
        When::Start(_) => Counts::NextStart,
    };
    Item { key: of.key, label: of.label, about: about(of).into(), counts, look, alone: true, usual, steps, first, is }
}

/// What the thread has.
#[derive(Default)]
struct Panels {
    menu: Option<Menu>,
    pads: Pads,
    /// The figures: how much of them is painted, and when they are painted anew.
    figures: u8,
    load: Option<Load>,
    next: Option<Instant>,
    /// What the top of the menu says of the game, and when it is looked at again.
    runs: (Runs, Option<Instant>),
    /// The menu as it was painted last.
    shown: Option<VIbe_overlay::SettingsView>,
    /// The panels as they were painted last: the menu, the figures.
    painted: [Option<Arc<Pane>>; 2],
    /// The size of the picture they were painted for.
    picture: [u32; 2],
}

impl Panels {
    /// How often the pads are read while the menu is open.
    const PADS: Duration = Duration::from_millis(12);
    /// How often there are new figures.
    const FIGURES: Duration = Duration::from_millis(250);
    /// ... and at the top of the menu.
    const RUNS: Duration = Duration::from_millis(500);
    /// How much a panel covers of the picture (percent), as VIbe has it.
    const OPACITY: u32 = 80;

    fn run(mut self, heard: &Receiver<Event>) {
        loop {
            let event = if self.menu.is_some() {
                heard.recv_timeout(Self::PADS)
            } else if let Some(next) = self.next {
                heard.recv_timeout(next.saturating_duration_since(Instant::now()))
            } else {
                heard.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            let event = match event {
                Ok(event) => Some(event),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            self.turn(event, Instant::now());
        }
    }

    fn turn(&mut self, event: Option<Event>, now: Instant) {
        let packed = PICTURE.load(Relaxed);
        let picture = [(packed >> 32) as u32, packed as u32];
        let another = std::mem::replace(&mut self.picture, picture) != picture;
        let figures = FIGURES.load(Relaxed);
        let mut menu_changed = another;
        if open() && self.menu.is_none() {
            let mut menu = Menu::new(leaves());
            if let Some(first) = settings::trouble().or_else(|| mnk::trouble().into_iter().next()) {
                menu.tells(first);
            }
            lock(&MOVED).take();
            self.menu = Some(menu);
            self.pads = Pads::default();
            menu_changed = true;
        }
        if let Some(menu) = &mut self.menu {
            let mut acts = Vec::new();
            if !open() {
                // (The key that closes it ends what was begun.)
                acts.extend(menu.settle());
                acts.push(Act::Close);
            }
            let mouse = match event {
                Some(Event::Moved) => lock(&MOVED).take().map(|(at, held)| (at, Mouse::Moves { held })),
                Some(Event::Mouse { at, what }) => Some((at, what)),
                _ => None,
            };
            if let (Some((at, what)), Some(view), Some(pane), Some(scale)) =
                (mouse, &self.shown, &self.painted[0], figures::fits_settings(picture))
            {
                let [x, y] = std::array::from_fn(|i| (at[i] * picture[i] as f32 - pane.at[i] as f32) / scale);
                acts.extend(menu.mouse(view, VIbe_overlay::Point::new(x, y), what, now));
                menu_changed = true;
            }
            match event {
                Some(Event::Key { vk, again }) if menu.listens() => {
                    if !again {
                        acts.extend(menu.heard(vk));
                    }
                }
                Some(Event::Key { vk, again }) => {
                    if let Some(what) = wanted(vk, again) {
                        acts.extend(menu.act(what, now));
                        menu_changed = true;
                    }
                }
                _ => {}
            }
            if menu.listens() {
                acts.extend(mnk::take_rebind_mouse_vk().map(|vk| menu.heard(vk)).unwrap_or_default());
            }
            if let Some(what) = self.pads.read(Pads::buttons(&VIbe_input::pads_now()), now) {
                // (No button of a pad can be a key.)
                let what = if menu.listens() { menu.heard(0x1b) } else { menu.act(what, now) };
                acts.extend(what);
                menu_changed = true;
            }
            acts.extend(menu.due(now));
            menu_changed |= !acts.is_empty();
            let closes = acts.contains(&Act::Close);
            for act in acts {
                done(menu, act);
            }
            if closes {
                mnk::set_capturing_rebind(false);
                LISTENS.store(false, Relaxed);
                OPEN.store(false, Relaxed);
                self.menu = None;
            }
        }
        if self.menu.is_none() {
            (self.runs, self.shown) = Default::default();
        } else if self.runs.1.is_none_or(|next| now >= next) {
            let numbers = self.numbers(now);
            let memory = numbers.card_memory.map(|[used, budget]| VIbe_overlay::Vram { used, budget, ..Default::default() });
            self.runs = (Runs { fps: numbers.rate(), limiter: numbers.limiter(), memory }, Some(now + Self::RUNS));
            menu_changed = true;
        }
        let figures_due = figures > 0 && (another || figures != self.figures || self.next.is_none_or(|next| now >= next));
        if !menu_changed && !figures_due && figures == self.figures {
            return;
        }
        self.figures = figures;
        if picture[0] == 0 {
            return;
        }
        if menu_changed {
            let view = self.menu.as_mut().map(|menu| menu.view(&self.runs.0));
            if another || view != self.shown {
                self.painted[0] = view.as_ref().and_then(|view| self.paint(view));
                self.shown = view;
            } else if view.is_none() {
                self.painted[0] = None;
            } else if !figures_due && figures == self.figures {
                return;
            }
        }
        if figures == 0 {
            (self.painted[1], self.next) = (None, None);
            if self.menu.is_none() {
                self.load = None;
            }
        } else if figures_due {
            self.next = Some(now + Self::FIGURES);
            let all = figures == 2;
            let numbers = self.numbers(now);
            self.painted[1] = self.counter(&numbers, all);
        }
        let panes: Vec<_> = self.painted.iter().rev().flatten().cloned().collect();
        let any = !panes.is_empty();
        *lock(&PANES) = panes;
        ANY.store(any, Release);
    }

    /// How the game runs, now.
    fn numbers(&mut self, now: Instant) -> Figures {
        let mut numbers = Figures::of_frames(&render::frames::last_minute());
        numbers.shown = render::generator::shown_for_one();
        numbers.sizes = crate::upscaler::sizes();
        numbers.cap = render::most_frames();
        numbers.runs = now.saturating_duration_since(*BEGAN.get_or_init(|| now));
        self.load.get_or_insert_with(Load::default).fill(&mut numbers, now);
        numbers
    }

    /// The figures in their corner: the small card, or all of them.
    fn counter(&self, numbers: &Figures, all: bool) -> Option<Arc<Pane>> {
        let theme = theme();
        let wanted = settings::panel_scale();
        let [width, height] = self.picture;
        let (picture, inset) = if all {
            let view = numbers.whole();
            let (scale, inset) = figures::fits(view.size(), self.picture, wanted)?;
            (view.draw_with_opacity(theme, scale, Self::OPACITY), inset)
        } else {
            let at = hud::DrawFor { height, percent: 100.0 * wanted, opacity: Self::OPACITY };
            (numbers.small(theme, at), (11.0 * height as f32 / 720.0).round() as u32)
        };
        let size = [picture.width, picture.height];
        if size[0] + inset > width || size[1] + inset > height {
            return None;
        }
        Some(pane(&picture, [if settings::panel_left() { inset } else { width - size[0] - inset }, inset]))
    }

    /// The menu for the picture as it is, in the middle.
    fn paint(&self, view: &VIbe_overlay::SettingsView) -> Option<Arc<Pane>> {
        let picture = view.draw_with_opacity(theme(), figures::fits_settings(self.picture)?, Self::OPACITY);
        let free = [self.picture[0].checked_sub(picture.width)?, self.picture[1].checked_sub(picture.height)?];
        Some(pane(&picture, free.map(|n| n / 2)))
    }
}

/// The colours of the panels: the launcher's.
fn theme() -> &'static VIbe_overlay::Theme {
    static THEME: OnceLock<VIbe_overlay::Theme> = OnceLock::new();
    THEME.get_or_init(|| VIbe_overlay::Theme::parse(&std::env::var("VIbe_OVERLAY_THEME").unwrap_or_default()))
}

fn pane(picture: &VIbe_overlay::Picture, at: [u32; 2]) -> Arc<Pane> {
    let texel = |(&[r, g, b], &a): (&[u8; 3], &u8)| u32::from_be_bytes([a, r, g, b]);
    let texels = picture.pixels.iter().zip(&picture.alpha).map(texel).collect();
    Arc::new(Pane { at, size: [picture.width, picture.height], texels })
}

/// Does what the player wanted, and lets the menu say how it went.
fn done(menu: &mut Menu, act: Act) {
    let (key, went) = match act {
        Act::Close => return,
        Act::Listen(on) => {
            LISTENS.store(on, Relaxed);
            return mnk::set_capturing_rebind(on);
        }
        Act::Set { key, to } if controls::has(key) => (key, controls::set(key, to)),
        Act::Set { key, to } => (key, settings::choose(key, to.checked_sub(1))),
        Act::Bind { key, to } => (key, controls::bind(key, to)),
        Act::Told(key) => (key, controls::told(key)),
    };
    if let Err(why) = &went {
        tracing::warn!("panels: {key}: {why}");
    }
    menu.renew(leaves());
    menu.went(key, went);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_says_dlaa_and_the_file_native() {
        let of = |key: &str| VIbe_game::settings::SETTINGS.iter().find(|s| s.key == key).expect("an option");
        let mode = settings::Shown { def: of("upscaler_mode"), usual: "performance".into(), pick: Some(0), fixed: None };
        let shown = item(&mode);
        let Is::One { of: names, at } = &shown.is else { panic!("it can be chosen") };
        assert_eq!((names[*at].as_str(), names[0].as_str(), names.last().unwrap().as_str()), ("Native (DLAA)", "Performance", "Ultra performance"));
        assert_eq!((shown.first.as_str(), shown.steps.len(), names[shown.usual.unwrap()].as_str()), ("Performance", names.len() - 1, "Performance"));
        assert_eq!(settings::named("upscaler_mode", "native"), Ok(Some(0)));
        assert!(shown.about.contains("DLAA") && !shown.about.contains("Series S"));
        // An environment variable that says it is called the same; every other option keeps its words.
        let fixed = item(&settings::Shown { fixed: Some(("native".into(), "VIbe_UPSCALER_SCALE")), pick: None, usual: String::new(), ..mode });
        assert!(matches!(&fixed.is, Is::Fixed { value, .. } if value == "Native (DLAA)"));
        assert_eq!(about(of("upscaler")), of("upscaler").about);
    }

    #[test]
    fn every_setting_is_on_the_menu_once() {
        let all = || VIbe_game::settings::SETTINGS.iter();
        let shown = |def| settings::Shown { def, usual: def.target.layer_default().unwrap_or_default().into(), pick: None, fixed: None };
        let leaves = arrange(all().map(|def| item(&shown(def))).collect(), Vec::new());
        assert_eq!(leaves.iter().map(|leaf| leaf.name).collect::<Vec<_>>(), ["Graphics", "Display", "Controls", "Key bindings", "Advanced"]);
        let mut keys: Vec<_> = leaves.iter().flat_map(|leaf| &leaf.items).map(|item| item.key).collect();
        keys.sort_unstable();
        let mut wanted: Vec<_> = all().map(|def| def.key).collect();
        wanted.sort_unstable();
        assert_eq!(keys, wanted);
        // Whatever has no place of its own is at the end; and a setting left alone stands on one of its steps.
        assert_eq!(leaves[4].heads.last().map(|head| head.title), Some("More"));
        for item in leaves.iter().flat_map(|leaf| &leaf.items) {
            assert!(item.steps.contains(&item.usual.unwrap_or(0)), "{}", item.key);
        }
        let reflections = leaves[0].items.iter().find(|item| item.key == "full_reflections").unwrap();
        assert_eq!((reflections.look, reflections.first.as_str(), reflections.counts), (Look::Switch, "Off", Counts::NextStart));
    }

    /// Writes the pages to `VIbe_PANELS_OUT`, to look at them: raw texels, and their size in the name.
    #[test]
    #[ignore = "writes pictures"]
    fn the_pages_as_pictures() {
        let out = std::path::PathBuf::from(std::env::var_os("VIbe_PANELS_OUT").expect("VIbe_PANELS_OUT"));
        let shown = |def: &'static Setting| settings::Shown { def, usual: def.target.layer_default().unwrap_or_default().into(), pick: None, fixed: None };
        let options = VIbe_game::settings::SETTINGS.iter().filter(|s| !s.ini_only()).map(|def| item(&shown(def))).collect();
        let mut menu = Menu::new(arrange(options, controls::items()));
        let runs = Runs {
            fps: Some(21.0),
            limiter: Some(VIbe_overlay::Limiter { headline: "GPU is the limit".into(), figure: Some("97% busy".into()), tip: Some("Lower the upscaling mode for more frames".into()), urgent: false }),
            memory: Some(VIbe_overlay::Vram { used: 7_900 << 20, budget: 11_345 << 20, ..Default::default() }),
        };
        let panels = Panels { picture: [2560, 1440], ..Panels::default() };
        for page in 0..5 {
            for down in 0..[12, 1, 2, 3, 6][page] {
                menu.act(Do::Down, Instant::now());
                _ = down;
            }
            let pane = panels.paint(&menu.view(&runs)).expect("room for it");
            let bytes: Vec<u8> = pane.texels.iter().flat_map(|t| t.to_be_bytes()).collect();
            std::fs::write(out.join(format!("{page}-{}x{}.argb", pane.size[0], pane.size[1])), bytes).unwrap();
            menu.act(Do::LeafAfter, Instant::now());
        }
    }

    #[test]
    fn keys_go_to_the_menu_only_while_it_is_open() {
        assert_eq!((wanted(0x26, true), wanted(0x0d, false), wanted(0x0d, true), wanted(b'W', false)), (Some(Do::Up), Some(Do::Enter), None, None));
        const RIGHT: isize = 1 << 24;
        assert_eq!([which(0x11, 0), which(0x11, RIGHT), which(0x12, RIGHT), which(b'Q'.into(), RIGHT)], [0xa2, 0xa3, 0xa5, b'Q']);
        // (The left and the right one have places of their own on every keyboard.)
        assert_eq!([which(0x10, 0x2a << 16), which(0x10, 0x36 << 16)], [0xa0, 0xa1]);
        // Alt+F4 ends the game with the menu open too; F4 alone, and Alt with another key, are the menu's.
        const ALT: isize = 1 << 29;
        let to = |message, wparam, lparam| meant(message, wparam, lparam, true);
        assert_eq!(to(WM_SYSKEYDOWN, 0x73, ALT), For::Windows);
        assert_eq!(to(WM_SYSKEYDOWN, 0x73, ALT | 1 << 30), For::Windows);
        assert_eq!(to(WM_KEYDOWN, 0x73, 0), For::Menu);
        assert_eq!(to(WM_SYSKEYDOWN, b'Q'.into(), ALT), For::Menu);
        assert_eq!((to(WM_SYSCHAR, b'q'.into(), ALT), to(WM_KEYUP, b'Q'.into(), 0)), (For::Nobody, For::Nobody));
        assert_eq!((to(WM_SYSKEYDOWN, 0x79, 0), to(WM_KEYDOWN, 0x78, 0), to(WM_KEYUP, 0x78, 0)), (For::Opening, For::Figures, For::Nobody));
        assert_eq!([(WM_KEYDOWN, 0x57), (WM_KEYUP, 0x57), (WM_SYSKEYDOWN, 0x73)].map(|(m, vk)| meant(m, vk, 0, false)), [For::Windows; 3]);
        // Without the thread nobody would close it again.
        assert!(!message(std::ptr::null_mut(), WM_KEYDOWN, 0x79, 0) && !open());
    }

    #[test]
    fn a_pad_goes_through_the_menu() {
        let (mut pads, t) = (Pads::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert_eq!(pads.read(pad::A | pad::DOWN, at(0)), None, "held since before the menu");
        assert_eq!(pads.read(pad::A, at(10)), None);
        assert_eq!(pads.read(pad::DOWN, at(20)), Some(Do::Down));
        assert_eq!(pads.read(pad::DOWN, at(300)), None);
        assert_eq!(pads.read(pad::DOWN, at(371)), Some(Do::Down));
        assert_eq!(pads.read(pad::DOWN, at(400)), None);
        assert_eq!(pads.read(pad::DOWN, at(465)), Some(Do::Down));
        assert_eq!(pads.read(pad::DOWN | pad::B, at(470)), Some(Do::Back));
        assert_eq!(pads.read(0, at(480)), None);
        assert_eq!(pads.read(0, at(900)), None);
        let stick = |left_x, left_y| Pads::buttons(&pad::PadState { left_x, left_y, buttons: pad::X, ..Default::default() });
        assert_eq!([stick(0.0, 0.9), stick(-0.7, 0.3), stick(0.5, -0.5)], [pad::X | pad::UP, pad::X | pad::LEFT, pad::X]);
    }
}
