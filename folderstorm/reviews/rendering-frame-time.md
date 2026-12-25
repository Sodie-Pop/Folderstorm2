# Review: rendering and frame time

Reviewed at commit `dac447af`, on 2026-12-24. The fixes below were made on the
same branch afterwards.

Scope: the render loop, GPU resources, texture and mesh loading, draw calls,
culling, and anything that causes stutter or a low frame rate. Networking,
memory and crashes, and the interface are covered by other reviews.

## Result

Each finding was checked again before anything was changed. Six are fixed and
seven are left as they are.

**Fixed**

| # | What changes for the user | Upstream files touched |
|---|---|---|
| 1 | A texture that finds the staging memory full stays compressed: a quarter of the bytes to send and to keep, and nothing is decoded twice. The part about meshes is left alone (see the finding) | `upload.rs`, `textures.rs` (aurora-render), `scene/textures.rs` |
| 2 | Frame generation is off while a custom world viewport is set, and Preferences says so | `renderer.rs` |
| 3 | A flexible prim gets a new mesh only once it has moved a quarter of a pixel | `scene/flexible.rs` |
| 5 | After Economy's release, the culling has room for every face again | None: fork code |
| 10 | Assistant and monitor work is no longer done for nothing. The part about window names is left alone (see the finding) | `app.rs`; the rest is fork code |
| 13 | A cached texture can be recognised as foliage | `scene/textures.rs` |

**Not changed**

