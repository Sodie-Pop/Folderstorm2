# New user mode: plan

Plan for a **new** feature, asked by the human; not in Folderstorm (C++) and
not yet a row of [FEATURES.md](../FEATURES.md) (a proposed row is in
section 12). Planning only: nothing here is implemented, built or run.
Written 2026-12-24 from Folderstorm2 `main` (`dac447af`).

Paths are relative to `crates/aurora-viewer/src/` unless they start with
another folder. Line numbers are those of `dac447af` and will drift. Section 13
says what was read in the code and what is judgement.

---

## 1. In short

- **Two parts that work separately.** *Simple view* shows fewer controls.
  *First steps* is a small card that teaches ten basics, one at a time. A
  resident can finish the guide and stay in the simple view, or follow the
  guide in the full viewer.
- **Hidden, never removed.** The simple view only filters what is drawn. Every
  shortcut, link and search still reaches everything, so nobody is stuck when
  a friend says "open World › Region".
- **Offered once, never imposed.** An account's very first login shows one
  card: *Start simple* or *Full viewer*. Existing residents see nothing new,
  and can start either part from the Help menu.
- **One button to leave.** *Full viewer* is always on the top bar, at the end
  of the menu and in Preferences. It puts back exactly the bars the account
  had. *Simple view* in the Help menu goes the other way.
- **About 39 bar controls become 18, 27 Preferences pages become 8**, and the
  Build and Advanced menus go away until asked for.
- **Cheap to merge.** Aurora already has whole-interface presets, a menu built
  from a list, right-click menus built as data, an interface saved per
  account, a first-login flag, an Avatar Welcome Pack and a Destination Guide.
  New code goes in `folderstorm/new_user/`; upstream files get about 25 marked
  hook lines (section 8.3).
- **Five small PRs** (section 9). The first one, the simple view with its
  switch, is useful alone. The offer at first login comes last, so nobody is
  offered something unfinished.

Five decisions are needed from you before work starts: section 11.

## 2. What a brand new resident needs in the first hour

The order below is the order in which not knowing it hurts.

| Minutes | They need to | What gets in the way today |
|---|---|---|
| 0–5 | Understand what is on screen and walk | The first launch opens the radar, the mini-map and Conversations over the world (`Panels::from_settings`, `ui/mod.rs`), under a top bar of 16 controls and a bottom bar of 23 |
| 0–5 | Look around | Dragging with the right button turns the camera, and a right click without dragging opens a menu: easy once told, hard to guess. The only teaching in the viewer is five lines of plain text at the end of the Help menu (`main_menus`, `ui/bars.rs`) |
| 5–10 | Say something and see the answer | Enter starts nearby chat. Typing without it works the avatar instead: on a QWERTY keyboard M is mouselook, F flies, E jumps (`keybinds.rs`, `us_places`) |
| 10–15 | Sit, touch a door, press a button, and stand up again | A right click on an object lists building, scripts, materials and pathfinding beside Touch and Sit (`object_menu`, `ui/context/entries.rs`) |
| 15–25 | Look like themselves | The Avatar Welcome Pack does this well, but it is the tenth or so row of the Me menu |
| 25–40 | Go somewhere with people | The Destination Guide is one row among about forty in World, and is not on the default bars |
| 25–40 | Find the way back | Landmarks, Home, Places and Teleport history are four different ideas. *Set home here* is refused on most land, so it is the wrong one to teach |
| 40–50 | Meet someone: profile, message, friend | Three windows (People, Conversations, profile) with many tabs |
| 40–60 | Find what they were given, and wear it | "It went to your inventory" means nothing yet; boxes need unpacking |
| any time | Make someone stop | Block and Report exist, but nobody has shown where |
| any time | Know why a club is silent | Parcel music and media do not start by themselves (`music_autoplay` and `media_autoplay` are off in `settings.rs`), and nothing says so |

What they do **not** need in that hour: building, scripts, animation
overriders, region and estate tools, graphics tuning, performance windows,
director and photo tools, import tools, layouts, RLVa, debug settings, more
than one toolbar arrangement.

