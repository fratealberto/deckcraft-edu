# ROADMAP

> Tick tasks as they are done (`[x]`), add an ID reference to new tasks, keep phases in order.
> Requirement IDs (F*, C*) refer to [../docs/VISION.md](../docs/VISION.md).

## Phase 0 — Setup and upstream study
- [x] P0.1 Fork, run `bootstrap.sh`, kit committed on `edu/main`
- [x] P0.2 Desktop app runs under WSLg; CLI smoke render OK; `cargo xtask wasm` OK
- [x] P0.3 VS Code Remote-WSL with the Claude Code and rust-analyzer extensions installed in WSL; `/edu-resume` works
- [x] P0.4 Read upstream `docs/architecture.md`, `AGENTS.md`, `docs/file-format-parity.md`, `docs/control-protocol.md`
- [x] P0.5 Fill the *Upstream map* in `ARCHITECTURE.md` (ShapeKind, render pictures/SVG, format, pptx tags/svgBlip, command registry, panels, theme tokens, layers)
- [x] P0.6 Refine seams S1–S6 in `SEAMS.md` with exact files; decide O2
- [x] P0.7 Verify the Windows build from WSL (`edu/scripts/build-windows.sh`, gnu target; try `cargo xwin` if it fails); decide O4
- [x] P0.8 Verify WSL interop for runners (D-026): start Windows `python.exe` from WSL with a webcam demo, check stdout streaming (`-u`), Stop (process tree), cwd on the Linux file system, conda env DLL paths