| # | Why |
|---|---|
| 4 | The stutter does not hold up: the pass took 4.4 ms for 12,000 textures in a build without optimisation, so well under that in a release. The slow rhythm at low frame rates is real, but the pass, the notes of sizes it reads and the memory steps all count the same 30 frames: that change belongs upstream |
| 6 | The gain is unknown without a real graphics card, and upstream's figures suggest it is small |
| 7 | Upstream has fixed it since (`PendingUploads::rerank`, #6728). The fix arrives with the open upstream sync (#146) |
| 8 | Needs new pipelines for one group of graphics cards, and pictures compared on real ones. How many glowing faces a real scene has was not measured |
| 9 | Does not hold up: 8,192 particles, the most there can be, take about 0.35 ms to sort and gather (timed apart from the viewer, release build). The same list also feeds mirrors, reflections and the second camera, so leaving out what is behind the main camera would lose particles there |
| 11 | Only with a non-default option. Keeping a second set of targets costs video memory for everyone who uses it |
| 12 | The gain is unknown without a real graphics card |

**Still to be tested on a real graphics card:** see "To test" at the end.

**The upstream sync in #146** changes the same places as fixes 1, 2 and 13, and
does not make them unnecessary: with it, compressed data that finds no room is
still thrown away, frame generation still ignores the viewport, and a cached
texture still brings no level to classify. Finding 5's wrong size is still there
too. Whichever is merged second has small conflicts to resolve in `renderer.rs`
and `scene/textures.rs`.

## How sure each finding is

| Label | Meaning |
|---|---|
| **Proven** | Reproduced by running the code |
| **Read** | Follows from the code; not reproduced or timed |
| **Upstream figure** | The cost was measured by upstream and is recorded in `TASKS.md` or in a code comment |

**No frame time of the viewer was measured.** The review machine has only a
software graphics driver (llvmpipe), which took many seconds for one frame of
the demo. The ranking is therefore a judgement from the code and from
upstream's figures. Each finding says how to measure it on a real card. A few
parts that run on the processor were timed on their own while fixing; those
figures say so.

## Ranking

| # | Finding | Kind | Origin | Impact | Evidence |
|---|---|---|---|---|---|
| 1 | Texture uploads fall back to the slowest path when staging memory runs short | Stutter, video memory | Upstream | High | Read |
| 2 | Frame generation ignores the custom world viewport | Bug (wrong picture) | Fork | High when both are on | Read |
| 3 | Flexible prims are rebuilt and sent every frame at any distance | Frame time | Upstream | Medium to high in regions with many | Read, upstream figure |
| 4 | Texture needs are recomputed all at once, every 30 frames | Stutter, slow sharpening | Upstream | Medium | Read |
| 5 | Economy's release gives the culling a buffer half the size it needs | Bug (missing objects) | Fork | Medium: only while video memory is full | Proven |
| 6 | Blended faces are drawn in several extra passes | GPU time | Upstream | Medium for alpha-heavy avatars | Read |
| 7 | Waiting uploads keep the priority they had when queued | Slow sharpening | Upstream | Low to medium | Read |
| 8 | Glowing faces are drawn one at a time | Draw calls | Upstream | Low to medium | Read |
| 9 | Particles behind the camera are built, sorted and sent | Frame time | Upstream | Low | Read |
| 10 | Fork work done every frame while its feature is off | Frame time | Fork | Low | Read |
| 11 | The world viewport can rebuild every render target on a mode change | Hitch | Fork | Low: needs a non-default option | Read |
| 12 | Weather memories are drawn, then copied, every frame | GPU time | Upstream | Low: weather only | Read |
| 13 | Textures from the compressed cache are never recognised as foliage | Bug (weather) | Upstream | Low | Read |

The findings below are as first written, each followed by what was done.

---

## 1. Texture uploads fall back to the slowest path when staging memory runs short

**Where**
- `crates/aurora-render/src/upload.rs:46-51` (pool sizes), `:91` (`STAGE_WAIT`),
  `:340-366` (`allocate`)
- `crates/aurora-viewer/src/scene/textures.rs:4823-4843`
  (`texture_result_from`), `:4878-4906` (`read_job`), `:4118-4133` (the write)
- `crates/aurora-viewer/src/scene/jobs.rs:211-260` (the same for meshes)

**Why it matters**

Decoded textures reach the GPU through a shared staging pool: 256 MB normally,
but only 64 MB on an integrated GPU, a card under 4 GB, or a card without
Resizable BAR. A worker that finds no room waits up to 100 ms, then gives up.
What happens next is the most expensive outcome in each case:

- **Freshly decoded texture:** the BC7 (compressed) version was already made,
  but `JobResult::Texture` has no field for it, so it is thrown away. The
  uncompressed version is written by the main thread instead: four times the
  bytes to send, and four times the video memory until the texture is loaded
  again.
- **Texture read from the compressed cache:** the data is ready to use, but the
  job drops it and reads the JPEG 2000 file, which is then decoded and
  compressed again.
- **Mesh:** each face asks for room separately, so one mesh can hold a worker
  for several waits of 100 ms before its faces go through the main thread.

This happens when many textures arrive at once (login, teleport, a quick turn),
which is when frames are already the slowest. It also feeds itself: the extra
decoding and video memory make the next shortage more likely.

Decode slots are limited by the number of CPU cores (`textures.rs:1734`, `:3523`),
not by how many uploads are waiting, so decoding does not slow down when the
pool is full.

**Check first**

The log's `streaming:` line has `uploads N staged / M direct`. Look at it after
a login or teleport into a busy region: `M` well above zero confirms the
problem. `AURORA_MAPPABLE_MB=246` forces the small pool on any card.

**Suggested fix**
1. Keep the BC7 blocks in `JobResult::Texture` when staging fails, and write
   those. This needs a block-format version of `replace_texture`.
2. In `read_job`, return the cached blocks unstaged instead of falling through
   to the JPEG 2000 file.
3. Start fewer decodes while the pool is full or many uploads are waiting.
4. Reserve one region per mesh instead of one per face.

**Done:** suggestions 1 and 2. When the pool has no room, the compressed blocks
are kept in memory and get a buffer of their own when their turn comes, within
the frame's usual upload budget (`folderstorm_kept.rs`, `folderstorm_uploads.rs`).
They count as `direct` in the `streaming:` line. Textures that cannot be
compressed go the old way.

**Left alone:** the wait of mesh jobs is deliberate back-pressure, as the comment
in `scene/jobs.rs` explains. Suggestion 3 is no longer needed as much, and would
slow downloads that today finish in time.

---

## 2. Frame generation ignores the custom world viewport

**Where**
- `crates/aurora-render/src/renderer.rs:20990` (the world is copied into its
  part of the window), `:21006-21035` (FSR's inputs), `:14600` (when FSR's runs),
  `:12354` (`fg_on`, when DLSS's runs), `:21044` and `:21084` (DLSS's inputs)
- `crates/aurora-render/src/frame_gen.rs:979-1003`, `shaders/frame_gen.wgsl`
- `crates/aurora-render/src/dlss.rs:7276-7310`

**Why it matters**

With a custom viewport, the world fills only part of the window. Frame
generation receives the picture of the **whole window**, but depth and motion
for the **world's part only**, and treats both as covering the same area. For
example, with the world in the right half, motion at the world's centre is
applied at the window's centre, which is the world's left edge.

The generated frames, at least every other frame shown, are therefore warped while
anything moves, and the margins receive the world's motion. It also spends GPU
time on the pixels of every monitor the window covers.

No condition that turns frame generation on looks at the viewport, for FSR or
for DLSS. Both options are off by default, so only people who use both see it.

**Check first**

`AURORA_DEMO_VIEWPORT=right-half` with `AURORA_FG_PROTO=mid`, `AURORA_AA=5` and a
moving camera writes generated frames beside the real ones they should match
(`docs/TESTING.md`, "AURORA_FG_PROTO"). This was tried here, but the software
driver was too slow to reach a usable frame.

**Suggested fix**
- **Now:** turn frame generation off while a viewport is set, by adding
  `self.world_viewport().is_none()` to `fg_on` and to the `wanted` test, and say
  so beside the option in Preferences.
- **Later:** run it on the world's rectangle only. FSR: copy that rectangle in
  and out. DLSS: give the picture's tags the rectangle's `left` and `top`,
  which are always 0 today.

**Done:** the "now" part, for DLSS and for FSR. NVIDIA Reflex stays available. The
test mode `AURORA_FG_PROTO` still runs with a viewport, to work on the "later"
part.

---

## 3. Flexible prims are rebuilt and sent every frame at any distance

**Where**
- `crates/aurora-viewer/src/scene/flexible.rs:312-388` (simulation and mesh),
  `:386` (picking copy), `:413-420` (upload)

**Why it matters**

Every flexible prim in view gets a new mesh every frame, whatever its size on
screen. The file's own header (lines 16-28) records the cost: with about 640
flexible prims in a region, 1.3 to 2.3 MB of vertices per frame, the largest
share of the render thread's `r_resources` time. It also says the Legacy Viewer
updates small ones only every few frames, up to 32, "which Aurora does not".

Two further costs are not mentioned there:
- `PreparedGeom::new(.., true, None)` also makes a new picking copy
  (positions, texture coordinates and indices) for every prim, every frame.
  Picking only needs the few under the pointer, and the indices never change.
- The physics runs for every flexible prim within draw distance, including those
  whose mesh is held because nothing can see them.

**Check first**

`AURORA_DEMO_FLEXIBLE=640 AURORA_NOVSYNC=1 AURORA_PROFILE=1`: read `flexies`,
`vertices_kb`, `s_sync_flexibles` and `r_resources`.

**Suggested fix**
1. Set an update period from the size on screen, as
   `LLVolumeImplFlexible::doIdleUpdate` does, spread over different frames.
2. Build the picking copy only when a ray reaches the prim, and share the
   indices.
3. Reuse the vertex buffers between frames.

**Measured while fixing** (in a small program that calls `aurora-prim`; release
build, one core, 640 flags of 126 vertices):

| Part, per frame | Time |
|---|---|
| Physics | about 1.3 ms |
| Mesh alone, without the picking copy and the upload | 3 to 4 ms |
| The new test of whether it moved | about 0.15 ms |

**Done:** not the Legacy Viewer's period, whose steps can be seen. The physics
still runs each frame, and the mesh is rebuilt once a point of it is a quarter
of a pixel away from where it is drawn, at the distance of the flag or of its
shadow, whichever is nearer; and every two seconds in any case
(`folderstorm_flexible.rs`). In the same measurement, with the flags spread
over 96 m:

| Wind | Meshes still rebuilt |
|---|---|
| None, or steady | 1 % |
| Swinging all the time, 60 fps | about 65 % |
| Swinging all the time, 144 fps | about 40 % |

`AURORA_FLEXI_CULL=0` rebuilds every one each frame, to compare. A mesh kept is
counted in `flexies_held`.

---

## 4. Texture needs are recomputed all at once, every 30 frames

**Where**
- `crates/aurora-viewer/src/scene/mod.rs:6538-6544` and `:7304-7316`,
  `:7327` (while the 3D is paused)
- `crates/aurora-viewer/src/scene/textures.rs:3067-3228` (`recompute_wants_with`)

**Why it matters**

One frame in 30 walks every known texture on the main thread, then sorts the
ones to reduce. Upstream's readings show 9,000 to 12,000 textures in a busy
region. That gives one longer frame at a regular rhythm.

The rhythm is counted in frames, not in time:

| Frame rate | Time between passes |
|---|---|
| 144 fps | 0.2 s |
| 30 fps | 1 s |
| 10 fps | 3 s |

So a slow computer waits longest for textures to sharpen or to give memory back,
and a fast one repeats the walk five times a second for little gain. The size on
screen is halved at each pass, so how fast textures lose quality also depends on
the frame rate.

**Check first**

`AURORA_DEMO_STREAM=9000,9000 AURORA_PROFILE=1 AURORA_PROFILE_FRAMES=1`: compare
`lists` on every 30th frame with the frames around it.

**Suggested fix**

Run the pass on a clock (for example twice a second), with the halving scaled to
the time passed. Split the walk over several frames, as the reflection probes'
scan already does (`ScanPass` in `scene/probes.rs`).

**Measured while fixing:** 4.4 ms for 12,000 textures in the test build, which is
not optimised. Similar loops that were timed in both kinds of build ran ten to
twenty times faster in the release build, so this is probably under 0.5 ms: not
a stutter.

**Not changed.** What remains is the rhythm at low frame rates. The sizes on
screen are noted for one object in 30 per frame, and the pass must come after
all of them, so both would have to move to a clock together. That is a change
inside upstream's list building, better proposed to Aurora.

---

## 5. Economy's release gives the culling a buffer half the size it needs

**Where**
- `crates/aurora-render/src/folderstorm_cull.rs:51`, inside
  `GpuCull::folderstorm_release` (lines 42-70)
- Compare `crates/aurora-render/src/gpu_cull.rs:592` (`MASK_BYTES` = 8),
  `:1501-1508` (`masks_desc`) and `:1571` (`masks_made += 1`)

**Why it matters**

When a character goes into Economy, the fork shrinks the GPU culling buffers.
Upstream has since doubled the size of one entry in the "masks" buffer, from 4
to 8 bytes, and added a counter that tells the renderer to use a new buffer. Our
hook was not updated at the merge, so:

1. **The new buffer holds 2,048 faces instead of 4,096.** The other faces are
   lost: what is written for them lands outside the buffer.
2. **The renderer is not told the buffer changed.** It keeps reading the old one
   for the fade at the draw distance, and the old one's memory is not given back
   (about 1 MB for 131,072 faces).

**When it shows:** the buffers normally grow again in the first frame that draws
the world, which hides both faults. They stay when that growth is refused
because video memory is full. That is the situation Economy exists for. Until
memory frees up, only the first 2,048 faces can be drawn, where 4,096 should be.

**Proof**

Upstream's GPU test `gpu_bins_match_the_reference` was run in a temporary copy
of the code with 4,000 faces, after calling the release. It compares what the GPU
draws with a reference computed on the CPU. The table adds up seven of the lists it
makes (the four main ones and the sun shadows' three opaque ones; one face can
be in several):

| Buffer | Draws expected | Draws missing |
|---|---|---|
| As released today | 451 | 229, all of faces in slot 2,048 or above |
| Same release, with the fix below | 451 | 0 |

The fork's existing test (`folderstorm_cull_release_shrinks_then_grows_again`)
passes in spite of the bug: it does not look at this buffer.

**Suggested fix**

```rust
self.masks = device.create_buffer(&Self::masks_desc(cap));
self.masks_made += 1;
```

Also check `cull.masks()` (size and counter) in the fork's test, so that the next
upstream change of this kind fails it.

**Done**, as suggested, with the check in the test.

---

## 6. Blended faces are drawn in several extra passes

**Where**
- `crates/aurora-render/src/renderer.rs:17705-17800` (occlusion depth: up to
  three passes), `:18206-18229` (motion), `:20040-20110` (rigged colour and depth)
- `crates/aurora-render/src/depth_commands.rs` (the filter that skips faces)

**Why it matters**

Hair, lashes and sheer clothes are drawn again for occlusion depth, for solid
depth, for normals, for motion, and then for colour. The order called *Standard*
adds depth passes for each group of rigged faces. Each pass processes the
triangles again, and these meshes are often the heaviest in view.

Upstream filters out faces the depth passes do not need, but the motion pass
still draws all of them.

**Keep in proportion:** upstream measured that lighting, not triangles, makes up
about 93 % of these faces' own cost in the colour pass (`TASKS.md:3960` and the
lines under it). The extra passes do no lighting, so the gain may be small.

