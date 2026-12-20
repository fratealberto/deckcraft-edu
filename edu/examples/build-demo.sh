#!/usr/bin/env bash
# Build the DeckCraft Edu demo decks from code-blocks.cmds (P1.9).
# Usage: edu/examples/build-demo.sh [OUT_DIR]   (default: target/edu-demo)
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
out="${1:-$root/target/edu-demo}"
mkdir -p "$out"
cd "$root"
cargo build -q -p deckcraft-cli
cli="$root/target/debug/deckcraft-cli"
"$cli" run --cmd-file edu/examples/code-blocks.cmds --save "$out/code-blocks.deckcraft"
"$cli" convert "$out/code-blocks.deckcraft" "$out/code-blocks.pptx"
"$cli" render "$out/code-blocks.deckcraft" --all --scale 1 "$out/png/"
echo "Demo decks in $out"
