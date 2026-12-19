# ROADMAP

> Tick tasks as they are done (`[x]`), add an ID reference to new tasks, keep phases in order.
> Requirement IDs (F*, C*) refer to [../docs/VISION.md](../docs/VISION.md).

## Phase 0 — Setup and upstream study
- [x] P0.1 Fork, run `bootstrap.sh`, kit committed on `edu/main`
- [x] P0.2 Desktop app runs under WSLg; CLI smoke render OK; `cargo xtask wasm` OK
- [x] P0.3 VS Code Remote-WSL with the Claude Code and rust-analyzer extensions installed in WSL; `/edu-resume` works
- [x] P0.4 Read upstream `docs/architecture.md`, `AGENTS.md`, `docs/file-format-parity.md`, `docs/control-protocol.md`
- [x] P0.5 Fill the *Upstream map* in `ARCHITECTURE.md` (ShapeKind, render pictures/SVG, format, pptx tags/svgBlip, command registry, panels, theme tokens, layers)
- [ ] P0.6 Refine seams S1–S6 in `SEAMS.md` with exact files; decide O2
- [ ] P0.7 Verify the Windows build from WSL (`edu/scripts/build-windows.sh`, gnu target; try `cargo xwin` if it fails); decide O4
- [ ] P0.8 Verify WSL interop for runners: start Windows `python.exe` from WSL with a webcam demo, check stdout streaming (`-u`), Stop (process tree), cwd on the Linux file system, conda env DLL paths

## Phase 1 — Proof of concept: generic extension element (C1, C3, F1, F9)
- [ ] P1.1 Seam S6: `edu-core` crate in workspace and layers (empty crate with docs header)
- [ ] P1.2 Seam S1: `ShapeKind::Extension` + model tests
- [ ] P1.3 `edu-core`: envelope, `ExtensionKind` trait and registry, fallback (SVG + PNG) helpers
- [ ] P1.4 Seam S2: render the fallback; verify on screen and in PDF
- [ ] P1.5 `edu-code`: inline code → syntect → SVG fallback; command `edu.insert_code`
- [ ] P1.6 Seam S3: `.deckcraft` round-trip test
- [ ] P1.7 Seam S4: PPTX round-trip (picture + svgBlip + tags); manual check in PowerPoint and LibreOffice
- [ ] P1.8 Seam S5: minimal overlay (scrollable code) + style panel (font, size, theme, line numbers)
- [ ] P1.9 Demo deck in `edu/examples/`; screenshots; draft upstream proposal (DEVELOPER_GUIDE §E)

## Phase 2 — File-backed code and editing (F2, F3, F8)
- [ ] P2.1 Region parser (VS Code / generic / Asciidoctor) + symbol extraction (Python) + tests
- [ ] P2.2 Resolution cascade + badges + relink dialog
- [ ] P2.3 Drift detection (hash) + refresh-snapshot command
- [ ] P2.4 In-place editor overlay (reuse egui code editor + syntect layouter)
- [ ] P2.5 Write-back with diff preview (`similar`), permission and staleness checks
- [ ] P2.6 Full style model (wrap, scroll x/y, theme from deck tokens) + deck-level style presets

## Phase 3 — Markdown and math (F7, F8)
- [ ] P3.1 Decide O3 (Typst+mitex vs alternative), measure WASM size
- [ ] P3.2 `edu-markdown`: comrak AST → layout → SVG (headings, lists, code, tables)
- [ ] P3.3 Inline and display math
- [ ] P3.4 Editing overlay (source/preview) + style
- [ ] P3.5 `edu.diagram`: external renderers (Kroki URL list, local CLI), cached SVG, editing overlay

## Phase 4 — Tools and execution (F4, F5, C5)
- [ ] P4.1 `edu-tools`: `tools.toml` model with `toml_edit`, user config path, placeholders, environments
- [ ] P4.2 In-app tools editor panel (add/edit/test runners and environments)
- [ ] P4.3 Embedded copy in deck + trust/import dialog
- [ ] P4.4 Process runner (desktop only): streaming output, stdin, timeout, stop; WSL ↔ Windows interop (path translation, process-tree stop)
- [ ] P4.5 `edu.console` element + Run button on `edu.code`
- [ ] P4.6 `edu.launch` element (demo programs, args, cwd, single instance, Stop)
- [ ] P4.7 `edu-runner` service (HTTP + WebSocket over `edu-tools`; 127.0.0.1, Origin check, allowlist); used by the web build

## Phase 5 — Library documentation (F6)
- [ ] P5.1 Freeze doc bundle v1 (FORMATS.md §4, with sections) with a sample bundle
- [ ] P5.2 Rewrite the legacy `cvhelp.py`/`pyhelp.py` as a bundle provider: normalisers RST/numpydoc, Google, Doxygen (OpenCV rules + macro table); image download
- [ ] P5.3 `edu-docs`: import, index, search
- [ ] P5.4 `edu.docs` element: tree + page view + excerpts (sections, max lines) (reuses `edu-markdown`)

## Phase 6 — Lesson export (F10)
- [ ] P6.1 Lesson model (slides + notes → chapters) + lesson-folder packaging (F11)
- [ ] P6.2 HTML export (highlight, copy, collapse; run/launch through `edu-runner`; optional Pyodide run)
- [ ] P6.3 PDF chapters via Typst (bookmarks, links, attachments, per-chapter figure numbering, cross-references)
- [ ] P6.4 Slide PDF with vector fallbacks (upstream `pdf`)

## Phase 7 — Upstream contribution
- [ ] P7.1 Issue/discussion with PoC demo
- [ ] P7.2 PR with seams S1–S5, if welcomed

## Backlog (not scheduled)
Import of legacy AsciiDoc lessons (custom macros → Edu elements) · bilingual decks IT/EN ·
smart navigation (LSP/tree-sitter) · remote Jupyter kernel runner · debugging (DAP) · nightly CI
