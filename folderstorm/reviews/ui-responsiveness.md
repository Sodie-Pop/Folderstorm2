# UI responsiveness review

A review of the whole viewer for one thing: how quickly the interface answers.
It covers slow or janky windows and lists, inventory and chat lag, work done on
the interface's thread that belongs elsewhere, wasted redraws, and small
user-facing bugs (wrong state, settings that do not stick). Rendering,
networking, memory and crashes are other reviews' subjects and are left out.

- **Reviewed:** `main` at `dac447af`, 2026-12-24. Line numbers are that
  commit's.
- **Changed since:** see [What was done](#what-was-done). The findings below are
  kept as they were written, before the fixes.
- **Paths** are relative to `crates/aurora-viewer/src/` unless they start with
  `crates/`.

## How to read this

The interface is immediate-mode: `App::frame` (`app.rs:12098`) lays out every
open window again at each frame, on the thread that also drives the world. Any
code inside a window therefore runs 60 times a second or more, and one slow
call is a visible hitch of the whole viewer, not only of that window. At 60
frames a second a frame has 16.7 ms for everything.

Most findings are one of three patterns:

1. **A cache keyed on `Inventory.generation` alone.** That number moves at
   nearly every fetch, wear, detach or received item, so the "cache" is rebuilt
   at almost every frame while the inventory loads, and at each change after.
2. **A full scan or sort of a list at every frame**, then a layout of every
   row, on screen or not.
3. **A file written on the interface's thread.**

The repository already has a good answer to each; the fixes below reuse them:

| Need | Already in the repository |
|---|---|
| Know which items changed | `inv.items.revision()` and `changed_since()` (`world/inventory/items.rs:128,135`) |
| Follow them without a rebuild | `ViewCache::update` (`ui/inventory/view.rs:1369`), `Counts::update` (`ui/inventory/aurora.rs`) |
| Limit rebuilds during a load | 500 ms throttle of `world/inventory/asset_ids.rs`; `LOADING_REBUILD` in `ui/inventory/replace_links.rs` |
| Lay out only the rows in sight | `show_rows` (`ui/group_profile/members.rs:612`, `ui/conversation_log.rs:205`), `skip_row` (`ui/appearance.rs`) |
| Save without blocking | `saves::replace` with `atomic_file::write` |
| Save once a drag ends | `save_when_released` (`ui/phototools.rs:206`), `app.rs:23252-23257` |

**What the evidence is.** Every finding was confirmed by reading the code and
its callers. The heavy ones were also timed, with throwaway benchmark tests
that are not in this branch, on a 4-core Linux cloud container (2.3 GHz Xeon),
at `opt-level = 2`, with the demo's "big" inventory of 30,000, 100,000 and
300,000 items. Figures are medians. Read them as proportions: the comment on
`ViewCache::prepare` gives 100 to 200 ms for a rebuild that takes about 400 ms
here, so a desktop PC should be two to four times faster. A finding without a
"Measured" line was not timed. Nothing was tried on a grid or in a running
viewer.

## Ranking

| # | Finding | When it is felt | Code | Fix size |
|---|---|---|---|---|
| 1 | The session host paints every window again five times a second | Whenever the host is in use, more on large screens | Fork | Medium |
| 2 | One inventory change rebuilds the whole index for the environment lists and pickers | Each wear, detach or received item with Quick preferences, Environment, Phototools or Director open | Upstream | Small for the limit, medium for the cure |
| 3 | Sorting the inventory by Type, Rights, Creator, Worn or Count brings the full rebuild back | Each wear, detach or received item | Upstream | Medium |
| 4 | "Add more" of the outfit editor lays out the whole wardrobe at every frame | Editing an outfit, above all while searching | Upstream | Small |
| 5 | Preferences sliders write a crash file, with an fsync, at every frame of a drag | Any slider drag | Upstream | Small |
| 6 | Environment and notecard pickers scan the whole inventory at every frame | While the dialog or list is open | Upstream | Small |
| 7 | The notification history lays out all its cards at every frame | While the History tab is open | Upstream | Small |
| 8 | Searching the inventory while it loads runs the whole search at every frame | First minutes after login | Upstream | Small |
| 9 | Some choices are not saved until another setting is, or a normal exit | After a crash or a kill | Upstream | Small |
| 10 | The local assistant's inventory tools run on the interface's thread | While an assistant is connected | Fork | Medium |
| 11 | Friends, contacts and chat member lists rebuilt and sorted at every frame | While People or Conversations is open | Upstream | Medium |
| 12 | Other windows scan the inventory again at each generation | First minutes after login | Both | Medium |
| 13 | Five small files written on the interface's thread, not atomically | Pinning a group, opening a notice, volumes | Upstream | Small |
| 14 | Preferences prepared at every frame while closed | Always, more with many RLVa devices | Upstream | Small |
| 15 | Smaller items | – | Both | Small |

"Fork" is Folderstorm's own code; "upstream" is Aurora's, where a fix is best
sent upstream so that merges stay cheap.

## What was done

Each finding was checked again before it was touched. "Before" and "after" are
medians on the machine described above, for 30,000 / 100,000 / 300,000 items
unless the line says otherwise. "Left" says what was not worth its change, or
would need a deep change of Aurora's code.

| # | Status | Before | After | Left |
|---|---|---|---|---|
| 1 | Fixed | 67-93 ms a paint at 1120 x 760, about 200 ms at 1920 x 1080 | 5-6 ms and 5-11 ms; under 0.2 ms when nothing changed | Laying out only the chat lines in sight (2 ms at 500 lines) |
| 2 | Fixed | 38 / 119 / 457 ms a change | 2 / 9 / 34 ms; the environment lists at most once a second | The first opening still sorts everything, once |
| 3 | Fixed | 35 / 98 / 396 ms a change (Type) | 0.5 / 1.4 / 8 ms | |
| 4 | Fixed | 62 / 239 ms a frame for "a" (30,000 / 100,000) | 0.2 ms or less | |
| 5 | Fixed | A file flushed to the disk at every frame of a drag | Written only when a setting the file holds changed | Splitting the settings pass: a deep change of `app.rs`, never measured |
| 6 | Fixed | 0.9 / 5 / 23 ms a frame | The same scan, at most once a second | |
| 7 | Fixed | 0.4 / 2.7 / 15 ms a frame for 10 / 100 / 500 entries | 0.2 / 0.2 / 0.4 ms | |
| 8 | Fixed | One search, for "bob": 7 / 28 / 115 ms, at almost every frame of the load | The same search, at most twice a second past 10,000 entries; what the user changes still shows at once | |
| 9 | Fixed | Lost by a crash or a forced close | Saved four seconds after the click or key that changed it | |
| 10 | Fixed | Every item hashed at each poll: 9 / 44 / 161 ms | Only the items that changed | |
| 11 | In part | Participants panel: 0.6 / 2.7 ms for 200 / 500 people | 0.2 / 0.5 ms | The friends lists: 1 ms at 500 friends; sorting them without copies gained nothing and was taken out |
| 12 | In part | One scan per frame while the inventory loads | Twice a second: map, places, region restart, AO picker, Director, gesture boards, desktop icons, alert sounds | The texture picker, material editor, texture view, gesture editor and "Move to" decide what may be used from the exact inventory; the Gestures window reads its rows straight from it |
| 13 | Separate persistence change (#149) | Five files written on the interface's thread | A save thread, and a new file that replaces the old one | |
| 14 | In part | Lists built at every frame | The RLVa and parcel lists only while the window is open | The rest is a few small copies |
| 15 | In part | 1,000 log rows laid out | The omnifilter's log lays out the rows in sight | `draw_ui`, the synchronisation dot, the skin's dates and the Marketplace filter: small, never measured. The 4 / 5 clamp changes nothing today |

New code is in modules of its own: `folderstorm/kept.rs`, `settings_lists.rs`,
`cards_in_sight.rs` and `raster.rs`,
`folderstorm_characters/host/ui/canvas.rs`, `app/folderstorm_autosave.rs`,
`ui/appearance/add_found.rs` and `ui/inventory/view/follow.rs`. What Aurora's
files gained is marked `// Folderstorm:`.

## High impact

### 1. The session host paints every window again five times a second

- **Where:** `folderstorm_characters/host/ui.rs:65` (`TICK`, 200 ms),
  `:1188-1198` (`about_to_wait` calls `redraw_all` at each tick),
  `:829-900` (`render_on`); `folderstorm_characters/host/ui/panels.rs:256-271`
  (`redraw_all`); `crash/software.rs:117-195` (`triangle`, `sample`).
- **What happens:** while a character runs, every host window (main, panels,
  bar, settings, monitors) is laid out and painted again at each tick, whether
  something changed or not (only a monitor's live picture needs it). With no
  character running it is once a second. The painter was written for the crash
  window: one thread, and for each pixel three edge tests, a four-texel filter
  and a floating-point blend, even for a flat background. The whole window is
  repainted when one character of it changes, and an egui animation (a hover
  fade, a scroll) repaints back to back. The shared chat lays out every line it
  keeps, up to 500 per conversation and 1,000 in "All"
  (`crates/folderstorm-session/src/chat.rs:64,71`;
  `folderstorm_characters/host/chat_ui.rs:226`).
- **Why it matters:** all of it runs on the thread that takes the clicks and
  keys, so typing in the shared chat and pressing the bar's buttons wait behind
  a repaint. The cost grows with the size of the window and the number of
  monitors, and it is a constant use of a processor core next to the viewers.
- **Measured:** painting one frame of the main window took 67 to 93 ms at its
  opening size (1120 x 760), about 200 ms at 1920 x 1080 and 330 to 380 ms at
  2560 x 1440, against 0.4 to 3.3 ms to lay it out. At that speed, from 1920 x
  1080 up one repaint takes as long as the 200 ms between two, and the thread
  never rests. On a PC three times faster, the window at its opening size
  still takes 20 to 30 ms, five times a second, and a display scale of 150 %
  more than doubles its pixels.
- **Fix:** keep the processor painting, which is a deliberate choice
  (`folderstorm/plans/session-host.md`), and do less of it:
  1. Have `host.tick` say whether anything shown changed, and redraw only the
     windows concerned. Clocks and "since" texts need one redraw a second.
  2. After `tessellate`, compare the primitives with the last ones and skip the
     painting when they are equal; when they are not, repaint only the
     rectangle that differs.
  3. In the painter, fill untextured rectangles by rows and copy glyphs without
     the four-texel filter when they are drawn at their own size.
  4. Lay out only the chat lines in sight, as the viewer's own chat does.

### 2. One inventory change rebuilds the whole index for the environment lists and pickers

- **Where:** `picker_order`, `ui/inventory/view.rs:330-359`. Main caller:
  `EnvironmentUi::refresh`, `ui/environment.rs:187-198`, through `list_ranks`
  (`ui/environment.rs:1098-1120`), called at each frame while Environment, Quick
  preferences, Phototools or Director is open (`app.rs:24470-24476`).
  Others: `app/phototools.rs:88-94`, `app/snapshot.rs:3104-3110`,
  `ui/ao.rs:670`, `ui/inventory/move_to.rs:68`,
  `ui/inventory/replace_links.rs:86`, `ui/inventory/thumbnail.rs:292`,
  `imports/ui/destination.rs:41`, `imports/ui/folder_preview.rs:70`,
  `ui/region/estate_wide.rs:964`.
- **What happens:** the order is cached by `inv.generation`. When it moves, a
  new `ViewCache::default()` is filled and sorted from every folder and item,
  then a rank map of the whole inventory is built from it. `refresh` waits a
  second between two rebuilds, but only while folders are still being scanned:
  the `|| self.scan_left == 0` of `ui/environment.rs:189` drops the limit once
  the inventory is complete.
- **Why it matters:** for anyone who keeps Quick preferences open, each wear,
  detach or received item freezes the viewer once. The comment on
  `ViewCache::prepare` (`ui/inventory/view.rs:1152-1154`) gives the price of
  this same rebuild on a large account: "one frame of 100 to 200 ms". The
  inventory window was cured of it; these windows were not.
- **Measured:** one rebuild took 38 ms for 30,000 items, 119 ms for 100,000
  and 457 ms for 300,000. Following one changed item in `ViewCache` took 0.07,
  0.5 and 2 ms.
- **Fix:** keep one `ViewCache` for the pickers and let `prepare` follow the
  item journal, as the inventory window does. Rank only what is asked for: the
  environment lists need the settings items (type 56), not every entry. At the
  least, keep the one-second limit when the scan is over.

### 3. Sorting the inventory by Type, Rights, Creator, Worn or Count brings the full rebuild back

- **Where:** `ViewCache::update`, `ui/inventory/view.rs:1369-1382`; `prepare`,
  `:1158-1192`; `rebuild`, `:1278-1323`.
- **What happens:** for these five columns `update` returns `false` at once, so
  every change of the generation, even one that touched no item, rebuilds and
  sorts every entry.
- **Why it matters:** a user who clicks the Type or Creator column gets back
  the 100 to 200 ms frame the incremental path was written to remove, at each
  wear or detach, for as long as the sort stays, and the sort is remembered.
- **Measured:** with the Type sort, one changed item cost 35, 98 and 396 ms
  for 30,000, 100,000 and 300,000 items; with the name sort, 0.07, 0.5 and 2
  ms. A generation that changed no item cost as much as one that did.
- **Fix:** first, return `true` when `changed_since` is empty and no folder
  changed. Then key again only the changed items and the links that point to
  them (a map from original to links is enough); for Count, only the folders
  that hold them and their parents.

### 4. Appearance › edit an outfit › "Add more" lays out the whole wardrobe at every frame

- **Where:** `add_list`, `ui/appearance.rs:1706-1762`, called at
  `ui/appearance.rs:2080`.
- **What happens:** at each frame the list lower-cases the name of every
  clothing item, body part and object of the inventory, sorts the matches with
  `sort_by_key` (the natural-order key is computed again at each comparison),
  then lays out a row for each match, off screen included. With an empty search
  every name is still lower-cased, because the cheap `it.parent == root` test
  comes after the name test.
- **Why it matters:** typing the first letter of a search matches most of the
  wardrobe. On a large inventory the window, and the viewer, all but stop until
  the search is narrowed, and each further letter takes a frame that long.
- **Measured:** per frame, 62 ms (30,000 items) and 239 ms (100,000) for the
  search "a"; 10 and 30 ms for "bob", the name of one product in ten; 4 and 9
  ms with an empty search.
- **Fix:** keep the sorted matches and rebuild them only when the query, the
  worn items or `inv.items.revision()` change. Sort with
  `sort_by_cached_key`. Put the parent test first. Lay out only the rows in
  sight: every row has the same height, so `show_rows` fits, or the `skip_row`
  of the outfit list in the same file.

## Medium impact

### 5. Dragging any Preferences slider writes a crash file, with an fsync, at every frame

- **Where:** `app.rs:15810-15854` (the settings pass), call at `app.rs:15812`;
  `crash/mod.rs:309-323` (`update`) and `crash/mod.rs:128-139` (`save`).
  Sources of the flag: `ui/options/cx.rs:915-917` with `app.rs:20616`
  (Preferences), `app/quick_prefs.rs:36-38`, `app/phototools.rs:63-65`,
  `app/debug_settings.rs:25`.
- **What happens:** a slider reports `changed` at every frame of its drag. Each
  time, the settings pass calls `crash::update`, which reads and parses
  `session.json`, writes `session.pending`, calls `File::sync_all` and renames
  it, all on the interface's thread. The same pass also rebuilds the theme and
  its visuals, the keyword matcher, the trusted sites, the spelling and the
  render settings, whichever slider moved.
- **Why it matters:** `sync_all` waits for the drive, so its cost depends on
  the drive and on the antivirus that looks at each new file. On a slow one the
  sliders of volume, draw distance, opacity and so on stutter, and the world
  with them. The authors met this already: the comment at
  `app.rs:15803-15804` says "never fsync the crash snapshot during a drag", but
  only the interface scale is protected.
- **Measured:** about 0.3 ms per frame, 1.5 ms at worst, on this container's
  virtual drive, where a sync costs next to nothing. That is not what a home
  PC pays: time `crash::update` on the Windows PC before and after the fix
  (the settings pass has no profiling step of its own yet). It ranks here for
  its reach and its small fix, not for a proven cost.
- **Fix:**
  1. In `crash::update`, keep the last theme, language, font, font scale and
     crash-report choice written, and return at once when they are the same.
     That alone removes the write from nearly every slider.
  2. Write the record off the frame's thread (`saves::replace`), and only once
     no pointer button is down.
  3. Split the pass: apply the theme, keywords, spelling and link settings only
     when their own part of the settings changed.

### 6. The environment and notecard pickers scan the whole inventory at every frame

- **Where:** `ui/land/dialogs.rs:913-917` (About Land);
  `ui/region/estate_wide.rs:747-749` (Region, environment) and `:955-965`
  (Region, covenant notecard); the open lists of the day-cycle and sky editors,
  `ui/env_day_editor.rs:713-714,802-803` and `ui/env_editor.rs:369-370`.
  The work is in `world/env_select.rs:103` (`places`), `:162` (`build`), `:182`
  (`items_of`) and `:232` (`scan_step`).
- **What happens:** there is no cache at all in these dialogs. Each frame walks
  every folder twice to build two maps of places, filters every item and sorts
  the result. The notecard dialog lower-cases and copies the names of all the
  notecards, then sorts them.
- **Why it matters:** as long as the dialog is open the viewer runs at a lower
  frame rate, more so the larger the inventory.
- **Measured:** `scan_step` and `build` together took 0.9 ms per frame for
  30,000 items, 5 ms for 100,000 and 23 ms for 300,000, in an inventory
  without a single settings item, so this is the floor. The notecard dialog
  was not measured.
- **Fix:** use the list `EnvironmentUi` already keeps (`catalog()`), or keep one
  per dialog keyed on `inv.items.revision()`, the sort and the query. Run
  `scan_step` a few times a second, not at every frame. `app.rs:12833-12835`
  has the same per-frame `scan_step` until the scan ends.

### 7. The notification history lays out all its cards at every frame

- **Where:** `history_list`, `ui/notification_center.rs:823-923`;
  `history_card`, `:1160-1211`; up to 500 entries, `world/notification_history.rs:19`.
- **What happens:** each frame copies every entry, applies the privacy filter,
  lower-cases title and body when a search is typed, then lays out every card
  with its text, on screen or not.
- **Why it matters:** a busy resident with group notices reaches the 500 entries
  within the 30 days kept, and the frame rate drops while the History tab is
  open.
- **Measured:** 0.4 ms per frame for 10 entries, 2.7 ms for 100 and 15 ms for
  500, nearly a whole frame.
- **Fix:** keep the filtered list, keyed on the history's version, the query and
  the RLVa state. Remember each card's height and skip the cards out of sight,
  as `outfit_list` does (`ui/appearance.rs:1262-1286`).

### 8. Searching the inventory while it loads runs the whole search at every frame

- **Where:** `ViewCache::search`, `ui/inventory/view.rs:1733`; the creators'
  names, `ui/inventory.rs:3643-3675`.
- **What happens:** the results are dropped each time items or folders change.
  While folders arrive (minutes on a large account, right after login), an
  active search, or the Recent, Worn or Favorites tab, therefore filters every
  entry again at almost every frame. A search by Creator or in All fields adds,
  at every frame even when nothing changes, a name lookup for each creator of
  the inventory, a map of owned `String`s, and in `search` a copy of that map
  (`facts.names.clone()`).
- **Why it matters:** typing in the search field is at its slowest just after
  login, when people look for something to wear.
- **Fix:** while the load is busy, refresh the results two to four times a
  second, and at once when the query changes. For creators, use the shared
  `creator_names` cache built a few lines below (`ui/inventory.rs:3681-3706`),
  which is an `Arc` with a time limit.

### 9. Some choices are not saved until another setting is, or until a normal exit

- **Where and what:**

  | Choice | Code |
  |---|---|
  | Changes made in Preferences, when the window is closed by its shortcut or its toolbar button | The save at `app.rs:20664-20666` runs only when the window closes itself. `app.rs:6539`, `app.rs:18667` and `ui/bars.rs:3294` set `panels.settings` to false first, so the test never passes |
  | Every change made in the Debug settings window | `app/debug_settings.rs:22-26`: the comment says "applied and saved [...] by the frame's settings pass", but that pass (`app.rs:15810-15854`) applies and never saves |
  | Enhanced water and the wet look, changed on the Environment window's Sea page | `app.rs:24496-24500`: the same comment, the same gap |
  | "Don't ask again" on deleting from the inventory | `app/inventory.rs:640`, applied after the comparison of `app.rs:23252` that would have saved it |
  | Ban lines | `app.rs:19016` (its neighbours save) |
  | Mini-map colours | `app.rs:24378` |
  | Contacts torn off or docked | `app.rs:11359` |
  | Full screen (F11) | `app.rs:28742` |
  | Volume of the videos in link previews | `app.rs:22982` |
  | The bandwidth set by the chat command | `app/chat_commands.rs:239` |
  | Last pose of the pose stand | `app/pose_stand.rs:67` |
  | Which panels were open | `app.rs:24534-24542` |

- **Why it matters:** a normal exit saves everything (`shutdown`,
  `app.rs:8437`), and so does the next change that saves. What is left shows
  after a crash, a power cut, a driver reset or a kill from the task manager:
  the viewer comes back with the old choices. Preferences and Debug settings are
  the painful ones, since people change them while hunting for a crash.
- **Fix:** one autosave in place of a `save()` at each site: a flag that the
  settings pass and the sites above set, and one place that saves a moment
  later, once no pointer button is down, on the model of `layout::Autosave`
  (`ui/layout.rs:161-191`). Closing Preferences by any path should set it too.

### 10. The local assistant's inventory tools run on the interface's thread

- **Where:** `mcp_bridge/journal.rs:77-154` (`prints`, `scan`), called through
  `follow` from `mcp_bridge/desk.rs:1587`; `mcp_bridge/tools.rs:443-505`
  (`search`).
- **What happens:** for ten minutes after an assistant asks for
  `inventory_changes`, every folder and item is hashed again, up to once a
  second, each time the generation moved. `search` lower-cases every name, runs
  the folder tests on each match, then keeps and sorts all the matches to
  return at most a page of them.
- **Why it matters:** the user sees a regular hitch, once a second at worst,
  with nothing on screen to explain it.
- **Measured:** one comparison's hashing took 9 ms for 30,000 items, 44 ms for
  100,000 and 161 ms for 300,000. `search` was not measured.
- **Fix:** have the journal read `inv.items.changed_since()` and hash only those
  items (the folders are few). In `search`, keep only the best `limit` matches
  while counting the others, and test the cheap conditions first.

### 11. Friends, contacts and chat member lists are rebuilt and sorted at every frame

- **Where:** `ui/people/friends.rs:120-191` (`lines`) and `:240-262`;
  `ui/people/blocked.rs:128-137`; `ui/people/recent.rs:105-113`;
  `ui/people/groups.rs:74`; `ui/contacts.rs:1137-1165,1602-1645`;
  `ui/chat/members.rs:88-131` (sorts) and `:206-232` (rows).
- **What happens:** each frame builds a record of several `String`s per friend,
  copies the names into a second map, sorts, then builds another map to reorder
  the first list. The friends' rows skip their painting off screen but still
  register with egui. The participants panel of a group chat has no off-screen
  test at all: every participant is painted, and asks for a picture
  (`wanted_pics`), at every frame.
- **Why it matters:** the cost is steady for as long as People or Conversations
  is open, and grows with the friends list or the size of the group.
- **Measured:** per frame, the friends list took 0.25 ms for 50 friends, 0.9
  ms for 500 and 2.7 ms for 1,500; the participants panel added 0.6 ms for 200
  people and 2.7 ms for 500. Small alone, paid at every frame.
- **Fix:** keep the prepared list and rebuild it when the friends, names,
  presence, sets or filter change, or at most twice a second. Lay out the rows
  with `show_rows` (their height is fixed). Ask for the pictures of the rows in
  sight only.

### 12. Other windows scan the inventory again at each generation

- **Where:** `ui/worldmap/overlay.rs:148-191` (landmarks of the map),
  `ui/texture_picker.rs:577,633,851` and `ui/texture_picker/tree.rs:71-160`,
  `ui/gestures.rs:141-157`, `ui/gestures/editor.rs:448-462`,
  `folderstorm/gesture_boards/dialogs.rs:465`,
  `folderstorm/desktop/style_ui.rs:389-397`,
  `app/folderstorm_characters/alerts.rs:144-150`,
  `app/region_restart.rs:372-390`, `ui/places/aurora.rs:443-460`,
  `app/director_extra.rs:274-279`, `ui/ao.rs:682-702`,
  `ui/texture_library/material_editor.rs:350`,
  `ui/texture_library/texture_view.rs:126`.
- **What happens:** each keeps its list by generation and rebuilds it from every
  item. Once the inventory is complete that is one scan per change, which is
  fine for the small lists. During the load it is one per frame.
  `ui/ao.rs:700-705` also lays out every notecard or animation found in a box
  150 points high.
- **Why it matters:** opening the map, the gestures or the texture picker in the
  first minutes after login makes the viewer crawl.
- **Fix:** one small shared helper, "a list of the items of these types", that
  follows `changed_since` or refreshes at most twice a second, used by all of
  them. `show_rows` for the AO's list.

## Low impact

### 13. Five small files are written on the interface's thread, and not atomically

- **Where:** `world/groups.rs:225-242` (pinned groups),
  `world/group_data.rs:742-762` (notices read, at each notice opened),
  `world/calls.rs:302-317` (voice volumes), `world/status.rs:204-222`
  (invisible status), `world/region_titles.rs:351-368` (group titles by region).
- **Why it matters:** each is a short hitch on a slow or scanned drive. A crash
  in the middle of `fs::write` leaves a truncated file, and the pins, read marks
  or volumes are lost at the next start.
- **Fix:** build the bytes, then `saves::replace` with `atomic_file::write`, as
  the settings do.

### 14. Preferences are prepared at every frame while closed

- **Where:** `draw_options`, `app.rs:20344-20446`, called at `app.rs:24531` and
  `:20932`.
- **What happens:** with the window closed, each frame still formats one
  `String` per active RLVa restriction (`world/rlva.rs:817`), copies the
  parcels' environment list, the account information, the joystick snapshot and
  the camera settings, and builds the game controller's view.
- **Why it matters:** small for most people; someone wearing many RLVa devices
  pays for hundreds of formatted strings at each frame.
- **Fix:** keep the polls the function needs (folders, backup, chat log) and
  fill `options_ui` only when `self.panels.settings` is true.

### 15. Smaller items

- **Work repeated in `draw_ui`:** `world.landmarks.named` (`app.rs:21345`),
  `recent_places()` (`app.rs:21514`), the matching of graphics presets
  (`app.rs:21524-21525`) and `conversations_badge()` twice (`app.rs:21902,21951`)
  run at every frame. Compute them when their source changes.
- **Synchronisation dot:** `sync_state` (`ui/inventory/aurora.rs:248-259`) walks
  all the folders up to twice per frame while the inventory is open. A counter of
  fetching and failed folders would do.
- **Skins:** `maybe_reload` (`ui/skin.rs:189`, `stamp` at `:119-135`) reads the
  date of the theme, the layout and every icon once a second on the interface's
  thread. Do it on a worker, or only while a skin is being edited.
- **Omnifilter log:** up to 1,000 rows are laid out at every frame
  (`ui/omnifilter.rs:452-466`, `omnifilter.rs:65`). Rows of one height:
  `show_rows`.
- **Marketplace listings:** with a filter typed, `matches`
  (`ui/marketplace_listings.rs:1153`) walks each folder's subtree again at every
  level and frame, lower-casing every name. Keep the set of matching folders by
  query and generation.
- **A trap for later:** `closed_folders` and `restore_closed`
  (`ui/inventory/view.rs:2176-2184`) clamp the tab to 4 while every other method
  of the tree clamps it to 5. Nothing is wrong today, since only the Recent tab
  (2) uses them; on tab 5 they would save and restore another tab's folders.
  Use one constant.

## Checked, nothing to report

- **Chat transcript:** virtualised, with cached heights (`ui/chat/view.rs`,
  `conversation_lines` in `ui/chat.rs:3713`).
- **Main inventory window by name or date:** follows the item journal; the
  counters are throttled.
- **Lists that lay out only what shows:** group members, conversation log,
  gestures, area search, land scripts, top objects, outfit list and gallery,
  places.
- **File dialogs, imports, exports, backups, folder uploads:** on their own
  threads.
- **`Settings::save` and the window layout:** copied on the frame, written by a
  worker, once the pointer is released.
- **Folderstorm's workspaces, margin desktop, gesture boards, backgrounds and
  character alerts:** cheap per frame; their changes are saved when the button
  is released.

## Suggested order of work

1. **Finding 1**, the costliest and Folderstorm's own code: skipping the
   windows that did not change brings most of the gain.
2. **Findings 4 and 5**, and the one-second limit of finding 2:
   a few lines each.
3. **Finding 9**: the settings autosave.
4. **Findings 2, 3, 6 and 12 together**: one shared, incremental index
   of the inventory answers all four. It touches several upstream files, so
   propose it to Aurora rather than carry it in the fork.
5. **Findings 7 and 11**: lists that lay out only what shows.
6. **Finding 10**, before the assistant is used on large inventories.
7. The rest as the files are touched for other reasons.
