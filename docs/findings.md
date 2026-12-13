# Test runs on the development PC

Every figure here is from one PC, and later runs are held against the newest
baseline. The PC:
GeForce RTX 3060 12 GB (driver 610.88, hardware-accelerated GPU scheduling
off), Ryzen 7 5800X3D, 32 GB of RAM, Windows 11, a 2560x1440 picture with DLSS
Quality, the model X profile, release builds. Scenes are not the same from run
to run, so read differences under about 5 % as nothing. What a switch does is
in the comment where it is read.

## The new baseline: 8 December 2026, 7 minutes

The run of 03:30 (20:30 on 7 December, local), with items 18 to 23 below.
The launcher's tested base with the title's rays (`VIbe_ACTIVATE_RAYS=1`,
`VIbe_RT_NATIVE=1`, `VIbe_RT_RESOLVE=1`), the pipelines made in the warm-up
(`VIbe_WARM_PIPELINES=1`), the lock hooks' counts (`VIbe_LOCK_HOOKS=1`), and
DLSS balanced with the scene at 0.6 (`VIbe_SCENE_SCALE=0.6`, 1536 x 864).
The diagnostics build. Small copies (item 22) and tiny textures made whole
(item 23) are on by default. The rays and the warm-up's pipelines are in
`scripts\play-base.ps1` since; the scale stays a line of the launcher's,
since it would also lower the scene in quality mode.

| Time into the run | fps | ms a frame | the card busy | the card's memory in use | draws a frame |
|---|---|---|---|---|---|
| 1-4.5 min | 6.3-10.5 | 95-158 | 81-97 % | 9.4-13.3 GB | 5,200-26,500 |
| 4.5-6.5 min | 6.4-10.4 | 96-156 | 75-95 % | 13.1-14.2 GB | 9,300-17,200 |
| 6.5-7.2 min, the city | 4.8-5.5 | 183-208 | 73-90 % | 14.2-15.0 GB | 13,200-15,000 |

From the first minute on: 7.8 fps on average. The system gave the card a
budget of 10,287 to 10,832 MB.

- **No crash, and the textures right.** No signs, road cones or road lines
  black, and most wrong colours gone (seen on screen). 32,768 and more small
  copies, 241 of them grown; tiny textures made whole at 56,217 looks
  (402 MB of textures).
- **Still held back for room** (looks at slots): 18,248 of textures not
  placed, 5,342 of one level and 1,859 of another shape. None for want of a
  larger level, none for another reason.
- **The card's memory went over its budget at about 2 minutes and kept
  rising:** 15.0 GB in use against 10.7 at the end, more than the card
  holds, so Windows keeps part of it in the PC's memory. The first baseline
  went 0.8 GB over; this one 4.3. Host copies of title buffers grew from
  2,710 MB (4 minutes in) to 3,914 MB (4,483 copies). The texture blocks
  were 109 of 64 MB, with 865 MB free between their textures and 1,099 MB
  more in the 23 being emptied.
- **The submitting thread in the city:** 129 ms a frame in its submissions,
  of it 43.5 waiting for the submission lock, 38.8 in the lists' steps (28.2
  of it refreshes) and 20.2 for copies in the card's memory.
- **Seen on screen, not looked into yet:** the city slow; one frame of the
  sky black; small lights flickering here and there while driving; water
  waves black and glossy at times before their reflection came.

The work from here is speed. The card's memory over its budget comes first.

## The first baseline: 5 December 2026, 6.7 hours

The launcher's tested base (`scripts\play-base.ps1`: the title's own ray
tracing off, its indirect light estimated), frame generation made ready (this
card cannot run it), no frame rate cap. Medians, by stretch of the run:

| Time into the run | fps | ms a frame | the card busy | the card's memory in use | new textures refused |
|---|---|---|---|---|---|
| 0-30 min | 7-9 | 112-138 | 61-84 % | 10.2-10.7 GB | 1-39 % |
| 45-75 min | 3.9-5.5 | 182-259 | 29-42 % | 11.2 to 12.1 GB | 48-100 % |
| 1.5-4 h | 2.3-3.2 | 310-427 | 18-27 % | 12.0 GB | 100 % |
| 4-6.7 h | 1.6-2.2 | 457-640 | 12-16 % | 12.0 GB | about 100 % |

Over the whole run: median 2.5 fps, 16 % of the reports at 5 fps or more, 2 %
at 10 or more. The system gave the card a budget of 11,225 MB.

- **No draw waited for its pipeline** in the whole run: the shader warm-up and
  the pipelines made ahead covered all of them.
- **The card's memory went over its budget and stayed there.** From about 45
  minutes in, 12,040 MB in use against 11,225, of which about 2,400 MB lay free
  between textures in the 64 MB texture blocks and was never given back. New
  textures were refused in 86 % of the reports. The frame rate fell from about
  9 to about 3 as this happened.
- **The processor's work per frame grew for hours**, with the draws about the
  same (9,000 to 10,000 a frame): the thread that prepares submissions went
  from 88 to 502 ms a frame. Steps of the lists 22 to 187 ms (refreshes looked
  at 6,551 to 12,085 a frame, nine in ten with nothing to copy), steps done on
  the card 5 to 122 ms, the heaps' records and the sweep 8 to 140 ms. List
  calls translated by our threads at the end: about 66,000 a frame, 2.1 to 2.9
  s of all threads' time.
- **The card's own work for the title: about 78 ms a frame**, ours 4 to 10 ms
  more, spread over many pipelines (the largest 3.7 ms). So about 12 fps is the
  most this card gives at these settings with nothing of ours in the way;
  1920x1080 upscaled to 1440p is the setting that lowers it.
- **Draws not run, per frame:** 150 to 320 without a host pipeline (26 kinds
  made by a pipeline creation method not supported yet, and one compute shader
  that does not translate: a wave64 program with no wave32 form), 600 to 930
  indirect executions of ray-tracing passes left out on purpose, 180 to 290
  waiting for the structure builder (off).
