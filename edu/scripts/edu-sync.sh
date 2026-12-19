#!/usr/bin/env bash
# DeckCraft Edu — merge upstream DeckCraft updates into edu/main.
#
# Usage: edu/scripts/edu-sync.sh [--full] [--push]
#   --full  run upstream's full gate after merging (slow)
#   --push  push main and edu/main to your fork (origin)
#
# Exit codes: 0 ok · 1 precondition failed · 2 merge conflicts (resolve, commit, re-run checks)
set -euo pipefail

FULL=0; PUSH=0
for arg in "$@"; do
  case "$arg" in
    --full) FULL=1 ;;
    --push) PUSH=1 ;;
    *) echo "unknown option: $arg" >&2; exit 1 ;;
  esac
done

cd "$(git rev-parse --show-toplevel)"
step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }

if [[ -n "$(git status --porcelain)" ]]; then
  echo "Working tree not clean: checkpoint or stash first." >&2; exit 1
fi
WORK_BRANCH="$(git branch --show-current)"
[[ "$WORK_BRANCH" == edu/* ]] || { echo "Run from edu/main (current: $WORK_BRANCH)." >&2; exit 1; }

step "Fetch upstream"
git fetch upstream
git checkout -q main
git merge --ff-only upstream/main
UP_SHA="$(git rev-parse --short HEAD)"
git checkout -q edu/main

BEFORE="$(git rev-parse HEAD)"
NEW_COMMITS="$(git rev-list --count "$BEFORE..main")"
if [[ "$NEW_COMMITS" == "0" ]]; then
  echo "Already up to date with upstream ($UP_SHA)."
else
  step "Merge $NEW_COMMITS upstream commit(s) into edu/main"
  if ! git merge --no-ff -m "edu: sync upstream $UP_SHA" main; then
    echo
    echo "CONFLICTS — resolve only inside seams (edu/docs/SEAMS.md), keep upstream code elsewhere:"
    git diff --name-only --diff-filter=U | sed 's/^/  /'
    echo "Then: git add <files> && git commit && edu/scripts/check.sh --full"
    exit 2
  fi
fi

step "Upstream changes that touch seam files (review these first)"
SEAM_FILES="$(git grep -l 'EDU-SEAM' -- ':!edu' || true)"
CHANGED="$(git diff --name-only "$BEFORE" HEAD -- ':!edu' || true)"
TOUCHED="$(comm -12 <(sort -u <<<"$SEAM_FILES") <(sort -u <<<"$CHANGED") | sed '/^$/d' || true)"
if [[ -n "$TOUCHED" ]]; then sed 's/^/  /' <<<"$TOUCHED"; else echo "  none"; fi

step "Record sync"
printf 'last_sync=%s\nupstream_commit=%s\n' "$(date +%F)" "$(git rev-parse main)" > edu/progress/UPSTREAM_SYNC
git add edu/progress/UPSTREAM_SYNC
git commit -q -m "edu: record upstream sync $UP_SHA" || true

step "Checks"
if [[ "$FULL" == "1" ]]; then edu/scripts/check.sh --full; else edu/scripts/check.sh; fi

if [[ "$PUSH" == "1" ]]; then
  step "Push to origin"
  git push origin main edu/main
fi
echo
echo "Sync done: $NEW_COMMITS upstream commit(s), upstream at $UP_SHA. Add a LOG.md entry (or run /edu-checkpoint)."
