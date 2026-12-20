# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.3 done. Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
_Nothing._ P1.3 done (seam S2: SVG pictures drawn through craft-svg, D-029).

## Full gate
`check.sh --full` passes completely (all 8 steps) since `../craft-fonts` was cloned (2026-12-20).
Any failure is now a regression.

## Next action
P1.4, seam S3: PPTX round trip of `svgBlip`. The mapping is already in `crates/pptx/src/convert.rs`
(P1.2). Write a test in `crates/pptx/tests/it/` (look at `roundtrip.rs` / `tags.rs` for the helpers):
a picture with PNG `media` + SVG `svg` exports, the zip holds an `.svg` part and the slide XML an
`asvg:svgBlip` with the right relationship, and re-import gives `svg` back with the same bytes;
plus tags on that picture survive. Then check with the author: open the exported file in PowerPoint
and LibreOffice (manual; part of P1.7). `check.sh --full`.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
