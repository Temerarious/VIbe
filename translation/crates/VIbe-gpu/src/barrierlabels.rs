//! Names for the barriers of a GPU trace (`VIbe_BARRIER_LABELS=1`; nothing
//! otherwise). A trace shows how long the card stood at a barrier and not
//! who asked for it. With this on, each enhanced barrier call, and the main
//! legacy ones, stand inside an event that says so. The barriers themselves,
//! their order and their merging are the same with and without.
//!
//! An event and not a marker: Nsight's GPU Trace keeps events alone.
//!
//! The text is `VBL`, then who asked:
//! - `title w<bits>`: the title's own, with what the layer did to it
//!   ([`Why`], in hex; several calls merged into one have all their bits);
//! - `layer <file>:<line>`: a wait of the layer's own, by the place that
//!   records it;
//!
//! then for globals (`g`), textures (`t`) and buffers (`b`) their number and
//! the union of their sync and access masks before and after, in hex, and
//! for textures up to four different layout changes. A legacy barrier
//! without a label is the layer's.

use std::fmt::Write;
use std::panic::Location;

use windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList;

/// What a title barrier is and what the layer added to it.
pub(crate) type Why = u16;
/// The title's full wait for earlier work (pipeline sync).
pub(crate) const FULL_SYNC: Why = 0x1;
/// A read or a depth texture's unordered access also waits with copies.
pub(crate) const COPY_ADDED: Why = 0x2;
/// A scope the host does not take, widened to every stage.
pub(crate) const ALL_ADDED: Why = 0x4;
/// An indirect argument also waits for the clamp's compute read.
pub(crate) const CLAMP_ADDED: Why = 0x8;
/// An access pair the host does not take, made any access.
pub(crate) const ANY_ACCESS: Why = 0x10;
/// A global barrier added for a depth texture's colour twin.
pub(crate) const TWIN_ADDED: Why = 0x20;
/// A value or group outside the title's mappings, made a full wait.
pub(crate) const UNKNOWN: Why = 0x40;
/// Not the title's: an upscaler input moved through the title's path.
pub(crate) const UPSCALER: Why = 0x80;
/// A legacy barrier of the title's.
pub(crate) const LEGACY: Why = 0x100;

/// Who asked for a barrier.
#[derive(Clone, Copy)]
pub(crate) enum From {
    Title(Why),
    Layer(&'static Location<'static>),
}

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = setting(std::env::var("VIbe_BARRIER_LABELS").ok().as_deref());
        if on {
            tracing::info!("barriers are named for a GPU trace (VIbe_BARRIER_LABELS=1)");
        }
        on
    })
}

fn setting(value: Option<&str>) -> bool {
    value.map(str::trim) == Some("1")
}

/// Runs `record`, inside an event of `from` and `details` with labels on.
#[inline]
pub(crate) fn within(
    list: &ID3D12GraphicsCommandList,
    from: From,
    details: impl FnOnce(&mut String),
    record: impl FnOnce(),
) {
    if !on() {
        return record();
    }
    let mut text = name(from);
    details(&mut text);
    named(list, &text, record);
}

fn named(list: &ID3D12GraphicsCommandList, text: &str, record: impl FnOnce()) {
    const UNICODE: u32 = 0;
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: an open list; the text is copied when recorded, and the event
    // ends on the same list.
    unsafe { list.BeginEvent(UNICODE, Some(text.as_ptr().cast()), size_of_val(&text[..]) as u32) };
    record();
    // SAFETY: as above.
    unsafe { list.EndEvent() };
}

fn name(from: From) -> String {
    match from {
        From::Title(why) => format!("VBL title w{why:x}"),
        From::Layer(at) => {
            // The file's name alone: no path of the build's.
            let file = at.file().rsplit(['/', '\\']).next().unwrap_or_default();
            format!("VBL layer {file}:{}", at.line())
        }
    }
}

/// ` <kind><count> <sync before>><after> <access before>><after>`, the
/// masks of all `scopes` together; nothing for none.
pub(crate) fn scopes(text: &mut String, kind: char, scopes: impl Iterator<Item = ([u32; 2], [u32; 2])>) {
    let (mut count, mut sync, mut access) = (0, [0; 2], [0; 2]);
    for (s, a) in scopes {
        count += 1;
        for i in 0..2 {
            sync[i] |= s[i];
            access[i] |= a[i];
        }
    }
    if count > 0 {
        let _ = write!(text, " {kind}{count} {:x}>{:x} {:x}>{:x}", sync[0], sync[1], access[0], access[1]);
    }
}

/// ` L<before>><after>` for up to four different layout changes.
pub(crate) fn layouts(text: &mut String, changes: impl Iterator<Item = [u32; 2]>) {
    let mut seen = smallvec::SmallVec::<[[u32; 2]; 4]>::new();
    for change in changes {
        if seen.len() == 4 {
            break;
        }
        if !seen.contains(&change) {
            seen.push(change);
            let _ = write!(text, " L{:x}>{:x}", change[0], change[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_off_unless_asked_for() {
        for value in [None, Some(""), Some("0"), Some("yes")] {
            assert!(!setting(value));
        }
        assert!(setting(Some(" 1 ")));
    }

    #[test]
    fn a_label_says_who_asked_and_holds_no_path() {
        assert_eq!(name(From::Title(COPY_ADDED | CLAMP_ADDED)), "VBL title wa");
        let layer = name(From::Layer(Location::caller()));
        assert!(layer.starts_with("VBL layer barrierlabels.rs:"), "{layer}");
        assert!(!layer.contains(['/', '\\']));
    }

    #[test]
    fn scopes_are_joined_and_layouts_listed_once() {
        let mut text = String::new();
        scopes(&mut text, 'g', [([0x80, 0x800], [0x10, 0x200]), ([0x200, 0x1], [0x400, 0])].into_iter());
        scopes(&mut text, 't', std::iter::empty());
        layouts(&mut text, [[2, 1], [2, 1], [3, 1]].into_iter());
        assert_eq!(text, " g2 280>801 410>200 L2>1 L3>1");
    }
}
