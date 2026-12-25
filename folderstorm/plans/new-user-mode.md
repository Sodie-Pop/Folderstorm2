# New user mode: plan

Plan for a **new** feature, asked by the human; not in Folderstorm (C++).
[FEATURES.md](../FEATURES.md) row 6.4. Written 2026-12-24 from Folderstorm2
`main` (`dac447af`), updated the same day with the human's answers
(section 11).

**Status.** *Simple view*, its switch, the question at the first logins and
the payment rule are **built** (section 9, PR 1), waiting for the human's
validation. *First steps*, the guide of section 5, is **not started**: the
human put it after Simple view.

Paths are relative to `crates/aurora-viewer/src/` unless they start with
another folder. Line numbers are those of `dac447af` and will drift. Section 13
says what was read in the code, what was tested and what is judgement.

---

## 1. In short

- **Two parts that work separately.** *Simple view* shows fewer controls.
  *First steps* is a small card that teaches ten basics, one at a time. A
  resident can finish the guide and stay in the simple view, or follow the
  guide in the full viewer.
- **Hidden, never removed.** The simple view only filters what is drawn. Every
  shortcut, link and search still reaches everything, so nobody is stuck when
  a friend says "open World › Region".
- **Asked at the first two logins, never imposed.** An account new to this
  viewer is asked which view it wants, until it answers and twice at most.
  Anyone can turn Simple view on or off at any time in Preferences or in the
  Help menu.
- **One button to leave.** *Full viewer* is always on the top bar, at the end
  of the menu, in the bars' right click and in Preferences. It puts back
  exactly the bars the account had. *Simple view* in the Help menu goes the
  other way.
- **39 bar controls become 17, 27 Preferences pages become 8**, and the
  Build and Advanced menus go away until asked for.
- **Every payment is confirmed** in Simple view, until the resident says not
  to ask up to an amount of their own (L$ 250 proposed).
- **Cheap to merge.** Aurora already has whole-interface presets, a menu built
  from a list, right-click menus built as data and an interface saved per
  account. New code is in `folderstorm/simple_view/`; upstream files get small
  marked hooks (section 8.3).
