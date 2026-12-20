# STATUS — resume pointer

**Updated:** 2026-12-20 (4th session) · **Phase:** 3 (Markdown and math) in progress · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.8 and P1.8a done (Code Block pane, redraw after resize) (`edu.insertCode`/`edu.updateCode`; repair on request with `edu.check`/`edu.refresh` and a GUI notice). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
Phase 3 (author: do all of Phase 3, showcase deck first; LaTeX deferred, D-045):
- [x] P3.0 Showcase deck `edu/examples/showcase.cmds` (+ `src/lesson.py`); `edu/examples/build-demo.sh --open`
  builds `target/edu-demo/` and opens it. Grow it at every step (replace the placeholder slide).
- [ ] P3.1 **blocked (D-046)**: Typst embeds data under licences off the allowlist; waiting for the
  author's choice (own engine / RFC / trimmed fork). Was: `crates/edu-typst`: Typst `World` (fonts: deck font db + first installed face with a MATH
  table; no `typst-assets`, GUST licence), `compile(markup) -> Result<Svg, Vec<Diag>>`, page fill none,
  WASM size measured (probe in `/tmp/educheck/typstprobe`; native compile of a formula ~3 ms).
- [ ] P3.2 `crates/edu-markdown`: `edu.markdown` kind, pulldown-cmark → Typst markup (escape all text),
  code fences coloured by `edu_code::highlight`, tables, lists, quotes; `edu.insertMarkdown` /
  `edu.updateMarkdown`; fallback SVG from Typst, PNG via `edu_core::fallback::png`.
- [ ] P3.3 Math in Typst notation: `$…$` inline, `$$…$$` / ```` ```typst ```` display; a formula that
  fails is replaced by a marked error and reported (`errors` in the command result).
- [ ] P3.3b AsciiMath translator (own, from the public grammar), `asciimath:[…]`, `typstmath:[…]`,
  `stem:[…]`, `math` setting in element and presets.
- [ ] P3.4 Editing: double-click overlay (reuse `edu-ui/overlay.rs`), Markdown pane (font, size, math), presets.
- [ ] P3.5 `edu.diagram` with external renderers (tools.toml only, C5).

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes 2–4 minutes (tests in parallel on 16 cores).

## Next action
1. Waiting for the author: choose the math/Markdown engine (D-046). Probe in `/tmp/educheck/typstprobe`.
2. Open follow-ups: craft-libs issue texts (`/tmp/educheck/craft-libs-issue*.md`); presenter-window
   buttons and the first slide bypass interactive highlights (D-040).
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