**Check first**

`AURORA_DEMO_CROWD=40 AURORA_DEMO_HAIR=32 AURORA_PROFILE=1`, with the motion pass
on and off (`AURORA_FSR_BLEND_MOTION=0` with FSR).

**Suggested fix**

Give the motion pass its own filtered draw list, with its own lower alpha limit.
Do the rest only if the measurement shows a real cost.

---

## 7. Waiting uploads keep the priority they had when queued

**Where:** `crates/aurora-viewer/src/scene/textures.rs:903-932` (`push`, `requeue`)

**Why it matters**

An upload's rank uses the texture's size on screen when its decode finished. If
the camera turns while uploads wait, textures now out of view still go first and
use the frame's upload budget (24 MB, 0.8 to 3 ms). What the user is looking at
stays blurred longer. Downloads already follow the camera (`fetch_priority.rs`),
and uploads do not.

**Suggested fix:** when finding 4's pass runs, rebuild the queue with current
sizes if it holds more than one frame's worth.

**Not changed:** upstream's own fix (#6728) comes with the upstream sync of
2026-12-23.

---

## 8. Glowing faces are drawn one at a time

**Where**
- `crates/aurora-render/src/renderer.rs:19792-19796` (glow drawn in the alpha
  pool), `:19526-19537` (blended faces that glow)

