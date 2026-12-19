#!/usr/bin/env bash
# DeckCraft Edu — quality gate.
#
# Usage: edu/scripts/check.sh [--quick|--full]
#   --quick (default) fmt + clippy + tests + wasm check of the edu-* crates only
#   --full            upstream's complete gate (cargo xtask ci) — use before closing a phase or after touching seams
# Also reminds you to sync with upstream when the last sync is old (EDU_SYNC_MAX_DAYS, default 14).
set -euo pipefail

MODE="${1:---quick}"
cd "$(git rev-parse --show-toplevel)"
step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }
warn() { printf '\033[1;33m!!  %s\033[0m\n' "$*"; }

sync_reminder() {
  local file=edu/progress/UPSTREAM_SYNC last age
  [[ -f "$file" ]] || return 0
  last="$(sed -n 's/^last_sync=//p' "$file")"
  if [[ -z "$last" || "$last" == "never" ]]; then
    warn "Never synced with upstream: run edu/scripts/edu-sync.sh"
    return 0
  fi
  age=$(( ( $(date +%s) - $(date -d "$last" +%s) ) / 86400 ))
  if (( age > ${EDU_SYNC_MAX_DAYS:-14} )); then
    warn "Last upstream sync was $age days ago ($last): run edu/scripts/edu-sync.sh"
  fi
}

case "$MODE" in
  --full)
    step "Upstream full gate: cargo xtask ci"
    cargo xtask ci
    ;;
  --quick)
    # Convention: crate folder name == package name (crates/edu-*).
    mapfile -t PKGS < <(find crates -maxdepth 1 -type d -name 'edu-*' -printf '%f\n' 2>/dev/null | sort)
    step "cargo fmt --check"
    cargo fmt --all -- --check
    if (( ${#PKGS[@]} == 0 )); then
      step "No edu-* crates yet: cargo check on the workspace"
      cargo check --workspace
    else
      P=(); for p in "${PKGS[@]}"; do P+=(-p "$p"); done
      step "clippy (-D warnings): ${PKGS[*]}"
      cargo clippy "${P[@]}" --all-targets -- -D warnings
      step "tests: ${PKGS[*]}"
      cargo test "${P[@]}"
      step "wasm32 check: ${PKGS[*]}"
      cargo check "${P[@]}" --target wasm32-unknown-unknown
    fi
    ;;
  *) echo "usage: $0 [--quick|--full]" >&2; exit 1 ;;
esac

sync_reminder
step "All checks passed ($MODE)"
