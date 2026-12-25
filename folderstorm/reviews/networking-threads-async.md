# Review: networking, threads and async

Bugs and performance improvements in networking, threads and async code,
ranked by impact. Rendering, memory and crashes, and the interface are
covered by other reviews. The findings describe the code as reviewed; what
was fixed since is in [What was fixed](#what-was-fixed).

- Reviewed: `main` at `dac447af`. Paths are relative to `crates/`.
- **Origin** says where the code comes from. *Upstream* code should be fixed
  in Aurora, or here with a small `// Folderstorm:` hook; *Fork* code is ours.

## How each finding was checked

| Label | Meaning |
|---|---|
| **Measured** | Reproduced with a small program running the real `aurora-net` code against fake servers on `127.0.0.1` (Linux, 4 cores, release build). The program is not in the repository |
| **Read** | Found by reading the code, and the tokio or reqwest source where it matters. Not reproduced |

Not done: no run of the viewer, no grid, no Windows run, and no `cargo test`
or `clippy` (nothing changed). The effect on a real grid is an estimate
everywhere.

## Summary

| # | Finding | Impact | Checked | Origin |
|---|---|---|---|---|
| [1](#1-bake-requests-can-stop-every-asset-download) | Bake requests can stop every asset download | High | Measured | Upstream |
| [2](#2-characters-in-the-background-read-the-network-too-slowly) | Characters in the background read the network too slowly | High | Read | Fork |
| [3](#3-the-first-login-packet-can-be-lost-costing-5-seconds) | The first login packet can be lost, costing 5 seconds | High | Measured | Upstream |
| [4](#4-most-capability-requests-can-wait-for-ever) | Most capability requests can wait for ever | Medium/high | Measured | Upstream |
| [5](#5-a-hibernating-character-skips-alerts-and-the-arrival-time-out) | A hibernating character skips alerts and the arrival time-out | Medium | Read | Fork |
| [6](#6-exit-and-logout-can-wait-on-the-disk-or-dns-without-limit) | Exit and logout can wait on the disk or DNS without limit | Medium | Runtime measured, rest read | Upstream |
| [7](#7-asset-retries-ignore-the-adaptive-limit) | Asset retries ignore the adaptive limit | Medium | Measured | Upstream |
| [8](#8-removing-objects-scans-the-whole-object-cache) | Removing objects scans the whole object cache | Medium/low | Measured | Upstream |
| [9](#9-large-replies-are-parsed-on-the-network-threads) | Large replies are parsed on the network threads | Medium/low | Parsing time measured | Upstream |
| [10](#10-smaller-findings) | Smaller findings (10) | Low | Read | Both |

### What was fixed

On top of the upstream sync (PR #146), in narrower forms than some of the
fixes proposed below, after a look at what each could make worse:

| Finding | What was done | What was left out, and why |
|---|---|---|
| 2 | In PR #149 | |
| 3 | The login waits, 1 s at most, until the socket can send | Resending refused packets sooner: it could use up the login packet's 3 tries at once |
| 4 | 60 s for a capability request without a limit of its own, 300 s for an inventory read | A default on the HTTP client: it would have cut slow transfers that are limited elsewhere |
| 5 | Alerts, notifications, taskbar flash and the arrival check run while hibernating, each message once | |
| 6 | The network's threads get 2 s to end at exit | A limit on the save threads: it could lose settings |
| 8 | An index of the children, compared with the full search in a test | |
| 9 | Replies from 256 KiB on are read on another thread, two at once at most | |

**Suggested order (when reviewed):** merge the open upstream sync first (see below), then 3
(one line, clear gain), 2 and 5 (our own code, small hooks), then 4.

### Already fixed in the open upstream sync (PR #146)

Checked by reading PR #146 at `be2663dd`, a draft not yet in `main`. It
rewrites `fetch.rs` and moves many of the lines cited here.

| Finding | With PR #146 |
|---|---|
| 1 | **Fixed**: a bake without a bake slot goes back in the queue and holds nothing, also during a retry pause |
| 7 | **Mostly fixed**: retries go back through the queue and its limit. The pause still has no random part |
| 10i | **Fixed**: a login can be cancelled (`login_cancel.rs`) |
| 2, 3, 4, 5, 6, 8, 9 | Still there: the code concerned is the same |
| 10 (the rest) | Not checked against it |

**Finding 2 is also fixed in PR #149** (`folderstorm/event_budget.rs`), for a
character behind another window. While hibernating, it uses the last frame rate
from before the sleep, so the budget can still be too small there.

---

## 1. Bake requests can stop every asset download

`aurora-net/src/fetch.rs:614`, `:636-645`, `:670-678`, `:919-959`;
`BAKE_SLOTS` at `:41`. **Measured.**

**What happens.** At most 24 bake requests (other avatars' clothing layers)
run at once. A bake request takes one of the shared download slots *first*,
then waits for a bake slot while holding it. During a retry pause (1, 2, 4,
8, then 16 s) it gives back the shared slot but keeps the bake slot. So when
the bake service fails, 24 bakes sleep on the bake slots, the next bakes
take every shared slot and wait, and nothing else can download.

**Why it matters.** Only our own avatar's bakes go in the urgent lane;
everyone else's compete with textures and meshes by size on screen
(`aurora-viewer/src/scene/textures.rs:2107-2113`), so a crowd puts many of
them at the front. Animations, sounds and the sky wait too.

Results with 96 bakes queued first, then 200 textures and 1 urgent asset
served in 50 ms each:

| Bake service | Urgent asset done | Textures done |
|---|---|---|
| No bakes | 0.05 s | 200 in 0.4 s |
| Answers in 1 s | 0.76 s | 200 in 2.4 s, the first after 1.8 s |
| Answers 503 | **31 s** | **0 of 200 after 50 s** (end of the test) |

Part of the middle row is normal, since the bakes had the higher priority.
How often the real bake service fails this way is not known.

**Fix.**
- Take the bake slot before the shared one: keep bakes in their own queue,
  or skip a bake in `queue.pop()` while `bakes.try_acquire_owned()` fails.
- Release the bake slot during the retry pause, like the shared one.
- Add a test: 48 bakes answered 503 must not delay a texture.

## 2. Characters in the background read the network too slowly

`aurora-viewer/src/app.rs:8355-8397` (`pump_network_events`), budget at
`:8390`. Slow loops: `folderstorm-session/src/behind.rs:40-42`,
`app/folderstorm_characters.rs:79-115`, `folderstorm-session/src/sleep.rs:32`.
**Read.**

**What happens.** A frame may spend 8 ms applying network events. Gaming mode
raises this to 60 ms because it draws only 2 frames a second: upstream's own
target is about 120 ms per second, so that "a busy region's object updates do
not pile up behind the slow loop" (`app/gaming_mode.rs:48-52`, with a test).
The Folderstorm slow loops do not get that budget:

| State | Frames a second | Time for events, per second |
|---|---|---|
| Upstream's target | 15 | 120 ms |
| Behind another character, default | 5 | **40 ms** |
| Behind, lowest setting | 2 | **16 ms** |
| Hibernating | 5 | **40 ms** |

The clock also starts about 60 lines before the pump (`app.rs:12473` against
`:12534`), so other work uses part of the 8 ms.

**Why it matters.** All events share one first-in, first-out queue without a
size limit. In a busy region the backlog grows, and chat, IMs (including the
host's shared chat) and teleport events wait behind object updates. The only
brake is the dynamic throttle (`aurora-net/src/throttle.rs:90`,
`session.rs:1207-1235`), which then asks the region for less data. The
backlog is worked through when the user comes back to that character.

**Fix.** Scale the budget with the time since the last pump, for example
`(elapsed × 12 %).clamp(8 ms, 60 ms)`; or give paused, behind and hibernating
characters gaming mode's 60 ms. This is one small hook at `app.rs:8390`, and
the test in `gaming_mode.rs` can be copied for the new rates. Later, a second
channel for chat, teleport and session events would keep them ahead of object
updates in every state.

## 3. The first login packet can be lost, costing 5 seconds

`aurora-net/src/session.rs:715-823`, `circuit.rs:188-201`, `:227-270`.
**Measured.**

**What happens.** The session creates its UDP socket and sends
`UseCircuitCode` at once with `try_send_to`. Until tokio's I/O thread has
reported the new socket as writable, `try_send_to` refuses without trying
(tokio 1.54.1, `runtime/io/registration.rs:194-204`). `raw_send` logs that at
trace level only, and the packet waits for its normal resend, 5 s later.

**Why it matters.** The login does nothing else until that packet is
acknowledged. Over 60 logins against a fake login server and simulator, the
packet arrived in under 1 ms 52 times, and **after 5.0 s, marked as a resend,
8 times (13 %)**: about one login in eight. With a bare socket and no other
work between the two calls, 1,999 of 2,000 first sends were refused; the
socket was ready about 40 µs later. The rate on Windows was not measured.

The same weakness exists later, more rarely: any reliable packet refused by a
full send buffer waits for its full resend delay, and acknowledgements are
dropped from the queue even when the send failed (`circuit.rs:243-247`,
`:391-409`).

**Fix.** Add `sock.writable().await` just after the bind
(`session.rs:715`), as the crate's own tests already do: with it, none of
2,000 first sends was refused. Then, in `Circuit::tick`, resend at the next
tick (25 ms) a packet that was never transmitted, and put acknowledgements
back when the send failed.

## 4. Most capability requests can wait for ever

`aurora-net/src/lib.rs:307-313` (the client), `caps.rs:594-659`. **Measured**
for the shared client: a request to a server that accepts it and never
answers was still waiting when the test ended after 45 s. The call sites were
read.

**What happens.** The HTTP client for capabilities has a 15 s *connect* limit
only. TCP keep-alive detects a dead machine, not a live simulator that never
answers. Each caller must add its own limit, and most do not.

**Why it matters.** The task never ends and the interface never gets an
answer or an error: an endless spinner, or a "request under way" flag that
blocks the next try. The most visible cases:

| What waits | Where |
|---|---|
| Inventory folders without AIS (batches one after the other, so one stuck batch blocks the rest) | `session.rs:4048` |
| Inventory background fetch without AIS (`InventoryTreeFetched` never sent) | `session.rs:4104` |
| Outfit changes and inventory edits, read-back after the change | `outfits.rs:153`, `:192`; `outfits/categories.rs:183`; `inventory/operations.rs:132`, `:177`, `:766`, `:1249`, `:1289` |
| Saving a wearable, uploading a local bake | `session/wearable_save.rs:98`; `local_bakes.rs:210` |
| Group members and bans, conference and group chat sessions | `session_groups.rs:164`, `:195`, `:200`, `:241`; `session_social.rs:269`, `:298`, `:327` |
| Offline messages, region and estate tools, land | `session_offline.rs:60`, `:140`, `:167`; `session/estate.rs:228`, `:341`, `:381`, `:553`; `session_land.rs:649`, `:680`, `:722`, `:746`, `:794`, `:819`, `:864`, `:1098` |
| Others | `session.rs:1564`, `:2603`, `:2712`, `:2728`, `:3407`, `:3750`, `:3825`, `:3898`, `:4155`, `:4217`, `:4253`, `:4647`; `session_search.rs:75`; `session/sim_requests.rs:83`, `:142`; `session/build_cmds.rs:914`; `user_info.rs:107`; `home.rs:85`; `abuse_report.rs:137`, `:179`; `lsl_syntax.rs:118`, `:238`; `viewer_stats.rs:610` |

Already limited: AIS, uploads, the seed and simulator features, the event
queue, scripts, experiences, the bridge and thumbnails.

**Fix.** One default on the client builder, `.timeout(Duration::from_secs(60))`.
A limit set on a request replaces the default, so the event queue (75 s) keeps
its own. Before that, check that the slow transfers (uploads, large inventory
reads) set theirs.

## 5. A hibernating character skips alerts and the arrival time-out

`aurora-viewer/src/app.rs:12888` (the frame returns when there is no
renderer); `app/folderstorm_characters/sleep.rs:168-200`. **Read.**

**What happens.** A hibernating viewer runs only the first part of the frame.
These steps come after the return, so they do not run until it wakes:

- **Alert sounds for background characters** (FEATURES 5.2):
  `update_sounds` (`app.rs:13021`) calls `folderstorm_background_alerts`
  (`:7460`), and `folderstorm_alerts_tick` runs from `:16136`. The feature
  made for background characters is silent for the ones that hibernate.
- **System notifications and the taskbar flash**: `update_attention`
  (`app.rs:13022`, `app/attention.rs:200`).
- **The arrival time-out** (`app.rs:14326-14339`): after a teleport or
  region crossing whose confirmation never comes, the viewer normally gives
  up waiting and sends movement updates again. Asleep, it keeps holding them
  (`session.rs:5054`, `:2183-2188`). This should be rare.

`ui_sounds`, `im_messages` and `attention` (`world/mod.rs:919-924`) are only
emptied by those steps: they grow during the whole sleep, and are all handled
at once on wake.

`plans/deep-sleep.md` § 3 accepts no AO, animations or teleport interface
while asleep, but does not mention the alerts or the time-out.

**Fix.** In `folderstorm_sleep_turn`, after `self.frame(…)`: run the
background alerts, `update_attention` and the arrival check, then empty the
three lists. Moving the arrival check into a small function called from both
places keeps the hook to one line.

## 6. Exit and logout can wait on the disk or DNS without limit

**Measured** for tokio's behaviour, with a runtime set up like ours; the rest
was **read**.

**The network runtime.** `aurora-net/src/lib.rs:121-122` holds a plain tokio
`Runtime`, dropped on the main thread by `drop(app)`
(`aurora-viewer/src/main.rs:454`). Dropping a runtime waits **without limit**
for running blocking work (tokio 1.54.1, `runtime/blocking/pool.rs:343-347`):
here a DNS lookup or an object cache write. With a slow DNS server or a
sleeping disk, the process stays alive after its window has closed. In the
test, with 8 s of blocking work left, the drop waited 7.9 s; with
`shutdown_timeout(2 s)` it waited 2.0 s.
`aurora-voice` already does it right (`lib.rs:236`, `shutdown_timeout(2 s)`).

**The small save threads.** These `Drop` implementations call `join()`
without a limit, on the main thread, both at exit and at logout
(`world.reset()`, `app.rs:4464`):

`world/favorites.rs:48`, `world/rlva/login.rs:80`, `world/hud_lock.rs:26`,
`world/hud_scale.rs:97`, `world/notification_history.rs:148`,
`world/inventory/trash_origins.rs:48`, `world/hover_height.rs:211`,
`world/parcel_env.rs:132`, `world/experience_log.rs:93`,
`ui/inventory/received/storage.rs:65`; and `ui/inventory/received.rs:230`
waits with `recv()` for a file still being read.

**Why it matters.** The rest of the exit is carefully limited (1 to 5 s per
step, `app.rs:8476-8513`). One stuck disk write still freezes the window at
logout.

**Fix.** Implement `Drop` for `NetClient` with `shutdown_timeout(2 s)` (the
runtime in an `Option`).

**Leave the joins of the save threads as they are** (corrected: this review
first proposed to limit them, and wrongly said that `tphistory.rs` does so).
They wait on purpose, so that the last change is on the disk before the
account's session ends. `tphistory.rs` waits without limit too, having left an
earlier 500 ms limit. A limit would swap a rare freeze for lost settings.

## 7. Asset retries ignore the adaptive limit

`aurora-net/src/fetch.rs:931-934`, `:187`. **Measured.**

**What happens.** After an error, the limit on simultaneous requests is cut
(`fetch_pace.rs`), but a request that retries takes a slot straight from the
192-slot semaphore without looking at that limit. The pauses have no random
part, so requests that failed together come back together. A slot given back
for a retry does not wake the dispatcher, which finds out at its next 100 ms
tick (`:628`).

**Why it matters.** When the asset server is overloaded, the viewer keeps
sending in waves, and queued urgent requests wait behind the retries. In the
test (400 assets, each refused once with a 503), the server saw up to 60
retries at once, when the limit should have been back at 24.

**Fix.** Put the request back in the queue with a due time, so that the same
limit and lanes apply; add a random part to the pause (`jittered` exists in
`caps.rs:702`); call `ended.notify_one()` when a slot is released.

## 8. Removing objects scans the whole object cache

`aurora-net/src/objcache.rs:253-279`, called from `session.rs:5389`.
**Measured.**

**What happens.** For each `KillObject` message that removes at least one
cached root object, the code goes through every cached object to find its
children, and compares each with the list of removed roots.

| Objects cached | Roots in the message | Time per message |
|---|---|---|
| 20,000 | 1 | 1.1 ms |
| 20,000 | 255 | 4.4 ms |
| 60,000 (the maximum) | 1 | 3.4 ms |
| 60,000 | 255 | 13 ms |

**Why it matters.** It runs on the session loop, which also receives packets
and sends movement and acknowledgements. Objects removed one message at a
time, such as rezzed bullets or vehicles, pay the full scan each time.

**Fix.** Keep a parent-to-children map next to `entries`. A `HashSet` for
`roots` alone would only help large messages, not the common small ones.

## 9. Large replies are parsed on the network threads

`aurora-net/src/caps.rs:658`, `outfits.rs:531`, `:617`. **Read**, with the
parsing time **measured**.

**What happens.** `from_xml` runs directly in the async task, on one of the
three network threads (`lib.rs:281`), for replies of up to 64 MiB
(`http_body.rs:59`). The UDP session loop shares those threads.

**Why it matters.** A few large inventory replies parsed together can occupy
all three threads. Packets are then read late, and pings look slower than
they are. Parsing took 7 ms for 500 items (0.3 MB), 78 ms for 5,000 (3 MB)
and 770 ms for 50,000 (30 MB). The effect on the UDP loop was not measured.

**Fix.** Above about 256 KiB, parse in `tokio::task::spawn_blocking`.

## 10. Smaller findings

All **Read**, all low impact.

| | Where | Problem | Fix |
|---|---|---|---|
| a | `app.rs:13114`, `plans/session-host.md:147-148` (Fork) | Background and hibernating characters ask the region for the same draw distance and bandwidth as the active one | Ask for less while hibernating; this also reduces finding 2 |
| b | `app.rs:29417`, used at `:16168` (Upstream, felt in the fork) | The frame limiter sleeps the main thread. Behind at 2 to 5 frames a second, a Show or Switch command from the host waits up to 200–500 ms | For slow loops, use `ControlFlow::WaitUntil` and wake the event loop when a command arrives |
| c | `folderstorm-mcp-bridge/src/server.rs:32`, `:411`, `:605` (Fork) | A call waiting for the user's answer keeps one of 4 connections for up to about 70 s. Four of them block even the health and status calls | Keep one or two connections for calls that only read |
| d | `folderstorm-mcp-bridge/src/server.rs:408` (Fork) | If `accept` keeps failing (no file handles left), the loop uses a full core | Pause 50 ms after an error |
| e | `aurora-net/src/session.rs:1839`, called at `:5199`, `:5226`, `:5267`, `:5285` (Upstream) | Every object packet locks and rebuilds the motion list of all regions, which the 25 ms tick already does (`:1894`) | Update only the sending region, or leave it to the tick |
| f | `aurora-net/src/session.rs:833-846` (Upstream) | One packet is read per pass of the main `select!` | After the first, read up to about 32 more with `try_recv_from` |
| g | `aurora-net/src/session/object_cache.rs:40`, `:160` (Upstream) | Every 120 s all regions' caches are copied at once on the session loop | Copy one region per tick |
| h | `aurora-viewer/src/app.rs:8473-8474` (Upstream) | `shutdown` sends the logout, then sleeps 300 ms. If that packet is lost, the grid may keep the session for a while. The normal quit does wait for the answer | Wait for `LoggedOut`, 2 s at most |
| i | `aurora-net/src/session.rs:665` (Upstream) | A login under way cannot be cancelled: commands are not read until it ends (it has a time limit) | `select!` between the login and a cancel command |
| j | `aurora-net/src/caps.rs:975-990`, `:1022-1041`; `fetch.rs:897` (Upstream) | A malformed event queue reply is asked again with no pause; each asset is copied once more after its download | Count it as an error after a few in a row; hand over `Bytes` instead of a `Vec` |

---

## Looked at, no problem found

- **UDP:** socket buffer sizes, packet loss count, duplicate handling,
  acknowledgement after decoding, resend rules.
- **Teleports and crossings**, with a renderer: cancel, the arrival wait
  (15 s, plus 3 s per attachment), the seed asked after
  `CompleteAgentMovement`, tasks of removed regions stopped.
- **HTTP:** AIS retries, seed retries with a random pause, the event queue's
  error rules, the asset queue's order and cancellation, stalled downloads
  cut, clients of link previews, map tiles, GIF search and updater.
- **Threads:** scene jobs (own pool, below normal priority, limited wait at
  exit), the frame helpers, the render thread hand-off, the audio, microphone,
  voice and media plugin shutdowns, the log writer.
- **Fork code:** the session host's links (blocking I/O on their own threads,
  bounded queues), chat image upload, backup jobs, the MCP bridge's shutdown
  and time limits.
- **Locks:** no deadlock found. This was not a proof: lock order was checked
  where two locks are taken in the files above, not across the whole viewer.

## Not covered

`aurora-proxy`, `aurora-editor-sync`, the JPEG 2000 pool, distant terrain and
the Blender link were only searched for unlimited waits. The voice session's
own logic (`aurora-voice/src/session.rs`) was not reviewed.
