# LOG — session journal (append-only, newest at the bottom)

Entry format:
```
## YYYY-MM-DD — <short title>
- Done: …            (requirement/decision IDs)
- Why: …
- Open: …
- Next: …
```

## 2026-12-19 — Design discussion and project kit
- Done: analysed upstream (pure Rust, egui, vello_cpu, closed `ShapeKind`, `Opaque`/`raw_ext`
  round-trip, command registry, WASM build, rules that forbid JS and webviews). Agreed on requirements
  F1–F10 and constraints C1–C6. Recorded decisions D-001…D-012. Wrote the project kit: docs, progress
  files, scripts (bootstrap, sync, check), Claude Code skills, and a manual-only CI workflow.
- Why: allow work to proceed in short sessions and to absorb upstream updates with minimal merge effort.
- Open: O1 product name; O2 PPTX payload location / `svgBlip` support; O3 math renderer.
- Next: author runs DEVELOPER_GUIDE §A, then `/edu-resume` in the WSL clone (Phase 0).

## 2026-12-19 — Legacy toolchain review and scope refinements
- Done: reviewed the legacy Asciidoctor/reveal.js toolchain (`tools/`: Ruby macros pycode, cvhelp,
  pyhelp, pydoc, runcode, pyexe, wstyle, clsstyle, smartdiv/span, arrow, fignums; Python cvhelp.py,
  pyhelp.py, getFunctionLines.py, flaskServer.py, adoc2rjs.py, topdf.py; manage.sh). Added F4b, F5b,
  F5c, F7b, F11 and extended F2, F6, F8, F10. Decisions D-013…D-021. Replaced the Claude Code
  terminal setup with VS Code Remote-WSL + extension. Added DEVELOPER_GUIDE §G and `build-windows.sh`.
- Why: keep what worked in the legacy workflow (symbol extraction, Windows interpreters for the
  webcam, demo launch with Stop, doc excerpts, Kroki, reusable styles, figure numbering) and fix its
  weak points (0.0.0.0 server running arbitrary code, shell-string commands, post-export path rewriting,
  browser-based PDF).
- Open: O1–O4. Legacy AsciiDoc import and bilingual decks postponed (D-020).
- Next: unchanged. Author runs DEVELOPER_GUIDE §A, then `/edu-resume` in the WSL clone.

## 2026-12-19 — Bootstrap confirmed, upstream study (P0.1–P0.5)
- Done: confirmed the bootstrap (kit commit 8bedf934 on `edu/main`, desktop app runs under WSLg per
  the author). Read upstream architecture, file-format and control-protocol docs. Mapped model,
  format, render, pdf, pptx, engine registry, ui-egui panes/overlays/theme, layers and app entry
  points into the ARCHITECTURE.md *Upstream map*. Opened O5.
- Why: the Phase 1 seams depend on exact upstream touch points.
- Findings: no SVG drawing upstream (craft-svg available through craft-libs); craft-drawingml
  already reads and writes `svgBlip` but DeckCraft drops it; shape tags round-trip in `.deckcraft`
  and PPTX; shape `raw_ext` doesn't reach PPTX; an unknown `ShapeKind` makes a `.deckcraft` file
  unreadable by upstream builds; command registry, panes, dialogs, ribbon and overlays are closed lists.
- Open: O5 (carrier: new variant vs Picture + tags; proposal: tags). `/edu-sync` never run.
- Next: author decides O5; then D-022, P0.6 seams.

## 2026-12-19 — Upstream sync; D-022 carrier; seams refined (P0.6)
- Done: `/edu-sync` (first run): upstream unchanged at 68caaba7, sync recorded, quick checks pass.
  Author chose plan B: D-022 (Edu element = Picture + `EDU_*` shape tags), D-002 superseded, O2 and
  O5 closed. Rewrote ARCHITECTURE §2/§3/§6, FORMATS §1/§6, SEAMS S1–S6 with exact files and lines,
  Phase 1 tasks.
- Why: tags already round-trip in `.deckcraft` and PPTX and keep Edu decks readable by upstream.
- Findings: no upstream overlap with Edu features in this sync. `../craft-fonts` missing (builds
  without embedded fonts). Media referenced only from tags would be pruned: doc bundles need their
  own carrier (Phase 6).
- Next: P0.7 Windows build from WSL, then P0.8.

## 2026-12-19 — Windows toolchain removal script
- Done: `edu/scripts/remove-windows-toolchain.sh` removes the cross-build output, the `x86_64-pc-windows-gnu` Rust target and the mingw-w64 apt packages (by name, no autoremove; asks first). DEVELOPER_GUIDE §G updated.
- Why: author request, to clean up WSL after P0.7.
- Next: unchanged (P0.7 in progress by the author).
- Follow-up: the script now requires `--interactive` (confirm each step) or `--yes`; without arguments it prints its help.
- Follow-up: added `--dry-run` (prints the commands, changes nothing).

## 2026-12-19 — Windows build verified (P0.7)
- Done: the author cross-compiled `deckcraft.exe` in WSL with `build-windows.sh` (GNU target) and ran
  it on Windows. D-023, O4 closed, DEVELOPER_GUIDE §G updated.
- Open: Windows-specific details (icon, audio) not checked in depth.
- Next: P0.8 WSL interop for runners.

## 2026-12-19 — Both carriers planned; fonts deferred
- Done: D-024 (tagged picture first, `ShapeKind::Extension` later as complementary carrier, Phase 4b;
  seams S7–S9 planned), D-025 (craft-fonts only after Phases 1, 2, 4; Phase 4c). D-002/D-022 amended.
- Why: author judges tag limits relevant for large content; fonts don't affect Edu functionality.
- Next: P0.8 (unchanged).

## 2026-12-20 — WSL interop verified (P0.8); user tools.toml
- Done: tested from WSL the 6 Python envs of the author's legacy `getPythonPath()` (3 Windows,
  3 WSL micromamba): all start. Streaming with `-u` works (CRLF lines); Windows stdout is cp1252
  unless `PYTHONUTF8=1` is passed through `WSLENV`; killing the WSL side leaves Windows children
  alive (cleaned up with `taskkill /T /F`); cwd on the Linux file system works as `\\wsl.localhost\…`;
  env DLLs load without activation. Wrote the user's `~/.config/deckcraft-edu/tools.toml` (outside
  the repo). D-026; ARCHITECTURE §4, FORMATS §3 and the tools template updated.
- Why: runner design (P4.4) depends on these facts.
- Open: Windows PID discovery for Stop (P4.4).
- Note: the repo is reached through `/home/carlo/devel` → `/mnt/wsl/homes/carlo/devel` (symlink).
- Next: close Phase 0 with `check.sh --full`, then P1.1.
- Follow-up: webcam demo verified through Windows Python (window visible, author confirmed); Stop via
  `taskkill /T /F` releases the camera, which reopens at once. D-026 point 6.

## 2026-12-20 — Phase 0 closed; full gate
- Done: `check.sh --full`: fmt, clippy, layers, assets, wasm ok; 2 `ui-egui` tests fail only
  because `../craft-fonts` is absent (Hangul, U+2713). Recorded in STATUS as the known baseline.
- Next: P1.1 `edu-core` crate (seam S6).

## 2026-12-20 — Live video and process lifetime recorded (F12, F5d)
- Done: discussed with the author; F12 (live demo video in the slide) and F5d (process lifetime
  tied to the slide) added to VISION, Phase 4d to ROADMAP, outline design D-027, flow in ARCHITECTURE.
- Why: useful, not essential; scheduled after the first demonstrator is stable.
- Next: P1.1.

## 2026-12-20 — P1.1: edu-core crate
- Done: `crates/edu-core` (documented, no dependencies), layer L2 row in `xtask/src/layers.rs`
  (seam S6). `cargo xtask layers` ok (20 crates); `check.sh` ok (clippy, tests, wasm for edu-core).
- Why: first Edu crate, needed by P1.5.
- Note: the `[workspace.dependencies]` row was dropped: cargo warns about unused workspace
  dependencies; it is added when a crate depends on `edu-core`.
- Next: P1.2 seam S1 (`PictureFill.svg`).

## 2026-12-20 — HTML views recorded as an optional wish (F13, O6)
- Done: F13 (`edu.html`, link or HTML code in the slide) added to VISION as an optional wish;
  open question O6 lists the options (headless system browser image + open in browser; open only;
  internal engine, not preferred). Not scheduled: listed in the ROADMAP backlog. No webview (C2).
- Next: unchanged (P1.2 gate, then P1.3).

## 2026-12-20 — P1.2: PictureFill.svg (seam S1); craft-fonts cloned
- Done: `PictureFill.svg: Option<MediaId>` (absent from JSON when unset), reported by the media
  walker, cleared by Change Picture and Remove Background (D-028); PPTX convert maps it both ways
  (S3, partly). Tests: native round trip + absence (format), walker visit/rewrite (engine),
  Change Picture drops it (engine); `svg: None` added to one exhaustive upstream test literal.
  Cloned `storytold/craft-fonts` beside the repo (D-025 amendment, DEVELOPER_GUIDE §A2).
  `check.sh --full`: all 8 steps pass.
- Next: P1.3 seam S2 (draw SVG through craft-svg).

## 2026-12-20 — P1.3: SVG pictures (seam S2)
- Done: `crates/render/src/svg.rs` draws SVG pictures through craft-svg (bounded parse, resvg,
  `catch_unwind`), hooked into `images::decode_at` like metafiles; `paint::picture` draws `fill.svg`
  unless an artistic effect is shown (D-028). D-029 (limits, no text). LIBRARIES: craft-svg adopted.
  Tests: vectors at 3 scales, SVG preferred / raster with artistic effect, hostile files never panic.
  `check.sh --full`: all 8 steps pass, wasm included.
- Side effect: SVG files inserted with Insert > Picture now draw too (upstream showed the missing box).
- Next: P1.4 PPTX round trip of svgBlip.

## 2026-12-20 — P1.4: svgBlip round trip (seam S3)
- Done: `crates/pptx/tests/it/svg_blip.rs`: a picture with PNG + SVG exports one `.svg` media part
  and an `asvg:svgBlip`, and imports back with the same SVG bytes, a separate raster and its
  `EDU_KIND` tag. Checked that the test fails when the S3 mapping is removed.
- Finding: the full gate runs test binaries one after another (`cargo test`); `xtask ci` uses
  `cargo nextest` when installed, which would use the 16 cores much better.
- Next: P1.5 edu-core (envelope, tag codec, registry, fallback helpers).

## 2026-12-20 — P1.5a: element envelope and tag codec
- Done: `edu-core::element`: `Envelope {kind, version, data}`, `EDU_KIND`/`EDU_VERSION`/`EDU_PAYLOAD`
  constants, `is_element` (picture + `EDU_KIND`), `read` (payload authoritative; `Ok(None)` for
  non-elements, error for broken payloads), `write` (keeps other tags, never duplicates),
  `repair_tags` (payload wins). Deps: deckcraft-model, serde, serde_json, thiserror. 4 tests;
  `check.sh` ok incl. wasm.
- Next: P1.5b `ExtensionKind` registry; P1.5c needs the fallback-helper placement decision (D-030).

## 2026-12-20 — P1.5: edu-core registry and fallback; cargo-nextest
- Done: `edu-core` moved to L4 (D-030). Crate-wide `Error`. `registry`: `ExtensionKind` trait
  (kind, version, default migrate = current only, fallback) and a global registry. `fallback`:
  coloured text lines → SVG with text as paths (fonts: document_face, shape, outline) + PNG at
  2 px/pt through `deckcraft_render::rasterize_svg` (new pub re-export, seam S2). 10 tests.
  Installed `cargo-nextest`: the full gate now takes ~2 min (was ~5–6) and passes (2,512 tests).
- Next: P1.6 command registration hook (S4) and `edu-code`.

## 2026-12-20 — Headless reach of Edu commands
- Done: confirmed with the author that Edu actions must be usable from CLI and MCP (future AsciiDoc
  conversion). The MCP server already exposes `list_commands`/`run_command` over the live registry,
  so S4-registered commands need no MCP-specific work. Added an MCP acceptance check to P1.6 and a
  "Headless reach" note to ARCHITECTURE §4.

## 2026-12-20 — P1.6: edu.insertCode (seams S4, S6; own highlighter)
- Seam S4 (`crates/engine/src/cmd.rs`, `lib.rs`): `register_specs(fn() -> Vec<CommandSpec>)`; the
  providers are appended when the `OnceLock` registry is built; later calls return `Err` (tested).
- New crate `edu-code` (L6): `highlight` (own lexer, 11 languages, `light`/`dark` palettes with
  ≥ 4.5:1 contrast), `kind` (`CodeData` v1 with unknown keys preserved, `ExtensionKind` impl),
  `command` (`edu.insertCode`, headless, no menu place yet). 10 unit + 4 integration tests.
- syntect dropped: its bundled grammars (sublimehq/Packages) carry a licence outside the Craft
  allowlist; the author chose our own lexer (D-031). `edu-core::Error::Invalid` added.
- Seam S6: `edu-code` workspace dependency; `edu_code::register()` at the top of the desktop and CLI
  `main` and the web `start`.
- Checked by hand: `deckcraft-cli run --cmd edu.insertCode=…` exports the slide with coloured
  vector code; MCP `list_commands` lists it, `run_command` inserts it, `save_presentation` writes a
  deck that reopens with the three EDU_* tags.
- Found in craft-libs: `craft-markdown`, `craft-math`, `craft-latex` (candidates for F7/F10).
- `check.sh --full`: all 8 steps pass (2528 tests, wasm included), 4m14s.
- Refs: F1, C2, D-031, D-032. Next: P1.7 round trips.

## 2026-12-20 — More highlighter languages; architecture diagrams
- Author's request: the highlighter now covers Python, C, C++, Rust, JavaScript, TypeScript, Java, Go, Bash, PowerShell, MATLAB, JSON, YAML, TOML, INI, CSS, SCSS, HTML, XML, SVG, Markdown and AsciiDoc. New modes for markup (tags), Markdown and
  AsciiDoc (by line) with embedded code coloured in its own language; CSS selectors vs properties.
  `highlight.rs` split into `highlight/{lang,lexer,markup,tests}.rs`. 19 unit tests (one per
  family, an input-preserving sweep of 50 broken samples × 22 languages, nesting limit, palette
  contrast) + 4 integration tests. 64 KiB hostile inputs: 2.7 s for all 132 runs (dev profile),
  measured, not asserted.
