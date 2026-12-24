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
    pixels: Option<Arc<Vec<u8>>>,
    until: Option<Instant>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown { pixels: None, until: None });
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
    SHOWN.lock().unwrap_or_else(|e| e.into_inner()).pixels = Some(pixels);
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
    if Instant::now() >= until {
        return None;
    }
    shown.pixels.clone()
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

// ---------------------------------------------------------------------------
// A view of the frame for the phone
//
// A mod can ask for a part of each finished frame (`view_ask`: a rectangle
// of the picture, 0 to 1): at each present the layer copies that part of
// the title's picture into memory the CPU reads, and a few frames later it
// is there for the mod (`view_read`, RGBA8 sRGB), which can show it on the
// phone. Nothing is copied while no one asks.
// ---------------------------------------------------------------------------

/// The largest part copied, a side (a bigger rectangle is cut to it).
const VIEW_MAX: u32 = 1024;
/// Copies in flight at once.
const VIEW_SLOTS: usize = 4;
/// A slot is read after this many presents even if its submission is not
/// reported finished (the swap chain has long shown that frame).
const VIEW_LATE: u64 = 8;

struct ViewSlot {
    list: HostList,
    buffer: ID3D12Resource,
    footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    format: DXGI_FORMAT,
    sent: u64,
    at_present: u64,
    pending: bool,
}

// SAFETY: the slot's objects are used under the `VIEW` lock only.
unsafe impl Send for ViewSlot {}

#[derive(Default)]
struct View {
    ask: Option<([f32; 4], Instant)>,
    slots: Vec<ViewSlot>,
    presents: u64,
    /// The latest part read: RGBA8 pixels, its size and its number.
    latest: Vec<u8>,
    size: [u32; 2],
    serial: u64,
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);

/// Asks for the part `x, y, w, h` (0 to 1 of the frame) of the frames of
/// the next `ms` milliseconds (at most five seconds); 0 stops.
pub fn view_ask(rect: [f32; 4], ms: u32) {
    let mut view = VIEW.lock().unwrap_or_else(|e| e.into_inner());
    let view = view.get_or_insert_with(View::default);
    view.ask = (ms > 0 && rect.iter().all(|v| v.is_finite()))
        .then(|| (rect, Instant::now() + Duration::from_millis(u64::from(ms)).min(LONGEST)));
}

/// The latest part read: copies it into `out` (RGBA8 sRGB, rows top to
/// bottom, `width * 4` bytes a row) if it fits, and returns its number
/// (0 for none) and size.
pub fn view_read(out: &mut [u8]) -> (u64, [u32; 2]) {
    let view = VIEW.lock().unwrap_or_else(|e| e.into_inner());
    let Some(view) = view.as_ref() else { return (0, [0, 0]) };
    if view.serial == 0 {
        return (0, [0, 0]);
    }
    if out.len() >= view.latest.len() {
        out[..view.latest.len()].copy_from_slice(&view.latest);
    }
    (view.serial, view.size)
}

