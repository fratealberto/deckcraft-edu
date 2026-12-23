# STATUS — resume pointer

**Updated:** 2026-12-23 (Phase 6c started: integrated course + book export) · **Phase:** 6c (author's request 2026-12-23) · **Branch:** `edu/main`

## State
Phase 1: P1.1–P1.8 and P1.8a done (Code Block pane, redraw after resize) (`edu.insertCode`/`edu.updateCode`; repair on request with `edu.check`/`edu.refresh` and a GUI notice). Phase 0 closed: P0.1–P0.8 done. Upstream synced (68caaba7). Carriers: tagged picture first (D-022),
`ShapeKind::Extension` later as a complement (D-024, Phase 4b). Fonts deferred (D-025, Phase 4c).
Windows cross-build verified (D-023). WSL → Windows runner rules recorded (D-026). The author's
user `~/.config/deckcraft-edu/tools.toml` holds 6 Python envs (3 Windows, 3 WSL) and 2 runners.

## In progress
**Phase 6c (author 2026-12-23: "procedi riducendo le decisioni interattive")** — D-092–D-097,
ROADMAP B1–B14, one checkpoint each. Sources (read only): `/home/carlo/Didattica/Classroom25_30/Documents/chapters`
(newer) and `/mnt/wsl/homes/carlo/Didattica/PerceptionML/Lessons` (older); macros in
`…/Classroom25_30/Documents/macro/*.rb`, styles in `…/Documents/styles`. Output library:
`~/edu-preview/library/classroom` (old outputs removed 2026-12-23 at the author's request).
- [x] B1 backslashes in AsciiMath · [x] B2 wheel never turns slides · [x] B3 text size
- [x] B4 notes parser `edu-export::notes` + `model::Book` (headings, placements, refs, numbering, divs)
- [x] B5 PDF writer on the model · [x] B6 HTML writer · [x] B7 Word writer (`craft-docx`)
- [x] B8 `edu.exportBook`, `edu.exportLibraryBook` + menus (Lesson as Book…, Library as Book…, Book Language)
- [x] B9 newer macros (arrow, clsstyle; pycode/runcode already read; smartspan/wstyle unused) · [x] B10 chapters → notes (D-098)
- [x] B11 `course.toml` + `edu.importCourse` · [x] B12 `[aliases]` envs
- [x] B13 build `classroom` library, docs, sample runs (Linux + Windows/WSL) (D-099) · [~] B14 GUI checks of B2/B3/B8 done; panes visual pass and grown-text overflow open
Scratch: `/tmp/edux/scripts/overlap.py` maps new lessons to old ones by pictures/titles.

**Feedback 2026-12-23b (author, testing the books and the show)**, one checkpoint each (ROADMAP B15–B20):
- [x] B15 formulas: LaTeX written as `[stem]`/AsciiMath (`\begin{pmatrix}`…) is read as LaTeX (edu-math), `[stem, latexmath]` imports as LaTeX
- [x] B16 book code: PDF splits text and listings across pages; HTML and Word colour code like the slides
- [x] B17 docs pages: a docs provider without a Default Python falls back to an env that can serve it
- [x] B18 show console: Play button goes with the console; scrollback (200 lines, setting); Stop and env switch beside Play
- [x] B19 Lessons: compact tree; Open Lessons on the start screen; double click opens the first slide
- [x] B20 rebuild the classroom library and books, previews (Windows exe waiting as `deckcraft.exe.new`: swap once the author closes DeckCraft)
**Request 2026-12-23c (author)**, in this order, one checkpoint each (ROADMAP B22–B30):
- [x] B22 matplotlib figures in the show: move, resize and close handles
- [x] B23 links (WSL symlink / Windows junction) to the course's media and example folders so demos find them (`[[link]]` + `link = true` in the classroom course.toml; re-import added 15 links; still missing in the sources themselves: CV_7 `labels.txt`, `../../imgs/imAnaContours3.png`)
- [x] B24 optional current/total slide indicator at the bottom (setting)
- [x] B25 setting: maximum open presentations (0 = no limit; oldest closed first, FIFO)
- [x] B26 course slide template among DeckCraft's default templates (user `templates` folders, D-107; `~/.config/deckcraft-edu/templates/Lezione Computer Vision.deckcraft`, source `/tmp/edux/tpl`)
- [x] B27 feature presentation of DeckCraft Edu (`~/edu-preview/demo/DeckCraft Edu - Funzionalità.deckcraft`, 15 slides, Italian; script `feature-deck-build.py` beside it)
- [x] B28 ROADMAP reorganised: open items last, by method and complexity
- [ ] B29 previews rebuilt with stripped executables (Windows swap after the author closes DeckCraft)
- [x] B21 show: a block run again after its console ran it with the built-in Python runner failed ("no runner python (built in)"); the show's Lessons panel uses the pane's compact tree

**Feedback 2026-12-23 (author)**, one checkpoint each:
- [x] Source fields of the Edu panes capped at 40% of the window (e0552ded)
- [x] Default Python wins over a deck's Python runner; activated PATH (41325d84)
- [x] cvhelp/pyhelp/pydoc looked up on import with the Default Python (e910d92e)
- [x] SVG pictures draw their text and embedded raster images (seam S2: craft-svg `tree-render`,
  fonts from `FontDb::global()` through a usvg `FontResolver`, data-URL images within limits);
  seen on 2.03 slides 7, 9, 10 (PowerPoint-exported SVGs)
- [x] AsciiDoc import: 16:9 slides option (reveal.js keeps the nominal canvas centred and lets
  the background fill a wider screen); then re-import all-lessons and lib-out, rebuild previews
- [x] Lesson library: `edu-library`, Lessons pane, show panel (Ctrl+L), launch → `.deckcraft` (D-091)
- [x] Superseded by the `classroom` library (Phase 6c B13); `all-lessons*`, `lib-src`, `lib-out`, `adoc-demo` removed
**Feedback 7 + Phase 6b (author 2026-12-22, D-082–D-084)**, in this order, one checkpoint each:
- [x] a. UX29 show console strip: move / resize / close, put back at the show's end (`edu-ui/src/show_console.rs`)
- [x] b. UX30 docs pane: controls on top, preview max height + scroll, editable preview inserted as edited
- [x] c. UX31 diagram templates (`edu-diagram/src/templates.rs` + two-level select in `diag_pane.rs`)
- [x] d. L0 AsciiDoc import: `crates/edu-adoc` (parse → plan → commands), `edu.importAsciidoc`,
  `edu.importAsciidocFolder`, menu entry; try on `/mnt/wsl/homes/carlo/Didattica/PerceptionML/Lessons`
  (read only, the author's material; output to `/tmp/educheck/adoc-out`)
- [x] d2. L0b style-aware import (D-085): pre/css/flow, code `fit`, Markdown `align`/`color`
- [x] e. UX32 figures: every PNG of a run, Insert Figure (2026-12-23)
- [x] f. P6.3 PDF chapters (D-082), first version (2026-12-23)
Nothing half-done. Previews at 78ee3ee8 in `~/edu-preview` (see Next action); the preview recipe:
- [x] a. `check.sh --full` passed (8 steps); linux, windows (`build-windows.sh`), web (trunk) copied
- [x] b. demo deck: 14 slides in the generator (13 formulas, 14 AsciiMath), `/tmp/educheck/gen/gen_demo.py`
- [x] c. `config/tools-windows.toml` (→ `%APPDATA%\deckcraft-edu\tools.toml`), `config/tools-linux.toml`
  (+ `config/xdg/` to try without touching the user's file); `demo/README.txt` explains both
Phase 3 (author: do all of Phase 3, showcase deck first; LaTeX deferred, D-045):
- [x] P3.0 Showcase deck `edu/examples/showcase.cmds` (+ `src/lesson.py`); `edu/examples/build-demo.sh --open`
  builds `target/edu-demo/` and opens it. Grow it at every step (replace the placeholder slide).
- [x] P3.1 Typst blocked by the licence allowlist (D-046); author: Markdown first, math engine later (D-047).
- [x] P3.2 `crates/edu-markdown` (parse → layout → kind → commands), registered by `edu-app`;
  showcase slide 6. Formulas drawn as source and reported.
- [x] P3.3 → UX26 math engine (D-074, D-077).
- [x] P3.3b AsciiMath translator, markers, math fences, `math` setting (D-078).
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
**2026-12-23 (Phase 6c):** B1–B13 done. Library: `~/edu-preview/library/classroom` (72 decks,
2805 slides; `course.toml` from `/tmp/edux/scripts/make_course.py`; rebuild: delete decks, run
`deckcraft-cli run --cmd 'edu.importCourse={"manifest":".../course.toml","target":".../classroom","attributes":{"mystyle":""}}'`).
Books in `~/edu-preview/library/classroom-books` (CV_3, CV_4, OS_1 it/en, Drones: html/pdf/docx;
`02.Vision.html` library book). `edu.libraryOpen` now remembers `classroom`. Proposed aliases for
the author's tools.toml (not written): opencv = [winmambadevel, wsl_med], keras = [wsl_keras_jax,
wsl_pytorch39], torch = [wsl_pytorch39], medical = [wsl_med]; tried in `/tmp/edux/xdg`.
B14 GUI checks (2026-12-23, app on WSLg, control port): Import/Export shows Lesson as Book…,
Library as Book…, Book Language ▸ (MenuItemRadio, `toggled` follows the choice); in the show the
wheel leaves the slide (3 → 3), Right and a click turn it, and with "Wheel Turns Slides" on the
wheel turns it (setting put back off); Ctrl+] over md#1 grows the text. **Open:** grown Markdown
overflows its box onto the footer instead of scrolling inside it (CV_3 slide 2) — next action;
then the panes visual pass. Previews rebuilt at f77ca5b4 (linux, windows — starts, checked by
PID —, web). The author's tools.toml has the `[aliases]` (author OK 2026-12-23): CV_2's cv2 block
runs in winmambadevel through interop (exit 0).

**2026-12-23 (overnight, autonomous) — waiting for the author's feedback.** Done and committed:
fields cap, Default Python over deck runners + activated PATH, SVG text/photos (S2), cvhelp import,
16:9 import, lesson library L1–L3 (Lessons pane, show panel Ctrl+L, launch → `.deckcraft`,
`library.toml`), UX32 figures, P6.3 book PDF (first version), links in the show. Previews rebuilt
at 2b6ece20 (`~/edu-preview`, README "New in this build"); libraries re-imported
(`all-lessons`, `all-lessons-16x9`, `lib-out`, `adoc-demo`) with docs from the Windows devel env.
Next (author to choose): P4d live frames (cv2.imshow in the slide; needs a transport decision),
L4 start page, P4.7, UX13; book PDF follow-ups (figure numbers, bookmark per heading via a seam).
Ask the author: if cv2 is still missing with winmambadevel ticked, the console's first line
(`$ …python.exe …`).

**2026-12-22, latest (previews at d9e52cb6):** L0c (D-086): built-in Python runner on an environment, web pictures
downloaded on import; whole course in `~/edu-preview/library/all-lessons`. Waiting for the
author's judgement; then e. UX32, f. P6.3, L1–L3.

**2026-12-22, newest:** L0b style-aware AsciiDoc import done (D-085); previews in `~/edu-preview` at 87fafcc2. Sample decks for the author
to judge in `~/edu-preview/adoc-demo/` (1.03, 2.04, 2.05 beside the lesson copies, reveal.js
screenshots and renders in `compare/`). Wait for the author's judgement on fidelity; then e. UX32,
f. P6.3, L1–L3. Helper: `/tmp/educheck/imp.sh LESSON_REL NAME` (copy in `/tmp/educheck/pml`).

**2026-12-22, latest (971ad455; previews at 0f81c04f, sample library in ~/edu-preview/library):** UX29–UX31 and L0 AsciiDoc import done. Next, in order:
e. UX32 figures (every PNG of a run to `fig#n`, `fig#n.2`…; Insert Figure), f. P6.3 PDF chapters
(D-082), then L1–L3 (library tree, `edu-library`, Go To). A sample library imported from a copy
of the author's lessons: `/tmp/educheck/lib-src` → `/tmp/educheck/lib-out` (33 decks).

**2026-12-22, current:** previews in `~/edu-preview` at **b3d6f605** (lesson web page and folder, docs providers, console announcements; before: e1f54341 crash fix, AsciiMath slide 14,
systems of equations; `demo/README.txt` updated); the author tests them and collects feedback.
Everything up to b3d6f605 is in the preview.
0. Preview recipe: `git -C /tmp/educheck/wt checkout --detach <HEAD>` then `/tmp/educheck/rebuild-all.sh`
   (rm-before-cp; demo generator `/tmp/educheck/gen/gen_demo.py`, `DEMO_DECK=…` writes elsewhere
   for a test); update "New in this build" in `~/edu-preview/demo/README.txt`.
1b. **P6.2 first part done** (D-080): `edu.exportLessonHtml`. Left for later: run/launch buttons
   (P4.7). Link targets done.
2. Phase 6: **P6.1 done** (`edu-export`: `edu.lessonModel`, `edu.exportLessonFolder`, Import/Export ▸
   Lesson Folder…, D-079). P6.3 decided by the author (D-082), planned as step f above. P6.2 first part done (see 1b); the original plan was (static site from the lesson model:
   slides as SVG/PNG via upstream export, notes as text, code blocks as highlighted HTML with copy
   buttons; run buttons only with P4.7). UX13 (kroki choice) needs the author.
2b. **P4.7 `edu-runner`: design proposal D-081 waits for the author** (polling vs WebSocket, deck
   tools over the web, serving lesson pages). Don't start coding it before the answer.
3. Upstream sync: last 2026-12-21 (`UPSTREAM_SYNC`), next due by 2027-01-04.
4. Open follow-ups: (`show_code` Enter checked 2026-12-23: works) upstream report texts (kept for the final to-do list, not filed: author
   2026-12-21); presenter-window buttons bypass interactive highlights (D-040); Phase
   4b carrier question stays open until P5.7; `git worktree remove /tmp/educheck/wt` when done.
GUI check recipe: `(XDG_CONFIG_HOME=/tmp/educheck/cfg ./target/release/deckcraft --control 7990
--control-token-file /tmp/educheck/tok > app.log 2>&1 & echo $! > app.pid)`, then
`deckcraft-cli app --port 7990 --control-token-file /tmp/educheck/tok <command> '{…}'`
(`--method ui.screenshot|ui.accessTree|ui.click|ui.key {"key":"J","ctrl":true}|ui.type`); stop
with `kill $(cat app.pid)`. One request is one frame.

## Pending decisions / blockers
- O1 product name (not blocking). O6 HTML views (optional wish, not scheduled). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
