#!/usr/bin/env bash
# DeckCraft Edu — one-time developer setup for Linux / WSL2 (Ubuntu/Debian).
#
# Usage:  bash bootstrap.sh <your-fork-url> [destination-dir]
#         SKIP_BUILD=1 bash bootstrap.sh ...     # skip the (long) smoke build
#
# Safe to re-run: every step checks whether it has already been done.
# See edu/docs/DEVELOPER_GUIDE.md §A.
set -euo pipefail

FORK_URL="${1:-}"
DEST="${2:-$HOME/dev/deckcraft-edu}"
UPSTREAM_URL="https://github.com/storytold/deckcraft.git"
# The kit root is two levels above this script (kit/edu/scripts/bootstrap.sh).
KIT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[1;33m!!  %s\033[0m\n' "$*"; }

if [[ -z "$FORK_URL" ]]; then
  echo "usage: bash $0 <your-fork-url> [destination-dir]" >&2
  exit 1
fi
if [[ "$DEST" == /mnt/* ]]; then
  warn "Destination is on the Windows file system ($DEST): Rust builds will be very slow. Prefer ~/dev/..."
fi

step "1/6 System packages (needs sudo)"
sudo apt-get update
sudo apt-get install -y \
  build-essential pkg-config git curl ca-certificates libssl-dev \
  libasound2-dev \
  libx11-6 libxcursor1 libxrandr2 libxi6 libxkbcommon-x11-0 libwayland-client0 \
  libvulkan1 mesa-vulkan-drivers libgl1

step "2/6 Rust toolchain (rustup, rustfmt, clippy, wasm target, trunk)"
if ! command -v rustup >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
fi
# shellcheck disable=SC1091
source "$HOME/.cargo/env"
rustup component add rustfmt clippy
rustup target add wasm32-unknown-unknown
command -v trunk >/dev/null 2>&1 || cargo install --locked trunk

step "3/6 Clone the fork and add the upstream remote"
mkdir -p "$(dirname "$DEST")"
[[ -d "$DEST/.git" ]] || git clone "$FORK_URL" "$DEST"
cd "$DEST"
git remote get-url upstream >/dev/null 2>&1 || git remote add upstream "$UPSTREAM_URL"
git fetch upstream

step "4/6 Branches: main mirrors upstream, edu/main holds our work"
git checkout main
git merge --ff-only upstream/main
if git show-ref --verify --quiet refs/heads/edu/main; then
  git checkout edu/main
elif git show-ref --verify --quiet refs/remotes/origin/edu/main; then
  git checkout -b edu/main --track origin/edu/main   # second machine: work already pushed
else
  git checkout -b edu/main
fi

step "5/6 Install the project kit"
if [[ -d edu ]]; then
  echo "edu/ already present: kit not copied (existing progress kept)."
else
  cp -r "$KIT_ROOT/edu" .
  mkdir -p .claude/skills .github/workflows
  cp -r "$KIT_ROOT"/.claude/skills/edu-* .claude/skills/
  cp "$KIT_ROOT/.github/workflows/edu-ci.yml" .github/workflows/
  find edu -name '*.sh' -exec sed -i 's/\r$//' {} +
  sed -i 's/\r$//' edu/progress/UPSTREAM_SYNC
  chmod +x edu/scripts/*.sh
fi
# Seam S0: make every Claude Code session load the Edu AI guide.
if [[ -L CLAUDE.md ]]; then
  warn "CLAUDE.md is a symlink: add '@edu/docs/AI_GUIDE.md' by hand (see edu/docs/SEAMS.md S0)."
elif ! grep -qF '@edu/docs/AI_GUIDE.md' CLAUDE.md 2>/dev/null; then
  printf '\n<!-- EDU-SEAM(S0): DeckCraft Edu AI guide, see edu/docs/SEAMS.md -->\n@edu/docs/AI_GUIDE.md\n' >> CLAUDE.md
fi
if [[ -n "$(git status --porcelain)" ]]; then
  if git config user.email >/dev/null; then
    git add -f edu .claude/skills .github/workflows/edu-ci.yml CLAUDE.md
    git commit -m "edu: add DeckCraft Edu project kit"
  else
    warn "No git identity. Run: git config --global user.name '...'; git config --global user.email '...'"
    warn "then: git add -f edu .claude/skills .github/workflows/edu-ci.yml CLAUDE.md && git commit -m 'edu: add DeckCraft Edu project kit'"
  fi
fi

step "6/6 Smoke build (headless render of the sample deck)"
if [[ "${SKIP_BUILD:-0}" == "1" ]]; then
  echo "Skipped (SKIP_BUILD=1)."
else
  out="$HOME/.cache/deckcraft-edu-smoke"
  mkdir -p "$out"
  cargo run --release -p deckcraft-cli -- render --sample --all --scale 1 "$out/"
  echo "Rendered slides in $out"
fi

step "Done"
cat <<EOF
Next:
  cd $DEST
  cargo run --release -p deckcraft        # desktop app through WSLg
  code $DEST                              # VS Code (Remote-WSL); install Claude Code + rust-analyzer "in WSL"
Then, in the Claude Code panel, type: /edu-resume   (see edu/docs/DEVELOPER_GUIDE.md §A4)
EOF