**Why it matters**

Each face of the first kind costs two changes of pipeline and two draws of a
single face. In the second, each glowing blended face cuts the batch in two and
adds a draw. A club with hundreds of glowing faces turns a few draw calls into
hundreds or thousands, all recorded on the render thread.

**Suggested fix:** for the first kind, each face dims the glow behind it by its
own opacity, then adds its own glow, so the order matters. Dual-source blending
(`DUAL_SOURCE_BLENDING`, on the devices that have it) lets one shader give both
values, so the whole list becomes one ordered call; other devices keep today's
loop. Compare pictures before and after. Leave the second kind as it is unless a
profile shows it matters.

---

## 9. Particles behind the camera are built, sorted and sent

**Where:** `crates/aurora-viewer/src/scene/particles.rs:566-639`

**Why it matters**

Every live particle becomes an instance, is sorted by distance and is uploaded,
even when its source is behind the camera. The simulation also runs on the main
thread, one source after another.

**Check first:** `AURORA_DEMO_PARTICLES=load AURORA_PROFILE=1`, facing the
fountains and then facing away: `p_part_sim` and `p_part_list`.

**Suggested fix:** keep the simulation as it is, but skip sources whose bounds are
outside the view (with a margin for ribbons) when making the list.

**Not changed:** see "Result".