- **The view heap is capped at 1,000,000 views**; the title asked for
  1,245,184, and views past the cap would read a null slot. None was used:
  the layer warns at the first title slot past the heap it mirrors ("title
  slot past the host heap"), and it never did, in this run or the evening
  ones. NVIDIA's driver setting `0x001ABC0F`, which a VTLE build sets, is the size of
  the driver's heap of compiled shader code, not of view heaps: it is not
  set.
- **The PC's memory** was down to 1.5 GB free for about four hours, so texture
  prefetch was held back.
- 251 warnings and errors in 6.7 hours, 203 of them a texture that changed
  after its upload, caught and uploaded again.
- The frame line's time "on the GPU" reads 0 from about an hour in, while the
  card's own timer shows about 78 ms: that readout is wrong.
- The log was 261 MB.

## One route three times: 5 December 2026, evening

The tested base with items 1 and 2 of "What is next" in, driving the same
route from the same start to the same end: first with the title's own
streaming budget, then with it lowered to 3,000 MB (item 3), then the same
with textures still in use moved out of blocks being emptied (item 1
reworked). After the menu (reports under 100 fps):

| | Own budget, 23 min | 3,000 MB, 18 min | 3,000 MB and moving, 17 min |
|---|---|---|---|
| The title's pool | 2.2-4.1 GB of a 6,236 MB budget | at or near 3,000 MB most of the run | the same |
| The card's memory in use | 12.0-12.5 GB, budget about 10.8 GB | 12.0-12.3 GB, budget about 10.9-11.0 GB | 10.9-11.4 GB, budget 11.05 GB |
| Free between textures in blocks | 2,000-2,600 MB | 2,000-2,700 MB | 1,000-1,750 MB |
| Texture blocks | 83-89 | 91-95 | 74-83 |
| Blocks given back | 2 | 0 | 63 |
| Textures moved to empty them | none | none | 47,275 (4,798 MB) |
| New textures waited | 26 % of the looks | 1 % | 1 % |
| fps, median (10th-90th percentile) | 7.2 (5.5-10.3) | 8.7 (6.9-11.9) | 9.3 (7.2-12.1) |
| Reports at 10 fps or more | 11 % | 25 % | 35 % |
| ms a frame preparing / on the card | 61 / 48 | 63 / 24 | 60 / 21 |

- **Moving works:** with the same budget and route, the card's use came
  down by about 1 GB to its budget, 63 blocks went back, and the textures'
  share of the preparing time stayed at 2.2 ms a frame. No warning was new.
- **It is not done:** 1.0-1.75 GB still lay free between textures, and 118
  blocks were left alone after a minute: some textures in them cannot be
  moved (not placed by the title at an address, or written by the card).
  4.8 GB was moved to give back 4.0 GB of blocks.

- **Item 2 works:** texture room up to 10,577 of 11,345 MB; frame
  generation is not ready on this card, so its share is not held back.
- **Item 1 gave back almost nothing:** a block goes back only once empty,
  and only idle textures were let go, so the textures still shown kept
  every block from emptying. In the first run 250 blocks were left alone
  after a minute of trying, and 36,835 textures were let go for it.
- **At 3,000 MB** the title's pool stayed at its budget, it loaded the
  finer levels only up close (textures looked wrong until approached when
  driving), and it changed levels more often: 49,501 textures let go in 18
  minutes. The card's use did not come down.
- The budget Windows gave fell from 11,345 to about 10,800 MB in the first
  minutes: other programs took the difference.

## The route at the game's own budget, 55 minutes: 5 December 2026, night

The tested base with the sweep's change of item 4, textures still in use
moved (item 1), the title's own streaming budget; the same route, then
driving on.

| Minutes | 0-20 | 21-35 | 36-44 | 45-55 |
|---|---|---|---|---|
| fps, median | 8.8-10.6 | 10.4-12.1 | 7.6-8.8 | 3.8-5.5 |
| ms a frame preparing | 50-67 | 34-47 | 45-55 | 79-112 |
| Textures in the table | 44,000-409,000 | 459,000-539,000 | 552,000-602,000 | 629,000-683,000 |
| A look for textures to let go, ms | 6-82 | 33-49 | 70-73 | 146-166 |

- **The first 35 minutes ran at 8.8-12.1 fps**, where the first evening run at
  the title's own budget ran at 6-9.
- **The card's use stayed near its budget:** 10.9-11.3 GB of 10.7-11.0
  (12.0-12.5 GB without moving). 93 blocks were given back, all but one in
  the first 19 minutes; 14,195 MB of textures were moved in all, 7.4 GB of
  it after the last block but one went back, for nothing.
- **The sweep's change works where it was aimed:** the part asking whether
  title memory is mapped stays at 3.7 ms a look, and the census holds the
  texture table's lock 1 ms at most (202 ms in the baseline).
- **The texture table only grows:** a record for every texture the title
  has shown, 12,000 more a minute, none taken out. Three parts of the look
  walk all of it: those in blocks being emptied (3 to 34 ms), the list of
  the longest idle (to 47 ms) and letting go (to 80 ms), the last two only
  over the card's budget, where the card is from about 45 minutes in.
- **One hash table doubles and never shrinks:** an allocation of private
  memory of 1,088 MB at 27 minutes, 2,176 at 37 and 4,352 at 48, each
  2^k x 17 bytes, the size of a Rust hash table of 16-byte entries. In the
  baseline it reached 17,408 MB at 3.8 hours: over 470 million entries,
  about 8,000-13,000 more a frame from half an hour in. 1.2-1.7 GB of it is in
  the working set at the end. (It is no hash table but the table of views,
  in entries of 136 bytes: the run of 6 December below.)
- **The private memory committed** went from 29.5 to 43.3 GB in 48
  minutes. By owner at 6 and 53 minutes: the title's own 4.5 and 4.5 GB,
  Direct3D's write-combined 13.4 and 13.9, CPU's sides 4.5 and 7.5, and
  `priv_other` 6.9 and 17.0 (the hash table among it).
- **Where the preparing time went at 52 minutes against 30:** planning
  steps done on the card 13 to 69 ms, the heaps' records and the sweep 0 to
  44, waiting for the submission lock 0 to 34, refreshes 11 to 29 (11,378 a
  frame, 6,812 before), copies and fills 2 to 18, copies in the card's
  memory 8 to 29.

## The title's locks counted, 60 minutes: 6 December 2026

The night run's settings, with the title's lock and unlock calls hooked and
counted (`VIbe_LOCK_HOOKS=1`, the launcher's "Count the title's locks") and
the heap's blocks of 256 MB or more traced; the same route.

| Minutes | 0-20 | 20-35 | 35-45 | 45-50 | 50-55 | 55-60 |
|---|---|---|---|---|---|---|
| fps, median | 9.1-11.3 | 8.6-9.5 | 8.3-9.4 | 6.5 | 4.9 | 3.5 |
| ms a frame preparing | 48-53 | 54-64 | 54-61 | 96 | 130 | 181 |

- **The hooks were placed and cost 0.17-0.20 ms a frame.** The first 35
  minutes ran near the night run's 8.8-12.1 fps.
- **The title's unlocks tell of few of the pages found written:** 7.7 %
  since the start, 0.4 % more in a window still open, 91.9 % missed (about
  70 % found by the guards, 23 % by the watch). 191,808 of some 15 million
  unlocks closed a window not seen opened. The six regions of 2 MiB missed
  most in each line hold only about a fifth of the missed pages; of those,
  most lie in the title's 32-bit heap (185 MB at 0x8ed0000) and about a
  tenth in its cached memory the card reads (0xd00000000). The
  write-combined memory (0xd49400000) is not among them. Trusting the
  unlocks would spare under a tenth of what the write tracking asks:
  not worth its second stage.
- **The doubling table is the table of views** (`crate::descriptor`), not a
  hash table: the tracer named `create_placed_srv` for each block. Its
  shapes of placed views grew to their room, 4,194,304 of 116 bytes (a
  block of 464 MB at 12 minutes); from about 25 minutes every placed view
  was a table entry of 136 bytes, never freed, in blocks of 272, 544, 1,088,
  2,176 and 4,352 MB (at 49 minutes). The shapes kept the filler the title
  leaves in its descriptions (what its stack held), so nearly every view
  was a shape of its own. `priv_other` went from 2.3 to 17.5 GB.
- **Waits for the table of views' lock** by threads other than the texture
  pass: 0.7 s in 5 seconds at the start, 3.7-4.2 s at 25 to 40 minutes
  (some 85 ms a frame of those threads' time), as the table grew; each new
  entry is written under that lock into a tree of millions.
- **The other large blocks** (256 to 1,522 MB, made by
  `Host::card_before` in submissions) were let go again.

## Views without their filler, 57 minutes: 6 December 2026, night

The run before's settings and route, with views of placed memory made
without the filler of their descriptions (`without_filler`).

| Minutes | 0-20 | 20-35 | 35-45 | 45-50 | 50-55 | 55-57 |
|---|---|---|---|---|---|---|
| fps, median | 8.9 | 10.5 | 8.9 | 9.5 | 9.1 | 6.4 |
| ms a frame preparing | 54 | 33 | 48 | 46 | 60 | 63 |

- **The table of views stopped growing:** 8,746 entries from minute 8 to
  the end. The shapes came to 168,000 (some 20 MB, 4 % of their room),
  1 to 5 new a frame late on, and no word alone made them many.
  `priv_other` stayed at 3.2-3.5 GB. Waits for the views' lock by other
  threads: 2-57 ms in 5 seconds. No block of 256 MB or more came from the
  views; of the 14 made, 12 were let go.
- **The frame rate held past 45 minutes.** The last two minutes, at 6.4
  fps, had the card at 60 ms a frame.
- **The card had no room for textures from minute 10:** the texture pass
  held back up to 55,000 slots in 5 seconds for room, in waves (minutes
  10-16, 22-40, 44-56), against a few hundred in the run before until its
  minute 54. In play, toward the end: flicker, the textures of vehicle
  bodies coming and going, the lettering of highway signs missing.
- **In that minute the heaps of the windows of title memory grew** from
  1.8 to 2.9 GB, and stayed (2.77 GB at the end), while the tiles given to
  windows fell back to 1.0-1.8 GB: no tile was compacted
  (`VIbe_SPARSE_COMPACT` is off). In the run before, the heaps reached
  2.9 GB at minute 56, and the slots held back for room went from about
  500 to 17,000-36,000 in 5 seconds in that minute.
- **A slot written again with the view it shows makes nothing now:** with
  the filler, such a write was another record, and the texture was looked
  at again. The pass found 200 textures changed after their upload with
  nothing to tell of it by minute 9, against minute 20 in the run before.

## Heaps of windows compacted, 4.4 hours: 6 December 2026, morning

The night run's build and settings with `VIbe_SPARSE_COMPACT=1`, and the
line that counts slots written again with the view they showed. The title
streamed 116-128 MB/s in the first 20 minutes, and 15-18 MB/s from minute
30 to the end, with the new shapes of views near 0: the game stayed in one
place from then on, so only the first 25 minutes compare with the route.

| Minutes | 0-15 | 15-30 | 30-265 |
|---|---|---|---|
| fps, median | 8.8 | 10.4 | 11.5-12.3 |
| ms a frame preparing | 64 | 38 | 25-26 |

- **Slots written again with the view they showed are not shown old:**
  about 1,000 such writes a frame, nearly all with nothing due to look at
  the texture. Of those looked at a second or two later, 3 showed a host
  copy that no longer held what memory holds, 19,385 one that held it, 70
  were due by then, 10,555 held another view, 407,559 are read through
  tables (draws look at those), 45,743 not told.
- **The heaps of windows follow the tiles now:** at minute 10 the tiles
  given to windows reached 3.0 GB (heaps 3.1 GB); from minute 20 the heaps
  were 1.0-1.04 GB for 0.94-1.0 GB of tiles, against 2.8 GB for 1.0-1.8
  GB in the night run. 118,891 tiles moved, 1,272 heaps freed, no tile
  waited for memory.
- **Textures held back for room:** at most 18,000 slots in 5 seconds, in
  minutes 7-14, and none from minute 30 (in one place). In the night run,
  up to 56,000 in minutes 10-16, and in waves after.
- **The card's use came to its budget,** 10.63 GB against 10.6-11.0 GB
  (0.3-1.1 GB over in the night run), with 81 texture blocks of 64 MB
  against 57-62. `priv_other` 2.9-3.0 GB over the 4.4 hours. No new
  warnings.

## Heaps of windows compacted on the route, 20 minutes: 6 December 2026, noon

The morning run's settings (`VIbe_SPARSE_COMPACT=1`), driving: the title
streamed 49-130 MB/s up to the last minute (66-90 in the night run).

| Minutes | 0-5 | 5-10 | 10-15 | 15-20 |
|---|---|---|---|---|
| fps, median | 10.9 | 9.0 | 9.6 | 11.0 |
| fps, median, night run (not compacted) | (menus) | 8.7 | 7.6 | 9.0 |
| ms a frame preparing | 47 | 51 | 42 | 43 |

- **The heaps of windows stayed at most 280 MB above the tiles given**
  (0.9-1.6 GB of tiles): 39,673 tiles moved, 385 heaps freed, no tile
  waited for memory.
- **Textures held back for room:** at most 1,900 slots in 5 seconds in a
  minute's mean, against 17,000-56,000 in minutes 10-16 of the night run.
  No loss of the picture was seen in play.
- **The card's use came to its budget** (10.96 GB against 10.6-11.0),
  with 77 texture blocks. `priv_other` 3.4-3.9 GB after the opening.
- **Slots written again with the view they showed:** of those told apart,
  2 had changed and 2,363 had not.
- One warning not seen before: a shader that reads title memory by
  address found no view heap, and about 3 draws were dropped in one second
  of the loading (minute 1); none after.

## The card's frame recorded and played back: 6 December 2026, afternoon

Two runs. The first ran 3 hours 7 minutes with DLSS set to Performance, so the
title drew at 1280x720. From half an hour in it held 10.3-11.4 fps. The card
was about 88 % busy, and each frame waited 53-62 ms for it. That is the same as
at the higher resolutions: the card's time does not follow the pixels drawn.

The second run used the diagnostics build. It recorded one frame
(`<data folder>\replay\capture-2`, 5.9 GB), and the replay tool played it back
on this PC. The capture needs more than the card's budget, even with
`--no-restore`, so these times are higher than in play. The comparisons ran side
by side, so they still hold.

| Part of the frame, played back | ms |
|---|---|
| all of it | 68-70 |
| copies from texture to texture | 31.6-31.8 |
| dispatches | 13.9-17.2 |
| indirect dispatches | 8.6-9.2 |
| draws | about 8 |
| the layer's own passes | about 2.5 |
| barriers | 0.7-0.8 |

- **Most of the copies are the layer's copies of light (`texture::alias`).**
  The title packs light as R9G9B9E5 into R32_UINT textures with compute. It
  then reads that light through R9G9B9E5 textures placed at the same memory.
  The layer makes those reads work by copying: from each R32_UINT texture into
  a buffer, and from the buffer into the other texture. That comes to 124
  copies into 53 textures a frame, or 28.75 ms. Textures of one level and one
  layer take 26.86 ms of it.
- **Changes tried on the recorded frame:**
  - `--alias-copies skip` (those copies left out): 67.9 → 37.9 ms.
  - `--alias-copies direct` (one copy from texture to texture): 68.6 → 55.6 ms.
  - `--no-barriers`: 1.7 ms less.
  - `--merge-barriers`: no change.
  - `--skip-hash-passes`: 1.6 ms less.
- **The card can read the R32_UINT textures as R9G9B9E5 where they are.** A
  test on the card shows it (`crate::cast_probe`; run it with `cargo test
  --release -p VIbe-gpu --lib cast_probe -- --ignored`). The test makes an
  R32_UINT texture that may also be read as R9G9B9E5, which needs relaxed
  format casting; the RTX 3060 has it. It writes the texture with compute,
  then reads it through an R9G9B9E5 view, with the barriers the layer uses.
  All 8 texels came back as packed.

## Light read in place, 11 minutes: 6 December 2026, evening

The first run with the packed light read in place, on a route like the
recording run's. Before it are that run (the diagnostics build) and the noon
run. The lighting looked right throughout.

| Minutes 3-11 | noon run | recording run | this run |
|---|---|---|---|
| fps | 10.4 | 11.5 | 10.4 |
| ms a frame | 108 | 96 | 102 |
| draws a frame | 6,058 | 6,349 | 7,416 |
| the title's lists on the card, ms a frame | 68.4 | 62.8 | 58.3 |
| the submitting thread, ms a frame | 100.8 | 86.0 | 88.3 |
| waiting for the card, ms a frame | 39.5 | 17.9 | 17.0 |

- **The copies of packed light fell from 124 a frame to 20.** About 650
  views a frame read the light in place, and 170 slots a frame were made to
  read it in place. No draw read and wrote the same texture.
- **The card's time fell less than the replay said it would.** The title's
  lists took 4.5 ms less while drawing 17 % more. The replay put the copies
  at 28.75 ms, but it ran over the card's memory budget, where copies are
  slow. In play they cost some 5-10 ms.
- **The frame rate did not move: the submitting thread sets it now.** It
  works 88 ms of a 102 ms frame: 21 ms on the refreshes (about 7,000 a
  frame in 38 flushes; 6,000 of them copy nothing), 21 ms on copies into
  the card's memory, 13 ms waiting for flights, 7 ms planning the steps done
  on the card and 6 ms asking the write watch.
- **The brief flicker in busy places:** in 13 seconds of the run, up to 382
  draws a frame were dropped because their descriptor tables found no free
  slots. The title asked for 100,000-170,000 dynamic slots a frame, and a
  frame's slots are held until its lists have run. The ring has 2^18 slots,
  as the card's heap is capped at 1,000,000 views. Earlier runs did the same,
  less often (at most 123 and 182 draws a frame).
- **Signs and the faces of far buildings come late:** textures picked by
  index wait in a queue before they are uploaded. That queue held up to
  2,700 due, the oldest written 38 frames before, which is some 4 seconds at
  this frame rate (62 frames in the noon run). By the time they land, the
  sign is close. That is the same as before the change.

## Where the threads' time goes, a profile: 6 December 2026, night

A 17-minute run with `VIbe_PROFILE=240,420,4,…`, the release build and the
lock hooks on. The profiler sampled the 28 busiest threads every 5 ms
(36,619 rounds). Its window, minutes 4-7, held the menu, the loading and
only some 80 seconds of the world at 16-20 fps, so the shares below are of
that mix. The first try of this run had crashed: see the walk below.

- **The layer's submitting thread is not busy all the time.** It waited for
  work 48 % of the window, ran the title's submissions 43 % of it and
  presented 8 %. Inside the submissions:
  - The refreshes on several threads took 9.9 %. The refreshes themselves
    mostly waited for the write watch's guards (`watch::guards_read`, and
    the guards' write lock): 3.2 %, with 0.5 % changing protections. Copying
    took 0.3 %.
  - The textures' fills reading title memory (`xmem::soft_read`) took 3.5 %,
    the kernel's write watch 2.0 %, copies into the card's memory 1.6 %,
    and a contended mutex 3.3 %.
- **The title's threads wait for our guards' lock.** Fourteen of its worker
  threads were in our write-fault handler (`watch::install::on_write`) in
  9,620 samples, 8,381 of them waiting for the guards' write lock
  (`watch::guards`): some 40 seconds of the title's threads in the
  window. `VIbe_FAULT_UNLOCKED=1` opens a guarded block without that lock.
  It is built and tested, and off unless asked for.
- **Our eight recording threads wait for the card.** They were in
  `host::settle_now` in 12,123 samples, about 1,500 each. A draw whose
  descriptor table finds the dynamic slots full settles the flights in the
  air (`settle_for_fence`), waiting for the card and for the submitting
  thread's lock, and then drops the draw if there is still no room. The
  slots come free when a flight lands, so the ring holds every table recorded
  but not landed: in busy places 100,000-170,000 slots a frame, in a ring of
  2^18. Nearly all are tables with a constant buffer, made afresh for each
  draw (6,700-17,000 tables a frame).
- **The walk of a thread caught without unwind data.** The first try of this
  run stopped 3 seconds into the profile with an access violation in the
  profiler's thread, inside `RtlVirtualUnwind`. A thread caught in a
  detour's copy of a title function's first instructions, which have
  pushed onto the stack, was read as a leaf. The walk went on from a word
  that was no return address. Walks of other threads now stop there
  (`crash::unwind_into`).

## Write faults without the lock, 14 minutes: 6 December 2026, late night

This run used the same build and switches as the profiled run before it,
with two changes:
- `VIbe_FAULT_UNLOCKED=1`;
- a profile of minutes 10-13 (`VIbe_PROFILE=600,780,4,…`), with all of the
  window in the world.

The world came at minute 1. The player drove through the city. They saw
stutter while driving, and signs that went stale as they came close. Near
the end, driving into shade, they saw a black wall that stayed until it was
some way behind.

- **Write faults without the lock gained nothing.** Minute for minute in the
  world, the frame rate and the submitting thread's work were those of the
  run before:
  - 9.9-12.4 fps in the world's minutes 2-5, then 7.4-10.0;
  - preparing 77-98 ms a frame in minutes 2-8, against 66-100 before.

  In the profile, the title's threads waited for the guards' lock in 16 % of
  their samples in the fault handler, against 84 % before. They now spin
  instead, while another thread opens the same block: each turn asks Windows
  whether the page is writable yet (`watch::writable`, in the loop after
  `open_unlocked`). That took 6,232 samples, about as much of the threads'
  time as the lock had taken, and it runs on the CPU. Leave the switch off. If
  it is taken up again, a fault that finds its block being opened should wait
  on a bit of ours, not on `VirtualQuery`.
- **The submitting thread sets the frame.**
  - Late in the run it spent 100-135 ms a frame on the title's submissions.
  - The card stood idle behind it for 42-46 ms a frame and was 59-65 % busy.
    Early in the world that idle time was 11-18 ms.
  - Two parts grew over the run, in both runs: the refreshes, from 16 to 29
    ms a frame, and the copies in the card's memory, from 15 to 35 ms.
  - The windows on the card tile by tile went from 800 to 1,400 over the
    same time, with 1.3 to 2.6 GB of tiles.
  - In the profile, mapping tiles took 6 % of the thread's time and waits
    for the guards' read lock took 8 %.
- **The look for textures to let go makes a hitch once a second.**
  - The texture table grew from 126,000 records to 347,000.
  - Over the card's budget, a look took 60-80 ms on the submitting thread:
    23 ms for the blocks being emptied, 13-21 ms for the list of the longest
    idle, and 25-34 ms letting go.
  - The looks came about once a second: 97 in the last two minutes, 66 of
    them over the budget. The run before had the same, 49 ms a look at its
    end.
  - That is most likely the stutter seen while driving. The profiler's own
    pauses added to it in minutes 10-13.
- **The card's memory was full, which explains the stale signs and likely
  the black wall.**
  - From minute 7, the card's use stood at 11.5-12.2 GB against a budget of
    10.9 GB. Of that, 1.6-2.3 GB was free room in texture blocks.
  - New textures waited for room 13 times, against 8 in the run before. The
    last four came in the run's last 16 seconds.
  - A slot written with another texture of the same kind keeps showing the
    old one until the new one's upload has run (`VIbe_KEEP_SHOWN`; 838,586
    so far). Those are the signs that went stale as they came close.
  - A slot written with a texture of another size or kind reads zeros until
    then: black, or full shade if the texture is a shadow's. The black wall
    came in that last stretch with no room.
  - The log does not say which slot it was. The other suspect is the cap on
    the air's light in a dark place (`VIbe_AMBIENT_AIR`).
- **Not the switch's doing:**
  - The queue of textures picked by index was as late as in the run before,
    minute for minute.
  - The one page that shaders touched every frame without a copy also shows
    in runs without the switch.

## The sweep over host copies alone, 18 minutes: 6-7 December 2026, night

The build of the run before, with the sweep walking only the textures that
have a host copy (`resource::HOSTED`), each part stopping after 2-3 ms. The
switches of the tested base, without `VIbe_FAULT_UNLOCKED` and the profile.
The player drove through the city. They found the performance very good and
saw no black wall; foliage still flickered and textures still came in late.

- **A look took 7 to 14 ms, against 60 to 80.** The parts: blocks being
  emptied 1.7-4.8 ms, memory not mapped 2.4-4.8, the list of the longest
  idle 0-3.7, letting go 1.0-4.6. The table grew from 128,000 to 346,000
  textures; 33,000 to 44,000 of them had a host copy.
- **The submitting thread's work fell.** Preparing was 43-65 ms a frame
  from minute 14 on, against 77-98 in the run before. The frame rate was
  9.0-14.6 fps in the world's minutes 2-6 and 6.0-11.9 after. The card was
  59-86 % busy and the title waited for it 11-43 ms a frame: in most minutes
  the card is now the slower side.
- **The card's memory is still full.** New textures waited for room 25
  times (13 the run before). At the last: 11,503 MB in use, 1,310 MB of it
  free inside texture blocks, against a line of 10,169 MB.

## Two fixes from the older build, 10 minutes: 7 December 2026, night

The build of the run before with the two fixes of item 14 of "What is next",
both on. The switches of the tested base. The player walked to the truck at
dusk, drove the highways into the city and out again, and crashed twice. The
video of it was looked at frame by frame beside the log (video time 0 is
07:17:06 in the log).

- **The fixes held and cost nothing.** 79-86 copies sent up only the dwords
  the title changed. The frame rate and preparing matched the run before
  minute by minute on like ground: 6.7-10.9 fps, preparing 35-90 ms a frame.
  No exploded geometry or lost light was seen.
- **Foliage still flickers.** By the trees at the start, clusters of leaves
  turn from dull red-brown to lit green and back between game frames. Two
  things of ours light them: the stand-in reads the title's light at 25
  single pixels of each cell, kept per cell for one frame only; and 170-490
  ray-tracing passes a frame do not run (the structure builder is off).
- **Draws dropped for want of descriptor slots:** up to 950 a frame in the
  two crashes, 40-60 a frame on average from 6 to 7.5 minutes in. The pool
  is 2^18 slots; the busiest frame asked for 267,000.
- **Textures late.** On the city highway 5,600-7,100 textures picked by
  index were due and not uploaded, the oldest 64-105 frames old (10-15 s).
  The card's use stayed 1-2 GB over its budget, with 1.0-2.9 GB free inside
  texture blocks, and new textures waited for room in 14 of 140 looks.
- To look at again by eye: the red truck nearly black on unlit roads while
  the road around it stays grey, and the whole picture pale violet for half
  a second in the first crash.

## Native structures and no stand-in, 5 minutes: 7 December 2026, night

The build of the run before with the steadier stand-in (item 15 of "What is
next"), but with `VIbe_AMBIENT=0` (the stand-in off), `VIbe_RT_NATIVE=1`
and `VIbe_TABLE_WAIT=10`. The ray activation and ray-hit shading passes
stayed left out (`VIbe_ACTIVATE_RAYS`, `VIbe_RT_RESOLVE` not set), so no
rays were traced. Five minutes of play: the house, the truck at night, the
highway, a crash. The video of it was looked at beside the log (video time
0 is 08:00:11 in the log).

- **All foliage magenta and violet, steady, from start to end;** lit
  windows violet too. It is the title's own diffuse light: with the stand-in
  off, nothing drops the magenta the probes' memory holds (the filter in
  the stand-in's raise). Two switches changed at once, so this run cannot
  say whether the native structures added to it. Some of that light is red
  or pink, which the filter does not catch: a likely part of the red-brown
  leaves flickering in the run before, where up to four times the estimate
  of the title's light is kept.
- **The native structures cost the card and bought nothing.** 24,413 bottom
  levels built and 82,269 refitted, 400-730 MB of them; the card's time
  rose from 28.5 to 39.2 ms a frame, and the submitting thread waited for
  the card 21 ms a frame against 9. The frame rate held (8.7 fps against
  8.4, preparing 72 ms against 69): the thread's own work still sets it.
- **The slot wait helps in small shortages, not in big ones.** It cost 2.2
  ms a frame on average. Draws dropped for want of slots fell by about a
  third a minute, but the crash replay still dropped 100-290 a frame for
  seven seconds, the 10 ms spent each frame. The pool cannot simply grow:
  the host heap holds 1,000,000 views, and the title's own reach about
  720,000.
- **Textures late:** on the drives the textures picked by index were
  served 20-44 frames after they were due on average, up to 118. The tested
  base has the pass's catch-up off (`VIbe_TEXTURE_CATCHUP=0`). The card's
  use stayed under its budget but for two short spells of 230-550 MB over.

## The stand-in against the title's rays, 5 and 7 minutes: 7 December 2026, night

Two runs of the same build on the same route (the house, the truck, the
highway, a crash), with the stand-in on (`VIbe_AMBIENT=0.8`) in both. The
first had `VIbe_TABLE_WAIT=10` and no ray tracing. The second traced the
title's rays on the PC's structures (`VIbe_RT_NATIVE=1`,
`VIbe_ACTIVATE_RAYS=1`, `VIbe_RT_RESOLVE=1`) and had no slot wait. Both
videos were looked at beside the logs (first video 0 s is 08:19:19 in the
log, second 08:29:33).

- **The stand-in alone: the best frame rate yet.** 10.4 fps (6.4-13.2),
  preparing 54 ms a frame, the card's time 21 ms. Foliage held still at the
  house and at the truck, frame by frame: none of the red-brown and green
  flips of the night before. The card's use stayed 0.3-0.8 GB under its
  budget.
- **The rays: fuller light, half the frame rate.** The first 100 seconds
  ran at 3 fps while 2,700 new pipelines were made. After that, 5.8 fps,
  a quarter of the time under 4.
  - The title's lists took 83 ms of the card a frame against 55; the walk
    programs are among the dearest of them.
  - Our threads took 925 ms a frame (all of them together) to translate
    about as many calls as took 450 ms without rays. The title waited 110 ms
    a frame at its presents for them, against 25. The submitting thread's
    lock waits rose from 8 to 30 ms a frame.
  - About 1.5 GB more of the card: 850 MB of PC structures (none
    compacted; `VIbe_RT_COMPACT` is off) and 720 MB of title memory copied
    for the walks. On the road where the first run stayed 0.7 GB under the
    budget, this one went up to 1.6 GB over.
  - Draws dropped for want of slots in 159 seconds, 63 of them at 100 or
    more a frame, against 25 and 4 in the first run; this run had no slot
    wait. Our threads waited for the card in settles 36 ms a frame for "a
    blocking fence wait", against 6: a table that finds the slots full
    settles so, as do the title's own fence waits.
  - The walks themselves are cheap: the native node test answers them in
    two nodes a candidate. The four walk programs the older build
    timed took about 4 ms of the card a frame together;
    there, walking every box, the largest alone took 27.8 ms. Its walk cap
    (a switch of its own) would save little here.
- **Textures late in both.** Served 3.7 frames after they were due on
  average without rays (about 0.4 s), 6.2 with them (about 1.1 s); up to
  6,500 and 10,100 slots due at once. And 124 and 75 textures changed with
  no write of their slots, shown stale until a look found them.

## Compaction with the rays: two hangs, 7 December 2026, night

Two runs with the ray switches of the run above plus `VIbe_TABLE_WAIT=10`
and `VIbe_RT_COMPACT=1` (started 08:47:49 and 08:50:15). No video.

- **Both ended with the card hung** (0x887A0006: the device removed). The
  first went 100 s, 29 s after the PC structures began; the second 89 s, 25 s
  after. In both the submitting thread had sent nothing for 2 s, with 36-37
  submissions on the card. The card stopped on one command for the system's
  2-second limit.
- **Both hung 2-4 s after the same scene change.** In one second 150-170
  pipelines were bound for the first time, new shadow maps were made, and
  the card ran out of room for textures. The ray run without these two
  switches got past the same change (153 new pipelines, 44 s after its
  structures began) and ran 7 minutes.
- **Compaction is the likely cause.** The slot wait only waits for slots
  given back as before; it does not change when a slot is used again.
  Compaction is the only new work on the card, and its cycle fits: the sizes
  are read 16 frames after a build, the copy made, and the swap done 16
  frames after that. The scene's new structures are built at the change. No
  structure was turned down, and no allocation failed.
- **What it saved.** 196 and 205 MB of PC structures 25-35 s after they
  began, against 297 MB at that point without it. But the originals wait
  about 112 frames before they are let go: the second run held 600 MB of
  pools (334 MB of it waiting), against 276 MB.
- **One weak spot, not shown to be the cause.** Both waits take a fence
  stamp while the title's list is still being recorded. That stamp counts
  only the submissions sent or queued before the list. So only the 16-frame
  counts make sure the copy has run before the swap. A list the title held
  back that long would leave the top levels naming a copy not yet made.
- **No breadcrumbs:** the release build keeps no device-removed data. A
  diagnostics build with `VIbe_D3D12_DRED=light` names the list and the
  command that hung.

## The rays with the slot wait, 6 minutes: 7 December 2026, night

The ray switches with `VIbe_TABLE_WAIT=10` and no compaction (started
09:02:40, stopped at 09:08:44; video 0 s is 09:04:38 in the log). The same
route: the house, the truck, the highway, a crash, the toll booths. The
only switch changed from the ray run of 08:26 is the slot wait.

- **Past the scene change.** 158 pipelines were bound for the first time at
  09:04:01, 20 s after the PC structures began: the moment both compaction
  runs hung. This one went on. Compaction made those hangs.
- **No compile at the start.** No pipeline was waiting to be made after the
  first second: the library held the 2,700 the last ray run made.
- **8.0 fps against 5.8** (10.4 without rays), under 4 in 3 of 55 lines
  against 14 of 57. Driving out of the house it fell to 4.5-5.5 fps for
  15 s, the card at 94-132 ms a frame.
- **The slot wait did most of it.** Measured from the end of the old run's
  compile:
  - Draws dropped for want of slots: 1,284 in 68 seconds, against 28,329 in
    159 (25 seconds without rays). Waited for slots: 4.3 ms a frame.
  - Our threads translated 50,400 calls a frame in 608 ms (all threads),
    against 56,600 in 890. The title waited 47 ms a frame at its presents,
    against 106 (24 without rays).
  - Settles for "a blocking fence wait": 19 ms a frame, against 36 (6
    without rays). The submitting thread's lock waits: 20 ms, against 30.
  - The card's use was 170 MB under its budget on average, against 220 MB
    over; at most 1.3 GB over, against 1.6 GB.
- **What the rays still cost.** The title's lists took 79 ms of the card a
  frame, against 85 with rays before and 59 without. Our structure passes
  took 3.5 ms. PC structures: 573 MB at the end.
- **Textures as before.** 6.5 frames late on average (about 0.8 s), up to
  9,949 slots due at once; 113 textures changed with no write of their
  slots. The slot wait was not meant to change these. The frames looked at
  every 10 s show the textures there at the toll booths.

## Texture catch-up with the rays, 3.5 minutes: 7 December 2026, night

The switches of the run above with `VIbe_TEXTURE_CATCHUP=1` (started
09:17:03, rays from 09:18:13, stopped at 09:21:43), on the same route to the
toll booths. No video. The player saw the signs coloured right with their
badges, no long black stretches of road, and small marks on the road that
smoothed out on approach. The lamps of some road signs stayed dark at night,
and there were slow stretches.

- **Textures on time.** 1.8 frames late on average against 6.5 (about
  0.2 s against 0.8), the worst 39 frames against 117. At most 6,150 slots
  were due at once, at the start; after the first 10 s mostly under 900,
  against up to 9,949.
- **No cost in the frame rate.** 8.6 fps against 8.0. Preparing took about
  60 ms a frame after the first second, as before. The pass took 1.0-1.5 s
  of every 5 s, as it did without catch-up.
- **The slow stretches.**
  - 09:19:42-09:19:52, 3.4 fps: the card was idle 70 % of the time and our
    threads were not behind. The title waited about 240 ms a frame at its
    presents while pipelines new to the area were made (4 at once, up to 14
    draws a frame left out for them).
  - 09:20:43-09:21:10, 5-7 fps: the busiest stretch of the road (9,000-10,000
    draws a frame). Preparing took 84-107 ms and the card 49-114 ms a frame.
    The run of 09:02 slowed in the same place.
- **Still open.** The dark lamps of road signs, and 76 textures changed with
  no write of their slots.

## The rays for 9 hours 21 minutes: 7 December 2026

The switches of the catch-up run, with textures painted through another
view looked at every frame (`VIbe_RECHECK_SHARED`, built, not committed).
Started 09:37:35, stopped 18:58:52. Played until about 11:00, then left
standing for over seven hours, then played again from about 18:28 and
stopped where it began. No video. The player saw stale textures and pop-in
at the start, and at the end many stale or missing textures, wrong light,
stutter and blur.

- **Nothing wore down with time.** The PC's memory stayed at 17-19 GB in
  use and 35-36 GB committed from 10:00 to the end. The frame rate held at
  9-11 fps all through the standing hours. The PC structures stayed near
  540 MB.
- **The end was the start again.** Back in the first area the run had
  6.1-7.6 fps, the card at 54-93 ms a frame, and up to 5,065 draws dropped
  for want of slots in three minutes. Its first 25 minutes there had
  5.9-7.2 fps, 45-84 ms, and up to 8,107.
- **The card was full for nine hours.** From 09:50 on, every five-second
  line of the texture queue but a handful said "no room, new textures
  wait". Textures already on the card were brought up to date (served 0.6-1
  frames after due), but new ones waited: the missing textures. Use stayed
  near 12-13 GB against a line of about 10.2 GB, on standing as well. At
  the end, 11.2 GB counted against the line of 10.2 GB: copies of title
  memory on the card 4.4 GB (windows 3.3 GB, buffers 1.1 GB), host copies
  of textures held by slots alone 1.8 GB (1.4 GB of them not asked for in
  30 s), PC structures 0.84 GB.
- **Not asked for is not unread.** A texture the title picks by index is
  asked for when its slot is made, uploaded or looked at again, and after
  its last look not at all, however often shaders read it. So most of the
  1.4 GB may well be on screen: letting those slots go would blank them,
  with nothing to bring them back until the title writes the slot again.
  Only a mark of the slots shaders read would tell them apart.
- **The rays take the room.** Lines with no room: 1 of 70 without rays; 21
  of 84, 15 of 66 and 2 of 49 in the short ray runs; all but a few in this
  one after its first 12 minutes.
- **The every-frame looks work.** After a texture was noted, 128 of its 185
  finds came from looks the next frame. The other 57 were looks booked
  before it was noted, all in the first minutes. The 64 places were filled
  by 11:12; 14 finds were of textures never noted.
- **No title slot past the host heap** in the whole run: the cap of
  1,000,000 views did not leave textures out.

## The shaders' marks of the slots they read, 12 minutes: 7 December 2026

The switches of the catch-up run with `VIbe_SLOT_READS=1`, after a warm-up
that translated every program again (the translator had changed). Started
20:22:56, stopped 20:35; video from 20:26:42, at night on the usual route.

- **The first 6 minutes made pipelines.** Every program's code had
  changed, so every host pipeline was made again: 1,300 to 2,400 waited to
  be made until 20:29, draws went without (up to 610 in a 5-second line),
  and the run held at 3.0-3.3 fps. The warm-up translates programs; it
  makes no pipelines. Over the whole run 4.7 fps, from 20:31 on 6.3.
- **The marks cost little on the card.** Over the same pipelines, a
  binding took 6 % longer than in the first 80 minutes of the run of 9
  hours (compute 9 %, draws 4 %).
- **A full card costs more.** The same pipelines took 24 % longer in the
  run of 9 hours (compute 28 %) than in the two short ray runs, neither
  with the marks. Those stood well under the card's budget (on average 0.9
  and 1.9 GB under); the long run and this one at it or over (here over in
  64 of 103 looks). Over it, Windows moves memory to the PC and the card
  reads it from there.
- **Half of what slots alone hold is not read.** Of the host copies held
  only by slots and not asked for in 30 s, shaders read through a slot of
  0.35-1.2 GB in the last 30 s, and not through any of 0.45-1.6 GB.
- **No root signature was refused** with the one more root view a stage.

## Unread slots let go, 7 minutes: 7 December 2026

The switches of the run above, with the warm-up now making pipelines
(`VIbe_WARM_PIPELINES=1`: 4,548 made in 306 s, 1 not, its program not
translated) and the slots no shader read let go. Started 21:44:24, in the
world from about 21:45:50, stopped 21:51:24. No video.

- **No pipelines made in the world.** None waited to be made after the
  menu; 1 to 9 draws a line went without one.
- **7.5 fps against 5.9** in the run above after its pipelines were made
  (under 4 in 1 of 55 lines against 13 of 56); 8.0 and 8.6 in the short
  ray runs.
- **Under the budget most of the time.** The card's use stood 89 MB over
  its budget on average, against 328; at most 732 MB over, against 2.0 GB.
  The title's lists took 62 ms of the card a frame, against 100 in the run
  above and 79 in the ray run with the slot wait.
- **What went.** Four lets-go, the first of 284 MB (2,886 slots), then
  63 MB each: 10,525 slots (815 MB) in all. 2,850 were read again and
  came back.
- **The card is no longer the limit.** It ran about 70 ms of a 133 ms
  frame. The submitting thread took 117-148 ms a frame: waiting for the
  submission lock 12-51 ms, the lists' steps 25-37, copies in the card's
  memory 17-29, refreshes 17-24.
- **The lock was the settles'.** 3.5 settles a frame for blocking fence
  waits, 35 ms of waiting for the card, all under the submission lock.

## Draws on as slots come free, and mimalloc, 8 minutes: 7 December 2026

The switches of the run above; the layer with the settles landed first
(`VIbe_LAND_FIRST`), draws short of slots going on once enough are free, and
mimalloc under our allocators. Started 22:42:23, in the world from 22:42:55,
stopped 22:51:13. No video. The player saw the same texture errors as
before, and possibly wrong dynamic light.

- **The waits went.** The submitting thread waited 1-19 ms a frame for the
  lock; 3.4 waits a frame ended early, as slots came free; our threads
  waited 64 ms a frame in such settles, against 158 in the run before.
- **7.8 fps**: 9-10.5 in the first five minutes, then 6-7 once the card
  went over its budget (by 0.6-1.4 GB from 22:45:52; 793 MB on average,
  against 23 MB under in the run of 15:15). The title's lists took 82 ms
  of the card a frame.
- **What filled the card.** At the end, against the run of 15:15: windows
  of title memory on the card 2.8 GB against 1.6, host copies in the
  card's memory 3.9 GB against 2.7, holes in the texture blocks 1.5 GB
  against 1.2, PC structures 0.85 GB against 0.72.
- **Letting go cost what it saved.** 21,131 slots (2.6 GB) went unread for
  60 s; 7,067 of them were read again. A slot let go is a null view: until
  the marks see it read (every 8 frames) and it is uploaded again, about
  1-2 s, shaders read zero through it.
- **Nothing new in the warnings.** As in every run: no stand-in for the
  indirect light's miss tables, shaders reading pages with no copy (3-4 a
  minute), 29 refused creations of a pipeline named for DirectStorage.
  Textures changed after their upload with nothing to tell of it rose from
  12 to 27 to 39 a minute over the last three runs (the log stops counting
  at 200).

