# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 1 — First element (edu.code) · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.6 done (`edu.insertCode` works from CLI and MCP). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
P1.7 round trips:
- [ ] a. `edu-code/tests/it/main.rs`: `.deckcraft` (file.saveBytes/openBytes) and PPTX round trips keep
  the tags, PNG and SVG; the envelope reads back equal; `edu.updateCode` works after reopening.
- [ ] b. Sample files for the author: `/tmp/educheck/p17/edu-code.pptx` and `.deckcraft`.
- [ ] c. Open an Edu deck in unmodified upstream DeckCraft (worktree of `main`, CLI render + info).
- [ ] d. Author: open the PPTX in PowerPoint (Windows) and LibreOffice, save, send back; we check
  the tags and svgBlip survived (record in LOG).

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes 2–4 minutes (tests in parallel on 16 cores).

## Next action
P1.7 round trips (write sub-steps under "In progress" first):
- a. `crates/edu-code/tests/it/main.rs`: insert with `edu.insertCode`, then `file.saveBytes` /
  `file.openBytes` (.deckcraft) and PPTX export/import (see `crates/pptx/tests/it/svg_blip.rs` for
  the PPTX path): tags, PNG and SVG survive; `edu_core::element::read` gives the same envelope.
- b. Manual: `deckcraft-cli run --sample --cmd 'edu.insertCode={...}' --save /tmp/educheck/code.pptx`,
  open in PowerPoint (Windows) and LibreOffice: picture shows (SVG in PowerPoint, PNG elsewhere),
  tags survive a save in PowerPoint (author checks; record result in LOG).
- c. Open an Edu deck in unmodified upstream DeckCraft (`git worktree` of `main`): it shows the
  picture and keeps the tags.
`check.sh` (no seams expected). Note: craft-libs has `craft-markdown`, `craft-math`, `craft-latex`
— evaluate them before comrak/typst in Phase 2–3 (LIBRARIES.md).

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