---

## 10. Fork work done every frame while its feature is off

**Where**
- `crates/aurora-viewer/src/app/local_assistant.rs:23-67` and `:108`: the
  assistant's whole view of the viewer is built every frame, before `frame`
  finds out that access is off. This includes a set of open documents, the
  upload prices, and a path that looks up the system's folders again.
- `crates/aurora-viewer/src/folderstorm/workspaces/apply.rs:1152-1165` and
  `:1245-1258`: the list of open windows, and the names of the worn HUDs, are
  rebuilt every frame. Only a page of Preferences reads the names.
- `crates/aurora-viewer/src/app/folderstorm_viewport.rs:223-250`: the monitors
  are listed every 60 frames. The comment says "about once a second", but it is
  2.4 times a second at 144 fps. It also runs with no viewport, and while
  minimised.

**Why it matters**

Each is small, probably well under 0.1 ms, but they add up on the main thread
for everyone, and the first two make new allocations every frame.

**Suggested fix:** return early when assistant access is off and no call is
waiting; make the HUD names only while that page is open; list the
monitors on a clock, not while minimised, as upstream's `screen_rate.rs` does.

**Correction:** the second point does not hold up. The worn HUDs are looked up only
while Preferences is open, and what is left costs little.

**Done:** the first and third points. The assistant's view was in fact built twice
per frame. With access off, both leave out what only a call reads. The monitors are listed once a second by the clock,
and not while the window is minimised.

---

## 11. The world viewport can rebuild every render target on a mode change

**Where:** `crates/aurora-render/src/renderer.rs:11177-11192` (`apply_surface`),
`crates/aurora-viewer/src/folderstorm/viewport.rs:99`

