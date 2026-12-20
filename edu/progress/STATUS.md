# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 1 — First element (edu.code) · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.8 and P1.8a done (Code Block pane, redraw after resize) (`edu.insertCode`/`edu.updateCode`; repair on request with `edu.check`/`edu.refresh` and a GUI notice). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
Nothing: P1.8 closed. The author asked to continue autonomously up to P2.6 (2026-12-20); the
5-hour credit limit (stop at 92 %) can't be read by the agent, the author watches it.

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes 2–4 minutes (tests in parallel on 16 cores).

## Next action
1. P1.8b needs the author: decide O7 (walkthrough steps, options in VISION O7; recommendation (c)).
   Skipped while working autonomously; ask when the author is back.
2. P1.9 demo deck (`edu/examples/`), then Phase 2: P2.1 region parser + Python symbols in
   `edu-code/src/source.rs` (pure, WASM-safe; FORMATS §1 `source`, §2 markers).
3. P1.8c: the craft-libs issue text is in `/tmp/educheck/craft-libs-issue.md`; `gh` is not
   installed, the author opens it or installs `gh`.
Preview binary for the author: `~/edu-preview/deckcraft` (copy refreshed after each GUI step).
GUI check recipe: `./target/release/deckcraft --sample --control 7990 --control-token-file /tmp/educheck/tok`,
then `deckcraft-cli app --port 7990 --control-token-file /tmp/educheck/tok <command> '{…}'`
(`--method ui.screenshot|ui.accessTree|ui.click|ui.pointer`). Send each pointer event of a drag
in its own request: one request is one frame.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
