//! The player's settings on a panel: where the choice stands, what a key does to it, and how it looks. What comes of a change is not done here:
//! every key is answered with what is to be done ([`Act`]).
use std::time::{Duration, Instant};

use VIbe_overlay::settings::{Control, Info, Row, Setting, Status, Tag, Target};
use VIbe_overlay::{KeyHint, Limiter, Point, SettingsView, Vram};

/// A value stands for so long before it counts: whoever goes through many of them means the last one.
const RESTS: Duration = Duration::from_millis(450);

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Is {
    /// One of several, and which. The first is what it is if the player says nothing.
    One { of: Vec<String>, at: usize },
    /// A key, or a button of the mouse.
    Key(String),
    /// It does something when it is told to.
    Does,
    /// An environment variable says it.
    Fixed { value: String, by: &'static str },
}

/// When a change counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Counts {
    Now,
    /// The engine makes its pictures anew for it.
    Anew,
    NextStart,
}

/// How a choice looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Look {
    Steps,
    Switch,
    Slider,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Item {
    pub(super) key: &'static str,
    pub(super) label: &'static str,
    pub(super) about: String,
    pub(super) counts: Counts,
    pub(super) look: Look,
    /// Of [`Is::One`]: the first says nothing of its own, but that the setting is left alone.
    pub(super) alone: bool,
    /// ... the one it is in the beginning, or if it is left alone; none: only the engine knows.
    pub(super) usual: Option<usize>,
    /// ... and those the player goes through, in their order.
    pub(super) steps: Vec<usize>,
    /// What it is in the beginning, in words.
    pub(super) first: String,
    pub(super) is: Is,
}

impl Item {
    /// Which of them it is, whether chosen or left alone.
    fn stands(&self) -> Option<usize> {
        let Is::One { at, .. } = self.is else { return None };
        Some(if self.alone && at == 0 { self.usual.unwrap_or(0) } else { at })
    }

    /// Where that is among the steps.
    fn step(&self) -> usize {
        self.stands().and_then(|at| self.steps.iter().position(|&step| step == at)).unwrap_or(0)
    }

    /// Somebody chose something else than there was.
    fn changed(&self) -> bool {
        match &self.is {
            Is::One { at, .. } => !(self.alone && *at == 0) && self.stands() != self.usual,
            Is::Key(key) => !self.first.is_empty() && *key != self.first,
            Is::Does | Is::Fixed { .. } => false,
        }
    }

    fn control(&self, listening: bool) -> Control {
        match &self.is {
            Is::One { of, .. } => {
                let (index, count) = (self.step(), self.steps.len());
                let value = self.stands().and_then(|at| of.get(at)).cloned().unwrap_or_default();
                match self.look {
                    Look::Steps => Control::Stepper { value, index, count },
                    Look::Switch => Control::Switch(index > 0),
                    Look::Slider => Control::Slider { value, fraction: index as f32 / count.saturating_sub(1).max(1) as f32 },
                }
            }
            Is::Key(_) if listening => Control::Key { text: "Press a key".into(), listening },
            Is::Key(key) => Control::Key { text: key.clone(), listening },
            Is::Does => Control::Button("Reset".into()),
            Is::Fixed { value, .. } => Control::Fixed(value.clone()),
        }
    }
}

/// What stands over some of the items.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Head {
    /// The item it stands over.
    pub(super) before: usize,
    pub(super) title: &'static str,
    pub(super) note: Option<&'static str>,
    pub(super) major: bool,
}

/// One of the menu's pages.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Leaf {
    pub(super) name: &'static str,
    pub(super) heads: Vec<Head>,
    pub(super) items: Vec<Item>,
}

/// How the game runs, for the top of the panel.
#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct Runs {
    pub(super) fps: Option<f32>,
    pub(super) limiter: Option<Limiter>,
    pub(super) memory: Option<Vram>,
}

/// What the player wants of the menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Do {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Back,
    LeafBefore,
    LeafAfter,
    /// The setting is what it was in the beginning.
    Usual,
}

