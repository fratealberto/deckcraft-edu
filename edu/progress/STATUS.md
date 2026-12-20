# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 1 — First element (edu.code) · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.7 and P1.8a done (`edu.insertCode`/`edu.updateCode`; repair on request with `edu.check`/`edu.refresh` and a GUI notice). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
Nothing: P1.7 and P1.8a closed in this step.

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes 2–4 minutes (tests in parallel on 16 cores).

## Next action
1. **Ask the author** (P1.8c): may we open an issue in storytold/craft-libs? craft-drawingml
   `blip_fill` (`crates/drawingml/src/read.rs:153`) returns `None` when `a:blip` has no `r:embed`
   but has an `asvg:svgBlip`, which is how PowerPoint saved our code blocks; DeckCraft then imports
   an empty rectangle. Edu already recovers (D-034); the fix belongs upstream (AGENTS rule 9).
2. P1.8 seam S5 (write sub-steps here first): minimal overlay + style panel; `edu.updateCode` at
   handle drag end; locate the slide-show overlay hook. Then P1.8b (O7), P1.9 demo deck.
Sample decks for manual checks: `/tmp/educheck/p17/` (`edu-code.pptx`, `edu-code-powerpoint.pptx`,
`up-saved-from-pptx.pptx`; `/tmp` is cleared on WSL restart, regenerate from `cmds.txt`).
GUI check recipe: `./target/release/deckcraft --control 7990 --control-token-file /tmp/educheck/tok`,
then `deckcraft-cli app --port 7990 --control-token-file /tmp/educheck/tok --method app.open '{"path":…}'`.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
