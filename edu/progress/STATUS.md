# STATUS — resume pointer

**Updated:** 2026-12-20 (4th session) · **Phase:** 3 (Markdown and math) done except math (P3.3, P3.3b) · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.8 and P1.8a done (Code Block pane, redraw after resize) (`edu.insertCode`/`edu.updateCode`; repair on request with `edu.check`/`edu.refresh` and a GUI notice). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
Phase 3 (author: do all of Phase 3, showcase deck first; LaTeX deferred, D-045):
- [x] P3.0 Showcase deck `edu/examples/showcase.cmds` (+ `src/lesson.py`); `edu/examples/build-demo.sh --open`
  builds `target/edu-demo/` and opens it. Grow it at every step (replace the placeholder slide).
- [x] P3.1 Typst blocked by the licence allowlist (D-046); author: Markdown first, math engine later (D-047).
- [x] P3.2 `crates/edu-markdown` (parse → layout → kind → commands), registered by `edu-app`;
  showcase slide 6. Formulas drawn as source and reported.
- [ ] P3.3 (pending the math engine) Math in Typst notation: `$…$` inline, `$$…$$` / ```` ```typst ```` display; a formula that
  fails is replaced by a marked error and reported (`errors` in the command result).
- [ ] P3.3b (pending the math engine) AsciiMath translator (own, from the public grammar), `asciimath:[…]`, `typstmath:[…]`,
  `stem:[…]`, `math` setting in element and presets.
- [x] P3.4 Overlay generalised (code + Markdown, "Edit on Slide"), `edu-ui/src/md_pane.rs`, resize
  redraw for both kinds (`fit.rs`). GUI-checked (overlay, Esc, warning, Undo, pane access tree).
- [x] P3.5 `crates/edu-tools` (renderers config + render) and `crates/edu-diagram` (kind, commands,
  `outline` of SVG text, D-048); `edu-ui/src/diag_pane.rs` + overlay; showcase slide 7 from
  `edu/examples/diagrams.cmds`, added only when `edu.renderers` lists one. GUI-checked
  (double-click edit → re-render, Undo, pane access tree). Known limit: a render blocks the window
  until the renderer answers (≤ its timeout per URL).

Author's requests 2026-12-20 (F14, F1c):
- [ ] P3.6 Edu ribbon tab (D-049): (a) S5 `ExtensionTab` + `ribbon.rs` seam; (b) `edu-ui/src/tab.rs`
  with Insert / Panes / Elements; (c) GUI check with access tree; (d) checkpoint.
- [ ] P3.7 Reindent (D-050): (a) `edu-code/src/indent.rs` + tests; (b) `edu.reindentCode`;
  (c) pane button on the draft; (d) checkpoint.

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes 2–4 minutes (tests in parallel on 16 cores).

## Next action
1. Phase 3 is done except math: P3.3/P3.3b wait for the author's engine decision (D-046: own
   engine on craft-math + an OFL math font from craft-fonts (recommended), an RFC, or a trimmed
   Typst fork). The author's `~/.config/deckcraft-edu/tools.toml` has no `[renderers]` yet: ask
   before adding one (README "Diagram renderers"). Then Phase 4 (P4.1 `tools.toml` model).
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
