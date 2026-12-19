#!/usr/bin/env bash
# Refuses what must not be in the public repo: files of the game or of a character package, and text that names a
# package fighter's UE5 assets. Run on a folder (the export, an unpacked release zip) or, with no argument, on the
# files git tracks here.
#
#   bash tools/check/no-package-files.sh [folder]
#
# Patterns that would name the maintainer (paths, e-mail) are not kept in this file, which is public: put them, one
# fixed string a line, in the file named by MVS_PRIVATE_PATTERNS (default: private-patterns.txt in the folder above
# the repo). A missing file is skipped with a warning.
# Exit 0 when clean, 1 with one line a problem.
set -uo pipefail

root=$(git rev-parse --show-toplevel 2>/dev/null || pwd)
dir="${1:-}"
if [ -n "$dir" ]; then
  cd "$dir" || exit 2
  list() { find . -type f ! -path './.git/*' | sed 's#^\./##'; }
else
  cd "$root" || exit 2
  list() { git ls-files; }
fi

bad=0
say() { echo "no-package-files: $*"; bad=1; }

# The listed files that match (grep -I -l -i and the arguments); a grep that crashes or fails is a problem, never a
# clean pass.
failed=$(mktemp)
trap 'rm -f "$failed"' EXIT
search() {
  local out rc
  out=$(list | tr '\n' '\0' | xargs -0 grep -I -l -i "$@" 2>/dev/null)
  rc=$?
  # (xargs: 0 a match in every batch, 123 a batch without one or a grep error; 124 and over: grep crashed or was
  # not run)
  # (run in a subshell by its callers: the failure goes to a file the end reads)
  if [ "$rc" -ge 124 ]; then
    echo "$rc" >> "$failed"
  fi
  printf '%s\n' "$out" | grep -v '^$'
}

# Files of the game, of an export of it, or of a package.
while IFS= read -r f; do
  case "${f,,}" in
    *.psk|*.pskx|*.psa|*.uasset|*.uexp|*.ubulk|*.umap|*.bnk|*.wem|*.pak|*.utoc|*.ucas|*.psd|*.zip|*.locres)
      say "$f: a file of the game or a package" ;;
    *.dxbc)
      case "$f" in
        crates/mvs-render/shaders/*|crates/mvs-ui/shaders/*) ;;
        *) say "$f: a compiled shader outside the port's own shader folders" ;;
      esac ;;
    *mvs-relay.key|*saved-relays.json)
      say "$f: a relay key or a player's saved relays" ;;
  esac
done < <(list)

# Text naming a package fighter's UE5 assets. (Jason's rules code keeps his class and buff names, which his data
# needs; his asset paths and his UE5 code number do not appear anywhere.)
while IFS= read -r f; do
  [ -n "$f" ] && say "$f: names a package fighter's UE5 assets (/Game/Character/Jason or C035)"
done < <(search -E '/Game/Character/Jason|\bc035|_c035' | grep -v '^tools/check/no-package-files.sh$')

# The maintainer's own strings.
pat="${MVS_PRIVATE_PATTERNS:-$root/../private-patterns.txt}"
if [ -f "$pat" ]; then
  # (Git for Windows' grep aborts when -i meets more than one pattern: the strings are joined into one, escaped)
  alt=$(grep -v '^[[:space:]]*$' "$pat" | sed 's/[][\\.*^$+?(){}|/]/\\&/g' | paste -sd'|' -)
  if [ -n "$alt" ]; then
    # (a search that finds nothing because it broke must not pass: it is tried on a planted line first)
    probe=$(mktemp)
    grep -v '^[[:space:]]*$' "$pat" | head -1 | tr '[:lower:]' '[:upper:]' > "$probe"
    if ! grep -q -i -E -e "$alt" "$probe"; then
      say "the private strings' search does not work here (grep): nothing was checked"
    fi
    rm -f "$probe"
    while IFS= read -r f; do
      [ -n "$f" ] && say "$f: holds a private string (from $pat)"
    done < <(search -E -e "$alt")
  fi
else
  echo "no-package-files: warning: no private patterns file at $pat; personal strings not checked" >&2
fi

if [ -s "$failed" ]; then
  say "a search failed (xargs exit $(sort -u "$failed" | paste -sd, -)): the files were not all checked"
fi
exit $bad
