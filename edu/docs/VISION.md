# DeckCraft Edu — Vision & Requirements

> Source of truth for **what** we build and **why**. Architecture lives in
> [ARCHITECTURE.md](ARCHITECTURE.md), progress in [../progress/STATUS.md](../progress/STATUS.md).
> Every requirement has a stable ID; reference IDs in commits, ROADMAP tasks and LOG entries.

## Purpose

A fork of [storytold/deckcraft](https://github.com/storytold/deckcraft) (pure Rust presentation
app, MIT/Apache-2.0) extended for **teaching programming**. It replaces a workflow built on
Asciidoctor + Slidev with heavy custom extensions: those produce good output but are inflexible,
and editing always goes through Markdown/AsciiDoc source. Goal: WYSIWYG editing of rich,
interactive teaching material, while keeping full compatibility with upstream DeckCraft and PowerPoint.

## Guiding constraints

| ID | Constraint |
|----|------------|
| C1 | **Track upstream cheaply.** All new code in `crates/edu-*`; upstream files change only through small, registered *seams* ([SEAMS.md](SEAMS.md)). Upstream updates are merged regularly. |
| C2 | **Follow upstream rules** (`AGENTS.md`): pure Rust, no handwritten JS/TS, no webviews, no `unsafe`, clippy clean, **WASM build must keep working**. This keeps a future upstream contribution possible. |
| C3 | **Graceful degradation.** Decks open in upstream DeckCraft, PowerPoint and LibreOffice, showing a faithful static (vector) rendering of every Edu element. |
| C4 | **Platforms:** Linux/WSL2 first, then Windows and macOS desktop, plus the **web build**. Android is out of scope (the web build covers it). |
| C5 | **Safety.** Opening a deck never executes anything. Running external tools always needs explicit user trust. |
| C6 | **Proof of concept first.** Build a working PoC, then propose the generic extension hook upstream. |

## Functional requirements