## 3. Principles

1. **Filter the drawing, not the features.** No handler is removed or changed.
   Permission checks and RLVa rules run in the same handlers as today, so the
   simple view can never show or allow more than the full one.
2. **Lists of what to keep, not of what to hide.** A new upstream menu row or
   page stays hidden in the simple view until we choose it. Upstream merges
   cannot clutter it.
3. **Safety is always visible**: Stand up, Detach, Block, Report abuse, Go
   home, Help, Preferences, Log out, Quit. A test holds this list.
4. **No setting changes behind the user's back.** The simple view saves its
   own state and leaves the account's preferences alone.
5. **The guide points, it does not trap.** No dimmed screen, no blocked click,
   no step that must be done to continue.
6. **No label that talks down.** The interface says *Simple view* and *First
   steps*, never "beginner" or "newbie".

## 4. What to hide or simplify

### 4.1 Bars

Today's default is `assets/toolbar/aurora.json`: 16 controls on top, 23 at the
bottom (separators not counted).

| | Keep in the simple view | Hidden |
|---|---|---|
| **Top** (8) | `aurora_menu`, `first_steps` (new), `bar_navigation`, `bar_balance`, `bar_music`, `bar_volume`, `bar_notifications`, `full_viewer` (new) | `report_bug`, `drawer:interfaces`, `preferences` (still in the menu), `drawer:import_bar`, `bar_status`, `bar_clock`, `bar_ping`, `bar_fps`, `bar_network`, `bar_media` |
| **Bottom** (10) | `bar_chat`, `bar_conversations`, `speak`, `people`, `destinations` (added), `worldmap`, `inventory`, `appearance`, `view`, `snapshot` | `gestures`, `move`, `mouselook`, `vr_view`, `director`, `search`, `places`, `minimap`, `sit`, `ao`, `movelock`, `build_edit`, `build_create`, `build_land` |

- Buttons show **icon and name**, not the icon alone.
- `sit` can go because the floating *Stand* button (`ui/stand_fly.rs`) already
  appears by itself whenever the avatar sits.
- `destinations` replaces `search` and `places`: a new resident does not yet
  know a name to search for.
- `move` (on-screen arrows) is offered by step 1 of the guide to anyone who
  wants it.

This is one bundled interface file in the format of `ui/toolbar/profile.rs`,
kept in our own folder rather than added to `presets.rs`, whose tests require
every built-in preset to carry the Interfaces drawer.

### 4.2 Main menu

The menu is drawn from a list of rows with stable ids such as
`menu:common-world/toolbar-command-destinations` (`ui/toolbar/commands.rs`).
The simple view draws only the ids it knows.

| Menu | Keep | Hide |
|---|---|---|
| Top level | – | Customize interface |
| **Me** | Appearance, Profile, Avatar Welcome Pack, Go home, Sit / Stand up, Fly, Buy L$, Preferences, Log out, Quit | Picks, marketplace listings, favorite wearables, money tracker, pose stand, experiences, fly override, movement lock and its options, quick jump, face nearest, alignment, movement enhancer, swimming, water walk, AO, double-click ground, avatar health, hide interface |
| **Communicate** | Conversations, Friends, Nearby people, Groups, Block list, Voice | Omnifilter, gestures, conversation log, contact sets, group titles, chat bar options, online status |
| **World** | Destinations, World map, Mini-map, Places, Search, Marketplace, Create landmark here, Photo, Camera controls, Movement controls, Reset camera | About thirty rows: resync, HUDs, portals, region and estate, land, area search, region tracker, layouts, gesture boards, ban lines, hover tips, environment, explorers, blacklist, render settings, VR, 360°, photo tools, director, second camera… |
| **Build** | – | The whole menu |
| **Contents** | Inventory | Dual panel, texture library, market data, script library, gestures, web browser |
| **Advanced** | – | The whole menu |
| **Help** | First steps, Wiki and knowledge base, Grid status, Report abuse, Report a bug, Check for updates, About, the five key hints | Log folder, bumps, server release notes |
| Last row | **Full viewer…** | – |

