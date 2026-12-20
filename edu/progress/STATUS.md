# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.2 done. Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
_Nothing._ P1.2 done (seam S1 applied, S3 mapping in place).

## Full gate
`check.sh --full` passes completely (all 8 steps) since `../craft-fonts` was cloned (2026-12-20).
Any failure is now a regression.

## Next action
P1.3, seam S2: draw SVG pictures.
1. Read craft-libs `craft-svg` (`~/.cargo/git/checkouts/craft-libs-*/c7f3ca3/crates/svg`): features
   `tree` + `draw`, the `tree::draw::render` API, limits; how `crates/render/src/metafile.rs`
   rasterises at a target size (model for the new branch).
2. `crates/render/Cargo.toml`: add `craft-svg` (workspace dep at the craft-libs rev; check licence,
   LIBRARIES.md row). Check that the `draw` feature builds for wasm32.
3. `crates/render/src/images.rs` `decode_at`: SVG branch (sniff `<svg`/content type) → RGBA at the
   target size, through the same cache. `paint::picture`: use `fill.svg` when set and decodable and
   `fill.artistic` is None (D-028), else `fill.media`.
4. Tests (render): an SVG-only picture draws its colours, not the "missing" box; a picture with
   both draws the SVG; with an artistic effect it draws the raster. Then `check.sh --full`, incl. wasm.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
