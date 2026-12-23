#!/usr/bin/env bash
# What a feature branch does to upstream's files: the smaller, the cheaper
# every later upstream merge. Reads committed changes only.
#
#   hook-report.sh [BASE] [BRANCH]     BASE defaults to origin/main, BRANCH to HEAD
#
# "Upstream's files" are those of the last upstream commit merged into BRANCH.
# Needs Bash, Git 2.38+, awk, sort, comm and join (included in Git for Windows).
set -euo pipefail
export LC_ALL=C

die() { echo "hook-report: $*" >&2; exit 2; }
# Keep the input to the parsers independent of local diff drivers and colours.
report_diff() { git diff --no-ext-diff --no-textconv --no-color "$@"; }
title() { printf '\n## %s\n' "$*"; }
list() { awk '{ print "  " $0; n++ } END { if (!n) print "  none" }'; }
commit() { git rev-parse --verify --quiet --end-of-options "$1^{commit}" || die "no such commit: $1"; }

case ${1:-} in -h | --help) sed -n '2,7p' "$0"; exit 0 ;; esac
[ "$#" -le 2 ] || die "usage: hook-report.sh [BASE] [BRANCH]"
root=$(git rev-parse --show-toplevel 2>/dev/null) || die "run in a Git working tree"
cd "$root"
[ "$(git rev-parse --is-shallow-repository)" = false ] || die "this clone is shallow. Run: git fetch --unshallow --no-tags origin"
base=$(commit "${1:-origin/main}") || exit 2
head=$(commit "${2:-HEAD}") || exit 2
from=$(git merge-base "$base" "$head") || die "no common history between the two commits"
tmp=$(mktemp -d) || die "no temporary folder"
trap 'rm -rf "$tmp"' EXIT

# The last upstream commit in the branch: the merged side, without the fork's
# folder, of the newest merge whose other side has it.
up=
while read -r _ p1 p2 _; do
    if ! git cat-file -e "$p2:folderstorm" 2>/dev/null && git cat-file -e "$p1:folderstorm" 2>/dev/null; then
        up=$p2
        break
    fi
done < <(git log --no-show-signature --topo-order --merges --format='%H %P' "$head")
[ -n "$up" ] || die "found no upstream merge in this branch's history"
git merge-base --is-ancestor "$up" "$from" ||
    die "the branch holds an upstream merge that BASE does not have yet. Name as BASE the branch it is stacked on (its pull request's base)."

echo "# What $(git rev-parse --short "$head") changes in upstream's files"
echo "since     $(git log -1 --format='%h %cs %s' "$from")"
echo "upstream  $(git log -1 --format='%h %cs %s' "$up")"

git ls-tree -r --name-only "$up" | sort > "$tmp/upfiles"
report_diff --name-only --no-renames "$from" "$head" | sort > "$tmp/changed"
comm -12 "$tmp/changed" "$tmp/upfiles" > "$tmp/touched"
report_diff --name-only --no-renames --diff-filter=A "$from" "$head" | sort > "$tmp/new"

title "Upstream's own rulebook and workflow files changed (put the change in folderstorm/ or a folderstorm-*.yml)"
awk '/^(AGENTS|ARCHITECTURE|TASKS|HUMANS)\.md$|^\.github\//' "$tmp/touched" | list

