//! Pictures between the engine's: the place for whoever makes frames of its own (`docs/PC_RENDER.md`, "Pictures between the engine's").
//!
//! A [`Between`] makes so many pictures to each of the engine's, in the present's list, from the engine's picture without anything over it. Then what
//! lies over that is laid over all of them alike, the interface and the panels, so neither goes through what makes them. The frame's pictures are
//! finished then, as large as the window's buffers, the engine's own as the last, and wait. A thread shows them ([`super::screen`]): the first as soon
//! as the card has made it, the others after it at even distances, by how long frames take just now ([`Steps`]).
//!
//! The window's buffers belong to a queue of their own then ([`Apart`]). On the engine's, a picture would be shown when the card is through with
//! whatever of the next frame came before it, and a card that has as much to do as it can would show both at once.
//!
//! After `Presenting` and `pacer` of `dlssfg.rs` on `prior-base`; that one presents on the engine's queue and counts from the engine's presents.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::framegen::Inputs;
use super::screen::Air;
use crate::d3d::err;

/// The most pictures between two of the engine's.
pub(super) const MOST: usize = 3;
/// So many of the engine's frames can wait to be shown; with one more it waits itself.
pub(super) const FRAMES: usize = 3;

/// The engine's newest picture.
pub(crate) struct Newest<'a> {
    pub(crate) picture: &'a ID3D12Resource,
    pub(crate) size: [u32; 2],
    /// What its texels are read as, and what those of the pictures to be made are.
    pub(crate) format: DXGI_FORMAT,
    /// It is made for a screen in HDR.
    pub(crate) bright: bool,
    /// It comes right after the one there was last. If not, that one is of no use.
    pub(crate) follows: bool,
    /// Its depth and motion and its camera, if somebody who made it large said them.
    pub(crate) inputs: Option<&'a Inputs>,
}

/// Whoever makes them. [`wanted`] says who that is.
pub(crate) trait Between: Send {
    /// How many are wanted to each of the engine's pictures from the next one on, [`MOST`] at the most. 0: none, and the present is as if there were
    /// nobody.
    fn each(&mut self) -> usize;

    /// Records what makes them: those between the picture there was last and this one go into `into`, the oldest first. Whether they are to be shown;
    /// if not, the engine's is shown alone.
    ///
    /// # Safety
    /// `list` is open, and runs on the engine's graphics queue behind what drew the picture. All textures are at home (`layouts.rs`), and are left
    /// there. What else the list uses is kept until it has run.
    unsafe fn make(&mut self, list: &ID3D12GraphicsCommandList7, newest: &Newest, into: &[ID3D12Resource]) -> Result<bool, String>;

    /// Nobody wants any more, and the card is through with all there were.
    fn ends(&mut self) {}
}

/// The engine's picture again, so many times. It makes no frame smoother: it shows how evenly pictures get to the screen.
struct Again(usize);

impl Between for Again {
    fn each(&mut self) -> usize {
        self.0
    }

    unsafe fn make(&mut self, list: &ID3D12GraphicsCommandList7, newest: &Newest, into: &[ID3D12Resource]) -> Result<bool, String> {
        // SAFETY: the caller's; they are as large as the picture, and of its kind.
        into.iter().for_each(|to| unsafe { list.CopyResource(to, newest.picture) });
        Ok(true)
    }
}

/// Who makes pictures in this run.
pub(super) fn wanted() -> Box<dyn Between> {
    match std::env::var("VIbe_PC_RENDER_AGAIN").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0) {
        0 => Box::new(super::fsrfg::Fsr::default()),
        again => Box::new(Again(again)),
    }
}

// ---------------------------------------------------------------------------
// When each is shown
// ---------------------------------------------------------------------------

/// How long the frames take just now.
#[derive(Default)]
pub(super) struct Steps {
    last: Option<Instant>,
    frame: Duration,
}

