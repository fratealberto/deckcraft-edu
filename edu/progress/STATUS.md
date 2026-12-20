# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Phase 1 started (P1.1 done). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
_Nothing._ P1.1 done: `crates/edu-core` exists (empty, documented), registered at L2 in
`xtask/src/layers.rs` (`EDU-SEAM(S6)`).

## Full gate result (2026-12-20, upstream 68caaba7 + kit, no Edu code)
`cargo xtask ci`: fmt, pdf-deps, clippy ok; tests 2 failures, both in `deckcraft-ui-egui` and both
from the missing `../craft-fonts` (system fonts only): `tests::interface_text_in_every_shipped_script_has_ink`
("lacks Hangul at Body") and `ui_soak_tests::ui_soak_random_input_keeps_the_app_sound` (no glyph for
U+2713). Run separately: layers, assets, wasm ok. Environmental, not an upstream bug: the full gate
needs craft-fonts (see D-025 / Phase 4c). Until then, judge `--full` by "only these 2 tests fail".

## Next action
P1.2, seam S1: add `svg: Option<MediaId>` to `PictureFill` in `crates/model/src/style.rs:168-184`
with `#[serde(default, skip_serializing_if = "Option::is_none")]` (check how the struct's other
optional fields and its `Default` are written), mark it `EDU-SEAM(S1)`; report it in
`crates/engine/src/media_refs.rs:29-34` (`picture()`). Search for struct literals
`PictureFill {` across the workspace: each needs `..` or the new field (`git grep -n "PictureFill {"`).
Tests: `.deckcraft` round-trip keeps `svg` (crates/format tests), a file without `svg` still loads,
media pruning keeps an svg-only media item (engine). Then `check.sh --full` (seam touched; baseline:
only the 2 font tests fail).

## Pending decisions / blockers
- O1 product name (not blocking). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
- `../craft-fonts` is missing: builds use system fonts. Deferred by D-025 to Phase 4c (after Phases 1, 2, 4).
