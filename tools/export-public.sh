#!/usr/bin/env bash
# Copies the fork's committed code into the public repo's folder, leaving out everything that must stay private,
# then scans the copy. The private repo's history is never pushed: the public repo is a separate git whose commits
# are snapshots made by this script.
#
#   bash tools/export-public.sh <ref> <public-folder>
#   bash tools/export-public.sh release/plus ../mvs-classic-plus-public
#
# The folder's own .git is kept; every other file in it is replaced by the ref's tree. Nothing is committed: look
# at `git -C <folder> status`, then commit there by hand. Exit 1, with one line a problem, when the scan finds
# anything; the copied files then stay for a look, but must not be committed.
set -euo pipefail

ref="${1:?usage: export-public.sh <ref> <public-folder>}"
out="${2:?usage: export-public.sh <ref> <public-folder>}"
root=$(git rev-parse --show-toplevel)

# Paths that never leave this PC. Jason's UE5-derived data lives in the private jason-package repo; these are the
# safety net if any of it comes back into the tree.
exclude=(
  .scratch .unslop-anything data data2 content target .dev .shots extract
  .claude/settings.local.json
  crates/mvs-import/shaders
  crates/mvs-import/src/custom/jason
  docs/jason-tuning.md
  "Play Jason test.bat" steam-test.bat
  launcher-sketch
)

mkdir -p "$out"
# Empty the folder but its .git.
find "$out" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +

git -C "$root" archive --format=tar "$ref" | tar -x -C "$out"
for p in "${exclude[@]}"; do rm -rf "${out:?}/$p"; done

bash "$root/tools/check/no-package-files.sh" "$out"
echo "export-public: $ref copied to $out and scanned clean"
