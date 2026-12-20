# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 1 — First element (edu.code) · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.8 and P1.8a done (Code Block pane, redraw after resize) (`edu.insertCode`/`edu.updateCode`; repair on request with `edu.check`/`edu.refresh` and a GUI notice). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
Phase 2 (autonomous run up to P2.6; the author watches the credit limit):
- [x] P2.1 `edu-code/src/source.rs`: `Select` (whole | region | symbol | lines), region markers
  (VS Code, generic, Asciidoctor; nested, repeated tags concatenated, marker lines hidden),
  Python symbols (`def`/`class`/`async def`, dotted `Class.method`, decorators, docstrings,
  triple-quoted strings), common indent removed; tests incl. hostile inputs.
- [x] P2.2 File-backed blocks: `edu.insertCode {path, select}` / `edu.updateCode {path?, select?}`
  read through `deckcraft_engine::io::read_file` (automation roots, WASM stub), path relative to
  the deck; resolution file → relink (same name under the deck folder) → snapshot; status in the
  pane (badge text) and `edu.sourceStatus`; Relink field in the pane.
- [x] P2.3 `source.hash` (sha256 of the selected text, `sha2` already in the graph), drift in
  `edu.sourceStatus`, `edu.refreshSource {ids?}` re-reads and redraws.
- [x] P2.4 In-place editing: S5 `canvas` hook, coloured multi-line field over the block (double-click
  or context menu), Esc / click elsewhere applies, Undo cancels (D-037). Ctrl+Enter dropped: it
  also starts the show (craft-libs issue text in `/tmp/educheck/craft-libs-issue-2.md`).
- [ ] P2.5 Write-back: `edu.writeSource {id, confirm?}` → diff (`similar`, licence check first),
  refuses a changed file (hash) or a read-only one; pane shows the diff and asks.
- [ ] P2.6 Style model: `wrap`, theme from deck tokens, deck-level presets (storage to decide),
  `style.preset` resolution element → preset → defaults.

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes 2–4 minutes (tests in parallel on 16 cores).

## Next action
0. Run `edu/scripts/check.sh --full` (P2.4 touched seam S5; only the quick check ran before the pause).
1. P1.8b needs the author: decide O7 (walkthrough steps, options in VISION O7; recommendation (c)).
   Skipped while working autonomously; ask when the author is back.
2. Phase 2: P2.5 write-back (`edu.writeSource`), then P2.6 style model.
3. P1.8c: the craft-libs issue texts are in `/tmp/educheck/craft-libs-issue.md` and
   `craft-libs-issue-2.md` (Cmd+Enter in a multi-line field); `gh` is not installed, the author
   opens them or installs `gh`.
Preview binary for the author: `~/edu-preview/deckcraft` (copy refreshed after each GUI step).
GUI check recipe: `./target/release/deckcraft --sample --control 7990 --control-token-file /tmp/educheck/tok`,
then `deckcraft-cli app --port 7990 --control-token-file /tmp/educheck/tok <command> '{…}'`
(`--method ui.screenshot|ui.accessTree|ui.click|ui.pointer`). Send each pointer event of a drag
in its own request: one request is one frame.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