- Checked by hand via `deckcraft-cli run --cmd-file`: AsciiDoc with a Python listing, PowerShell,
  SVG with embedded CSS render as expected.
- Open point: an explicit `rect` with another aspect ratio stretches the picture (seen in the check);
  fit-inside-rect could be the better default (to decide with the author).
- ARCHITECTURE.md §3b: four Mermaid diagrams (layers with new/modified/planned crates, class diagram
  of new/derived/modified types, `edu.insertCode` sequence, where an element goes); validated with
  the mermaid 11 parser (scratch install in /tmp, not in the repo).
- Refs: F1, D-031 amendment.

## 2026-12-20 — P1.6b: code window, line numbers, highlighted lines, edu.updateCode
- Author's request: resizing a code block shows more or fewer lines/columns at the same type size;
  line numbers; highlighted lines; later, click-by-click walkthrough steps (F1b, O7 pending).
- `edu-core::fallback::TextBlock`: fixed size (window, SVG viewport clips), first line, number
  gutter, bands. `edu.code` gains `view {width_pt, height_pt, first_line}`, `highlight`,
  `style.line_numbers`; palettes gain a band colour (contrast ≥ 4.5:1 for every colour on it).
- `edu.insertCode` never scales any more: natural size cut to 90 % of the slide, or `rect`.
  New `edu.updateCode {id, …}` redraws at a new `rect` or at the shape's current size.
- Tests: edu-core 12, edu-code 20 unit + 8 integration. CLI visual check (two windows on the same
  listing, light and dark, numbers continuing from line 10, bands on 6–8 and 12) as expected.
- Docs: VISION F1 criteria, F1b, O7; FORMATS `view`/`highlight`/`steps` (reserved); ROADMAP P1.6b,
  P1.8 (re-render at handle drag end), P1.8b; DECISIONS D-033.
- Refs: F1, F1b, O7, D-033.

## 2026-12-20 — ARCHITECTURE.md rewritten for newcomers
- Author's request: the document was too terse for someone new to the code base. Now: context and
  goals; DeckCraft explained (crates and layers table, model, engine and command lifecycle,
  frontends, rendering, files); the Edu design; every seam S0–S6 with the upstream piece's role,
  the change, its effect and tests; the Edu crates' APIs and commands; the four diagrams; flows;
  a cookbook (add a language, a field, an element kind, a command, a seam; checks; after a sync);
  platform matrix; glossary. Planned crate layers corrected (crates using edu-core sit at ≥ L4,
  crates with commands at L6). Diagrams re-validated with the mermaid 11 parser.
- PowerPoint/LibreOffice behaviour marked as expected until the manual check of P1.7.

## 2026-12-20 — P1.7 (a–c): round trips
- New integration test: a code block saved and reopened as `.deckcraft` and PPTX (through the
  engine's `file.saveBytes`/`file.openBytes`) keeps the envelope, the three tags, the PNG, the SVG
  (byte-identical) and its size, and `edu.updateCode` still works on it.
- Sample decks for the manual check in `/tmp/educheck/p17/` (6 elements, one with a ~33 KB payload):
  6 svgBlip, 6 SVG and 6 PNG parts, 6 tag parts.
- Unmodified upstream (worktree of `main` at 68caaba7, release CLI): renders both files correctly
  from the PNGs and keeps all 6 payloads after `convert`, but its saves drop `svg` (no svgBlip, no
  `svg` field). `edu.updateCode {id}` on the re-saved PPTX rebuilt the svgBlip. Planned P1.8a
  `edu.refresh` to repair a whole deck.
- Note: the upstream build shared `target/`, so `target/release/deckcraft-cli` was overwritten and
  then rebuilt from edu/main.
- Pending: author's check in PowerPoint and LibreOffice (P1.7d).
- Refs: C3, F9, D-022.


## 2026-12-20 — P1.7d PowerPoint check; P1.8a repair on request (D-034)
- P1.7d (author, PowerPoint on Windows; LibreOffice skipped, not installed): after editing the
  title slide and saving, all 6 `EDU_PAYLOAD` tags survive with identical JSON (incl. the 33 KB
  one) and all 6 `svgBlip` + SVG parts too, but **PowerPoint dropped every PNG** (`<a:blip>` has no
  `r:embed`). craft-drawingml `blip_fill` then returns `None`, so DeckCraft imports each block as
  an empty rectangle that keeps its tags. Content is not lost.
- P1.8a, at the author's request a prompt, not an automatic repair: `edu-core::repair` (`scan`,
  `repair`, `redraw`, `set_pictures`; `ExtensionKind::fit`, `Code::fit` with 0.5 pt tolerance;
  `element::is_stripped` / `read_tags` for the rectangles above); new crate `edu-app` (L6) with
  `edu.check`, `edu.refresh {ids?}` and the single `edu_app::register()` the apps now call (S6);
  seam S5a in `ui-egui` (notice with a Repair action, once per opened document, by command id).
  `edu-code` `dress` reuses `set_pictures`.
- Checked: unit tests (each problem found and cleared, grouped too, migration, unreadable left
  alone, `ids` filter), 3 `edu-app` integration tests (resize + crop via upstream commands, lost
  SVG, broken payload, undo, untouched clean deck). GUI (release build, control channel): opening
  `up-saved-from-pptx.pptx` shows "Some DeckCraft Edu elements need repair" (6), the accessibility
  tree exposes the label and a "Repair" link; Repair → "Repaired 6 elements.", `edu.check` 0,
  Undo restores 6. Headless: the PowerPoint-saved deck → `edu.refresh` repaired 6 → saved PPTX
  re-renders all code blocks. `check.sh --full`: see the commit.
- New requirements from the author (recorded, later with F5): F5e run diagnostics on screen with
  Retry; F5f interactive console (REPL of a `tools.toml` runtime) opened from the slide show.
  ROADMAP P4.5b, P4.5c.
- Open: P1.8c report the SVG-only picture issue to craft-libs (needs the author's OK).
- Refs: F9, F1, F5e, F5f, D-022, D-034.

## 2026-12-20 — P1.8 Code Block pane and redraw after resize (D-035)
- Seam S5 in `ui-egui` (`extensions.rs` + three one-line hooks): task panes by id, items at the
  end of the selection's context menu, a per-frame hook. New crate `edu-ui` (L6; desktop and web
  call `edu_ui::register()`, CLI `edu_app::register()`).
- Code Block pane: code (monospace, Tab inserts), language, theme, font, size, line numbers,
  highlighted lines (`3, 5-7`), first line; Apply → `edu.updateCode`, Revert, Insert when nothing
  is selected. Context menu "Code Block…".
- Redraw after resize: first by watching the pointer gesture; the GUI check showed a drag sent in
  one frame (control channel batch) was missed, so the trigger is now "a new undo step appeared,
  no gesture running, redo empty" → catches handles, Size and Position, `shape.resize`; the redraw
  step is folded into the edit's step (one Undo restores both). Undo/Redo never trigger it.
- Slide-show overlay hook located: `show/ui.rs:208-223` (after `show_at(ui, pass.rect)`).
- Checked: unit test (highlight ranges), 2 integration tests (drag across frames with undo/redo;
  resize by command; stretched block in another document untouched). GUI (release, control
  channel): pane screenshot looks native; access tree has a Group "Code Block", MultilineTextInput
  "Code", ComboBox Language/Theme, CheckBox "Line numbers", SpinButtons, Buttons Apply/Revert;
  unchecking Line numbers + Apply updated the payload; a 3-frame drag redrew at 682×228 pt.
- Author's question: blocks are pictures for now (no scroll/run/interaction in the slide): normal
  in Phase 1; scrolling via "first line shown", run in Phase 4, live overlays with F1b/F12.
- Refs: F1, F8, D-033, D-035.

## 2026-12-20 — P1.9 demo deck and upstream proposal draft (Phase 1 closed except P1.8b)
- `edu/examples/code-blocks.cmds` (5 slides: line numbers, band, dark window from line 18, C/Rust/
  Bash/YAML) and `build-demo.sh` (.deckcraft, .pptx, PNGs; generated, not committed). Rendered and
  looked at: correct.
- `edu/docs/UPSTREAM_PROPOSAL.md`: draft discussion text for S1–S5 (not sent; needs the author).
- P1.8b (O7) waits for the author. Next: Phase 2, P2.1.
- Refs: F1, F9.

## 2026-12-20 — P2.1 regions and Python symbols
- `edu-code/src/source.rs`: `Select` (region | symbol | lines | whole, as stored in `source.select`),
  `extract`, `regions`. Markers: VS Code (`#region`, `// #region`), generic (`region:` with colon,
  so plain comments are not markers), Asciidoctor (`tag::x[]`/`end::x[]`, repeated tags joined);
  marker lines never shown. Python symbols: `def`/`async def`/`class`, dotted methods searched
  inside their class, decorators, docstrings and multi-line signatures handled by a per-line
  context (triple-quoted strings, bracket depth); trailing comments at the block's level are left
  to what follows. Common indentation removed (not for the whole file). Pure text: WASM-safe.
- 10 unit tests incl. a hostile-input sweep and CRLF. FORMATS §2 updated.
- Refs: F2.

## 2026-12-20 — P2.2–P2.3 file-backed code blocks (D-036)
- `CodeData.source {path, select, hash}`; `edu-code/src/file.rs` (resolve: path → relink by name
  under the deck folder → snapshot; `hash` = sha256; relative paths); `edu.insertCode/updateCode`
  take `path`/`select` (text = the selection, language from the extension); new `sync.rs` with
  `edu.sourceStatus` and `edu.refreshSource {ids?, force?}` (one undo step; slide-edited blocks
  skipped unless forced). All reads through `deckcraft_engine::io::read_file` (automation roots).
- Pane: File and Part fields (`region X`, `symbol X`, `lines a-b`), status line, Refresh from File.
- Checked: 3 unit tests (relative paths, relink, hash), 2 integration tests (full cycle: drift,
  refresh + undo/redo, slide edits kept unless forced, relink, missing → snapshot; bad sources),
  2 pane unit tests. GUI: a lesson folder with `src/filters.py`, the file changed after saving the
  deck → pane said "The file has changed", Refresh from File redrew with the new code.
- Refs: F2, F3, D-036.

## 2026-12-20 — P2.4 edit code on the slide (D-037)
- S5 gains `Extension::canvas` (called after `handles::show`); `edu-ui/src/overlay.rs` opens a coloured
  multi-line field over a code block on double-click (Format-pane request swapped in `frame`) or from
  "Edit Code on Slide"; Esc or a click elsewhere applies via `edu.updateCode`; Undo restores.
- `highlight::classes` exposes token byte ranges (+ test). The Code Block pane's draft now reloads
  when the block changes elsewhere.
- GUI-checked over the control channel: double-click, typing, Esc, click elsewhere, Undo, context
  menu, focus lands on "Code on Slide". No automated UI test: ui-egui's kittest harness is crate-private.
- Ctrl+Enter dropped (also starts the show); craft-libs issue text in `/tmp/educheck/craft-libs-issue-2.md`.
- Paused at the author's request; `check.sh --full` was still running at commit time (quick passed).

## 2026-12-20 — P2.5 write-back (F3, D-038)
- `check.sh --full` passed for P2.4 at resume (8/8).
- `source::replace` (inverse of `extract`: indentation and line endings kept; repeated regions and
  parts with inner markers refused), `edu_code::diff::unified` (own LCS line diff; `similar` not
  added: licence not verifiable offline), `edu.writeSource {id, confirm?}`.
- Pane: "Write to File…" → read-only coloured diff → Write / Cancel. GUI-checked on a temp lesson:
  the region was rewritten, markers kept, status back to ok/not edited.
- Tests: round-trip replace(extract) = file (incl. CRLF), reindent, refusals; integration test for
  preview / confirm / read-only / drift / plain block.

## 2026-12-20 — P2.6a style.wrap (F8)
- `edu_core::fallback::TextBlock.wrap`: `text_svg` now lays out visual rows (tabs expanded first,
  per-character advances cached); continuation rows unnumbered and banded with their line.
- `style.wrap` in `CodeStyle`, `wrap` param on insert/update, pane checkbox "Wrap long lines".
- Tests: edu-core rows/bands/numbers relation; edu-code wrapped block has more banded rows.

## 2026-12-20 — P2.6b deck style presets (F8, D-039)
- `edu_core::settings` (`EDU_SETTINGS` presentation tag, `Context`), `ExtensionKind::fallback(&, &Context)`,
  `repair::redraw_where`; `CodeStyle.preset` + `resolve`; `edu.presets` / `edu.setPreset` in edu-app.
- Pane: Style preset picker; only changed style fields are sent.
- PPTX round trip of the tag checked with the CLI (`edu.presets` after save/load as .pptx).
- New requirement from the author (mid-step): interactive highlights, one region at a time during
  the show; planned as P2.6d (see STATUS).

## 2026-12-20 — P2.6d interactive highlights in the slide show (F1b, O7, D-040)
- Author's request: highlight ranges as steps, only in the show. O7 decided (b).
- S5 gains `show_step` / `show_overlay` (show/ui.rs canvas_pass, 3 lines); `edu-ui/src/show.rs`:
  `decide` (pure, tested on a middle slide), overlay rasterized at screen size, texture cache.
- `CodeData.interactive`, `interactive` param, pane checkbox.
- GUI-checked: no band → range 1 → range 2 → next slide → back shows all → back shows range 1;
  editor keeps all bands. Limits recorded in D-040 (first slide back, presenter buttons, timings).

## 2026-12-20 — P2.6c deck theme; Phase 2 closed
- `highlight::highlight_in` + `deck_palette` (contrast-raised theme accents); `theme: "deck"` uses
  `Context.colors`; `edu.redraw {ids?}` (edu-app) after theme changes; `redraw_where` takes the id.
- Tests: deck palette contrast and kept accents; redraw picks up a changed theme background.

## 2026-12-20 — O3 decided: Typst + mitex; AsciiMath added (F7a, D-042)
- Checked craft-libs: `craft-math` parses LaTeX/UnicodeMath/OMML/MathML but nothing typesets math;
  DeckCraft draws equations in linear form. Author chose Typst + mitex for portability.
- New requirement F7a (AsciiMath, Asciidoctor-style notation markers); ROADMAP P3.3b.

## 2026-12-20 — Three complementary math notations (F7a, D-043)
- Author: support Typst, LaTeX and AsciiMath side by side to ease editing. Added `typstmath:[…]`,
  fenced display blocks per notation, `math` default per element/preset, per-formula errors.