**The menu's search box finds hidden rows too.** `menu::searchable` draws the
same rows through a filter, so our filter steps aside while a search is typed.

### 4.3 Right-click menus

`entries::world_menu` returns the rows as data, and `action_key`
(`ui/context/customize.rs`) gives each action a name that does not depend on
the language. The simple view keeps the rows below and moves **all the others
into one *More* submenu**, so nothing is lost and both the list and the pie
work unchanged.

| Clicked on | Keep |
|---|---|
| Object | Touch, Sit, Stand up, Buy, Pay, Open, Take, Object profile, Zoom, Block, Report abuse |
| Worn object or HUD | Touch, Detach, Stand up |
| Own avatar | Sit, Stand up, Fly, Appearance, Remove (clothing and attachments), Reset camera |
| Someone else | Profile, Send message, Become friends, Voice call, Offer teleport, Zoom, Pay, Block, Report abuse |
| Ground | Sit here, About land, Zoom |

The menus on names (chat, radar, friends list: `avatar_list_menu`,
`avatar_name_menu`, `chat_sender_menu`) are separate and already social. They
stay as they are at first; look again after people have tried it.

### 4.4 Windows

`Panels` (`ui/mod.rs`) holds 64 flags, most of them one window each. We change
which ones open by themselves, not the windows.

| Window | In the simple view |
|---|---|
| People (radar), mini-map | Closed at start; one click away |
| Conversations | Closed at start; nearby chat still shows over the world, and a private message still announces itself as today |
| Inventory, People, Appearance | Unchanged inside. Simplifying them means deep changes in upstream files: not in this plan (section 10) |
| Everything reached only from a hidden menu | Never opens by itself |

### 4.5 Preferences

The side list of `ui/options.rs` (`sidebar`, line 2458) goes through
`Page::ALL`.

- **Keep 8 of 27**: Aurora (overview), Graphics, Chat, Sound, Privacy,
  Appearance, Accessibility, Controls.
- **Then one row: *Show all settings***, which lists every page until
  Preferences is closed. It does not leave the simple view.
- Search still covers every setting, as today. A link to a hidden page opens
  it.

### 4.6 Settings

Values worth looking at for a new resident:

| Setting | Default today | Proposal |
|---|---|---|
| Ask before paying (`confirm_payments`, `payment_confirm_threshold`) | Above L$ 200 | In the simple view, ask **every time**, without changing the setting (one line in `app/pay.rs`). Decision 4 |
| Letter keys move the avatar (`letter_keys_move`) | On | Keep, and teach Enter. Decision 3 |
| Hover tips (`hover_tips.enabled`) | Off | Keep off; revisit after people have tried it |
| Ask before teleporting (`confirm_teleports`) | On | Keep |
| Music and media autoplay | Off | Keep; the guide says to press play |
| Double click on the ground | Nothing | Keep |
| RLVa | Off | Keep; its page is hidden |

### 4.7 First-run messages

A first launch must not answer the login with a pile of windows. While the
offer or step 1 is on screen, our own notices wait. That is the same need as
FEATURES row 6.2 ("notices shown one at a time"): build the small queue here
and let 6.2 use it.

## 5. The guided path

### 5.1 What it looks like

```
┌ ≡  First steps 3/10 │ ◂ ▸ ⌂  Welcome Hub │ L$ 0 │ ♪ ▸ │ 🔊 │ 🔔 │ Full viewer ┐
│                                                                              │
│                                  (the world)                                 │
│                                                     ┌──────────────────────┐ │
│                                                     │ Say hello        – × │ │
│                                                     │ Press [Enter], type  │ │
│                                                     │ something, and press │ │
│                                                     │ [Enter] again.       │ │
│    ╭┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄╮                            │ People within 20 m   │ │
│    ┊  highlighted       ┊◂┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄│ can read it.         │ │
│    ╰┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄╯                            │ ●●○○○○○○○○           │ │
│                                                     │ Back  Skip   I'm lost│ │
├ Say something… │ Chats │ Speak │ People │ Places │ Map │ Inventory │ Avatar… ┤
└──────────────────────────────────────────────────────────────────────────────┘
```