## Without the marks, 5 minutes: 7 December 2026

The switches of the run above without `VIbe_SLOT_READS=1` (started 23:02:33,
stopped 23:07:50). No video. The player saw a little less stale pop-in.

- **Three minutes making pipelines.** The switch is in the shader cache's
  key, but the launcher did not know it as a translator's switch (it was
  read outside the translator's source), so no warm-up ran: up to 1,128
  pipelines waited to be made until 23:06, at 2-3 fps. The translator now
  reads it (`slot_reads_asked`), so a change of it brings a warm-up.
- **After that, 8.9 fps** over 1.5 minutes, against 8.3 in the same
  minutes of the run above. The card stood 217 MB over its budget on
  average, against 684 then.
- **The card is the limit.** The title's lists took 81 ms of it a frame,
  our compares 5.8, our copies 3.3, our ray structures about 3; the frame
  112 ms; the submitting thread 53 ms. No pipeline stands out: the
  largest, one dispatch, took 3.6 ms a frame.
- **Nothing to take back for free.** The windows on the card were all in
  use (798 alive, none idle), title buffers copied twice at most 65 MB,
  and the texture blocks' free space lay in the blocks being emptied.

## The texture errors on screen, 21 minutes: 7 December 2026

The switches of the run above (started 23:37:03, stopped 23:58:10), with
`VIbe_TEXTURE_NO_WAIT=1`. Screenshots, no video: black blotches on roads,
orange and pink scribbles, a road black with glowing orange lines, blank
white or black signs and billboards, a green streak.

- **8.9 fps** from 23:39 (3 of 217 lines under 4). The title's lists took
  80 ms of the card a frame, our compares 7.9, our copies 3.7.
- **Over the budget most of the time**: 912 MB on average, 2.6 GB at most
  (113 looks). At the end the texture blocks held 1.2 GB free between
  their textures; 26 blocks had been given back, 122 left alone after a
  minute, and 32,872 textures (3.9 GB) moved to empty them.
- **New textures waited for room in 175 looks of 237** ("no room, new
  textures wait"; this said "no such line" at first, which was wrong). A
  slot of a new texture waits and shows nothing until there is room, so
  the blank signs can be the room gate's (the run below).
- **One program that does not translate ran**: compute 6b82bc7d22016cb5,
  a console wave of 64 with no lowering to 32 lanes, first bound at
  23:41:27; each of its dispatches is dropped. The overlay's 224 of 25,761
  that do not translate are the whole catalogue's; no other was bound.
  They cost nothing on the card (their work is dropped); one could be
  light the scene misses.
- **The black blotches are likely the title's decal pass.** A VTLE build found
  that the decal resolve e4a9f58e3acfcf7b leaves black 8 x 8
  tiles on the ground at scene widths that are not a multiple of 128. It
  ran here, the same build's (with its vectorized twin c4183d3cbee28e8e),
  and balanced at 2560 x 1440 renders 1484 x 835. That build's fix is a
  replacement shader, which we do not take. Item 21 is the test.

## The scene at 0.6, on video, 6 minutes: 7 December 2026

The switches of the run above with `VIbe_SCENE_SCALE=0.6` (1536 x 864),
and items 19 and 20 built in (started 00:36:21, stopped 00:42:00). A video
of 382 s, looked at frame by frame.

- **8.3 fps**; the title's lists took 94.9 ms of the card a frame. The card
  was 208 MB over its budget on average (a short run).
- **New textures waited for room in 42 looks of 62**, and the oldest slot
  due waited up to 402 frames (about 50 s).
- **On screen:** the minimap pale until about 250 s; signs black from 261
  to 279 s; a road black with glowing green and yellow lines at 372-378 s;
  a trailer's texture blocky at 378 s. These are what slots that wait show:
  nothing, or a texture's first upload. Frames every 3 s over 288-369 s
  showed no black blotches on the roads (not enough to say they are gone).
- **Cold blocks (item 19) did almost nothing:** 1 to 4 blocks went cold.
  A block is stamped whenever any of its textures is asked for, and nearly
  every block has one that is.
- **Views left alone beside another (item 20):** 32,770 and more. The signs
  still went black, so the stale rule was not all of it.
- **The card at the end:** host copies of title buffers 3,006 MB (4,265),
  host copies of textures 3,123 MB and 412-666 MB free in their blocks, the
  heaps of windows 1,184 MB, the rays' pools 476 MB (278 MB of it holes)
  and their own buffers 282 MB.

Item 22 is the fix tried next.

## The rays kept first, on and off, 6 and 4.5 minutes: 8 December 2026

The baseline's switches, with items 24 and 25 (started 04:07 and 04:15,
both the diagnostics build); the second with `VIbe_RAYS_KEPT_FIRST=0`. No
video. The player saw the first look better; in the second, water and sky
flickered black, as in the baseline.

- **The rays' programs took the same.** 7.5 ms a frame in both
  (`915ed81ea580a276` 2.2 against 2.0, `1f1fbd86759b3da2` 3.7 against 3.8,
  `34fb51b8a0312e82` 1.7 against 1.8; the baseline 8.3), the PC structures'
  builds 3.3 against 4.8 ms. The title's lists took 93 and 90 ms of the
  card a frame (the baseline 97). From the first minute on 8.4 and 8.9 fps,
  the baseline 8.2 over the same minutes. Keeping the structures first made
  no difference to be seen.
- **The card's use as in the baseline, minute by minute:** 11.4-13.0 GB in
  the first five minutes against 11.9-13.2 (12.8 GB at five minutes against
  15.0). Neither run went as far into the city, where the baseline rose.
- **Blocks being emptied took new textures** 16 to 31 times in each run.
  The first ended with 82 blocks, 219 MB free in them, none being emptied,
  and 16 drains given up; the baseline at the same minute 100 blocks, and
  27 given up at its end.
- **The black flicker goes with pages read before they had a copy.**
  "Shaders touched pages that had no copy (those accesses read 0 ...)": 30
  in the baseline (two bursts, 03:34:20-32 and 03:37:10-16), 13 in the
  second run (04:18:49-53), none in the first. Draws dropped for want of
  descriptor slots came in bursts in all three (up to 275 a frame in the
  first). Not shown to be the cause: no video to match the moments.

## The release build with the older build's five, 6.5 minutes: 8 December 2026

The release build with the five changes brought over from the older build
(below), DLSS at quality, the scene at 1706x960, the default keyboard and
mouse profile (started 02:02; `run-20261208-020259.txt`). The player saw the
picture and the pace as much better than the run before. Not like for like
with the runs of 7 December: those were the diagnostics build at balanced
with the scene at 0.6.

- **8.1 fps in the world** (7.2-9.4), about 9,100 draws, preparing 52.6 ms
  a frame. The title's lists took 101 ms of the card a frame; the card was
  92 % busy.
- **The card was over its budget the whole way:** 12.1 GB used of 10.8 GB
  on average, 13.2-13.4 GB by minute 5, with 2.5 GB in shared memory. New
  memory was waited for 45,000 times, 29 s in all, the longest 1.78 s.
- **Where the card's memory was at minute 6:** textures 6.2 GB (66,564
  copies; 21,079 held only by slots, 1.8 GB, 16,260 of them idle for 30 s,
  1.2 GB); write-combined copies 2.8 GB; PC structures 1.6 GB; buffer
  copies 1.1 GB; tiles of windows 0.9 GB.
- **The PC structures: half of their memory was not in use.** Of 1.6 GB,
  672 MB in 78 pools held 306 MB of structures and 293 MB of holes (19
  pools under a quarter full), and 331 MB of buffers waited to be let go.
  - The cause is churn. In 6.5 minutes 27,749 bottom levels were built and
    21,747 dropped (14 GB of them), for 700-2,200 alive at a time. 11,384
    were given up because no top level named them (455 made again). The
    other 10,400 were ones the title built again at the same address with
    another triangle count: each got a new place, and its old place waited
    about 11 frames for the card.
  - Building them without `ALLOW_UPDATE` would save nothing: this driver
    asks for 10 % more room without it (`prebuild_ratios`, 4,096 nodes:
    576,896 bytes against 522,880).
- **The copies at their place did not end the wait.** 8.2 constant fills a
  frame were read on the card behind such a copy, yet 0.24 submissions a
  frame were still refused for the same reason, and the submitting thread
  waited 22.4 ms a frame for flights. A diagnostics run names the step.
- **The submitting thread's frame:** 28.7 ms in the lists' steps (18 ms of
  it refreshes; about 7,000 of 8,400 copy nothing), 16.3 ms copies in card
  memory, 11.2 ms planning card steps, 6.4 ms the write watch.
- **The dearest pass:** pipeline [vertex `e732a8b4bea4c0dd`, pixel
  `456f02b52910aabc`], 8.4-8.7 ms a frame in one binding. The PC
  structures' builds took 2.5-6.5 ms.
- **Pipelines:** 1,066 were being made at the start, none after 4.5
  minutes. The warm-up before found all 4,884 already made (17 s). The one
  before that made them all again (346 s) because the program's path had
  changed from `target\diag` to `target\release`: the driver's cache goes
  by the path.

**Changed after this run** (in the run of 02:21, below): a bottom level
the title builds again with another triangle count stays in its place when
the place has the room and is not more than twice what it needs
(`VIbe_RT_IN_PLACE`, on; `0`: a new place each time). One that outgrew its
place gets an eighth more than it needs. The top levels not built in that
call are built again in it, so none names the old shape. The log's line
counts them ("built again with another shape in their place").

## Rebuilds in place, and into the dense area, 8.5 minutes: 8 December 2026

The run above's build with `VIbe_RT_IN_PLACE` (started 02:21;
`run-20261208-022124.txt`), the default controller profile. The control
route until about 02:25:20, then on into a denser part of the city, then
standing there from 02:28:51. The player saw no fault in the picture, only
the slower pace in the dense part.

- **The control route: about 9.7 fps**, against 8.1 in the run above
  (02:22:41 to 02:25:20, 5,500-8,800 draws; 12-15 fps where the draws fell
  under 3,000). Preparing 37-57 ms a frame.
- **The dense part: 5.5-7.8 fps** at 9,000-12,000 draws, and 7.8 fps
  standing in it at 10,400.
- **Standing there, the card is the limit.** A frame took 127 ms. The
  title's lists took 73 ms of the card in 2,601 bindings of 1,291
  pipelines; the submitting thread prepared for 29 ms and stood waiting
  for the card 84 ms, all of it for title memory the title read back. No
  pipeline stands out: the five largest took 20 ms together
  (`ab5455fc6abb804f` 6.2, `e732a8b4bea4c0dd`/`456f02b52910aabc` 5.7,
  `191ecaed66eea3b1` 4.1, `915ed81ea580a276` 2.3, `1f1fbd86759b3da2` 2.1).
- **The card went from 0.5 GB over its budget to 3.8 GB over.** 11.0-11.6
  GB in use on the route, 14.3-14.9 GB in the dense part, of a budget of
  10.5-11.0 GB, with 2.5-2.8 GB in the PC's shared memory. What grew:
  PC structures 0.6 to 1.4 GB, windows' tiles 1.3 to 1.7 GB, textures the
  rest. (The line "host copies in the card's memory", 2.9 to 3.9 GB, is
  not a part beside these: it is the buffer copies, 1.1 GB, plus the
  windows by their whole span, of which only the tiles are memory.)
  Textures held only by slots and not asked for in 30 s stood at
  1.4-2.1 GB throughout.