## 2026-12-20 — Phase 3 start: LaTeX deferred, font licence corrected (D-044, D-045)
- Probe in /tmp: typst 0.15.1 + typst-svg, 359 crates, all allowlisted; a formula compiles to SVG
  in ~7 ms. mitex probed then dropped on the author's request (its Typst package imports GPL
  `xarrow`); downloads deleted. New Computer Modern is GUST-licensed: no `typst-assets` fonts.

## 2026-12-20 — P3.0 showcase deck
- `edu/examples/showcase.cmds` + `src/lesson.py`; `build-demo.sh` builds both example decks with the
  release CLI, renders PNGs and `--open` starts the app on the showcase. Phase 3 plan in STATUS.

## 2026-12-20 — P3.1 blocked: Typst's embedded data licences (D-046)
- WASM probe: 33.6 MB (9.0 MB gzipped). `typst-library` always embeds hypher patterns (LPPL/MPL),
  syntect/two-face grammars and hayagriva CSL styles (CC-BY-SA-3.0): not allowlisted (rule 26).
  Crate not added; asked the author to choose the engine.

## 2026-12-20 — P3.2 Markdown element (D-047)
- Author chose "Markdown only for now". New crate `edu-markdown`: pulldown-cmark (no default
  features) → blocks → own layout → SVG outlines; commands insert/update; registered in edu-app.
  `edu_core`: `Context.fonts` (theme major/minor), `fallback::glyphs` and `hex` made public.
- Tests: 9 unit (parse, reflow, every construct, hostile inputs) + 4 integration. Showcase slide 6.

## 2026-12-20 — P3.4 Markdown editing
- `edu-ui`: overlay generalised to code and Markdown (field label, update command, Markdown
  colouring); new `md_pane.rs` (text, preset, font, size, code theme); `fit.rs` redraws resized
  Markdown too. Formula warning shown through the translated status line. Test: resize reflow.
- GUI check on the showcase (release build, control channel): double-click → coloured source field,
  typed text applied on Esc with the formula warning, Undo restores; pane roles/names in the tree.

## 2026-12-20 — P3.5 diagrams (D-048)
- New crates `edu-tools` (`[renderers.*]` from `tools.toml`; Kroki URL list or local program,
  timeout, 8 MiB limit, prolog/DOCTYPE stripped) and `edu-diagram` (`edu.diagram` kind,
  `edu.renderers` / `insertDiagram` / `updateDiagram`). No new packages in `Cargo.lock`
  (ureq, toml, roxmltree were already there).
- Found with a real kroki.io render: craft-svg draws no `<text>`, so labels were missing.
  `edu_diagram::outline` turns text into glyph paths (CSS sheet, tspans, anchors); Mermaid's
  `.node path` stroke rule hit the new paths, so they carry `fill` and `stroke:none` inline.
- `edu-ui`: `diag_pane.rs`, overlay edits diagram source. Showcase slide 7 (`diagrams.cmds`,
  skipped without a renderer). GUI check: double-click → edit → Esc re-renders, Undo, tree.
- Tests: edu-tools 6, edu-diagram 6 unit + 3 integration (stand-in renderer `cat`).

## 2026-12-20 — P3.6 Edu ribbon tab, P3.7 Reindent (F14, F1c, D-049, D-050)
- Author: no way to insert an Edu element on an empty slide; asked for an Edu menu and an
  auto-indent button. Chose the ribbon tab and a built-in reindent only.
- Seam S5 grows `ExtensionTab`; `ribbon.rs` appends extension tabs and draws their body.
  `edu-ui/src/tab.rs`: Insert / Panes / Elements. `overlay::open` made crate-visible.
- `edu-code/src/indent.rs` (`highlight::language_name` added), `edu.reindentCode`, pane button
  rewriting the draft. Tests: 4 unit + 1 integration (one undo step, idempotent, bad width).
- GUI checks: blank deck → Edu ▸ Code Block opens the editor and pane; Diagram opens its pane
  with nothing selected; Check reports in the status line; tree roles/names; Reindent + Apply.
- Note: an earlier GUI check left an app instance running (I had killed the wrapper shell's PID,
  not the app's); found by the port check and stopped by its own PID.

## 2026-12-20 — Phase 4 start: P4.1 tools model, P4.4 runner (D-051, D-052)
- Author: proceed with Phase 4 alone for ~5 h; defer decisions. Plan in STATUS.
- `edu-tools`: `config` (envs, runners, docs providers), `platform` (WSL detection, path
  translation), `plan` (placeholders, WSLENV, PYTHONUTF8, prefix activation, wsl.exe -e),
  `edit` (toml_edit, keeps comments), `run` (registry, line streaming, stdin, timeout, Stop of
  the process tree). No new packages (toml_edit already locked).
- Real check WSL → Windows Python 3.11 with a child process: Stop by marker + taskkill ends both
  (~2 s). The author's tools.toml still parses. 18 unit tests.

## 2026-12-20 — P4.5 consoles and Run (D-053)
- New crate `edu-console` (kind + `edu.run`/`runOutput`/`stopRun`/`sendInput`/`updateConsole`),
  registered by edu-app; layers seam S6 lists it. `edu-ui/src/console.rs`: live painting, input
  field, storing on end, Run/Stop in the Edu tab and context menu; S5 grows `Extension::leave`
  (called by `SlideApp::leave`) to stop runs when the app closes.
- `edu-tools::run`: partial lines (prompts) show before their line break.
- GUI check with WSL python3 (test config in /tmp): prompt, typed input, live lines, traceback,
  status "exit 1 · … · error at line 6 of the code" stored. Symbols dropped from the stored
  status (Courier New has no ✔/✖).
- Tests: edu-console 2 unit + 3 integration (`sh` runner), edu-tools prompt test.

## 2026-12-20 — P4.6 launch buttons (D-054)
- `edu-console/src/launch.rs`: `edu.launch` kind (button picture), `edu.insertLaunch`,
  `updateLaunch`, `launch`, `stopLaunch`, `launchStatus`, `edu.runners`; session-free
  `start`/`stop`/`running` for the show. `Plan` derives `Default`.
- `edu-ui/src/launch.rs`: Launch Button pane, context menu, running mark in the editor and the
  show, click to start/stop in the show (via the shape's `PlayMedia` action, the show does not
  advance), failure notice under the button, stop on show end. Edu tab: Insert ▸ Launch Button,
  Run/Stop act on a selected button, Launch Pane.
- Fix: a console running a whole file with a Windows runner used the WSL path as Stop marker,
  which the Windows command line never contains; now the planned argument naming the file.
- GUI check (saved deck in /tmp, WSL python3): pane + access tree; show click → program started
  in `demo/` with `--camera 0`; stop mark; second click stops; show end stops a running one;
  missing file → notice under the button. Tests: 3 unit + 1 integration (single instance, cwd,
  args, Stop), edu-ui arg splitting.
- Gaps: no keyboard activation in the show; a button hidden by an animation is still clickable.

- wasm: `edu-tools` items used only by desktop code (`run`, `render`, `config` limits) are now
  `cfg(not(target_arch = "wasm32"))`, so the wasm check has no dead-code warnings.

## 2026-12-20 — P4.2 Tools pane (D-055)
- `edu-console/src/tools.rs`: `edu.tools`, `edu.setTool` (entry checked against `Env`/`Runner`,
  `rename_from`), `edu.removeTool`, `edu.testTool` (`--version`, 15 s). Writes go through
  `file_access::check_write_path` (automation roots). `edu_tools::config::set_user_path` for tests.
- `edu-ui/src/tools_pane.rs`: section and entry pickers, fields as text, Save/Delete/Test/Reload,
  test output in a read-only field. Edu tab ▸ Tools Pane.
- GUI check on the /tmp test config: entry loaded, Test → "Python 3.12.3 / exit 0", label edit +
  Save rewrote only `[runners.python]` (renderers kept); config restored after the check.
- Test: 1 integration (set, invalid entry refused, list, test, rename, remove, comments kept).

## 2026-12-20 — P4.3 tools carried by the deck (D-056)
- `edu-console/src/deck_tools.rs`: `edu.embedTools` (entries used by consoles and launch
  buttons, with default envs), `edu.deckTools` (missing/same/different + command line),
  `edu.importTools` (`confirm` required, `replace` for different ones). `edu.run`/`edu.launch`
  errors about a runner or environment name the deck's entries the user lacks.
- Tools pane: "This presentation's tools" section (Embed, Import… → command → Confirm/Cancel);
  status notice once per opened deck; the pane reloads when the document or its settings change
  (found in the GUI check: it showed the previous document's copy).
- GUI check: embed `python` in the launch deck, reopen with a config lacking it → notice, pane
  lists it, Import… shows `python3 -u {file}`, Confirm writes it (comment kept), state `same`.
- Test: 1 integration (embed with default env, missing after switching file, no import without
  confirm, import keeps the user's comment). Tools tests serialised (process-wide path).

## 2026-12-20 — P4.5b error line marked in the block
- `edu_code::kind::line_band` (line geometry, none when wrapped or scrolled out); console data
  `error_line` + `code_hash`, cleared at the next run; `edu-ui` paints the band in the editor
  canvas and the show overlay.
- GUI check: ZeroDivisionError in `f` → band on line 2 in the editor and the show.
- Tests: edu-code unit (band follows line and scroll), edu-console integration (sh error line 2,
  cleared by a run that works).

## 2026-12-20 — P4.5c interactive console in the show (D-057)
- `edu-console/src/repl.rs` (one interactive run per app, runner choice, `repl`/`repl_init` keys
  in `edu-tools` Runner), commands `edu.replStart/Send/Output/Stop`.
- `edu-ui/src/repl.rs`: Ctrl+J toggles a panel over the slide's lower part with output and an
  input field (`FocusRequest::Take` on open and after each line); stopped at show end.
- GUI check: Ctrl+J → `python3 -i -q -u`; typed `b = 3; print(b*14)` → 42 (B did not blacken the
  screen), a list comprehension; Ctrl+J closed (process gone), reopened, show end stopped it.
  First try: `memory.request_focus` on the field's id did not focus it (craft fields take a
  `request_focus(FocusRequest::Take)` instead); the panel covered the show's bar (now the slide's box).
- Test: integration with `sh -i` (repl_init then a typed line, stop, send refused after).


## 2026-12-20 — G1 show console history
- `edu-ui/src/repl.rs`: `History` (no blanks, no repeats in a row); Up/Down taken only while the
  field holds focus, tracked by the module (craft's response is the outer component's, so its
  `has_focus` stayed false: first GUI try recalled nothing).
- GUI check: `x = 6`, `print(x*7)`, Up Up Down Enter → `print(x*7)` sent again, 42.
- Test: unit `history_walks_back_and_forth`.

## 2026-12-20 — G2 launch buttons by keyboard in the show
- `edu-ui/src/launch.rs`: each button in the show is an egui focusable stop
  (`Sense::focusable_noninteractive`) named by its label (", running" appended while its program
  runs: the access tree does not carry `selected`); Enter on it is consumed and starts/stops the
  program; a two-ring focus mark (dark + theme selection colour) shows on any slide.
- First try took `Intent::Submit` from the window intents: never offered while a plain egui stop
  has focus, so nothing happened. Raw `consume_key(Enter)` works and the slide does not advance.
- GUI check: Tab reaches the button (after the slide canvas; the runtime's Tab order visits the
  canvas twice first), Enter → `hello.py --camera 0` in `demo/`, name "Run the demo, running",
  Enter again stops it; show end stops it.

## 2026-12-20 — G3 renderers in the Tools pane
- `edu-tools`: `Renderer` serialisable (empty keys skipped), `renderers` in `edit::SECTIONS`.
- `edu-console/src/tools.rs`: `edu.tools` lists renderers as entries; set/remove accept
  `renderers`; `edu.testTool` on a renderer draws a small Graphviz graph (`language`/`text`
  optional) and reports `ok` with what drew it, or the error.
- `edu-ui/src/tools_pane.rs`: "Diagram renderers" section (label, Kroki URLs, program,
  arguments, timeout, options); reload when the file's mtime changes (the first GUI try showed a
  stale list after an `edu.setTool` from the control channel).
- Bug found in the GUI check: Save split an argument containing `"` (`sh -c '… "<svg …>"'`).
  `split_args`/`join_args` (launch.rs, used by Tools and Launch panes) now escape `"` as `\"`
  inside quotes; backslashes otherwise stay (Windows paths).
- GUI check: echo renderer listed, Test → "drew graphviz … with sh", Save keeps the argument.
- Tests: edu-console integration (renderer set/list/test ok and failing/remove, comment kept),
  edu-tools unit adapted (`docs` is the section refused now), edu-ui unit (quote round trip).
- `check.sh --full`: all 8 steps pass.

## 2026-12-20 — G4 hidden launch buttons can't be pressed
- `edu-ui/src/launch.rs` `show_overlay`: skips buttons whose animation state at the show's step
  is not visible (upstream `ShowState::timeline` and `Timeline::state_ordered`, with the trigger
  plays and stamps), so they get no click, no keyboard stop and no access node.
- GUI check: fade entrance on click → a click on the hidden button only advanced the step
  (nothing launched); the next click started `hello.py`; show end stopped it.

## 2026-12-20 — P5.1/P5.3 (part) edu-docs
- New crate `crates/edu-docs` (registered by `edu-app`): `bundle` (manifest types, checks, size
  limits, pages confined to the bundle), `page` (`##` sections outside fences, excerpts, `edu:`
  links), `search` (ranked), commands `edu.docsOpen`, `edu.docsSearch`, `edu.docsPage` (D-058).
- Sample bundle `edu/examples/docs-sample` documents `edu/examples/src/lesson.py` (own text).
- Tests: unit (path confinement, headings in code, excerpts, ranking); integration (browse,
  search, excerpt, links known/unknown on the sample; malformed and hostile manifests refused).
- Not done (needs the author): bundle storage and provider import; the pane and the `edu.docs`
  element (P5.4) come after.
- S6 extended: `edu-docs` added to `xtask/src/layers.rs` (L6, before `edu-app`); `check.sh --full` passes.

## 2026-12-21 — Documentation pane
- `edu-ui/src/docs_pane.rs`: folder field, search, top level / children (a module or class opens
  its members, Up goes back), page text (read-only, wrapped); answers cached in the draft until
  folder, query or entry change. Edu tab ▸ Documentation Pane.
