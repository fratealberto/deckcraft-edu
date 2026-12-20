# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.4 done. Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
P1.5 `edu-core`: a done (`element` module). Next sub-steps b and c below.

## Full gate
`check.sh --full` passes completely (all 8 steps) since `../craft-fonts` was cloned (2026-12-20).
Any failure is now a regression.

## Next action
P1.5 `edu-core`, in sub-steps (plan them under "In progress" when starting):
- a. ~~Envelope + tag codec~~ done: `crates/edu-core/src/element.rs` (`Envelope`, `is_element`,
  `read`, `write`, `repair_tags`, 4 tests).
- b. `ExtensionKind` trait + registry (kind id, current version, migrate, build fallback).
- c. Fallback helpers: placement question first. Text-as-paths needs `text`/`fonts` (L1–L2) and the
  PNG raster needs `render` (L3), but `edu-core` is L2. Options: move rasterising helpers to a new
  crate at L3 (e.g. `edu-fallback`) or into `edu-code`. Decide and record (D-030) before coding.
Checks: `check.sh` (edu crates only, no seams touched).
- Optional, author's choice: `cargo install cargo-nextest --locked` to make the full gate parallel.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