- **New memory was waited for less:** 46,800 times, 11 s in all, the
  longest 30 ms, against 29 s and 1.78 s in the run above.
- **Rebuilds in place: a third of them.** 5,933 bottom levels were built
  again with another shape where they were. About 11,000 more still moved:
  their place was too small, or more than twice too large. On the route
  the buffers waiting to be let go fell to 0-25 MB most of the time
  (331 MB in the run above), and the pools held 480 MB against 672. Their
  holes stayed: 190-230 MB.
- **The holes are what a few survivors pin.** Standing still at the end,
  917 bottom levels were left: 189 MB of them in 77 pools of 716 MB, 526 MB
  of holes. A pool is given back only when empty.
- **In the dense part the large structures took most.** 600-900 MB in
  40-65 buffers of their own (structures over 4 MB), against 55-250 MB in
  6-15 on the route.

**Changed after this run** (in the run of 02:39, below):

- Bottom levels left in a pool under a quarter full are built again in
  fuller pools of their kind, 4 MB a frame at most, so the pool empties
  and is given back (`VIbe_RT_MOVE`, on; `0`: they stay). Only ones a top
  level named in the last 60 frames, and only when the other pools have
  twice the room. They are built from the title's structure as any other
  is: no structure is copied on the card, which is what compaction did
  when it hung.
- The memory line now says how much of the structures is all opaque, none
  opaque and mixed. A mixed one has two geometries, each with room for
  every triangle, so it takes twice the bytes; one with no note of its
  triangles is taken as mixed. If most of the large ones are mixed, that
  is the next thing to cut.

## The mover, and 26 minutes in the dense part: 8 December 2026

The run above's build with `VIbe_RT_MOVE` (started 02:39, stopped 03:06;
`run-20261208-023952.txt`). Out of the control route by about 02:47 and in
the dense part of the city from then to the end. The card did not hang.

- **7-9 fps on the route, 5.5-8 in the dense part**, with single 5-second
  lines at 2.4-3.9 where one or two pipelines were made or a settle ran
  long. 9-12 fps where the draws fell under 5,000.
- **The card's use rose the whole run:** 11.1 GB at 02:41, 12.4 at 02:48,
  14.3 at 02:51, 15.0-15.6 by 02:54, 16.0-16.9 from 03:00, of a budget of
  10.2-11.0 GB. The system counted 17.3 GB at the peak, 2.7 GB of it in the
  PC's shared memory.
- **What rose with it** (02:41 to the peak near 03:02):
  - Texture blocks 69 to 106 of 64 MB (4.4 to 6.8 GB). Textures held only
    by slots 1.9-3.3 GB, 1.2-2.3 GB of them not asked for in 30 s.
  - Windows' tiles 1.4 to 2.0-2.8 GB (768 to 1,200-1,500 windows).
  - PC structures 0.8 to 1.2-1.8 GB.
  - Buffer copies stood at 1.1 GB; title memory by address about 1.6 GB.
  - These make about 14 GB of the 17.3. No line counts the rest (render
    targets, upload memory, our own buffers): a count of all of it beside
    the system's is wanted.
- **The mover works.** 2,603 bottom levels (840 MB) were built again in
  fuller pools, and 316 pools were given back (40 in the run before, over
  8.5 minutes). The holes still came and went with the churn, 70-330 MB:
  115,363 bottom levels were built and 50,068 given up in the run.
- **Mixed structures are over half of the structures' memory.** 170-620 of
  1,100-3,000 bottom levels are mixed, and they held 0.3-1.2 GB of
  0.6-1.7 GB; at the peak 619 held 1,226 MB of 1,589. All opaque: 730-2,240
  in 120-360 MB. Each mixed one has room for every triangle twice.
- **Rebuilds in place:** 16,488 in the run.

**Changed after this run** (in the run of 03:13, below): with
`VIbe_RT_MIXED_SINGLE_KB=<n>` a mixed bottom level of `n` KiB or more is
built as one geometry of triangles none of which is opaque: half the room
and half the build, and the shaders test its opaque triangles themselves,
as they do for every structure without `VIbe_RT_NATIVE_OPAQUE`. Off unless
set: what the walks cost more is not known. A run with
`VIbe_RT_MIXED_SINGLE_KB=1024` against this one tells: the rays' programs
(`915ed81ea580a276`, `1f1fbd86759b3da2`, `34fb51b8a0312e82`) in the card's
time, and the mixed megabytes in the memory line.

## Large mixed structures as one geometry, 23 minutes: 8 December 2026

The run above's build with `VIbe_RT_MIXED_SINGLE_KB=1024` (started 03:13,
stopped 03:36; `run-20261208-031304.txt`). The route and then the dense
part, with stops. The card did not hang. Not the same drive as the run
above, minute for minute: the figures are of the whole runs.

- **The structures took about half.** Mixed ones held 16-131 MB against
  250-1,315; those with no opaque triangle 24-389 MB against 0-9. In
  buffers of their own (structures over 4 MB) 8-307 MB against 150-1,104.
  All of them at their largest about 0.9 GB against 1.75.
- **The rays' programs: about the same.** A binding of `915ed81ea580a276`
  took 1.1 ms against 1.3, of `1f1fbd86759b3da2` 4.1 against 3.2, of
  `34fb51b8a0312e82` 2.2 against 2.1: 7.4 ms together against 6.6.
- **The card's time fell.** The title's lists took 82.5 ms a frame on
  average against 95.7; the frame rate's median with over 2,000 draws was
  8.5 fps against 7.6.
- **The card's use: 11.6-14.7 GB** against 11.7-17.6 in the run above, of
  the same budget. Still 1-4 GB over it in the dense part.
- **Standing in the dense part** (03:32-03:34, 8,800 draws): 8.7 fps, the
  frame 115 ms, preparing 32 ms, waiting for the card 50 ms. In the run of
  02:21, standing at 10,400 draws: 7.8 fps, 127 ms, 29 ms and 84 ms.

**Changed after this run** (built and tested; not yet in a run):

- The switch is on at 1024 unless set; `VIbe_RT_MIXED_SINGLE_KB=0` builds
  mixed ones with two geometries as before.
- A count of all the memory we ask the device for, by what it is for
  (`crate::ledger`; `VIbe_MEMORY_LEDGER=0`: not counted). Every committed
  resource and every heap is noted with a name where it is made, and the
  note takes its bytes off when the resource goes. A line every 30 s
  ("memory we asked the device for, by what it is for") gives each name's
  megabytes, the sums of the card's kind and of the kind the CPU maps, and
  what the system counts more than that. Noted: texture blocks, textures
  with memory of their own (targets and written ones apart from the
  others), depth twins, the tiles' heaps of windows and of texture levels,
  the PC structures and their buffers, and the host's five kinds of buffer
  (`uav_buffer`, `mapped_card_buffer`, `shared_buffer`, `upload_buffer`,
  `read_back_buffer`). Not noted: swap chains, the upscaler's own memory,
  descriptor heaps, lists, and a few buffers of a few kilobytes. The
  buffers are named by the kind made, not by who asked: `uav_buffer`
  holds the buffer copies, the copies by address and more, to be told
  apart by the lines each of those has.

## The memory count, a white sky and a black flash, 7 minutes: 8 December 2026

Release build with the memory count, the run of 03:48
(`run-20261208-034806.txt`), the route and on toward the city. No hang.
Median 7.8 fps (5.7 to 11.8 for the middle four fifths). The user saw the
sky flash black once during a slowdown, and near the city the sky and haze
go white, as if with too much bloom (a capture at 9 fps on the highway).

**What the count says.** It closes: the system counts about 1.1 GB more of
the card's own than what is noted (0.9 to 1.1 GB in all 14 lines), which is
the swap chains, the upscaler, the driver and what has no note.

| At the end (10:55:49 UTC) | MB | Alive |
|---|---|---|
| Texture blocks | 5,824 | 91 |
| Buffers shaders write (`uav_buffer`) | 2,660 | 4,531 |
| Tiles of windows of title memory | 2,048 | 128 |
| Textures with their own memory: targets, depth, written | 1,930 | 864 |
| Ray tracing: PC structures and buffers | 980 | 111 |
| Colour twins of depth textures | 202 | 176 |
| Noted, of the card's kind | 13,655 | |
| The system's count of the card's own | 14,726 | |
| The PC's memory shared with the card | 2,629 | |

- The card's own use went from 9.9 GB on entering the world to 14.7 GB in
  seven minutes. Texture blocks grew most (4.0 to 5.8 GB), then
  `uav_buffer` (1.8 to 2.7 GB with the count steady near 4,530, so the
  growth is the arenas of title memory by address, 64 MB each), the
  windows' tiles (1.5 to 2.0 GB) and the targets (771 to 864 textures).
- The ray tracing structures are now the fifth item, under 1 GB.
- The line's own sum was wrong: it set the card's and the PC's counts
  against both kinds noted, and `shared_buffer` counts 8.4 GB of twins made
  not resident, which take no memory until used.

**The white sky and the black flash.** Two things in the log go with them.

- New textures of layers and volumes held back for room. A texture that is
  not one plain 2D texture has no small copy, so over 128 KiB its slot
  showed nothing while the card had no room. This run looked at far more of
  them while held back: 11 of 83 five-second counts had over 100 MB of them
  (0, 2 and 1 in the three runs before), up to 479 looks and 319 MB in five
  seconds, all between 10:50:15 and 10:51:40, on the way in. The sky and
  cloud tables are volumes and the light caches have layers. Textures of
  one level were held back too, but less than in the runs that looked
  right, so they are left as they are.
- Pages of title memory read before they had a copy: 20 in five bursts
  (10:51:30, 53:05, 54:01, 55:08, 56:00), each as the dispatches that read
  by address went from 16 a frame to 20 to 31. None was among the pages
  remembered as given back, and 13,977 pages had been given back by then;
  the line could not tell a page never held from one given back over 600
  frames before.

Not proven which of the two made which fault: no run has had one without
the other.

**Changed after this run** (built and tested; not yet in a run):

- Layers and volumes of at most 4 MiB of title memory are made whole while
  the card has no room (`VIbe_SHAPES_WHEN_FULL_KB`, 4096; `0`: they wait as
  before). The five-second line counts them apart.
- Pages given back are remembered for 2,400 frames, not 600, up to 32,768
  of them, looked at over 32 frames. The ten-second line now says how many
  of the pages found without a copy had been given back longer ago than
  that, and how many were never held.
- The count's line sets the card's own against the card's kind alone, and
  names the shared buffers the card reads apart from those made not
  resident.

## Layers and volumes made whole, 11 minutes into the city: 8 December 2026

Release build with the three changes above, the run of 12:01
(`run-20261208-120130.txt`), about 11 minutes, further into the city than
the run before. No hang. Median 7.7 fps (5.9 to 10.7), 4.3 to 7 in the
densest part. The user saw the black sky flash more often and a stuttering
picture in motion; the white sky was not seen again.

**The shape rule held.** No layered or volume texture waited for room
(0 looks, from up to 479 in five seconds); 1,253 were made whole, 555 MB.

**The card was 5 to 7 GB over its budget.** Its own use went from 12.4 GB
at 19:04:55 UTC to 17.1 GB at 19:10:20, against a budget of 10.5 to
10.8 GB, and the frame rate fell with it.

| At 19:10:20 | MB |
|---|---|
| Texture blocks (123 of 64 MB) | 7,872 |
| Buffers shaders write | 2,983 |
| Tiles of windows | 1,856 |
| Targets, depth and written (793) | 1,751 |
| Noted, of the card's kind | 16,018 |
| The system's count of the card's own | 17,125 |

- Texture blocks grew from 53 to 123 (3.4 to 7.9 GB) while the queue said
  "no room, new textures wait" all run. Between 19:07:20 and 19:09:48 they
  took 2.9 GB with 48 to 336 MB free in them and nothing let go.
- The title's own pool held 2.4 to 3.3 GB of a 6.2 GB budget all the
  while. So we hold two to three times what the title holds: host copies
  of textures whose memory the title has since given to other textures.
  Slots that still show the old view keep them (34,289 host copies, 2.6 GB,
  held by slots alone at the peak; 1.7 GB of them idle 30 s).
- 283,060 host copies were made in ten minutes (18.1 GB, 450 to 700 a
  second in the city), 65,536 of them small. The table reached 297,714
  textures, 37,000 to 59,000 with a host copy.

**The black flashes.** Shaders touched pages that were turned down, which
read 0 on every frame they are asked: 31 such faults, none in the run
before. One page, `0xfc9000000`, was asked on 5 frames at 19:09:34 and on
19 frames in a row from 19:10:47, at the peak of the card's use;
`0xf96180000` on 6 frames at 19:12:32. Windows had no memory mapped at
them. They lie above everything else the title used in this run
(`0x70…` to `0xeb…`). Not known: whether we once held those pages and gave
them back when the title unmapped them (the console's card may keep memory
the CPU no longer maps), or whether they were never the title's.

**The longer memory of pages given back did nothing for the faults.** The
five pages given a copy after a fault were all never held. 34,981 pages
were taken again before a shader asked.

**Title memory by address costs 15 to 28 ms a frame in the city** (0.7 ms
on the route), with 17,000 to 24,000 pages held in 27 arenas (1.7 GB of
the card) and 3 to 7.6 MB of them found changed each frame. The run before
had 13 to 19 ms at 13,000 to 20,000 pages.

**Changed after this run** (built and tested; not yet in a run): two counts,
no change to what is drawn.

- A page a shader touched that is turned down says what Windows has at its
  address (committed, reserved or free, and the reservation it is in) and
  the frame we last gave its copy back, if we ever held it.
- The slot census counts the host copies that lie on title memory another
  host copy asked for later lies on too, and how many of those slots alone
  hold ("slot census, title memory used again").

## The two counts, 9 minutes into the city: 8 December 2026

Release build with the two counts, the run of 12:28
(`run-20261208-122806.txt`), about 9 minutes. No hang. Median 7.4 fps (5.0
to 11.0). The same slowdown in the dense part; the black flash was not
seen, the clouds went off the screen for a moment and came back instead.

**Host copies on title memory the title used again.** At the end 75,131 of
99,767 host copies of textures the title fills (4.8 of 7.0 GB) lay on title
memory that a host copy asked for later lay on too. Slots alone held
14,183 of them (0.9 GB). The title's own pool held 2.4 to 3.7 GB all run.
The card's own use went from 10.0 to 17.5 GB.

| UTC | Host copies | MB | On memory used again | MB |
|---|---|---|---|---|
| 19:28:53 | 28,334 | 2,504 | 7,957 | 544 |
| 19:31:16 | 60,419 | 4,662 | 39,164 | 2,548 |
| 19:33:33 | 71,059 | 5,218 | 49,298 | 3,181 |
| 19:35:53 | 88,271 | 6,239 | 65,676 | 4,202 |
| 19:37:22 | 99,767 | 6,993 | 75,131 | 4,809 |

So about 3.9 GB of host copies were of textures the title had replaced, and
nothing held them: no slot, no list. The look that lets such copies go came
every 1.2 to 1.8 s (once a second at most, before a submission) and let go
for 3 ms each time, while 450 to 700 copies were made a second. It fell
behind from the first minute in the world.

**The pages turned down.** All 25 said the same: memory reserved and not
committed, in one reservation that starts at `0xf00000000` with 33 to
35 GB reserved after the page, and never held by us. So they are not
pages we gave back. They lie in space the title has reserved and not yet
filled, or emptied: a shader reads there before the streaming has brought
the memory, or after it went. Nothing of ours can give those reads their
bytes; less waiting for memory is what shortens the time they are wrong.
The clouds going off for a moment may be the same reads.

**Changed after this run** (built and tested; not yet in a run):

- While a look ends over the card's line having let go of some and with
  more to go, the next look of the textures comes after a fifth of a second
  and may let go for 5 ms (`VIbe_SWEEP_FAST=0`: one a second of 3 ms, as
  before). The rule of what may go is the same: idle 1.5 s over the line,
  held by no slot and no list, the longest idle first, down to 5 % under
  the line. A line every few seconds says how many went and how many looks
  ended behind.

## The looks keeping up, 8 minutes into the city: 8 December 2026

Release build with the faster looks, the run of 12:47
(`run-20261208-124710.txt`), about 8 minutes. No hang. Median 7.2 fps (4.6
in the slowest tenth), 4 to 9 in the dense part: no faster than before.

**The memory came down.**

| | Run of 12:28 | Run of 12:47 |
|---|---|---|
| The card's own in use, dense part | 13.3 to 17.5 GB | 10.4 to 12.5 GB |
| Texture blocks | 5.5 to 7.4 GB | 3.7 to 4.4 GB |
| Host copies of textures the title fills | up to 99,767 (7.0 GB) | 26,000 to 45,000 (2.4 to 4.0 GB) |
| Of them on title memory used again | 4.8 GB | 0.5 to 1.6 GB |
| Budget | 10.6 to 10.8 GB | 10.6 to 10.8 GB |

- 217,098 host copies were let go (16.3 GB) of 228,951 made; 844 looks
  ended behind and were followed by a quick one. A look still took 12 ms
  on average, 50 at most.
- No more were made than before (about 480 a second in both runs), and
  14.4 GB were uploaded in 7 minutes against 12.2 GB in 8: a little more
  is uploaded again, not much.
- What is left on memory used again is nearly all held by slots (0.5 to
  1.0 GB of the 0.5 to 1.6 GB).
- The card is still 1 to 2 GB over its budget in the dense part. What
  holds it now: texture blocks 3.8 GB, buffers shaders write 2.3 to 2.7 GB,
  targets 1.8 GB (847 textures, still growing), tiles of windows 1.3 to
  1.9 GB, ray tracing 0.7 to 1.2 GB.

**The frame rate did not follow, so memory was not what set it.** In the
dense part, per frame:

- The card needs 89 to 119 ms for the title's own lists (2,850 to 4,575
  bindings of some 1,500 pipelines; three timed samples), with its memory
  at 12.3 to 12.8 GB. In the run before it was 66 to 184 ms at 17 GB.
  Four programs take about 32 ms (three compute programs of 10.2, 7.4 and
  5.3 ms and one full-screen pass of 9.4); the PC structures 4.2 ms; the
  rest is spread over thousands of bindings.
- The submitting thread works 117 ms (median; 173 in the slowest tenth):
  32 in the lists' steps (24 of it refreshes), 32 copying in the card's
  memory, 11 planning, 7 asking the write watch, 5 on the heaps' records,
  5 waiting for the submission lock (33 in the slowest tenth).
- The threads that translate the title's lists use 670 ms of processor
  time a frame for 40,000 to 90,000 calls, 1.2 to 1.6 s in the slowest
  frames: several cores full.
- Title memory by address: 13.6 ms (17.8 before).

So in the city two things each take about as long as a whole frame at
8 fps: the card's own work, and the one thread that submits.

**The pages turned down** came 24 times (25 before), the same kind.

**The submitting thread, from the same run.** The title makes about 72
submissions a frame in the city. Up to 8 are prepared together
(`VIbe_JOIN_PARTS=8`), and 38 of the 72 were, so about 34 go to the card
each frame. Each one sent pays for itself: a flush of refreshes (94 flushes
of 9,185 refreshes a frame, 7,604 of them known to copy nothing), a list of
ours that sends up what changed with its hash passes (227 a frame) and one
that compares (424 passes), the heaps' records, the lock. 73 MB a frame go
up in 3,054 runs. The log does not say why the other 34 parts were not
joined, nor which part of the card copies' 32 ms is which.

The quicker looks for textures also run on this thread: the heaps' records
and what is swept went from 2.4 to 5.0 ms a frame (median).

**Changed after this run** (built and tested; not yet in a run):

- A line per frame-rate line says why parts were not prepared together
  with the one before them: a wait for a memory value nothing ahead meets, a
  fence wait, the most parts, the most lists, the part writes title memory
  on the CPU, those ahead do, it reads what those ahead write, or a present.
- A line splits a submission's work for copies in the card's memory in
  four: gathering what is declared, waiting for the queue's order and the
  lock, sending up what changed with its hash passes, the compare's list.