- GUI check on `edu/examples/docs-sample`: "LESSON 1.0 · 5 ENTRIES", `lesson` opens its members
  and page, search "mean" lists both means; access tree names fields, buttons and page.
- Found: the Edu tab overflows at 1440 px (Elements group behind `›`); left for the author.

## 2026-12-21 — Decision review with the author
- D-051, D-052 (micromamba: interpreter path, explicit prefix if activation is needed), D-053,
  D-055 confirmed.
- D-059 records the changes: launch output on the slide (P4.6b); deck tools usable without a
  global config, first use confirmed, nothing copied to `tools.toml` unless chosen (P4.3b); show
  context-menu entry for the console (P4.5d, new seam); doc bundles stored inside the deck
  (Phase 4b before P5.3 import/P5.4); providers only on request with confirmation; Edu tab
  icon-only (P3.8).
- D-060: P4.7 runner = user-started local server serving the web build and the run API, URL with
  token printed at start.

## 2026-12-21 — One show console: launched programs, minimise, input (P4.5d, P4.6b)
- `edu-console/launch.rs`: `console` field (`open`/`minimized`/`none`), piped stdin unless
  `none`, `edu.launchInput`.
- `edu-tools/run.rs`: the partial line lives in the run's record; `send` joins it with the
  answer (`choice? 2`, `>>> 6*7`, ending D-057's `>>> >>>`); `Snapshot::prompt`.
- `edu-ui/repl.rs`: one panel for the interactive prompt or a launched program; Minimize/
  Restore/Close in the title strip (dark theme scope, as the show bars); minimised strip says
  "Waiting for input"; Ctrl+J and the show bar's Console button toggle; Launch pane picks the mode.
- Seam S5 grows `show_bar` (`show/bars.rs`, before End). Upstream's show has no context menu.
- GUI check: launch `ask.py` → console opens on "choice?", typed 2 and a name → "you chose 2,
  Carlo"; minimise → strip; restore; Close; Console button → Python prompt, `6*7` → 42; no click
  on the console's controls advanced the slide. First try painted nothing: a `Stack` without
  `fill()` clipped the panel.
- Tests: edu-console integration (launch reads input; `none` reads nothing; bad mode refused),
  edu-tools unit (prompt joins its answer, `prompt` flag).

## 2026-12-21 — P3.8 Edu tab fits 1440 px
- `edu-ui/tab.rs`: Insert, Run, Elements as icon-only `IconButton`s (label = tooltip and access
  name; Launch Button now uses the Action icon, Run keeps Play); the six pane buttons became one
  **Panes** menu (distinct pane icons were not available, and six look-alike icons would not be
  readable). Show console buttons got tooltips too.
- GUI check at 1440×900: the whole tab fits in about a quarter of the width; hover shows "Code
  Block"; Panes ▸ Tools Pane opens the pane; access tree names every button.
- Note for the author: with the Panes menu, the labelled buttons would also fit; switching back
  is a small change if the icons are too small to read.

## 2026-12-21 — P4.3b deck tools without a global entry
- `edu-console/deck_tools.rs`: `tools_for` (user tools + trusted copy's missing entries; user wins),
  `pending`, `trust` (per document uid + hash of the copy), `import_entries`/`copy_missing`
  (session-free, used by the show), command `edu.trustDeckTools {confirm, copy?}`; run, launch and
  the interactive console resolve tools through `tools_for`; the hint names the new command.
- `edu-ui`: Tools pane "Use the Deck's Tools" / "Also Copy to My Tools" with the commands listed;
  in the show a launch or Ctrl+J that needs the deck's tools opens the request in the show
  console; accepting starts what waited.
- GUI check: deck embedding `python`, user file emptied → click on the button shows "python:
  python3 -u {file}" with the three buttons; Use → `ask.py` starts; `tools.toml` unchanged.
- Test: edu-console integration (refused with hint, no trust without confirm, runs once trusted,
  file untouched, changed copy asks again, copy writes the entry).

## 2026-12-21 — Documentation importer planned (D-061); test builds
- Test builds of 2bb16bc3 for the author in `~/edu-preview/` (Linux, Windows GNU cross-build, web via trunk).
- Author skipped Phase 4b for now and asked for a documentation importer like the legacy
  `pyhelp`/`cvhelp`, for several programs and libraries, onto a scrollable, editable element.
  Surveyed the author's Zeal docsets (66, two index schemas, pages in `Documents/` or `tarix.tgz`)
  and proposed three sources normalised in Rust. Author's answers: Markdown + simplified WYSIWYG
  from the context menu; images and unconvertible formulas as placeholders/text until Phase 4b;
  one Import Documentation action where the source is chosen, manual only.
- Docs: VISION F6 rewritten; ROADMAP Phase 5 → P5.2–P5.7; FORMATS `edu.docs` v1 schema and
  `[docs.providers]` kinds; ARCHITECTURE docs flow; D-061. Refs: F6, D-061.

## 2026-12-21 — P5.2 normalisers (D-061)
- `crates/edu-docs/src/normalize/`: `latex` (OpenCV macros vecthree, vecthreethree, fourfour, matTT,
  cameramatrix, distcoeffs, fork/forkthree/forkfour expanded; LaTeX → Typst with matrices, cases,
  arrays, aligned, substack, hdotsfor, text with inline math; unknown → LaTeX kept as text),
  `doxygen` (cv2 layout: overloads, brief, params, return, note, sa, par, code with language
  guess, include/snippet note, ref/cite/c/a/b/#enum, Doxygen escapes, C-comment stars, images →
  placeholders, formulas across lines), `docstring` (NumPy, Google, Sphinx fields, plain; RST roles
  and directives, doctests, literal blocks, simple tables; wrapped markup joined), `mod` (page with
  FORMATS §4 headings, Methods for classes, reflow of hand-wrapped lines).
- Author's request: fix what the legacy `cvhelp.py` missed (`\vecthreethree` and friends; badly
  formatted text). Checked on a local corpus of the author's lesson symbols (127 docstrings from
  the `med` and `keras_jax` envs, not committed): 305/305 formulas convert, no Doxygen/RST markup
  left. Fixes found that way: images with spaces in alt text, one-column arrays as lines, names in
  formulas as text, ` * ` comment stars, `\substack`, escaped braces after `\\`, `(@ref x)`,
  RST roles wrapped across lines, `<https://…>` links.
- Format note: unconverted formulas are a code span, not bare `$…$`, because `$` means Typst (F7a).
- Tests: 9 new unit tests (edu-docs). Refs: F6, P5.2, D-061.

## 2026-12-21 — P5.3a Python documentation source (D-061)
- `edu-docs/src/source/dump.py` (built into the app with `include_str!`): imports the symbol's
  module with the chosen `tools.toml` env, writes signature, docstring (inherited ones too),
  version and a class's public methods as JSON lines to a file (console lines are capped at 4 KiB).
- `source/python.rs`: plans the run through `edu-tools` (WSL ↔ Windows paths, `activate`),
  `start`/`finish` for the window, `lookup` waits (≤ 2 min) for the CLI and agents.
- `edu.docsLookup {source: "python", env, symbol, sections?}` → normalised page and its sections.
  Checked: `wsl_med` cv2.GaussianBlur (0.2 s), Windows `winmambadevel` numpy.linspace (1.7 s),
  a missing name reports the AttributeError. Test with the system `python3` (textwrap.dedent).
  Refs: F6, P5.3, D-061.

## 2026-12-21 — P5.3b Zeal/Dash docsets (D-061)
- `edu-docs/src/source/docset.rs`: lists the `.docset` folders of `[docs] docsets` (Windows path
  read through `/mnt/<drive>` under WSL), searches both index schemas (`searchIndex`, Core Data
  `ZTOKEN`) exact match first, reads the page from `Documents/` or straight out of `tarix.tgz`
  using the block offsets of `tarixIndex.db` (no cache; < 2 s).
- `source/html.rs`: own lenient HTML reader → `Doc`: Doxygen member blocks (params, return, notes,
  Python signatures), Sphinx `dl` entries and field lists, a heading's section, or the whole main
  content (cppreference, Qt, rustdoc); math and formula images, code languages, tables.
- Commands `edu.docsets`, `edu.docsetSearch`, `edu.docsSetFolder` (writes `[docs] docsets` with
  comments kept, `edu-tools::edit`), `edu.docsLookup {source:"docset"}`.
- Dependencies: `rusqlite` 0.38 bundled (MIT; SQLite public domain), `flate2` (already in the
  lock), desktop only. Windows (mingw) and wasm32 builds checked.
- Checked from the CLI on the author's 67 Zeal docsets: OpenCV GaussianBlur (from tarix), NumPy,
  Python 3 os.path.join, C++ std::vector, Qt 6 QString, Rust Vec, PyTorch Conv2d, Eigen, SciPy.
  Test with synthetic loose and packed docsets.
- P5.3d (author: "configurable in the settings"): **Docsets folder** field + Save at the top of
  the Documentation pane; `edu.docsets` now also returns `setting` (as written in tools.toml).
  Checked in the app with the test config: 67 docsets found; access names present.
  Refs: F6, P5.3, D-061.

## 2026-12-21 — Preview feedback from the Windows build
- The author tried the Windows test build and listed changes: arrow keys broken in the code and
  Markdown editors (bug), runner/env choice per code block, file chooser, aligned pane layout,
  label-less code field with placeholder, font picker, text ↔ code conversion menu, import of an
  external `tools.toml` into the deck. Recorded as ROADMAP UX1–UX8, before P5.4.
- UX9 done: `edu/templates/tools.full.example.toml` (generic paths, no personal data); checked
  that `edu.tools` reads it.

## 2026-12-21 — Web preview, lesson library, launch button (author)
- Web test build opened as `file://index.html` stayed on "Loading DeckCraft": browsers refuse
  module scripts and `.wasm` fetches from `file://`. Added `serve.sh`/`serve.cmd` to the preview
  folder (outside the repo). The runner server the author looked for is P4.7, not built yet.