/// At each present, before the picture goes out: reads the copies made
/// that have finished, and copies the part asked for of `shown`.
pub(crate) fn view_at_present(host: &crate::host::Host, shown: &crate::resource::HostTexture) {
    let mut guard = VIEW.lock().unwrap_or_else(|e| e.into_inner());
    let Some(view) = guard.as_mut() else { return };
    view.presents += 1;
    let finished = crate::host::finished();
    let presents = view.presents;
    let mut newest: Option<usize> = None;
    for (i, slot) in view.slots.iter().enumerate() {
        if slot.pending
            && (slot.sent <= finished || presents >= slot.at_present + VIEW_LATE)
            && newest.is_none_or(|n| view.slots[n].at_present < slot.at_present)
        {
            newest = Some(i);
        }
    }
    if let Some(i) = newest {
        let slot = &view.slots[i];
        if let Some((pixels, size)) = read_slot(slot) {
            view.latest = pixels;
            view.size = size;
            view.serial += 1;
        }
        // Older copies than the one read are of no use now.
        let at = view.slots[i].at_present;
        for slot in &mut view.slots {
            if slot.pending && slot.at_present <= at && (slot.sent <= finished || presents >= slot.at_present + VIEW_LATE) {
                slot.pending = false;
            }
        }
    }
    let Some((rect, until)) = view.ask else { return };
    if Instant::now() >= until {
        view.ask = None;
        return;
    }
    let texture = &shown.texture;
    // SAFETY: a live resource.
    let desc = unsafe { texture.GetDesc() };
    let format = match desc.Format.0 {
        27..=32 => DXGI_FORMAT_R8G8B8A8_UNORM,
        87 | 90 | 91 => DXGI_FORMAT_B8G8R8A8_UNORM,
        23..=25 => DXGI_FORMAT_R10G10B10A2_UNORM,
        9..=14 => DXGI_FORMAT_R16G16B16A16_FLOAT,
        _ => return,
    };
    let (fw, fh) = (desc.Width as f32, desc.Height as f32);
    let x0 = (rect[0].clamp(0.0, 1.0) * fw) as u32;
    let y0 = (rect[1].clamp(0.0, 1.0) * fh) as u32;
    let x1 = (((rect[0] + rect[2]).clamp(0.0, 1.0) * fw) as u32).min(x0 + VIEW_MAX);
    let y1 = (((rect[1] + rect[3]).clamp(0.0, 1.0) * fh) as u32).min(y0 + VIEW_MAX);
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return;
    }
    // A free slot, or a new one while there are fewer than `VIEW_SLOTS`.
    let free = view.slots.iter().position(|s| !s.pending);
    let i = match free {
        Some(i) => i,
        None if view.slots.len() < VIEW_SLOTS => match new_slot(host) {
            Some(slot) => {
                view.slots.push(slot);
                view.slots.len() - 1
            }
            None => return,
        },
        None => return,
    };
    let slot = &mut view.slots[i];
    let bytes = if format == DXGI_FORMAT_R16G16B16A16_FLOAT { 8 } else { 4 };
    let pitch = ((x1 - x0) * bytes).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
    slot.footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
        Offset: 0,
        Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: desc.Format, Width: x1 - x0, Height: y1 - y0, Depth: 1, RowPitch: pitch },
    };
    slot.format = format;
    slot.list.reset();
    let list = &slot.list.list;
    let (read, unread) = crate::barriers::bracket(shown, crate::barriers::ACCESS_COPY_SOURCE);
    crate::barriers::record_textures(list, &read);
    // SAFETY: an open list; locations naming live resources (the slot
    // holds the buffer; `shown` lives until its present's submission is
    // made, after this one).
    unsafe {
        let to = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&slot.buffer),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: slot.footprint },
        };
        let from = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(texture),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let part = D3D12_BOX { left: x0, top: y0, front: 0, right: x1, bottom: y1, back: 1 };
        list.CopyTextureRegion(&to, 0, 0, 0, &from, Some(&part));
    }
    crate::barriers::record_textures(list, &unread);
    slot.list.close();
    host.execute(&[&slot.list]);
    slot.sent = crate::host::started();
    slot.at_present = presents;
    slot.pending = true;
}

fn new_slot(host: &crate::host::Host) -> Option<ViewSlot> {
    let list = host.new_list().ok()?;
    list.close();
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: u64::from(VIEW_MAX * 8) * u64::from(VIEW_MAX),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut buffer: Option<ID3D12Resource> = None;
    // SAFETY: plain creation.
    unsafe {
        host.device
            .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut buffer)
            .ok()?;
    }
    Some(ViewSlot {
        list,
        buffer: buffer?,
        footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(),
        format: DXGI_FORMAT_UNKNOWN,
        sent: 0,
        at_present: 0,
        pending: false,
    })
}

/// The slot's copy as RGBA8 sRGB.
fn read_slot(slot: &ViewSlot) -> Option<(Vec<u8>, [u32; 2])> {
    let f = slot.footprint.Footprint;
    let len = f.RowPitch as usize * f.Height as usize;
    let mut data = std::ptr::null_mut();
    let range = D3D12_RANGE { Begin: 0, End: len };
    // SAFETY: a readback buffer of at least `len` bytes; the copy into it
    // has run.
    unsafe { slot.buffer.Map(0, Some(&range), Some(&mut data)).ok()? };
    // SAFETY: the mapping spans `len` bytes.
    let rows = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), len) };
    let pixels = to_srgb8(rows, f.Width, f.Height, f.RowPitch as usize, slot.format);
    // SAFETY: mapped above; nothing written.
    unsafe { slot.buffer.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 })) };
    Some((pixels, [f.Width, f.Height]))
}

