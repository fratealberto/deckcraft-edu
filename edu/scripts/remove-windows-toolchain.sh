#!/usr/bin/env bash
# DeckCraft Edu — remove what build-windows.sh installed. See DEVELOPER_GUIDE §G.
#
# Usage: edu/scripts/remove-windows-toolchain.sh [--yes] [--keep-build]
#   --yes         don't ask for confirmation
#   --keep-build  keep target/x86_64-pc-windows-gnu (the built .exe files)
#
# Removes: the build output, the Rust target x86_64-pc-windows-gnu, and the installed mingw-w64
# packages (only packages whose name starts with mingw-w64, gcc-mingw-w64, g++-mingw-w64 or
# binutils-mingw-w64; it never runs `apt autoremove`, so unrelated packages are left alone).
set -euo pipefail

YES=0; KEEP_BUILD=0
for arg in "$@"; do
  case "$arg" in
    --yes) YES=1 ;;
    --keep-build) KEEP_BUILD=1 ;;
    *) echo "unknown option: $arg" >&2; exit 1 ;;
  esac
done

TARGET="x86_64-pc-windows-gnu"
cd "$(git rev-parse --show-toplevel)"

BUILD_DIR="target/$TARGET"
HAS_BUILD=0; [[ "$KEEP_BUILD" == "0" && -d "$BUILD_DIR" ]] && HAS_BUILD=1
HAS_TARGET=0; rustup target list --installed 2>/dev/null | grep -qx "$TARGET" && HAS_TARGET=1
mapfile -t PKGS < <(dpkg-query -W -f '${db:Status-Status} ${Package}\n' 2>/dev/null \
  | awk '$1 == "installed" { print $2 }' \
  | grep -E '^(mingw-w64|gcc-mingw-w64|g\+\+-mingw-w64|binutils-mingw-w64)' || true)

echo "This will remove:"
(( HAS_BUILD )) && echo "  build output   $BUILD_DIR ($(du -sh "$BUILD_DIR" | cut -f1))"
(( HAS_TARGET )) && echo "  Rust target    $TARGET"
(( ${#PKGS[@]} )) && echo "  apt packages   ${PKGS[*]}"
if (( !HAS_BUILD && !HAS_TARGET && ${#PKGS[@]} == 0 )); then
  echo "  nothing: the Windows toolchain is not installed."
  exit 0
fi

if (( !YES )); then
  read -r -p "Proceed? [y/N] " answer
  [[ "$answer" == [yY]* ]] || { echo "Cancelled."; exit 1; }
fi

(( HAS_BUILD )) && { echo "==> Removing $BUILD_DIR"; rm -rf "$BUILD_DIR"; }
(( HAS_TARGET )) && { echo "==> rustup target remove $TARGET"; rustup target remove "$TARGET"; }
if (( ${#PKGS[@]} )); then
  echo "==> Removing apt packages (sudo)"
  sudo apt-get remove --purge -y "${PKGS[@]}"
fi
echo "==> Done. Run edu/scripts/build-windows.sh to install it again."
