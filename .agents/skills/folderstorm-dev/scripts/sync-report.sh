#!/usr/bin/env bash
# What an upstream merge will touch, and what it did to the fork's hooks.
# Leaves the checkout, index and branches alone. merge-tree may write Git objects.
#
#   sync-report.sh before [FORK] [UPSTREAM]         before the merge
#       FORK defaults to HEAD, UPSTREAM to upstream/main
#   sync-report.sh after  [FORK UPSTREAM [NOW]]   after it, conflicts resolved
#       FORK defaults to HEAD^1, UPSTREAM to HEAD^2 (right after the merge
#       commit), NOW to HEAD. With more commits on top, name FORK and UPSTREAM.
#
# Needs Bash, Git 2.38+, awk, sort, comm and join (included in Git for Windows).
set -euo pipefail
export LC_ALL=C
marker='(//|#|<!--|;).*Folderstorm'
brand_rs=crates/aurora-i18n/src/folderstorm.rs
en=crates/aurora-i18n/locales/en.ftl

die() { echo "sync-report: $*" >&2; exit 2; }
# Keep the input to the parsers independent of local diff drivers and colours.
report_diff() { git diff --no-ext-diff --no-textconv --no-color "$@"; }
title() { printf '\n## %s\n' "$*"; }
# Indents a list; says "none" for an empty one.
list() { awk '{ print "  " $0; n++ } END { if (!n) print "  none" }'; }
commit() { git rev-parse --verify --quiet --end-of-options "$1^{commit}" || die "no such commit: $1${2:+ ($2)}"; }

case ${1:-} in -h | --help) sed -n '2,11p' "$0"; exit 0 ;; esac
root=$(git rev-parse --show-toplevel 2>/dev/null) || die "run in a Git working tree"
cd "$root"
[ "$(git rev-parse --is-shallow-repository)" = false ] ||
    die "this clone is shallow, so git cannot find the common history. Run: git fetch --unshallow --no-tags origin"
tmp=$(mktemp -d) || die "no temporary folder"
trap 'rm -rf "$tmp"' EXIT

mode=${1:-}
case $mode in
    before)
        [ "$#" -le 3 ] || die "usage: sync-report.sh before [FORK] [UPSTREAM]"
        fork=$(commit "${2:-HEAD}") || exit 2
        up=$(commit "${3:-upstream/main}" "fetch upstream first") || exit 2
        ;;
    after)
        case $# in
            1 | 3 | 4) ;;
            *) die "usage: sync-report.sh after [FORK UPSTREAM [NOW]]" ;;
        esac
        fork=$(commit "${2:-HEAD^1}") || exit 2
        up=$(commit "${3:-HEAD^2}" "HEAD is not the merge commit: name FORK and UPSTREAM") || exit 2
        now=$(commit "${4:-HEAD}") || exit 2
        ;;
    *) sed -n '2,11p' "$0"; exit 2 ;;
esac

base=$(git merge-base "$fork" "$up") || die "no common history between the two commits"

# A missing match is normal. A failed scan must never look like a clean report.
scan() {
    git -c grep.lineNumber=false -c grep.column=false grep -I --no-color "$@" || [ "$?" -eq 1 ]
}

# Files of upstream (at its new commit) that carry a fork marker in $1.
hooked() {
    scan -lE "$marker" "$1" -- | sed 's/^[^:]*://' | sort > "$tmp/marked"
    git ls-tree -r --name-only "$up" | sort > "$tmp/upfiles"
    comm -12 "$tmp/marked" "$tmp/upfiles"
}