impl Steps {
    /// The card has made a frame's pictures; how far apart they are to be shown. Half of it is how long this frame took, half how long they took
    /// before: a single long one does not hold the next ones up.
    pub(super) fn next(&mut self, now: Instant, pictures: usize) -> Duration {
        // (A pause is no frame.)
        let took = self.last.replace(now).map(|last| now.saturating_duration_since(last).clamp(Duration::from_millis(4), Duration::from_millis(100)));
        self.frame = match took {
            Some(took) if !self.frame.is_zero() => (self.frame + took) / 2,
            Some(took) => took,
            None => Duration::ZERO,
        };
        self.frame / pictures.max(1) as u32
    }
}

/// How far apart presents were, for the log.
#[derive(Default)]
pub(super) struct Distances {
    last: Option<Instant>,
    /// Microseconds.
    all: Vec<u32>,
}

impl Distances {
    pub(super) fn one(&mut self, now: Instant) {
        if let Some(last) = self.last.replace(now)
            && self.all.len() < 1 << 14
        {
            self.all.push(now.saturating_duration_since(last).as_micros().min(u32::MAX.into()) as u32);
        }
    }

    /// Those since the last line.
    pub(super) fn line(&mut self) -> String {
        let mut all = std::mem::take(&mut self.all);
        all.sort_unstable();
        let Some(&longest) = all.last() else { return "no presents".into() };
        let at = |of_100: usize| f64::from(all[(all.len() - 1) * of_100 / 100]) / 1000.0;
        format!(
            "{} presents, {:.1} ms apart, of 100 five under {:.1} and five over {:.1}, the longest {:.1}",
            all.len(),
            at(50),
            at(5),
            at(95),
            f64::from(longest) / 1000.0
        )
    }
}

// ---------------------------------------------------------------------------
// Where they wait
// ---------------------------------------------------------------------------

/// What the textures of [`Kept`] are made for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sizes {
    /// The window's buffers.
    pub(super) window: [u32; 2],
    /// The engine's picture.
    pub(super) drawn: [u32; 2],
    pub(super) format: DXGI_FORMAT,
    pub(super) each: usize,
}

/// A texture that is drawn into, and its view.
pub(super) type Target = (ID3D12Resource, D3D12_CPU_DESCRIPTOR_HANDLE);

/// The textures. All are at home between lists.
pub(super) struct Kept {
    pub(super) of: Sizes,
    /// What a [`Between`] writes.
    pub(super) into: Vec<ID3D12Resource>,
    /// The finished pictures of each frame that may wait.
    pub(super) frames: Vec<Vec<Target>>,
    _views: ID3D12DescriptorHeap,
}

impl Kept {
    pub(super) fn new(device: &ID3D12Device, of: Sizes) -> Result<Kept, String> {
        let into = (0..of.each).map(|_| texture(device, of.drawn, of.format, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)).collect::<Result<_, _>>()?;
        let count = (FRAMES * (of.each + 1)) as u32;
        let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: count, ..Default::default() };
        // SAFETY: a plain creation and plain questions.
        let (views, step) = unsafe {
            let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&desc).map_err(err("views of pictures that wait"))?;
            (views, device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize)
        };
        // SAFETY: as above.
        let mut at = unsafe { views.GetCPUDescriptorHandleForHeapStart() };
        let mut target = || -> Result<Target, String> {
            let made = texture(device, of.window, of.format, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET)?;
            let desc = D3D12_RENDER_TARGET_VIEW_DESC { Format: of.format, ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D, ..Default::default() };
            let view = at;
            // SAFETY: a view of a live texture; the heap has room for as many.
            unsafe { device.CreateRenderTargetView(&made, Some(&desc), view) };
            at.ptr += step;
            Ok((made, view))
        };
        let frames = (0..FRAMES).map(|_| (0..=of.each).map(|_| target()).collect()).collect::<Result<_, _>>()?;
        Ok(Kept { of, into, frames, _views: views })
    }
}