- **The card** is an ordinary small window (`widgets::Floater`): it moves,
  minimizes to the top bar's *First steps 3/10* button and remembers its place.
- **The highlight** is an outline drawn around the real button, with a line to
  the card. It is painted only, so clicks go through it.
- **Keys are read from the live bindings** (`keybinds.rs`), so an AZERTY
  keyboard or a rebound key shows the right letter.
- **A step completes by itself** when the viewer sees it done: a tick, one
  second, next step. *Skip* and *Back* always work. Closing the card pauses
  the guide; the button resumes it.
- **"I'm lost"** is on every card: stand up, reset the camera, go home, turn
  the sound off, *someone is bothering me* (block, report).

### 5.2 The steps

| # | Step | The card says (draft) | Highlights | Done when | Target |
|---|---|---|---|---|---|
| 1 | **Walk** | Hold [↑] or [W] to walk, [←] [→] to turn. *Use on-screen arrows* | – | The avatar moved 5 m on foot | 1 min |
| 2 | **Look around** | Hold the right mouse button and drag to turn, scroll to zoom. [Esc] puts the camera back | `view` | The camera turned, then was reset | 2 min |
| 3 | **Say hello** | [Enter], type, [Enter]. People within 20 m can read it | `bar_chat` | One nearby line was sent | 2 min |
| 4 | **Use something** | Right-click a chair, *Sit*. Then press *Stand* | Stand button | Sat, then stood | 4 min |
| 5 | **Your look** | Pick a ready-made avatar; you can change it any time | `appearance`, Avatar Welcome Pack | An outfit was put on | 8 min |
| 6 | **Go somewhere** | Choose a place and press *Teleport* | `destinations` | A teleport arrived | 6 min |
| 7 | **Find it again** | Save this place as a landmark. Me › *Go home* always works if you are lost | star in `bar_navigation` | A landmark was made | 2 min |
| 8 | **Meet people** | Open *People*, look at a profile. Send a message if you like | `people` | A profile was opened | 6 min |
| 9 | **Your things** | What you get or buy lands here. Wear something from it | `inventory` | Inventory opened, and an item worn | 6 min |
| 10 | **Stay safe** | Right-click someone to block or report. Never give your password. Check before you pay | – | *Got it* | 2 min |

That is about 40 minutes of the hour, at the person's own pace.

- **Step 8 never requires contact.** Sending a message or a friend offer also
  completes it, but opening a profile is enough.
- **Step 2 comes before step 4 on purpose**: the right button turns the camera
  when dragged and opens a menu when clicked. Learning the drag first avoids
  a surprise menu.
- **Two short tips appear when they are useful**, outside the ten: *music here
  starts when you press ▸* (first parcel with a music address) and *you
  received something* (first item received).
- **No Welcome Pack or Destination Guide on this grid** (OpenSim: `StatusInfo`
  has the flags `avatar_welcome` and `destinations`): step 5 opens Appearance
  instead, step 6 opens the map.
- **Nothing to sit on nearby**: step 4 also accepts sitting on the ground.

### 5.3 The end

A last card: *You know the basics.* Two equal choices, **Keep the simple
view** and **Open the full viewer**, plus three things to try (gestures,
photos, search). The guide can be replayed from Help, whole or step by step.

## 6. Switching to the full viewer, and back

| From | How |
|---|---|
| The offer | *Full viewer* beside *Start simple* |
| Top bar | **Full viewer** button, always there in the simple view |
| Main menu | Last row, **Full viewer…** |
| Right click | *More* shows the hidden rows at once, without switching |
| Preferences | Aurora page: *View: Simple / Full*; *Show all settings* for one visit |
| Last card of the guide | *Open the full viewer* |
| Going back | Help › **Simple view**, or the same choice in Preferences |

