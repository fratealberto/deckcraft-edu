# STATUS — resume pointer

**Updated:** 2026-12-21 (console, P3.8, P4.3b done) · **Phase:** 4 done except P4.7; Phase 5 started (P5.1, P5.3 part) · **Branch:** `edu/main`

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

Author 2026-12-21: "start with the console seam; it must be minimisable when not needed and
interactive when a program asks for input (STDIN); then P3.8 and the following":
- [x] C1 `edu.launch` field `console`: `open` (default) | `minimized` | `none`; with a console the
  program gets a piped stdin (edu-console/launch.rs, FORMATS, tests).
- [x] C2 one show console panel (edu-ui/repl.rs): source = REPL or a launched program; states
  hidden/open/minimized; title buttons Minimize/Restore and Close (stops the REPL, only hides a
  launched program); input field → stdin of the shown program; Ctrl+J: start REPL / toggle.
- [x] C3 seam S5 `show_bar` hook (extensions.rs + show/bars.rs) → "Console" toggle in the show bar
  (instead of a context menu: the show has none upstream).
- [x] C4 GUI check (show: REPL, minimise, launch with `input()`), checkpoint.

## Decided with the author 2026-12-21 (D-059, D-060)
D-051, D-052, D-053, D-055 confirmed. Changes, now roadmap tasks (in this order):
- [x] P3.8 Edu tab buttons icon-only (label as tooltip + access name) + "Panes" menu.
- [x] P4.3b deck tools usable without a global entry/`tools.toml`; first use → Use the Deck's Tools /
  Also Copy to My Tools / Cancel (C5); the user's entry wins when both exist.
- [x] P4.6b, P4.5d done with C1–C4 (one show console; Console button in the show bar).
- Then Phase 4b (native carrier): doc bundles are stored **inside the deck**, so P5.3 import and
  P5.4 wait for it. Providers run from `tools.toml` only on request, after confirmation.
- P4.7 model decided (D-060): user-started server serving app + run API, URL with token printed. The web build also
  works without the server; Run/Launch/console are then disabled with a hint.

## Full gate
`check.sh --full` passes completely (all 8 steps). Any failure is a regression. With
`cargo-nextest` installed it takes 2–4 minutes (tests in parallel on 16 cores).

## Next action
1. **Decision for the author before Phase 4b** (doc bundles inside the deck, D-059): carrier for
   large data.
   (a) D-024 as planned: `ShapeKind::Extension` (seams S7–S9 in model, render/hit/media walker,
       PPTX); a `.deckcraft` with it no longer opens in upstream DeckCraft.
   (b) Smaller alternative: keep the tagged picture and store the bundle as a deck **media blob**
       (zip) named from the payload; one seam lets `engine/src/media_refs.rs` keep media listed by
       an extension hook (and PPTX write it as a part). Decks stay readable everywhere; the blob is
       carried, not understood, by upstream. Needs checking that PPTX keeps unknown parts.
   Recommendation: (b), then (a) only if (b) hits a wall.
2. After that: P5.3 import into the deck, provider runs (from `tools.toml`, with confirmation),
   P5.4 `edu.docs` element.
3. Still waiting: P3.3 math engine (D-046); `[renderers]` in the real `tools.toml` only if asked.
4. Open follow-ups: craft-libs issue texts (`/tmp/educheck/craft-libs-issue*.md` are gone with
   /tmp; rewrite if needed; `gh` is not installed); presenter-window buttons bypass interactive
   highlights (D-040); docs providers not editable in the Tools pane; show console has no
   live-region announcement of new output.
GUI check recipe: `(XDG_CONFIG_HOME=/tmp/educheck/cfg ./target/release/deckcraft --control 7990
--control-token-file /tmp/educheck/tok > app.log 2>&1 & echo $! > app.pid)`, then
`deckcraft-cli app --port 7990 --control-token-file /tmp/educheck/tok <command> '{…}'`
(`--method ui.screenshot|ui.accessTree|ui.click|ui.key {"key":"J","ctrl":true}|ui.type`); stop
with `kill $(cat app.pid)`. One request is one frame.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