/// What comes of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Act {
    /// A setting gets another value: which one of [`Is::One`].
    Set { key: &'static str, to: usize },
    /// A control gets a key; none: it has none any more.
    Bind { key: &'static str, to: Option<u8> },
    /// An [`Is::Does`] was told to.
    Told(&'static str),
    /// The next key is for a control, whatever it is; or not any more.
    Listen(bool),
    Close,
}

const ESCAPE: u8 = 0x1b;
const DELETE: u8 = 0x2e;

/// What the mouse does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Mouse {
    /// It goes somewhere, with the button held or not.
    Moves { held: bool },
    Down,
    Up,
    /// The wheel: so many notches towards the player.
    Wheel(f32),
}

/// What the mouse has hold of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hold {
    Slider(&'static str),
    Bar,
}

pub(super) struct Menu {
    leaves: Vec<Leaf>,
    leaf: usize,
    /// For each leaf: the item the player is at, and how far the page has moved along.
    places: Vec<(usize, f32)>,
    /// The item the player is at has got another value, and nobody knows of it yet: since when.
    changed: Option<Instant>,
    listening: bool,
    /// What there is to say of the last change, and whether it went wrong.
    said: Option<(String, bool)>,
    /// The page moves along to where the player is. (Not after they moved it themselves.)
    follows: bool,
    hover: Option<Target>,
    hold: Option<Hold>,
}

impl Menu {
    pub(super) fn new(leaves: Vec<Leaf>) -> Menu {
        let places = vec![(0, 0.0); leaves.len()];
        Menu { leaves, leaf: 0, places, changed: None, listening: false, said: None, follows: true, hover: None, hold: None }
    }

    /// The settings as they are by now. The player stays where they are.
    pub(super) fn renew(&mut self, leaves: Vec<Leaf>) {
        self.places.resize(leaves.len(), (0, 0.0));
        self.leaves = leaves;
        self.leaf = self.leaf.min(self.leaves.len().saturating_sub(1));
        for (leaf, place) in self.leaves.iter().zip(&mut self.places) {
            place.0 = place.0.min(leaf.items.len().saturating_sub(1));
        }
        self.changed = None;
    }

    /// How it went with a change.
    pub(super) fn went(&mut self, key: &str, how: Result<(), String>) {
        let label = self.leaves.iter().flat_map(|leaf| &leaf.items).find(|item| item.key == key).map_or("", |item| item.label);
        let here = self.item().filter(|item| item.key == key).map(|item| item.counts);
        self.said = match (how, here) {
            (Err(why), _) => Some((format!("{label}: {why}"), true)),
            (Ok(()), Some(counts)) => {
                let when = match counts {
                    Counts::Now => "Saved.",
                    Counts::Anew => "Saved. The picture resets once for it.",
                    Counts::NextStart => "Saved. It counts from the next start on.",
                };
                Some((when.into(), false))
            }
            // (The player has gone on already.)
            (Ok(()), None) => return,
        };
    }

    /// Something is wrong that the player should know of.
    pub(super) fn tells(&mut self, wrong: String) {
        self.said = Some((wrong, true));
    }

    /// The next key is for a control.
    pub(super) fn listens(&self) -> bool {
        self.listening
    }

    fn item(&mut self) -> Option<&mut Item> {
        let at = self.places.get(self.leaf)?.0;
        self.leaves.get_mut(self.leaf)?.items.get_mut(at)
    }

    /// The value that nobody knows of yet, if it has stood long enough.
    pub(super) fn due(&mut self, now: Instant) -> Option<Act> {
        self.changed.filter(|&since| now.saturating_duration_since(since) >= RESTS)?;
        self.settle()
    }

    /// ... or at once.
    pub(super) fn settle(&mut self) -> Option<Act> {
        self.changed.take()?;
        let item = self.item()?;
        if let Is::One { at, .. } = item.is { Some(Act::Set { key: item.key, to: at }) } else { None }
    }

    pub(super) fn act(&mut self, what: Do, now: Instant) -> Vec<Act> {
        let mut acts = Vec::new();
        if !matches!(what, Do::Left | Do::Right | Do::Enter | Do::Usual) {
            acts.extend(self.settle());
        }
        self.said = None;
        (self.follows, self.hover, self.hold) = (true, None, None);
        match what {
            Do::Up | Do::Down => self.go(what == Do::Down),
            Do::LeafBefore | Do::LeafAfter => {
                let n = self.leaves.len().max(1);
                self.leaf = (self.leaf + if what == Do::LeafAfter { 1 } else { n - 1 }) % n;
            }
            Do::Back => acts.push(Act::Close),
            Do::Left | Do::Right | Do::Enter | Do::Usual => acts.extend(self.turn(what, now)),
        }
        acts
    }

    fn go(&mut self, down: bool) {
        let (Some(leaf), Some((at, _))) = (self.leaves.get(self.leaf), self.places.get_mut(self.leaf)) else { return };
        let n = leaf.items.len().max(1);
        *at = (*at + if down { 1 } else { n - 1 }) % n;
    }

    /// Something is done to the item the player is at.
    fn turn(&mut self, what: Do, now: Instant) -> Option<Act> {
        let item = self.item()?;
        let key = item.key;
        let (step, stands, last) = (item.step(), item.stands(), item.steps.len().saturating_sub(1));
        match &mut item.is {
            Is::One { at, .. } => {
                let to = match what {
                    // (A setting that is left alone goes with the program's own, should that change.)
                    Do::Usual => if item.alone { Some(0) } else { item.usual },
                    Do::Left => item.steps.get(step.saturating_sub(1)).copied(),
                    Do::Right => item.steps.get((step + 1).min(last)).copied(),
                    _ => item.steps.get(if step >= last { 0 } else { step + 1 }).copied(),
                };
                let same = if what == Do::Usual { to == Some(*at) } else { to == stands };
                if let Some(to) = to.filter(|_| !same) {
                    *at = to;
                    self.changed = Some(now);
                }
                None
            }
            Is::Key(_) if what == Do::Enter => {
                self.listening = true;
                Some(Act::Listen(true))
            }
            Is::Does if what == Do::Enter => Some(Act::Told(key)),
            Is::Fixed { by, .. } => {
                let said = format!("{by} in the environment says it; it is not changed here.");
                self.said = Some((said, true));
                None
            }
            Is::Key(_) | Is::Does => None,
        }
    }

    /// The mouse does something at a place of the panel as it was painted last.
    pub(super) fn mouse(&mut self, view: &SettingsView, at: Point, what: Mouse, now: Instant) -> Vec<Act> {
        if self.listening {
            return Vec::new();
        }
        if let Some(hold) = self.hold {
            let held = matches!(what, Mouse::Moves { held: true } | Mouse::Down);
            match hold {
                // (Let go without a move, it is where it was before.)
                _ if !held => self.hold = None,
                Hold::Bar => self.scrolls(view.scroll_at(at)),
                Hold::Slider(key) if self.item().is_some_and(|item| item.key == key) => self.slides(view.slider_fraction(view.selected, at), now),
                Hold::Slider(_) => self.hold = None,
            }
            // What it was let go at counts at once.
            return if held { Vec::new() } else { self.settle().into_iter().collect() };
        }
        let pressed = match what {
            Mouse::Wheel(notches) => {
                self.scrolls((view.scroll + 100.0 * notches).clamp(0.0, view.scroll_most()));
                return Vec::new();
            }
            Mouse::Moves { held: true } | Mouse::Up => return Vec::new(),
            Mouse::Moves { held: false } => false,
            Mouse::Down => true,
        };
        let target = view.target(at);
        let (mut acts, mut fraction) = (Vec::new(), 0.0);
        if let Some(
            Target::Row(row) | Target::Previous(row) | Target::Next(row) | Target::Switch(row) | Target::Press(row) | Target::Slider(row, _),
        ) = target
        {
            let item = view.rows.iter().take(row).filter(|row| matches!(row, Row::Setting(_))).count();
            if self.places.get(self.leaf).is_some_and(|place| place.0 != item) {
                acts.extend(self.settle());
                self.said = None;
                self.places[self.leaf].0 = item;
            }
            self.follows = false;
        }
        // (It lies over all of a control, wherever that is.)
        self.hover = match target {
            Some(Target::Slider(row, to)) => {
                fraction = to;
                Some(Target::Slider(row, 0.0))
            }
            Some(Target::Scrollbar(_)) => Some(Target::Scrollbar(0.0)),
            other => other,
        };
        let (true, Some(target)) = (pressed, target) else { return acts };
        let hover = self.hover;
        let what = match target {
            Target::Tab(leaf) => {
                acts.extend(self.settle());
                self.said = None;
                self.leaf = leaf.min(self.leaves.len().saturating_sub(1));
                return acts;
            }
            Target::Scrollbar(to) => {
                self.hold = Some(Hold::Bar);
                self.scrolls(to);
                return acts;
            }
            Target::Slider(..) => {
                self.hold = self.item().map(|item| Hold::Slider(item.key));
                self.said = None;
                self.slides(fraction, now);
                return acts;
            }
            Target::Row(_) => return acts,
            Target::Close => Do::Back,
            Target::Previous(_) => Do::Left,
            Target::Next(_) => Do::Right,
            Target::Switch(_) | Target::Press(_) => Do::Enter,
            Target::Reset => Do::Usual,
        };
        acts.extend(self.act(what, now));
        (self.follows, self.hover) = (false, hover);
        acts
    }

    fn scrolls(&mut self, to: f32) {
        self.follows = false;
        if let Some(place) = self.places.get_mut(self.leaf) {
            place.1 = to;
        }
    }

    /// The slider the player is at goes to the step that is nearest to there.
    fn slides(&mut self, fraction: f32, now: Instant) {
        let Some(item) = self.item() else { return };
        let to = item.steps.get((fraction.clamp(0.0, 1.0) * item.steps.len().saturating_sub(1) as f32).round() as usize).copied();
        let stands = item.stands();
        if let (Is::One { at, .. }, Some(to)) = (&mut item.is, to.filter(|_| to != stands)) {
            *at = to;
            self.changed = Some(now);
        }
    }

    /// The key that was waited for: a key's or a mouse button's number.
    pub(super) fn heard(&mut self, vk: u8) -> Vec<Act> {
        self.listening = false;
        let mut acts = vec![Act::Listen(false)];
        match (self.item().map(|item| item.key), vk) {
            (_, ESCAPE) => self.said = Some(("It stays as it was.".into(), false)),
            (Some(key), DELETE) => acts.push(Act::Bind { key, to: None }),
            (Some(key), vk) => acts.push(Act::Bind { key, to: Some(vk) }),
            (None, _) => {}
        }
        acts
    }

    /// The panel as it is now, moved along so far that the player sees where they are.
    pub(super) fn view(&mut self, runs: &Runs) -> SettingsView {
        let (at, scroll) = self.places.get(self.leaf).copied().unwrap_or_default();
        let (heads, items) = self.leaves.get(self.leaf).map_or((&[][..], &[][..]), |leaf| (&leaf.heads[..], &leaf.items[..]));
        let (mut rows, mut selected) = (Vec::new(), 0);
        for (i, item) in items.iter().enumerate() {
            for head in heads.iter().filter(|head| head.before == i) {
                rows.push(Row::Heading { title: head.title.into(), note: head.note.map(str::to_owned), major: head.major });
            }
            if i == at {
                selected = rows.len();
            }
            let tag = matches!(item.is, Is::Fixed { .. }).then(|| Tag::from("Environment"));
            rows.push(Row::Setting(Setting { label: item.label.into(), control: item.control(self.listening && i == at), changed: item.changed(), tag }));
        }
        let item = items.get(at);
        let hint = |keys: &[&str], action: &str| KeyHint { keys: keys.iter().map(|&key| key.into()).collect(), action: action.into() };
        let hints = if self.listening {
            vec![hint(&["Esc"], "Cancel"), hint(&["Delete"], "No key")]
        } else {
            let mut hints = vec![hint(&["\u{2191}", "\u{2193}"], "Move")];
            match item.map(|item| &item.is) {
                Some(Is::Key(_)) => hints.push(hint(&["Enter"], "Another key")),
                Some(Is::Does) => hints.push(hint(&["Enter"], "Do it")),
                Some(Is::One { .. }) => {
                    hints.push(hint(&["\u{2190}", "\u{2192}"], "Change"));
                    if item.is_some_and(Item::changed) {
                        hints.push(hint(&["Delete"], "Default"));
                    }
                }
                Some(Is::Fixed { .. }) | None => {}
            }
            hints.extend([hint(&["Tab"], "Next tab"), hint(&["F10"], "Hide")]);
            hints
        };
        let status = if self.listening {
            Some(Status { text: "Press a key or a mouse button.".into(), problem: false })
        } else {
            self.said.clone().map(|(text, problem)| Status { text, problem })
        };
        let mut view = SettingsView {
            version: "2.0".into(),
            tabs: self.leaves.iter().map(|leaf| leaf.name.into()).collect(),
            tab: self.leaf,
            limiter: runs.limiter.clone(),
            fps: runs.fps,
            vram: runs.memory.clone(),
            rows,
            selected,
            scroll,
            info: item.map(info).unwrap_or_default(),
            status,
            hints,
            hover: self.hover,
        };
        view.scroll = if self.follows { view.scroll_to(selected) } else { scroll.clamp(0.0, view.scroll_most()) };
        if let Some(place) = self.places.get_mut(self.leaf) {
            place.1 = view.scroll;
        }
        view
    }
}

/// What the card beside the list says of an item.
fn info(item: &Item) -> Info {
    let mut about = item.about.clone();
    let mut facts = Vec::new();
    match &item.is {
        Is::Fixed { by, .. } => about = format!("{about} The environment variable {by} fixes this value."),
        Is::Does => {}
        Is::One { .. } | Is::Key(_) => {
            let applies = match item.counts {
                Counts::Now => "Now",
                Counts::Anew => "Now, the picture resets once",
                Counts::NextStart => "Next start",
            };
            facts.push(("Applies".into(), applies.into()));
            facts.push(("Default".into(), item.first.clone()));
        }
    }
    Info { title: item.label.into(), notice: None, about, facts, reset: matches!(item.is, Is::One { .. }) && item.changed() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &'static str, is: Is) -> Item {
        let (usual, steps) = if let Is::One { of, at } = &is { (Some(*at), (0..of.len()).collect()) } else { (None, Vec::new()) };
        Item { key, label: key, about: format!("about {key}"), counts: Counts::Now, look: Look::Steps, alone: false, usual, steps, first: String::new(), is }
    }

    fn one(key: &'static str, n: usize) -> Item {
        item(key, Is::One { of: (0..n).map(|i| format!("{key}{i}")).collect(), at: 0 })
    }

    fn menu() -> Menu {
        let keys = vec![item("Jump", Is::Key("Space".into())), item("back", Is::Does), item("set", Is::Fixed { value: "on".into(), by: "VIbe_SET" })];
        let many: Vec<Item> = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p"].into_iter().map(|k| one(k, 3)).collect();
        Menu::new(vec![Leaf { name: "Picture", heads: Vec::new(), items: many }, Leaf { name: "Keys", heads: Vec::new(), items: keys }])
    }

    fn view(m: &mut Menu) -> SettingsView {
        m.view(&Runs::default())
    }

    fn value(m: &mut Menu) -> String {
        let view = view(m);
        let Row::Setting(at) = &view.rows[view.selected] else { panic!("a heading") };
        match &at.control {
            Control::Stepper { value, .. } | Control::Slider { value, .. } | Control::Fixed(value) => value.clone(),
            Control::Key { text, .. } | Control::Button(text) => text.clone(),
            Control::Switch(on) => on.to_string(),
        }
    }

    fn said(m: &mut Menu) -> Option<(String, bool)> {
        view(m).status.map(|status| (status.text, status.problem))
    }

    #[test]
    fn a_value_counts_once_it_stands_or_the_player_goes_on() {
        let (mut m, t) = (menu(), Instant::now());
        let later = |ms| t + Duration::from_millis(ms);
        assert_eq!(m.act(Do::Right, t), []);
        assert_eq!(m.act(Do::Right, later(200)), []);
        assert!(m.changed.is_some() && value(&mut m) == "a2");
        assert_eq!(m.due(later(400)), None, "not that long since the last key");
        assert_eq!(m.due(later(700)), Some(Act::Set { key: "a", to: 2 }));
        assert_eq!((m.due(later(9000)), m.changed.is_some()), (None, false));
        // The arrows end at the last one, where nothing changes; Enter goes round. And whoever goes on has made up their mind.
        assert_eq!((m.act(Do::Right, later(1000)), m.changed.is_some()), (vec![], false));
        assert_eq!((m.act(Do::Enter, later(1050)), value(&mut m).as_str()), (vec![], "a0"));
        assert_eq!(m.act(Do::Right, later(1100)), []);
        assert_eq!(m.act(Do::Down, later(1200)), [Act::Set { key: "a", to: 1 }]);
        assert_eq!((m.act(Do::Left, later(1300)), m.changed.is_some()), (vec![], false));
        assert_eq!(m.act(Do::Right, later(1350)), []);
        assert_eq!(m.act(Do::Back, later(1400)), [Act::Set { key: "b", to: 1 }, Act::Close]);
        assert_eq!(m.act(Do::LeafAfter, later(1500)), []);
    }

    #[test]
    fn a_setting_that_is_left_alone_shows_what_it_is() {
        let t = Instant::now();
        let mut left = one("a", 4);
        // Left alone it is the third; the player goes through the three others in another order.
        (left.alone, left.usual, left.steps, left.first) = (true, Some(2), vec![3, 2, 1], "a2".into());
        let mut m = Menu::new(vec![Leaf { name: "Picture", heads: vec![Head { before: 0, title: "Detail", note: None, major: false }], items: vec![left] }]);
        let shown = |m: &mut Menu| {
            let view = view(m);
            let Row::Setting(at) = &view.rows[1] else { panic!("the heading comes first") };
            (at.control.clone(), at.changed)
        };
        let steps = |value: &str, index| Control::Stepper { value: value.into(), index, count: 3 };
        assert_eq!(shown(&mut m), (steps("a2", 1), false));
        assert_eq!(view(&mut m).info.facts, [("Applies".into(), "Now".into()), ("Default".into(), "a2".into())]);
        m.act(Do::Right, t);
        assert_eq!((shown(&mut m), m.settle()), ((steps("a1", 2), true), Some(Act::Set { key: "a", to: 1 })));
        m.act(Do::Usual, t);
        assert_eq!((shown(&mut m), m.settle()), ((steps("a2", 1), false), Some(Act::Set { key: "a", to: 0 })));
        m.act(Do::Usual, t);
        assert_eq!(m.settle(), None, "it is left alone already");
        // Nobody but the engine knows what it is.
        let item = &mut m.leaves[0].items[0];
        (item.usual, item.steps) = (None, vec![0, 3, 2, 1]);
        assert_eq!(value(&mut m), "a0");
        m.act(Do::Right, t);
        assert_eq!(m.settle(), Some(Act::Set { key: "a", to: 3 }));
    }

    #[test]
    fn a_switch_goes_off_and_on() {
        let t = Instant::now();
        let mut switch = one("s", 2);
        switch.look = Look::Switch;
        let mut m = Menu::new(vec![Leaf { name: "Picture", heads: Vec::new(), items: vec![switch] }]);
        let mut after = |what| {
            m.act(what, t);
            value(&mut m)
        };
        assert_eq!([Do::Left, Do::Right, Do::Right, Do::Enter, Do::Enter].map(&mut after), ["false", "true", "true", "false", "true"]);
    }

    /// The first place of the panel, row by row, that is this.
    fn place(view: &SettingsView, is: impl Fn(Target) -> bool) -> Point {
        let size = VIbe_overlay::settings::SIZE;
        (0..size.height as usize / 2)
            .flat_map(|y| (0..size.width as usize / 2).map(move |x| Point::new(2.0 * x as f32, 2.0 * y as f32)))
            .find(|&at| view.target(at).is_some_and(&is))
            .expect("it is on the panel")
    }

    #[test]
    fn the_mouse_does_what_the_keys_do() {
        let t = Instant::now();
        let mut items = vec![one("a", 3), one("b", 5), one("c", 2)];
        (items[1].look, items[2].look) = (Look::Slider, Look::Switch);
        let head = Head { before: 0, title: "Detail", note: None, major: false };
        let many = ["k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v"].map(|key| one(key, 2)).to_vec();
        let mut m = Menu::new(vec![Leaf { name: "Picture", heads: vec![head], items }, Leaf { name: "More", heads: Vec::new(), items: many }]);
        let at = |m: &mut Menu, what, is: &dyn Fn(Target) -> bool| {
            let view = view(m);
            let at = place(&view, is);
            m.mouse(&view, at, what, t)
        };
        // (The heading is the first row.)
        assert_eq!(at(&mut m, Mouse::Down, &|on| on == Target::Next(1)), []);
        assert_eq!((value(&mut m).as_str(), m.changed.is_some()), ("a1", true));
        // Going to another settles it; the slider is pulled, and counts when it is let go.
        assert_eq!(at(&mut m, Mouse::Moves { held: false }, &|on| on == Target::Row(2)), [Act::Set { key: "a", to: 1 }]);
        assert_eq!((m.item().unwrap().key, view(&mut m).hover), ("b", Some(Target::Row(2))));
        assert_eq!(at(&mut m, Mouse::Down, &|on| matches!(on, Target::Slider(2, to) if to > 0.45)), []);
        assert_eq!(value(&mut m), "b2");
        let shown = view(&mut m);
        assert_eq!(m.mouse(&shown, Point::new(5000.0, 0.0), Mouse::Moves { held: true }, t), []);
        assert_eq!(value(&mut m), "b4");
        assert_eq!(m.mouse(&shown, Point::new(5000.0, 0.0), Mouse::Up, t), [Act::Set { key: "b", to: 4 }]);
        assert_eq!(m.mouse(&shown, Point::new(0.0, 0.0), Mouse::Moves { held: true }, t), []);
        assert_eq!(value(&mut m), "b4", "nobody has hold of it any more");
        at(&mut m, Mouse::Down, &|on| on == Target::Switch(3));
        assert_eq!((value(&mut m).as_str(), m.settle()), ("true", Some(Act::Set { key: "c", to: 1 })));
        at(&mut m, Mouse::Down, &|on| on == Target::Reset);
        assert_eq!((value(&mut m).as_str(), m.settle()), ("false", Some(Act::Set { key: "c", to: 0 })));
        // Another page: the wheel moves it and leaves the player where they are, until they press a key.
        assert_eq!(at(&mut m, Mouse::Down, &|on| on == Target::Tab(1)), []);
        let most = view(&mut m).scroll_most();
        assert!(most > 0.0);
        for (notches, scroll) in [(0.25, 25.0), (100.0, most), (-1.0, most - 100.0), (100.0, most)] {
            let view_now = view(&mut m);
            assert_eq!(m.mouse(&view_now, Point::new(0.0, 0.0), Mouse::Wheel(notches), t), []);
            assert!((view(&mut m).scroll - scroll.max(0.0)).abs() < 1e-3);
        }
        assert_eq!(m.item().unwrap().key, "k");
        m.act(Do::Down, t);
        assert!(m.item().unwrap().key == "l" && view(&mut m).scroll < 100.0);
        at(&mut m, Mouse::Down, &|on| matches!(on, Target::Scrollbar(to) if to > 0.9 * most));
        assert!(view(&mut m).scroll > 0.9 * most && m.hold == Some(Hold::Bar));
        at(&mut m, Mouse::Moves { held: false }, &|on| on == Target::Close);
        assert_eq!(m.hold, None);
        assert_eq!(at(&mut m, Mouse::Down, &|on| on == Target::Close), [Act::Close]);
    }

    #[test]
    fn the_page_moves_along_with_the_player() {
        let (mut m, t) = (menu(), Instant::now());
        assert_eq!((view(&mut m).selected, view(&mut m).scroll), (0, 0.0));
        for _ in 0..15 {
            m.act(Do::Down, t);
        }
        let last = view(&mut m);
        assert_eq!((m.item().unwrap().key, last.selected), ("p", 15));
        assert!(last.scroll > 0.0 && last.scroll <= last.scroll_most());
        m.act(Do::Down, t);
        assert_eq!((m.item().unwrap().key, view(&mut m).scroll), ("a", 0.0), "the first follows the last");
        // Fewer of them: nobody stands beside the page.
        m.act(Do::Up, t);
        let mut fewer = menu().leaves;
        fewer[0].items.truncate(3);
        m.renew(fewer);
        assert_eq!((m.item().unwrap().key, view(&mut m).selected), ("c", 2));
        m.renew(Vec::new());
        assert!(m.item().is_none() && m.act(Do::Down, t).is_empty() && m.act(Do::Right, t).is_empty());
        assert!(view(&mut m).rows.is_empty());
    }

    #[test]
    fn a_control_gets_the_next_key() {
        let (mut m, t) = (menu(), Instant::now());
        m.act(Do::LeafAfter, t);
        assert_eq!(m.act(Do::Right, t), [], "only Enter begins that");
        assert_eq!(m.act(Do::Enter, t), [Act::Listen(true)]);
        assert!(m.listens() && value(&mut m) == "Press a key" && said(&mut m).is_some());
        assert_eq!(m.heard(b'E'), [Act::Listen(false), Act::Bind { key: "Jump", to: Some(b'E') }]);
        assert!(!m.listens());
        m.act(Do::Enter, t);
        assert_eq!(m.heard(DELETE), [Act::Listen(false), Act::Bind { key: "Jump", to: None }]);
        m.act(Do::Enter, t);
        assert_eq!(m.heard(ESCAPE), [Act::Listen(false)]);
        m.act(Do::Down, t);
        assert_eq!(m.act(Do::Enter, t), [Act::Told("back")]);
        // What the environment says stays.
        m.act(Do::Down, t);
        assert_eq!(m.act(Do::Right, t), []);
        assert!(m.changed.is_none() && said(&mut m).unwrap().0.contains("VIbe_SET") && view(&mut m).info.about.contains("VIbe_SET"));
        // The one that does something is told by Enter alone, and the last page is followed by the first.
        m.act(Do::Up, t);
        assert_eq!(m.act(Do::Left, t), []);
        m.act(Do::LeafAfter, t);
        assert_eq!(m.item().unwrap().key, "a");
    }

    #[test]
    fn what_went_wrong_is_said_until_the_next_key() {
        let (mut m, t) = (menu(), Instant::now());
        m.leaves[0].items[0].counts = Counts::NextStart;
        assert_eq!(view(&mut m).info.facts[0].1, "Next start");
        m.went("a", Err("the disk is full".into()));
        assert_eq!(said(&mut m), Some(("a: the disk is full".into(), true)));
        m.act(Do::Down, t);
        assert_eq!(said(&mut m), None);
        // It went well: that is said where the player is, not of what they have left.
        m.went("a", Ok(()));
        assert!(m.said.is_none());
        m.went("b", Ok(()));
        assert_eq!(said(&mut m), Some(("Saved.".into(), false)));
        m.act(Do::Up, t);
        m.went("a", Ok(()));
        assert_eq!(said(&mut m), Some(("Saved. It counts from the next start on.".into(), false)));
    }
}
