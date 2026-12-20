#!/usr/bin/env bash
# Build the DeckCraft Edu example decks and, with --open, start the desktop app on the showcase.
# Usage: edu/examples/build-demo.sh [--open] [OUT_DIR]   (default: target/edu-demo)
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
open=0
if [ "${1:-}" = "--open" ]; then open=1; shift; fi
out="${1:-$root/target/edu-demo}"
mkdir -p "$out/png"
cd "$root"
cargo build -q --release -p deckcraft-cli $([ $open = 1 ] && echo "-p deckcraft")
cli="$root/target/release/deckcraft-cli"

# code-blocks: text blocks only.
"$cli" run --cmd-file edu/examples/code-blocks.cmds --save "$out/code-blocks.deckcraft"
"$cli" convert "$out/code-blocks.deckcraft" "$out/code-blocks.pptx"
"$cli" render "$out/code-blocks.deckcraft" --all --scale 1 "$out/png/code-blocks/"

# showcase: file-backed blocks read src/ next to the deck, so the deck exists before the commands run.
rm -rf "$out/src" && cp -r edu/examples/src "$out/src"
"$cli" run --save "$out/showcase.deckcraft"
"$cli" run --in "$out/showcase.deckcraft" --cmd-file edu/examples/showcase.cmds --save "$out/showcase.deckcraft"
# Diagrams need a renderer from the user's tools.toml ([renderers.<name>]); without one, skip them.
if "$cli" run --cmd edu.renderers --print | grep -q '"name"'; then
  "$cli" run --in "$out/showcase.deckcraft" --cmd-file edu/examples/diagrams.cmds --save "$out/showcase.deckcraft"
else
  echo "No diagram renderer in tools.toml: the diagram slide is skipped (see edu/README.md)."
fi
"$cli" convert "$out/showcase.deckcraft" "$out/showcase.pptx"
"$cli" render "$out/showcase.deckcraft" --all --scale 1 "$out/png/showcase/"
echo "Example decks in $out"

if [ $open = 1 ]; then
  exec "$root/target/release/deckcraft" "$out/showcase.deckcraft"
fi
