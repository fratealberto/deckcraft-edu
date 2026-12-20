# STATUS — resume pointer

**Updated:** 2026-12-20 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.5 done. Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
_Nothing._ P1.5 done: `edu-core` (L4) has `element`, `registry`, `fallback`.

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes about 2 minutes (tests in parallel on 16 cores).

## Next action
P1.6, in sub-steps (write them under "In progress" first):
- a. Seam S4 in `crates/engine/src/cmd.rs:161-195`: `pub fn register_specs(f: fn() -> Vec<CommandSpec>)`
  storing providers in a static list that `command_specs()` reads after the built-in modules (it
  is a `OnceLock`: registration must happen before the first call; document and test that a late
  registration is refused/ignored rather than silently lost). Engine test: an extra spec is found by
  `find_command` and passes the hostile-params sweep (`engine/src/tests.rs:1834`).
- b. `crates/edu-code` (L6? it defines engine commands → depends on engine L5 → L6 row in
  layers.rs; check `INTRA_LAYER_ORDER` not needed). syntect with `default-fancy` (WASM), check
  licence + LIBRARIES row; or reuse `egui_extras::syntax_highlighting` if it exposes spans without
  egui (it doesn't below L6: decide). Highlight → `fallback::Span` lines → `fallback::text_lines`.
- c. `ExtensionKind` impl for `edu.code` (FORMATS.md §1 `edu.code` v1, inline `text` + `language`
  + `style` subset) and command `edu.insertCode {text, language?, rect?}`: adds the PNG and SVG
  media, inserts a picture with the envelope, selects it, one undo step.
- d. Registration call at the top of each app `main` (seam S6: apps/deckcraft, deckcraft-cli,
  deckcraft-web) and a CLI check: `deckcraft-cli run --sample --cmd edu.insertCode ... --export out.png`.
- e. MCP check: through `deckcraft-cli mcp`, `list_commands` lists `edu.insertCode` and `run_command`
  inserts a valid Edu element (the path a future AsciiDoc converter would use, D-020).
`check.sh --full` (seams).

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