- A quick look for textures only lets go from the list of the longest idle
  (or gathers the next list): no census, nothing for blocks being emptied
  or for title memory not mapped, which the look of each second still does.
- One test of the write watch
  (`what_the_kernel_writes_through_is_not_guarded_for_another_view`) failed
  twice in six runs of the whole suite and passed six times alone. It times
  a thread against 100 ms and nothing here touches its code.

## Why submissions are not joined, 5 minutes into the city: 8 December 2026

Release build with the two new lines, the run of 13:14
(`run-20261208-131455.txt`). No hang. Median 7.3 fps (5.5 in the slowest
tenth): as before, nothing that sets the rate was changed.

**Why parts were not prepared together.** In the dense part the title made
54.9 submissions a frame; 29.1 were prepared together with the one before
them, so 25.8 went to the card. Of those 25.8, per frame:

| Why the part started a new send | A frame |
|---|---|
| It reads on the CPU what those ahead write | 9.0 |
| It waits for a memory value nothing ahead meets | 6.1 |
| The most parts together (8) | 1.6 |
| The most lists together (48) | 1.1 |
| A present | 1.0 |
| Nothing was next in line when the one ahead was taken | about 7 |

So most stops are real: the part needs what the ones ahead produce, or the
title itself waits for the card. Only 2.7 a frame are our own limits.

**The work for copies in the card's memory**, per frame, for about 20
plans: gathering what is declared 0.0 to 0.1 ms; the queue's order, the
lock, and reading title memory for the tiles of windows 5 to 14 ms (65
once); sending up what changed with its hash passes 6 to 14 ms; the
compare's list 0.6 to 1.3 ms. The line calls the second part "waiting",
which is wrong: it holds the read of about 51 MB of title memory in 718
ranges for the tiles (5.8 ms, already on several threads).

**The thread as a whole**, one sample of 106 ms a frame: lists' steps 34.4
(25.2 of it refreshes: 7,198 in 41 flushes, 5,772 of them copy nothing),
card copies 22.0, waiting for flights 15.8, planning the card's steps 12.5
(19,000 fills a frame), lock wait 7.2, the write watch 6.7, under writes
3.0, sending 2.2, heaps and the sweep 1.3. No one of them is most of it.

**Changed after this run** (built and tested; not yet in a run):

- Up to 16 parts are prepared together (`VIbe_JOIN_PARTS=16`, was 8) and up
  to 96 lists (`VIbe_JOIN_LISTS`, was 48). This lifts the 2.7 stops a frame
  that were ours. A send costs 4 to 5 ms, so 5 to 10 ms of 106 is what to
  expect. `VIbe_JOIN_PARTS=8` and `VIbe_JOIN_LISTS=48` give the run as it
  was.
- A second line says, for the 9 parts a frame that read on the CPU what
  those ahead write, which step reads first: a buffer copy, a fill of
  upload memory, a texture or movie plane, a run on the CPU, a buffer copy
  at its place, or a destination read. If one kind is most of them and can
  be done on the card or after the ones ahead, those joins can follow.
- The picture is not touched by either.

## More joined, and the card over its budget, 15 minutes: 8 December 2026

Release build with up to 16 parts and 96 lists joined, the run of 14:12
(`run-20261208-141223.txt`): a night save by the water, then a day save,
then the city with wrecks and speed. No hang. The player saw flicker on the
water, the sky black once, lamp light pulsing on a blurred road at night,
the sky flicker by day, and a white screen at the end in the city.

**The joins.** Our two limits stop almost nothing now (0.0 to 1.0 parts a
frame, was 2.7). By how many parts a frame has, against the run of 13:14:

| Parts a frame | Sends, 13:14 | Sends, 14:12 | Preparing, 13:14 | Preparing, 14:12 | fps, 13:14 | fps, 14:12 |
|---|---|---|---|---|---|---|
| 35 to 45 | 11.0 | 9.4 | 58 ms | 63 ms | 9.4 | 8.9 |
| 45 to 60 | 15.0 | 18.4 | 59 ms | 58 ms | 7.5 | 8.2 |
| over 60 | 26.3 | 23.1 | 70 ms | 58 ms | 6.4 | 7.5 |

(Sends that have a reason; the scenes are not the same.) A gain of about
1 fps in the heaviest frames, none elsewhere.

Every part that reads on the CPU what those ahead write does so by **a fill
of upload memory**: 1 to 3 a frame by the water, 8 to 16 in the city. No
other kind came once. That is the one thing to look at next on this thread.
Waits for a memory value nothing ahead meets are 4 to 10 a frame, as before.

**The card was over its budget from the second minute, and by 2.6 GB at the
end.** Budget 10.2 to 10.9 GB; in use 10.5 GB by the water, 11.3 to 12.0 GB
after the day save, 13.4 GB at the white screen. What grew from 21:15 to
21:29: ray tracing 0.54 to 1.45 GB, tiles of windows 1.5 to 2.2 GB, targets
and depth 1.5 to 2.0 GB (659 to 962 textures) and their colour twins 90 to
264 MB (34 to 265). The texture blocks fell from 4.0 to 3.5 GB: textures
paid for the rest.

**So new textures waited.** One-level textures with no small copy were held
back for room in 153 of 171 five-second windows: a few a window by the
water, 250 to 890 looks a window in the last two minutes (51,458 looks in
the run, against 5,178 at 13:14). 65,536 small copies were made in place of
whole textures and 6,586 of them grown. A texture held back shows nothing,
and a small copy is a blurred one: the blurred road, the flicker and the
white screen fit this. 434,821 host copies were let go (31 GB) by the looks,
so the same textures go and come many times.

**The targets never go.** Nothing lets a host copy go that the host renders
to or writes, while the title keeps the texture. They grew all run and did
not fall when the day save was loaded.

**Not a fix: the copies slots hold.** 34,700 host copies (2.6 GB) are held
by slots, 24,000 to 29,000 of them (1.9 to 2.2 GB) not asked for in 30 s.
As found on 7 December, not asked for is not unread: a texture picked by
index is on screen without being asked for, and letting slots go blanked
them for 1 to 2 s. That would change the picture, so it stays off.

**Pages turned down**: 6 (27 at 13:14), at 21:23:34, 21:23:36, 21:26:48 and
three at 21:28:57.

**Changed after this run** (built and tested; not yet in a run):

- A census line every 5 s of the host copies the host renders to or writes:
  how many and their bytes, how many are placed in title memory, how many
  were not asked for in 30 s and in 5 minutes, how many lie on title memory
  that a later one lies on too, and the five shapes that hold most of what
  was not asked for in 5 minutes. If most of the growth is copies on memory
  the title has since given to another target, they can go with no change
  to the picture.

## The targets counted, 10 minutes: 8 December 2026

Release build with the census of targets, the run of 14:47
(`run-20261208-144735.txt`). No hang. Median 7.1 fps (5.6 in the slowest
tenth). The player saw the world's light dim for a moment on going under a
small shaded place, and shadows flicker under plants while standing still.

**The targets are the title's, and most are in use.** They grew from 628
(1.46 GB) to 869 (2.04 GB), their colour twins from 8 to 192.

- Not asked for in 30 s: 260 to 390 of them, 0.6 to 0.7 GB.
- Not asked for in 5 minutes: 70 to 94, 0.18 to 0.30 GB.
- Most of those are depth textures of 256, 512, 768 and 2048 a side
  (format 53, depth and written by shaders): shadow maps the title keeps.
  What is in one cannot be made again from title memory, so letting one go
  loses a shadow the title thinks it still has. Not a free 2 GB.
- The count of those on title memory used again was wrong: it only looked
  at copies in a block of ours, and none of these is. Corrected.

**The card**: over its budget in 107 of 147 looks, by 2.7 GB at most.
Between 21:48 and 21:57: buffers shaders write 1.7 to 2.8 GB (their number
stayed near 4,500), ray tracing 0.36 to 1.2 GB and back to 0.77, tiles of
windows 0.9 to 1.95 GB, texture blocks 4.35 to 3.84 GB. One-level textures
were held back for room in 102 of 104 windows (5,168 looks); 32,768 small
copies made, 3,293 grown. 3 pages turned down.

**The shadows.** Nothing in the log names them. Two things could do it and
neither is shown: the ray tracing structures' memory going up and down by
0.5 GB, and shadow-map textures waiting for room.

**Changed after this run** (built and tested; not yet in a run):

- The census of targets counts title memory used again for all of them.
- The ledger splits the buffers shaders write by size (under 1 MB, 1 to 16,
  16 to 64, 64 MB or more each), to show which ones grew by 1.1 GB.
- Graphics options in the launcher's run options, each off (Epic) unless
  chosen, so the baseline is as it was:
  - Texture Quality (`VIbe_GFX_TEXTURE_SIDE`: 2048, 1024 or 512): host
    copies of placed 2D textures begin at the first level of at most that
    side, as copies made small for lack of room do, and do not grow past
    it. A texture a copy of the title's on the card names stays whole.
  - Texture Filtering (`VIbe_GFX_ANISO`: 8, 4 or 1): the most anisotropy a
    sampler gets, the title's own samplers and the programs' static ones.
  - Resolution scale (`VIbe_SCENE_SCALE`, with DLSS on and not DLAA): a
    slider in steps that keep the scene's width a multiple of 128.
  - Not built: shadow maps, screen space shadows, clouds, fog, caustics,
    bloom, lightshafts, detail and ground textures (each needs its pass or
    programs named in a capture first), object detail and view distance
    (decided inside the title). The launcher lists them, greyed.
  The run options are now in three parts: Graphics, Build and run, and
  Test switches (folded).
- For naming passes (diagnostics build, with a capture folder): F9 in the
  game makes the frame after the next a captured one: its picture, its
  list of operations (each draw and dispatch with its programs' hashes and
  the targets it draws into) and, with `VIbe_DUMP_TARGETS`, a picture of
  what each target holds at the end of the frame. The launcher's Captures
  has a switch for the targets. The card meter already says, in every
  run, what each pipeline costs on the card.

## The first captures with F9, 20 minutes: 8 December 2026

Diagnostics build, the run of 15:43 (`run-20261208-154343.txt`, captures in
`capture-20261208-154230`). Median 10.4 fps. The player pressed F9 at ten
scenes; two were taken (frames 10907, shaded grass, and 12520, light
through a tree onto concrete). No pictures of targets: the launcher had not
been built again, so `VIbe_DUMP_TARGETS` was not set.

- **Why eight presses were lost.** The key was looked at once a frame, at
  10 fps: a tap between two presents was not seen. A thread of its own now
  looks every 5 ms.
- **The scene** is drawn at 1706 x 960 (DLSS Quality of 2560 x 1440).
- **The sun's shadows** are one depth texture of 1024 x 4096 (format 53):
  1024 x 1024 squares one above the other, drawn through viewports at 0,
  1024 and 2048 (25, 159 and 256 draws in frame 10907; 436 draws of 39
  pipelines in all, and 4 mesh draws into two colour textures of the same
  size). Other lights have depth textures of 512 and 64 a side. So the
  Shadow Maps option has its texture and its viewports.
- **What costs most on the card** (three timed frames at 22:45:38, the
  title's lists 84.6 ms a frame, 3,260 bindings of 1,444 pipelines):
  - 8.3 ms: one full-screen draw (pixel 456f02b52910aabc) into the scene's
    1706 x 960 colour texture.
  - 4.8, 4.6 and 3.4 ms: three compute programs (922e1d0ee1e19a85,
    1f1fbd86759b3da2, be6ce5d849d51127), run through indirect arguments.
  - 3.2 ms: our ray-tracing structures.
  - 2.1 ms: compute 34fb51b8a0312e82, 214 x 240 groups, reads the scene's
    depth and colour textures and writes four of 1706 x 960.
  - 1.3 ms: compute a53a7977fe762268 reads the sun's shadow texture, two
    of 1280 x 2560 and small volumes.
  What each of these is for the eye is not known without the targets'
  pictures.

## Fourteen scenes with F9, 20 minutes: 8 December 2026

Diagnostics build, the run of 16:15 (`run-20261208-161545.txt`, captures in
`capture-20261208-161440`). Median 8.8 fps. Every press was taken (15, one
of them double). Again no pictures of targets: the launcher that was open
was the build of 15:20, which has the new sections but not the switch for
the targets. F9 now saves the targets' pictures by itself.

The scenes, in order: light off water; light through a railing; a window's
light on a glass table; foliage partly shaded; light through a canopy; the
canopy's broken shadow; a polished vehicle in shade; a lightly clouded sky;
a large cloud far off; sun on a vehicle's roof; rays on pavement between
buildings; large clouds far off, lit; large clouds overhead; far buildings
under cloud shadow.

**What the card meter says beside each scene** (ms a frame, the table
nearest each press; the title's lists 50 to 110 ms):

- **Clouds, a candidate.** Compute 8bbcbda6008eaa37 is not in the table for
  the first four scenes, nor in the water frame's operations at all. It
  costs 2.4 ms under the lightly clouded sky and 4.0, 4.8 and 4.5 ms in the
  three scenes of large clouds; 1.1 to 2.0 in the street scenes. To be
  confirmed by leaving it out.
- Pixel 456f02b52910aabc, one full-screen draw: 8.3 to 8.7 ms in twelve
  scenes, 12.2 at the water, 10.9 under the light clouds, 5.6 by the
  vehicle in shade. Always there.
- Compute 1f1fbd86759b3da2: 4.5 to 4.7 ms in most, 8.6 at the water, 7.1
  under the light clouds, 1.0 with large clouds far off.
- Compute be6ce5d849d51127: 0.5 to 6.8 ms; most at the water (6.8) and
  with rays on pavement (6.1), none under the open sky.
- Compute 922e1d0ee1e19a85: 6.2 and 7.0 ms in the two foliage scenes, under
  1 in the sky and street scenes.
- Our ray-tracing structures: 1.4 to 3.4 ms.

Which programs run differs between scenes mostly by what is in view (over a
thousand pipelines of surfaces), so their coming and going names nothing.

**Changed after this run** (built and tested; not yet in a run): F9 saves
what each target of its frame holds, with or without `VIbe_DUMP_TARGETS`.

## The clouds' program left out, and the first targets' pictures: 8 December 2026

Diagnostics build, the run of 16:40 (`run-20261208-164009.txt`, captures in
`capture-20261208-163906`), with compute 8bbcbda6008eaa37 left out. Three
presses, two taken with their targets (frames 11502, foliage in shade, and
11901, light through a canopy: 28 and 64 pictures).

- **8bbcbda6008eaa37 is part of the clouds.** Without it the player saw no
  large clouds: blocky patches hung in the sky and over the trees in their
  place. So the clouds have a program with a known cost (2.4 to 4.8 ms
  under clouds), but it cannot simply be left out: what follows it still
  draws from what it did not write. A Volumetric cloud quality option has
  to make it do less (fewer groups, or every other frame), not drop it.
- **One frame's file is not a whole frame.** The two files hold 19 and 35
  lists; the card meter counts some 240 lists a frame. Lines are stamped
  with the frame being presented while they are recorded, and the title
  records a frame's lists over several presents. The costliest programs
  (456f02b52910aabc, 1f1fbd86759b3da2, be6ce5d849d51127, 922e1d0ee1e19a85)
  are in neither file, so they are still not named.
- **What the pictures do name** (frame 11901):
  - The scene's surfaces at 1706 x 960: depth, colour, normals and three
    more, drawn by some 100 mesh pipelines each.
  - The sun's shadows: the 1024 x 4096 depth texture with three squares
    filled, by 48 pipelines.
  - Compute 2f03a2df10503cef, one dispatch of 107 x 60: it reads the
    scene's depth, colour and normals and writes eight textures, among
    them depth at 1706 x 960 and 853 x 480 and a 107 x 60 grid of tiles
    with the character's outline. Not among the 30 costliest.
  - Wind or water: three 256 x 256 textures written by computes
    13dfdd3b1136e407, 0b5f4364e06ab9c9 and 88994c3496045f51; rain or dust
    specks in five 256 x 256 textures by ec40c284fa47807f.
  - The lit scene before the display's steps: 1706 x 960 (format 10), and
    copies at full and half size (format 26) written by 559fb027c6d5b1db,
    3d002bca51069e01, f753697c1c03772b and 2da4beb386509b77. These are
    small and blurred steps, the likely bloom; none among the costliest.

**Changed after this run** (built and tested; not yet in a run): each F9
press captures three frames in a row, so that together they hold a whole
frame's lists.

## Five scenes captured whole: 8 December 2026

Diagnostics build, the run of 17:34 (`run-20261208-173431.txt`, captures in
`capture-20261208-173430`, 783 MB). Median 8.2 fps. Five presses, each
taking two frames with their targets (the third of each press was not
written): water in sunlight, foliage in shade, the dense city, rays on
pavement, a large cloud. The first frame of each press holds 169 to 224
lists and every one of the costliest programs.

**The title's lists on the card at the five scenes:** 106, 136, 87, 154 and
39 ms a frame.

**What the costliest programs are** (frame 16022, the pavement):

- **Compute be6ce5d849d51127 and 922e1d0ee1e19a85: the sun's shadows and
  light on the scene.** Both read the scene's depth, colour and normals, the
  sun's shadow textures (1024 x 4096, and one of 2048 x 8192) and write two
  textures of 1706 x 960: one white where the sun reaches and dark in
  shadow, one of the sunlit ground alone. They are two forms of one pass:
  be6c at the water (6.5 ms), 922e in foliage (8.3 ms), neither among the
  largest in the city or under the cloud.
- **Compute 8bbcbda6008eaa37: the clouds**, at 320 x 180 (ten textures
  written). 2.7 ms under the large cloud, 0.7 elsewhere.
- **Compute 34fb51b8a0312e82** reads the scene's textures and writes
  seven of 1706 x 960 (depth, normals, a lit colour): 0.9 to 3.9 ms.
- **Pixel 456f02b52910aabc: one full-screen draw that blends a half-size
  picture into the lit scene.** It reads the scene's depth and two
  textures of 853 x 480 (a colour picture in blocks, and a depth-like one)
  and nothing else. 11.9, 8.3, 8.3, 17.3 and 5.5 ms at the five scenes:
  about a tenth of the title's card time each time, whatever is in view.
  Three texture reads over 1.6 million pixels should cost well under a
  millisecond on this card. Either the meter charges it with work that is
  not its own, or something in how we run it is slow. Not known which.
- **Compute 1f1fbd86759b3da2** reads one integer texture of 1706 x 960 and
  buffers: 1.9 to 8.4 ms. Not named.

**Next:** a short release run with 456f02b52910aabc left out. If the
title's card time falls by its 8 ms, the cost is its own and what goes
missing from the picture names it; if not, the meter is charging it with
other work and the time is to be looked for before it.

## The full-screen draw left out: the 8 ms is ours: 8 December 2026

Diagnostics build, the run of 17:54 (`run-20261208-175410.txt`), with pixel
456f02b52910aabc left out. The player missed nothing in the picture (clouds
and shadows in place; perhaps less detail far off; the usual flicker).

- The title's lists took 90.2 ms a frame at the median (81.3 to 85.3 in
  the four runs before): nothing was saved.
- The 8 ms did not go: compute 03c01507703d7449, the program bound just
  before the draw in the same list and never among the largest before, now
  takes 8.2 ms at the median.
- The draw is the last pipeline of its list. A pipeline's stretch ran to
  the list's end, so the last one was charged with what our layer records
  when a list closes: the colour twins given back to their depth textures
  (`twins_to_depth`), the written textures copied back (`textures_back`),
  states put back, the budget, the refreshes. Some 8 ms a frame of our own
  work, a tenth of the card's time, in every scene.

**Changed after this run** (built and tested; not yet in a run): a
pipeline's stretch ends where the list's closing begins, and the closing's
steps are timed under names of their own ("VIbe: at a list's end, ...").
The next run's tables say which step takes the time.

## The list's end timed apart, and a run ended by the card: 8 December 2026

Diagnostics build, the run of 18:13 (`run-20261208-181318.txt`, captures in
`capture-20261208-181202`, 1.1 GB). Six presses before the city (water, the
sun, two of light through a window, a canopy's shadow on a car, large
clouds far off); 22 seconds after the sixth the card was removed.

- **The list's end is not where the 8 ms goes.** Timed under their own
  names, the twins given to their depth textures take 0.00 ms a frame at
  the median (0.39 at most), the textures copied back and the rest 0.00.
  Pixel 456f02b52910aabc still takes 8.3 ms with its stretch ending
  where the closing begins. The guess of the run before was wrong.
- **What is known of the 8 ms now:** it lies between the binding of the
  last pipeline of that list and the list's closing; it stays when that
  pipeline's draw is left out (then on the program before it); the
  programs there (f987c56098b9faff, 44fdeb707f882b7d, 03c01507703d7449,
  456f02b52910aabc) read and write half-size textures of 853 x 480 and
  one of 36 x 20, which cannot cost 8 ms. A timestamp is written when the
  card gets there, not when the work before it is done: the time may be
  work begun earlier that ends here. The meter cannot say; the diagnostics
  build's `VIbe_GPU_TIMING` can (each list run on its own and waited for).
- **The card removed** (01:21:26 UTC): "The GPU will not respond to more
  commands" (0x887A0006), no breadcrumbs; the submitting thread had been
  preparing one submission for 3.6 seconds, nothing of ours running on the
  card. The card's memory: 11.2 GB in use of a 10.9 GB budget. The sixth
  press's three frames were saved whole 4 seconds before. Six presses
  wrote 1.1 GB of pictures, each reading back some 250 to 390 textures a
  frame. Not known whether the captures caused it: the five before did not.

## Three runs ended by the card, and the list-end timings taken out: 8 December 2026

The runs of 18:13, 18:27 (`VIbe_D3D12_DRED=light`, `VIbe_GPU_TIMING=1`)
and 18:29 (`VIbe_GPU_TIMING=1`) each ended with the card removed
(0x887A0006), the last two within two minutes; no breadcrumbs in any. The
diagnostics runs of the same day before them (15:43 to 17:54) did not.
What they share and the earlier ones lack: the timings of the list's
closing steps, added after the run of 17:54. Not shown to be the cause,
but they had answered their question (0.00 ms), so they are taken out and
a list closes as it did before. The 8 ms on the last pipeline of one list
stays unexplained.

## The city in chaos, 12 minutes, release: 8 December 2026

Release build, the run of 18:40 (`run-20261208-184009.txt`): straight to
the dense area, fast traffic, crowds fleeing. No switch beside the base,
no captures. The card was not removed.

- **Frame rate:** 8.9 fps in the first minutes, 6.8 to 7.7 in the chaos
  (125 to 147 ms a frame).
- **The submitting thread is as long as the frame:** 87 to 90 ms a frame
  at first, 106 to 151 in the chaos. Per frame there (01:46 to 01:51):
  - refreshes of copies 28 to 36 ms, in 48 to 74 flushes of 8,500 to
    9,700 refreshes, 7,000 to 8,000 of them known to copy nothing;
  - copies in the card's memory 26 to 29 ms (63 in one minute): 12 ms
    waiting for the queue's order and the card work's lock, 14 ms sending
    up what changed (85 MB in 67,000 ranges);
  - waiting for flights 8 to 23 ms; planning the steps done on the card
    9 to 10; asking the write watch 6 to 8; the submission lock 3 to 14;
    the heaps' records and the sweep 5; the title's bytes under flights'
    writes 3.
- **The card** has the title's lists for 65 to 157 ms of a timed frame
  (median 86), in 150 to 370 lists and 2,500 to 6,200 bindings, and ours
  for 6 to 9 more. It was as long in the third minute, with 10.1 GB in
  use and under its budget, as at the end: the card's time here does not
  come from being over the budget. The thread that copies back waited 84
  to 115 ms a frame for the card with nothing to land. (The frame line's
  "on the GPU", 9 to 34 ms, is not the card's time: the handoff's item 5.)
- **Memory:** the card's own in use 9.3 GB in the second minute, 10.1 in
  the fifth, 13.4 to 13.7 at the end, of a budget of 10.9: 2.7 GB over.
  The texture queue: "no room, new textures wait" (12,672 MB against a
  line of 10,200). Host copies in the card's memory 4,814 MB in 4,702
  copies. Targets and textures shaders write: 936 (2,166 MB), 922 MB of
  them not asked for in 30 seconds, 299 MB not in 5 minutes.
- **So:** both the submitting thread and the card are near the frame's
  length. Neither alone gives the frame rate back; the thread is the
  longer one, and it is ours.

**Changed after this run** (built and tested; not yet in a run): a line
beside the submitting thread's that splits the flushes of refreshes in
two: finding those known to copy nothing, and the refreshes left; and how
many flushes had none or three or fewer left.

## The shader heap at 2048 MB, the refreshes in two, and how a VTLE build feeds the card: 8 December 2026

Release build, the run of 19:23 (`run-20261208-192310.txt`), the dense
area again, with the driver's shader heap set to 2048 MB through the
launcher (`VIbe nv-profile` reads it back as 2048 MiB).

- **Frame rate:** 9.4 fps falling to 6.3 over four minutes. No change the
  user noticed. The card was not removed. The heap stays an option: it is
  for the crash, not for speed.
- **The refreshes in two** (the new line): finding those known to copy
  nothing takes 1 ms a frame; the refreshes left take 14 to 22 ms. One or
  two flushes a frame have none left, four or five have three or fewer.
  So the checking is cheap already. The cost is the 1,700 refreshes a
  frame that do copy.

**A VTLE build's source read** (public, GPL-3.0-or-later, at `2fb7dd3`;
nothing of it built or run). Its own notes give 20.9 to 23.4 fps median on
an RTX 3070 Ti. It does not get there with a faster card path. It gets
there by not doing what our submitting thread spends its frame on:

