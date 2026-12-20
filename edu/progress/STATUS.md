# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
_Nothing._ Phase 0 closed (2026-12-20).

## Full gate result (2026-12-20, upstream 68caaba7 + kit, no Edu code)
`cargo xtask ci`: fmt, pdf-deps, clippy ok; tests 2 failures, both in `deckcraft-ui-egui` and both
from the missing `../craft-fonts` (system fonts only): `tests::interface_text_in_every_shipped_script_has_ink`
("lacks Hangul at Body") and `ui_soak_tests::ui_soak_random_input_keeps_the_app_sound` (no glyph for
U+2713). Run separately: layers, assets, wasm ok. Environmental, not an upstream bug: the full gate
needs craft-fonts (see D-025 / Phase 4c). Until then, judge `--full` by "only these 2 tests fail".

## Next action
Phase 1, P1.1 (seam S6, part): create `crates/edu-core` (package `edu-core`, crate header from the
LIBRARIES.md template, `[lints] workspace = true`), add it to `[workspace.dependencies]` in
`Cargo.toml` and a row in `xtask/src/layers.rs` TABLE (L2, depends on `model` only), both marked
`EDU-SEAM(S6)`; register S6 as applied in SEAMS.md. Check: `cargo xtask layers`, `check.sh`,
`cargo check -p edu-core --target wasm32-unknown-unknown`.

## Pending decisions / blockers
- O1 product name (not blocking). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
- `../craft-fonts` is missing: builds use system fonts. Deferred by D-025 to Phase 4c (after Phases 1, 2, 4).
