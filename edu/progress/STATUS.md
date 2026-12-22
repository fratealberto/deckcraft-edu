# STATUS — resume pointer

**Updated:** 2026-12-22 (UX21–UX28 done; next preview rebuild, then /edu-sync) · **Phase:** 5 in progress (P5.1–P5.4 done) + preview feedback · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.8 and P1.8a done (Code Block pane, redraw after resize) (`edu.insertCode`/`edu.updateCode`; repair on request with `edu.check`/`edu.refresh` and a GUI notice). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
Previews built at 8cf35c60 (2026-12-21 evening) in `~/edu-preview`, waiting for the author's test
on Windows, Linux and web:
- [x] a. `check.sh --full` passed (8 steps); linux, windows (`build-windows.sh`), web (trunk) copied
- [x] b. demo deck: 12 slides (11 figures from matplotlib, 12 format bar), generator `/tmp/educheck/gen/gen_demo.py`
- [x] c. `config/tools-windows.toml` (→ `%APPDATA%\deckcraft-edu\tools.toml`), `config/tools-linux.toml`
  (+ `config/xdg/` to try without touching the user's file); `demo/README.txt` explains both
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

Author 2026-12-21 (D-061): "go ahead; for P5.2 improve the conversion (OpenCV macros such as
\vecthreethree, text that came out badly formatted); docsets folder configurable in the settings".
- [x] N1 `edu-docs/src/normalize/latex.rs`: OpenCV macro expansion (vecthree, vecthreethree,
  cameramatrix, distcoeffs, fork, forkthree, forkfour, matTT, fourfour, cvarg) + LaTeX → Typst;
  unknown command → kept as LaTeX text (code span / ```latex block).
- [x] N2 `normalize/doxygen.rs` (cv2): signatures/overloads, brief, params, return, note, sa, par,
  code, include/snippet, ref/cite/anchor/c/p/#refs, images → placeholder, paragraphs re-joined.
- [x] N3 `normalize/rst.rs` + `numpydoc`/Google/Sphinx fields; doctest → fenced; `.. math::`.
- [x] N4 `normalize/mod.rs`: `Raw` (dumper JSON) → sectioned Markdown page; tests with own
  fixtures; local check on the real corpus `/tmp/educheck/corpus/*.jsonl` (not committed).
- [x] N5 checkpoint P5.2 (305/305 formulas of the corpus convert; scratch tool
  `crates/edu-docs/examples/normalize.rs` uncommitted).
- [x] P5.3a Python source: `edu-docs/src/source/{dump.py,python.rs}` + `edu.docsLookup {source:
  "python", env, symbol, sections?}` (blocking for CLI/agents; `start`/`finish` for the window).
  Checked from the CLI with `wsl_med` (cv2) and the Windows `winmambadevel` (numpy).
- [x] P5.3b Docsets: `[docs] docsets` in `tools.toml`, `edu.docsSetFolder`/`edu.docsets`/
  `edu.docsetSearch`, `edu.docsLookup {source:"docset"}`; both index schemas; pages from
  `Documents/` or straight from `tarix.tgz` (no cache needed); own HTML reader. Checked on the
  author's 67 Zeal docsets (OpenCV, NumPy, Python 3, C++, Qt 6, Rust, PyTorch, Eigen, SciPy).
- [x] P5.3d **Docsets folder** field + Save in the Documentation pane (`edu.docsets` shows the
  setting and the count; `edu.docsSetFolder` saves). Checked in the app (screenshot + access tree).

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
**2026-12-22:** requirements recorded (F4c, F5h, D-070, D-071). **UX21 done** (deck tools
trusted like Office macros: bar on open, `trust.json`, Tools pane ▸ Trusted presentations; Embed
keeps the deck's entries the user lacks). Next: **UX22**.
**UX22 done** (edit + re-run code in the show, keep/discard at the end).
**Now (author 2026-12-22): UX23 run buttons, then UX24 scroll bars** (F5i, F7b, D-072). Sub-steps:
a. [x] UX23: ▶ on blocks in the show (`show_code.rs`, queued run), Run beside the editor field
   (`overlay.rs`, applies the text then `edu.run`), ▶ on consoles in the show (`edu.run` on the console id).
(UX24 done 2026-12-22, moved ahead at the author's report: no bars in the preview.)
b. [x] UX24 engine: `view.scroll_pt` in `edu-markdown` (layout offset), `edu.scrollElement` (code:
   first_line; markdown/docs: scroll_pt; clamp), tests.
c. [x] UX24 editor: bar on the right edge + wheel over the selected element (canvas hook).
d. [x] UX24 show: per-element offset in the overlay, painted window, wheel/bar/keys after Tab.
e. [ ] GUI check, docs, previews (rm the old exe before copying).
Then (author 2026-12-22, order: UX25 first, it fixes programs left running): **UX25** done
(run lifetime + **Programs** in the show bar, F5j, D-073); next **UX26** math engine
(author 2026-12-22: coverage from paper statistics, D-077; isolated interface), then **UX27** Settings and
Import/Export drop-downs (D-076), **UX28** pane font controls + "Animate highlights" (D-075). Sub-steps UX26:
  a. [x] move `edu-docs/src/normalize/latex.rs` to new crate `edu-math` (move only, own commit)
  b. [x] `ast`, `symbols` (Typst names → char + class), `typst` parser, tests
  c. [x] `layout` (boxes: scripts, fractions, roots, big operators, delimiters, matrices, accents) → paths;
     `drawn` draws ~70 symbols craft-fonts lack (∀ ∈ ⊂ ⊕ ⟨⟩ ⇒ ⋯ …); visual check `/tmp/educheck/math.png`
  d. [x] `MathEngine` trait + `Own`; `edu-markdown` typesets `$…$`/`$$…$$` (Typst, then LaTeX);
     refused formulas stay marked source, listed in the command's `unset` and the status bar
  e. [x] demo slide 13 "Formulas" added to `/tmp/educheck/gen/gen_demo.py` (checked headless,
     `/tmp/educheck/demo13.png`); docs. The demo deck in `~/edu-preview` is regenerated with the
     next preview build. **UX26 done**. **UX27 done** (Settings gear + Import/Export menus, `edu.exportElement`; the
     file-picker flows are for the author to try: zenity dialogs can't be driven from here). **UX28 done**
     (size presets + A↑/A↓ in both panes, "Animate highlights"). Next: rebuild the previews
     (worktree `/tmp/educheck/wt`, script `/tmp/educheck/preview-wt.sh`, then regenerate the demo
     with `/tmp/educheck/gen/gen_demo.py` for the Formulas slide), then `/edu-sync` (overdue). `edu-math` (F7d, D-074), then UX24. Previews rebuilt at 209871de
in `~/edu-preview` (+ `demo/edu-demo-tools-{windows,linux}.deckcraft` with embedded tools, for the
trust bar); waiting for the author's test, then the backlog below.
Previews in `~/edu-preview` (209871de) are the current test builds.
0a. **Upstream sync** (author 2026-12-21): last sync 2026-12-19; run `/edu-sync` (`git pull` of
   upstream DeckCraft) to see what changed and what to adopt, then the workaround re-tests in
   ROADMAP "Final to-do list". No upstream reports are filed for now (author).
0. **Preview feedback UX1–UX8** (ROADMAP, author 2026-12-21, from the Windows test build) come
   first. Done: UX1 (arrows), UX3/UX11 (Browse… on every path field), UX12 (large tab buttons).
   UX2, UX4–UX6 done (runner per block; aligned panes, label-less source fields with
   placeholders, font box), UX7 (`edu.convert` + context menu), UX8 (`edu.embedToolsFrom`, Tools pane), UX10 (launch button runs a code block). P5.4 done (`edu.docs`). P5.3c done (man/pydoc commands, D-064); Browse… freeze fixed. Next: P5.5.
1. **P5.5** next: scroll for `edu.docs` and `edu.markdown` (`view.scroll_pt`, `edu.scrollElement`,
   wheel on the selected element in the editor; in the show wheel and ↑/↓/PgUp/PgDn after Tab).
   Plan its sub-steps under In progress first. P5.4 done (D-063), with docset symbol suggestions while typing.
   Last full gate (`check.sh --full`) passed 2026-12-21 after P5.4c.
2. Then P5.3c command source, P5.6 simplified WYSIWYG.
3. Later: Phase 6b lesson library (F11b, O8 open). Web test build must be served over http
   (`~/edu-preview/web/serve.sh` or `serve.cmd`; `file://` cannot start WebAssembly); the
   runner server for the web build is P4.7, not built yet.
4. Phase 4b carrier question (a/b, see D-059 notes in the LOG) stays open until P5.7.
4. Still waiting: P3.3 math engine (D-046). Open follow-ups: upstream report texts (kept for the
   final to-do list, not filed: author 2026-12-21); presenter-window
   buttons bypass interactive highlights (D-040); docs providers not editable in the Tools pane;
   show console has no live-region announcement of new output.
GUI check recipe: `(XDG_CONFIG_HOME=/tmp/educheck/cfg ./target/release/deckcraft --control 7990
--control-token-file /tmp/educheck/tok > app.log 2>&1 & echo $! > app.pid)`, then
`deckcraft-cli app --port 7990 --control-token-file /tmp/educheck/tok <command> '{…}'`
(`--method ui.screenshot|ui.accessTree|ui.click|ui.key {"key":"J","ctrl":true}|ui.type`); stop
with `kill $(cat app.pid)`. One request is one frame.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