- We ask the write watch what the title wrote, refresh our copies page by
  page, hash and compare the copies in the card's memory, and copy back
  what shaders wrote. That is the thread's 100 to 150 ms.
- That build detours the title's own functions (the buffer creation, the
  lock and unlock, the ring locks, the streaming allocator, the texture
  view calls) and takes each range the title says it wrote, when it says
  so. Its graphics heap is one buffer on the card fed at those
  announcements (`heapfeed.rs`); buffers the CPU writes and the card only
  reads go up whole at the close of each write lock (`bufobj.rs`,
  `wcheap.rs`, `finals.rs`); placed textures change only at the title's
  view calls (`texevents.rs`, `mips.rs`, `pager.rs`); streamed buffers are
  pieces of buffers on the card (`pieces.rs`). For all of these nothing
  asks the write watch, refreshes, compares or copies back. None has a
  switch: they are always on. The page-by-page path is still there for
  what no event covers.
- Its size: about 20,000 lines on the card's side that we do not have,
  and about 10,000 of hooks in the front end. Ours: 113 lines of hooks
  (the lock and unlock, stage 1).

This is the handoff's planned fix 4 and its "remaining ideas" 2 and 3,
and the run says they are the frame rate, not a refinement.

## The heap's statements counted: the first step toward feeding the heap

The lock hooks ran in the run of 19:23. Per frame 104 unlocks for writing
(24 MB) told of 7 to 9 % of the 1,400 to 1,600 pages found written; 21 to
23 % were missed by the watch and 68 to 71 % by the guards. Since the
start: 6.8 % told of, 92.8 % missed. The missed pages lie in and just
below the graphics heap (`0xba00000` to `0xda00000`; the heap's copy is
`0xc460000`, 174 MB, in the card's memory). So buffers sent up at the
close of a write lock are a small part, and the heap is the large one. The
title writes it with no lock.

**Built, not yet in a run** (`VIbe_HEAP_HOOKS=1`, off by default; the
launcher's test group "Count the title's heap statements"): three more
hooks, counting only, as the lock hooks are. The title's write-back of a
range of cached memory, and its two enqueues of a batch of lists, whose
pages of the transient pool are final then (`crates/VIbe-game/src/heap.rs`,
offsets a VTLE build found for this build). The lock line now ends with
what share of the pages found written only write-backs and only enqueues
told of. A page of 64 KiB counts as told of when any part of it was: the
shares are upper bounds.

What it decides: if these two cover most of the missed pages, the heap
feed is next (the heap's copy fed at the statements, nothing asked,
compared or fetched back). What they leave names the statements still to
hook: the materials' constants, the draw records, the views' instance
lists.

## The heap's statements, first count: a fifth told of

Release build, the run of 19:44 (`run-20261208-194420.txt`), the dense
area, with the lock hooks and the three heap hooks. All were placed, the
run ended when stopped, and the card was not removed. 16 fps at first,
6 to 10 after.

- Per frame: 3,600 to 8,900 write-backs (17 to 21 MB) and 175 to 220
  pages of enqueued batches (23 to 29 MB), beside 100 unlocks (24 MB).
- Of 1,500 to 2,600 pages found written a frame: the locks told of 5 to
  8 %, only write-backs of 5 to 10 %, only enqueues of 6 to 11 %. Since
  the start, of 7.2 million: locks 5.5 %, write-backs 7.1 %, enqueues
  7.1 %, missed 80 %.
- The missed pages: most in the 12 MB just below the heap's copy
  (`0x27000000` to `0x27b90000`; the copy starts at `0x27b90000` in this
  run), the rest inside it and at `0xd8c600000`.
- The hooks' counting took 1.6 to 3.2 ms a frame, most of it the
  write-backs' (thousands a frame, each asking where else its pages are
  shown). That is the counting's cost, not the statements'.

So these three statements are not most of it. Two things are not known
yet: what lies below the heap's copy, and which of the heap's parts hold
the rest.

**Built, not yet in a run** (the same switch): a fourth hook, the frame
heaps' flip, where what the CPU wrote bottom up of heaps 1 to 3 is stated;
and the heap's parts read from the title's own globals at a flip (frame
heaps 0 to 5 by their buffers, the pool region, the transient pool), so
the line names the part each missed page lies in, or "none of its parts".

Two tests of the layer failed once each in full runs today
(`views_off_their_elements_get_a_copy_of_their_bytes`,
`faults_that_take_no_lock_tell_the_same`) and passed alone and in three
full runs after. Not explained.

## The missed pages by the heap's part: most are not in the heap

Release build, the run of 20:27 (`run-20261208-202728.txt`), with the flip
hook and the heap's parts named. Four hooks placed, the run ended when
stopped, the card was not removed.

- Since the start, of 9.6 million pages found written: locks 6.0 %,
  write-backs 6.5 %, enqueues 7.5 %, flips 0.7 %, missed 79 %.
- The missed pages by the heap's part, per five seconds: 40,000 to
  72,000 in none of its parts, 7,000 to 12,000 in the transient pool, 60
  to 800 in the pool region, 20 to 600 in frame heap 1, under 60 each in
  frame heaps 2, 3 and 5.
- So the heap itself is nearly covered by what statements as a VTLE build uses them
  give: what is left in it is the transient pool (pages a context keeps
  across a kick, which that build states at the kick). The frame heaps
  and the pool region are small.
- Six of seven missed pages lie outside the heap. The title asks for 185
  MB at once (`0x2e200000+0xb900000` in this run); the heap's buffer is
  its last 174 MB. The first 11 MB, before the buffer, hold the most
  missed pages (`0x2e200000` to `0x2e600000`). The rest is at high
  addresses (`0x18c800000`, `0x189000000`, `0x8f7a00000`).

A feed of the heap alone would then take about a quarter of the pages
found written, not most. What the other three quarters are is not known
yet.

**Built, not yet in a run** (the same switch): the missed pages outside
the heap's parts are named by what the layer holds there: the title's
view heaps, a copy of a title buffer or a window outside buffers (each by
its start and size), or no copy (a texture's memory, mostly).

## Whose memory the missed pages are: the title's own windows lead

Release build, the run of 20:48 (`run-20261208-204830.txt`), with each
missed page outside the heap's parts named by its owner. 161 lines; the
card was not lost. 9.4 fps median (5.9 at the low tenth), 100–130 ms a
frame, of which 16–19 ms copies of 50–63 MB.

- **On the menus** every missed page lies in the view heaps.
- **In play** (117 lines), of the pages outside the heap's parts:
  - windows of title memory outside buffers: 44%
  - the view heaps: 23%
  - copies of title buffers: 18%
  - where the layer holds no copy: 16%
- **By the heap's part**, over the run: none of its parts 86%, the
  transient pool 13%, the frame heaps and the pool region under 1%.
- **The hottest windows** all lie in one place: the title's 24 GB
  reservation at 0x700000000 (protection 0x801, kind 0x42000). The most
  written: 0xccd400000 and 0x749400000 (4 MiB each), 0xcf8000000, and
  0x771000000 to 0x771800000 (8 MiB each).
- **The pages with no copy** lie near 0xd1a800000 to 0xd1f200000, inside
  the title's 1,172 MB of kind 0x203000 at 0xd00000000.

What it means: a feed of the heap (a VTLE build's first piece) would tell
of about a sixth of the writes. The largest share, the windows, is memory
the title hands out from its 24 GB reservation. The VTLE build makes each
buffer of the title's streaming arena a piece of a card buffer at the
title's buffer-making call, so those writes are never searched for. Whether
that arena is this reservation is not yet known. The
view heaps, a quarter, are the second.

Next: count, at the title's buffer-making call, how many of the hot
windows are buffers it makes there, before porting the streamed pieces.

## The streamer's placed chunks and the buffers made, and Stop

Release build, the run of 21:25 (`run-20261208-212551.txt`), with the heap
hooks and two more: the streamer's place (the end of every streamed
resource's placing) and the title's buffer-making call. 97 lines; 7.6 fps
median (5.4 at the low tenth), below the 9.4 of the run before. Whether the
new hooks cost that or the route differed is not known.

- **Stop works.** The window's close request now ends the title as the
  close button does: "asked to close", suspended and ended in 0.25 s, and
  the launcher logged "RUN EXIT CODE: stopped".
- **The placed chunks** tell of little: 8 to 154 ranges a frame (1 to 20 MB),
  and about 4% of the pages found written only they told of.
- **Buffers made:** up to 535 a frame in play, and about 95% of them get
  memory in the streamer's windows.
- **The hot windows showed "0 made"** each, but the count was kept by the
  buffer's own address only. The streamer's two windows (the CPU's and the
  GPU's) are apart here, and the windows found hot may be the other one's.
  The count now keeps both addresses and logs the windows once.
- **Owners in play**, of the missed pages outside the heap's parts: windows
  37%, the view heaps 26%, no copy 20%, copies of title buffers 16%. Of
  the hottest windows, two now lie in the title's 1,172 MB of kind
  0x203000 at 0xd00000000, not in the 24 GB reservation.

The run of 21:42 (`run-20261208-214222.txt`, four minutes on the menus
only) logged the windows: A, the CPU's, at 0x100000000 and B, the GPU's,
at 0x700000000, 24 GB each; the first buffer made in them at 0x543000000,
in A. The hot windows of the runs before (0x72d000000, 0x749400000,
0x7a8800000 and so on) lie in B: the same memory as A at 0x600000000
less. So their "0 made" was the count kept at A's addresses only. Stop
ended the title in 0.05 s.

Next: one more run into play with the count at both windows. If the hot windows are
where the streamer's buffers are made, the streamed pieces are the port;
if not, the view heaps, a steady quarter, are.

## The hot windows are not the streamer's: 8 December 2026, late

Release build, the run of 22:37 (`run-20261208-223705.txt`), 16 minutes
with the heap hooks, about ten of them in play. 6 to 8.6 fps in play,
below the 9.4 of 20:48; the hooks' counting alone took 2 to 3 ms a frame.

- **The count at both windows answers the question.** Buffers were made
  at up to 308 a frame, and about 95% of them in the streamer's windows
  (1.11 million of 1.17 million since the start). But the hot windows are
  not there. They lie at 0xd1a… to 0xd39…, in the title's 1,172 MB of
  kind 0x203000 at 0xd00000000, which starts right where window B ends.
  Each still shows "0 made", and now the count is kept at both windows.
- **So porting the streamed pieces would not reach them.** The streamer's
  placed chunks again told of only 2 to 3% of the pages found written.
- **Owners in play**, of the missed pages outside the heap's parts: windows
  outside buffers 30 to 37%, no copy (also near 0xd37… to 0xd39…) 18 to
  20%, the view heaps 19 to 30%, copies of title buffers 15 to 17%.
  Together the 0xd region's windows and its "no copy" pages are about half.
- **Stop** ended the title in 0.19 s.

Next: name what the title keeps in the 1,172 MB at 0xd00000000. The layer
holds no copy there, and no buffer is made there. If it is the title's own
upload or texture area, the fix is to watch or copy it as one piece. The
view heaps stay the other candidate, a steady fifth to a quarter.

## The missed pages are the view heaps' and the textures they reach

Release build, the run of 23:05 (`run-20261208-230559.txt`), with the
heap hooks and the new count of who asks for each window. 10.7 to 10.8
fps at the end of play, the best of the counting runs.

- **Heap views ask for the windows.** Of the windows' missed pages, 90 to
  98% lie in windows asked for most by views in the view heaps. Root views
  come next with 2 to 3%; geometry once reached 7%, at two windows of the
  0xd block; indirect arguments, none.
- **Those pages are textures** (not so: see the next section). 86 to 96% of the windows' missed pages lie
  in textures the title placed in its own memory. The windows are 4 MiB,
  so a buffer view in the heaps makes a copy of the whole cell, and the
  textures beside it are copied and watched with it.
- **The no-copy pages are not textures** (2 to 4% are). They lie near
  0xd1a… to 0xd20…, in the 0xd block, and nothing the layer binds reads
  them.
- **Owners in play**, of the missed pages outside the heap's parts: windows
  outside buffers 29 to 47%, the view heaps 20 to 33%, copies of title
  buffers 15 to 21%, no copy 13 to 18%.

So the view heaps account for most of what is missed, through two routes:
the heaps themselves (a fifth to a third) and the windows their buffer
views make over textures (a third to near a half).

Next: the view-heap work. Fit the windows that heap views ask for to the
buffer each view reads, so the textures beside them are neither copied nor
watched as part of the window, and take the heaps' own writes from the
title's statements instead of the watch.

## Fitting the heap views' windows does not pay

Release build, the run of 23:25 (`run-20261208-232551.txt`), with "Fit the
heap views' windows (Experimental!)" (`VIbe_HEAP_VIEW_WINDOW_KB=64`) and the
heap hooks. 7.5 to 9.4 fps at the end of play, against 10.7 to 10.8 in the
run of 23:05.

- **The copies did not fall.** 23 to 44 ms and 55 to 103 MB a frame,
  against 28 to 36 ms and 73 to 99 MB.
- **The windows multiplied.** 14,000 alive against 1,100, and 2.4 GB of the
  card against 1.9; windows on the card 3.8 to 4.1 GB against 3.3.
- **The windows' missed pages fell by half** (9,000 to 12,000 against
  22,000 to 25,000), but 85 to 95% of them still lay where textures had
  been placed, and those near cut from the windows now count as no copy.
- **The texture count misled.** The layer keeps every texture placed in
  the run, never one less (234,000 known by the end). A page counted "in a
  placed texture" is memory a texture was placed in at some time; the
  windows, now cut close to the buffers views read, still hold such pages,
  so they are mostly buffers in memory once used for textures. The count's
  words now say so.

So the windows copy what the views read, and cutting them closer only made
more of them. The switch stays off; its default does nothing.

## The refresh's compare, byte by byte

Not a run: the split the run of 23:05 already logged, and a timing test.
Of about 82 ms a frame preparing on the submitting thread, 25 ms went to
refreshing copies (21.4 ms in the refreshes that copied something) and
17.6 ms to copies in the card's memory: 60.8 MB sent up a frame in 71,782
ranges, 7.5 ms of it finding what changed and waiting, 9.2 ms sending.

The refresh of a copy in the card's memory takes each page and compares
it with the copy's CPU side to send up only the dwords that changed. That
compare went byte by byte. Timed on one 64 KiB page
(`refresh_parts_timed`, release build):

| The page | Byte compare | Word compare | Copied whole |
|---|---|---|---|
| Nothing changed | 0.96 us | 1.02 us | 0.96 us |
| One dword in 64 | 8.3 us | 1.4 us | 0.95 us |
| One dword in 4 | 40.8 us | 10.5 us | 0.95 us |
| Every byte | 29.8 us | 1.2 us | 0.95 us |
| Every other byte | 187.7 us | 1.3 us | 1.07 us |

60 MB a frame is some 940 pages: at 30 us a page that is about 28 ms, the
size of the refreshes' share. The compare now takes whole words eight at a
time wherever the memory is whole words (it always is in these copies),
for every caller of it, and gives the same runs, which a test checks
against the byte compare. Next: a run to see the refreshes' and the
copies' times fall.

The run of 23:45 (`run-20261208-234557.txt`) showed it: copies 15 to 19
ms a frame for 50 to 72 MB, against 28 to 36 ms. Light scenes (about
2,000 draws) 11 to 13 fps, against 8 to 10; heavy ones (6,200 to 7,800
draws) still 6 to 8.5, with 51 to 70 ms on the GPU, the card about 91%
busy and the submitting thread waiting 28 to 57 ms for it. What is left on
the submitting thread: refreshes 19 to 22 ms (17.8 in those that copy
something), copies in the card's memory 17 to 28 ms (8 finding what
changed and waiting, 8 sending), planning steps done on the card 8 ms.

## Four fixes at once, from timing tests: 9 December 2026

Not a run yet: each part timed in tests at the run's sizes.

- **Refreshes of written view memory** asked Windows whether a block was a
  view with `VirtualQuery`, which walks the page tables to the end of a
  run of pages alike: 107 us in a 64 MB view all writable. It now reads
  the view's flags with one `QueryVirtualMemoryInformation` call (0.34 us,
  the same answer over 18 kinds of memory, a test checks). 1,024 copies
  with every block written: 104-124 ms before, 6.6-8.6 ms now. On by
  default; `VIbe_VIEW_ASK=0` walks as before. `VIbe_GUARD_FIRST=1` also
  asks the guards on one thread first (7.3 to 3.8 ms in the test).
- **Copies in the card's memory:** most of the 8 ms "finding what changed"
  is reading title memory for windows kept on the card tile by tile, about
  62 MB a frame through the kernel. The copies out of the CPU's sides now
  run on several threads (on by default, same bytes); the card-work lock
  is taken after them. `VIbe_SEND_FROM_READ=1` has the card copy from
  where the bytes were read, with no second copy.
- **Planning steps done on the card:** three quarters of it was one
  `CopyBufferRegion` per place read. Neighbouring places are now copied in
  one go, and the flights' writers merged before the lookups: 3,000 fills
  1.53 to 0.52 ms. On by default (`VIbe_CARD_STEPS_JOIN=0` as before); the
  bytes between joined places land in padding no step reads.
- **The card's time per draw:** the layer adds no barrier, copy or clear
  per ordinary draw. A texture that is only read was moved between read
  states (a wait on the card each time): `VIbe_KEEP_READ_STATES=1` keeps
  it. `VIbe_SAME_USER_DATA=1` leaves unchanged root constants as the list
  holds them. Larger items left for later: 18,000 small constant copies a
  frame in heavy scenes as one copy each, constants read from upload
  memory over the bus, and a root signature per pipeline.

## Heavy scenes are the card's: 9 December 2026

The runs of 00:34 (the four fixes) and 00:42 (with the four switches),
heavy scenes of about 9,000 draws: 7.9 and 8.6 fps median, against 7.8 at
23:45. The CPU fixes barely moved the frame rate because the card is the
limit there: 80 to 90% busy, the title's own lists 96 to 134 ms of the
card's time a frame (our copies' lists 4 to 12, our compares 2 to 8).
At 00:34 the card's memory stood at 13,155 MB in use against a budget of
10,995 (2.6 GB of the PC's shared with it), and the title's lists took
101 to 134 ms; at 00:42, at the budget, 96. Of the 96 ms, the 16 costliest
pipelines are about 44 ms (the largest a full-screen pass at 8.2 ms); the
other 50 ms are spread over some 4,900 bindings of 1,600 pipelines, about
10 us each. The scene is drawn at 1706x960 (DLSS Quality to 2560x1440).

So with nothing of ours on the CPU the ceiling is about 10 fps here. The
next gains have to come from the card's time: the per-binding cost (a
root signature per pipeline, constants read through the heaps instead of
as root views), the card's memory kept under its budget, and the render
size the player chooses.

