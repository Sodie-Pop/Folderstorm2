# Review: everyday use and new feature ideas

Improvements and new features for residents and creators who already know Second
Life, ranked by value for the effort. Brand new residents have their own plan
(new user mode), so nothing here is about them. This is a report only: no code
was changed. Updated on 2026-12-25 with the human's first decisions.

- Reviewed: `main` at `dac447af`. Unless a path starts with a top folder
  (`crates/`, `docs/`, `folderstorm/`), it is relative to
  `crates/aurora-viewer/src/`.

## In short

1. **The viewer has more than people can find.** Folderstorm's own features
   have no default key, no button in any bundled interface, and are mostly off
   until someone finds their Preferences page. Ideas 1 and 2 fix that cheaply.
2. **Some controls are drawn but can never be used.** 45 places in the code
   draw a greyed "not available yet" control (idea 7).
3. **The best way to stand out is to use what a viewer knows and an in-world
   HUD does not**: all your characters' inventories, your past looks, your
   chat history, the crowd in a region, the item you left somewhere (ideas 6,
   9, 10, 11, 12 and 14).

If you only pick three, take **1**, **2** and **3**: they are small to medium,
almost entirely in our own files, and make everything else easier to reach.

## How this was checked

| Label | Meaning |
|---|---|
| **Read** | Found by reading the code; the lines given were checked |
| **Seen** | Also seen in a demo-mode screenshot (offline, Linux) |
| **Web** | Taken from web search results, not from the full page |

Every finding is **Read** unless marked. Not done: no grid, no Windows run, no
tests, and no talk with real users. **Value is a judgement**, not a measurement.
Sizes are estimates for new code with its tests and its English, French and
Japanese texts:

| Size | Lines | Same size as |
|---|---|---|
| **S** | up to about 700 | The region restart alert (`app/region_restart.rs`, 698) |
| **M** | about 700 to 3,000 | The money tracker (1,313) or the setup backup (2,963) |
| **L** | more | Gesture boards (3,795), workspaces (14,937) |

**Merge cost** says how much of the change sits in upstream files. *Low* is our
own module plus a few hooks. *Upstream* means the change is best sent to Aurora
(`AGENT_RULES.md` § 2).

## Ranking

