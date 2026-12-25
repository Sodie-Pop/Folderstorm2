# Review: memory, crashes and unsafe code

Reviewed at commit `dac447af` (2026-12-22). Every finding was then checked
again: 1 to 10 held up and are fixed, 11 is left as it is. See
[Outcome](#outcome). The findings below describe the code, and give its line
numbers, as they were before the fixes.

Scope: `unsafe` blocks and FFI, panics that could close the viewer, leaks and
unbounded caches, use-after-free and aliasing, and error handling that loses
data. Rendering, networking and UI were left to their own reviews.

`V/` stands for `crates/aurora-viewer/src/`. **Fork** marks Folderstorm code;
**upstream** marks code that comes from Aurora.

## Summary

- **The main risk is lost data, not memory.** Several small per-account files
  are treated as empty when they cannot be read, and the next save then writes
  that empty state over them. Some are also overwritten in place, so a crash or
  power cut during a save leaves a broken file.
- **One crash was reproduced** (finding 6): a rounding error in the animation
  editor. It needs an unusual frame rate and a very short clip.
- **The unsafe code that was read is in good shape.** One formal aliasing
  problem was found (finding 9), with no known effect today. No use-after-free
  and no large leak was found.
- **Fork code**: 236 non-test files contain no `unwrap`, `expect` or `panic!`
  that can run. Its problems are findings 2 and 5.

| # | Impact | Finding | Origin | Evidence |
|---|---|---|---|---|
| 1 | High | Invisible status: the list of friends to un-hide can be lost | upstream | read |
| 2 | High | Session host: one unknown value resets every character | fork | parse tested |
| 3 | Medium | Chat transcript lines dropped when a write is refused | upstream | read |
| 4 | Medium | Per-account files overwritten in place, or replaced when unreadable | upstream | read |
| 5 | Medium | Background alert choices: edits lost | fork | read |
| 6 | Medium | Animation editor panics on a rounding error | upstream | arithmetic reproduced |
| 7 | Low | Network events can pile up at a very low background frame limit | upstream, matters more in the fork | read, not measured |
| 8 | Low | A tiny material rate sent by a region panics | upstream | read |
| 9 | Low | Media shared memory exposed as `&[u8]` while another process writes it | upstream | read |
| 10 | Low | "Save to file" can destroy the file it replaces | upstream | read |
| 11 | Low | Maps that only grow during a session | both | name scan, then read |

"Read" means found by reading the code, not by running the viewer. Nothing was
tested on a grid or in demo mode.

### Fixing the upstream findings

Most findings are in upstream files, where the fork wants as few changes as
possible (`AGENT_RULES.md` § 2). The best route for 1, 3, 4, 6 and 8 to 10 is
probably to send the fixes to Aurora. Findings 2 and 5 are the fork's own.

The tree already has the right tools, so no new mechanism is needed:

- `atomic_file::write`: temporary file, flush, then rename.
- `atomic_file::read_published`: tells `Absent` from `Refused`.
- `tolerant::from_slice` and `tolerant::backup`: drop only the values not
  understood, and keep a copy of the original.
- `save_retry::OwedFiles` and `saves::replace`: ordered saves off the frame's
  thread, with refused writes kept and retried.

`V/world/flying_at_exit.rs` is a short example of the write side.
`V/settings.rs:3795-3830` and `4768-4776` (`save_blocked`) show the read side.

---

## Outcome

| # | Outcome | Where the change is |
|---|---|---|
| 1 | Fixed | upstream file, small hooks |
| 2 | Fixed | fork |
| 3 | Fixed | upstream file, with the logic in a fork module |
| 4 | Fixed | upstream files, one or two hooks each |
| 5 | Fixed | fork |
| 6 | Fixed | upstream file, two lines |
| 7 | Fixed, not measured | upstream file, small hooks |
| 8 | Fixed | upstream file, a few lines |
| 9 | Fixed, except for a plugin that shrinks the file | upstream files |
| 10 | Fixed | upstream files, a few lines each |
| 11 | Not changed | |

Three fork modules hold the new logic, in `V/folderstorm/`:

- **`small_files.rs`** (1, 2, 4, 5): one set of rules for the small files. A
  file is replaced at once, never written in place. A refused write is kept,
  tried again, and tried once more at exit. A file that is there but cannot be
  read is not replaced during that session. One that does not parse is copied
  aside first, as `<name>.newer-backup.<ext>`.
- **`owed_lines.rs`** (3): refused transcript lines are kept in order, up to
  4 MB in all, and tried again. If only part of a line was written, only the
  rest is written later.
- **`event_budget.rs`** (7): the time a slow background loop gives to network
  events.

Details worth knowing:

- **1**: if the list could not be read at login, setting the status reads it
  again and adds to it, so the friends hidden before are not forgotten.
- **2**: an export now says when the characters were left out because their file
  cannot be read, and an import refuses to replace such a file.
- **3**: when lines are finally dropped (more than 4 MB waiting, or a disk that
  still refuses them at exit), only the log says so.
- **7**: raised from low impact. This fork runs a background character at 5 fps
  by default (`folderstorm_session::behind::FPS_DEFAULT`), which gave network
  events 40 ms a second, a third of what Aurora's own comment asks for. The
  time per frame now follows the frame limit, for windows that are not in
  front.
- **9**: the rows are copied out through a raw pointer, so no Rust reference to
  the shared memory exists any more. A plugin that shrinks the shared file could
  still crash the viewer on Linux and macOS.
- **11**: not worth a change. The entries are a few bytes each and are cleared
  at the next login. Dropping one too early would make the assistant treat an
  out-of-date listing as current, which is worse than the memory it saves.

---

## High

### 1. Invisible status: the list of friends to un-hide can be lost

`V/world/status.rs:184-202` (`Invisible::load`) and `204-222` (`save`), loaded
at login by `V/world/mod.rs:3756`. **Upstream.**

Going Invisible removes the "see me online" right from friends on the server.
This file is the only record of whom to give it back to.

- `save` uses `std::fs::write`, which empties the file before filling it. A
  crash, power cut or full disk at that moment leaves it broken.
- `load` uses `std::fs::read(..).ok()` and `from_xml(..).ok()`. A broken file,
  or one briefly held by another program, reads as "not invisible, nobody to
  give back", with nothing in the log.
- A refused write is logged but never retried.

**Why it matters.** `resume_give_back` (line 313) then finds an empty list and
gives nothing back. Those friends stay unable to see the user online, on the
server, on every viewer, until each right is restored by hand. The user is not
told. The next save writes the empty list over the file.

**Suggested fix.**
1. Save through `saves::replace` and a static `OwedFiles`, with its `finish()`
   called at exit, as `flying_at_exit.rs` does.
2. Load with `saves::wait_for`, then `OwedFiles::owed`, then `read_published`.
3. On `Refused`, block saving for the session and warn. On a parse error, call
   `tolerant::backup` first.
4. Add tests for a truncated file and a refused read.

### 2. Session host: one unknown value resets every character

`V/folderstorm_characters/host.rs:294-302` (`load_config`), `304-311`
(`save_config`), `732-737` (`save`); the structure is `Config` in
`crates/folderstorm-session/src/host.rs`. **Fork.**

`load_config` returns `Config::default()` for any read error and any parse
error. The parse is strict: a missing field is accepted, but one value it does
not know rejects the whole file. The next change then saves the empty
configuration over the real one. No copy is kept.

**Tested** with a scratch program outside the repository, using the real
`Config` type and a file with two characters:

| File | Characters kept |
|---|---|
| Valid | 2 |
| `settings_window.section` holds an unknown page | 0 |
| `monitors.defaults.size` holds an unknown size | 0 |
| `controller.levels.logout` holds an unknown level | 0 |

**Why it matters.** The likely trigger is going back to an older build after a
newer one added an option or a settings page. Which settings page was last open
is enough. The user loses every character's profile link, alias, colour, hotkeys,
monitors and layout.

Two related problems make it worse:

- **Backups skip it silently.** `V/folderstorm/backup/sections/host.rs:27-30`
  also turns any error into `None`, so `export` (line 67) leaves the characters
  out of the backup without a word. That includes the safety copy meant for
  this case.
- **An import can finish the job.** Line 81 uses
  `read(..).unwrap_or_default()`, so importing over an unreadable file, even
  with Merge, replaces it with the imported characters alone.

Also, `save` clears `unsaved` (line 733) before writing, so a refused write is
never tried again.

**Suggested fix.**
1. Read with `read_published`. On `Refused`, do not save during this run.
2. Parse with `tolerant::from_slice`. When it drops values or returns `None`,
   call `tolerant::backup` before the first save.
3. Clear `unsaved` only after a successful write, or use `OwedFiles`.
4. In the backup section, tell "no file" from "unreadable file": report the
   second in `export`, and refuse the import.
5. Add a test with an unknown value for each enum in `Config`.

A smaller point in the same file: `host_running` (lines 33-48) answers "not
running" when the lock check itself fails, and releases the lock before the
import writes. Treat an error as "running", and hold the lock while writing.

---

## Medium

### 3. Chat transcript lines dropped when a write is refused

`V/world/chat_log/store.rs:558-580` (`Job::Append`) and `211-222`
(`Worker::queue`). **Upstream.**

When `append` fails, the collected text is thrown away. The failure is logged
once per run and not shown to the user. When the queue is full, lines are also
dropped after a single warning.

**Why it matters.** A backup, sync or antivirus program holding the file for an
instant is enough to lose those lines for good. The same thread already does
better for whole files: a refused `Publish` is kept in `Owed` (line 368) and
retried.

**Suggested fix.** Keep refused text per target, in order and with a size limit,
and retry it with `save_retry::Backoff` and once more at exit. New lines for a
target must wait behind its refused ones. Tell the user once if lines are
finally dropped.

### 4. Per-account files overwritten in place, or replaced when unreadable

**Upstream.** These share the causes of finding 1, with smaller losses.

**Both problems**: written in place with `std::fs::write`, and an unreadable
file counts as empty.

| File content | Load | Save |
|---|---|---|
| Pinned groups | `V/world/groups.rs:216-221` | `238` |
| Residents' voice volumes | `V/world/calls.rs:261-275` | `313` |
| Group notices already read | `V/world/group_data.rs:721-740` | `758` |
| Group title rules per region | `V/world/region_titles.rs:321-333` | `360` |

The first three do not even log a failed read.

**Second problem only**: the write is safe, but an unreadable file still counts
as empty and is then replaced.

| File content | Load |
|---|---|
| Saved smart searches | `V/ui/inventory/smart_store.rs:62-73` |
| Order of the favourites | `V/world/favorites.rs:82-93` |
| Where Trash items came from | `V/world/inventory/trash_origins.rs:79-90` |
| Received items state | `V/ui/inventory/received/storage.rs:19-34` |
| Last sessions of all accounts | `V/login_wait.rs:156-173`, replaced at `187-195` |

**Shared temporary name**: `V/world/hud_lock.rs:68-70` and
`V/world/hud_scale.rs:177-179` always write to the same `.json.tmp` name, with
no flush. Two viewers on one account folder can mix their files.

**Why it matters.** Smart searches and region title rules are made by hand and
cannot be fetched again. The rest is an annoyance.

**Suggested fix.** One small shared helper for "small per-account file", built
from the tools listed above, then move these files to it. Start with smart
searches and region titles.

### 5. Background alert choices: edits lost

`V/folderstorm/background_alerts/store.rs:74-100` (`due`, `flush`), `102-112`
(`write`), `120-130` (`read`). **Fork.**

- `due` clears `edited` before the write. A refused write is logged and never
  retried, so the choice is gone at the next start.
- `flush` starts its own thread instead of using `crate::saves`. The exit does
  not wait for it, and two writes can finish in the wrong order.
- An edit made less than `SAVE_AFTER` before closing is never written.
- An unreadable file becomes the defaults, and the next edit replaces it. This
  file is shared by all the user's characters.

**Suggested fix.** Write through `saves::replace` and `OwedFiles`, flush a
pending edit at exit, and read as in finding 2.

### 6. Animation editor panics on a rounding error

`V/ik_edit/clip/document.rs:743-747` (`timing`). **Upstream.**

```rust
self.meta.loop_in = self.meta.loop_in.clamp(0.0, (d - frame).max(0.0));
self.meta.loop_out = self.meta.loop_out.clamp(self.meta.loop_in + frame, d);
```

With Loop In at the end of its range, the second line's minimum is
`(d - frame) + frame`. In floating point that can be slightly more than `d`,
and `f32::clamp` panics when the minimum is above the maximum, in release
builds too.

**Tested** by running the same arithmetic apart. For 22 fps and 9 frames it
panics with `min = 0.40909094, max = 0.4090909`. Within the editor's range of 1
to 60 fps and up to 60 s, 13 of 109,800 combinations fail:

| fps | 11 | 22 | 27 | 29 | 41 | 44 | 54 | 58 |
|---|---|---|---|---|---|---|---|---|
| frames | 9, 10 | 9, 10 | 5, 6 | 3 | 7 | 9, 10 | 5, 6 | 3 |

At the default 30 fps none fails.

**Why it matters.** The panic is on the main thread, so the viewer closes. No
autosave was found in `V/ik_edit/clip/`, so unsaved animation work goes with it.
It needs one of these exact lengths and Loop In dragged to the end
(`clip/ui.rs:639`), or a project file saved that way (`document.rs:658`).

**Suggested fix.**

```rust
let earliest = (self.meta.loop_in + frame).min(d);
self.meta.loop_out = self.meta.loop_out.clamp(earliest, d);
```

Add a test over every frame rate from 1 to 60 and the first few hundred
lengths.

---

## Low

### 7. Network events can pile up at a very low background frame limit

`V/app.rs:8355-8396` (`pump_network_events`), `V/app/gaming_mode.rs:47-51` and
`104-106`, `crates/aurora-net/src/lib.rs:315`. **Upstream**, but more relevant
to a fork that runs several characters at once.

The queue from the network thread has no limit, and each frame spends about 8 ms
emptying it. Gaming mode raises this to 60 ms because its loop is slow. Its
comment says that about 120 ms per second keeps a busy region from piling up.

The normal limit for an unfocused window does not raise it. The default of
15 fps gives those 120 ms, but the setting goes down to 1 fps
(`V/settings.rs:4030`), which gives 8 ms per second.

One safeguard exists: `Throttle::note_backlog`
(`crates/aurora-net/src/throttle.rs:200`) asks the simulator for less when
events wait. It stops at a fifth of the bandwidth setting.

**Why it matters.** A background character in a busy region, at 1 to 5 fps,
could fall further and further behind and use more and more memory. **This was
not measured.** The network statistics already record how many events are left
(`V/app.rs:12538`), so it can be checked in a session.

**Suggested fix.** Base the budget on the frame rate in effect, for example
`max(8 ms, 120 ms / fps)`, and not on gaming mode alone.

### 8. A tiny material rate sent by a region panics

`V/scene/legacy_mat.rs:241-251`. **Upstream.**

`from_features` accepts any finite rate above zero. `interval` then calls
`Duration::from_secs_f32(1.0 / self.rate)`, which panics when the result does
not fit, below about 5e-20. The value comes from the region
(`V/world/mod.rs:3886`).

**Why it matters.** Second Life will not send this. A faulty or hostile region
on another grid could close the viewer of everyone who enters.

**Suggested fix.** Limit the rate in `from_features`, for example to
`0.01..=1000.0`, or use `Duration::try_from_secs_f32` with a fallback.

### 9. Media shared memory exposed as `&[u8]` while another process writes it

`crates/aurora-media/src/shm.rs:230-234` (`bytes`), used by
`crates/aurora-media/src/media.rs:732` and read in `V/media/update.rs`.
**Upstream.**

The browser plugin writes this memory while the viewer reads it. The `SAFETY`
comment accepts half-drawn frames, but Rust does not: memory behind a `&[u8]`
must not change, so this is undefined behaviour whatever the pixels look like.

**Why it matters.** No failure is known. The reader checks its row bounds, so it
does not read outside the mapping. The risk is a future compiler assuming that
the bytes are stable. On Linux and macOS, a plugin that shrank the shared file
would also crash the viewer when it reads the missing part.

**Suggested fix.** Keep the raw pointer private and offer a method that copies
rows into a buffer the viewer owns, with volatile or relaxed atomic reads.

### 10. "Save to file" can destroy the file it replaces

`V/ui/scripts/files.rs:93` and `V/ik_edit/poser/storage.rs:426`. **Upstream.**

Saving a script or a pose's BVH file uses `std::fs::write` on a path the user
chose. If that file exists and the write fails (full disk, unplugged drive), the
old content is already gone. The error is shown, but the file is lost. The
pose's own JSON, a few lines above, is written safely.

**Suggested fix.** Use `atomic_file::write` for both.

A related detail: `write_atomic` (`poser/storage.rs:161-169`,
`clip/files.rs:93-102`) and `write_registry`
(`V/imports/persistence.rs:418-429`) rename without flushing first. After a
power cut the renamed file can be empty. `atomic_file::write` covers this too.

### 11. Maps that only grow during a session

A scan of 1,366 map, set and list fields found 100 that are added to and never
removed from. Those that could hold real memory were read. None is a serious
leak, and most hold a few bytes per entry.

- **Fork**: `V/mcp_bridge/objects.rs:228` (`serials`, one entry per object whose
  properties arrive) and `230` (`edits`); `V/mcp_bridge/building.rs:467`
  (`edits`). They are cleared at a new login but not when assistant access is
  turned off.
- **Upstream**: `V/world/profiles.rs:50-69` (profiles, picks, classifieds and
  parcels, the largest entries here); `V/world/mod.rs:774`, `777` and `861`;
  `V/scene/textures.rs:1206` and `1250`; `V/world/land.rs:606-609`.

**Suggested fix.** Limit `serials` as its neighbour `owners` is
(`objects.rs:777`). When dropping entries, also drop the snapshots that rely on
them, because a missing entry reads as "unchanged" (`objects.rs:761-767`). The
upstream maps can wait for a report of real growth.

---

## Checked and found sound

Listed so that the next review can skip them.

- **Image decoding**: the OpenJPEG calls and the decoder's worker pool
  (`aurora-assets/src/j2k.rs`, `j2k/pool.rs`).
- **Convex decomposition**: `aurora-assets/src/import_mesh/vhacd.rs`.
- **Frame threads**: `V/frame_par.rs`, `V/scene/jobs.rs`,
  `aurora-render/src/main_thread.rs`.
- **Crash handlers**: `V/crash/linux.rs` up to about line 800 and
  `V/crash/native.rs` up to about line 850.
- **Vulkan**: texture memory (`dedicated.rs`), memory queries (`vram.rs`), the
  second presentation queue (`frame_gen_present.rs`), and the surface being
  closed and remade (`renderer.rs`).
- **Fork FFI**: `V/folderstorm_characters/` (transport, taskbar, foreground,
  hotkeys, host).
- **Other Windows calls**: raw mouse, notifications, file picker, link hand-off,
  machine id, GPU load, and `aurora-editor-sync/src/challenge.rs`.
- **Deliberate leaks** (`Box::leak`, `mem::forget`): all limited in size, or used
  only at exit or on a lost graphics device.
- **Parsers**: the asset, LLSD and object parsers check sizes before allocating
  at the places read, and the repository has fuzz targets for them.
- **Text cut at a byte position**: the sites read all respect character
  boundaries.
- **Clamps with computed limits**: the other suspects were ruled out by minimum
  window sizes or by checks on the data.

One theoretical point, not counted as a finding: `write_thread_stack`
(`V/crash/native.rs:210`) pauses the main thread, then calls
Windows functions that may need a lock that thread holds. The freeze report
could then hang. It only runs when the window is already frozen.

## Not covered

- VR and macOS code: `xr_device.rs`, `xr_metal.rs`, `xr_frame.rs`,
  `metalfx.rs`, `V/splash/mac.rs`, `V/sys_probe/macos.rs`.
- Most call sites in `aurora-render/src/dlss.rs` (9,268 lines). Its library
  loading, function types, text handling and device setup were read.
- The rest of `V/crash/linux.rs` and `V/crash/native.rs`, and `V/crash/mod.rs`.
- The C and C++ code behind the FFI calls.
- Clamps outside `aurora-viewer`, which were listed but not read one by one.
- Anything at run time: no Miri, sanitizer, fuzzing or long session was run, and
  the workspace was not built or tested, since only this file was added.