What happens on *Full viewer*:

1. The account's own bars come back exactly: buttons, base, selected
   interface and lock. A new account gets the standard Aurora interface.
2. Menus, right clicks and Preferences are whole again at the next frame. No
   restart, no login.
3. A short notice says what happened: *This is the full viewer. Help › Simple
   view goes back.*
4. The guide keeps its place and goes on if it was running.

There is no confirmation window: the switch loses nothing and undoes in one
click.

**If the user loads another interface while in the simple view** (from the
editor or a saved interface), their choice wins: the view becomes *Full* and
the kept bars are dropped. The two can never fight over the bars.

## 7. Who is offered it

Three signals exist:

| Signal | Where | Use |
|---|---|---|
| The account has never logged in | `login-flags` › `ever_logged_in == "N"` in the login reply (`world/mod.rs:3527`, already used for the starter outfit) | **Offer** |
| The account was made in this viewer | `signup_ui.show` returns its details to the login form (`app.rs:19829`) | **Offer** (covers a first login that failed half-way) |
| The account is young | `ui::people::age_days` from the profile's birth date | Not used at first: it needs the profile to arrive, and an alternate account of an old resident is young too |

The offer waits for the world to be visible, shows once per account, and
treats Escape as *not now*: full viewer, no second offer. Everyone else finds
*First steps* and *Simple view* in Help.

The demo never shows the offer outside its own scenario, as `interface_notice`
does.

## 8. How it is built

### 8.1 Our own files

```
src/folderstorm/new_user/
  mod.rs        what the rest of the viewer may call; the active flag in egui's data
  store.rs      the account's file: read, check, write
  simple.json   the simple bars (an interface file, ui/toolbar/profile.rs format)
  view.rs       entering and leaving the simple view: bars, lock, windows
  menu.rs       the main menu's ids to keep
  prefs.rs      the Preferences pages to keep
  steps.rs      the ten steps: text, anchor, finished-when
  guide.rs      progress: start, next, back, skip, pause, replay (no drawing)
  card.rs       the card, "I'm lost", the offer and the last card
  coach.rs      the highlight around a button
  demo.rs, tests.rs
src/app/folderstorm_new_user.rs      the app's side: loads, observes, draws
src/ui/context/folderstorm_simple.rs the right-click filter (a child of ui::context,
                                     so that upstream's private row types stay private)
```

For scale: gesture boards, a comparable feature with its own window, store and
demo, is about 3,400 lines with its tests.

### 8.2 State

One file per account, `account_dir(agent)/new_user.json`, beside
`interface.json`:

| Field | Meaning |
|---|---|
| `version` | Format, 1 |
| `view` | `simple` or `full` |
| `offered` | The offer was answered |
| `guide` | Off, running, paused or finished; the current step; each step done or skipped |
| `kept` | The bars to put back: `profile::Profile`, selected interface, lock |
| `kept_windows` | Radar, mini-map and Conversations as they were |

- Per account, so an experienced resident's other accounts on the same PC are
  untouched.
- Written through `saves::replace` and `atomic_file::write`, as
  `settings/interface_account.rs` does. The demo never writes it.
- **Not** in `Settings`: no upstream struct, no reset list, no Debug Settings
  row to touch.
- It holds step names only: no chat, no place, no person. Nothing is sent
  anywhere.
- File missing or unreadable while the simple bars are in place: go to the full
  viewer with the standard interface, so nobody is stuck in between.

### 8.3 Hooks in upstream files

Each is a line or two marked `// Folderstorm: new user mode`.