| # | Idea | Helps | Value | Size | Merge cost |
|---|---|---|---|---|---|
| [1](#1-a-window-that-shows-what-this-viewer-adds) | A window that shows what this viewer adds | Everyone | High | S | Low |
| [2](#2-a-jump-box-for-everything) | A jump box for everything | Everyone, keyboard users | High | S, then M | Low |
| [3](#3-action-board) | Action board: a gesture board that does more than gestures | Hosts, DJs, roleplayers, HUD users | High | M | Low |
| [4](#4-one-place-to-move-in-from-another-viewer) | One place to move in from another viewer | People who switch | High | S, then M | Low |
| [5](#5-event-reminders-and-times-you-can-read) | Event reminders and times you can read | Event-goers outside US Pacific time | High | S, then M | Low |
| [6](#6-a-guard-for-no-copy-items) | A guard for no-copy items | Decorators, shoppers | High | M | Low |
| [7](#7-finish-or-hide-the-greyed-controls) | Finish or hide the greyed controls | Everyone | Medium | S each | Upstream |
| [8](#8-versions-of-scripts-and-notecards) | Versions of scripts and notecards | Scripters | High | M | Low |
| [9](#9-look-history-and-a-fitting-room) | Look history and a fitting room | Shoppers, fashion | High | S, then M | Low |
| [10](#10-tell-me-when-there-is-room) | "Tell me when there is room" | Event-goers, shoppers | High | M | Low |
| [11](#11-search-every-conversation) | Search every conversation | Everyone, merchants | High | M | Low |
| [12](#12-one-search-over-all-my-characters-inventories) | One search over all my characters' inventories | People with alts | High for them | M | Low |
| [13](#13-l-ledger-and-customer-card) | L$ ledger and customer card | Merchants, landlords | Medium/high | M | Low |
| [14](#14-place-rules) | Place rules | Clubbers, builders, photographers | Medium/high | M | Low |
| [15](#15-what-have-i-allowed) | "What have I allowed?" | Everyone | Medium | M | Low |
| [16](#16-smaller-and-later-ideas) | Ten smaller or later ideas | Mixed | Mixed | S to L | Mixed |

**Suggested order:** 1 → 2 → 3, then 5 (reminders only) and 4 (the hub only) as
quick wins, then 6, 8 and 9 for creators and shoppers. Idea 7 can run beside
them as small pull requests to Aurora.

---

## 1. A window that shows what this viewer adds

**Helps:** everyone; most of all people who installed Folderstorm2 and do not
know what makes it different.

**Why it matters.** Work already done is invisible:

- none of our eight keyboard actions has a default key (`folderstorm/keys.rs`,
  held by a test);
- none of our buttons is in a bundled interface
  (`crates/aurora-viewer/assets/toolbar/*.json`; **Seen** for the default one);
- the custom viewport, the taskbar, background alerts and chat image upload
  start off (`folderstorm/viewport.rs:67`, `folderstorm/desktop/store.rs:95`,
  `folderstorm/background_alerts/mod.rs:255`,
  `folderstorm/chat_upload/settings.rs:35`);
- the only entries in the menus are Gesture board… and Layouts in World, a menu
  of about 50 rows (`ui/bars.rs:1528-1529`), and two rows in Help. Folderstorm
  Help opens a web page.

**The idea.** Help › "What Folderstorm2 adds": one card per feature, with one
sentence and up to three buttons: *Open* or *Turn on*, *Settings* (at the right
Preferences row), *Set a key*. After an update, new cards come first with a
"New" mark. Also offer "Add our buttons to my toolbar" once, never by surprise.

**Size:** S. **Files:** new `folderstorm/tour/`; one hook beside
`folderstorm::gpu_diag::help_menu_item` (`ui/bars.rs:2033`). The product name
comes from `folderstorm-brand`.

**Care:** the new user plan's First steps guide is a different thing. This
window belongs to the full viewer; the guide's last step could point to it.

## 2. A jump box for everything

**Helps:** everyone who knows *what* they want but not *where* it is. A strong
gain for keyboard users.

**Why it matters.** There are 27 Preferences pages and more than 500 settings.
There are also at least seven separate search boxes: main menu, Preferences,
Inventory folders, layouts, Places, People, grid Search. The menu's own search
(`ui/menu.rs:1828`) is good, but no keyboard action opens it and it finds only
menu labels.

**The idea.** One key opens a small box. Type "sit", "bloom", a friend's name, a
landmark or a workspace, and press Enter.

- **Step 1 (S): commands.** `ui/toolbar/commands.rs` already keeps a list of
  every menu row with its name, its parent menu, and whether it is enabled or
  checked. `commands::request(ctx, id)` runs a row through its original
  handler, so RLVa and permission checks still apply. The jump box is a list
  and a text field on top.
- **Step 2 (M): things.** Add friends, landmarks, Inventory folders (the
  matching of `ui/inventory/folder_jump.rs`), workspaces
  (`folderstorm/workspaces/switcher.rs`) and outfits. A last row, "Search
  Preferences for …", opens Preferences with the text typed. Reading the
  settings directly is harder: that search only runs while the pages are drawn
  (`ui/options/cx.rs:1091`).

**Files:** new `folderstorm/jump/`; one more key in `folderstorm/keys.rs`; hooks
in `app.rs` to draw it and to catch the chat commands below.

**Care:** a greyed row should say why it is greyed. In the planned Simple view,
the box must follow the same filter as the menus.

### Opening it from chat: `/j` and `/jump`

**It is possible, and it fits.** The viewer already runs commands typed in
nearby chat, such as `dd 256` or `/standup` (`cmdline/mod.rs`), without sending
them.

**How it would work**

- `/j` and Enter opens the empty box. `/j bloom` opens it with "bloom" typed.
- Nothing runs from the chat line itself: you see the results, and Enter picks
  one.
- Outside a text field, the `/` key already opens the chat bar with a "/" in it
  (`ui/chat.rs:530`). So the box is three presses away: `/`, `j`, Enter.
- Nobody nearby sees you typing: a line that starts with "/" shows no typing
  (`ui/chat/typing.rs:179`).
- Capitals do not matter, and only the whole word counts: "/joy" is not `/j`.
- Both words can be changed or turned off in Preferences, beside the other chat
  commands.

**Clashes**

| With | Clash? |
|---|---|
| The viewer's own commands | None uses `/j` or `/jump`. Those with a slash are `/media`, `/music`, `/touch`, `/siton`, `/standup` and `/zoffset…`; `/me`, `/whisper`, `/shout` and `/5 text` are separate. The pending upstream sync (#146) adds none |
| **Your active gestures** | **Yes, the one real clash.** Chat completes gesture names as you type: with an active gesture `/joy`, typing `/j` and Enter plays `/joy` (`ui/chat/completion.rs`, held by a test). Fix: never complete the exact words `/j` and `/jump`; `/jo` still completes to `/joy` |
| A gesture named exactly `/j` or `/jump` | Possible: gestures use names of this kind, and "/jump" is a natural one. The gesture should win, and Preferences should say so |
| HUDs and objects | Not likely, not excluded. Most listen on a numbered channel (`/1 menu`), which is not touched. One that listens for "/jump" in open chat would no longer hear it from you. A web search found none (**Web**) |
| Meaning | "/jump" can be read as "make my avatar jump". `/j` has no such problem |

**Two traps to close**

- **Private messages.** Chat commands work in nearby chat only. In an IM or a
  group, `/j Jane` would be *sent* to that person or group. Catch it there too,
  as `/sysinfo` is caught today in one-to-one IMs.
- **Only what you type.** Catch the line where typed lines arrive (`app.rs:18676`
  for nearby chat, the IM loop just below it), not in `chat_command`. Gestures
  and the session host also pass through that function, or the one before it, and
  none of them should open a window. A `/j` typed for a character in the
  background must be refused, not said aloud.

**Size:** S, on top of step 1.

### A default key

Checked against the viewer's key table (`keybinds.rs`), the build tools, the
script editor and the wiki's
[list of shortcuts](https://wiki.secondlife.com/wiki/All_keyboard_shortcut_keys).

| Key | Free? |
|---|---|
| **Ctrl+J** (Cmd+J on a Mac) | **Yes, the best one**: J for jump. Only our own *Go to folder…* uses it, while an Inventory window is in front (`ui/inventory/folder_jump.rs:227`). Keep that: in Inventory it jumps to a folder, elsewhere it opens the box (the Inventory window must then keep the key from the viewer's own shortcuts) |
| Ctrl+Shift+P | Free on Windows and Linux. On a Mac, Inventory's preview uses it |
| Ctrl+Alt+J | Free, but three keys |
| Ctrl+K, Ctrl+Space, Ctrl+E | Not free: IK Edit and script comments; Texture library; *Deselect* in the Second Life viewer |

A gesture or a shortcut the user has put on Ctrl+J would lose it. The box should
take the key only when it is unused in that user's own settings.

**Recommendation:** both. `/j` and `/jump` need no key and are easy to remember;
Ctrl+J is faster and works while you type. If only one, start with the chat
commands: they keep the rule that our features take no key.

## 3. Action board

*First called "Gesture boards that do more than gestures"; renamed by the human.*

**Helps:** club hosts and DJs, shop staff, roleplayers, and anyone who types
commands such as `/1 menu` to HUDs and furniture.

**Why it matters.** The gesture board is one of our best features, but a tile plays only
a gesture or a sound (`folderstorm/gesture_boards/mod.rs:97`). For one line of
text, people must first create a gesture in Inventory, which is slow and hard to
edit.

**The idea.** New kinds of tile:

- **Text**: say, shout, whisper, or a chat channel, with an optional `{name}`
  for the person selected;
- **Landmark**: teleport, with the usual confirmation;
- **Outfit**: wear or add;
- **Workspace** and **menu command** (the list of idea 2).

**Size:** M; text tiles alone are S. **Files:**
`folderstorm/gesture_boards/{mod,store,window,dialogs}.rs` and
`app/folderstorm_gesture_boards.rs`. Almost nothing in upstream files.

**The name.** The menu entry, window, button and Help text say *Action board*
(English, French and Japanese). The button's id `gesture_board`
(`folderstorm/gesture_boards/mod.rs:36`) and the saved file stay as they are, so
that toolbars and boards already set up keep working.

**Care:** one click sends one thing; no loops or timers. Text goes through the
normal sending path, so RLVa chat rules apply. Old boards must still load, and
the setup backup must keep the new tiles.

## 4. One place to move in from another viewer

**Helps:** the main audience of this viewer. Nearly every experienced resident
comes from another viewer.

**Why it matters.** Many importers exist, but in several places:

| What | Where |
|---|---|
| Chat logs | Preferences › Chat (`ui/options/pages/chat.rs`) |
| Teleport history, block lists, media filter, contact sets | Preferences › System (`ui/options/pages/system.rs`, `world/legacy_lists.rs`) |
| Auto-replace lists and dictionaries | Preferences, spelling page (`ui/options/pages/spelling.rs`) |
| Wearable favourites, poses, Places history | Their own windows |

Ordinary settings, keys and toolbars cannot be brought over. This is
`FEATURES.md` row 0.5, still to do.

**The idea.** "Moving from another viewer…" finds the old viewer's folder
(`legacy_profile.rs` does this already), lists what it can bring with a tick box
for each, and runs the existing importers.

- **Step 1 (S):** the window, using today's importers only.
- **Step 2 (M):** the 50 to 100 settings people notice most: draw distance,
  camera, chat look, sounds. `docs/legacy-settings.csv` maps the old names,
  but about two thirds of its rows are still marked `unreviewed`, so the list
  needs a person's review.

**Files:** new `folderstorm/move_in/`; one hook in the Help or main menu.

**Care:** make a safety backup first (`folderstorm/backup/`). Never read saved
passwords. Show what was skipped, and why.

## 5. Event reminders and times you can read

**Helps:** everyone who goes to events, most of all outside US Pacific time.

**Why it matters.** Both event pages show a **Remind me** button that is always
greyed (`ui/search/details.rs:660`, `ui/search/aurora_details.rs:495`; **Seen**
in the default look). Event times are shown in Second Life time only (**Seen**),
and people write that time in notices and chat, so many convert it by hand;
residents have asked for [a time
converter](https://community.secondlife.com/forums/topic/438155-time-converter/)
and for [local time in
notices](https://community.secondlife.com/forums/topic/430109-why-are-notifications-gmt-but-everything-else-is-pst/)
(**Web**).

**The idea.**

- **Step 1 (S):** make *Remind me* work. The start time and place are already
  known (`crates/aurora-net/src/search.rs`, `EventInfo`). Save it for the
  account, warn 10 minutes before with *Teleport* and *Dismiss*, and list the
  reminders in one small window.
- **Step 2 (M):** hover "7pm SLT" in a notice or chat to see your local time,
  with *Remind me* in the menu.

**Files:** new `folderstorm/reminders/`; one-line hooks in the two search files
and, for step 2, in the chat and notice text.

**Care:** daylight saving time (`world/profiles.rs` already handles it for
dates). If the viewer was closed at the time, say so at the next login. With the
session host, a hibernating character's reminders must still ring.

## 6. A guard for no-copy items

**Helps:** decorators, breeders, gacha and furniture owners, people on rented
land.

**Why it matters.** Rezzing a no-copy item takes it out of Inventory
(`app/inventory_drag.rs:156`, `:211-218`). The viewer gives no warning and keeps
no note of it. If the land returns objects after some minutes, the item goes to
Lost and Found. If you forget where you left it, the viewer has no record. The
wiki has whole pages on [inventory
loss](https://wiki.secondlife.com/wiki/Inventory_loss) and [finding lost
objects](https://wiki.secondlife.com/wiki/Finding_lost_objects) (**Web**).

**The idea.**

1. **Warn** when the item is no-copy *and* the land returns objects
   (`other_clean_time` in `crates/aurora-net/src/types.rs:205`): "Your only copy.
   This land returns objects after 10 minutes."
2. **Remember**: a "Left in-world" list with the item, region, position and
   date. It offers *Teleport* and *Show on map*, and marks an item as back when
   it reappears in Inventory.

**Size:** M (the warning alone is S). **Files:** new
`folderstorm/left_in_world/`; hooks at the end of `prepare` in
`app/inventory_drag.rs` and where new inventory items arrive.

**Care:** the match on return is by name and creator, so it can be wrong: let
the user tick items off by hand. The list stays on this PC and never shows an
asset id. It knows only what was rezzed from this viewer; say so in the window.

## 7. Finish or hide the greyed controls

**Helps:** everyone. A menu full of rows that never work makes the whole viewer
look unfinished.

**What there is.** 45 places in the code draw a control that is always greyed
("Not available in Aurora yet" or "Coming soon"). Best ones to finish first,
because the action already works elsewhere in the viewer:

| Greyed today | Where | Already works in |
|---|---|---|
| Rename, Delete, Move to landmarks in a favourite's menu | `ui/bars/favorites.rs:193-201` | The Places window |
| Add to contact set, Look toward avatar in the mini-map menu | `ui/minimap.rs:1930`, `:1934` | The avatar menus (`ui/context.rs:1418`, `ui/context/entries.rs:801`) |
| Place profile in the mini-map menu | `ui/minimap.rs:2133` | The Places window, group land |
| New clothing and body parts in the Outfit Gallery | `ui/appearance/gallery.rs:408-436` | The Inventory menu |
| Add friend in the chat header, without the workspace chat style | `ui/chat/header.rs:430` | The workspace chat style |
| Follow in a friend's menu | `ui/contacts.rs:1310` | The avatar menu (`ui/context.rs:1242`), when the friend is in the region |

New work, worth doing: change the profile picture (`ui/profile.rs:1583`,
`ui/profile/aurora.rs:955`), and create or edit a classified ad
(`ui/profile.rs:2550`, `:2698`). The ad matters to merchants, and it spends L$,
so it needs a clear confirmation.

Better hidden until they work: *Share* (six menus), *Pay* for several people
(`ui/context/multi.rs:105`), and the Flickr, Primfeed, Phototools camera and
Discord buttons (`ui/toolbar/catalogue.rs:167-191`).

**Size:** S per row or group of rows. **Files:** those above, all upstream's.

**Care:** all of this is Aurora's code. Send small pull requests upstream; our
own patches would conflict at the next merge.

## 8. Versions of scripts and notecards

**Helps:** scripters, and anyone who lets the local assistant edit scripts.

**Why it matters.** Saving a script overwrites it, and the only way back is
*Revert to last saved*. The copies the viewer keeps are for unsaved work after a
crash (`ui/scripts/backup.rs`, `ui/scripts/recovery.rs`). The local assistant
can now write scripts, so an easy way back matters more.

**The idea.** Each successful save keeps a local copy: the last 50 for each
script, with the date and who saved it (you or the assistant). A *Versions* list
in the editor shows a comparison and *Bring this back*, which fills the editor
without saving. The same for notecards.

**Size:** M. **Files:** new `folderstorm/versions/`; hooks in `script_saved`
(`app/scripts.rs:987`), the script window, and `ui/inventory/document.rs`.

**Care:** keep the copies in the account's folder, sealed like the recovery
copies. Only for items the user may modify. Set a total size limit, and give a
button that clears everything.

## 9. Look history and a fitting room

**Helps:** shoppers, fashion lovers, bloggers.

**Why it matters.** *Restore previous look* keeps one look, for this login only
(`ui/appearance/previous_look.rs`). Trying demos is something shoppers do all
the time, and it leaves a trail of DEMO items and half-changed outfits. I found
nothing for this in the code.

**The idea.**

- **Step 1 (S): history.** Keep the last 10 looks across logins, with the date,
  in the Appearance window. *Wear again* and *Save as outfit*.
- **Step 2 (M): fitting room.** *Start trying on* remembers the look. Try things
  on, take a photo of each, compare them side by side. *Finish* offers: keep
  this, go back, move the demos you tried to the Trash.

**Files:** `ui/appearance/previous_look.rs` (ours), new `folderstorm/fitting/`;
the hook that exists in `app/inventory.rs:1302`.

**Care:** links to items deleted since must be shown as missing. Never trash
anything without a list the user confirms. Respect RLVa locks, as the current
code does. A shopping list of "demo tried, buy it here" would be a good later
step.

## 10. "Tell me when there is room"

**Helps:** people who go to sales, fairs and popular clubs.

**Why it matters.** When a region is full, the teleport fails with the reason
and nothing more (`world/teleport_failure.rs`). Residents buy HUDs that keep
trying for them, for example [TP
Hammer](https://marketplace.secondlife.com/s/TP-Hammer/26602259) and
[AutoTeleport](https://marketplace.secondlife.com/p/AutoTeleport-Teleport-into-Full-Event-Regions/13955721)
(**Web**).

**The idea.** After such a failure, offer *Tell me when there is room*. The
viewer watches the number of avatars on the world map, as the region tracker
already does (`world/region_tracker.rs`, `want_agents` in
`world/worldmap.rs:974`). When the number drops, it plays a sound and shows
*Teleport now*. It asks politely, and never hammers the region.

**Size:** M. **Files:** new `folderstorm/region_wait/`; one hook where a
teleport failure is read (`world/mod.rs:4511`).

**Care:** the map gives the crowd, not the limit, so compare with the number at
the time of the refusal. That number lags, and a place can be taken before you
click. **Needs a grid check:** the exact text the simulator sends for a full
region is not in the code, only the way unknown reasons are shown. An automatic
retry should stay out of the first version; check the grid's rules before
considering one.

## 11. Search every conversation

**Helps:** everyone ("who told me about that shop?"), and merchants who look for
an old order.

**Why it matters.** The conversation list and log filter by *name* only
(`ui/chat/sidebar.rs:366`, `ui/conversation_log.rs`). Text search works inside
one conversation at a time (`world/chat_log/transcript.rs:203`). A related
request on the feedback site is [Who messaged me yesterday
again?](https://feedback.secondlife.com/feature-requests/p/who-messaged-me-yesterday-again)
(**Web**).

**The idea.** *Search all conversations*: words, person, dates, and private /
group / nearby. Results show the line with the lines around it; a click opens
that conversation there.

**Size:** M. **Files:** new `folderstorm/chat_search/`, reading the files with
the existing `world/chat_log.rs` code; one button in the conversation log. Start
without an index: read the files in the background and show results as they
come. Add an index only if that is too slow with years of logs.

**Care:** this is private text. Search only the account in use, keep everything
on this PC, and never offer it to the local assistant, which must not show chat.

## 12. One search over all my characters' inventories

**Helps:** people with alts, a group this viewer already courts with its session
host.

**Why it matters.** "Which of my avatars has that skybox?" means logging in to
each one. A few web searches found no viewer that answers it (**Web**). It fits
what we already have: every character's Inventory is kept in a local file
(`world/mod.rs:2231`), sealed with one key for all profiles (`cache_key.rs`,
`folderstorm_characters/profile.rs`), and readable without being logged in
(`world/inventory.rs:1227`).

**The idea.** In the Inventory window, a scope *All my characters*. Results are
grouped by character, with the date of each copy. Read only. A later step could
hand an item over with one click when both characters are online.

**Size:** M. **Files:** new `folderstorm/all_inventories/`; the account list of
`login_accounts.rs`; one hook in the Inventory window.

**Care:** show names, folders and permissions, never asset ids. A copy is as old
as the last login, so show its date. Off until the user turns it on: a PC can be
shared. Give a way to leave a character out.

## 13. L$ ledger and customer card

**Helps:** merchants, landlords, performers, club owners.

**Why it matters.** The money tracker forgets everything when it closes, unless
a setting that is off by default is on, and it never outlives the session
(`app/money_tracker.rs:22`, `settings.rs:1153`). The website keeps a limited
history, longer for Premium members (**Web**). Sellers then answer "I paid and
got nothing" with no record at hand.

**The idea.** With the user's consent, keep each payment in a local file: search
it, total it by day, person or item, and export it as CSV. Beside a private
conversation, a small card shows past payments from this person and your private
note on them (today the note is only in their profile).

**Size:** M. **Files:** new `folderstorm/ledger/`, fed where
`app/money_tracker.rs:31` records a payment; one hook in the chat header.

**Care:** off by default, on this PC only, with a "delete older than" choice.
The viewer sees only what happens while it is logged in, so the ledger is not
accounting: say so in the window.

## 14. Place rules

**Helps:** clubbers (fewer avatars drawn), builders, photographers, roleplayers.

**Why it matters.** People change the same settings each time they arrive
somewhere: graphics lower in a club, higher at home, the roleplay HUD in one
region. A workspace already carries the layout, a graphics profile, the camera
and HUDs (`folderstorm/workspaces/context.rs`), but nothing applies one by
place.

**The idea.** "When I arrive in *this region* / *this parcel* → use *this
workspace*", created with one click on the spot. A short message says what
changed, with *Undo* and *Not here again*. Leaving restores what was there
before.

**Size:** M. **Files:** new `folderstorm/place_rules/`, calling
`apply_workspace` (`folderstorm/workspaces/apply.rs:686`); one hook on
`MainRegionChanged` (`world/mod.rs:3797`).

**Care:** wait until the arrival is finished. Crossing a border back and forth
must not flicker. Do nothing while the user has an unsaved layout preview open.
RLVa locks still decide about HUDs.

## 15. "What have I allowed?"

**Helps:** everyone who has ever clicked *Yes* too fast.

**Why it matters.** Letting an object take L$ leaves one line in nearby chat
(`world/mod.rs:6735-6765`), then nothing. Residents ask how to [take such a
permission
back](https://community.secondlife.com/forums/topic/448216-can-you-revoke-debit-permissions/)
(**Web**).

**The idea.** A list of what you granted: object, owner, permission, place,
date. Money permissions come first, in red. Each row says how to end it: *Find
it*, *Reset its scripts* or *Return it* if it is yours, and the existing *Stop
and revoke* for animations.

**Size:** M. **Files:** new `folderstorm/granted/`; one hook where the answer is
handled (`world/mod.rs:6735`).

**Care:** be honest about the limits. The simulator lets a viewer revoke only
animation permissions (`app/reset_skeleton.rs:36`). A money permission ends only
when the script is reset or removed. The list knows only what was granted from
this viewer. It must never promise that you are safe.

## 16. Smaller and later ideas

| Idea | Helps, and why | Size | Touches |
|---|---|---|---|
| **Privacy switch.** One button hides the balance, name tags, message previews and HUDs, then puts them back | Streamers, photographers. The settings exist one by one (`show_balance`, `show_name_tags`, `show_huds`) | S | New `folderstorm/privacy/`, `settings.rs` read only |
| **Photo credits.** *Add credits* fills the caption with what you wear, its creators and the place | Bloggers. *Copy outfit list* already builds the text (`ui/appearance/gallery.rs`) | S | `ui/photo_reel.rs`, `ui/snapshot.rs`; best sent upstream |
| **Inventory tidy-up.** One report: old demos, duplicates, empty folders, landmarks to places that are gone; act through the bulk review | Long-time residents with very large inventories | M | New `folderstorm/tidy/`, reusing `folderstorm/bulk_plan.rs` |
| **Ready to sell?** Check a package before listing it: wrong next-owner permissions, forgotten full-permission scripts, missing notecard, no landmark | Merchants. The parts exist separately (`build/deep_perms.rs`, `world/marketplace/validate.rs`) | M | New `folderstorm/package_check/`, a hook in the build tools |
| **While you were away.** One summary at login or on return: messages, notices, payments, offers, regions restarted | Everyone with groups. The history is already kept (`world/notification_history.rs`) | M | New `folderstorm/digest/`, `ui/notification_center.rs` |
| **Tuck one HUD away.** Today the choice is all HUDs or none; fold a single HUD into a small tab at the edge | Everyone with body and AO HUDs | M | `ui/context/entries.rs` menu, HUD drawing; upstream |
| **Completion in the script editor.** Suggest functions, constants and the script's own names while typing. The word list (`world/lsl_syntax.rs`) and a suggestion list (`ui/chat/suggest.rs`) exist | Scripters who do not use an outside editor | M | `ui/scripts/`; upstream |
| **What changed on my land.** Compare objects, bans and settings with the last visit | Estate managers, landlords | M | New `folderstorm/land_diff/`, the land pages' data |
| **Screen reader.** There is none today: egui's support (AccessKit) is not connected, and most custom controls carry no label | Blind residents, some of whom use [text viewers](https://applevis.com/forum/macos-mac-apps/text-based-viewer-opens-virtual-worlds-blind) instead (**Web**). Few people, very high value to each | M for menus, chat and Inventory; L for all | `ui/widgets/`, window start-up; upstream, which plans it for later |
| **Chat translation on this PC.** No text leaves the computer; one download per language pair | International communities | L | New crate; upstream lists it "to explore" |

---

## What sets Folderstorm2 apart

A viewer with several characters, saved workspaces and a local assistant can do
things that others cannot copy quickly:

- **All your characters as one resident**: 12, with the session host.
- **The viewer adapts to the place**: 14, on top of workspaces.
- **Nothing gets lost**: 6 (items), 8 (scripts), 9 (looks), 11 (words), 13 (L$).
- **No paid HUD needed**: 3 (command buttons), 10 (full regions).

"Nothing gets lost" would also make a good message for the website.

## Already there: do not build again

Checked while looking for ideas:

- undo for Inventory moves, renames and creations (`world/inventory/undo.rs`),
  smart searches, *Similar items*, cleaning of broken links. **`FEATURES.md`
  row 2.5 is therefore partly covered already**: look at it again before
  starting it;
- *Copy and wear* for boxes, *Copy outfit list* with creators;
- a notification centre with a searchable 30-day history;
- region restart alerts, a region tracker, an animation explorer with *Stop and
  revoke*;
- live link with Blender and Maya, an outside script editor, an area search, an
  AO, photo tools, private notes on profiles.

## Overlaps with other work

- **New user mode** (branch `claude/kind-fermi-i29g5p`,
  `folderstorm/plans/new-user-mode.md`): it owns the simple view, the guided
  path and the first-login offers. Ideas 1, 2 and 4 are for the full viewer, but
  1 and 2 must follow the Simple view's filter.
- **Preferences** (`folderstorm/plans/preferences-review.md`): nothing repeated
  here.
- **Other reviews of today** (network, rendering, memory): no overlap.

## Decisions

**Taken by the human (2026-12-25)**

- Ideas 1, 2, 3, 5 and 6 are in `FEATURES.md`, as rows 6.5, 6.6, 3.6, 6.7 and
  2.15. Priority P2 is a first guess.
- Idea 3 is called *Action board*.

**Still open**

1. How the jump box (2) opens: `/j` and `/jump`, Ctrl+J, or both? I recommend
   both (see [idea 2](#2-a-jump-box-for-everything)).
2. For the greyed controls (7): pull requests to Aurora, or a hook of ours that
   hides them until they work?
3. Which data may stay on the PC by default: rezzed items (6), script versions
   (8), payments (13), granted permissions (15)? I suggest on for 6, 8 and 15,
   and off for 13 and for the search over all characters (12).

## Before building

A quick check with five to ten real residents would test the ranking. Ask what
they last looked for and could not find, and what they pay a HUD to do. Two
points need the grid: the "region full" text (10), and how an item comes back
after auto-return (6).