**Why it matters**

When mouselook or photo mode is set to use the whole window, entering and
leaving it changes the world's size. All render targets are then made again
within that frame: a visible hitch each time, longest on several monitors.
Both keep the viewport by default, so few people see this.

**Suggested fix:** keep the targets of the last size for a few seconds when
video memory allows, so that going back is immediate. Otherwise, say in the
option's tooltip that switching takes a moment.

---

## 12. Weather memories are drawn, then copied, every frame

**Where:** `crates/aurora-render/src/renderer.rs:17185-17487`

**Why it matters:** wetness, snow and similar maps are drawn into one texture and
then copied into the one that is read. The copies cost GPU time in every frame
with weather on.

**Suggested fix:** swap two textures instead, with one bind group for each. Read
the GPU time of the weather memories in a profile first.

---

## 13. Textures from the compressed cache are never recognised as foliage

**Where:** `crates/aurora-viewer/src/scene/textures.rs:4893` and `:4232`

**Why it matters**

This is a wrong result, not a cost. Aurora Weather marks leafy textures by
looking at their pixels when they are uploaded. A texture read from the
compressed cache arrives with an empty pixel list, so it is never marked.
`TASKS.md:3217` says cached textures are handled. On a second visit to a region,
trees made of prims or mesh may therefore no longer count as foliage.

**Suggested fix:** classify in the background job (`read_job`, and the decode),
where the small level is at hand, and store the answer in the cache file. This
also takes the work off the main thread, where it runs today during uploads.

**Done**, more simply: the job that reads the cache unpacks the one small level
that the classifier reads, for textures that have transparency. The cache files do
not change. The classification itself still runs on the main thread.

---

## Already known, not counted above

These are real costs, but upstream or the fork has already recorded them.

| Topic | Recorded in |
|---|---|
| Sun shadows: skip objects smaller than a shadow texel, keep far shadow maps between frames. Upstream's first GPU cost in a busy region (2.85 of 6.45 ms) | `TASKS.md:4112-4115` |
| Geometry buffers double in the middle of a frame: about 21 µs per MB, 22 ms for 1 GB | `TASKS.md:4067`, `arena.rs:179-190` |
| Skeletons posed and sent every frame, even out of view | `TASKS.md:4076` |
| Avatars planned in full every frame | `TASKS.md:4120` |
| Session monitor pictures rebuild the window's targets | `folderstorm/plans/gpu-memory.md:409` (option c1-ii) |

## Looked at, nothing to report

- The two-thread frame hand-over, frame pacing and the frame limiter
- The write journal and its staging buffers
- The GPU culling's main path and its two-phase occlusion test. Upstream's
  comparison with the CPU reference passes on the software driver.
- Texture pages, their eviction and their reduction
- Reflection probe scheduling: already spread over frames and paced in time
- The last frame's matrices for motion vectors: copied whole every frame, but
  upstream measured no cost (`TASKS.md:3734`)
- The fork's margin backgrounds, HUD layer and second camera

Not read in full: avatar sync (`sync_avatar`), the light and probe tile sorting
(`light_tiles.rs`, `probes.rs` in `aurora-render`), and the ray tracing passes.
DLSS was read only where it meets frame generation. Nothing was run on Windows
or macOS.

## To test

On a real graphics card, by the person who maintains the fork:

1. **Textures (1):** log in to a busy region and turn around quickly. Nothing should
   stay blurred or grey. In the log's `streaming:` line, `direct`
   uploads are now mostly compressed ones. `AURORA_MAPPABLE_MB=246` makes the
   small pool, and so the shortage, more likely.
2. **Frame generation (2):** with it on, set a custom world viewport: Preferences
   shows a note and generated frames stop. Remove the viewport: they come back.
3. **Flexible prims (3):** look at flags, hair and skirts near and far, in wind
   and standing still. They should move exactly as before.
   `AURORA_DEMO_FLEXIBLE=640 AURORA_PROFILE=1`, with and without
   `AURORA_FLEXI_CULL=0`, gives the gain.
4. **Economy (5):** put a character in Economy and bring it back. Nothing should
   be missing.
5. **Foliage (13):** with Aurora Weather's wind and debris on, visit a region with
   leafy mesh trees a second time. Leaves should blow from them as on the first
   visit.