The run of 01:09 (`run-20261209-010913.txt`) had `VIbe_SHARED_ROOTS=1`
with the four switches of 00:42: root signatures the same byte for byte
are shared, and each stage's constants rounded up to 8, 16, 32 or 64.
4,572 pipelines got 362 root signatures, 12.6 to each. Heavy scenes 8.3
fps median, against 8.6: no gain. The title's lists took 88 to 158 ms of
the card's time in 3,700 to 6,300 bindings, and the card's memory stood
at 12.3 to 12.4 GB, over its budget again. So the 10 us a binding is not
the changes of root signature.

## Three switches from the VTLE builds, five runs: 9 December 2026

Release build of 03:58 with `VIbe_INDIRECT_DIRECT`, `VIbe_SCRATCH_CARD` and
`VIbe_CLAMP_FITS` (each off by default). Heavy scenes are the frame lines of
6,000 draws or more; the card's time is the cardmeter's "the other lists".

| Run | Switches | Heavy fps median (p10-p90) | Draws | The title's lists on the card |
|---|---|---|---|---|
| 00:42 | the four of 00:42 | 8.6 (7.0-9.8) | 9,128 | 90.9 ms |
| 01:09 | + shared roots | 8.3 (6.3-10.0) | 8,394 | 88.8 ms |
| 04:06 | scratch in card memory | 8.6 (6.7-10.8) | 9,173 | 90.5 ms |
| 04:11 | scratch in card memory + clamp shortcut | 9.2 (8.0-11.0) | 8,353 | 89.0 ms |

- **Scratch in the card's memory changes nothing.** The PC maps the card's
  memory ("supported=true"), the scratch went there, and the card's time
  stayed at 90 ms. So the constants read over the bus are not the 10 us a
  binding.
- **The clamp shortcut:** 9.2 fps against 8.6, with fewer draws. Within
  what the scenes differ by; not shown to pay.
- **Running records directly lost the device all three times** (04:01, 04:03,
  04:04), 8 to 17 s into the world, "The GPU will not respond to more
  commands" (0x887A0006), no breadcrumbs. 1,637 executions a frame ran
  directly, 1 clamped, and no writer was noted as dropped. But at the
  world's first frame a dispatch left out on purpose (`02384a60fda6f2d0`,
  a ray-tracing pass without the structure builder) did not run, and the
  guard does not count passes left out on purpose. In play 4 such passes a
  frame are left out (1 dispatch, 3 indirect executions), so a guard that
  counted them would keep records clamped all the time. Not known yet
  which execution hung the card: a diagnostics run with
  `VIbe_D3D12_DRED=light` names it.
- **The diagnostics run of 04:23 names it.** With `VIbe_D3D12_DRED=light`
  the device went 65 s in, at the world's first frames. The one list the
  card was in ("VIbe host list 35") stopped at its command 31 of 198: direct
  indirect draws (kind 0) of vertex 25ebc92075b62822 and 1d7b30217b395cd8,
  the list's indirect executions 13 to 16. Every other list stood at its
  first command. So the title runs draws from records the clamp would have
  emptied. `VIbe_INDIRECT_DIRECT=2` (the launcher's option now) keeps draws
  and indexed draws clamped (some 340 of 4,800 executions a frame) and runs
  mesh dispatches and dispatches directly.
- **Mode 2 hung the card too** (the run of 04:38, release). 4,299
  executions a frame ran directly (843 clamped) for one second, then the log
  stopped for 28 s and the title's own 30 s watchdog ended the run (write to
  address 0 at `+0x23cf683`, the exit 0xC0000005): the card stopped without
  the device being lost. So mesh dispatches or dispatches also come with
  records the clamp has to empty. **The clamp does real work in this title as
  we run it; records cannot run directly here.** `VIbe_INDIRECT_DIRECT` stays
  off. (A VTLE build runs them directly; one difference is that it never
  drops a pass. Whether our translated writers leave bad records, or the
  title itself does, is not known.)

## Earlier runs on this PC

- **4 December 2026**, two short runs of the tested base, about three minutes
  of play each: medians of 12.7 fps (10th percentile 3.2, best 18.2; its last
  reports 72 to 87 ms a frame at about 8,000 draws) and 9.9 fps (10th
  percentile 4.0, best 19.3; the card 36 ms, preparing 38 ms a frame).
- **5 December 2026**, the launcher on `VIbe play`'s table (the title's ray
  tracing on the PC's: `VIbe_BVH_BUILDER=1`, `VIbe_RT_NATIVE=1`): the screen
  stayed black at about 4 fps, thousands of draws a frame waiting for their
  pipelines. The launcher starts from the tested base since.

## The older build's runs: 27 November to 4 December 2026

Before VIbe there was an older build, the same line of code under its
earlier names (The VTLE Project Umbrella's switch and program names until 28
November, `vibe.exe` after). Its runs were on this PC and VIbe stands on
what they found, so they are kept here as older runs. Its logs and its
notes, run by run, are kept apart from this repository.

- **How many:** 195 run logs, 178 of which reached the world. About 25
  hours of play in the world, of 60 hours logged. 69 were release builds
  and 125 diagnostics builds. 82 ran without rays, 87 with the title's
  software structure builder, 26 with structures built by the driver.
- **Not like for like with the runs above.** Nearly all were at 1080p with
  DLSS performance or balanced (a scene of 1280 x 720 or near it), and none
  ran the title's ray-tracing passes on the PC's structures. The figures
  are medians of the 5-second frame lines with over 3,000 draws.
- **Ended badly:** three access violations (27 November, the title writing
  through a null pointer with 1,600-2,800 pipelines still being made; 29
  November; 1 December, a list thread's stack run out inside the driver),
  two device losses at the first frame (scoped barriers, 3 December), and
  one device loss 18 minutes in (the last run, 450 MB over the card's
  budget).

| Day | Runs (in the world) | World fps, medians of the runs | What the day was |
|---|---|---|---|
| 27 Nov | 19 (17) | 8.1-14.6 without rays; 2.9-3.3 with the software builder | The base taken over. Two long runs: 3.8 h at 9.4 fps and 4.5 h at 10.5 fps |
| 28 Nov | 21 (16) | 8.0-10.8 | Green vehicles; the card's time by kind of list |
| 29 Nov | 36 (36) | 7.4-12.2 | Refreshes and copies measured; foliage flips; the card under GPU Trace; barriers counted |
| 30 Nov | 23 (22) | 8.9-11.3 without rays; 4.2-7.9 with the builder | A baseline; mapped card memory; the builder on this tree |
| 1 Dec | 37 (37) | 3.2-8.3 with the builder (9.1-11.7 with its programs skipped or off) | The builder's wrong structures, by dumps |
| 2 Dec | 17 (14) | 6.4-9.5 with the builder; 3.2-4.4 in timing runs | Black signs; textures left empty |
| 3 Dec | 28 (22) | 4.4-7.6 with the builder; 9.0-10.2 without; 6.5-7.9 with the driver's structures | The per-frame wait; the builder's cost; driver-built structures; barriers |
| 4 Dec | 14 (14) | 7.8-9.1 short runs; 4.4-5.5 long ones | Its last baseline; the guards' lock; the slowdown ten minutes in |

**What VIbe has from these runs** (each was found or proven there):

- Copies whose shader stores stay on the card send up only the dwords the
  title changed (29 November: 7.8-9.3 fps to 10.5-11.7, and the foliage
  flips and one-colour cars gone). Item 14 below.
- The stand-in keeps the colour of the light around (27 November, the red
  tint at night). Item 14 below.
- Small textures packed end to end no longer make each other stale (3
  December, the black route shields). Item 20 below.
- Constant buffers the title places on 16 bytes are viewed through aligned
  copies (28 November, green vehicles).
- Submissions cut so that a copy at its place comes first
  (`VIbe_PLACED_ORDER`, 27 November: refusals 0.38 to 0-0.14 a frame, about
  8 % more frames).
- The order of static samplers kept from run to run, and no new texture
  block past the textures' line (27 November, from a VTLE build).
- Write faults opened without the guards' lock (`VIbe_FAULT_UNLOCKED`, 4
  December: all threads' waits for the lock 125 to 37 ms a frame, preparing
  93 to 69 ms, 7.6 to 8.5 fps within the card's budget).
- The room kept for render targets given back once they settle (3
  December: 778 passes with no room for a texture down to 25).
- **The card over its Windows budget is the slowdown** (4 December, five
  long runs): 9.3 fps and 7 ms a frame waiting for the card under the
  budget, 3.5 fps and 143 ms over it. It began 9-11 minutes in, when the
  process's use reached the budget, and stayed. Timing runs that stayed
  under never slowed. Everything VIbe has done about the card's memory
  since starts from this.

**What was measured there and need not be tried again:**

- **Fewer or narrower waits between the title's passes.** Leaving out
  repeats (11-13 of 700 a frame), read-to-read ones (20 of 800), layout-only
  groups (205 of 800) and scoping nearly all of them (785 of 809) each left
  the frame rate where it was. Scoping and leaving all out broke the
  picture. A timing run put everything the waits hold up at 18 ms of 97 at
  most.
- **Title memory read where it lies** (`INPLACE`, the constants heap in
  place): 7.7 fps against 9.1. On this card what the card reads from the
  PC's memory costs it more than the copies cost the CPU.
- **A second queue for the title's compute lists:** 3 ms a frame at most.
- **A check of each gap for nothing new, and copies that skip unchanged
  pieces:** under 1 ms, or nothing.
- **The walk's node test through its structure's first page:** about 40 ms
  a frame slower.
- **The software structure builder:** 88 ms a frame, and 10-20 % of its
  structures wrong on the card until lanes past a dispatch's count were
  kept out (1 December). The driver's structures cost 1.7 ms of the
  card's time; unpacking the title's quantised positions on the card
  instead of the CPU took 6.5 fps to 8.0.
- **The card's time is the title's own draws as we translate them.** By
  command, 67-97 ms a frame following the draw count (7-8 ms per 1,000
  draws), 62 of 97 in indirect executions, the largest single pass 5 ms.
  The shader optimiser's levels moved it by 4-12 %. Under GPU Trace the
  card was active all frame and its processors 15-18 % used: it waits more
  than it computes.
- **At a 720p scene the card is no longer the limit.** In the last
  baseline the card stood idle 28-48 ms a frame behind the submitting
  thread, at 7.6-9.3 fps. A smaller scene alone does not pass about 10 fps
  here.

**What was brought over from there on 8 December** (in the run of 02:02
that day, above):

- A constant fill that reads what a copy at its place wrote is done on the
  card at its own place in the list, or reads the copy's source on the CPU
  where it can (`VIbe_FILL_FORWARD=0`: as before). There, on 3 December,
  submissions refused and waited went from 0.67-0.89 a frame to 0.00 and
  the frame from 206 ms to 142. VIbe waited for these 0.23-0.35 times and
  21-29 ms a frame in the runs of 03:30 and 04:15 on 8 December. The log
  says how many: "fills inside a copy at its place" and "constant fills
  read on the card at their place".
- The title's stores that write what is already there are changed at load
  to look first (`VIbe_WRITE_SITES=<file>`; off without it). The same file
  is where a run with it set writes the places it finds. Never yet run.
- 16 MB of stack for the threads that translate lists, after the crash
  inside the driver (1 December).
- Shortcuts in making descriptor tables: a constant buffer's record is
  known from its words before any look-up, one look-up less for a view the
  recording made before, and no reference count where a slot keeps the
  same resource (there, 4 December, with the fills' walk over the steps
  that count: 283 to 215 ms a frame over all threads, no change in the
  frame rate).
- FSR 3 frame generation for cards that cannot run DLSS's
  (`VIbe_FSR_FRAMEGEN=1`, `VIbe play --fg-type fsr` or `auto`, F1 > FRAME
  GEN TYPE). Off by default. It needs AMD's two FidelityFX files placed by
  hand (`VIbe_FIDELITYFX_DIR`) and holds back a share of the card's memory
  as DLSS frame generation does, so it is for when the rate is near 30.

**What is still only there:** the driver's structures with the title's
geometry unpacked on the card (VIbe has its own, `rtnative`), and indirect
executions joined (off; it joined nothing in any run).

## The automated tests

8 December 2026, `cargo test -p VIbe-gpu --lib` on this PC: 487 passed,
0 failed, 53 ignored (those are run by hand: large or long, or
on the card).

## What is next

1. **Reworked and measured once:** blocks of texture memory are emptied and
   given back while the card's use is over the textures' line
   (`crates/VIbe-gpu/src/pool.rs`). Idle textures alone did not empty them
   (the first two evening runs), so the textures still in use in a block
   being emptied are now moved, up to 128 MB a second, the emptiest blocks
   first (`VIbe_POOL_MOVE_MB`; 0: only idle ones go): each host copy is
   made again in another block and uploaded from title memory, and its
   slots show the old copy until that upload has run. The log's `texture
   blocks:` line, every five seconds, counts the textures moved and the
   blocks given back. The third evening run brought the card's use to its
   budget; the free room in blocks is still 1.0-1.75 GB, not the 350 MB
   aimed for. At the title's own budget (the night run) the card's use came
   to 0.1-0.6 GB over its budget, against 1.2-1.7 GB without moving, but
   after 19 minutes moving went on (7.4 GB) with one block given back. Next
   for it: empty only blocks whose textures can all go.
2. **Done and measured:** frame generation made ready held texture room
   back (86 % of the budget) on cards that cannot run it, as this one: 9,653
   MB of 11,225 for textures where 10,457 was theirs. The launchers now pass
   that share as `VIbe_FRAMEGEN_ROOM_PERCENT`, which the layer holds back
   only while frame generation is ready on the card
   (`crates/VIbe-gpu/src/resource.rs`, `room_line`). The log says once which
   line holds (`texture room:`); the evening runs show 93 % of the budget.
3. **Measured, off unless chosen:** the title's own streaming budget lowered
   to fit the card (`VIbe_STREAM_BUDGET_MB`, the launcher's "Streaming
   budget"; `crates/VIbe-loader/src/stream_budget.rs`, offsets from a VTLE build for
   the retail build). Every run of the retail build logs the title's own
   budget and, once a minute, what its pool holds (`streamed memory:`). At
   3,000 MB the frame rate rose and new textures hardly waited, but the
   textures looked wrong until approached when driving, and the card's use
   stayed over its budget. Left at the title's own until item 1 is measured.
4. **Changed and measured once (the night run): it holds for what it
   changed, and two other growers came out.** The texture table never
   shrinks (683,000 records after 55 minutes), and three parts of the look
   walk all of it; and the table of views doubles to gigabytes (item 7).
   What grew over hours in the preparing
   thread. The most of it was the look for textures to let go, once a
   second, with the texture table locked: 14 ms at 20 minutes, 130 at an
   hour, 195 at the end of the baseline, and 30 to 90 ms after 15 to 25
   minutes in the evening runs. Over the card's budget it asked Windows of
   every idle texture placed in title memory whether its memory was mapped,
   about 50 us each once the PC's memory ran short (a page out of the
   working set is read back in to answer). It now asks the runtime's record
   of its views first, as the texture pass does (`crate::texture::
   all_there_asked`), and stops that part after 4 ms a look, going on at
   the next. The `textures from the first level viewed` line says what each
   part of a look took. The heaps' records (16 ms a frame, then 30 to 80 from
   an hour in, reading their pages ten times dearer per MB or more) and the
   refreshes grew as the PC's memory ran out: the private bytes committed
   went from 28 GB once in the world to 73 GB at the end, about 15 GB an hour
   while the frame rate held, at most 24 GB of it in the working set. A line
   after the working-set one now says whose that memory is (`private memory
   committed by owner`, once a minute).
   The other parts of the look walked the whole table. In the late-night
   run of 6 December, over the budget, a look took 60-80 ms, about once a
   second, which was most likely the stutter seen while driving. Now the
   look walks only the textures that have a host copy (a table of their
   own, 33,000 to 44,000 of up to 346,000), each part stops after 2-3 ms and
   goes on at the next look, and the lock is let go every half millisecond.
   Over the budget, the list of the longest idle is gathered a part at each
   look and gone through at the next ones. The slot census walks the same
   table; it held the old one's lock 75-100 ms at a time, every five
   seconds. In the night run of 6-7 December a look took 7-14 ms and
   preparing fell to 43-65 ms a frame late in the run.
5. The frame line's time on the GPU.
6. The launcher: say when frame generation is not supported, suggest 1080p
   upscaled on smaller cards, a quieter log.
7. **Done and measured:** views of placed memory are made without the
   filler of their descriptions (`crate::descriptor::without_filler`;
   `VIbe_VIEW_FILLER=1` keeps it, as before), so that their shapes repeat
   and the table of views stops growing (the run of 6 December). A line
   every second, `views of placed memory per frame`, counts the views made,
   the new shapes, those left to the table and what is kept, and names any
   word that alone still makes the shapes many. The night run of 6
   December kept the table at 8,746 entries. A slot written again with the
   same view is no longer looked at again, and that shows no texture old:
   a line every second, `shader views of placed textures the title wrote
   or copied into slots`, counts those writes and looks at some of the
   slots a second or two later (`VIbe_SAME_VIEW_LOOKS=0`: only counted); 3
   of some 19,400 told apart had changed (the morning run of 6 December).
8. **Not worth it as planned:** the second stage of the lock hooks. The
   title's unlocks tell of 8 % of the pages found written (the run of 6
   December).
9. **Done and measured:** the heaps of the windows of title memory kept
   the room of their busiest minute, and textures waited for room after it
   (the night run of 6 December). `VIbe_SPARSE_COMPACT=1` moves the tiles
   of heaps half full or less into others and frees those heaps; the
   tested base (`scripts\play-base.ps1`) turns it on. In the morning run
   the heaps followed the tiles down within ten minutes of their peak, and
   in 20 minutes on the route at noon they stayed within 280 MB of them,
   the textures held back for room fell from up to 56,000 to at most 1,900
   in 5 seconds, and the frame rate was 9.0-11.0 fps. `VIbe play`'s table
   and `Play-VIbe.cmd` go without it still.
10. **Done and measured:** the light the title packs as R9G9B9E5 into
    R32_UINT textures is read where it is, not copied (the afternoon of 6
    December). The evening run made 20 of those copies a frame instead of
    124, and the title's lists took 4.5 ms less on the card. The frame rate
    held, as the submitting thread sets it now. The R32_UINT textures it writes are made so that they may
    also be read as R9G9B9E5, where the card allows it. Views of the
    R9G9B9E5 textures placed at their memory then show the R32_UINT
    textures themselves (`crate::resource::light_in_place`).
    - Only textures of one level and one layer are read in place. Others
      are still copied (`texture::alias`), as are slots made before for a
      texture's own copy.
    - `VIbe_LIGHT_IN_PLACE=0` copies, as before. The diagnostics build
      copies too while it records (`VIbe_RECORD`), since the recorder does
      not keep how those textures were made.
    - A line every second, `light packed as R9G9B9E5 into R32_UINT textures,
      per frame`, counts the reads in place, the copies still made, the draws
      that read and write the same texture, and the slots made in place.
    - The replay tool can show what the copies cost in a recorded frame:
      `--alias-copies skip` or `direct`.
11. The submitting thread and the threads around it (the evening run and
    the profile of 6 December). The profile found waits for locks more than
    work: the title's threads for the write watch's guards, and our
    refreshes for the same guards. `VIbe_FAULT_UNLOCKED=1` traded the
    title's wait for a spin and gained nothing (the late-night run). Late
    in a run, the refreshes and the copies in the card's memory take 29 and
    35 ms a frame of the submitting thread, which the card waits on.
12. The dynamic descriptor slots, which run out in busy places and drop
    draws for a moment (the flicker). When they are full, our recording
    threads also wait for the card (the profile of 6 December).
    - Next to try: `VIbe_TABLE_WAIT=10`. A table that finds no free slots
      waits for slots that lists the card has finished give back, up to
      10 ms in all a frame, before its draw is dropped. Slots come back
      only as the card finishes earlier lists (20-50 ms of the card's time
      a frame), so a wait of 1-2 ms would rarely see any. The drops line
      tells it: `no free slots for a descriptor table` should fall, and `ms
      per frame waited for slots given back` says what it cost. The night
      run of 7 December asked for at most 267,000 slots a frame against
      2^18 (262,144), so a few slots back is enough.
13. The queue of textures picked by index, which lets signs and far
    buildings land seconds late. With the card's memory full, new textures
    wait for room: in the late-night run, signs stayed stale as they came
    close, and a black wall showed in the last seconds, when nothing had
    room.
14. **Done and measured once (the night run of 7 December): they cost
    nothing and broke nothing seen, and foliage still flickers.** Two fixes
    for flicker from the older build on this PC, each on
    by default with its own switch.
    - What shaders store in the big write-combined copies stays on the card
      (`VIbe_WC_NO_BACK`), but a page the title wrote went up whole and put
      the title's bytes back over those stores. Now, from the first range
      left on the card, only the dwords the title changed go up
      (`crate::shadow::wc_keep_stores`; `VIbe_WC_KEEP_STORES=0`: whole
      pages, as before). The older build saw no foliage flicker with it.
      The risk is the one `VIbe_SEND_CHANGED` had for every copy: a value
      the title writes over the same value (a counter set to 0 again) does
      not go up. The line `our passes over copies in the card's memory`
      counts the copies that switched.
    - The stand-in's raise and reflections took the light's direction per
      colour, so a small coloured lamp in a dim scene could turn whole
      surfaces its colour, and flicker as it moved in the cells. Now the
      direction scales the light around by its brightness alone, in that
      light's colour (`crate::ambient::keep_colour`;
      `VIbe_AMBIENT_KEEP_COLOUR=0`: per colour, as before). The older build
      found it as red flicker on foliage, curtains and walls at night.