if [ "$mode" = before ]; then
    echo "# Upstream sync, before the merge"
    echo "fork      $(git log -1 --format='%h %cs %s' "$fork")"
    echo "upstream  $(git log -1 --format='%h %cs %s' "$up")"
    echo "base      $(git log -1 --format='%h %cs %s' "$base")"
    echo "new upstream commits: $(git rev-list --count "$fork..$up")"

    git merge-tree --write-tree --name-only --no-messages "$fork" "$up" > "$tmp/tree" ||
        [ "$?" -eq 1 ] || die "git merge-tree failed (git 2.38 or later is needed)"
    tail -n +2 "$tmp/tree" | sort -u > "$tmp/conflicts"
    title "Conflicts ($(wc -l < "$tmp/conflicts" | tr -d ' ') files)"
    list < "$tmp/conflicts"

    report_diff --name-only --no-renames "$base" "$up" | sort > "$tmp/changed"
    hooked "$fork" > "$tmp/hooked"
    comm -12 "$tmp/changed" "$tmp/hooked" | comm -23 - "$tmp/conflicts" > "$tmp/silent"
    title "Hooked files upstream changed that merge without a conflict ($(wc -l < "$tmp/silent" | tr -d ' '))"
    echo "  Lines upstream added + removed; the big ones are where a hook can stop making sense."
    report_diff --numstat --no-renames "$base" "$up" |
        awk -F'\t' 'FILENAME == ARGV[1] { want[$0]; next } $3 in want { printf "%6d  %s\n", $1 + $2, $3 }' "$tmp/silent" - |
        sort -k1,1nr -k2 | list

    title "Hooked files upstream deleted or renamed"
    report_diff --name-status -M --diff-filter=DR "$base" "$up" | awk -F'\t' '{ print $2 "\t" $1 "\t" $3 }' | sort > "$tmp/gone"
    join -t "$(printf '\t')" "$tmp/gone" "$tmp/marked" | list

    title "Workflows and repository settings upstream added (A), changed (M) or removed (D)"
    report_diff --name-status --no-renames "$base" "$up" -- .github .claude .agents .codex AGENTS.md AGENTS.override.md .coderabbit.yaml rust-toolchain.toml | list
    report_diff --name-status --no-renames --diff-filter=A "$base" "$up" | awk -F'\t' '$2 !~ /\// { print $0 "   (new at the root)" }' | list

    title "English messages that newly say a bare \"Aurora\" and that BARE does not cover"
    echo "  Add the key to BARE in $brand_rs when \"Aurora\" names the viewer there."
    # "key <tab> whole message", for the messages with a bare "Aurora"
    bare() {
        if ! git cat-file -e "$1:$en" 2>/dev/null; then return 0; fi
        git cat-file blob "$1:$en" | awk '
            function out(   rest) {
                rest = text
                gsub(/Aurora Viewer/, "", rest)
                gsub(/[#_-]Aurora|Aurora( bridge| Bridge| Library| AO| LiveMesh| plug-in| Team)/, "", rest)
                if (key != "" && rest ~ /(^|[^A-Za-z0-9])Aurora([^A-Za-z0-9_]|$)/) print key "\t" text
                key = ""
            }
            /^[a-z][A-Za-z0-9-]* =/ { out(); key = $1; text = $0; sub(/^[^=]*= */, "", text); next }
            /^#/ || /^[ \t]*$/ { out(); next }
            key != "" { line = $0; sub(/^[ \t]+/, " ", line); text = text line }
            END { out() }'
    }
    bare "$base" | cut -f1 > "$tmp/judged"      # said it at the last sync already
    if git cat-file -e "$fork:$brand_rs" 2>/dev/null; then
        git cat-file blob "$fork:$brand_rs"
    fi | awk '
        /^const (KEEP|BARE):/ { on = 1; next } /^\];/ { on = 0 }
        on && match($0, /"[^"]+"/) { print substr($0, RSTART + 1, RLENGTH - 2) }' > "$tmp/covered"
    bare "$up" | awk -F'\t' -v judged="$tmp/judged" -v covered="$tmp/covered" '
        BEGIN { while ((getline k < judged) > 0) old[k]; while ((getline k < covered) > 0) prefix[k] }
        $1 in old || /^demo-/ { next }
        { for (p in prefix) if (index($1, p) == 1) next
          print $1 " = " substr($2, 1, 170) }' | sort | list
    exit 0
fi

echo "# Upstream sync, after the merge"
echo "fork before  $(git log -1 --format='%h %cs %s' "$fork")"
echo "upstream     $(git log -1 --format='%h %cs %s' "$up")"
echo "now          $(git log -1 --format='%h %cs %s' "$now")"
git merge-base --is-ancestor "$up" "$now" ||
    echo "WARNING: upstream's commit is not in the result's history: squashed or rebased? The next sync would conflict on everything again."
git merge-base --is-ancestor "$fork" "$now" || echo "WARNING: the fork's commit is not in the result's history."
[ -z "$(git --no-optional-locks status --porcelain --untracked-files=no)" ] || echo "NOTE: uncommitted changes are not in this report."

title "Conflict markers left in files"
scan -nE $'^(<<<<<<< |>>>>>>> |\|\|\|\|\|\|\| |=======\r?$)' "$now" -- | sed 's/^[^:]*://' | cut -c1-160 | list

# Marker lines of a commit: "text <tab> file", sorted, spaces trimmed.
markers() {
    scan -E "$marker" "$1" -- '*.rs' '*.toml' '*.ftl' '*.md' '*.wgsl' '*.ps1' '*.yml' '*.yaml' '*.sh' |
        awk '{ sub(/^[^:]*:/, ""); f = $0; sub(/:.*/, "", f); t = substr($0, length(f) + 2)
               gsub(/^[ \t]+|[ \t\r]+$/, "", t); gsub(/\t/, " ", t); print t "\t" f }' | sort
}
markers "$fork" > "$tmp/m.old"; markers "$now" > "$tmp/m.new"
comm -23 "$tmp/m.old" "$tmp/m.new" > "$tmp/m.lost"; comm -13 "$tmp/m.old" "$tmp/m.new" > "$tmp/m.added"
title "Hook lines that moved to another file (list them in the PR)"
awk -F'\t' 'FILENAME == ARGV[1] { to[$1] = $2; next } $1 in to { print $2 " -> " to[$1] ": " substr($1, 1, 110) }' "$tmp/m.added" "$tmp/m.lost" | list
title "Hook lines gone or reworded (check each: dropped on purpose?)"
awk -F'\t' 'FILENAME == ARGV[1] { to[$1]; next } !($1 in to) { print $2 ": " substr($1, 1, 150) }' "$tmp/m.added" "$tmp/m.lost" | list

# The fork's own change to each upstream file, before (base..fork) and now
# (upstream..now). Inspect any change in the counts for lost code.
delta() { report_diff --numstat --no-renames --diff-filter=MD "$1" "$2" | awk -F'\t' '$1 != "-" { print $3 "\t" $1 "\t" $2 }' | sort; }
delta "$base" "$fork" > "$tmp/d.old"; delta "$up" "$now" > "$tmp/d.new"
title "Upstream files where the fork's own change is not the same size as before"
echo "  Fewer + than before: fork code may be lost. More - than before: upstream code may be lost."
awk -F'\t' '
    FILENAME == ARGV[1] { a[$1] = $2; r[$1] = $3; next }
    { seen[$1]; if (!($1 in a)) { a[$1] = 0; r[$1] = 0 }
      if (a[$1] != $2 || r[$1] != $3) printf "+%d -%d  now +%d -%d  %s\n", a[$1], r[$1], $2, $3, $1 }
    END { for (f in a) if (!(f in seen)) printf "+%d -%d  now +0 -0  %s\n", a[f], r[f], f }' "$tmp/d.old" "$tmp/d.new" |
    sort -t' ' -k6 | list
exit 0