| File | Hook | Lines |
|---|---|---|
| `ui/toolbar/commands.rs:266` (`show_children`) | Keep only our ids, unless a search is typed | 1 |
| `ui/menu.rs:1735` (`filtering`) | Visible to our module | 1 word |
| `ui/context.rs:845` | `world_menu(…)` goes through our filter; one `mod` line | 2 |
| `ui/context/customize.rs:269` (`action_key`) | Visible to its parent module | 1 word |
| `ui/options.rs:2458` (`sidebar`) | Skip hidden pages; draw *Show all settings* | 2 |
| `ui/bars.rs` | Help rows (near 2033), the two commands (`run_command`, near 3363), their look (near 4424) | 4 |
| `ui/toolbar/catalogue.rs`, `catalogue_view.rs` | `first_steps`, `full_viewer` | 3 |
| `ui/toolbar/tests.rs:1961, 1966` | The two counts, as for our three existing buttons | 2 |
| `app.rs` | `mod`; after `interface_account_login` (5254); at logout beside `release_interface_account` (4336); in `on_app_event` (4508) and `send_from` (3032); draw beside `folderstorm_gesture_boards` (23236); after sign-up (19829) | 7 |
| `app/pay.rs:35` | Ask every time in the simple view | 1 |

All are in places upstream changes seldom, or where we already have a hook.
**No deep change to upstream code is needed.**

### 8.4 How each step knows it is done

Two one-line observers feed `guide.rs`; it never changes what passes.

| Step | Signal |
|---|---|
| 1, 2 | The avatar's position and the camera, looked at each frame while the step is active |
| 3 | `NetCommand::Chat` on channel 0 in `send_from`: that one was sent, not what it said |
| 4 | `NetEvent::SitResponse`, then standing |
| 5 | An outfit command: the ones `World::note_outfit_command` (`world/mod.rs:3552`) already notes |
| 6 | `NetEvent::TeleportFinished`, or `TeleportLocal` inside the region |
| 7 | `NetCommand::CreateInventoryItem` for a landmark |
| 8 | A profile opened; or `NetCommand::SendIm`; or a friend offer |
| 9 | `panels.inventory`, then an outfit command |
| 10 | The button |

Highlights use what is already recorded: `tool_button_id(command)`
(`ui/bars.rs:3444`) for a bar button, `("main_menu_entry", id)` for a menu
row, and `area_rect` for a window. When the target is not on screen (moved
button, hidden interface, mouselook), the card shows its text alone.

### 8.5 Details that would bite

- **The lock follows the user, not the interface.** `profile::apply` keeps the
  current lock (`keep_interface_choices`). The simple bars are locked, which
  also turns off dragging in the filtered menu, so leaving must put the kept
  lock back itself.
- **`notice::restore` forgets the selected interface**, and
  `toolbar_previous` may already hold the user's *Previous interface*. Keep our
  copy in our own file and write our own restore.
- **Bar migrations add buttons.** `simple.json` must carry the "already done"
  flags (`vr_button_migrated`, `director_button_migrated`,
  `import_bar_filled`, `import_shortcut_given`), as `aurora.json` does, or the
  VR and Director buttons come back.
- **Open windows are remembered per PC, not per account** (`show_people`,
  `show_minimap`, `show_chat` in `settings.json`). Put them back at logout, or
  a newcomer's simple view closes the radar for everyone on that PC.
- **`new_profile` is not usable** as a first-run signal: graphics set-up
  consumes it early (`app/gpu_recovery.rs`), and it is about the PC, not the
  account.
- **Customized right-click menus** keep their arrangement by group icon and
  action name. Check that a *More* group never gets saved into it.
- **Layouts and workspaces** place the bars but do not replace their buttons,
  so they can be used in either view.
- **Words**: about 90 `fs-newuser-*` texts in English, French and Japanese,
  short sentences, no jargon without a gloss.
- **Accessibility**: the highlight is an outline and a line, never colour
  alone; it does not pulse with *Reduce motion* on; the card works from the
  keyboard and follows the text size.

## 9. Order of work

Each PR is its own branch, with tests and a demo scenario, tried by you before
the merge.