/// Linear light (1.0 the SDR white) to an sRGB byte.
fn srgb_byte(linear: f32) -> u8 {
    let v = linear.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

/// PQ (SMPTE ST 2084) code value 0 to 1 to nits.
fn pq_nits(e: f32) -> f32 {
    const M1: f32 = 2610.0 / 16384.0;
    const M2: f32 = 2523.0 / 4096.0 * 128.0;
    const C1: f32 = 3424.0 / 4096.0;
    const C2: f32 = 2413.0 / 4096.0 * 32.0;
    const C3: f32 = 2392.0 / 4096.0 * 32.0;
    let p = e.clamp(0.0, 1.0).powf(1.0 / M2);
    10000.0 * ((p - C1).max(0.0) / (C2 - C3 * p)).powf(1.0 / M1)
}

/// Rows of `format` to RGBA8 sRGB: 8-bit pictures as they are, 10-bit as
/// HDR10 (PQ, BT.2020; shown with the paper white as white) when the
/// output is HDR, and half floats as scRGB (1.0 = 80 nits).
fn to_srgb8(rows: &[u8], width: u32, height: u32, pitch: usize, format: DXGI_FORMAT) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0u8; w * h * 4];
    let white = crate::hdr::paper_white().max(1.0);
    let hdr = crate::hdr::hdr_active();
    for y in 0..h {
        let row = &rows[y * pitch..];
        for x in 0..w {
            let o = (y * w + x) * 4;
            let px: [u8; 3] = match format {
                DXGI_FORMAT_R8G8B8A8_UNORM => [row[x * 4], row[x * 4 + 1], row[x * 4 + 2]],
                DXGI_FORMAT_B8G8R8A8_UNORM => [row[x * 4 + 2], row[x * 4 + 1], row[x * 4]],
                DXGI_FORMAT_R10G10B10A2_UNORM => {
                    let v = u32::from_le_bytes([row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]]);
                    let c = [v & 0x3FF, (v >> 10) & 0x3FF, (v >> 20) & 0x3FF].map(|c| c as f32 / 1023.0);
                    if hdr {
                        // BT.2020 to BT.709, then to the SDR white.
                        let [r, g, b] = c.map(|e| pq_nits(e) / white);
                        let lin = [
                            1.6605 * r - 0.5876 * g - 0.0728 * b,
                            -0.1246 * r + 1.1329 * g - 0.0083 * b,
                            -0.0182 * r - 0.1006 * g + 1.1187 * b,
                        ];
                        lin.map(srgb_byte)
                    } else {
                        c.map(|e| (e * 255.0 + 0.5) as u8)
                    }
                }
                _ => {
                    let half = |i: usize| f16(u16::from_le_bytes([row[x * 8 + i * 2], row[x * 8 + i * 2 + 1]]));
                    [0, 1, 2].map(|i| srgb_byte(half(i) * 80.0 / if hdr { white } else { 80.0 }))
                }
            };
            out[o..o + 4].copy_from_slice(&[px[0], px[1], px[2], 255]);
        }
    }
    out
}

/// A half float's value.
fn f16(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((bits >> 10) & 0x1F);
    let frac = f32::from(bits & 0x3FF);
    sign * match exp {
        0 => frac * 2f32.powi(-24),
        31 => f32::INFINITY,
        _ => (1.0 + frac / 1024.0) * 2f32.powi(exp - 15),
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;

    #[test]
    fn colors_of_each_format_come_out_as_srgb_bytes() {
        // One pixel, mid grey, of each format.
        let rgba = to_srgb8(&[128, 64, 32, 255], 1, 1, 4, DXGI_FORMAT_R8G8B8A8_UNORM);
        assert_eq!(rgba, [128, 64, 32, 255]);
        let bgra = to_srgb8(&[32, 64, 128, 255], 1, 1, 4, DXGI_FORMAT_B8G8R8A8_UNORM);
        assert_eq!(bgra, [128, 64, 32, 255]);
        // Half float 1.0 (0x3C00) is the SDR white.
        let one = 0x3C00u16.to_le_bytes();
        let half = to_srgb8(&[one[0], one[1], one[0], one[1], one[0], one[1], 0, 0x3C], 1, 1, 8, DXGI_FORMAT_R16G16B16A16_FLOAT);
        assert!(half[..3].iter().all(|&c| c >= 250), "{half:?}");
        assert!((pq_nits(0.5806) - 203.0).abs() < 5.0);
        assert_eq!(f16(0x3C00), 1.0);
    }

    #[test]
    fn nothing_is_read_before_a_part_was_asked_for() {
        let mut out = vec![0u8; 16];
        assert_eq!(view_read(&mut out).0, 0);
    }
}