- New requirement F11b (lesson library: course → topic → ordered lessons with code and data;
  Go To popup from the home page and the slide show, with each deck's contents) → Phase 6b,
  open question O8. F5b extended: launch a code block of the current slide; Browse… for the
  program file (UX10, UX11).


## 2026-12-21 — Single-file viewer and library tree (D-062)
- Author: `serve.cmd` works; students need one file. New F10b (single-file read-only viewer,
  P6.5–P6.6); O8 tree part decided (folders by default, Save Library Tree → editable
  `library.toml`). Measured today's wasm: 92 MB = 80 MB code + 12.6 MB data, 31 MB gzipped.

## 2026-12-21 — UX1 arrows, Browse… buttons, large Edu tab buttons
- UX1: reproduced through the control channel (on-slide editor and Code Block pane: arrows did
  nothing; upstream's notes field worked). Cause in craft-libs `text_adapter::keys_of`: a field
  keeps one `KeepKeys`, so `tab_inserts` (keeps Tab) drops `BlockArrows` and the focus service takes
  the arrows. Edu fields no longer set `tab_inserts` (Tab moves focus); checked: arrows move the
  caret on the slide. craft-libs issue text to prepare (rule 4: filing waits for the author).
- UX3/UX11: `edu-ui/src/browse.rs`, a folder icon button (name "Browse… <field>") beside every path
  field, through `craft::host` files (folder or file; deck-relative where the format says so).
  Checked that the picker opens (the window waits on the native panel, as File › Open does).
- UX12 (author): Edu tab buttons large and stacked, as upstream's tabs; craft's ribbon compacts or
  collapses groups only when the window is narrow. Checked at 1440 px (fits) and 2560 px; the
  narrow case could not be forced under WSLg (resize ignored). Supersedes D-059 icon-only.

## 2026-12-21 — Upstream reports deferred; sync planned
- Author: no reports to craft-libs for now; workarounds only, re-tested when upstream changes.
  ROADMAP "Final to-do list" now holds the report texts to collect and the workaround re-tests.
  Next: `/edu-sync` (last sync 2026-12-19) to see what upstream changed.

## 2026-12-21 — Upstream sync 3551bfe1; UX2 runner per code block
- Sync (author's request): 5 upstream commits, engine only (slide placeholders: text never into a
  picture placeholder, `slide.new` rejects text the layout cannot show, grouping keeps inherited
  placeholder formatting). No seam file touched, no overlap with Edu, craft-libs `rev` unchanged
  (so the workaround re-tests are not due yet). Checks: quick passed; full gate re-run below.
- UX2: `CodeData.runner`/`env` (typed; FORMATS §1 already listed them), `edu.insertCode`/
  `edu.updateCode` params, `edu.run` order: parameter → block → console → language. Code Block
  pane: Runner and Environment selects (shared with the Launch pane, `launch::tool_selects`).
  Test `the_blocks_runner_wins_over_its_consoles_and_the_language` (fails without the change).
  Refs: F4b, F5, UX2.
- Gate: `check.sh --full` failed once at `test` with no failing test name kept in its tail (the
  first try also overlapped edits in progress); `cargo nextest run --workspace` twice and
  `cargo xtask ci` then passed (2683 tests, all 8 steps). Treated as transient; watch for it.

## 2026-12-21 — UX4–UX6 pane layout, placeholders, font box
- `edu-ui/src/fields.rs`: `editor` (label-less multi-line source field with a placeholder; the
  label stays its accessible name) and `font` (craft `FontPicker`, Plain kind, compact, with a pinned
  group: catalogue monospace families via `FontClass::of`, found once; or "The theme's fonts" = an
  empty value). Code Block, Markdown, Diagram and Launch panes wrap their settings in a craft
  `FieldGroup`, so labels share one column; Reindent moved under the code.
- Checked in the app: aligned columns, placeholders, the font list opens with Monospace first and a
  pick replaces the family. Refs: F8, UX4, UX5, UX6.

## 2026-12-21 — UX7 convert menu
- `edu-app/src/convert.rs`: `edu.convert {id, to, language?}` reads the element (Edu payload or the
  shape's plain text), inserts the other kind at the same rect through `edu.insertCode` /
  `edu.insertMarkdown` / `insert.textBox`, deletes the old one; one undo step (nested commands, as
  `edit.paste`). Markdown that is exactly one fenced block becomes its code and language.
- `edu-ui/src/convert.rs`: the shape context menu offers the two other kinds for one selected element.
- Tests: text box → code block → one undo restores; Markdown ↔ code through a fenced block. Checked
  in the app (right-click a text box → Convert to Code Block). Refs: F2, F3, UX7.

## 2026-12-21 — UX8 import a tools file into the deck
- `edu-console/src/deck_tools.rs`: `edu.embedToolsFrom {path, confirm?}` reads the file through
  `deckcraft_engine::io::read_file` (automation read roots apply), lists envs and runners with their
  command lines; with `confirm` merges them into the deck's copy (same name replaced; renderers
  are not carried, as `edu.embedTools`), one undo step, and trusts the new copy for this open deck
  (the user has just seen the commands, C5/D-059). The user's `tools.toml` is never written.
- Tools pane: **Tools file** path field with Browse, **Import Tools from File…** → list →
  **Embed These Tools** / Cancel.
- Test `another_tools_file_goes_into_the_deck_only_after_its_commands_are_shown` (list writes
  nothing, confirm embeds, the launch runs without another confirmation, user file untouched, one
  undo). Checked in the app with `tools.full.example.toml` (8 entries). Note: the Tools pane's own
  fields are not yet in a `FieldGroup` (labels not aligned as in the other panes; candidate follow-up).
  Refs: F4, C5, UX8.

## 2026-12-21 — UX10 launch button runs a code block
- `LaunchData.block` (optional shape id; `file` may then be empty). `launch::block_of` finds the
  block anywhere in the deck; `plan_for`/`start` take the block's `CodeData`, so the show (no
  Session) runs it too. The block's own file when whole and unchanged, else a temp copy
  (`command::temp_copy`, now `pub(crate)`) run in the deck's folder; runner order button → block →
  language aliases; env button → block → runner default.
- `deck_tools::used` also gathers code blocks' runner/env (UX2), so `edu.embedTools` carries them.
- Launch pane: **Program** select (A program file / Code block N: first line); the file field shows
  only for a file. Test `a_launch_button_runs_its_code_block_with_the_blocks_runner`. Checked in the
  app: inserted from the pane, `edu.launch` printed the block's output. Known limit: a pasted slide
  re-ids the block, and the button then reports the block gone. Refs: F5b, UX10.

## 2026-12-21 — P5.4a/b `edu.docs` element and import commands
- `edu-markdown`: `Inline.mark` + `parse::mark` (whole words, not in fenced code), `Look.mark`
  (accent mixed into paper), `MarkdownData.highlight`; `MarkdownKind(&'static str)` registered for
  `edu.markdown` and `edu.docs`; `edu.insertDocs`; `edu.updateMarkdown` takes both kinds,
  `highlight`, `origin`. `edu.insertMarkdown` refuses `origin`.
- `edu-app/src/import_docs.rs`: `edu.importDocs`, `edu.docsReimport`, `cap` (64 KiB, whole
  sections, note). chrono `clock` on desktop for `origin.imported`. UI: Markdown pane, overlay and
  resize accept `edu.docs` (md_pane::selected, fit.rs).
- Tests: highlight whole words only; docs kind keeps origin through an update; cap keeps first
  whole sections; docset import → reimport unchanged / asks / replaces on confirm, highlights kept,
  import one undo step. Decision D-063 (64 KiB instead of D-061's ~256 KiB guess). Refs: F6, P5.4.

## 2026-12-21 — P5.4c Import Documentation GUI
- `edu-ui/src/import_docs.rs` at the top of the Documentation pane: Source (docset / Python env),
  Docset or Environment, Symbol + Look Up (Enter too), section ticks, page preview, Highlight,
  Insert on Slide (`edu.importDocs`; all ticked = whole page); with a page selected, Check the
  Source / Replace the Text (`edu.docsReimport`). Edu tab Insert group: **Documentation** button
  opens the pane; context menu **Reimport Documentation…**.
- Checked in the app with a hand-made one-page docset: insert without Returns, ksize/sigmaX
  marked, Check the Source unchanged → changed (+/− lines) → Replace keeps highlights; `edu.check`
  clean. Not done: completion while typing the symbol (Look Up needs the exact name).
  Refs: F6, P5.4, D-061, D-063.

## 2026-12-21 — Docset symbol suggestions; full gate
- `check.sh --full` passed after P5.4c (all 8 CI steps, wasm, layers).
- Documentation pane: while a docset is the source, typing 2+ characters lists up to 8 matching
  names (`edu.docsetSearch`, asked only when the text changes); a click takes one and looks it
  up. Python environments suggest nothing (listing would run the interpreter). Checked in the app.
  Refs: F6, P5.4.

## 2026-12-21 — Fix: Browse… froze the app (author report)
- Author: clicking the folder icon of the Tools pane's "Tools file" froze the app on Windows and
  Linux. Reproduced through the control channel (the click never answered). Cause: `browse.rs`
  called `host.files().pick(…)` inside `ui.data_mut(…)`, which holds egui's context lock while the
  modal picker repaints → deadlock; every Browse button had it. Fix: pick first, then store the
  ticket. Re-checked: the click answers and the app stays responsive. No automated test (a modal
  native dialog; the fix is three lines, checkable by reading).

## 2026-12-21 — P5.3c documentation commands; demo deck
- Author: demo deck with code examples (in `~/edu-preview/demo`, not in the repo), three
  documentation slides (docset, Python, man); kroki.io beside local rendering later (UX13); code
  runs stay with the user's tools.toml choice.
- `edu-docs`: `source::command` (`[docs.providers]`, `{symbol}` in args only, symbol checked),
  `normalize::man`, `edu.docsProviders`, `edu.docsLookup` source `command`; `edu-app`
  `edu.importDocs` takes `provider` and passes `size/font/theme/preset`; pane Source "A command".
  Example providers man / pydoc / ps in `tools.full.example.toml` (parsed by `edu.docsProviders`).
- Tests: man page sections (overstrike, groff hyphens, hyphenated words, subheading indent,
  single-space option text, footer dropped); help text fallback; option-like symbols refused;
  `cat` provider through `edu.docsLookup`. Checked with real `man ls`, `man mkdir`, pydoc. D-064.

## 2026-12-21 — Author feedback on the previews: fixes (docsets, envs, docset pages)
- Author: the docsets of `D:\…\Docsets` did not show; Python envs not visible; the docs pane does
  not say how to add documentation. Plus feature requests (planned separately).
- Docsets: the folder read fine (67 docsets from WSL, tarix pages too); the pane's status read a
  wrong key (always "0 docsets found") and the Import choices were read once (stale after Save).
  Fixed; **Refresh Lists** button; the four import steps shown until the first lookup.
- Envs: the Windows app reads `%APPDATA%\deckcraft-edu\tools.toml`, which does not exist on the
  author's machine (their envs are in the WSL file). Separately, `edu.runners` listed only the
  user file: it now adds a trusted deck copy's entries with `from: deck` (runs already used them);
  documentation lookups still use the user's file only, so the Import list filters `from: deck`.
- Real docsets checked (NumPy, C): numpydoc nested `dl` parameters (test), `=<no value>` not C++,
  page titles fenced `text`, comma-list names ranked after exact matches. Refs: F6, P5.4.

## 2026-12-21 — UX15 Edu pane with tabs
- `edu-ui/src/tabs.rs`: the six Edu pane ids share the title "Edu" and draw a `Segmented` tab row
  (upstream's Format pane pattern; icons only when narrow, names in the access tree) before their
  body; a pick runs `view.pane`. `frame` follows the selection once per change while an Edu tab is
  open; `overlay::frame` turns a double-click's Format request into the element's tab. Checked in
  the app (Docs tab open → select the code block → Code tab). Refs: F14b, D-065.
- Noticed: the demo's slide 1 shows its layout's empty title placeholders behind the text (fix in
  the demo generator).

## 2026-12-21 — UX16 labels and the Console tab
- `edu-core::label`: prefixes per kind, lowest free `prefix#n` in the deck, automatic names
  (`Code 265`) told from chosen ones; inserts of code, Markdown/docs, diagram, console and launch
  name the shape with it. `edu.labelElements` (edu-app) relabels automatic names, one undo step.
- `edu-ui::labels`: Label field on top of every tab (`shape.rename` on Enter or leaving; a used
  label refused with a note; refilled when the name changes elsewhere), "Used by" for code
  blocks, the tag over the selection (`paint_overlay`, accent fill, `Ink::OnDark` caption).
  `console_pane` (Console tab): Runs = a code block of the slide by label → `edu.updateConsole
  {source}` (checked to be a code block). Edu tab ▸ Label All.
- Checked in the app on the demo's slide 2: tags, Console tab follows the selection, rename to
  `output`, `code#1` refused, "Used by: output". Test: labels at insert, relabel keeps chosen
  names, undo. Note: seven tabs wrap to two rows at the default pane width (icons; acceptable).
  Refs: F14c, D-066.

## 2026-12-21 — UX17 code palettes
- `edu-code::highlight`: `Seed` palettes (background, text, six accents, band tint) built by
  `build`, which the deck palette now shares; every colour pushed toward black/white until 4.5:1
  on background and band. Solarized light/dark (published values) and ocean/forest/amber/violet/
  rose light and dark. The palette test covers them and checks keyword/string/plain stay apart.
  Rendered all twelve on one slide and looked. Refs: F8b, D-067.

## 2026-12-21 — UX18 interface themes and density
- DeckCraft fixes its root theme (only Light/Dark); `RootEnv` is private in `SlideApp`. Seam S5
  gains `Extension::root` (called in `app.rs` after the app's mode/values) — registered in SEAMS.
- `edu-ui/src/look.rs`: five embedded theme files (`themes/*.json`, our seeds, radii 6–10,
  round wells), Craft built-ins listed too; `look.json` beside `tools.toml`; `root` applies
  `library_theme`/`set_theme` and `density`. `look_ui.rs`: Edu tab ▸ Look (theme, density).
  Test: every file parses, ids unique. Checked in the app: Ocean roomy light, Violet compact
  light and dark. Refs: F8b, D-067.

## 2026-12-21 — UX19 figures from code
- edu-tools: runner `figures` (bool); `plan` adds `EDU_FIGURES` (translated for the tool), and for
  Python `MPLBACKEND=module://edu_figures` with the folder first on `PYTHONPATH` (`;` for Windows
  tools); WSLENV carries them both ways. edu-console: `figure.rs` (temp folder + backend module
  `edu_figures.py`, newest PNG, placement, replace or insert with `EDU_FIGURE_OF`), wired into
  `run_code_here`/`output`; `edu.run` answers `figure`. edu-ui: figure selection shows its label
  and "Made by", code blocks list their figures; Tools pane checkbox.
- Tests: plan vars per platform; a shell runner writes a PNG → picture beside the block, the next
  run replaces its media (one picture). Checked for real: Windows mamba env (matplotlib 3.10)
  from WSL, in the app → `fig#1` beside the block, "Made by: code#1". Refs: F5g, D-068.

## 2026-12-21 — UX20 format bar (P5.6)
- edu-markdown `markup`: `apply(text, selection, Format)` (toggle marks, per-line after block
  markers, spans merged by property, clear) and `html()` for the parser; `Inline` gains
  `underline`, `color` (theme slot or RGB), `font` (index into `Doc::fonts`); layout draws them.
- edu-ui `format_bar`: craft `Bar` on the popup surface in a foreground `Area` (a click on it must
  not reach the canvas), `IconButton`s with `PressFocus::Keep`, colour buttons = font-colour glyph
  with `IconMark::bar` of the deck colour, quiet font `Select`.
- `overlay`: tracks the focused egui text widget's selection; a format becomes a `Pending` edit
  (common prefix/suffix diff) applied through `TextField::replace_selection` one pass after the
  region is selected — the pass after a bar press puts the caret at the end (focus arrival), and
  writing the bound text from outside does too. Found by testing in the app; documented there.
- Checked in the app: Bold, accent 2, Underline in a row on one selection; font list (Ubuntu
  Mono); Esc → slide shows bold orange underlined words and the mono item. Tests: toggles, span
  merge + parse, lists + clear, every byte range of a UTF-8 text. Refs: F6, P5.6, D-069.

## 2026-12-21 — UX18b pane sections, one tab row
- `fields::section` = craft `Section::new` (as upstream's Format pane) with a per-pane salt;
  Code, Markdown, Diagram, Console, Launch, Docs (selected page, import, docsets, bundle — the
  bundle folded at first) and Tools (your tools, the presentation's tools) use it; the bodies
  that returned early became functions (`docs_pane::bundle`, `import_docs::import`,
  `tools_pane::user_tools`). The tab `Segmented` sits in a compact `Bar`, so the seven tabs keep
  one line at the default pane width. Docs pane: the first docsets read goes through
  `session.execute` (no status-bar error when no folder is set) with a hint instead.
- Checked in the app (demo deck): Code, Docs and Tools tabs. Refs: F14b, UX18b.

## 2026-12-21 — Previews for Windows, Linux and web (8cf35c60)
- `check.sh --full`: all 8 steps pass. Built Linux release, Windows (`build-windows.sh`), web
  (trunk) into `~/edu-preview`; demo deck regenerated with slides 11 (matplotlib figure made by a
  run, runner `figures = true`) and 12 (format bar); README updated.
- Ready configs (outside the repo): `config/tools-windows.toml` (Windows paths of the author's
  envs, WSL envs through wsl.exe, runner `python` with figures, docsets on D:, man/pydoc) and
  `config/tools-linux.toml` (+ `config/xdg/` for a trial without touching the user's file). Both
  parsed by `edu.tools`; the Linux one finds the D: docsets. Re-ran slide 11 in the preview app:
  the figure is replaced in place, "Used by: con#2, fig#1".

## 2026-12-22 — UX21 deck tools trusted like Office macros
- Docs first (75345931): VISION F4c/F5h, ROADMAP "Preview feedback 3" UX21/UX22, D-070/D-071.
- `edu-console/src/trust.rs`: `trust.json` beside `tools.toml` (remember flag + SHA-256 of trusted
  copies, via `edu_code::file::hash`; `DefaultHasher` is not stable across builds), reloaded when the
  config path changes (tests). `deck_tools`: trust = session map or remembered hash; hash ignores
  empty sections; new `edu.trustSettings {remember?, forget?}`; `trust()` returns the save error,
  reported as `warning`.
- `edu-ui/src/trust_bar.rs`: craft `Notice` in `NoticeLayout::Bar` over the canvas (canvas hook),
  Warn tone, commands as lines, **Enable Tools** / **Review** / close (session); `pending` cached 1 s
  (it reads `tools.toml`). The open-time status line is skipped while the bar shows. Tools pane
  section **Trusted presentations** (checkbox, count, Forget).
- Bug found while testing: **Embed** rebuilt the copy only from the user's `tools.toml`, so on a PC
  without the deck's tools it erased them. Now it starts from the copy and keeps what the user lacks
  (`kept` in the result). Probably what the author hit ("embed needs my system config").
- Checked in the app with an empty config: bar shown with `py-course: python3 {file}`; Enable →
  `trust.json` written, no `tools.toml`; restart → no bar; Embed keeps the entry and the trust;
  Forget → bar back (access tree). Test: remembered across documents, forget, remember off, embed
  keeps. Refs: F4c, D-070, UX21.

## 2026-12-22 — UX22 edit and re-run code in the slide show
- `edu-ui/src/show_code.rs`: in `show::overlay` each visible code block (same timeline check as
  launch buttons) is an `ui.interact(Sense::click)` target named "Edit code <label>"; click or
  Tab + Enter opens a `TextField` (as `overlay.rs`, code inks) in a scaled `egui::Area` layer
  (block font pt × view px/pt ÷ 13, clamped 1–4) with Run (Ctrl+Enter) and Done (Esc) in its
  top corner. Ops are queued; `frame` applies them with `slide.go` + `edu.updateCode` / `edu.run`
  (quiet `session.execute`); a run blocked by untrusted deck tools asks through the console's
  request (`repl::Retry::Code`). The first update records the original text. At the show's end
  (`app.show` goes None) originals are restored and a Notice bar offers **Keep the Changes**.
- Checked in the app (demo slide 2, preview Linux config): click opens the field, the slide does
  not advance; added `, 100` → Ctrl+Enter → console `mean = 14.55…, max = 100`; Esc closes the
  field and the show stays; show.end → code back to the original, console output kept, bar →
  Keep → code with 100. Tab focuses "Edit code code#1", Enter opens the field. No unit test: the
  logic is UI glue over tested commands. Refs: F5h, D-071, UX22.

## 2026-12-22 — Previews at 209871de
- Linux, Windows (`build-windows.sh`) and web (trunk) rebuilt into `~/edu-preview`; new demo
  variants `edu-demo-tools-{windows,linux}.deckcraft` (tools embedded with `edu.embedToolsFrom`
  from the preview configs, made headless with a temporary `XDG_CONFIG_HOME`); README.txt explains
  how to try UX21 and UX22.

## 2026-12-22 — UX23 run buttons
- Show: `show_code::run_badge` (round ▶ in the launch buttons' colours, `ui.interact` click +
  Enter when focused, named "Run code#1" / "Run again con#1") inside each code block's
  (runnable language) and console's top-right corner; queues `Op{run}` (`edu.run` takes a
  console id too). Editor: the on-slide code field gets the same ▶ right of its top, in an
  `egui::Area` (Foreground) so the canvas never sees the click; it applies the text, then
  `edu.run`. craft's quiet `IconButton` was nearly invisible over a slide, hence the painted face.
- Checked in the app: show ▶ on block → new run, slide unchanged, no field; ▶ on console → run
  again; editor ▶ → text applied and run. Refs: F5i, D-072, UX23.

## 2026-12-22 — UX25 run lifetime and Programs in the show
- `edu-code`: `CodeData.timeout_s` (absent: until the show ends; 0: until the block's slide is
  left; N: at most N s); `edu.insertCode`/`edu.updateCode` take it (null clears: read raw, since
  the param helper hides null — caught by the new test). `edu-console`: a block's N > 0 replaces
  the runner's timeout; `running(uid)` lists unfinished code runs with their block;
  `launch::running_runs`. `edu-ui/src/programs.rs`: the show overlay stops 0-limit runs once the
  show is on another slide, gathers code/launch/console runs; **Programs (n)** toggle in the show
  bar opens a dark list at the slide's top right (label · secs · command, **Stop**), text scaled
  with the slide; show end stops code runs (`show_code::frame`). Pane: "Time limit (s)" field.
- Seam S5 grown: the floating show bar's 520-point width gets `extensions::show_bar_room()` (240
  per extension adding controls); without it **End** and the new toggle were cut off.
- Checked in the app: 0-limit block stopped on slide change; Programs (2) → list → Stop ends the
  process; show.end stops the other; pane shows 0. Test
  `a_blocks_time_limit_replaces_the_runners_and_clears_with_null`. Refs: F5j, D-073, UX25.

## 2026-12-22 — UX24 scroll bars (moved ahead of UX26)
- The author found no scroll bars in the preview; UX24 was planned after UX26, so it went first.
- Engine: `edu.updateMarkdown` takes `scroll_pt` (clamped to the text; answer gives `scroll_pt`,
  `content_pt`), `View.scroll_pt` drawn as the SVG viewBox offset; `edu.updateCode` keeps
  `first_line` at most the last line (`first_line` in the answer); `edu_code::kind::lines`.
  Tests: `a_long_text_scrolls_in_its_window_and_never_past_its_end`,
  `a_long_listing_scrolls_by_lines_and_never_past_its_end`. Two existing tests caught a first
  clamp that also hid the deliberate `first_line` beyond the fit and turned 0 into 1; the engine
  clamp is now the upper bound only, the bar stops at the bottom.
- UI `edu-ui/src/scroll.rs`: bar (track + thumb, drag, page click, wheel), editor on the selected
  element (saves throttled to 80 ms, last position on release), show on each long element
  (queued moves applied on the editor copy, originals restored at the show's end), keys after
  Tab, `show_step` keeps the page. Fixes during the GUI check: an `Area` bar let the canvas move
  the shape (now a widget in the canvas layer); the show removes line notches from `events`
  (read `raw`); a notch is 3 lines of code or 1/8 of a text window; one focus target per bar.
- Checked in the app: editor wheel/drag on code and Markdown, show wheel on both without turning
  the page, Tab → Edit code / bar → arrows and PgDn scroll, show end restores. Refs: F7b, D-072,
  UX24, P5.5.

## 2026-12-22 — UX26 own math engine (parser, layout, drawn symbols)
- Coverage from paper statistics (D-077): Writefull's 100 most frequent LaTeX commands in 300k
  arXiv papers (fractions, `\left/\right`, Greek, sums/integrals, roots, accents, `\mathcal`,
  `\mathbf`, `\text`, spacing, relations, arrows) plus amsmath environments (matrices, cases,
  aligned lines).
- `edu-math`: `ast` (Node tree, TeX classes), `symbols` (Typst names, shorthands, operators),
  `typst` (Typst-math parser), `latex::to_typst_math` (letters as variables, `\over`, old font
  switches), `layout` (TeX-like boxes: class spacing, scripts at 70/50 %, display operators with
  limits, fractions, roots, accents, growing delimiters, matrices, lines), `drawn` (~70 symbols
  craft-fonts lacks — set relations, logic, circled operators, long arrows, dots — drawn as
  strokes or composed from glyphs, so output matches on every platform; system fonts come after,
  a hollow box and a `missing` entry last).
- Isolated interface: `MathEngine` trait, `Request` → `Formula` (path, width, ascent, descent,
  missing), `engine()` returns the built-in `Own`; another library or an external tool replaces it
  there (D-074).
- Found: no bundled font covers ∀ ∈ ⊂ ⟨⟩ ⇒ … (only system DejaVu/FreeSerif do); stroke outlines
  and glyph outlines share a positive orientation, so overlaps fill.
- Tests: relations of fractions, scripts, display limits, growing delimiters, roots/matrices, an
  unknown name errors, seven paper-style LaTeX formulas lay out with nothing missing. Visual check
  rendered to PNG. Wasm build ok. Next: draw formulas in `edu-markdown`. Refs: F7d, D-074, D-077, UX26.

## 2026-12-22 — UX26 formulas typeset in Markdown and documentation
- `edu-markdown`: formula runs hold their source (`Inline::display` for `$$…$$`); the layout asks
  `edu_math::engine()` (Typst first, LaTeX when Typst refuses a source with `\`), places the
  outline as one unbreakable piece, grows the line for tall formulas and centres display ones.
  A refused formula (or one with a glyph-less character) is drawn as marked source and listed
  in `Notes::unset` → the commands' `unset: [{source, reason}]` and `warning`; the panes' status
  line names the first one. The integration test that expected "not supported" now checks the
  new contract (typeset quietly; refused → reason) — intended behaviour change.
- Found with the headless check: Typst `dif` and `RR`/`NN`/… were missing (added). Nesting is
  capped (`MAX_NEST`): `1/1/1/…` and 20 000 nested brackets are refused, not a stack overflow
  (hostile-input test in `edu-math`).
- Demo: slide 13 "Formulas" in the generator. Refs: F7d, D-074, D-077, UX26.

## 2026-12-22 — UX27 Edu tab: Settings and Import/Export menus
- Ribbon: **Import/Export** and **Settings** (gear) groups replace Elements and Look. Settings:
  Tools Pane, Interface Theme and Density submenus (radio marks; `look_ui::submenus`), and
  Check / Repair / Redraw All / Label All under "Edu Elements". Import/Export
  (`edu-ui/src/import_export.rs`): Code from File (file-backed on the desktop, text on the
  web), Markdown from File, Picture (`app.insertPictureDialog`), Documentation Page and Tools
  from File (open their panes), Element Source / SVG / PNG (desktop), Presentation as PDF
  (upstream `export_as`). Picks wait in a static list answered in `frame`.
- New command `edu.exportElement {id, format: source|svg|png, path?}` (`edu-app/src/export.rs`):
  content in the answer without `path`, a file with it (desktop; the web build refuses and says
  so). Test `an_element_gives_out_its_source_and_its_pictures_and_writes_them_to_a_file`.
- Checked in the app: both menus open, the theme submenu marks the current theme and a click
  switches and saves it, the export rows are enabled with an element selected. Not driven: the
  file pickers (zenity windows). Refs: F14d, D-076, UX27.

## 2026-12-22 — UX28 pane text controls, "Animate highlights"
- `fields::size`: Home's size box (type, or pick one of `format::SIZES`) plus Increase/Decrease
  Font Size buttons stepping through the same sizes, in the Code Block and Markdown Text panes
  (the font box was already Home's). Draft + Apply as every pane field (D-050).
- Code pane checkbox renamed "Animate highlights" (author's request).
- Checked in the app: 14 → 16 → 18 with A↑, Apply redraws the block larger. Refs: F1d, D-075, UX28.

## 2026-12-22 — Math: systems of equations and \left…\right sizing
- Author asked whether matrices and braces for systems of equations work. Checked headless: cases,
  pmatrix/bmatrix/vmatrix/Bmatrix, Typst `mat` with dots and `\left\| … \right\|` were right;
  three defects fixed: `\left\{ aligned \right.` (a system) did not align on `=` (`&` was a fixed
  space), `\left[ … \right]` and `\left\langle … \right\rangle` did not grow.
- `&` inside function arguments is now an alignment point (`Node::AlignPoint`); `cases` splits rows
  at it and, when every right-hand column starts with a relation, aligns like equations
  (`ast::Align::Relations`), else keeps value/condition columns. Aligned lines keep the space
  before a leading relation. The LaTeX converter wraps `\left … \right` in `lr(…)`, which takes
  its first and last atoms as growing delimiters (commas inside kept). Tests in `typst.rs`.
  Refs: F7d, D-077, UX26.

## 2026-12-22 — Previews at 78ee3ee8; P3.3b AsciiMath
- Previews rebuilt (`/tmp/educheck/rebuild-all.sh`, `ALL_OK 78ee3ee8`): linux, windows, web, demo
  (13 slides) and its embedded-tools variants; `demo/README.txt` lists the new things. The math
  fixes of 10a0e54d are not in it (noted in the README).
- `edu-math::asciimath`: AsciiMath → Typst math (table with longest match, grammar E/I/S,
  brackets dropped around fraction parts, scripts and arguments, matrices and cases from bracketed
  rows, `|x|`/`||v||`, `text(…)`, fonts, accents, `stackrel`/`overset`/`underset` via `attach`);
  unsupported AsciiMath names are errors; depth guard. `Notation::AsciiMath`.
- `edu-markdown`: markers rewritten to `$…$` with a private-use notation character before
  pulldown-cmark (code spans and fences untouched); math fences become display formulas;
  `style.math` + `math` command parameter; Markdown pane **Formulas** select.
- Design change found by a test: an automatic AsciiMath fallback for `$…$` would draw a mistyped
  Typst name (`frobnicate`) as letters instead of reporting it; dropped (D-078).
- Checked headless: `/tmp/educheck/am.png` (7 formulas, nothing unset) and the new demo slide 14
  (`/tmp/educheck/demo14.png`, generated into `/tmp/educheck/demo-test/` so the preview's demo stays
  matched to its build). Refs: F7a, D-043, D-078, P3.3b.

## 2026-12-22 — Crash: Markdown text shorter than its window
- Found during the GUI check of the Formulas select: inserting a short Markdown text closed the app
  a frame later. Crash log (`<XDG_CONFIG_HOME>/deckcraft/logs/crash-*.log`, has the backtrace):
  `f64::clamp` in `edu_ui::scroll::extent`. `(max >= 1.0).then_some(Extent { pos:
  scroll.clamp(0.0, max), … })` builds its argument even when the condition is false, so a
  negative `max` panicked. Now `then(|| …)` in a pure `text_extent`, with a test that fails
  with the old code. Present since UX24, so in the 78ee3ee8 previews too.
- GUI check done: Markdown pane shows **Formulas** (ComboBox, Automatic → AsciiMath after
  `edu.updateMarkdown {math: "asciimath"}`), `$xy$` typeset as AsciiMath, a bad `math` value is
  refused with its message. Refs: F7b, UX24, D-078.

## 2026-12-22 — P6.1 lesson model and lesson folder (`edu-export`)
- New crate `edu-export` (registered by `edu-app`): `lesson::lesson` (chapters from sections, slides
  with title, notes, hidden flag, Edu elements with their files), `folder::pack` (new/empty folder,
  deck bytes from upstream `save_bytes`, files at the same relative paths; `outside`/`missing`
  reported). Commands `edu.lessonModel`, `edu.exportLessonFolder` (desktop; the web build refuses
  and says so). Import/Export ▸ **Lesson Folder…** (folder picker, saved deck only; status names
  what was left out).
- Tests: `folder` unit tests (inside/outside paths, copy, folder in use refused); integration
  `a_lesson_has_chapters_from_sections_and_its_folder_holds_the_files_its_elements_use` (sample
  deck saved to a temp folder, two file-backed blocks, one outside; the copy reopens and names the
  same files). Not GUI-driven: the folder picker (zenity).
- Open question for the author: P6.3 PDF chapters without Typst (D-079). Refs: F10, F11, P6.1, D-079.
- Seam S6 (`xtask/src/layers.rs`): `edu-export` L6 in the Edu chain before `edu-app`; `edu-math`
  L5, which UX26 forgot (`cargo xtask layers` reported both). SEAMS.md updated.

## 2026-12-22 — P6.2 lesson web page (first part)
- `edu-export::html` + `edu.exportLessonHtml {path, scale?}` + Import/Export ▸ Lesson as Web Page….
  `edu-markdown::layout::{typeset, notation_of}` made public for reuse; `folder::fresh` shared.
- Test `a_lesson_web_page_shows_every_visible_slide_with_its_notes_code_and_formulas` (hidden slide
  left out, Markdown kept, formulas as SVG, a bad formula reported, code and inline HTML escaped,
  folder in use refused). Checked in headless Chromium: the demo deck (14 slides, 2.2 MB) and the
  sample with notes formulas (inline, display, AsciiMath matrix) render correctly.
- Previews rebuilt at e1f54341 (`ALL_OK`): crash fix, AsciiMath slide 14, systems of equations.
  Refs: F10, P6.2, D-080.

## 2026-12-22 — Link targets in Markdown and the lesson page
- `edu-markdown::parse` keeps link targets (`Doc::links`, `Inline::href`); the lesson page writes
  `<a href>` for http(s), mailto, `#…` and relative targets only (test of rejected schemes; the
  integration test checks a `javascript:` link stays text). Slides still draw only the text.
  Refs: F10, P6.2, D-080.

## 2026-12-22 — Console output announced to screen readers (rule 21)
- `edu-ui::news`: per run, the finished lines printed since the last frame (not typed lines) go
  to craft's live region (`runtime::access::announce`, polite); more than 3 are summarised with the
  last one; a waiting prompt is read once. Hooked in the editor consoles (`console.rs`) and the
  show console (`repl.rs`). `edu-tools::run::Snapshot` gained `partial` (unfinished trailing lines).
- Unit test of the counting; in the app a run streamed its lines without trouble, but the
  announcement itself is not observable through the control channel (it lives one frame and the
  channel has no announcement query), so it is not GUI-verified. Closes the STATUS follow-up.

## 2026-12-22 — Documentation providers in the Tools pane
- `edu-tools::edit`: `docs.providers` is an editable section (nested table, keeps `[docs] docsets`);
  `edu.tools` lists it, `edu.setTool`/`edu.removeTool`/`edu.testTool` take it; the Tools pane shows
  it with Program, Arguments (`{symbol}`), Timeout, Default environment, Platform, variables.
- Checked headless on a copy of the test configuration: set `mandemo`, its test ran
  `man --version`, `edu.docsLookup {source: command, provider: mandemo, symbol: ls}` imported the
  page. Unit test in `edit.rs`. Closes the STATUS follow-up. Refs: F6, D-064.

## 2026-12-22 — Preview feedback 7 (UX29–UX31) and AsciiDoc import (L0)
- Requirements recorded first (D-082 PDF chapters as the author designed them, D-083 AsciiDoc
  import, D-084 feedback 7). UX29 `edu-ui::show_console`: strip/grip/Close on show consoles via
  `edu.updateConsole {rect}` and `shape.visible`, put back at the show's end; arrow keys on a
  focused strip keep the show in place (`show_step`, like `scroll`). GUI-checked: strip, grip and
  Close in the access tree; Close hides; 3×→ and Shift+↓ moved the console 30 pt and grew it
  10 pt; the show's end put it back. Found while checking: in the show's canvas a `Response`'s
  own `has_focus()` stays false although egui's memory has the focus, so the strip reads
  `memory.has_focus(id)`; `show_code`'s Enter on "Edit code" uses the response flag (follow-up).
- UX30 `import_docs.rs`: controls above the page, page editable (`max_lines(18)`), `text` param of
  `edu.importDocs` (test extended). GUI-checked with the `man` provider: `ls` page editable.
- UX31 `edu-diagram::templates` (+ `edu.diagramTemplates`), two selects in the Diagram pane, confirm
  before replacing typed source. GUI-checked (Use Template fills source and language; typed source
  asks Replace/Cancel). The examples could not be rendered here (no local renderer; kroki would
  send them out): checked by eye.
- L0 new crate `edu-adoc` (parse, inline, build, command; no dependency; seam S6 rows). Tried on a
  copy of the author's lessons in `/tmp/educheck/lib-src` → `/tmp/educheck/lib-out`; integration
  test of sections, notes, `pycode` function, missing file and no overwrite. Refs: F11c, D-083.

## 2026-12-22 — Style-aware AsciiDoc import (L0b)
- Author: the import ignored box roles (`sN2`, `sN23`…) and colour macros, so slides were
  unformatted and overflowed; reveal.js sizes are nominal, fixed-size pictures scale with them;
  code blocks could not shrink their font.
- `edu-adoc`: `pre` (Asciidoctor-like expansion of includes, attributes, conditionals,
  `.asciidoctorconfig`, `<style>` CSS), `css` (class rules, reveal.js and highlight.js themes,
  `svgtypes` colours), `flow` (reveal-like layout on the nominal canvas, centred inline rows,
  floats, boxes with frames, shrink of overfull slides), `build` rewritten on top of it.
  `edu-code`: `fit` option (Shrink text to fit). `edu-markdown`: `align`, `color`.
- Tried on copies of 1.03, 2.04, 2.05 with `mystyle`, compared by eye with reveal.js screenshots
  from headless Chromium (local files only): grids of boxes, coloured frames, floats, title slide
  close to the page; a scrolling fixed-height box keeps its listing readable (2.04 slide 22).
  Shrunk: 1.03 one slide (73 %), 2.04 three (≥ 96 %), 2.05 five (≥ 91 %).
- Not reproduced: `%step`, footer, League Gothic (not installed), overflow. Refs: F11c, D-083, D-085.

## 2026-12-22 — Python without a runner, web pictures on import (L0c)
- Author: imported decks said no tool runs `.py` files even after loading the tools file and
  enabling an environment; pictures on the web stayed links. Cause of the first: the author's
  `tools.toml` holds environments only, no runner.
- `edu-tools`: `Tools::runner_or_python` (built-in Python runner on the chosen, marked `default`,
  or first own-platform environment), used by `edu.run`, `edu.launch` and the show's console;
  env `default` key and a Tools pane checkbox; `web` module (agent shared with Kroki, `get`).
- `edu-adoc`: `download_pictures` (default on) downloads web pictures and backgrounds into a
  temporary folder before layout. On 2.05: 2 of 4 downloaded; a dead link (redirects to an HTML
  page) and a ResearchGate 403 stay links and are listed.
- Whole course imported for the author: `PerceptionML/Lessons` (read only) →
  `~/edu-preview/library/all-lessons` with `mystyle`. Refs: F4, F11c, D-086.
- Found by importing the whole course: `pyexe::file.py?a&b` lost its arguments (the course's
  demo server starts the file with `a b`), and single-quoted attribute values (`fname='mailer'`)
  kept their quotes, so `pycode` found no function (20 failed steps). Both fixed (parse test
  extended); launch buttons now carry the arguments.

## 2026-12-23 — Source fields capped in height
- Author: with a long listing the Code pane's field grew past the controls below it. The shared
  `fields::editor` (Code, Markdown, Diagram source) now passes craft's `TextField::max_lines`:
  the rows that fit in 40 % of the window (never fewer than its starting lines); past that the
  text scrolls inside. Unit test drives a headless egui frame (fails without the cap: 5613 px of
  700). Refs: UX4.

## 2026-12-23 — Default Python over deck runners; activated PATH
- Author: with `winmambadevel` ticked, runs still used a Python without `cv2`. Reproduced
  headlessly with a Windows build of `deckcraft-cli` and a copy of the author's `tools.toml`
  (`APPDATA` through `WSLENV`): the built-in runner picks the devel interpreter, and the program
  starts. Likely causes left: a trusted demo deck's own Python runner (WSL `keras_jax`, no
  `cv2`) beat the mark, or a program started `python` from the system `PATH`. Both addressed
  (D-087): `Tools::add_deck`, PATH activation in `plan`. Tests: config + plan. Refs: F4, D-087.

## 2026-12-23 — SVG pictures with text and embedded photos (D-088)
- Author: 2.03 slides 7, 9, 10 lacked text and graphics. Their pictures are SVGs exported by a
  slide tool: labels as `<text>`, photos as `data:` PNGs; D-029 drew neither. Seam S2 now uses
  craft-svg `tree-render` with a usvg font resolver over `FontDb::global()` and craft-svg's data
  URL resolver (linked files never read). IJG statement added to NOTICE/ATTRIBUTION for
  `jpeg-encoder` (allowlisted with that condition). Render test added; 2.03 re-rendered: labels,
  photos and formulas now show. `check.sh --full` passed (wasm included). Refs: F11c, D-088.

## 2026-12-23 — Documentation blocks imported (D-089)
- Author: cvhelp blocks were left as a generic note. The import now looks each up
  (`edu.importDocs`, Python source) with the Default Python environment (option `docs`).
  2.03 with the author's devel env (Windows, from WSL): 8 pages in 5.6 s, e.g.
  `cv2.findChessboardCorners` with signature, brief and description. A long page still runs past
  the slide's bottom (docs pages don't scroll yet). Test in edu-app (python3; skipped without).
  Refs: F6, F11c, D-089.

## 2026-12-23 — 16:9 slides from AsciiDoc (D-090)
- Author: on a 16:9 screen the imported slides should adapt. Importer option `aspect`
  (`Look::slide_w`; content scale unchanged, centred), menu entries "… as 16:9 Slides…".
  2.03 as 16:9: 1280×720 renders, content centred, footer band across. Test in edu-app.
  Refs: F11c, D-090.

## 2026-12-23 — Lesson library: Lessons pane, show panel, deck links (D-091)
- Author: "how do I navigate the whole lesson tree?". New crate `edu-library` (scan, outline
  cache, `edu.libraryOpen/Contents/Search/GoTo`, relative paths only), registered by `edu-app`;
  seam S6 rows for it. `edu-ui`: **Lessons** pane (Edu ▸ Course ▸ Lessons), show panel (control
  bar Lessons / Ctrl+L, find field focused, Esc closes; opaque, keeps the show bar free), launch
  buttons to a `.deckcraft` open it. GUI-checked on `~/edu-preview/library/all-lessons` (63
  decks): pane opens 2.03 slide 11; in a show on 2.03, the panel opened 3.02 slide 8 and the
  show went on there. Tests: edu-library (scan + it), edu-console (launch to a deck).
  Not done: L1 `library.toml` order, Edu elements in the contents, L4 start page.
  Refs: F11b, L1, L2, L3, D-091.

## 2026-12-23 — UX32 several figures per run, Insert Figure (D-084)
- `edu-console/src/figure.rs`: every PNG of a run, in order, to `fig#n`, `fig#n.2`… (tag
  `EDU_FIGURE_N` in `edu-core::element`), new ones after the previous; `edu.insertFigure`
  (placeholder picture); `edu.runOutput`/`edu.run` answer `figures`. UI: Edu tab ▸ Run ▸ Figure
  and the code block's context menu. Tests: placement unit test, edu-console it (two figures, the
  first in the inserted placeholder). Refs: F5g, UX32, D-084.

## 2026-12-23 — P6.3 lesson as book PDF (D-082)
- `edu-export/src/book.rs` + `edu.exportLessonPdf {path, paper?, orientation?, deck?}`; menu
  Edu ▸ Import/Export ▸ Lesson as Book PDF…. Tried on the re-imported 2.03 (98 visible slides):
  60 A4 pages in ~30 s (dev build); headings kept with their slide. Test in edu-app (cited element
  right after its paragraph, slide picture before uncited notes, no page ends with a heading).
  Limits: bookmark per page, no figure numbering, text not searchable (pictures). Refs: F10, P6.3, D-082.

## 2026-12-23 — Links open in the slide show
- `edu-markdown` layout records link boxes (one per link per line), `kind::links`; `edu-ui`
  `show_links.rs`: a Link control per box on visible Markdown/docs elements (hand cursor,
  tooltip with the URL, focus ring, Enter), opening only `safe_url` targets. GUI-checked (access
  tree: one "Link https://…" control, `javascript:` none; focus ring). Also checked: Enter on a
  focused "Edit code" in the show opens the field (the STATUS follow-up was not a bug).
  Test: edu-markdown it (boxes inside the column, one per line, a long link on each line).

## 2026-12-23 — L1 library.toml (D-091)
- `edu-library::scan::{list, tree_text}`, `edu.librarySaveTree {replace?}`, `edu.libraryOpen`
  answers `order` and `warning`; Lessons pane: Save Library Tree / "In the order of
  library.toml", warnings shown. Unit test: saved tree equals the scan; hand edit reorders,
  renames, drops missing and `..` entries with a warning; a broken file falls back.
  Refs: F11b, L1, D-091.

## 2026-12-23 — Phase 6c proposed; B1–B3 (backslashes in formulas, wheel in the show, text size)
- Author's request: integrated library from `Classroom25_30/Documents/chapters` (newer: `pres.adoc`
  slides + `ita.adoc`/`eng.adoc` chapters, new extensions) and `PerceptionML/Lessons`; book syntax
  in notes; HTML/Word/PDF export from the notes; wheel never turns slides; docs text size; envs
  per platform (WSL from Windows). Proposal recorded: F15, F11d, F7e; D-092–D-097; Phase 6c B1–B14.
  Survey: new lessons map onto old ones by shared pictures (CV_3 ↔ 2.02, CV_9 ↔ 2.09/2.10,
  DL_2/SKL1–4 ↔ 3.04–3.07…); 20 of 90 `pyexe` scripts live only in the older tree.
- B1 (D-097): `edu-math` AsciiMath drops `\` before letters and brackets (`neq`, `hslash`, `mathrm`
  added); `edu-markdown` and `edu-adoc` close `stem:[…]` at the first unescaped `]` when brackets
  don't balance (Asciidoctor's rule). Tests in all three crates.
- B2 (D-096): `edu-ui::scroll::show_step` undoes a slide move caused only by wheel/touchpad input
  (raw events, no key or button press); `look.json` `show_wheel_turns`, Settings menu check item.
- B3: `edu.textSize {id, by}` (edu-app, test: other slide, range, one undo); Documentation pane:
  selected page size + new page size (14 pt); show Ctrl+[ / Ctrl+] over an element.
  GUI check of B2/B3 pending (batched with B14). Refs: F7e, F7a, D-096, D-097.


## 2026-12-23 — Phase 6c B4–B8: book notes, one book model, PDF/HTML/Word writers
- B4 (D-092): `edu-export::notes` parses notes (headings, `![cap](@label)` / `@slide` / file
  placements, `@label` references outside code, `::: it|en|speaker` divs, fence-aware);
  `edu-export::model::Book` numbers headings and floats per level-1 chapter (two passes), puts a
  cited but unplaced element after its first citing paragraph, keeps one language, lists missing labels.
  Notes without book syntax keep D-082's behaviour.
- B5: `book.rs` (PDF) consumes the model: numbered italic captions. B6: `html::book_page`
  (contents, ids, `<figure>`, links; pictures in `<stem>_files/`). B7 (D-093): `docx.rs` writes
  CommonMark for `craft-markdown` → `craft-wordmodel` → `craft-docx`; formulas as PNG pictures.
- B8: `edu.exportBook {path, format?, lang?, paper?, orientation?, deck?}` (format from the
  extension); `edu.exportLibraryBook` (edu-library: one chapter per lesson, built deck by deck);
  Import/Export ▸ Lesson as Book… / Library as Book… (PDF, Word, HTML filters) and Book Language.
  Word deps are desktop only. Tests: model numbering/placement/language, HTML ids and links,
  `.docx` zip, library chapter order. GUI check pending (B14). Refs: F15, D-092, D-093.

## 2026-12-23 — Phase 6c B9: newer Asciidoctor macros
- Survey of `Classroom25_30/Documents/chapters`: `arrow::` 13 uses, `clsstyle::` 20 (classes
  `fit`, `centering`), `pyexe::` 162; `smartspan`, `wstyle`, `pycode`, `runcode` unused there
  (`pycode` and `[runcode]` were already read).
- `edu-adoc`: `Item::Arrow` → `rightArrow` preset with the macro's proportions (adj 30 %/35 %),
  square of the smaller side (the SVG keeps its square viewBox), filled, no outline, rotated;
  `pre.rs` turns `clsstyle::name[decls]` into a `.name { decls }` rule of the sheet. Tests: pre
  (rule reaches the sheet), edu-app import (square, rotated arrow). Refs: F11c, F11d.

## 2026-12-23 — Phase 6c B10: chapters merged into notes (D-098)
- `edu-adoc::chapter`: `sections` (parsed chapter → book Markdown: headings by level, fenced
  listings incl. `pycode` files, placements), `align` (greedy by picture file names, then titles,
  never back), `merge` (`::: speaker` + `::: <lang>`). `build` labels slide pictures `img#n` and
  records each slide's title and pictures; `edu.importAsciidoc` `chapters` (default: `ita/it/eng/en.adoc`
  beside a sole lesson), answer `chapters: [{path, lang, sections, slides}]`; folder import skips
  merged chapter files. `Item::Picture.caption` from block titles.
- `edu-export::model`: book-driven lessons (notes with headings) get no automatic headings or
  slide pictures. Tests: chapter unit test (sections, alignment, merge); edu-app import of
  pres+ita → notes, HTML book with "Figura 1.1", speaker notes left out.
- Real run: CV_3 → `/tmp/edux/cv3/book.html`, 19 headings, 20 figures. Refs: F15, F11d, D-098.

## 2026-12-23 — Phase 6c B11: course.toml + edu.importCourse (D-094)
- `edu-adoc`: `assets: [folder | {from, to}]` copied into the deck's folder before the build
  (limits 20 000 files / 2 GB, links and dot files skipped, existing files kept); `Place.own`
  looks there first, so code files, launch buttons and book pictures are relative inside it.
- `edu-library::course`: `edu.importCourse` reads the manifest (serde, untagged asset), runs
  `edu.importAsciidoc` per lesson into `<target>/<out>/<name>.deckcraft`, keeps existing decks,
  writes `library.toml` (`scan::tree_text`) in manifest order. Tests: manifest parse (unit);
  edu-app: self-contained library, launch file `demo/run.py`, sources untouched, re-run keeps.
  Refs: F11d, D-094.

## 2026-12-23 — Phase 6c B12: logical environments (D-095)
- `edu-tools::config`: `Tools.aliases`, `resolve_env(name, host)` (own name → alias candidate of
  the host's platform → one it can start, Linux from Windows via wsl.exe → Default Python), used
  by `Tools::env` so every run path (code runs, launch buttons, REPL, docs, Test) resolves aliases;
  deck aliases merged like envs. `edu.importAsciidoc {env}` → code blocks and launch buttons;
  `course.toml` `env` per lesson. Tests: alias resolution per host (unit), course env reaches the
  launch button (edu-app). Refs: F11d, F4b, D-095.

## 2026-12-23 — Phase 6c B13: integrated library built (D-099)
- `course.toml` (72 lessons: newer `chapters/*` + older lessons not covered, 8 groups) →
  `~/edu-preview/library/classroom`: 2805 slides, 1 failed step left (a lesson's `pycode` names a
  function its file lacks), 8 local files missing in both trees. Chapter merges: CV_1–CV_9, OS_1
  (it + en, en aligned like it), Drones. Books exported (HTML/PDF/Word); Vision library book.
- Fixes found on the way: `search` folders (`edu.importAsciidoc`, `course.toml`); type/size
  clamps; `font-size: %`; captions with links (`notes::placement` takes the last `](`);
  translations reuse the first chapter's alignment when section counts match; one `{python}`
  runner follows its env's platform; Windows hosts start Linux envs via `wsl.exe`; element env
  unknown → runner's default_env. Sample run: CV_2 `cv2.__version__` in `wsl_med` (exit 0) and,
  with the proposed aliases, in `winmambadevel` through interop (exit 0); with the current
  tools.toml the block's `opencv` falls back to `wsl_keras_jax`, which lacks cv2 (exit 1): aliases
  needed. Refs: F11d, D-094, D-095, D-099.

## 2026-12-23 — Phase 6c B14 (part): GUI checks
- Desktop app with `--control`: book menu items and Book Language radios present with roles and
  `toggled` state; show: wheel never turns slides, keys/clicks do, the setting turns it back on
  (verified, then reset); Ctrl+] in the show grows the Markdown under the pointer. Found: grown
  text overflows the element's box (no clip/scroll) — open. Screenshots in `/tmp/edux/`.

## 2026-12-23 — Previews rebuilt; aliases in the author's tools.toml
- Author: Windows DeckCraft closed, aliases approved. `[aliases]` appended to
  `~/.config/deckcraft-edu/tools.toml`; previews linux/windows/web rebuilt from f77ca5b4 (old exe
  removed first); the Windows exe starts (fresh log), test instance stopped by PID.

## 2026-12-23 — Old preview libraries removed
- Author's request: removed `~/edu-preview/library/{all-lessons,all-lessons-16x9,lib-src,lib-out,revealJS,styles,.asciidoctorconfig}`
  and `~/edu-preview/adoc-demo`. Kept: `library/classroom`, `library/classroom-books`, `demo/` (Edu feature showcase).

## 2026-12-23 — B15–B17: formulas, book pages and code colours, documentation envs
- Author's feedback on the books (CV_4 PDF cut listings; Word matrix drawn as letters; Word and
  HTML code uncoloured) and on docs notes ("no Python environment is marked Default Python").