## Phase 1 — Proof of concept: tagged-picture element (C1, C3, F1, F9; D-022)
- [x] P1.1 Seam S6 (part): `edu-core` crate in workspace and layers (empty crate with docs header)
- [x] P1.2 Seam S1: `PictureFill.svg` + media walker; model/format round-trip test (old files still load)
- [x] P1.3 Seam S2: draw SVG pictures through craft-svg; render test (SVG picture is drawn, not the missing box); check WASM
- [x] P1.4 Seam S3: PPTX round-trip of `svgBlip`; test
- [x] P1.5 `edu-core`: envelope, `EDU_*` tag codec, `ExtensionKind` trait and registry, element detection and re-validation, fallback (SVG + PNG) helpers
- [x] P1.6 Seam S4: command registration hook; `edu-code`: inline code → own lexer (D-031) → SVG/PNG fallback; command `edu.insertCode` (passes engine hostile-params tests); MCP test: `list_commands` shows it and `run_command` inserts a valid Edu element (headless reach, C2/AGENTS rule 14)
- [x] P1.6b Code window (`view`: size and first line, never stretched, D-033), line numbers, highlighted lines; command `edu.updateCode {id, …}` (re-renders at the given rect or the shape's current size)
- [x] P1.7 Round trips: `.deckcraft` and PPTX keep the tags and both fallbacks; manual check in PowerPoint (LibreOffice skipped: not installed on the author's machine); open an Edu deck in unmodified upstream DeckCraft
- [x] P1.8a Repair on request (D-034): `edu-core::repair`, crate `edu-app` with `edu.check` / `edu.refresh {ids?}`, GUI notice with a Repair action (seam S5a); repairs decks saved by upstream DeckCraft (lost SVG) and by PowerPoint (SVG-only pictures DeckCraft can't read)
- → P1.8c: moved to **Open work** at the end
- [x] P1.8 Seam S5 (D-035): Code Block pane (code, language, theme, font, size, line numbers, highlighted lines, first line; Apply/Insert) in crate `edu-ui`; context-menu item; redraw after any resize in the same undo step; slide-show overlay hook located (`show/ui.rs:208-223`). Scrollable overlay deferred to the overlay hooks (F1b/O7, F12)
- [x] P1.8b Decide O7 and plan code walkthrough steps (F1b): decided (b), implemented as P2.6d (D-040)
- [x] P1.9 Demo deck in `edu/examples/` (`code-blocks.cmds`, `build-demo.sh` builds .deckcraft/.pptx/PNGs); draft upstream proposal for S1–S5 in `edu/docs/UPSTREAM_PROPOSAL.md` (not sent)

## Phase 2 — File-backed code and editing (F2, F3, F8)
- [x] P2.1 Region parser (VS Code / generic / Asciidoctor) + symbol extraction (Python) + tests
- [x] P2.2 Resolution cascade (path → relink by name → snapshot), status in the Code Block pane and `edu.sourceStatus`, File / Part fields (D-036)
- [x] P2.3 Drift detection (sha256) + `edu.refreshSource {ids?, force?}`; slide edits protected
- [x] P2.4 In-place editor overlay (craft `TextField` + own lexer colours; S5 `canvas` hook; D-037)
- [x] P2.5 Write-back with diff preview (own line diff), permission and staleness checks (D-038)
- [x] P2.6 Full style model (wrap, theme from deck tokens) + deck-level style presets; scroll x/y moved to F1b/F12 overlays
  - [x] P2.6a `style.wrap`
  - [x] P2.6b deck style presets (`EDU_SETTINGS`, D-039)
  - [x] P2.6c `theme: "deck"` from the deck theme colours + `edu.redraw` (D-041)
  - [x] P2.6d interactive highlights: one range per advance in the slide show (F1b, D-040)

## Phase 3 — Markdown and math (F7, F8)
- [x] P3.0 Showcase deck (`edu/examples/showcase.cmds`) + `build-demo.sh --open`, grown at each step so the author can follow progress in the GUI
- [x] P3.1 Typst evaluated: blocked by the licence allowlist (D-046); the math engine is chosen later (D-047)
- [x] P3.2 `edu-markdown`: pulldown-cmark → own column layout → SVG (headings, lists, task boxes, code with our highlighter, tables, quotes); `edu.insertMarkdown` / `edu.updateMarkdown` (D-047)
- [x] P3.3 (→ UX26, D-074) Math engine: inline and display math, per-formula errors
- [x] P3.3b AsciiMath (F7a, D-043, D-078): translator to Typst math; markers `asciimath:[…]` / `latexmath:[…]` / `typstmath:[…]` / `stem:[…]`, fenced ```` ```asciimath|latexmath|typstmath|math ````, element/preset `math` setting
- [x] P3.4 Editing overlay (Markdown source on the slide) + Markdown Text pane (font, size, code theme, preset); resize reflows
- [x] P3.6 Edu ribbon tab (F14, D-049): seam S5 grows `ribbon_tab`; Insert / Panes / Elements groups
- [x] P3.7 Reindent (F1c, D-050): `edu_code::indent`, `edu.reindentCode`, Reindent button in the Code Block pane
- [x] P3.8 Edu tab buttons icon-only with hover label (D-059); "Panes" drop-down if a group still overflows at 1440 px
- [x] P3.5 `edu.diagram`: external renderers (Kroki URL list, local CLI), cached SVG with labels as outlines, editing overlay, Diagram pane (D-048)

## Phase 4 — Tools and execution (F4, F5, C5)
- [x] P4.1 `edu-tools`: `tools.toml` model with `toml_edit`, user config path, placeholders, environments
- [x] P4.2 In-app tools editor panel (add/edit/test runners and environments; D-055; renderers still in the file)
- [x] P4.3 Embedded copy in deck + trust/import dialog (D-056)
- [x] P4.3b Deck tools usable without a global entry or `tools.toml` (D-059): user entry wins; first use shows the commands → Use the Deck's Tools / Also Copy to My Tools / Cancel
- [x] P4.4 Process runner (desktop only): streaming output, stdin, timeout, stop; WSL ↔ Windows interop (path translation, process-tree stop via Windows PID, `WSLENV`, CRLF; D-026); keep a process registry owned by elements (F5d later)
- [x] P4.5 `edu.console` element + Run button on `edu.code`
- [x] P4.5b Run diagnostics on screen (F5e), first part: exit code/signal, command used, error line of the code, Run again (D-053); the failing line is marked in the block (editor and show)
- [x] P4.5c Interactive console in the slide show (F5f; D-057; Ctrl+J): context-menu/keyboard entry, REPL of a `tools.toml` runtime with its start-up commands, panel/overlay, stops with the show
- [x] P4.5d Console toggle in the show's control bar (D-059; S5 `show_bar`); console minimisable
- [x] P4.6 `edu.launch` element (demo programs, args, cwd, single instance, Stop; D-054)
- [x] P4.6b Launch output and input in the show console: `console` field of `edu.launch` (D-059)
- → P4.7: moved to **Open work** at the end

## Phase 4d — Live demos (F12, F5d; D-027) — start only after the first demonstrator (P1.9) is stable and P4.4 exists
- → P4d.1: moved to **Open work** at the end
- → P4d.2: moved to **Open work** at the end
- → P4d.3: moved to **Open work** at the end
- → P4d.4: moved to **Open work** at the end

## Phase 4b — Native extension carrier (D-024; before doc bundle import: bundles live in the deck, D-059)
- → P4b.1: moved to **Open work** at the end
- → P4b.2: moved to **Open work** at the end
- → P4b.3: moved to **Open work** at the end
- → P4b.4: moved to **Open work** at the end

## Phase 4c — Embedded fonts (D-025; only after Phases 1, 2 and 4)
- → P4c.1: moved to **Open work** at the end
- → P4c.2: moved to **Open work** at the end

## Preview feedback — Windows test build (author, 2026-12-21)
- [x] UX1 (2026-12-21: craft-libs `keys_of` keeps Tab *or* the arrows; Edu fields no longer set `tab_inserts`; workaround only, see the final to-do list) **Bug:** arrow keys do not move the cursor inside the code editor; same in the Markdown editor (find which layer takes them: canvas nudge keys, ribbon, `Session::key`)
- [x] UX2 (2026-12-21) Code Block pane: **Runner** and **Environment** choosers listing the `tools.toml` and deck entries (Tools pane list), saved as the payload's `runner`/`env` (FORMATS §1), so different programs run with different interpreters
- [x] UX3 **Browse…** (folder icon) beside every path field: code File, launch Program file (both kept relative to the deck), Docsets folder, Documentation folder, Tools pane Interpreter/Program/Working folder; through `craft::host` files (`edu-ui/src/browse.rs`)
- [x] UX4 (2026-12-21; also Markdown, Diagram, Launch panes: craft `FieldGroup`) Code Block pane layout: labels and options aligned in one label column, consistent widths
- [x] UX5 (2026-12-21; Diagram source too) Code field with no side label (full pane width) and a semi-transparent placeholder ("Type or paste code") while empty; accessible name kept. Same for the Markdown pane's text field
- [x] UX6 (2026-12-21; Markdown too, with "The theme's fonts" first) Font picker for the code font (reuse upstream's font list/dialog; monospace fonts first)
- [x] UX7 Context menu on a text box / Markdown / code element: convert text or Markdown ↔ code block (text kept, undoable)
- [x] UX8 Tools menu **Import Tools from File…**: read an external `tools.toml` and embed its entries in the deck (deck copy only, never the user's file); show the commands first (C5)
- [x] UX10 Launch button: run **a code block of the current slide** (chosen in the Launch pane; its runner/env, its text as the program) besides an external file (F5b)
- [x] UX11 Launch pane: **Browse…** for the program file (UX3)
- [x] UX12 Edu tab: large buttons (icon over label) that shrink only when the window is too narrow (author 2026-12-21; supersedes D-059 icon-only)
- → UX13: moved to **Open work** at the end
- [x] UX9 Complete `tools.toml` example: Windows and WSL envs, runners, docsets folder, renderers online (Kroki) and installed (Graphviz, PlantUML) → `edu/templates/tools.full.example.toml`


## Preview feedback 2 (author, 2026-12-21 evening)
- [x] UX14 Docsets folder: status always "0 docsets", Import list not refreshed after Save (+ **Refresh Lists**); docset pages from the author's real docsets (numpydoc parameters, signature language, `printf` ranking); Runner/Environment lists include trusted deck tools; Import section shows its steps
- [x] UX15 (2026-12-21, `edu-ui/src/tabs.rs`) One **Edu pane with tabs** (Code, Markdown, Diagram, Console, Launch, Documentation, Tools); the selected Edu element brings its tab forward; double-click opens it (F14b, D-065)
- [x] UX16 (2026-12-21, `edu-core/src/label.rs`, `edu-ui/src/labels.rs`, `console_pane.rs`) **Labels**: shape names `code#1`, `md#1`… given at insert (unique), a tag over the selected element in the editor, a **Label** field in each tab (`shape.rename`); console / launch / figure pick their code block **by label** (F14c, D-066)
- [x] UX17 (2026-12-21) Code-block palettes: Solarized light/dark and light/dark per hue (blue, green, amber, violet, rose), contrast-checked (F8b, D-067)
- [x] UX18 (2026-12-21; seam S5 `root` hook, `edu-ui/src/look.rs`, themes embedded instead of installed) Edu application themes (theme files in several hues, rounder, compact, stronger accents) and a theme/density choice (F8b, D-067)
- [x] UX18b Edu panes in titled, collapsible groups (egui-gallery-like grouping); the seven tabs fit one row
- [x] UX19 Figures from code: linked `fig#n` picture (as built: tagged plain picture, D-068), runner `figures = true`, matplotlib capture through `EDU_FIGURES` and `MPLBACKEND=Agg` + a `plt.show` hook; newest figure into the linked element after each run (F5g, D-068)
- [x] UX20 (= P5.6, moved up by the author; as built: a format bar over the selection, D-069) mini-editor (colour, font, format) on a text selection in Markdown and documentation elements
- Windows note: the Windows app reads `%APPDATA%\deckcraft-edu\tools.toml`, separate from WSL's `~/.config/deckcraft-edu/tools.toml` (README).
## Preview feedback 3 (author, 2026-12-22)
- [x] UX21 (2026-12-22; `edu-console/src/trust.rs`, `edu-ui/src/trust_bar.rs`, craft `Notice` bar; the bar is also the editor's ask, the show keeps `repl::ask_trust`; Embed keeps the deck's entries the user lacks) Deck tools trust like Office macros: message bar on open with the commands and **Enable**; trust remembered per deck-copy hash in `trust.json` beside `tools.toml` (nothing written to `tools.toml`); setting "Remember trusted presentations" and **Forget Trusted Presentations**; Run Code in the editor asks too (F4c, D-070)
- [x] UX22 (2026-12-22; `edu-ui/src/show_code.rs`; as built: originals restored at the show's end, the bar re-applies, D-071) Edit and re-run code blocks in the show: click (or Tab + Enter) opens an edit field on the block, Esc closes, Run control/key re-runs; console and figures update; keep-or-discard dialog when the show ends, temporary by default (F5h, D-071)

## Preview feedback 4 (author, 2026-12-22)
- [x] UX23 (2026-12-22; `show_code::run_badge`, `overlay::run_button`) Run buttons: ▶ on a code block in the show, Run beside the editor's on-slide field, ▶ run again on a console in the show (F5i, D-072)
- [x] UX24 (2026-12-22; `edu-ui/src/scroll.rs`; as built: no `edu.scrollElement`, the update commands take the position, the show scrolls the editor copy and puts it back at its end, D-072) Scroll bars: `edu.scrollElement` (code by lines, Markdown/docs by `view.scroll_pt`); editor bar + wheel (saved); show bar + wheel + keys after Tab (not saved) (F7b, D-072)

## Preview feedback 5 (author, 2026-12-22)
- [x] UX25 Run lifetime and Programs menu: runs stop at the show's end; code block `timeout_s` (0 = stop when the slide is left, N = at most N s); show bar **Programs** list with Stop per program (F5j, D-073)
- [x] UX26 Math engine `edu-math` (replaces P3.3): `MathEngine` trait, own engine for a Typst-math subset, external-tool hook (unused), Markdown/docs draw formulas, demo slide with formulas (F7d, D-074). Coverage target from the arXiv command frequencies (D-077)

## Preview feedback 6 (author, 2026-12-22)
- [x] UX27 (2026-12-22; `tab.rs`, `import_export.rs`, `edu-app/src/export.rs`; element export desktop only) Edu tab: **Settings** drop-down (Tools pane, theme, density, Check, Repair, Redraw, Label) and **Import/Export** drop-down (F14d, D-076)
- [x] UX28 (2026-12-22; `fields::size`) Code and Markdown panes: font picker, size with presets, grow/shrink like Home (F1d, D-075); label "Animate highlights"

## Preview feedback 7 (author, 2026-12-22)
- [x] UX29 (2026-12-22; `edu-ui/src/show_console.rs`; strip above the console, Close on its left) Show console created by a run (block without console): a strip to **move** it (drag, or arrows when focused), a grip to **resize** it (drag, or Shift+arrows), **Close** (hides it for the show); all put back at the show's end, like code edits (D-071, D-084)
- [x] UX30 (2026-12-22; `import_docs.rs`, `text` of `edu.importDocs`; field grows to 18 lines then scrolls; Undo Edits) Documentation pane import preview: **maximum height** with a scroll bar, **controls on top** (source, symbol, Import), and the imported page **editable before inserting** so the author cuts it where wanted (D-084)
- [x] UX31 (2026-12-22; `edu-diagram/src/templates.rs`, `edu.diagramTemplates`; 28 examples in 13 languages; not rendered here: no local renderer) Diagram pane: **Templates** select under the source, two levels (language ▸ example), our own example diagrams as a guide; choosing one replaces the source after a confirmation when it was edited (D-084)
- [x] UX32 (2026-12-23) Figures (matplotlib): **Insert Figure for this block** (editor: a `fig#n` placeholder picture linked to the selected block) and **several plots** — every figure of a run, in order, to the block's linked pictures (`fig#n`, `fig#n.2`, …), new ones beside the first (D-068 amended, D-084)
- [x] Copy button stays in the exported page (author, 2026-12-22)

## Phase 5 — Library documentation (F6)
- [x] P5.1 Freeze doc bundle v1 (FORMATS.md §4, with sections) with a sample bundle (`edu/examples/docs-sample`; provisional, D-058)
Reworked by the author 2026-12-21 (D-061): one imported page per element, stored as static
Markdown in the payload, so P5.2–P5.6 do not wait for Phase 4b. Order: Python source first.
- [x] P5.2 Normalisers in Rust (`edu-docs`): numpydoc/RST, Google, Doxygen (legacy `cvhelp` rules + OpenCV macro table), man/plain text → sectioned page; formulas LaTeX → Typst/AsciiMath where possible, else `$…$` kept; images → placeholder; tests from the legacy `cvhelp.py`/`pyhelp.py` behaviour
- [x] P5.3 (a, b, c done 2026-12-21; c = `[docs.providers]` commands + `normalize::man`, D-064) Sources and `edu.docsLookup {source, symbol}`: (a) Python introspection (small dumper script run with a `tools.toml` env; normalised in Rust); (b) Dash/Zeal docsets (both index schemas, `Documents/` or `tarix.tgz` with a page cache; HTML → Markdown: generic anchor block + Doxygen, Sphinx, cppreference rules); (c) command with `{symbol}` (man sections). Bundle read/check, search and excerpts already done (D-058)
- [x] P5.4 (2026-12-21: kind, highlight, `edu.insertDocs`, `edu.importDocs`, `edu.docsReimport`, Documentation pane import + reimport, Edu tab button, context menu; docset symbols suggested while typing; Python needs the exact name, D-063) `edu.docs` element (reuses `edu-markdown`): payload `text`/`origin`/`highlight`/`view`; `edu.docsInsert`, `edu.docsReimport` (diff + confirm); **Import Documentation** action (Edu tab + element context menu): choose source, search with completion, preview, sections to keep, words to highlight
- [x] P5.5 (done as UX24, with code blocks) Scroll for `edu.docs` and `edu.markdown`: `view.scroll_pt`, `edu.scrollElement`; editor wheel on the selected element; show: wheel, ↑/↓/PgUp/PgDn after Tab, scroll bar, not saved
- [x] P5.6 (done as UX20) Simplified WYSIWYG for `edu.docs` and `edu.markdown`: context menu on a selection in the on-slide field → colour (theme colours), font, bold/italic/underline/strike/code/highlight, written as Markdown markup (D-061)
- → P5.7: moved to **Open work** at the end

## Phase 6 — Lesson export (F10)
- [x] P6.1 Lesson model (slides + notes → chapters) + lesson-folder packaging (F11): `edu-export`, `edu.lessonModel`, `edu.exportLessonFolder`, Import/Export ▸ Lesson Folder… (D-079)
- → P6.2: moved to **Open work** at the end
- [x] P6.3 (2026-12-23; not yet: per-chapter figure numbering, a bookmark per heading — one per page now) PDF chapters (author's design 2026-12-22, D-082): section-header slide → level 1, slide title → level 2; notes paragraphs citing labels get the cited element at their end; no citation → slide picture then notes; bookmarks, per-chapter figure numbering; own layout written through upstream `pdf` (Typst ruled out, D-046)
- → P6.4: moved to **Open work** at the end
- → P6.5: moved to **Open work** at the end
- → P6.6: moved to **Open work** at the end

## Phase 6b — Lesson library (F11b; later, after Phase 6; open question O8)
- [x] L0 (2026-12-22; first version; diagrams kept as source, pictures copied into the deck, docs as placeholders) **AsciiDoc import** (F11c, D-083): `edu-adoc` crate (own subset parser, no dependency), `edu.importAsciidoc {path}` → a new deck; `edu.importAsciidocFolder {source, target}` → a mirrored folder of `.deckcraft` decks; Import/Export ▸ AsciiDoc Lesson…; tried on the author's PerceptionML lessons
- [x] L0c (2026-12-22) Pictures on the web downloaded on import; built-in Python runner on an environment (D-086); the whole PerceptionML course imported for the author
- [x] L0b (2026-12-22) **Style-aware import** (D-085): preprocessor (includes, attributes, `ifdef`, `.asciidoctorconfig`), CSS roles and reveal.js theme, flow layout on the nominal canvas, shrink-to-fit slides; code block `fit` option, Markdown `align`/`color`
- [x] L1 (2026-12-23, D-091, FORMATS §7; home page and contents index → L4) Tree (D-062): no `library.toml` → everything under the root; **Save Library Tree** writes the full tree as `library.toml` (then edited by hand, wins when present). Still to decide: home page, contents index
- [x] L2 (2026-12-23, D-091; `edu.librarySearch` too; Edu elements not listed yet) Library model in a new `edu-library` crate: scan the root (course → topic → lesson order), per-deck contents (slide titles, sections, Edu elements), relative paths only; headless commands (`edu.libraryOpen`, `edu.libraryContents`, `edu.libraryGoTo`)
- [x] L3 (2026-12-23, D-091: Lessons pane + show panel, Ctrl+L; launch buttons open a `.deckcraft`) **Go To popup** (editor and slide show, keyboard-first): tree of presentations from the root, search, a deck's contents, jump to a slide (opens the other deck when needed)
- [~] L4 Library home page: desktop start view done (Lessons on Home, B19); web build start page → Open work W5 (L4b)
- [x] L5 (2026-12-23: course assets copied or linked, D-094, D-105) Example code and data folders (images, datasets) per lesson, used by code blocks and launch buttons with paths relative to the library

## Phase 6c — Integrated course and book export (F15, F11d, F7e; author 2026-12-23, D-092–D-097)
- [x] B1 AsciiMath `\name` and `\]` (D-097): `edu-math` translator; test
- [x] B2 Show: wheel/touchpad scroll never turns slides (D-096), setting `show_wheel_turns`
- [x] B3 Text size A−/A+ for documentation and Markdown (pane + show, D-096)
- [x] B4 Book notes parser → `book::Doc` model (D-092): headings, placements, references, numbering, `::: lang`/`::: speaker`
- [x] B5 PDF writer on the model (numbered captions, a bookmark per heading)
- [x] B6 HTML writer on the model (`index.html` + `media/`)
- [x] B7 Word writer on the model (`craft-docx`, D-093)
- [x] B8 `edu.exportBook {path, format, lang, scope}`; Import/Export ▸ Lesson as Book… / Library as Book…
- [x] B9 AsciiDoc import: newer extensions (`arrow`, `clsstyle`, `smartspan`, `wstyle`), `pycode` from the file
- [x] B10 AsciiDoc import: chapters merged into the notes in book syntax (alignment by pictures and titles; tables, code, formulas, extra pictures as Markdown)
- [x] B11 `course.toml` + `edu.importCourse` (assets and `pyexe` scripts copied, `library.toml` written) (D-094)
- [x] B12 `[aliases]` logical environments in `tools.toml` (D-095); deck env per lesson
- [x] B13 Build `~/edu-preview/library/classroom` from both folders; docs looked up; sample runs on Linux and Windows (WSL envs through `wsl.exe`)
- → B14: moved to **Open work** at the end
- [x] B15 Formulas: LaTeX in `[stem]` / AsciiMath read as LaTeX; `[stem, latexmath]` import
- [x] B16 Book code: PDF splits long text and listings across pages; HTML and Word colour code
- [x] B17 Docs pages: fallback env when no Default Python serves a provider
- [x] B18 Show console: Play goes with the console; scrollback setting; Stop and env switch beside Play
- [x] B19 Lessons: compact tree; Open Lessons on the start screen; double click opens the first slide
- [x] B20 Rebuild the classroom library and books; previews
- [x] B21 Built-in Python runner runs again from its console; show Lessons panel as the compact tree
- [x] B22 Show: move/resize/close handles on run figures (D-104)
- [x] B23 Links (symlink/junction) to course media and example folders (D-105)
- [x] B24 Optional slide number in the show (D-106)
- [x] B25 Most open presentations, oldest closed first (D-106)
- [x] B26 Your Templates: templates folders, New page and Home tiles, course template (D-107)
- [x] B27 Feature presentation of DeckCraft Edu (`~/edu-preview/demo/`, Italian)
- [x] B28 ROADMAP: open work gathered at the end, by method and complexity
- [x] B29 Previews rebuilt at 7eb21532, executables stripped, templates beside them

## Phase 7 — Upstream contribution
- → P7.1: moved to **Open work** at the end
- → P7.2: moved to **Open work** at the end

## Final to-do list (after the first complete version)
- → Upstream reports and workaround re-tests: moved to **Open work** (W9: R1, R2)
- [x] ~~LaTeX math notation (F7c, D-045) via mitex~~ superseded: LaTeX is read by the own engine (D-074, D-077) and named with `latexmath:[…]` / ```` ```latexmath ```` / ```` ```math ```` (D-078)

## Backlog (not scheduled)
Optional wishes with a pending decision: HTML views (F13, O6) ·
Import of legacy AsciiDoc lessons (custom macros → Edu elements) · bilingual decks IT/EN ·
smart navigation (LSP/tree-sitter) · remote Jupyter kernel runner · debugging (DAP) · nightly CI

## Open work — by method and complexity (B28, 2026-12-23)
> Everything still to do, gathered here; the phases above keep their history. Groups go from the
> cheapest, self-contained work to the work that needs new services, seams in the model or the
> author's decisions. Inside a group, simplest first.

### W1 — Polish and small fixes (Edu crates only, no new design)
- [ ] B14 Panes: finish the visual pass (spacing, headings, field widths) across the Edu tabs; screenshots + access tree
- [ ] W1.1 Grown Markdown text (Ctrl+]) overflows its box: grow or shrink the box with the text
- [ ] W1.2 `edu-math`: `\xrightarrow` and the other extensible arrows (seen in CV_3)
- [ ] W1.3 Slide number in the show: contrast check against light and dark slides (4.5:1)
- [ ] UX13 Diagram pane: choose where a diagram is drawn — the local renderer of `tools.toml` when there is one, or kroki.io beside it (the source is sent online, so the choice is shown) (author 2026-12-21, later)

### W2 — Checks on a real Windows machine (no code until something fails)
- [ ] W2.1 Links on native Windows: `symlink_dir` without Developer Mode falls back to a junction (`mklink /J`); a library on a Windows drive
- [ ] W2.2 Your Templates beside `deckcraft.exe` in the portable folder
- [ ] W2.3 Most Open Presentations with the author's usual set of lessons

### W3 — Fonts (licences first, then code)
- [ ] P4c.1 ~~Clone `storytold/craft-fonts` beside the repo~~ (done 2026-12-20, D-025 amendment); check licences (upstream `standards/licences.md`)
- [ ] P4c.2 Monospace fonts for code elements from craft-fonts; check WASM size; compare renders with/without

### W4 — Export completion (existing writers, medium)
- [ ] P6.4 Slide PDF with vector fallbacks (upstream `pdf`)
- [ ] P6.2 HTML export (highlight, copy, collapse; run/launch through `edu-runner`; optional Pyodide run) — **first part done** (D-080): `edu.exportLessonHtml`, one page with contents, slide pictures, notes with formulas, highlighted code with Copy, collapsible element text; still to do: run/launch buttons (needs P4.7); link targets done

### W5 — Local run service (new process, security review)
- [ ] P4.7 `edu-runner` service started by the user: serves the web build and the run API on 127.0.0.1, prints a URL with a token, only `tools.toml` runners (D-060); the web build also runs without it, with the local features disabled and explained
- [ ] L4b Web build start page (library home) on top of P4.7

### W6 — Web viewer (size work, then packaging)
- [ ] P6.5 Viewer-only WebAssembly build (F10b, D-062): show, slide list, Go To, scroll, code steps, copy; no editor, no PPTX/PDF writers; size-optimised (LTO, `opt-level = "z"`, wasm-opt); measure against today's 92 MB editor build
- [ ] P6.6 **Export as Single-File Viewer** (`.html`): generated glue inline, wasm gzip + base64 inflated with the browser's `DecompressionStream`, deck + used fonts only; opens from `file://` in Firefox, Chrome, Edge (checked by hand); run/launch buttons explain they need the desktop app or the server

### W7 — Live demos (measure first; processes and pipes)
- [ ] P4d.1 Measure the interop pipe: JPEG vs raw frames, throughput and camera-to-slide latency
- [ ] P4d.2 Python shim (`sitecustomize.py`): `cv2.imshow` → frames, PID message, exit on closed pipe
- [ ] P4d.3 `edu.live` element: overlay texture in editor and slide show; last frame as fallback
- [ ] P4d.4 Process registry and `lifetime` (`slide`/`show`/`manual`), grace period, stop escalation; stop all on show end, app exit and crash

### W8 — Native extension carrier (seams in the model; the largest change)
- [ ] P4b.1 Seam S7: `ShapeKind::Extension` + model tests
- [ ] P4b.2 Seam S8: media walker, hit test, render of the fallback
- [ ] P4b.3 Seam S9: PPTX export as tagged picture (+ kept parts), import back; round-trip tests
- [ ] P4b.4 `edu-core`: one element API over both carriers; rule for choosing the carrier (size/binary data)
- [ ] P5.7 Doc bundles (whole libraries, offline) stored in the deck — after Phase 4b (D-059)

### W9 — Upstream relations (each step needs the author's OK)
- [ ] R1 **Workaround re-tests** after each upstream sync or craft-libs `rev` move: if a fix landed, drop the workaround and re-test
  - UX1: try `.tab_inserts(true)` again in `overlay.rs`, `pane.rs`, `md_pane.rs`, `diag_pane.rs`; arrows and Tab must both work (control channel: type, ArrowLeft, type)
  - overlay Ctrl+Enter (`overlay.rs` module doc): the window's Play shortcut fires before a multi-line field sees the chord
- [ ] R2 **Upstream reports** (author 2026-12-21: none filed for now; workarounds only, until enough is known). Collect the issue texts, then ask the author:
  - craft-libs `text_adapter::keys_of`: a multi-line `TextField` with `tab_inserts` keeps Tab but loses the arrow keys (UX1; workaround: no `tab_inserts` in Edu fields)
  - craft-drawingml `blip_fill`: a picture with only `asvg:svgBlip` is dropped (P1.8c)
  - `.deckcraft` save keeps the media of deleted slides (a 4-slide deck cut from 43 slides stayed 20 MB; through `.pptx` 0.6 MB)
- [ ] P1.8c Report upstream (with the author's OK): craft-drawingml `blip_fill` drops a picture whose `a:blip` has only an `asvg:svgBlip` (no raster `r:embed`), as PowerPoint saves it; fix belongs in storytold/craft-libs
- [ ] P7.1 Issue/discussion with PoC demo
- [ ] P7.2 PR with seams S1–S5, if welcomed

### Author's material (not code)
- CV_7 demos name files missing in the sources too: `6.heatmap/labels.txt`, `findContours.py` → `../../imgs/imAnaContours3.png`
- Docs lookups that fail in the lessons themselves: CV_8 `cv2.AKAZE`, `cv2.BRISK_create`; DL_1.Capitolo `CascadeClassifier.DetectMultiScale`