fn texture(device: &ID3D12Device, [width, height]: [u32; 2], format: DXGI_FORMAT, flags: D3D12_RESOURCE_FLAGS) -> Result<ID3D12Resource, String> {
    let desc = D3D12_RESOURCE_DESC1 {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: width.into(),
        Height: height,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: flags,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: a plain creation.
    unsafe {
        let device: ID3D12Device10 = device.cast().map_err(err("a device that knows layouts"))?;
        device
            .CreateCommittedResource3(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_BARRIER_LAYOUT_COMMON, None, None, None, &mut made)
            .map_err(err("memory for pictures that wait"))?;
    }
    made.ok_or("no memory for pictures that wait".into())
}

/// A frame that is on its way to the window.
#[derive(Clone, Copy)]
pub(super) struct Waiting {
    pub(super) number: u64,
    /// Its place in [`Kept::frames`].
    pub(super) at: usize,
    /// How many pictures it has, the engine's as the last.
    pub(super) pictures: usize,
    /// The card has made them when the present's fence is there.
    pub(super) made: u64,
}

/// What is there while pictures are shown between the engine's.
pub(super) struct Apart {
    /// The window's own queue, which goes before the engine's.
    pub(super) queue: ID3D12CommandQueue,
    pub(super) air: Air,
    pub(super) kept: Option<Kept>,
    /// The oldest first.
    pub(super) waiting: VecDeque<Waiting>,
    /// When the card is through with what each place in [`Kept::frames`] had last.
    pub(super) until: [u64; FRAMES],
    /// How many frames there were.
    pub(super) frames: u64,
    /// As [`Newest::follows`], for the next one.
    pub(super) follows: bool,
    /// Pictures that were made and shown, and those there was no time for.
    pub(super) shown: u64,
    pub(super) let_go: u64,
    pub(super) distances: Distances,
}

impl Apart {
    pub(super) fn new(device: &ID3D12Device) -> Result<Apart, String> {
        let desc = D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
            Priority: D3D12_COMMAND_QUEUE_PRIORITY_HIGH.0,
            ..Default::default()
        };
        // SAFETY: a plain creation.
        let queue = unsafe { device.CreateCommandQueue(&desc) }.map_err(err("the window's own queue"))?;
        Ok(Apart {
            queue,
            air: Air::new(device)?,
            kept: None,
            waiting: VecDeque::new(),
            until: [0; FRAMES],
            frames: 0,
            follows: false,
            shown: 0,
            let_go: 0,
            distances: Distances::default(),
        })
    }

    pub(super) fn line(&mut self) -> String {
        let each = self.kept.as_ref().map_or(0, |k| k.of.each);
        format!("; {each} between two of the engine's, {} shown and {} let go; since the last line {}", self.shown, self.let_go, self.distances.line())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::render) fn again(each: usize) -> impl Between {
        Again(each)
    }

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn pictures_are_as_far_apart_as_the_frames_leave_room_for() {
        let (mut steps, start) = (Steps::default(), Instant::now());
        let mut at = |ms: u32, pictures| steps.next(start + MS * ms, pictures).as_micros();
        // Nobody knows yet how long a frame takes: no waiting.
        assert_eq!(at(0, 2), 0);
        assert_eq!([at(20, 2), at(40, 2), at(60, 4)], [10_000, 10_000, 5_000]);
        // One long frame counts half, and is soon forgotten.
        assert_eq!([at(120, 1), at(140, 1), at(160, 1)], [40_000, 30_000, 25_000]);
        // A pause is no frame of a minute, and two at once are none of no length.
        assert_eq!(at(60_160, 1), 62_500);
        assert_eq!(at(60_160, 1), 33_250);
    }

    #[test]
    fn the_log_says_how_even_presents_were_since_the_last_line() {
        let (mut d, start) = (Distances::default(), Instant::now());
        assert_eq!(d.line(), "no presents");
        let mut now = start;
        for n in 0..201u32 {
            d.one(now);
            now += if n == 100 { 40 * MS } else { 8 * MS };
        }
        assert_eq!(d.line(), "200 presents, 8.0 ms apart, of 100 five under 8.0 and five over 8.0, the longest 40.0");
        assert_eq!(d.line(), "no presents");
        d.one(now);
        assert_eq!(d.line(), "1 presents, 8.0 ms apart, of 100 five under 8.0 and five over 8.0, the longest 8.0");
    }
}