- B15 (D-100): edu-math reads AsciiMath that is plainly LaTeX as LaTeX; `[stem, latexmath]`
  imports as a latexmath fence. B16 (D-102): `book.rs` splits long blocks (chunks, then lines;
  fence/header repeated), listings set as coloured text named as the element; HTML notes code
  highlighted; Word code lines coloured after `craft-markdown` reads them. B17 (D-101):
  `Tools::docs_envs`, import tries envs until one has the module, memo per module.
- Tests: edu-math (LaTeX in AsciiMath), edu-adoc (stem positional), edu-tools (docs order),
  edu-export docx (coloured code), edu-app (long listing over pages). Refs: F7a, F7d, F15.

## 2026-12-23 — B18–B19: show buttons, console scrollback, Lessons tree (D-103)
- show_code: Stop and environment pill beside ▶; hidden consoles skipped (badges and scroll bar).
  edu-console: `kept_lines` setting, `back` scroll, `window()`; scroll.rs handles consoles.
  library_pane: craft `List` tree; seam S5 `home` (backstage Home section).
- GUI-checked (WSLg, port 7991): Home shows the Lessons tree; folders/decks expand; double click
  opened CV_3 at slide 1 and closed Home; show slide 10: env menu listed 6 envs without turning
  the slide, run in wsl_med, console with scroll bar; Close removed the buttons (bar fix after).

