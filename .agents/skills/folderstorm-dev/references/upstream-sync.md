# Merging upstream Aurora

Contents: [1 Prepare](#1-prepare) · [2 Look first](#2-look-before-merging) ·
[3 Merge](#3-merge) · [4 Resolve](#4-resolve-the-conflicts) ·
[5 Silent breaks](#5-look-for-what-broke-without-a-conflict) ·
[6 Names and workflows](#6-names-workflows-notices) ·
[7 Checks](#7-checks) · [8 Pull request](#8-pull-request) ·
[Repairing a sync](#repairing-a-sync)

For an assessment, do steps 1 and 2 and report the result. Leave the
working tree, branches, remote configuration and PRs alone.

## 1. Prepare

Run the examples from the repository root in Bash or Git Bash. Note the
current branch, any local changes, and the intended fork base. Use
`origin/main` for the state of the published fork or an existing sync
branch for work in progress.

```bash
git status --short --branch
git rev-parse --is-shallow-repository
git remote
```

- If shallow, use `git fetch --unshallow --no-tags origin`. Both reports need
  the full common history.
- Verify that `upstream` points to Aurora Viewer. If it is missing, use
  `https://github.com/Aurora-Viewer/Aurora-Viewer` in place of `upstream` in
  the fetch command for a one-off comparison. For a sync, set up the remote
  as described in the fork rules. Keep Aurora's tags out of the fork.
- If fetching fails, check the error and available GitHub access. If only
  cached refs are available, say which commits were compared and that the
  latest upstream state is unverified.

```bash
git fetch --no-tags origin refs/heads/main:refs/remotes/origin/main
git fetch --no-tags upstream refs/heads/main:refs/remotes/upstream/main
```

Check open pull requests in `Sodie-Pop/Folderstorm2` using the GitHub
connector or `gh pr list --repo Sodie-Pop/Folderstorm2 --state open`.
A sync can already be in `main` via a combined PR. Fetch the PR head, set
`pr_head` to that SHA and run `git merge-base --is-ancestor "$pr_head" origin/main`. Exit 0 means included, 1 means it is not an ancestor. Investigate
other errors. A squash may require comparing the actual changes.

When a sync is requested, update the existing unmerged sync branch if there
is one. Describe the additional changes in its PR. Otherwise, start from
`origin/main` on the assigned branch or use `codex/upstream-sync-YYYY-MM-DD`.
Preserve local work and check the branch before merging.

## 2. Look before merging

```bash
# Use HEAD for fork_ref on a sync branch.
fork_ref=origin/main
bash .agents/skills/folderstorm-dev/scripts/sync-report.sh before "$fork_ref" upstream/main
```

| Section | What to do with it |
|---|---|
| Conflicts | Plan which files need manual resolution. |
| Hooked files that merge without a conflict | The quiet risk. Read upstream's change around our hook in the ones at the top of the list. |
| Hooked files deleted or renamed | Find where the code went: the hook has to follow. |
| Workflows and settings | Section 6. |
| Messages with a bare "Aurora" | Section 6. |

Skim the matching log (`git log --oneline --no-merges "$fork_ref..upstream/main"`),
looking for work on something the fork also does. Upstream sometimes ships its
own version of a Folderstorm feature or fix. Whether to keep ours, drop it or
combine them is the human's decision: bring them the options.

## 3. Merge

On the clean sync branch, preview the actual base and leave the merge
uncommitted for inspection. If Git reports that the branch is already up
to date, there is no new merge to commit.

```bash
bash .agents/skills/folderstorm-dev/scripts/sync-report.sh before HEAD upstream/main
git -c merge.conflictStyle=zdiff3 merge --no-ff --no-commit upstream/main
```

`zdiff3` also shows the common ancestor inside each conflict, so you can see
what each side changed instead of guessing.

**Keep both parents.** The next sync uses upstream's commits to determine
what has already been merged. Avoid rebasing or squashing the sync. Choose
**Create a merge commit** when merging the PR.

## 4. Resolve the conflicts

**Start from upstream's new code and put our hook back into it.** The fork's
side of a conflict is nearly always the small one, so this is less work and
less risk than carrying upstream's change into our version.

For each file:

1. See what each side changed, not just the markers:
   ```bash
   # Set file to the conflicted path under review.
   file=crates/aurora-viewer/src/app.rs
   git diff MERGE_HEAD...HEAD -- "$file"    # fork hooks to keep
   git diff HEAD...MERGE_HEAD -- "$file"    # upstream changes
   ```
2. Take upstream's version of the block, then add the hook where it now
   belongs. Read what the hook was *for* (its comment, and the fork module it
   calls) before placing it.
3. If upstream moved the code to another file, move the hook there too, and
   note it for the pull request.
4. Keep both sides of plain lists (settings, `mod` lines, menu entries, demo
   scenarios, catalogues). Check the counts that go with them, such as
   `[Page; 27]` or the totals in `ui/toolbar/tests.rs`.
5. If keeping both is impossible or changes behaviour, stop and ask the human.

Do not use `--ours` or `--theirs` on a whole file that carries hooks: one
drops upstream's work, the other ours, and neither leaves a trace.

What has worked for the files that conflict most often:

| File | Usual cause and answer |
|---|---|
| `crates/aurora-viewer/src/app.rs` | Huge, and both sides change it at every sync. Go block by block: upstream's flow, then our one-line calls. The fork's "in front" test (`folderstorm_in_front()`) replaces `self.in_front()` where the frame cap or the GPU handling asks; check any new use upstream adds. |
| `crates/aurora-render/src/renderer.rs`, `main_thread.rs`, `lib.rs` | The world viewport: where upstream uses the window's size to draw or pick in the *world*, ours uses the world's rectangle. Look for new code that takes the full window size. |
| `crates/aurora-viewer/src/settings.rs` | Fields added at the same place. Keep both, in the struct and in `Default`. |
| `crates/aurora-viewer/src/ui/widgets.rs`, `ui/bars.rs`, `ui/toolbar.rs` | Upstream restructures these often. Re-apply the hook to the new structure. |
| `crates/aurora-viewer/src/ui/inventory.rs` and `ui/inventory/` | Several fork features meet here (tabs, extra windows, Go to folder, outfit safety). Check each one. |
| `crates/aurora-viewer/src/updater.rs`, `ui/update.rs` | Our guards come first (updates managed by the session host, the fork's release feed), then upstream's logic. |
| `crates/aurora-i18n/locales/*.ftl`, `docs/TESTING.md` | Upstream's rewording, plus our own block. |

Inspect the staged changes and run `git diff --cached --check`. For an
authorized sync, commit the merge with only the conflict resolution in it.
Keep other repairs in separate commits. Record the merge SHA before those
repairs so the report compares the correct parents.

```bash
# Immediately after committing the merge
sync_merge=$(git rev-parse HEAD)
bash .agents/skills/folderstorm-dev/scripts/sync-report.sh after

# After follow-up fixes, using the same merge SHA
bash .agents/skills/folderstorm-dev/scripts/sync-report.sh after "$sync_merge^1" "$sync_merge^2" HEAD
```

If the shell has changed, find the merge again with `git log --merges` and
set `sync_merge` to its SHA. Verify the first parent is the fork and the
second is upstream.

Explain every line under "moved", "gone or reworded" and "not the same size".
Fewer added lines than before means fork code may be lost; more removed lines
means upstream code may be lost.

## 5. Look for what broke without a conflict

The dangerous breaks are the ones git does not report. All of these happened:

- **Upstream renamed something our code refers to by text.** An egui area
  `login_version` became `login_footer_version`; our test still asked for the
  old name. The compiler cannot see it. Search the fork's modules for ids and
  names that upstream's diff removed.
- **Upstream added a rule our code did not follow.** The main menu began to
  draw only rows with a key (`menu::command`), so the fork's entries vanished.
  When upstream changes a shared helper, check how the fork calls it.
- **Upstream added a case.** A new GPU verdict fell into our "undecided"
  branch. Look at fork code that has a catch-all (`_ =>`) on an upstream enum.
- **Upstream added fields to a state we save and restore**, as when a
  character wakes from Hibernation. Decide what each new field should be.
- **Upstream changed a function's arguments.** The compiler finds these,
  including in test targets when running the workspace Clippy checks.
- **Upstream now does what our hook did.** Verify equivalent behaviour and
  agree on retiring the hook before removing it.

Then reread the riskiest files from step 2, now merged.

## 6. Names, workflows, notices

- **"Aurora" alone in a new message.** The fork normally substitutes its
  product name for "Aurora Viewer". A bare "Aurora" can name the interface
  style, the LiveMesh plugin and items on the grid. For each message in the report, add
  its key to `BARE` in `crates/aurora-i18n/src/folderstorm.rs` only if
  "Aurora" means the viewer there. An entry covers every key that starts with
  it, so prefer the full key.
- **New code that names the product, a folder, a link or a credential entry**:
  read it from `folderstorm-brand` (see `folderstorm/BRANDING.md`). Two
  installed viewers must never share a settings folder or a saved password.
- **Updates and downloads**: check that anything new that downloads or updates
  still points where the fork wants. An upstream change to release signing
  once meant viewers would have skipped every Folderstorm2 release.
- **Workflows**: a new workflow runs on the fork as soon as it is merged. Read
  it, recommend keep or disable, and add it to the table in
  `folderstorm/CI.md`. The human disables it on GitHub (Actions tab). Do not
  edit upstream's workflow files.
- **Copyright notices**: upstream tests that a file naming a source it was
  ported from opens with its notice. Fork files are tested too.
- **`Cargo.lock`**. Preserve upstream's and the fork's dependency changes.
  If regeneration is needed, start with upstream's lockfile, resolve the fork
  crates using the pinned toolchain, and review the diff for unintended version
  changes. Follow the licence checks in `AGENTS.md` section 5. Avoid a broad
  `cargo update`.

## 7. Checks

As in AGENT_RULES.md section 4. Start with clippy: after a merge it finds the
API changes fastest. Then run the tests by name for what the sync touched, and
the full suite once at the end.

Do not disable or loosen a failing test to finish the sync. If an upstream
test disagrees with a fork feature on purpose, adapt the narrowest part of it
under a `// Folderstorm:` comment, and say so in the pull request.

## 8. Pull request

Title: `chore(sync): merge upstream Aurora (N commits, YYYY-MM-DD)`

Follow `folderstorm/AGENT_RULES.md` sections 5 and 7 for the PR and
attribution. Use the headings in `.github/pull_request_template.md` and
include these details.

- **What it is for**: number of commits, upstream's last commit, what the
  branch is based on, and the merge order if other pull requests are open.
- **Notable upstream changes**: a few lines about what users will notice.
- **Conflicts**: each file, and how both sides were kept.
- **Moved hooks**: from where to where. "None" if none.
- **Fork fixes**: what had to follow upstream.
- **Messages** added to `BARE`, and **workflows** added or changed.
- **How to test**: numbered steps with the expected result. Choose the places
  where upstream's change and a fork feature meet; that is where syncs break.
- **Tests**: what ran and where, what did not run, and any failure with its
  cause.

Use **Create a merge commit** to retain upstream history.

## Repairing a sync

- **Something broke after a sync**: compare with `"$sync_merge^1"`, the fork just
  before the merge. If it worked there, run the "after" report for that merge
  (`"$sync_merge^1" "$sync_merge^2" "$sync_merge"`) and look at the files involved.
- **The merge itself went wrong locally.** Protect any local edits. For a
  merge you started from a clean checkout, `git merge --abort` can restore
  the pre-merge state while the merge is in progress. For a committed merge,
  keep the original branch and use a fresh branch from the verified fork base
  if a retry is needed.
- **Already merged into `main`**: fix forward with a normal pull request.
  Reverting a merge makes git treat upstream's commits as already merged, so
  they do not come back with the next sync.
