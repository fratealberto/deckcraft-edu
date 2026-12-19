#!/usr/bin/env bash
# DeckCraft Edu — remove what build-windows.sh installed. See DEVELOPER_GUIDE §G.
#
# Usage: edu/scripts/remove-windows-toolchain.sh (--interactive | --yes | --dry-run) [--keep-build]
#   --interactive  ask before each step (build output, Rust target, apt packages)
#   --yes          remove everything without asking
#   --dry-run      only print the commands that would run; change nothing
#   --keep-build   keep target/x86_64-pc-windows-gnu (the built .exe files)
# One of --interactive, --yes or --dry-run is required; without arguments the script only prints this help.
#
# Removes: the build output, the Rust target x86_64-pc-windows-gnu, and the installed mingw-w64
# packages (only packages whose name starts with mingw-w64, gcc-mingw-w64, g++-mingw-w64 or
# binutils-mingw-w64; it never runs `apt autoremove`, so unrelated packages are left alone).
set -euo pipefail

usage() { sed -n '4,9p' "$0" | sed 's/^# \{0,1\}//'; }

MODE=""; KEEP_BUILD=0
for arg in "$@"; do
  case "$arg" in
    --interactive|--yes|--dry-run)
      [[ -z "$MODE" || "$MODE" == "$arg" ]] || { echo "--interactive, --yes and --dry-run exclude each other." >&2; exit 1; }
      MODE="$arg" ;;
    --keep-build) KEEP_BUILD=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown option: $arg" >&2; usage >&2; exit 1 ;;
  esac
done
[[ -n "$MODE" ]] || { usage >&2; exit 1; }

# Ask before a step in --interactive mode; always proceed with --yes and --dry-run.
confirm() {
  [[ "$MODE" != "--interactive" ]] && return 0
  local answer
  read -r -p "$1 [y/N] " answer
  [[ "$answer" == [yY]* ]]
}

# Run a command, or only print it with --dry-run.
run() {
  if [[ "$MODE" == "--dry-run" ]]; then
    printf '[dry-run]'; printf ' %q' "$@"; printf '\n'
  else
    "$@"
  fi
}

TARGET="x86_64-pc-windows-gnu"
cd "$(git rev-parse --show-toplevel)"

BUILD_DIR="target/$TARGET"
HAS_BUILD=0; [[ "$KEEP_BUILD" == "0" && -d "$BUILD_DIR" ]] && HAS_BUILD=1
HAS_TARGET=0; rustup target list --installed 2>/dev/null | grep -qx "$TARGET" && HAS_TARGET=1
mapfile -t PKGS < <(dpkg-query -W -f '${db:Status-Status} ${Package}\n' 2>/dev/null \
  | awk '$1 == "installed" { print $2 }' \
  | grep -E '^(mingw-w64|gcc-mingw-w64|g\+\+-mingw-w64|binutils-mingw-w64)' || true)

if (( !HAS_BUILD && !HAS_TARGET && ${#PKGS[@]} == 0 )); then
  echo "Nothing to remove: the Windows toolchain is not installed."
  exit 0
fi

if (( HAS_BUILD )); then
  if confirm "Remove build output $BUILD_DIR ($(du -sh "$BUILD_DIR" | cut -f1))?"; then
    echo "==> Removing $BUILD_DIR"; run rm -rf "$BUILD_DIR"
  else
    echo "    kept $BUILD_DIR"
  fi
fi

if (( HAS_TARGET )); then
  if confirm "Remove Rust target $TARGET?"; then
    echo "==> Removing Rust target $TARGET"; run rustup target remove "$TARGET"
  else
    echo "    kept Rust target $TARGET"
  fi
fi

if (( ${#PKGS[@]} )); then
  echo "Installed mingw-w64 packages: ${PKGS[*]}"
  if confirm "Remove these ${#PKGS[@]} apt packages (sudo)?"; then
    echo "==> Removing apt packages"; run sudo apt-get remove --purge -y "${PKGS[@]}"
  else
    echo "    kept apt packages"
  fi
fi
if [[ "$MODE" == "--dry-run" ]]; then
  echo "==> Dry run: nothing was changed."
else
  echo "==> Done. Run edu/scripts/build-windows.sh to install the toolchain again."
fi
