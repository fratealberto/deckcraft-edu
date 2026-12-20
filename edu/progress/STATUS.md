# STATUS — resume pointer

**Updated:** 2026-12-21 (night, autonomous) · **Phase:** 4 done except P4.7; Phase 5 started (P5.1, P5.3 part) · **Branch:** `edu/main`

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
- [x] P3.6 Edu ribbon tab (D-049): S5 `ExtensionTab` + `ribbon.rs` seam; `edu-ui/src/tab.rs`.
  GUI-checked on a blank deck (insert code → editor + pane; Diagram → pane; Check → status; tree).
- [x] P3.7 Reindent (D-050): `edu-code/src/indent.rs`, `edu.reindentCode`, pane button (GUI-checked).

Phase 4 (author 2026-12-20: "proceed with Phase 4 autonomously; defer every decision that needs
me to a later phase"). Decisions taken alone are recorded in DECISIONS with "provisional, to
confirm" and listed under **Deferred to the author** below.
- [x] P4.1 `edu-tools` model: envs, runners, providers (serde read), placeholders, WSL detection and
  path translation (`/mnt/c/…` → `C:\…`, else `\\wsl.localhost\<distro>\…`), `toml_edit` writer
  that keeps comments (add/replace/remove one table).
- [x] P4.4 runner (desktop): spawn with expanded args, env (WSLENV for Windows tools, PYTHONUTF8),
  stdout/stderr streamed by line (CRLF stripped), stdin, timeout, Stop (Windows: taskkill /T /F on
  the Windows PID found by a marker in the command line), registry of runs.
- [x] P4.5 `edu.console` element + `edu.run` (code block → runner by language/extension → console);
  live output drawn by `edu-ui`, final output stored in the console element; Run in Edu tab/pane.
- [x] P4.5b diagnostics in the console (D-053) (exit code/signal, traceback lines → block lines,
  command used, Retry, failing line marked in the block in editor and show).
- [x] P4.6 `edu.launch` button (D-054): pane, click in the show to start/stop, stop at show end.
  GUI-checked. Animated-hidden buttons can't be pressed (G4).
- [x] P4.2 Tools pane (D-055): list, edit, save (one table, comments kept), delete, Test `--version`.
  GUI-checked on the test config. Renderers editable since G3; providers not yet.
- [x] P4.3 embedded copy (D-056): Embed in the Tools pane, notice on open, Import… → command shown
  → Confirm. GUI-checked (embed, reopen with a config lacking the runner, import).
- [x] P4.5c interactive console in the show (D-057): Ctrl+J, Python `-i -q -u` or runner `repl`,
  `repl_init`, stops with the show, Up/Down history. GUI-checked.

Author 2026-12-20 night: "finish as much as possible without me; leave the questions for the
morning". Small gaps, no decisions needed:
- [x] G1 show console history (Up/Down while the field has focus).
- [x] G2 launch buttons pressed by keyboard in the show (Tab, Enter; named in the access tree).
- [x] P5.1/P5.3 (part) `crates/edu-docs`: bundle read/check, tree, search, excerpts; commands
  `edu.docsOpen/docsSearch/docsPage`; Documentation pane (browse/search/page text); sample bundle `edu/examples/docs-sample` (D-058, provisional).
- [x] G4 launch buttons hidden by an animation can't be pressed (nor reached by Tab).
- [x] G3 renderers editable in the Tools pane (+ reload on file change, quote fix in argument fields).

## Deferred to the author
- D-051: Windows PID by command-line marker (works, ~2 s Stop); confirm, or prefer the D-027 shim.
- D-052: `activate = "conda"` refused; confirm a prefix is enough for your envs.
- D-053: runs outside the document, output stored without an undo step, temp copy + deck folder
  as cwd; confirm. Your `tools.toml` runners already work with it (python, python-win).
- D-054: launch buttons (picture + `PlayMedia` action, overlay handles the click; runner timeout
  ignored; programs stop at show end; FORMATS `console`/`style` dropped); confirm.
- D-055: Tools pane writes your real `tools.toml` (one table at a time, comments kept); agents
  need a write root around it; confirm.
- D-056: the deck's copy of its tools is embedded on request (not at every save), lives in
  `EDU_SETTINGS.tools`; import only after confirmation; confirm.
- D-057: show console on Ctrl+J (no context-menu entry: needs an upstream seam); runner keys
  `repl`/`repl_init` added to tools.toml; confirm. Your `python`/`python-win` runners work
  without changes (Python default arguments).
- UI: with the Documentation Pane button the Edu tab no longer fits 1440 px: Check/Repair/Redraw
  go behind the ribbon's `›`. Proposal: one "Panes" drop-down instead of six buttons; your call.
- D-058: doc bundles read in place by path; where imported bundles live and how a provider
  runs are open questions for you (storage, confirmation).
- P4.7 (`edu-runner` HTTP/WebSocket service for the web build) not started: it opens a local
  network service, so its security model (token, Origin, allowlist) should be agreed first.

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes 2–4 minutes (tests in parallel on 16 cores).

## Next action
1. Author (morning): review "Deferred to the author" (D-051…D-058) and the Edu-tab overflow
   proposal. Try `~/edu-preview/deckcraft`: Edu tab ▸ Documentation Pane with folder
   `edu/examples/docs-sample`; Tools Pane ▸ Show: Diagram renderers; in the show Tab/Enter on a
   launch button, Ctrl+J then Up/Down for history.
2. Phase 5 next, once D-058's open points are decided: where imported bundles live, running a
   `[docs.providers.*]` provider (with confirmation, C5), rendered pages (needs `edu-markdown`
   layout in the pane), then the `edu.docs` slide element (P5.4; large data → Phase 4b carrier).
3. Still waiting: P4.7 security model; P3.3 math engine (D-046); `[renderers]` in your real
   `tools.toml` only if you ask.
4. Open follow-ups: craft-libs issue texts (`/tmp/educheck/craft-libs-issue*.md`; `gh` is not
   installed); presenter-window buttons bypass interactive highlights (D-040); show console has
   no context-menu entry (needs an upstream seam); docs providers not editable in the Tools pane.
GUI check recipe: `(XDG_CONFIG_HOME=/tmp/educheck/cfg ./target/release/deckcraft --control 7990
--control-token-file /tmp/educheck/tok > app.log 2>&1 & echo $! > app.pid)`, then
`deckcraft-cli app --port 7990 --control-token-file /tmp/educheck/tok <command> '{…}'`
(`--method ui.screenshot|ui.accessTree|ui.click|ui.key {"key":"J","ctrl":true}|ui.type`); stop
with `kill $(cat app.pid)`. One request is one frame.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