| PR | Contents | You can check |
|---|---|---|
| **1. Simple view** | State file, simple bars, main menu filter, *Full viewer* button, Help rows, restore | Switch both ways with your own customized bars; they come back identical |
| **2. The other surfaces** | Right-click *More*, Preferences short list, windows at start, payment question | Right-click an object, yourself, a stranger, the ground |
| **3. The guide** | Card, highlight, steps 1–4, "I'm lost" | Do steps 1–4 on the grid |
| **4. The rest of the path** | Steps 5–10, the two tips, the last card, replay | Do the whole path with a fresh account |
| **5. The offer** | First-login and sign-up detection, the offer, the queue for other notices | Create an account from the login screen and log in |

**Tests that keep it honest**

- Every id, action name and page in our lists exists: an upstream rename fails
  a test at the sync instead of silently hiding a row.
- The safety list of section 3 is reachable in the simple view.
- Enter then leave gives back an identical `ToolbarSettings`, selection and
  lock, for each built-in interface and for a customized one.
- `simple.json` reads with `profile::read` and gains no button from the
  migrations.
- The guide's progress: done, skip, back, pause, replay, events out of order.
- A broken or missing state file leads to the full viewer.

**Demo**: `AURORA_DEMO_NEW_USER=offer|simple|guide|guide:<step>|done|full`,
described in `docs/TESTING.md`. It combines with the existing
`AURORA_DEMO_INVENTORY=new-account`, `AURORA_DEMO_AVATAR_WELCOME` and
`AURORA_DEMO_DESTINATIONS`.

**The test that matters most**: three to five people who have never used
Second Life, one hour each, watched in silence. Note where they stop. Do it
after PR 4 and change the steps before PR 5 turns the offer on.

## 10. Not in this plan

- Simplified insides for Inventory, People, Conversations or Appearance. They
  would mean deep changes in upstream files. If the watched sessions show one
  of them is the real obstacle, plan it alone.
- In-world tutorials, videos, voice-over, chat with a helper or an assistant.
- Usage statistics. Nothing is collected.
- A "medium" view between the two. *More*, search and *Show all settings*
  already cover the middle.

## 11. Decisions for you

| # | Question | Recommendation |
|---|---|---|
| 1 | **Names**: *Simple view* and *First steps*? | Yes. They describe the thing, not the person |
| 2 | **Who is offered it**: only accounts that never logged in or were created here, or also accounts under 30 days old? | Only the first two. Everyone else has it in Help |
| 3 | **Letter keys**: keep W A S D walking (typing without Enter moves the avatar), or in the simple view let letters start chat and walk with the arrows only? | Keep W A S D: people know it from games, and step 3 teaches Enter. Ask the watched testers |
| 4 | **Payments**: in the simple view, ask before every payment instead of above L$ 200? | Yes. It costs one click and catches the classic newcomer mistake |
| 5 | **Start with PR 1 alone**, and decide on the guide after trying it? | Yes. PR 1 is useful by itself and small to throw away |

## 12. Proposed row for FEATURES.md

Not added yet: this plan makes no other change.

> | 6.4 | New user mode | **New**, asked by you; not in Folderstorm (C++). *Simple view*: fewer buttons, menus and settings, one button to the full viewer and back. *First steps*: a card that teaches ten basics one at a time. Offered once, at an account's first login. | Presets of the bars, Avatar Welcome Pack, Destination Guide, key hints in Help; no tutorial | – | P2 | ⬜ [plans/new-user-mode.md](plans/new-user-mode.md) |

## 13. What this rests on

**Read in the code**: the bars, their presets and storage per account; how the
main menu, the right-click menus and Preferences are drawn; the first-launch
windows; the default keys and settings; the first-login flag; the sign-up
window; the commands and events named in section 8.4; the counts in section 4.1
(from `aurora.json`) and 4.5 (from `Page`).

**Judgement, not evidence**: what a newcomer needs and in which order
(section 2), the choice of rows to keep, the step order, and the times. No new
resident was watched or asked. Second Life's own wiki could not be read for
comparison (it now turns anonymous readers away). The watched sessions of
section 9 are there to correct this.

**Not done**: no build, no test, no demo run, no login. The drawing of
section 5.1 is a sketch, not a screenshot.