# Added code is judged hunk by hunk (no context lines): is it marked, on its
# own lines or just above, and does it change lines that upstream wrote?
: > "$tmp/hunks"
while IFS= read -r f; do
    case $f in *.rs | *.wgsl | *.toml | *.ps1 | *.sh | *.yml | *.yaml) ;; *) continue ;; esac
    git cat-file blob "$up:$f" > "$tmp/up.txt"
    if git cat-file -e "$head:$f" 2>/dev/null; then
        git cat-file blob "$head:$f" > "$tmp/head.txt"
    else
        : > "$tmp/head.txt" # deleted on the branch
    fi
    report_diff -U0 --no-renames "$from" "$head" -- ":(literal)$f" | awk -v file="$f" -v upf="$tmp/up.txt" -v headf="$tmp/head.txt" '
        function trim(s) { gsub(/^[ \t]+|[ \t\r]+$/, "", s); return s }
        function marker(s) { return s ~ /(\/\/|#|<!--|;).*Folderstorm/ }
        function done(   i, near) {
            if (!open) return
            # a marker in the 6 lines above covers the lines right under it
            for (i = start - 6; i < start; i++) if (i > 0 && marker(line[i])) near = 1
            print file "\t" start "\t" add "\t" del "\t" own "\t" (marked || near || !add) "\t" first
            open = 0
        }
        BEGIN {
            while ((getline l < upf) > 0) { l = trim(l); if (length(l) > 3) up[l] }
            while ((getline l < headf) > 0) line[++n] = l
        }
        /^@@ / { done(); split($3, at, ","); start = substr(at[1], 2) + 0; open = 1; add = del = own = marked = 0; first = ""; next }
        !open { next }
        /^\+/ { add++; t = trim(substr($0, 2)); if (first == "" && t != "") first = t; if (marker(t)) marked = 1 }
        /^-/  { del++; t = trim(substr($0, 2)); if (t in up) own++ }
        END { done() }' >> "$tmp/hunks"
done < "$tmp/touched"

title "Upstream's files touched ($(wc -l < "$tmp/touched" | tr -d ' '))"
echo "  lines added, lines removed, of which upstream's own"
report_diff --numstat --no-renames "$from" "$head" | awk -F'\t' -v hunks="$tmp/hunks" -v touched="$tmp/touched" '
    BEGIN { while ((getline l < hunks) > 0) { split(l, h, "\t"); own[h[1]] += h[5] } while ((getline l < touched) > 0) want[l] }
    $3 in want { printf "+%-5s -%-5s upstream %-4s %s\n", $1, $2, ($3 in own ? own[$3] : "?"), $3 }' | sort -k5 | list

title "Hunks in upstream's code with no Folderstorm marker"
echo "  Mark each hook and explain other changes."
awk -F'\t' '!$6 { print $1 ":" $2 "  +" $3 " -" $4 "  " substr($7, 1, 100) }' "$tmp/hunks" | list

title "Big hunks (over 15 lines added): can the body move to the fork's own module?"
awk -F'\t' '$3 > 15 { print $1 ":" $2 "  +" $3 "  " substr($7, 1, 100) }' "$tmp/hunks" | list

title "Possible whitespace-only edits to upstream lines"
{ report_diff --numstat --no-renames "$from" "$head" | awk -F'\t' '{ print $3 "\t" $2 }' | sort > "$tmp/w0"
  report_diff -w --numstat --no-renames "$from" "$head" | awk -F'\t' '{ print $3 "\t" $2 }' | sort > "$tmp/w1"
  join -t "$(printf '\t')" -a 1 -e 0 -o 0,1.2,2.2 "$tmp/w0" "$tmp/w1" |
      join -t "$(printf '\t')" - "$tmp/touched" | awk -F'\t' '$2 - $3 > 2 { print $1 ": " $2 - $3 " lines" }'; } | list

title "The product's name or address written in upstream's code (read it from folderstorm-brand)"
while IFS= read -r f; do
    case $f in *.rs | *.toml) ;; *) continue ;; esac
    report_diff -U0 --no-renames "$from" "$head" -- ":(literal)$f" | awk -v file="$f" '
        /^\+\+\+/ { next }
        /^\+/ { l = substr($0, 2); sub(/^[ \t]+/, "", l); if (l ~ /^(\/\/|#)/) next; sub(/[ \t]\/\/ .*$/, "", l)
                if (l ~ /Folderstorm2|folderstorm\.com|Sodie-Pop/) print file ": " substr(l, 1, 110) }'
done < "$tmp/touched" | list

title "Interface messages added in English and missing in French or Japanese"
loc=crates/aurora-i18n/locales
keys() {
    if ! git cat-file -e "$1:$loc/$2.ftl" 2>/dev/null; then return 0; fi
    git cat-file blob "$1:$loc/$2.ftl" | awk '/^[a-z][A-Za-z0-9-]* =/ { print $1 }' | sort -u
}
if grep -q "^$loc/" "$tmp/changed"; then
    keys "$from" en > "$tmp/k0"; keys "$head" en > "$tmp/k1"; comm -13 "$tmp/k0" "$tmp/k1" > "$tmp/added"
    for l in fr ja; do keys "$head" $l | comm -23 "$tmp/added" - | sed "s/\$/  (missing in $l.ftl)/"; done | list
else
    echo "  none"
fi

title "New files outside a folder or file named after the fork (fine for a file of a fork module; check the others)"
awk 'tolower($0) !~ /folderstorm|mcp_bridge|\/session/' "$tmp/new" | list
exit 0
