//! A mod's picture on the title's phone screen, and the phone's buttons
//! kept for the mod while it shows.
//!
//! The title draws its phone's screen into a render target of its own,
//! 512 by 1024 RGBA8 (sRGB), and then draws the phone in the player's hand
//! with that target as the screen's texture. A mod (a native plugin, through
//! the executable's `VIbe_phone_*` exports) hands the layer a picture of the
//! same size; while the picture is held ([`hold`]), each time the title
//! moves its drawing off that target ([`crate::draw`]'s target changes, and
//! the close of a list with it still bound) the layer copies the picture
//! over what the title drew there. The phone in hand then shows the mod's
//! screen, lit and placed as the title's own.
//!
//! While the picture is held the title is also kept from the buttons a
//! phone app is driven with ([`captured`]: the d-pad, A, B, the left stick
//! and their keys), so moving through the mod's screen does not move the
//! title's phone underneath. The mod reads them itself.
//!
//! A held picture lapses on its own ([`hold`]'s time), so a mod that stops
//! (or a script that errors) leaves the title's phone as it was.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::host::HostList;

/// The phone screen's size, in pixels.
pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 1024;
/// Bytes in a row of the picture (a multiple of the copy's 256).
const PITCH: u32 = WIDTH * 4;
/// Bytes in the picture.
pub const BYTES: usize = (PITCH * HEIGHT) as usize;

/// The longest a picture is held by one call ([`hold`]).
const LONGEST: Duration = Duration::from_secs(5);

struct Shown {
    pixels: Arc<Vec<u8>>,
    until: Option<Instant>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown { pixels: Arc::new(Vec::new()), until: None });
/// Counts the pictures given, for the mod to tell them apart.
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// Counts the copies made onto the screen (for the mod's checks).
static PAINTED: AtomicU64 = AtomicU64::new(0);

/// Takes a new picture: `pixels` is 512 by 1024 RGBA8, rows top to bottom,
/// sRGB colors (as the screen keeps them). Returns its number, or 0 for a
/// picture of the wrong size. It shows only while held ([`hold`]).
pub fn give(pixels: &[u8]) -> u64 {
    if pixels.len() != BYTES {
        return 0;
    }
    let pixels = Arc::new(pixels.to_vec());
    SHOWN.lock().unwrap_or_else(|e| e.into_inner()).pixels = pixels;
    GIVEN.fetch_add(1, Ordering::Relaxed) + 1
}

/// Shows the last picture for `ms` more milliseconds (at most five
/// seconds), and keeps the phone's buttons from the title as long; 0 stops
/// now.
pub fn hold(ms: u32) {
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    shown.until = (ms > 0).then(|| Instant::now() + Duration::from_millis(u64::from(ms)).min(LONGEST));
}

/// The picture to show now, if one is held.
fn held() -> Option<Arc<Vec<u8>>> {
    let shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let until = shown.until?;
    (Instant::now() < until && shown.pixels.len() == BYTES).then(|| shown.pixels.clone())
}

/// Whether a picture is held: the title is then kept from the phone's
/// buttons (`VIbe-hle`'s input).
pub fn captured() -> bool {
    let shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    shown.until.is_some_and(|until| Instant::now() < until)
}

/// How many copies onto the screen the layer has made.
pub fn painted() -> u64 {
    PAINTED.load(Ordering::Relaxed)
}

/// Recently asked textures and whether each is the phone screen: the
/// title moves between a few targets many times a frame.
const SEEN: usize = 64;
static SEEN_AT: [AtomicUsize; SEEN] = [const { AtomicUsize::new(0) }; SEEN];
static SEEN_IS: [AtomicUsize; SEEN] = [const { AtomicUsize::new(0) }; SEEN];

/// Whether `texture` is the phone screen: a 2D texture of 512 by 1024, one
/// sample, of the RGBA8 family.
fn is_screen(texture: &ID3D12Resource) -> bool {
    let key = texture.as_raw() as usize;
    let slot = (key >> 4) % SEEN;
    if SEEN_AT[slot].load(Ordering::Relaxed) == key {
        return SEEN_IS[slot].load(Ordering::Relaxed) != 0;
    }
    // SAFETY: a live resource.
    let d = unsafe { texture.GetDesc() };
    let is = d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && d.Width == u64::from(WIDTH)
        && d.Height == HEIGHT
        && d.DepthOrArraySize == 1
        && d.SampleDesc.Count == 1
        && matches!(
            d.Format,
            DXGI_FORMAT_R8G8B8A8_TYPELESS | DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
        );
    SEEN_IS[slot].store(usize::from(is), Ordering::Relaxed);
    SEEN_AT[slot].store(key, Ordering::Relaxed);
    is
}

/// Copies the held picture onto `targets` (title resources, as the
/// recording state keeps them) that are the phone screen, on `list`, where
/// the title has just drawn into them: they are bound, so in the render
/// target layout. Nothing without a held picture.
pub(crate) fn paint_bound(list: &HostList, targets: &[usize]) {
    if targets.is_empty() {
        return;
    }
    let Some(pixels) = held() else { return };
    for &resource in targets {
        let Some(texture) = crate::resource::host_resource(resource as crate::object::This) else { continue };
        if !is_screen(texture) {
            continue;
        }
        paint(list, texture, &pixels);
    }
}

fn paint(list: &HostList, texture: &ID3D12Resource, pixels: &[u8]) {
    const RENDER_TARGET: u32 = crate::barriers::LAYOUT_RENDER_TARGET;
    let Some((buffer, offset, _, data)) = list.scratch_placed(BYTES as u64, u64::from(D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT))
    else {
        return;
    };
    // SAFETY: `data` is `BYTES` of mapped upload memory the list holds.
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), data, BYTES) };
    // SAFETY: a live resource.
    let format = match unsafe { texture.GetDesc() }.Format {
        DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        format => format,
    };
    let [to_copy, back] =
        crate::barriers::around(texture, [0, 0, 0, 0, 0, 0], RENDER_TARGET, crate::barriers::ACCESS_COPY_DEST);
    crate::barriers::record_textures(&list.list, &[to_copy]);
    // SAFETY: an open list; locations naming live resources (the list
    // holds the upload memory and the target).
    unsafe {
        let from = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&*buffer),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: offset,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: format,
                        Width: WIDTH,
                        Height: HEIGHT,
                        Depth: 1,
                        RowPitch: PITCH,
                    },
                },
            },
        };
        let to = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(texture),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        list.list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
    }
    crate::barriers::record_textures(&list.list, &[back]);
    PAINTED.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_shows_only_while_held_and_of_the_right_size() {
        assert_eq!(give(&[0; 16]), 0);
        let n = give(&vec![7; BYTES]);
        assert!(n > 0);
        hold(0);
        assert!(held().is_none() && !captured());
        hold(1000);
        assert!(captured());
        assert_eq!(held().map(|p| p[0]), Some(7));
        hold(0);
        assert!(!captured());
    }
}