- **Simple view first, the guide later** (section 9).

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
| **Top** (7) | `aurora_menu`, `bar_navigation`, `bar_balance`, `bar_music`, `bar_volume`, `bar_notifications`, **Full viewer** (the menu's own row, `menu:fs-full-viewer`, used as a button) | `report_bug`, `drawer:interfaces`, `preferences` (still in the menu), `drawer:import_bar`, `bar_status`, `bar_clock`, `bar_ping`, `bar_fps`, `bar_network`, `bar_media` |
| **Bottom** (10) | `bar_chat`, `bar_conversations`, `speak`, `people`, `destinations` (added), `worldmap`, `inventory`, `appearance`, `view`, `snapshot` | `gestures`, `move`, `mouselook`, `vr_view`, `director`, `search`, `places`, `minimap`, `sit`, `ao`, `movelock`, `build_edit`, `build_create`, `build_land` |

- Buttons show **icon and name**, not the icon alone, each as wide as its name
  so that they fit a small window.
- `sit` can go because the floating *Stand* button (`ui/stand_fly.rs`) already
  appears by itself whenever the avatar sits.
- `destinations` replaces `search` and `places`: a new resident does not yet
  know a name to search for.
- `move` (on-screen arrows) stays in World › Movement controls; step 1 of the
  guide will offer it.
- The bars are **locked**, so a stray drag moves nothing. A right click on a
  bar offers *Full viewer* in place of the lock and the editor.
- The user's **own shortcuts** keep working, for hidden buttons too.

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
| **Help** | Simple view (the switch, ticked), Wiki and knowledge base, Grid status, Report abuse, Report a bug, Check for updates, About, the version and the five key hints | Log folder, bumps, server release notes |
| Last row | **Full viewer** | – |

**The menu's search box finds hidden rows too.** `menu::searchable` draws the
same rows through a filter, so our filter steps aside while a search is typed.

### 4.3 Right-click menus

`entries::world_menu` returns the rows as data, and `action_key`
(`ui/context/customize.rs`) gives each action a name that does not depend on
the language. The simple view puts the rows below first, and moves **all the
others into one *More* submenu**, so nothing is lost and both the list and the
pie work unchanged. A row that is greyed out goes to *More* too; Block and
Report abuse, which are in submenus today, come up to the first level under a
line of their own.

| Clicked on | Keep |
|---|---|
| Object | Touch, Sit, Stand up, Buy, Pay, Open, Take, Object profile, Zoom, Block, Report abuse |
| Worn object or HUD | Touch, Detach, Stand up |
| Own avatar | Sit, Stand up, Fly, Change outfit, Remove (clothing and attachments), Profile, Reset camera |
| Someone else | Profile, Send message, Become friends, Voice call, Offer teleport, Zoom, Pay, Block, Report abuse |
| Ground | Sit here, Stand up, Zoom, About land |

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

- **The switch** is the first group of the Aurora page, with the payment rule
  under it.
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
| Ask before paying (`confirm_payments`, `payment_confirm_threshold`) | Above L$ 200 | In the simple view, ask **every time**, without changing the setting. Each confirmation offers *Don't ask again for payments up to* an amount, L$ 250 proposed, kept once the payment is made; Preferences › Aurora changes it or turns it off. It covers what Aurora's own confirmation covers: the Pay windows of residents, groups and objects. Buying an object has its own window already |
| Letter keys move the avatar (`letter_keys_move`) | On | Keep (the human's choice); the guide will teach Enter |
| Hover tips (`hover_tips.enabled`) | Off | Keep off; revisit after people have tried it |
| Ask before teleporting (`confirm_teleports`) | On | Keep |
| Music and media autoplay | Off | Keep; the guide says to press play |
| Double click on the ground | Nothing | Keep |
| RLVa | Off | Keep; its page is hidden |

### 4.7 First-run messages

A first launch must not answer the login with a pile of windows. While the
offer is on screen nothing of ours is added, and the offer itself waits until
the world shows, no other dialog is open and "Your interface has changed" was
settled. A real queue of notices is FEATURES row 6.2, for later.

## 5. The guided path (later, not built)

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
| The question of the first logins | *Full viewer* beside *Use Simple view*; *Not now* keeps the full viewer too |
| Top bar | **Full viewer** button, always there in the simple view |
| Main menu | Last row, **Full viewer** |
| Right click on a bar | **Full viewer** |
| Right click in the world | *More* shows the hidden rows at once, without switching |
| Preferences | Aurora page, first row: the *Simple view* switch; *Show all settings* for one visit |
| Last card of the guide (later) | *Open the full viewer* |
| Going back | Help › **Simple view**, or the same switch in Preferences |

What happens on *Full viewer*:

1. The account's own bars come back exactly: buttons, base, selected
   interface and lock. A new account gets the standard Aurora interface.
2. Menus, right clicks and Preferences are whole again at the next frame. No
   restart, no login.
3. A short notice says what happened: *This is the full viewer. Help › Simple
   view goes back.*
4. Later: the guide keeps its place and goes on if it was running.

There is no confirmation window: the switch loses nothing and undoes in one
click.

**If the user loads another interface while in the simple view** (from the
editor or a saved interface), their choice wins: the view becomes *Full* and
the kept bars are dropped. The two can never fight over the bars.

## 7. Who is asked

The human's answer: ask during the first couple of times someone uses the
viewer, and let anyone turn it on or off at any time in Preferences.

- **New to this viewer** means that, at login, the account's folder holds
  neither `simple_view.json` nor `interface.json`: this viewer never kept
  anything of its interface. An experienced resident trying the viewer for the
  first time is asked too.
- **Asked at its first two logins at most**, once each, and never again after
  an answer. *Use Simple view* and *Full viewer* are answers; *Not now*,
  Escape and a click outside put it off to the next login.
- **Accounts already used in this viewer are not asked** after the update.
  They have the switch in Help and in Preferences.
- The question waits for the world to be visible and for any other dialog to
  close.

The first plan offered it only to accounts that had never logged in to Second
Life (`login-flags` › `ever_logged_in`) or that were created here: that is no
longer needed.

The demo asks only in its own scenario (section 9).

## 8. How it is built

### 8.1 Our own files

```
src/folderstorm/simple_view/
  mod.rs        what the rest of the viewer may call; what is published to the
                interface, and the requests it leaves
  store.rs      the account's file: read, write
  simple.json   the simple bars (an interface file, ui/toolbar/profile.rs format)
  bars.rs       the simple bars put in place and taken back
  menu.rs       the main menu's ids to keep, and the switch's own rows
  prefs.rs      the Preferences pages to keep, "Show all settings"
  pay.rs        every payment confirmed, "Don't ask again"
  offer.rs      the question of the first logins
  tests.rs
src/app/folderstorm_simple_view.rs    the app's side: loads, switches, asks, demo
src/ui/context/folderstorm_simple.rs  the right-click filter (a child of ui::context,
                                      so that upstream's private row types stay private)
src/ui/options/pages/folderstorm_simple_view.rs  the group in Preferences › Aurora
```

The guide will have its own folder, `folderstorm/first_steps/`: the two parts
work separately.

### 8.2 State

One file per account, `account_dir(agent)/simple_view.json`, beside
`interface.json`:

| Field | Meaning |
|---|---|
| `simple` | Simple view is on |
| `offers` | The logins that may still ask (2, then 1, then 0; 0 once answered) |
| `pay_limit` | Payments up to this amount are not confirmed in Simple view; missing: all are |
| `kept` | What the full viewer gets back: the bars, their base, the selected and the previous interface, the lock; where the open conversations show; and the radar, mini-map and Conversations windows as they were |

- Per account, so an experienced resident's other accounts on the same PC are
  untouched.
- Written through `saves::replace` and `atomic_file::write`, as
  `settings/interface_account.rs` does. The demo never writes it.
- **Not** in `Settings`: no upstream struct, no reset list, no Debug Settings
  row to touch.
- No chat, no place, no person. Nothing is sent anywhere.
- The simple bars carry a separator of their own (`separator:fs-simple-view`),
  so the viewer can tell them from any other. At login the bars and the file
  are made to agree: file missing or unreadable while the simple bars are in
  place, the full viewer with the standard interface; Simple view on but other
  bars in place, the simple bars again. Nobody is stuck in between.

### 8.3 Hooks in upstream files

Each is a few lines at most, marked `// Folderstorm: … Simple view`.

| File | Hook |
|---|---|
| `ui/toolbar/commands.rs` (`show_children`) | Keep only our ids, unless a search is typed or the interface is edited |
| `ui/menu.rs` (`filtering`) | Visible to our module |
| `ui/bars.rs` (`main_menus`) | Help › Simple view; the last row, Full viewer |
| `ui/toolbar.rs` (`interface_edit_menu`) | A bar's right click offers the full viewer |
| `ui/context.rs` (`show`) | Our menu in place of Aurora's, from the same rows; one `mod` line |
| `ui/context/customize.rs` (`action_key`) | Visible to its parent module |
| `ui/options.rs` (`sidebar`) | Skip hidden pages and the section titles; draw *Show all settings* |
| `ui/options/pages.rs`, `pages/aurora.rs` | Our group first on the Aurora page |
| `settings/interface_account.rs` (`Account::current`, `apply`) | Visible to our module |
| `app/pay.rs` | The rule of Simple view; a payment made keeps "Don't ask again" |
| `ui/pay.rs` | The "Don't ask again" line in the four confirmations (resident and object, in Aurora's window and in the classic one) |
| `app.rs` | `mod`; at login after `interface_account_login`; at logout and at quit; once a frame beside `interface_notice` |

No new toolbar command: a bar button can run a menu row, so *Full viewer* on
the top bar is the menu's own row. **No deep change to upstream code was
needed.**

### 8.4 How each step knows it is done (the guide, later)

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
- **Customized right-click menus** keep their arrangement by group icon and
  action name, which are others in the simple menu. So Simple view draws its
  menu itself: the user's arrangements are neither applied nor written, and
  come back with the full viewer. The lock and *Customize* are not in it.
- **Layouts and workspaces** place the bars but do not replace their buttons,
  so they can be used in either view.
- **Words**: in English, French and Japanese, short sentences, no jargon
  without a gloss. Simple view has 17 (`fs-simple-view*`) and its search words;
  the guide will need about 60 more.
- **Accessibility**: the highlight is an outline and a line, never colour
  alone; it does not pulse with *Reduce motion* on; the card works from the
  keyboard and follows the text size.

## 9. Order of work

Each PR is its own branch, with tests and a demo scenario, tried by you before
the merge.

| PR | Contents | You can check |
|---|---|---|
| **1. Simple view** (built) | State file, simple bars, main menu, right-click *More*, Preferences short list and switch, windows at start, payments, the question at the first logins | Switch both ways with your own customized bars: they come back identical. Right-click an object, yourself, a stranger, the ground. Pay someone L$ 1. Log in with an account this viewer has never seen |
| **2. The guide** (later) | Card, highlight, steps 1–4, "I'm lost" | Do steps 1–4 on the grid |
| **3. The rest of the path** (later) | Steps 5–10, the two tips, the last card, replay | Do the whole path with a fresh account |

The human chose this order: Simple view matters more than the guide, so it
comes alone, whole, with its switch.

**Tests that keep it honest**

- Every id, action name and page in our lists exists: an upstream rename fails
  a test at the sync instead of silently hiding a row.
- The safety list of section 3 is reachable in the simple view.
- Enter then leave gives back an identical `ToolbarSettings`, selection and
  lock, for each built-in interface and for a customized one.
- `simple.json` reads with `profile::read` and gains no button from the
  migrations.
- Every row of the full right-click menu is still in the simple one, once.
- A broken or missing state file leads to the full viewer.
- Every payment asks, except up to the resident's limit; "Don't ask again" is
  kept only with a payment that is made.
- Later, the guide's progress: done, skip, back, pause, replay, events out of
  order.

**Demo**: `AURORA_DEMO_SIMPLE_VIEW=1|offer|full`, described in
`docs/TESTING.md`.

**The test that matters most**: three to five people who have never used
Second Life, one hour each, watched in silence. Note where they stop. Do it
once with Simple view alone, before the guide is written: what they stumble on
is what the guide has to teach.

## 10. Not in this plan

- Simplified insides for Inventory, People, Conversations or Appearance. They
  would mean deep changes in upstream files. If the watched sessions show one
  of them is the real obstacle, plan it alone.
- In-world tutorials, videos, voice-over, chat with a helper or an assistant.
- Usage statistics. Nothing is collected.
- A "medium" view between the two. *More*, search and *Show all settings*
  already cover the middle.

## 11. Decisions

Asked in the first version of this plan, answered by the human on 2026-12-24.

| # | Question | Answer |
|---|---|---|
| 1 | **Names**: *Simple view* and *First steps*? | Both are fine |
| 2 | **Who is asked**? | Ask during the first couple of times someone uses the viewer whether they want Simple view; anyone can turn it on or off in Preferences at any time (section 7) |
| 3 | **Letter keys**: W A S D keeps walking? | Yes, by default |
| 4 | **Payments**: confirm every payment in Simple view? | Yes, with an option not to ask again under a limit the resident can set, around L$ 250 by default (section 4.6) |
| 5 | **Order**? | Simple view and its switch alone first, without the First steps guide |

## 12. FEATURES.md

Row 6.4 follows this plan: Simple view now, First steps later.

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

**Tested, for Simple view**: the tests of section 9, and the offline demo on a
software graphics driver (the bars at 1600 and 1280 pixels, in English and
French; the main menu and its search; the right click on an object and on
somebody, as a list and as a pie; Preferences; a payment's confirmation; the
question; the way back to the full viewer).

**Not tested**: nothing was tried on the grid. A real login, logout, payment
and two accounts on one PC are the human's to validate.

The drawing of section 5.1 is a sketch, not a screenshot.