| ID | Requirement | Acceptance criteria |
|----|-------------|---------------------|
| F1 | **Code blocks** with syntax highlighting, inline or loaded from a file | Highlighting for at least Python, C/C++, JS/TS, Rust, Java, shell, PowerShell, JSON, YAML, TOML, CSS, HTML/SVG, Markdown and AsciiDoc. Theme selectable. **The block is a window on the code**: its width and height choose how many columns and lines show, at the chosen font size; resizing never stretches the text, the picture is redrawn (D-033). Optional **line numbers** and **highlighted lines** (a band behind chosen lines, to point at them while teaching); a first visible line scrolls the listing. Smart navigation (outline/go-to) is *backlog*. |
| F1b | **Code walkthrough steps** (first part done in P2.6d, D-040): with **interactive** set, the highlighted ranges (`3, 5-7` — each comma-separated range is one region) are shown one at a time in the slide show | During the show the block starts without highlight; each advance highlights the next region alone, after the last one the show moves on; going back undoes regions first. The slide's own animations play before the regions. Only in the slide show: editor, pictures and exports show every region. Later: moving the visible window with the step, PPTX/HTML export of the steps (O7 (a)). |
| F2 | **File-backed code**: show a whole file, a **named region** (preferred), a **symbol** (function/class by name, no markers needed) or a line range X–Y | Region markers compatible with VS Code (`#region name` / `#endregion`) and Asciidoctor (`tag::name[]` / `end::name[]`). Symbol extraction for Python first (indentation-based, keeps decorators and docstring). An embedded snapshot is always stored. Resolution order: file → relink by name and region → snapshot, with a visible badge. File drift is detected by hash. |
| F3 | **Editing code in place**, with write-back to the external file | Edit inside the slide. Writing back shows a diff and needs confirmation; it checks write permission and refuses silently overwriting a file that changed. |
| F4 | **External tools** (interpreters, compilers) configured in a TOML file **editable inside the app** | User-level `tools.toml` plus a copy embedded in the deck. A missing tool is offered for import from the embedded copy, only after showing the commands and getting confirmation (C5). Comments and formatting of the TOML are preserved. |
| F4b | **Environments and cross-OS interpreters** | Named environments (venv/conda/mamba) selectable per deck or per element. From WSL, Windows interpreters (`python.exe`) can be launched directly through WSL interop, with automatic path translation (`wslpath -w`). This is essential for webcam and GUI demos (computer vision). Environment activation is supported for conda envs on Windows (DLL paths). |
| F5 | **Run buttons** on code blocks, with output in a console element | Streams stdout/stderr, supports stdin, timeout and stop. Works across WSL ↔ Windows in both directions. |
| F5e | **Run diagnostics on screen** (later, with F5) | When a run or launch fails (non-zero exit, crash, signal, missing interpreter, timeout), the console shows a readable diagnosis: exit code or signal, the last stderr lines, the traceback with file/line linked to the code block's lines when they match, and the exact command used. A **Retry** action runs it again after the code is fixed in place. Works in the editor and in the slide show. |
| F5f | **Interactive console during the show** (later, with F5) | From the slide's context menu (or another control reachable by keyboard in the slide show) the presenter opens an interactive console (REPL) of a runtime/environment defined in `tools.toml` (e.g. Python in a chosen conda env, with its start-up commands), to show features on the fly. It runs in a panel or overlay over the show, its working directory is the lesson folder, and closing it (or ending the show) stops the process. Only `tools.toml` runtimes can be started (C5). |
| F5b | **Launch element** (`edu.launch`): a button that starts a demo program from the lesson's `demo/` folder | Arguments, working directory = the demo's folder, optional console (GUI demos open their own windows), **Stop** button, single-instance policy (a new launch stops the previous one). |
| F5c | **Local runner service** for the web build and for exported HTML | Small Rust binary (`edu-runner`) that exposes the same runner logic as the desktop app (shared `edu-tools` crate) over HTTP + WebSocket. Binds to 127.0.0.1 only, checks Origin, runs only `tools.toml` runners and files from the lesson folder. Running edited snippets requires an explicit start-up flag. One Linux binary in WSL can still launch Windows interpreters. Replaces the legacy Flask server. |
| F5d | **Process lifetime tied to the slide** (later: after the first demonstrator is stable) | Each process belongs to the element that started it, with `lifetime` = `slide` (stops when its slide is no longer shown, after a short grace period), `show` (stops when the show ends) or `manual` (Stop only). "Shown" means the displayed slide (hidden slides, custom shows, zoom, Presenter View included). Stop escalates: close the frame pipe → `quit` on stdin → `taskkill /T /F` on the Windows PID after a timeout. Show end, app exit and app crash stop every process; the camera is always released. |
| F6 | **Library documentation**: import and browse docs produced by external commands | Normalized *doc bundle* format ([FORMATS.md](FORMATS.md)), produced by the author's Python extractor (OpenCV, Keras, TensorFlow, PyTorch, JAX, NumPy). Entries are split into **sections** (signature, brief, parameters, returns, notes, examples, see-also). The element shows an **excerpt** (chosen sections and/or max lines, scrollable) or the full page. Browsable tree plus search. Math and images render correctly whatever the source docstring style. |
| F7 | **Advanced Markdown text boxes**: CommonMark + GFM tables + math | Same rendering pipeline as F6. Math notations per F7a (LaTeX later, D-045). Markdown without math first (D-047); the math engine is pending (D-046). |
| F7a | **Complementary math notations: Typst and AsciiMath** (author's request 2026-12-20; LaTeX deferred to the final to-do list, D-045) | Each formula picks its notation and they can be mixed freely in one element: inline `typstmath:[…]`, `asciimath:[…]`; display blocks fenced as ```` ```typst ```` or ```` ```asciimath ````. `stem:[…]` and Markdown `$…$` / `$$…$$` use the element's `math` setting (`typst` default, `asciimath`; also settable in deck presets). Later: `latexmath:[…]` and ```` ```latex ```` (F7c). Both render with the same Typst engine and look the same. An error in one formula shows in place (marked, with the message in the editor) without hiding the rest of the element. |
| F7b | **Diagrams from text through external renderers** (`edu.diagram`) | Source text plus a renderer from `tools.toml` (Kroki server with a fallback list of URLs, or a local CLI such as `dot` or `plantuml`) produce an SVG, which is cached in the deck. It works offline once rendered. Covers PlantUML, Graphviz and Mermaid until upstream adds native support. |
| F8 | **Styling of Edu elements** inside the editor | Font, size, palette/syntax theme, line numbers, wrapping, horizontal/vertical scroll. Defaults follow the deck theme (upstream theme tokens). **Named style presets** at deck level (like CSS classes), referenced by elements and overridable per element. |
| F9 | **Invisible compatibility**: other apps show Edu elements as static images | The fallback is **SVG**, plus a PNG for old readers, with text converted to paths. The payload is stored in places other apps ignore but preserve (PPTX shape tags / custom parts). Round-trip through PowerPoint keeps the element. When another app left a picture out of date (lost SVG or PNG, resized, cropped) or the picture could not be read, DeckCraft Edu **offers** a repair on open and redraws it from the payload only if the user agrees (D-034); `edu.check` / `edu.refresh` do the same headless. |
| F10 | **Export lessons**: slides and chapters (from speaker notes) to PDF and HTML, keeping as much interactivity as possible | HTML: highlighted code, copy buttons, collapsible sections, run/launch buttons through `edu-runner` (F5c) or optional in-browser run (Pyodide; JS is acceptable in *exported output*). PDF via Typst (no headless browser): vector, bookmarks, links, source files as attachments. Chapters are generated from the notes, with **per-chapter figure numbering** and cross-references. |
| F11 | **Lesson folder**: a deck plus its resources form a self-contained unit | Layout `lesson.deckcraft` + `demo/` + `imgs/` + `src/`. All references are relative. Export copies the needed resources and never rewrites paths afterwards. |
| F12 | **Live video from a demo inside the slide** (`edu.live`; later: after the first demonstrator is stable) | Frames produced by a demo (e.g. an OpenCV webcam pipeline running on Windows Python) appear in the slide, in the editor and in the slide show, without a separate window. Unmodified demos that call `cv2.imshow` work through a shim injected by the runner. The last frame becomes the static fallback (PDF, PowerPoint, upstream). Target latency and frame rate measured before choosing the transport. |
| F13 | **HTML views** (`edu.html`), *optional wish, decision pending (O6)*: show a web link or a piece of HTML code in the slide, preferably using what the system already has rather than an internal engine | To be defined when O6 is decided. Constraint: no webview inside the app (C2). |

## Explicitly out of scope (for now)

| Item | Reason |
|------|--------|
| Debugging (DAP) | Postponed by decision. Revisit after F5. |
| Live, interactive web page inside the slide | Needs a webview (forbidden by upstream rules, C2) or an internal HTML engine (rejected by the author). Alternatives in O6. |
| Native Mermaid rendering | Expected from upstream soon. Until then Mermaid works through `edu.diagram` (F7b). |
| Android native app | The web build is enough. |
| Nightly CI | The workflow is prepared but manual only. Sync is a manual command plus a reminder. |
| Smart navigation (LSP) | Backlog after F2/F3. |
| Import of legacy AsciiDoc/reveal.js lessons | Later. It requires reverse-engineering the custom macros (`pycode`, `cvhelp`, `pyhelp`, `pydoc`, `runcode`, `pyexe`, `wstyle`, `clsstyle`, `smartdiv`/`smartspan`, `arrow`) into Edu elements. |
| Bilingual decks (IT/EN) | Later. The author will translate lessons after the core features exist. |

## Open questions

| ID | Question | Status |
|----|----------|--------|
| O1 | Public product name: the ArtCraft/DeckCraft names and logos are trademarks of upstream. "DeckCraft Edu" is an internal working name; pick a distinct name before any public release. | open |
| O2 | Where exactly the payload lives in PPTX (shape tags vs custom XML part) and whether upstream already supports `svgBlip`. | **decided: D-022** (shape tags + `svgBlip`, supported by craft-drawingml) |
| O3 | Math renderer: Typst (+ mitex) vs a lighter crate. WASM binary size matters. | **reopened 2026-12-20 (D-046)**: Typst embeds data under licences not on the allowlist. Earlier: decided 2026-12-20 by the author: Typst (portable, pure Rust, TeX-quality; LaTeX via mitex deferred, D-045); AsciiMath through a translator to Typst math (F7a); WASM size measured in P3.1, math behind a cargo feature if needed (D-042) |
| O4 | Windows build of the desktop app: cross-compile from WSL (`x86_64-pc-windows-gnu` or `cargo-xwin`/MSVC) vs a native Windows clone. | **decided: D-023** (GNU target cross-compiled in WSL) |
| O5 | Edu element carrier: new `ShapeKind` variant or `Picture` + shape tags. | **decided: D-022 + D-024** (Picture + tags first; `ShapeKind::Extension` later, complementary) |
| O7 | Code walkthrough steps (F1b): (a) one picture per step, stacked, shown and hidden by upstream click animations (portable: PowerPoint plays it too; more shapes and media); (b) one element whose highlight changes on click through a slide-show overlay (seam S5; clean, DeckCraft only, other apps show step 1); (c) both: (b) in DeckCraft, (a) generated on PPTX/HTML export. | decided 2026-12-20 by the author: (b) now — one element, steps only in DeckCraft's slide show (P2.6d, D-040); (a) on export stays possible later |
| O6 | HTML views (F13): how to show a link or HTML code. Candidates: (a) a headless system browser (Edge/Chrome `--headless --screenshot`, command in `tools.toml` like F7b renderers) renders an image fallback, and a click opens the live page in the system browser; (b) open only, no in-slide preview; (c) a pure-Rust HTML engine (author prefers not to). Embedding WebView2/WebKitGTK is excluded by C2. | pending (optional wish, not scheduled) |