## 2026-12-23 — B20: library and books rebuilt, previews; binary size analysis
- 16 decks whose docs blocks had been left as notes (no Default Python) moved to
  `/tmp/edux/backup-decks` and imported again with `edu.importCourse`: all docs looked up except
  3 genuine symbol errors (CV_8 `cv2.AKAZE`, `cv2.BRISK_create`; DL_1.Capitolo
  `CascadeClassifier.DetectMultiScale`). Books re-exported (CV_3, CV_4, Drones, OS_1 it/en): CV_4
  matrix drawn (no math-source left), code coloured; one CV_3 formula (`\xrightarrow`) unsupported.
- Previews at 3c7963a9: linux and web replaced; the Windows exe is at `windows/deckcraft.exe.new`
  because the author's DeckCraft was running (swap after closing it).
- Size of the 309 MB Linux binary: ~72 MB symbol table (not DWARF: `debug = 0`; `strip` → 237 MB,
  xz → 66 MB), `.text` 132 MB (generic UI code: `craft_ui_contract` monomorphised per widget,
  ~49 MB; Edu crates ~2.3 MB), `.rodata` 77 MB of which ~70 MB embedded fonts (LXGW WenKai
  13.9, Shippori Mincho 8.7, BIZ UD 15.5, Nanum 2.1…), unwind tables ~19 MB.

