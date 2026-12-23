# Adding a feature without making syncs harder

Contents: [1 Before coding](#1-before-coding) · [2 Where the code goes](#2-where-the-code-goes) ·
[3 Hooks](#3-hooks-that-survive-merges) · [4 Hook patterns](#4-hook-patterns-by-need) ·
[5 Costly changes](#5-changes-that-cost-at-every-sync) · [6 Text, demo, notices](#6-text-demo-and-notices) ·
[7 Check the branch](#7-check-the-branch) · [8 Pull request](#8-pull-request)

For a bug fix, follow the steps that apply.

## 1. Before coding

1. Find the feature's row in `folderstorm/FEATURES.md`, and its plan in
   `folderstorm/plans/` if it has one.
2. **Check what upstream already has.** [Refresh the refs](upstream-sync.md#1-prepare)
   and inspect `git log --oneline HEAD..upstream/main`. Check for an existing
   mechanism to extend or a fix due in the next sync.
3. For a port, read how Folderstorm (C++) does it (AGENT_RULES.md section 5).
4. If the feature shows, copies, exports or reuses someone's content, read
   "Creators' permissions" in `AGENTS.md` section 2 first. If it sends
   anything to the local assistant, note that other residents are never
   identified to it and chat is never shown to it.
5. For anything large, write a short plan: which fork module, **which upstream
   files get a hook and what each line does**, and how it will be tested. Wait
   for the human's go-ahead.

If the plan needs a deep change to upstream's code, bring options instead of
starting. A fix or a general improvement may be better offered to upstream:
once they take it, the fork carries nothing.

One feature, one branch, one pull request, from an up-to-date `main`.

## 2. Where the code goes

| What | Where |
|---|---|
| Rules, data, drawing, tests | `crates/aurora-viewer/src/folderstorm/<feature>/` or `<feature>.rs`, declared in `folderstorm/mod.rs` |
| Methods that need the `App` | `crates/aurora-viewer/src/app/folderstorm_<feature>.rs`, starting with `use super::*;` |
| Code that stands alone, or runs in another process | its own crate, `crates/folderstorm-<name>/` |
| Name, links, folders, ids | `crates/folderstorm-brand/src/lib.rs` |
| Keyboard actions | `crates/aurora-viewer/src/folderstorm/keys.rs` |
| Plans and fork documentation | `folderstorm/` |

The `app/folderstorm_<feature>.rs` file exists for a reason: a child module of
`app` can read `App`'s private fields, so upstream's fields need no `pub`.
Keep it thin, and leave the decisions in `folderstorm/<feature>/`, where they
can be tested without a window.

## 3. Hooks that survive merges

A good hook:

- **is one line**, or a few that stay together;
- **is marked** `// Folderstorm:` with its purpose, at the end of the line or
  just above. "Folderstorm: the world viewport" helps whoever resolves a
  conflict in six months; "Folderstorm" alone does not;
- **calls the fork's module** and leaves every decision there, so later
  changes to the feature do not touch upstream's file at all;
- **sits between lines that belong together upstream**. The very end of a list
  is where upstream also adds, so both sides then change the same place;
- **does nothing when the feature is off.**

Use full paths (`crate::folderstorm::…`) in the hook instead of adding to
upstream's `use` lines, which change often.

## 4. Hook patterns by need

All of these are in the code today. Search for the marker to see them in place
(`rg -n "// Folderstorm" crates/aurora-viewer/src/ui/bars.rs`).

**Declare a module**, in alphabetical order with its neighbours:
```rust
mod folderstorm_desktop; // Folderstorm: the margins' desktop (folderstorm/desktop)
```

**Do something every frame, or at one moment:**
```rust
self.folderstorm_workspaces_frame(&gfx.window); // Folderstorm: layouts (app/folderstorm_workspaces.rs)
```

**Change a value upstream computed.** Shadow it on a line of its own, instead
of editing the expression:
```rust
let (active, usable, tip) = crate::folderstorm::gesture_boards::look(ui.ctx(), &b.command, active, usable, tip); // Folderstorm: gesture boards
```

**Add a condition** by adding to it, with upstream's part unchanged:
```rust
huds: (!outfit && s.huds) || assistant.is_some_and(|a| a.huds), // Folderstorm
```

**Replace a constant**, keeping upstream's name so nothing else changes:
```rust
// Folderstorm: the maintainer's bug tracker, not GitHub issues
pub const NEW_ISSUE: &str = folderstorm_brand::BUG_REPORTS;
```

**A menu entry.** The function draws the row; the row needs a stable key
through `menu::command`, or upstream's menu never shows it:
```rust
crate::folderstorm::workspaces::menu::show(ui, p); // Folderstorm: the Layouts submenu
```

**A toolbar command**: one arm in the match that runs commands, one line for
how the button looks, one entry in the catalogue. Then update the counts in
`ui/toolbar/tests.rs`.
```rust
"gesture_board" => crate::folderstorm::gesture_boards::run(ctx, cmd), // Folderstorm: gesture boards
```

**Settings.** One field that holds the feature's own struct, and one line in
`Default`. Options added later go in that struct, without touching
`settings.rs`. Give the struct `#[serde(default)]`, so that older settings
files still load.
```rust
// Folderstorm: gesture boards (folderstorm/gesture_boards), per account
pub folderstorm_gesture_boards: crate::folderstorm::gesture_boards::store::Store,
```

**State in the `App`** works the same way: one field holding the feature's
`State`.

**A keyboard action**: add a variant to `folderstorm/keys.rs`. Upstream's
`Action::Folderstorm(key)` already carries them all, so `keybinds.rs` does not
change. Fork actions have no default key, so they never take one from the
viewer.

**A dependency**: one line in `Cargo.toml` with a `# Folderstorm:` comment.

**A few values every caller needs**: pass them through the feature's own
state, or egui's per-context data, rather than a new parameter on an upstream
function (section 5).

## 5. Changes that cost at every sync

| Tempting | Why it costs | Instead |
|---|---|---|
| Wrap upstream's code in `if ours { … }` | Re-indents every line inside, and all of them conflict | Return early, or shadow the value |
| Add a parameter to an upstream function | Changes the function and all its callers; rustfmt may spread each call over ten lines | Carry it in the fork's state |
| Write 40 lines of ours inside an upstream function | Every upstream edit nearby conflicts | Move the body to the fork's module |
| Rename, reorder, format or tidy upstream code | A conflict with no benefit | Leave it as it is |
| Copy an upstream file and edit the copy | Upstream's later fixes never reach it, and nothing warns you | Hook the original |
| Make upstream items `pub` | One more changed line each time | A child module of `app`, or `pub(crate)` with a marker if there is no other way |
| Write "Folderstorm2" or a link in upstream's code | Every such place has to be found again at the next change | `folderstorm-brand` |
| Edit `AGENTS.md`, `TASKS.md` or an upstream workflow | Guaranteed conflicts | `folderstorm/`, or a new `folderstorm-*.yml` |

Sometimes the costly way is the only one. Then keep it as small as possible,
mark it, and explain it in the pull request.

## 6. Text, demo and notices

- **Interface text** goes through `aurora_i18n::tr!`, with the message in
  `en.ftl`, `fr.ftl` and `ja.ftl`, in a block that starts with a
  `# Folderstorm: <feature>` comment. Name the keys `fs-<feature>-…`. Add
  `en-GB.ftl` only where British spelling differs. `docs/TRANSLATING.md` has
  the rules; the other languages catch up at releases.
- **The product's name in a message** is a variable
  (`product = folderstorm_brand::SITE_NAME`), not text.
- **Look**: use the palette, the shared widgets and the Tabler icons
  (`AGENTS.md` section 7).
- **Demo scenario**: `AURORA_DEMO_<NAME>`, handled in the fork's module, so the
  human and CI can see the feature without a grid. Describe it in
  `docs/TESTING.md` under a bold title ending in "(Folderstorm2)", with what to
  check.
- **Tests** live with the fork's module. Give anything that depends on an
  upstream id or name a test: that is what warns you when a sync renames it.
- **A ported file** opens with the copyright notice of its source, in the
  format its neighbours use. A test checks it.

## 7. Check the branch

Review the committed changes from the repository root. Substitute the PR
base for `origin/main` in all three commands when reviewing a stacked branch.
Inspect any local edits separately with `git diff` and `git diff --cached`.

```bash
bash .agents/skills/folderstorm-dev/scripts/hook-report.sh origin/main HEAD
```

| Section | Aim for |
|---|---|
| Rulebook and workflow files | None |
| Files touched | Few, with "upstream" (upstream's own lines changed) close to 0 |
| Hunks with no marker | None, or a reason for each. A call that rustfmt spread out often shows here: see section 5. |
| Big hunks | Their body in the fork's module |
| Re-indented lines | None |
| Product name in upstream's code | None |
| Messages missing in French or Japanese | None |

The report infers upstream files from merge history. Counts and comment
matches are estimates. Verify the proposed hooks in the actual diff, especially
after a rename or when multiple hooks have identical comments.

If `upstream/main` is available, also check that the branch will not make the
next sync harder, by comparing the conflict lists of the two reports:

```bash
bash .agents/skills/folderstorm-dev/scripts/sync-report.sh before origin/main upstream/main
bash .agents/skills/folderstorm-dev/scripts/sync-report.sh before HEAD        upstream/main
```

A file that appears only in the second list is a conflict this branch adds.
Fixing it now, while you know the code, is far cheaper than at the sync.

When preparing a feature for review, run the checks in
`folderstorm/AGENT_RULES.md` section 4.

## 8. Pull request

Use `type(area): summary` for the title. Follow `folderstorm/AGENT_RULES.md`
sections 5 and 7 for the PR and attribution. Use the headings in
`.github/pull_request_template.md` and cover the following points.

- **Upstream hooks touched**: each file and what its hook does. The next sync
  starts from this list.
- **How to test**: numbered steps with the expected result, and the
  `AURORA_DEMO_…` line to start with.
- **What was not tested**, and what is left.
- Whether part of it could be offered to upstream.

Update the feature's row in `folderstorm/FEATURES.md`: 🟡 while it waits for
the human's test on the grid, ✅ once they confirm it.
