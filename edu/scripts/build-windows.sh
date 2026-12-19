#!/usr/bin/env bash
# DeckCraft Edu — cross-compile a Windows build from WSL/Linux (GNU target). See DEVELOPER_GUIDE §G.
#
# Usage: edu/scripts/build-windows.sh [-p <package>] [--copy <dir>]
#   -p <package>  package to build (default: deckcraft; e.g. edu-runner)
#   --copy <dir>  copy the resulting .exe there (e.g. /mnt/c/Users/<you>/Apps)
set -euo pipefail

PKG="deckcraft"; COPY_TO=""
while (( $# )); do
  case "$1" in
    -p) PKG="$2"; shift 2 ;;
    --copy) COPY_TO="$2"; shift 2 ;;
    *) echo "unknown option: $1" >&2; exit 1 ;;
  esac
done

TARGET="x86_64-pc-windows-gnu"
cd "$(git rev-parse --show-toplevel)"

if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
  echo "==> Installing mingw-w64 (sudo)"
  sudo apt-get update && sudo apt-get install -y mingw-w64
fi
rustup target list --installed | grep -qx "$TARGET" || rustup target add "$TARGET"

echo "==> cargo build --release -p $PKG --target $TARGET"
cargo build --release -p "$PKG" --target "$TARGET"

shopt -s nullglob
exes=(target/"$TARGET"/release/*.exe)
echo "==> Built:"; printf '  %s\n' "${exes[@]}"
if [[ -n "$COPY_TO" ]]; then
  mkdir -p "$COPY_TO"
  cp "${exes[@]}" "$COPY_TO"/
  echo "==> Copied to $COPY_TO"
fi