## 2026-12-23 — B21: built-in Python runner run again; show Lessons tree; size comparison
- Bug: a console keeps the runner name of its last run; for the built-in Python runner that is
  `python (built in)`, not a `tools.toml` entry, so the second run failed with BadParams. New
  `Tools::named_runner` maps that name back to `runner_or_python` (on the run's environment);
  used by `edu.run`, launch buttons and the REPL. Test in edu-tools config tests.
- Show Lessons panel (Ctrl+L): uses `library_pane::tree` (shared with the pane and Home), so
  folders, presentations, chapters and slides are the same compact tree; double click opens a
  presentation at its first slide. GUI-checked on WSLg (three runs in a row, tree, double click).
- Size vs the official 0.20.0 portable (deckcraft.exe 133.9 MB, MSVC): ours 318.8 MB (MinGW):
  ~102 MB COFF symbols in the exe (MSVC keeps them in the .pdb), `.text` 126.9 vs 52.5 MB
  (upstream grew 1079 commits / +122 crates since v0.20.0; GNU toolchain; Edu ~8 MB),
  fonts the same (~70 MB in both). lld `--icf=all` on Linux saved only ~6 MB.

## 2026-12-23 — B22/B23: figure handles in the show; links to course folders
- `show_console` handles `edu.figure` pictures too (`What::{Console, Figure}`); figure resize
  keeps the ratio (test). D-104.
- `edu_tools::link` (symlink / Windows symlink or junction), `assets[].link`, `link_assets`,
  `[[link]]` in course.toml; kept decks get missing links on a re-run (edu-app test). D-105.
- Classroom course.toml (backup `/tmp/edux/course.toml.bak`): 6 `[[link]]` media folders, CarData
  for DL_1.*, diabetes.csv for DL_2.*; re-import made 15 links. Two demo files are missing in the
  sources too (CV_7 `6.heatmap/labels.txt`, `findContours.py` → `../../imgs/…`).

## 2026-12-23 — B24/B25: show slide number; most open presentations
- `edu-ui/src/open_limit.rs`: show overlay "n / N" (setting), frame hook that runs the new
  `edu.closeOldest {keep}` (edu-library, test) when the open count passes `max_open`. D-106.

## 2026-12-23 — B26: Your Templates; grip fix
- `edu-library::templates` (`edu.templates`, `edu.newFromTemplate`, test), `edu-ui::templates_ui`
  (tiles with first-slide pictures), seam S5 `Extension::new_page` in `backstage/files.rs`.
- Course template built from CV_3's masters (`/tmp/edux/tpl`), installed in the WSL user folder;
  previews get it in `templates/` beside the program.
- GUI (WSLg, XDG_CONFIG_HOME=/tmp/edux/xdg so the author's files stay untouched): Home and New
  show the template, a click makes Presentation1 with 4 slides; show: figure moved, resized with
  its ratio, closed; slide number "2 / 2"; most-open 3 with 14 recovered unsaved decks kept them
  and said so. A grip drag used to end the show (press reached the show): fixed in `show_step`.

## 2026-12-23 — B27/B28: feature deck; ROADMAP open work
- Feature presentation (Italian, 15 slides on the course template, live code blocks, formulas,
  table) built with `deckcraft-cli run` by `~/edu-preview/demo/feature-deck-build.py`.
- ROADMAP: every open item moved to **Open work** at the end, grouped W1–W9 from polish to
  upstream relations; L5 ticked (assets copied or linked), L4 split (web part → L4b); new items
  W1.1–W1.3, W2.1–W2.3, R2 `.deckcraft` unused media.

## 2026-12-23 — B29: previews rebuilt, stripped
- Linux, Windows (GNU cross build) and web rebuilt at 7eb21532 (`~/edu-preview/BUILD_COMMIT`).
- Executables stripped for the previews (symbols are not needed there; unstripped builds stay in
  `target/`): Windows `deckcraft.exe` 320 → 227.6 MB, Linux `deckcraft` 312 → 238.7 MB,
  `deckcraft-cli` 122 MB. Course template copied to `templates/` beside each program.
- Open: Windows Python cannot follow WSL symlinks over `\\wsl.localhost`; the author's python
  runner needs `figures = true` for pictures on the slide; recovered "(Recovered)" test decks
  pile up in the WSL session; upstream timing test `many_character_runs_are_not_quadratic` is
  flaky under load (passes alone).