15. **Measured once (the stand-in run of the last night of 7 December):
    foliage held still at the house and the truck.** A steadier stand-in for foliage
    (`crate::ambient::steady`). Each of the 25 places the stand-in reads in
    a cell was one pixel of the title's light. In foliage that pixel was
    sky between the leaves in one frame and a leaf in the next, so the
    cell's light swung, and with it the light put on the leaves around: the
    red-brown and green leaves of the night run of 7 December. Now each
    place is the mean of its whole patch (2-3 pixels square), and a cell
    takes 0.4 of each new frame and keeps the rest from the frames before
    (about half a second to follow a change in full at 8 fps).
    `VIbe_AMBIENT_STEADY=<share>` sets the share; `0`: one pixel and no
    blend, as before; `1`: whole patches, no blend. Each cell's place in
    the world is still read at one pixel of depth, its centre (`place`):
    in foliage a leaf in one frame and the ground behind in the next. That
    could be next if the leaves still flicker.
16. The title's rays on the PC's structures, made workable (the ray run of
    the last night of 7 December: fuller light, 5.8 fps against 10.4).
    - Done: `VIbe_TABLE_WAIT=10` in the ray runs. The run of 09:02 went
      from 5.8 to 8.0 fps with it, and dropped 22 times fewer draws.
    - Done: the pipelines made in the first 100 seconds were in the
      library; the run of 09:02 had no compile at the start.
    - `VIbe_RT_COMPACT=1` hung the card in both runs that had it, 2-4 s
      after the first scene change ("Compaction with the rays", above). It
      stays off until we know why. A diagnostics run with
      `VIbe_D3D12_DRED=light` names the command. It saved about a third of
      the structures' memory, but held more in pools while the originals
      waited.
    - Then fewer slots a frame: the pool cannot grow on this card (item 12).
    - The slot wait is in `scripts/play-base.ps1` now, with the textures'
      catch-up (item 17).
17. Textures late and stale.
    - Done: the pass's catch-up is on in the base
      (`VIbe_TEXTURE_CATCHUP=1`): 1.8 frames late against 6.5, at no cost
      in the frame rate (the run of 09:17, above).
    - Run, and widened since: textures the title changes with no write of
      their slots (76 to 124 a run). In the catch-up run all 76 finds were of
      textures whose pages the title also shows at another address (15
      textures, one of 1920x1080). The title paints them through that other
      view, and a write there is told of there alone. Before, each had five
      looks, up to 400 frames apart, and then none. Now one found changed so
      is looked at every frame from then on (`VIbe_RECHECK_SHARED`, on; `0`:
      as before; 48 KiB a look). In the run of 9 hours it caught 128 of
      185 changes the next frame, but its 64 places were all taken in 35
      minutes. Now it has 128, and a full list gives up the texture found
      changed longest ago. The log names each one when noted (the first
      256, then every 100th): "painted through another view of its pages".
    - Left: the lamps of some road signs dark at night. Not looked into yet.
    - Left: with the rays the card stays full, and new textures wait for
      hours (the run of 9 hours, above). The textures held by slots alone
      can't simply be let go: those picked by index may be on screen.
    - The shaders' own marks of the slots they read textures through
      (`VIbe_SLOT_READS=1`, off by default), run once (13:22, above): of
      what slots alone held and nothing had asked for in 30 s, about half
      was read by shaders and half not (0.45 to 1.6 GB). Over the line of
      the texture queue, the slots no shader read for 60 s go, the longest
      unread first (at most 512 MB every 15 s); a slot read again is due at
      once and uploaded without room. Run once (14:44, above): 815 MB let
      go in 7 minutes, the card 89 MB over its budget on average against
      328.
18. The submitting thread held up by settles. With the relay a settle
    waits under the submission lock until nothing is in the air, and the
    title's blocking fence waits settle: 35 ms of a 132 ms frame in the run
    of 14:44. Built, not yet run (`VIbe_LAND_FIRST`, on with the relay
    unless `0`): a settle first waits for the flights to land without the
    lock, twice, and a fence wait goes on once its own value is reached,
    with nothing settled. The settle line counts both. Run once (15:15):
    the submitting thread waited 0.5-16 ms a frame for the lock against
    12-51, and took 79-117 ms against 117-148; 8.1 fps against 7.5. No
    fence wait was met early (the title's fences wait for submissions not
    sent yet), and draws short of slots waited longer: 158 ms a frame of
    our threads against 24-60. Now a draw short of slots goes on once
    enough are free (`dynamic_slots` in `draw.rs`), and settles everything
    only if they are still too scattered. Run (22:42, above): 3.4 such
    waits a frame ended early, and our threads waited 64 ms a frame in
    them against 158.
19. Cold texture blocks. Over its budget the card is slower (24 %) and
    Windows moves out whatever it likes; the texture blocks all stand at
    the same priority, the lowest of ours. Built, not yet run
    (`VIbe_COLD_BLOCKS`, on; `0`: as before; off with
    `VIbe_TEXTURES_LOW=1`): each host texture knows its block
    (`crate::pool::block_of`), and each ask of its host copy stamps the
    block (`crate::pool::asked`, from `host_resource`). Once a second
    (`crate::pool::room`) the blocks nothing was asked of in 30 s and 60
    frames, made over 30 s ago, get `D3D12_RESIDENCY_PRIORITY_LOW`, and
    those asked of again normal, only on a change. Reads stay right, only
    slower for what moved out; no slot goes null. A line every five
    seconds, `cold texture blocks`, says how many and the bytes in them.
    Asked is not read: some cold blocks hold textures on screen, so
    compare the frame rate and the card's time with the run of 23:37.
    Run once (00:36, above): 1 to 4 blocks went cold, too few to tell.
20. Small textures beside one another in a block made each other blank,
    for good: a view the title wrote made stale every older view starting
    within 4 KiB of it, and textures under 4 KiB lie several to a block.
    Built, not yet run: only an older view the new one overlaps is stale
    now (`crate::descriptor::host` `Rule::Start`; `VIbe_STALE_TEXTURES=
    head`: as before), and views at address 0 (no memory placed yet) have
    no span. The VTLE Project Umbrella's finding and rule,
    seen in a VTLE build. A candidate for the blank signs. The log
    counts the views left alone (`views of a texture beside another`).
    Run once (00:36, above): 32,770 views and more left alone; the signs
    still went black while new textures waited for room (item 22).
21. The decal tiles. `VIbe_SCENE_SCALE=<share>` (off unless set) renders
    the scene at that share of the output in every mode but DLAA, the mode
    still naming the DLSS model: 0.6 at 2560 x 1440 is 1536 x 864, a width
    of 12 x 128. Two runs tell whether the black blotches are the width's:
    `VIbe_DLSS_MODE=performance` (1280 x 720) and balanced with 0.6. If
    they go, 0.6 costs about 7 % more pixels than balanced. Balanced with
    0.6 run once (00:36, above): no blotches in the frames looked at, too
    few to say; the run in performance mode is still to do.
22. Small copies while the card is full. A slot of a new texture waited
    for room and showed nothing: black signs and roads, the map pale (the
    runs of 23:37 and 00:36, above). Built, not yet run
    (`VIbe_SMALL_WHEN_FULL=<side>`, 128 unless set; `0`: the slot waits,
    as before): with no room, the texture pass makes a host copy of a new
    texture's levels of 128 texels and less alone, a fiftieth of it or
    less, and the slot shows it blurred (`crate::resource::small_next`).
    Only textures whose levels can be held apart (2D, one layer, filled by
    the title, placed) get one; any other slot waits as before
    (`small_fits`). Once there is room, up to 32 MB of them a pass are
    made whole again, the oldest first, and their slots show the small
    copy until the whole one is uploaded (`grow_small`). A view that asks
    for a larger level does not grow a small copy while the card is full.
    The log says how many were made small and how many grew ("host copies
    made of their small levels"). Watch the card's use over its budget:
    the small copies add a little to it while it is full.
    Three runs lost the card ("an invalid call", 0x887A0001) at their
    first moment with no room, 0.1-0.2 s after the first small copies
    (01:21, 01:34, and 01:39 in the diagnostics build, all 8 December).
    The debug layer did not load there (0x887A002D: the Windows feature
    "Graphics Tools" is not installed), so it named nothing. A run with
    `VIbe_SMALL_WHEN_FULL=0` (01:42) did not crash.
    - A first guess was wrong: that the title's decoration bake copied into
      a small copy. Copies, resolves and read backs of the title's now make
      a host copy without the title's level 0 whole first
      (`crate::resource::whole_for_copy`, from `crate::list`), but the log
      counted none in the next two runs ("made whole for a copy of the
      title's"). It stays as a guard.
    - The cause, as far as can be told without the debug layer: a shader
      view of levels its texture has not. A probe on this PC's card made
      one on a 128 x 128 texture of six levels, with a fresh device each
      time: a view of all six was fine; nine levels as a 2D view, nine as
      a 2D array's, and one starting at level 7 each removed the device
      with 0x887A0001. A copy that starts at a later level only for views
      of those levels never met such a view: a texture with any other
      view (an array's among them) counts as viewed from level 0, and is
      kept whole. A small copy starts at its small level whatever the
      views are, and only 2D views were fitted to it (`from_base` in
      `crate::descriptor::host`); a 2D array's view of a texture of one
      layer was left asking for levels the copy has not. Now both kinds
      are fitted, and any view is kept within the levels the copy has.
    - With small copies off, textures stale and in wrong colours were seen
      throughout the run of 01:42: new textures waited for room in 36
      looks of 54, the oldest up to 327 frames, and while one waits its
      slot goes on showing the texture it showed before, another one
      (`VIbe_KEEP_SHOWN`; 263,261 slot writes so far in that run). That is
      what the small copies are for.
    Run (02:03 on 8 December, 10 minutes, no crash): 16,384 and more small
    copies, 964 of them grown; new textures were served at their first
    look, 0.6-1.5 frames after they were due (8 at most), and the oldest
    slot due was 1-4 frames old against up to 400. Signs, road cones and
    road lines still showed black until they came. Of the pass's looks at
    slots, 101,148 were held back for room (textures with no small copy:
    item 23) and 154,026 found the texture's memory not mapped at all (the
    title had not loaded it yet).
23. Tiny textures made whole while the card is full. A texture with no
    small copy (one level, or none larger than 128 texels) still waited for
    room, and its slot showed nothing. Built, not yet run: one of at most
    128 KiB of title memory is made whole at once
    (`VIbe_WHOLE_WHEN_FULL_KB`; `0`: it waits, as before), about what a
    small copy of a texture of four bytes a texel takes. A line every five
    seconds says what was still held back and why ("new textures with no
    small copy while the card had no room": not a placed texture, one
    level, none larger than the small side, another shape, another
    reason), and what was made whole for being tiny, with the MB of their
    textures. The next fix depends on which of those is large.
    Run (03:30 on 8 December, 7 minutes: the new baseline, above): tiny
    textures made whole at 56,217 looks, 402 MB of them, and no sign, cone
    or road line was seen black. Still held for room: textures not placed
    (18,248 looks), of one level (5,342) and of another shape (1,859).
24. The card's memory over its budget: what goes first. In the baseline
    run's last minute, of 15.0-15.4 GB in use: texture blocks 6.6-7.0 GB
    (0.1-2.0 GB of it free), render targets and other textures the host
    writes 1.8 GB, card copies of title memory 3.9 GB (buffers 1.1 GB,
    windows' tiles 1.6-1.7 GB in heaps of 1.8 GB), the rays' PC structures
    1.4 GB (812 MB of pools, 470 MB of it holes, and 608 MB of buffers of
    their own). The system moves what has the lowest residency priority to
    the PC's memory first: render targets, buffer copies and what shaders
    write stand high, the windows' tiles a little over normal, the texture
    blocks and the PC structures at normal. So about half of the structures
    could be among the 4.3 GB moved, and a ray reads them one step after
    another. Built, not yet run (`VIbe_RAYS_KEPT_FIRST`, on; `0`: as
    before): the structures and the other buffers of `crate::rt` in the
    card's memory are kept first; the textures go first instead. Nothing is
    moved, made or freed. Not sure to pay: by the card meter the rays'
    programs take a few ms of a 90 ms frame and draws the rest, and draws
    read textures, of which more now go. Compare the card's time per frame
    and the rays' programs (`915ed81ea580a276`, `1f1fbd86759b3da2`) at a
    like use over the budget; the PC structures' line says how many MB were
    kept first. Run (04:07 and 04:15 on 8 December, above): the rays'
    programs took 7.5 ms a frame on and off; no difference to be seen. It
    stays on: it costs nothing, and NVIDIA's advice is to keep what the card
    writes first.
25. Texture blocks made while blocks being emptied had room. A block being
    emptied takes no new texture while another block has room or can be
    made, so a drain begun with the card over its budget made new blocks:
    6 in the 10 s in which 23 began to be emptied with 1,099 MB free in
    them (the baseline's last seconds), 3 in the drain before; 27 of the 59
    emptied never emptied. Built, not yet run (`VIbe_POOL_REFILL`, on; `0`:
    as before): while the card's use is over the textures' line, a texture
    no other block has room for goes into the fullest block being emptied
    that has room, which is then left alone for 5 minutes. The log counts
    them ("texture blocks being emptied that took a new texture"). Run
    (the same two): 16 to 31 a run; 82 blocks after 5 minutes and 16 drains
    given up, against 100 blocks at 5 minutes and 27 drains given up by the
    end in the baseline.
26. Pages of title memory shaders read before they had a copy. In the
    baseline and the run with the rays' structures not kept first, the
    by-address memory found 4 to 18 pages of the title's pool without a
    copy (0.1 to 0.4 a frame), in bursts 10 to 20 s after 1,700 pages were
    given back at once and as the dispatches that read by address went
    from 16 a frame to 24 to 39; the run that looked right had the same
    give-back and none of those dispatches, and no such page. A page
    without a copy reads 0 for the frame its fault comes in, and both runs
    showed black water and sky for a frame. 2.5 to 3.7 pages a frame more
    are turned down all run as not the title's memory (0xf9.. to 0xfd..,
    outside its pool, some asked for again and again). Built, not yet run
    (`VIbe_MEMORY_AGAIN`, on; `0`: as before): pages given back are
    remembered for 600 frames, looked at again over 16 frames, and taken
    again as soon as the title maps their memory, before a shader asks.
    The 10-second line of title memory by address now counts the pages
    shaders found without a copy by kind (given back earlier or not, and,
    of those turned down, whether their memory was mapped), and the pages
    taken again.
