# DeckCraft Edu — Decision log

> Append-only. Format: `D-NNN · date · decision`, then **Why** and, if relevant, **Instead of**.
> Superseded decisions are marked, not deleted.

**D-001 · 2026-12-19 · Fork with one long-lived branch `edu/main`, merged with upstream.**
`main` mirrors `upstream/main` (never commit there). `edu/main` = upstream + seams + `edu-*`.
Short feature branches `edu/feat-*` are optional.
Why: merges never rewrite history, nothing needs a force-push, and interrupted work resumes easily.
Instead of: a separate rebased `edu/seams` branch (proposed first, rejected as too much friction).
An upstream PR will be built later by cherry-picking seam commits onto a fresh branch.

**D-002 · 2026-12-19 · One generic `ShapeKind::Extension` element, with a fallback SVG as the canonical static rendering.** — *Amended by D-022 and D-024: deferred, to be built later as a complementary carrier.*
Why: one small seam set instead of one per feature. Upstream renders, prints and exports Edu
elements without understanding them. Gives graceful degradation (C3).

**D-003 · 2026-12-19 · File-backed code always stores an embedded snapshot; resolution cascade file → relink → snapshot.**
Why: decks survive moved or missing files and work on the web build.

**D-004 · 2026-12-19 · Named region markers preferred over line ranges (VS Code and Asciidoctor syntaxes both accepted).**
Why: regions survive edits to the file; existing Asciidoctor material is reusable.

**D-005 · 2026-12-19 · Tools in user-level `tools.toml`, editable in-app with `toml_edit`; deck embeds a copy; importing from the deck requires confirmation.**
Why: decks stay portable but cannot silently run commands (C5).

**D-006 · 2026-12-19 · Docstring normalisation happens in the Python provider; Rust consumes a normalised doc bundle and renders it with the Markdown pipeline.**
Why: introspection and docutils/napoleon exist only in Python; one rendering pipeline serves both F6 and F7.

**D-007 · 2026-12-19 · Follow upstream rules: pure Rust, no webviews, WASM must build; desktop-only features gated with `cfg`.**

**D-008 · 2026-12-19 · PPTX fallback = SVG (`svgBlip`) + PNG, with text converted to paths.**
Why: resolution independence; identical look without the author's fonts.

**D-009 · 2026-12-19 · English for all repository content (code, docs, notes, changelog). Conversation with the author in Italian.**

**D-010 · 2026-12-19 · Build a proof of concept before proposing changes upstream.**

**D-011 · 2026-12-19 · Upstream sync is manual (`edu/scripts/edu-sync.sh`) with a reminder after 14 days; the CI workflow exists but runs only on manual dispatch.**

**D-012 · 2026-12-19 · Out of scope for now: debugging (DAP), Mermaid, Android native, nightly CI.**
*(Partly superseded by D-017: Mermaid is available through external renderers; native Mermaid is still left to upstream.)*

**D-013 · 2026-12-19 · Desktop runs interpreters directly, across WSL ↔ Windows through interop; no server on the desktop.**
Why: the webcam/GUI requirement concerns where the *interpreter* runs. From WSL, Windows executables
can be started directly (`python.exe`), with paths translated by `wslpath -w`.
Instead of: the legacy Flask server on Windows (it was needed only because the browser was the client).

**D-014 · 2026-12-19 · Browser execution (web build, exported HTML) goes through `edu-runner`, a small Rust binary reusing `edu-tools`.**
Why: one implementation of runner logic (config, envs, placeholders, stop, streaming) instead of
duplicating it in Python. One Linux binary in WSL serves the Windows browser and can still start
Windows interpreters. Security: 127.0.0.1 only, Origin check, `tools.toml` runners and lesson files only,
snippet execution only with an explicit flag. Legacy issues avoided: binding to 0.0.0.0, arbitrary code from a URL, shell-string commands.

**D-015 · 2026-12-19 · Code selection by symbol (function/class name) in addition to regions and line ranges.**
Why: the legacy `pycode` macro showed this is the most common need and it requires no markers in student-facing sources.

**D-016 · 2026-12-19 · Doc bundle pages have fixed sections; `edu.docs` shows excerpts (chosen sections, max lines).**
Why: slides need excerpts (legacy `pyhelp.py` cut at 50 lines or at "Parameters").

**D-017 · 2026-12-19 · `edu.diagram`: text → SVG through external renderers (Kroki URL list with fallback, or local CLI), SVG cached in the deck.**
Why: the legacy workflow relied on asciidoctor-kroki. This covers Mermaid and PlantUML now, without waiting for upstream.

**D-018 · 2026-12-19 · Named style presets at deck level (resolution: element → preset → deck theme).**
Why: the legacy `wstyle`/`clsstyle`/`smartdiv` macros show that reusable styles were needed, not only per-block overrides.

**D-019 · 2026-12-19 · Lesson folder layout with relative paths (`src/`, `demo/`, `imgs/`, `export/`).**
Why: the legacy `adoc2rjs.py` needed `sed` rewriting of paths after export. A fixed layout makes export a plain copy.

**D-020 · 2026-12-19 · Import of legacy AsciiDoc lessons and bilingual decks are postponed; focus on DeckCraft on WSL.**

**D-021 · 2026-12-19 · Never build the WSL working tree from Windows; Windows binaries come from cross-compilation in WSL or from a separate native Windows clone.**
Why: building over `\\wsl.localhost` is slow, a shared `target/` and git tree used from two OSes cause
conflicts, and UNC paths break some build tools. See DEVELOPER_GUIDE §G. The method is confirmed in P0.7.

**D-022 · 2026-12-19 · An Edu element is an ordinary `ShapeKind::Picture` marked by shape tags (resolves O5 and O2).** — *Amended by D-024: first carrier, not the only one.*
The picture's `PictureFill.media` is the PNG fallback; a new `PictureFill.svg` (seam S1) holds the SVG
fallback. Shape tags (`Shape.tags`, `p:custDataLst` in PPTX) carry `EDU_KIND`, `EDU_VERSION` and
`EDU_PAYLOAD` (compact JSON envelope, FORMATS.md §1). A shape is an Edu element iff it is a picture
with an `EDU_KIND` tag.
Why: Phase 0 found that tags already round-trip through `.deckcraft` and PPTX, that an unknown
`ShapeKind` makes a `.deckcraft` file unreadable by upstream builds, and that `craft_pptx` has its
own closed `ShapeKind`. With tags, Edu decks open in unmodified DeckCraft and PowerPoint as pictures,
and the model/format/PPTX seams shrink to the `svg` field, which also fixes an upstream gap (SVG
pictures and `svgBlip` are dropped today).
Consequences: (1) Edu code must re-validate the element whenever it sees it (upstream may crop,
recolour or replace the picture and keep the tags): if the picture media no longer matches the
payload, regenerate the fallback. (2) Media referenced only from a tag is pruned by
`engine/src/media_refs.rs` and not written to PPTX, so large data (doc bundles, F6) needs its own
carrier (D-024). (3) No chunking of `EDU_PAYLOAD` unless a real limit is hit (PPTX
reader caps all tags of a holder at 64 MiB).
Instead of: D-002's `ShapeKind::Extension` (breaks upstream compatibility, more seams).

**D-023 · 2026-12-19 · Windows builds are cross-compiled in WSL with the GNU target (`x86_64-pc-windows-gnu`, mingw-w64) through `edu/scripts/build-windows.sh` (closes O4).**
Why: verified in P0.7, the desktop app builds and runs on Windows with no Windows-side toolchain.
`cargo-xwin` (MSVC) and a native Windows clone stay as fallbacks if a Windows-only problem appears.
Not yet checked in detail: icon embedding, audio and other Windows-specific behaviour; check them
when a Windows-specific feature is developed. `edu/scripts/remove-windows-toolchain.sh` removes the toolchain.

**D-024 · 2026-12-19 · Both carriers will exist: tagged picture first (D-022), then `ShapeKind::Extension` as a complementary carrier, not an alternative.**
The tagged picture is built in Phase 1 and stays the default for elements whose data fits in tags.
`ShapeKind::Extension` (D-002 design) is added later (Phase 4b, before doc bundles in Phase 5) for
large or binary content: data and media it references are kept by the media walker, and its
payload has no tag-size limit. On PPTX export an Extension element is written as a tagged picture
(plus kept parts for large data), so PowerPoint and upstream DeckCraft still see a picture.
`edu-core` exposes one element API over both carriers, so element crates don't care which is used.
Why: the author judges the tag limits (size, media pruning) relevant enough to plan the native
carrier now, while keeping the compatible carrier as the first step.
Trade-off to remember: a `.deckcraft` file with an Extension shape does not open in upstream builds
(unknown `ShapeKind`), so Extension is used only when the tagged picture cannot hold the content.

**D-025 · 2026-12-19 · Embedded fonts (craft-fonts) are added only after the core goals (Phases 1, 2 and 4: code elements, file-backed code, tools and execution).**
Until then the builds use system fonts (`../craft-fonts` absent; `crates/fonts/build.rs` warns).
Why: fonts change rendering fidelity, not Edu functionality; they can wait.

**D-026 · 2026-12-20 · WSL → Windows runner rules, from the P0.8 interop tests.**
Tested from WSL with the author's Windows mamba env (Python 3.12), two Windows system Pythons and
three WSL micromamba envs. Rules for `edu-tools` (P4.4):
1. Windows interpreters start directly through interop with `-u`; output then streams line by line.
   Lines end with CRLF: strip `\r`.
2. Windows Python writes cp1252 by default. The runner sets `PYTHONUTF8=1` for Windows Python and,
   since a variable reaches a Windows process only when listed in `WSLENV`, appends every
   `env_vars` key of a Windows tool to `WSLENV`.
3. Stop: killing the WSL-side process ends only the direct Windows process; its children survive.
   The runner must run `taskkill.exe /T /F /PID <windows pid>` **before** the parent dies, so it
   needs the Windows PID, which interop does not expose. How to get it (small launcher that reports
   it, or a lookup by a unique marker) is decided in P4.4.
4. cwd on the Linux file system works: Windows sees it as `\\wsl.localhost\<distro>\…` (as
   `wslpath -w` gives) and relative paths resolve.
5. Conda/mamba env DLLs (cv2, numpy, matplotlib) load without activation in the tested env, so
   `activate` is optional and off by default; keep it for envs that need it.
6. Webcam demo: OpenCV (`CAP_DSHOW`) opens the camera in ~1 s, 640×480 at ~18 fps, and its window
   shows on the Windows desktop (author confirmed). `taskkill /T /F` on the Windows PID stops a
   running demo, closes the window and releases the camera, which reopens at once.
   `taskkill` prints its messages in the OEM code page: use its exit code, never parse its text.

**D-027 · 2026-12-20 · Live video (F12) and slide-bound process lifetime (F5d) are scheduled after the first demonstrator is stable; outline design recorded now.**
- Capture stays in the demo process (Windows Python: WSL has no webcam access by default).
- Transport, to confirm by measurement: length-prefixed JPEG frames on the process stdout over
  the interop pipe (≈1 MB/s at 640×480, 18 fps; text goes to stderr). HTTP MJPEG through
  `edu-runner` only for the web build (F5c).
- Display: an egui overlay texture per element (no slide re-render per frame); needs the slideshow
  overlay hook too (seam S5). JPEG decoding with upstream's `image` crate.
- A runner-injected `sitecustomize.py` (on `PYTHONPATH` via `WSLENV`) replaces `cv2.imshow`, sends
  frames, reports the Windows PID as its first message (solves D-026 point 3 for Python) and exits
  cleanly when the pipe closes (first stop level of F5d).
- Slide changes are detected by `edu-ui` from the show state each frame, without a new seam.
Why: useful but not essential; recording the design now keeps it from being lost and lets P1.8 and
P4.4 leave room for it (slideshow overlay hook, process registry, PID message).

**D-028 · 2026-12-20 · `PictureFill.svg` follows the picture: cleared when the image is replaced, kept when only its encoding changes.**
`picture.change` and Remove Background clear `svg` (the SVG would show the old image).
Compress Pictures keeps it (same image, smaller raster). An artistic effect keeps it but the
renderer ignores `svg` while `artistic` is set (rule for S2, P1.3), so removing the effect brings
the vector back. Copies of a fill (reuse slides, copy formatting) carry `svg` along.
Why: once S2 prefers the SVG, a stale one would show the wrong picture; upstream commands are
touched only where the image really changes (two one-line seams).

**D-025 amendment · 2026-12-20:** the author asked to clone `storytold/craft-fonts` beside the repo
now (shallow clone, ~150 MB), so the full gate passes and builds embed the craft-fonts set.
Phase 4c keeps the Edu-specific font work (monospace fonts for code, WASM size, licence review).

**D-029 · 2026-12-20 · SVG pictures are drawn through craft-svg with icon-like limits, and without text.** — *Amended by D-088: text and `data:` pictures are drawn.*
`crates/render/src/svg.rs` parses with craft-svg's bounded `tree::parse` (16 MiB, 1,000,000 XML
nodes, nesting 32 so it fits a 1 MB stack, no DTD, no `<image>`: a picture reads no other file) and
draws with `draw::render` inside a 512 MiB budget, under `catch_unwind` as craft's UI shell does.
`draw` has no fonts, so `<text>` is not drawn: Edu fallback SVGs must carry text as paths
(edu-core fallback helpers, P1.5). The vector is rasterised at the size the slide needs and then
cached like any picture; PDF export stays raster.
Why: reuse the craft-libs SVG stack the UI already ships (no new crate in the lock), safe on hostile
files, small seam. Text in third-party SVGs (`tree-text` + a font database) can come later if needed.

**D-030 · 2026-12-20 · `edu-core` sits at layer L4 and holds the fallback helpers.**
Building a fallback needs glyph outlines (`fonts`, `text`) for text-as-paths SVG and `render`
(L3) to rasterise that SVG into the PNG raster, so `edu-core` moves from L2 to L4.
Why: one shared crate; nothing below L4 needs Edu code (commands live at L5+, UI at L6).
Instead of: a separate `edu-fallback` crate at L4 with `edu-core` kept at L2 (two crates for one
concern).

**D-031 · 2026-12-20 · Code is coloured by our own small lexer, not syntect.**
`edu-code/src/highlight.rs` tokenises with per-language tables (line/block comments, quotes,
`'` rules for char literals, Rust lifetimes and MATLAB transpose, triple quotes, string prefixes,
decorators, preprocessor lines, keyword and builtin lists) for Python, C, C++, Rust, JavaScript,
TypeScript, Java, Go, Shell, MATLAB and JSON; anything else is plain text, and the command answers
with the language actually used (`syntax`). Two palettes of our own, `light` (default) and `dark`,
every colour at least 4.5:1 on its background (tested). Unknown themes are an error.
Why: syntect's code is MIT but its bundled grammars (sublimehq/Packages) carry a custom licence
outside the Craft allowlist (AGENTS.md rule 26 is a MUST); the author chose this over waiting for an
RFC. Slides need readable colouring, not an editor's precision; no dependency, tiny, wasm-trivial.
Instead of: syntect + RFC in craft-contrib; syntect with user-supplied grammars only;
tree-sitter (C grammars). A language is added by one `Lang` table entry.

**D-032 · 2026-12-20 · `edu.insertCode` builds the element itself, in one command.**
The command (headless; no menu place until the Edu panel, P1.8) renders the fallback, adds the PNG
(`media`) and SVG (`svg`) media, and pushes a picture carrying the envelope through the public
`Session::edit` and `deckcraft_engine::shapes_mut`; `Session::execute` makes it one undo step and
rolls everything back on error. Default size is the natural size of the code (14 pt Courier New
or its metric twin), shrunk to 90 % of the slide and centred; `rect` overrides it. Name `Code <id>`,
alt text `Code (<language>): <first 200 characters>`. Text over 64 KiB and sizes outside 4–200 pt
are refused. Commands from outside the engine join the registry through seam S4
(`register_specs`, refused once the registry is built) and the apps call `edu_code::register()`
first thing in `main`/`start` (seam S6).
Why: `insert.picture`'s helpers are crate-private, and going through it would base64 the PNG and
still need a second edit for the SVG and tags.

**D-031 amendment · 2026-12-20 · More languages, and markup read by structure.** At the author's
request the lexer covers Python, C, C++, Rust, JavaScript, TypeScript, Java, Go, Bash, PowerShell, MATLAB, JSON, YAML, TOML, INI, CSS, SCSS, HTML, XML, SVG, Markdown and AsciiDoc. Shell-like languages add variables, options and here-strings
(PowerShell: case-insensitive keywords, backtick escapes, `Verb-Noun` cmdlets); YAML, TOML and INI
add keys and sections; CSS tells selectors from properties with a stack of open blocks (at-rule
blocks hold rules). HTML, XML and SVG are read tag by tag; Markdown and AsciiDoc line by line.
Code inside them is coloured in its own language: `<script>` as JavaScript, `<style>` as CSS,
Markdown fences and AsciiDoc `[source,lang]` listings by their language (nesting at most 3 deep).
Every language gives back its input exactly on broken input (tested); 64 KiB of hostile input
lexes in milliseconds per language (measured once, not asserted: AGENTS.md rule 28).
The code is split into `highlight/{lang,lexer,markup}.rs`.

**D-036 · 2026-12-20 · File-backed code: snapshot plus hash, refresh on request, slide edits protected.**
A block names `source {path, select, hash}`; `text` is always a snapshot, so a deck without its
files still shows (and exports) the code. Files are read only by commands (`edu.insertCode/updateCode
{path, select}`, `edu.refreshSource`) through `deckcraft_engine::io::read_file`, so the automation
roots of `deckcraft-cli mcp` apply and the web build reports that files aren't reachable. Nothing
is read on open or on a timer: `edu.sourceStatus` and the Code Block pane show `ok | changed |
relinked | missing | broken` and whether the code was edited on the slide; **Refresh** updates the
changed blocks in one undo step and skips slide-edited ones unless `force` (write-back is P2.5).
A file moved inside the lesson folder is found again by name (relink) and the new path is stored on
refresh. Selected text loses its common indentation; the file's extension gives the language.
Why: the author's lessons live in a folder with `src/`; reading on request keeps opening fast,
works offline and never changes a deck behind the user's back.
Instead of: watching files (desktop-only, surprises during a lecture; maybe later as an option);
storing absolute paths (break when the lesson folder moves).

**D-035 · 2026-12-20 · Code blocks are edited in a task pane and redrawn after every resize.**
UI extensions plug into `ui-egui` through one small registry (seam S5: extra task panes by
`view.pane` id, items at the end of the selection's context menu, a per-frame hook), so all Edu
window code lives in the new crate `edu-ui`. The **Code Block** pane edits a draft (code, language,
theme, font, size, line numbers, highlighted lines, first line) and **Apply** runs
`edu.updateCode`; without a selected block it inserts one. After every *new* undo step (no gesture
running, redo stack empty, so never after Undo/Redo) the selected code blocks whose size no longer
matches their window are redrawn and the redraw's undo step is folded into the edit's step, so one
Undo restores size and picture together, whatever made the resize (handles, Size and Position,
`shape.resize`). A block left stretched on purpose (repair declined) is not redrawn behind the
user's back. Scrolling is the *first line shown* field for now; a scrollable editor overlay waits
for the overlay hooks (F1b/O7, F12).
Why: the pane gives the author a GUI for every option without new engine code; watching undo steps
instead of the pointer also catches gestures that start and end within one frame and resizes made
by commands, and folding the step keeps Undo honest.
Instead of: an overlay editor on the canvas now (needs editor overlay hooks and text editing on the
slide); a redraw on every frame (would loop with Undo on a stretched block); a hook inside the
engine's gesture commit (a seam in `engine` for a UI concern).

**D-034 · 2026-12-20 · Out-of-date Edu pictures are repaired on request, never on open.**
`edu-core::repair` finds Edu elements whose pictures no longer match their payload: SVG lost
(unmodified DeckCraft drops it on save), PNG lost or the picture unreadable (PowerPoint saved
the code blocks as SVG-only pictures, which craft-drawingml's `blip_fill` can't read, so DeckCraft
imports a plain rectangle that still has the `EDU_*` tags), shape resized outside Edu (a window
kind such as `edu.code` then shows the wrong part; differences under 0.5 pt are ignored, PPTX
stores whole EMUs), crop/tile/artistic effect added, short tags disagreeing with the payload, or
an older payload version. Elements with an unreadable payload, an unknown kind or a newer version
are reported, not touched. `edu.check` lists them; `edu.refresh {ids?}` redraws them in one undo
step, keeping alt text, transparency and colour corrections. The GUI (seam S5a) runs `edu.check`
once per opened presentation and, when something is repairable, posts a notice with a **Repair**
action; closing it leaves the file as it is. A kind declares its size dependency with
`ExtensionKind::fit` (default: the picture just scales). The generic commands live in the new crate
`edu-app` (L6), which also registers every kind, so the apps call one `edu_app::register()`.
Why: the author wants to decide when the file is modified; a silent change on open would mark the
document edited and surprise the user. The payload is the truth (D-022), so a repair loses nothing.
Instead of: repairing automatically on open; a repair only of the current slide.

**D-033 · 2026-12-20 · A code block is a window: its size chooses what shows, never the text size.**
`edu.code` stores `view {width_pt, height_pt, first_line}`; the fallback pictures are drawn at
exactly that size (= the shape's size) with the element's font size, and text beyond the window is
cut (the SVG viewport clips). Without `rect`, `edu.insertCode` uses the natural size of the code,
cut to 90 % of the slide (it no longer scales the picture down). `edu.updateCode {id, …}` changes
any field and redraws at the given `rect` or at the shape's current size, so a resize made by any
means (handles, `shape.resize`, another app) is fixed by one call; P1.8 calls it when a handle drag
ends. Line numbers sit in a gutter sized for the last line's number; highlighted lines get a band
in the palette's `band` colour, chosen so every text colour keeps 4.5:1 contrast on it.
Why: the author wants to show more or fewer lines and columns by resizing, with readable, unchanged
type; stretching a picture of text is never right on a teaching slide.
Instead of: scaling to fit (changes the type size), or wrapping (planned separately as `style.wrap`).

## D-037 — Code is edited on the slide in a field over the block; Esc or a click elsewhere applies
Date: 2026-12-20 · Refs: F2, P2.4, S5
A double-click on a code block, or "Edit Code on Slide" in its context menu, opens craft's
multi-line `TextField` (mono, Tab inserts — dropped 2026-12-21, UX1: it cost the arrow keys, `color_ranges` from `highlight::classes` mapped to theme
inks) over the block, drawn by a new S5 hook `Extension::canvas` after the selection handles. The
engine answers a double-click on a picture by asking for the Format pane (`UiRequest::Pane`); the
extension's `frame` hook, which runs before those requests are acted on, swaps it for the editor
when the picture is a code block, so no engine seam is needed. As in a text box, Esc or a click
elsewhere leaves the field and applies the code through `edu.updateCode` (one undo step, so Undo
is the cancel); a click that changes the selection first still applies.
Ctrl+Enter was the plan for Apply, but the window's "Play from Current Slide" chord (Cmd+Enter)
is dispatched before the frame and a multi-line field does not claim its submit chord, so it also
started the show; reported for craft-libs (`/tmp/educheck/craft-libs-issue-2.md`).
The field uses the window's theme inks, not the block's palette, so it follows theme and contrast.
Instead of: drawing the code with the block's own font and palette (a custom editor, D-031
lexer in a layouter: more code, worse accessibility); an engine `text.edit` on pictures (seam in
the engine's tools).

## D-038 — Write-back: preview first, refuse anything unsafe, own line diff
Date: 2026-12-20 · Refs: F3, P2.5
`edu.writeSource {id}` only returns the unified diff; `{confirm: true}` writes. It refuses when the
file moved (relink first), changed since the block read it (hash), is missing or read-only, or
when the part can't be put back as one piece (a region repeated in the file, or a part with other
region markers inside, whose markers would be lost). The block's code replaces exactly its part;
the part's shared indentation and the file's line endings are restored, so writing back unchanged
code gives the file back byte for byte (tested). Writes go through upstream's `io::write_file`
(automation write root, atomic rename). Undo restores the block (hash and code), not the file:
the file is outside the deck's history, which the command description states.
The diff is a small LCS over the lines between the common head and tail (bounded at 4 M cells,
then shown as one replacement): `similar` was planned but its licence could not be checked
against the Craft allowlist here (AGENTS.md rule 26).
Instead of: writing without preview (unsafe), a `force` flag for drift (a teacher would lose the
other edit; refresh or edit the file instead), the `similar` crate.

## D-039 — Deck style presets live in a presentation tag and reach every redraw
Date: 2026-12-20 · Refs: F8, P2.6
The deck's Edu settings are one presentation-level tag, `EDU_SETTINGS` (JSON), like the element
tags (D-022): PowerPoint and DeckCraft keep presentation `p:custDataLst` tags (round trip checked
with the CLI). `ExtensionKind::fallback` takes an `edu_core::settings::Context` (settings + theme
colours of the first master), so commands, repairs and resize redraws all apply presets the same
way. `edu.setPreset` redraws every element using the preset inside its own undo step and is
refused if one of them can't use the new style; deleting a preset in use is refused. The Code
Block pane sends only the fields the user changed, so fields set by the preset keep following it.
Instead of: a hidden slide or a custom XML part (not kept by every app), copying preset values into
each element (a preset change would not propagate).

## D-040 — Interactive highlights: one region per advance, in DeckCraft's slide show only (O7 (b))
Date: 2026-12-20 · Refs: F1b, O7, P2.6d, S5
Decided by the author: a code block with `interactive` turns each of its `highlight` ranges into a
step of the slide show. Two S5 hooks in `show/ui.rs`: the show's position is copied at the start of
each canvas frame; `show_step` runs after the frame's input moved it and, while regions are left
on the slide, puts the position back and advances (or rewinds) the region instead. A forward move
counts only when it goes to the next slide of the show order (or the end), so jumps to another
slide are not held; the slide's own builds play first. `show_overlay` paints the block, drawn with
only the current region and rasterized at screen resolution (textures cached), over the slide
picture, except while a transition plays. Pictures, exports, PowerPoint and the editor show every
region. Limits: on the first slide of the show a step back is no visible move, so regions there
can't be stepped back; the presenter window's own buttons and timed auto-advance bypass the
regions; an interactive block should not carry its own entrance animation.
Instead of: one picture per step with click animations (portable, but clutters the slide and the
editor shows only the last step), an engine change to `ShowState`.

## D-041 — `theme: "deck"` derives a readable palette from the deck's theme colours
Date: 2026-12-20 · Refs: F8, P2.6
The `deck` palette takes the first master's theme: light 1 as background, dark 1 as text, accents
1–6 for keyword, type, number, meta, function and string, the band a light mix of accent 3. Each
colour is moved toward black (or white on a dark background) only as far as needed to read at
4.5:1 on the background and on the band, so a deck's readable accents are used as they are.
The existing default stays `light`, so no existing block changes look. A theme change doesn't
redraw pictures by itself (the Design commands are upstream's): `edu.redraw {ids?}` (edu-app)
redraws Edu elements with the current colours, in one undo step.
Instead of: upstream UI theme tokens (they style the window, not the slide), a new default `deck`
(would change existing decks).

## D-042 — Math: Typst + mitex for LaTeX, an AsciiMath → Typst translator, one renderer
Date: 2026-12-20 · Refs: F7, F7a, O3, P3.1
Decided by the author: math is typeset by Typst (pure Rust, builds for WASM, Apache-2.0) from
Typst math produced by mitex (LaTeX) or by an AsciiMath translator (F7a). Upstream and craft-libs
only parse equations (`craft-math`: LaTeX, UnicodeMath, OMML, MathML) and DeckCraft draws them in
linear form, so no typesetter exists to reuse. The AsciiMath translator: first look for a
maintained crate with an allowlisted licence; otherwise our own (grammar and symbol table written
from the public asciimath.org description, no code copied — clean-room rule). Notation markers
follow Asciidoctor (`latexmath:[…]`, `asciimath:[…]`, `stem:[…]`), so AsciiDoc import keeps working.
P3.1 measures the WASM size; if too heavy, math goes behind a cargo feature and the web build
shows the stored SVG. The math font goes to craft-fonts first (correction 2026-12-20: New Computer Modern Math is under the GUST Font License, not on the allowlist; see D-044).
Instead of: our own typesetter on `craft-math` (weeks of work; better proposed to craft-libs),
external tools (not portable, no web), lightly maintained crates.

## D-043 — Typst math is a first-class notation alongside LaTeX and AsciiMath
Date: 2026-12-20 · Refs: F7a, D-042
Decided by the author: since Typst is the renderer, its own math syntax is offered directly
(no translation), next to LaTeX (mitex) and AsciiMath (translator). The three are complementary:
the author writes each formula in whichever notation is easiest, and they mix in one element.
Marker for inline Typst: `typstmath:[…]`, matching Asciidoctor's `latexmath:`/`asciimath:` naming;
display blocks use fenced code with the notation as info string. The default notation for
`stem:[…]` and `$…$` comes from the element/preset `math` field. Errors stay local to a formula.

## D-044 — Markdown typeset by Typst; math font with an allowlisted licence
Date: 2026-12-20 · Refs: F7, F7a, P3.1, P3.2
Markdown is parsed with `pulldown-cmark` (MIT, pure Rust, offsets, GFM tables, `$` math) and
translated to Typst markup, so text, tables, code and formulas share one layout engine and one
SVG output (glyphs as outlines: the picture looks the same everywhere). `craft-markdown`
(craft-libs) was checked first: it targets the Word model and has no math, so it doesn't fit.
Fonts come from the deck's font database (bundled craft-fonts faces and installed fonts, the
same `deckcraft-fonts` the renderer uses). The math font must have an OpenType MATH table and an
allowlisted licence: `typst-assets` is not used, because its New Computer Modern fonts are under
the GUST Font License. Until craft-fonts ships an OFL math font (proposal: Noto Sans Math or
STIX Two Math), the first installed face with a MATH table is used (rule: installed fonts may be
read at runtime); with none, math shows a visible error instead of wrong output.

## D-045 — LaTeX math deferred
Date: 2026-12-20 · Refs: F7a, F7c
Decided by the author: the first version supports Typst and AsciiMath only, to keep size and
complexity down. LaTeX (mitex) goes to the final to-do list. Found while probing: mitex output
needs the mitex Typst package (Apache-2.0, vendorable), which imports `xarrow` (GPL-3.0, not
allowed: needs our own replacement). The downloaded mitex files were deleted.

## D-046 — Typst blocked by licence rule 26 (pending the author's choice)
Date: 2026-12-20 · Refs: O3, D-042, D-044, P3.1
Found in P3.1, before adding the dependency: `cargo metadata` lists only crate licences (all
allowlisted), but `typst-library` 0.15 always embeds data under licences that are not on the
allowlist: hyphenation patterns in `hypher` (some LPPL, MPL), syntax grammars through `syntect` +
`two-face` (the grammars D-031 rejected) and CSL styles in `hayagriva` (CC-BY-SA-3.0). None is
behind a feature. Rule 26 (MUST): leave the dependency out until an RFC allows them. The probe
also measured the cost: 33.6 MB of WASM, 9.0 MB gzipped. The `edu-typst` crate was not added;
O3 is reopened and the author chooses between our own engine, an RFC, or a trimmed Typst fork.

## D-047 — Markdown first, with our own layout; math engine later
Date: 2026-12-20 · Refs: F7, P3.2, D-046
Decided by the author after D-046: build the Markdown element now and choose the math engine
later. With Typst out, Markdown needs no typesetter: `pulldown-cmark` events become a small block
tree (`edu_markdown::parse`), laid out in the element's width by our own column layout (greedy
line breaking, hanging list markers, quote bars, code fences with the code-block highlighter,
tables sharing the width by their natural and narrowest column widths) and drawn as glyph
outlines with the same font choice as slide text (`edu_core::fallback::glyphs`). The element is a
window like code blocks (text reflows at its width, is cut at its height); a height that matched
the text follows it when the text changes. Formulas stay in the text and are drawn as their
source, marked, and the commands report them (`formulas`, `warning`, rule 15). Drawing stops at
the window's bottom so a long text stays a small picture. The editing overlay (P3.4) reuses the
code-block overlay.

## D-048 — Diagrams: SVG text kept as text in the payload, labels turned into outlines
Date: 2026-12-20 · Refs: F7b, P3.5, D-017, C5
`edu.diagram` keeps the renderer's last SVG in the payload as text (not a separate media part):
one place to repair from, and the size is bounded (2 MiB). Rendering runs only on an explicit
insert or update (blocking, bounded by the renderer's timeout, tried URL by URL), never on open.
DeckCraft's SVG drawing (craft-svg) draws no `<text>`, and a viewer may lack the renderer's fonts,
so before storing it `edu_diagram::outline` replaces each `<text>` with glyph paths set with the
same font choice as slide text: properties from attributes, simple `<style>` rules (tag, class,
id, descendant selectors) and inline `style`; `<tspan>` positions (`x`, `y`, `dx`, `dy`, `em`);
`text-anchor` per chunk. The paths carry an inline `fill` and `stroke:none`, since a tool's sheet
may style `path` (Mermaid strokes `.node path`). Mermaid through Kroki is asked for
`html-labels=false`, so its labels are `<text>`, not `foreignObject`. A diagram's picture scales
with its shape; an update keeps the width and takes the new aspect.

## D-049 — An Edu ribbon tab, through seam S5
Date: 2026-12-20 · Refs: F14, P3.6, S5
The author found no way to add an Edu element to a slide without one: the panes opened only from
an element's context menu, and the command palette hides commands that need parameters. Chosen
by the author: a ribbon tab **Edu** after View (not a group in Insert), so all Edu actions sit
in one place. Upstream's tab list is fixed (`ribbon.rs` `TABS` and its dispatch), so seam S5
adds `Extension::ribbon_tab` (id, title, body drawing groups into a `RibbonRow`); `ribbon.rs`
appends the extensions' tabs after the standard ones and calls their body. Buttons run
registered commands (`edu.insertCode`, `edu.insertMarkdown`, `view.pane`, `edu.check`,
`edu.refresh`, `edu.redraw`), so the automation interface keeps parity.

## D-050 — Reindent built in, no external formatter
Date: 2026-12-20 · Refs: F1c, P3.7
Chosen by the author: a built-in reindent only (formatters such as black or clang-format are not
planned). It uses the code-block lexer (`highlight::classes`) to skip strings and comments, so it
works offline and on the web. Brace languages are reindented from nesting depth (a line that
starts with closers is dedented first); indentation-significant languages are never re-nested,
only rescaled level by level, because their indentation is their structure. Applied by the
command `edu.reindentCode {id, width?}` (one undo step); the pane button rewrites its draft, so
the change shows before Apply.

## D-051 — Windows PID of a run started from WSL: look it up by the run's marker
Date: 2026-12-20 · Refs: F5, P4.4, D-026 point 3 · **confirmed by the author 2026-12-21 (D-059)**
Interop does not expose the Windows PID, and `taskkill /T /F` needs it. At Stop (or timeout) the
runner asks PowerShell for the processes whose command line contains the run's *marker* (the
path of the file it runs, unique for a temporary copy) and runs `taskkill /T /F` on each before
killing the WSL side. Tested with the author's Windows Python 3.11: a script with a child
process stops completely in about 2 s (most of it PowerShell start-up). Limits: a marker that
is not unique (the same demo file launched twice) matches both runs; a program whose command
line hides the path is not found (then only the direct process ends, as before). The injected
shim of D-027 (the program reports its PID) stays the later, exact solution for Python demos.
On Linux and macOS a run leads its own process group, which gets `SIGKILL` as a whole.

## D-052 — `activate = "conda"` is refused for now
Date: 2026-12-20 · Refs: F4b, P4.1 · **confirmed by the author 2026-12-21 (D-059)**
FORMATS listed `activate = "conda"` (PATH set up for a conda env). Doing it right for a Windows
env started from WSL means passing a translated `PATH` through `WSLENV`; D-026 found it is not
needed for the author's envs. `edu-tools` accepts a command prefix (`activate = ["mamba", "run",
"-n", "x"]`) and refuses the name `"conda"` with a hint, instead of ignoring it (rule 15).

## D-053 — Runs live outside the document; the console keeps the last output
Date: 2026-12-20 · Refs: F5, F5e, P4.5 · **confirmed by the author 2026-12-21 (D-059)**
- A run is process state, not document state: `edu-console` maps (document, console) → run in a
  process-wide table, so undo, save and reopen never see a running program. The window paints
  the live output over the console; when the run ends the output is stored in the console with a
  command that changes the deck **without** an undo step (`edu.runOutput {store}`), so Undo
  after a run undoes the user's last edit, not the program's output.
- `edu.run` creates the console (under the block, else beside it, else at the slide's bottom) in
  an undoable step. Headless callers pass `wait` to get and store the output in the same call.
- What runs: a block that shows a whole file unchanged runs that file in its folder (imports of
  sibling modules work); anything else runs from a temporary copy named like the file (or
  `snippet`), in a folder unique to the run (its name is the Windows marker, D-051), with the
  deck's folder as working directory, so relative data paths of the lesson work.
- The runner: the one given, else the console's, else the first whose `extensions` match the
  block's file extension or language aliases; none is an error with a hint (rule 15).
- Diagnostics (F5e, first part): the console's first line is the command used; the status line
  gives the exit code or signal, stop or timeout, the time, and "error at line N of the code" from
  the last Python-style (`File "…", line N`) or compiler-style (`file:N:`) message. Run Code again
  is the Retry. Still missing: linking the line to the block (highlight) and the run's stderr
  tail summary when the console is too small.
- Prompts without a line break (`input("name? ")`) show at once: the reader keeps the text after
  the last break as a partial line.

## D-054 — Launch buttons: a picture with a shape action, clicks handled by the Edu overlay
Date: 2026-12-20 · Refs: F5b, P4.6 · **confirmed with changes by the author 2026-12-21: see D-059**
- `edu.launch` is a tagged picture (like every Edu element) drawn as a button: rounded face,
  play triangle, the label (or the file's name) as outlines. It gets the shape action
  `PlayMedia`, which DeckCraft's show does not follow and PowerPoint ignores on a picture
  without media: the show then treats a click on it as a click on an object and does not
  advance. The Edu show overlay (seam S5, no new seam) sees the same click and starts the
  program, or stops it when it runs; a running button shows a stop mark.
- The program: `file` relative to the deck's folder (a deck must be saved first), run with the
  named runner and environment, else the first runner whose `extensions` list the file's; the
  working directory is the file's folder; `args` are added after the runner's own; the runner's
  `timeout_s` does **not** apply (a demo runs until it ends or is stopped).
- `single_instance` (default true): a launch first stops the button's running program (waits
  up to 5 s). Programs launched from a deck stop when its show ends, and all stop when the app
  closes. A launch from the editor (Edu tab, pane, context menu) also stops at the next show's end.
- The FORMATS fields `console` and `style` are not implemented: output is kept by the run
  (`edu.launchStatus` shows its last 50 lines), not shown on the slide; unknown fields are kept.
- A failure in the show (no runner, missing file) is written under the button for 6 s.
- Stop of a file run in place now uses the file as the program's command line shows it (the
  Windows path for a Windows tool) as the marker (D-051); consoles running a whole file use it too.
- Known gaps: no keyboard way to press a button in the show (Tab does not reach it); a button
  hidden by an animation can still be clicked.

Addendum (2026-12-20, G2/G4): in the show a launch button is pressed only while the slide's
animation timeline shows it (`ShowState::timeline` + `state_ordered`, the same the show draws
with); it is also a keyboard stop (Tab, Enter) named by its label.

## D-055 — The Tools pane edits the file through commands; agents need a write root
Date: 2026-12-20 · Refs: F4, P4.2, C5 · **confirmed by the author 2026-12-21 (D-059)**
- `edu.tools`, `edu.setTool`, `edu.removeTool`, `edu.testTool` work on the user's `tools.toml`
  itself (not on a process override): one table is replaced or removed, the rest of the file
  and its comments stay (`toml_edit`, P4.1), and the file is written only if it parses.
- An entry is checked against the same types the file is read into before anything is written.
- While automation roots are in force (`deckcraft-cli mcp`), writing `tools.toml` needs a write
  root around it: an agent that could edit the user's tools could make Run start any program.
- Test runs the environment's interpreter (or the runner's program) with `--version`, at most
  15 s, and shows its output in the pane. Runners whose program does not know `--version` show
  its error: the result is shown as it is, not judged.
- Renderers are editable too (2026-12-20, G3): `section: renderers`; Test draws
  `digraph { a -> b }` in Graphviz (or the `language`/`text` given) and reports what drew it or
  why not. A Kroki renderer's test sends that tiny graph to its URLs.
- The pane reads the file again when its modification time changes (an agent or an editor may
  change it while the pane is open).
- Arguments typed in a field: spaces split them, `"…"` keeps one together, `\"` inside is a quote.
- Not done: docs providers are not editable in the pane yet (edit the file).

## D-056 — The deck carries a copy of its tools; importing needs a confirmation
Date: 2026-12-20 · Refs: F4, C5, P4.3 · **confirmed with changes by the author 2026-12-21: see D-059**
- The copy lives in the deck's Edu settings tag (`EDU_SETTINGS` → `tools`), so `.deckcraft` and
  `.pptx` keep it like the presets. It holds only what the deck uses: the runners named by its
  consoles and launch buttons (a button without a runner: the user's runner for its file's
  extension), the environments they name, and the runners' default environments.
- It is written on request (`edu.embedTools`, Tools pane ▸ Embed Tools in Presentation), as one
  undo step, not on every save: an automatic copy would change the deck behind the author's back
  and needs a save hook upstream does not offer.
- Runs read only the user's `tools.toml`. On opening, a deck whose copy has entries the user lacks
  (or that differ) is noted once in the status line; when a run or launch fails on a runner or
  environment, the error says which entries the deck carries.
- `edu.importTools` refuses without `confirm: true`; the pane shows the entry's command line
  ("Importing lets Run start this on your computer: …") and asks Confirm Import / Cancel. A
  different entry of the same name is replaced only with `replace` (the pane's "Replace Mine…").
- Not done: path translation of an imported entry between platforms (a Windows path from the
  author's PC stays as it is; the user edits it in the Tools pane).
- D-053 addendum (P4.5b, same day): the failing line is stored in the console (`error_line`, with the
  hash of the code that ran) and marked in the block, in the editor and the show, by a band
  painted over it while the block holds the same code. Not marked when lines wrap (rows move).

## D-057 — The show's interactive console: Ctrl+J, one per app, runner `repl` arguments
Date: 2026-12-20 · Refs: F5f, P4.5c · **confirmed with changes by the author 2026-12-21: see D-059**
- Opened and closed in the show by **Ctrl+J** (Cmd+J on macOS), a chord the show does not use;
  F5f's "slide context menu" entry needs a seam in upstream's show menu and is left for later.
  The field takes the keyboard while open, so letters like B or W do not reach the show.
- One interactive program per app (`edu_console::repl`), over the lower 42 % of the slide; the
  deck's folder is its working directory; it stops on Ctrl+J, at the end of the show and when the
  app closes. Commands `edu.replStart/Send/Output/Stop` do the same for automation.
- Which program: the runner named (commands), else the runner for the language of a code block
  on the shown slide, else the first runner with `repl` arguments, else the first Python one;
  with the runner's `default_env`. New optional runner keys: `repl` (arguments replacing `args`;
  Python default `-i -q -u`) and `repl_init` (lines typed in first). A non-Python runner without
  `repl` is refused with a hint.
- Known limits: Python's prompts arrive on stderr without line breaks, so they collect as
  `>>> >>>` on the last line; no history (Up arrow); no live-region announcement of new output.

## D-058 — Doc bundles are read in place, by folder path; commands hold no state
Date: 2026-12-20 · Refs: F6, P5.1, P5.3 · **confirmed with changes by the author 2026-12-21: see D-059**
- `edu-docs` reads a bundle folder as FORMATS §4 describes; `edu.docsOpen`/`docsSearch`/`docsPage`
  take its `path` and open it again each time (no cache, no state; fast enough for the sizes
  expected, revisit with the OpenCV bundle).
- Checks: format `edu-doc-bundle` version 1, ids present and unique, pages relative and inside
  the bundle (`..`/absolute refused), manifest ≤ 32 MiB, page ≤ 4 MiB; a missing page is an
  error. Reading needs an automation read root around the folder.
- Search: every query word in the id or summary; ranked whole id, last id part, its prefix, a
  word in the id, summary only; manifest order breaks ties.
- Excerpts: the asked sections (case-insensitive titles) in page order, with their headings,
  then `max_lines`; `cut` says whether lines were dropped. `edu:` links are listed with
  `known`, never followed.
- Open: where imported bundles live (user library folder vs inside the deck, D-024 carrier) and
  how a provider from `tools.toml` is run to produce one — both need the author (storage size,
  C5 confirmation).


## D-059 — Author review of the provisional decisions D-051…D-058
Date: 2026-12-21 · Refs: F4, F5b, F5f, F6, F14, C5, P4.3, P4.5c, P4.6, P5.3, P5.4
Confirmed as they are: D-051 (Windows PID by marker; the D-027 shim stays a later improvement),
D-052 (no `activate = "conda"`; the author uses micromamba, and the envs run by the interpreter's
path; an env that needs activation uses an explicit prefix such as
`activate = ["<path>/micromamba", "run", "-p", "<prefix>"]`, with the binary's full path because
`micromamba` is not on a non-interactive PATH), D-053 (runs outside the document), D-055 (the
Tools pane writes the user's `tools.toml`).
Changes:
- **D-054 launch output:** the launched program's output is shown in the show again, in the
  **same show console** as the interactive prompt (one panel, not a console element on the
  slide: a demo's output is live state, and the author asked that it can be minimised when not
  needed and answer the program's questions). `edu.launch` field `console`: `open` (default),
  `minimized`, `none`; with a console the program's stdin is the console's input field
  (`edu.launchInput` for automation). The panel's title strip has Minimize/Restore and Close;
  Close stops the interactive prompt but only hides a launched program. Minimised, the strip
  says "Waiting for input" when the program has printed a prompt without a line break.
- Prompts: `edu_tools::run` keeps the text after the last line break in the run's record, and
  a line sent joins the waiting prompt (`name? Ada`, `>>> 6*7`): this also ends D-057's
  `>>> >>>` limit.
- **D-056 deck tools are usable without a global config.** Order: the user's `tools.toml` entry
  wins when both exist (it carries this machine's paths); otherwise the deck's embedded entry is
  used, also when there is no `tools.toml` at all. C5: the first Run/Launch that needs an
  embedded entry shows its command lines and offers **Use the Deck's Tools** (trust for that
  deck file while the app runs; nothing written), **Also Copy to My Tools** (writes the entries
  to the user's `tools.toml`), **Cancel**. Nothing goes into the global file without that
  explicit choice. Automation needs `confirm: true` for the same step (`edu.trustDeckTools
  {confirm, copy?}`). Built (P4.3b): trust is kept per open document with a hash of the copy (a
  changed copy asks again); in the show the request appears in the show console and the launch
  or interactive console that needed it starts once accepted; in the editor the Tools pane offers
  the same buttons and a failed Run says where.
- **D-057 menu entry:** besides Ctrl+J, the show offers the console with the mouse. Done as a
  **Console** toggle in the show's floating control bar (S5 `show_bar` hook): upstream's show
  has no context menu, and adding one would be a large seam.
- **D-058 bundle storage: inside the deck.** Imported doc bundles are stored in the deck file, so
  a lesson travels with its documentation. Bundles are large (tens of MB), so this needs the
  native carrier of Phase 4b (D-024): Phase 4b moves before P5.3 import and P5.4. Reading a
  bundle folder by path (current commands) stays, for authoring and providers.
- **D-058 providers:** a `[docs.providers.*]` entry runs only from the user's `tools.toml`, only on
  an explicit "Generate Documentation" request, after showing the full command and getting
  confirmation; its output bundle is then imported into the deck.
- **Edu tab layout:** the buttons become icon-only (upstream `icon_only()`; the label is the
  hover tooltip and the accessible name), so the tab fits at 1440 px; if a group still
  overflows, the panes go into one "Panes" drop-down. **Superseded 2026-12-21 (author):** large
  stacked buttons (icon over label) as upstream's tabs; craft's ribbon makes a group compact, then
  one collapsed button, only when the window is too narrow. The Panes drop-down stays.

## D-060 — Web build execution: the user starts a local server that serves the app and runs code
Date: 2026-12-21 · Refs: F5, P4.7, C5 · decided by the author
`edu-runner` is started by the user on their machine. It serves the web build's pages and the
run API from the same origin, and prints at start-up the URL to open in the browser (with a
random per-start token in it, as notebook servers do). It listens on 127.0.0.1 only, runs only
the runners of the user's `tools.toml` (never commands sent by a page or a deck), refuses
requests without the token, and refuses other Origins. Details (token transport, embedded-tool
trust over the web) are fixed when P4.7 starts.
Addendum (author, 2026-12-21): the web build must also work **without** the server (opened from
static hosting or a plain file). Then everything that needs the local machine (Run, launch
buttons, the show console, tool tests, renderers that are local programs, doc providers) is
disabled and says why, with the hint to start `edu-runner` (rule 15); viewing, editing and the
stored outputs keep working. The page detects the server only when it is served by it (same
origin, token in the URL).

## D-061 — Documentation importer: one imported page per element, sources chosen by hand
Date: 2026-12-21 · Refs: F6, P5.2–P5.7, C5 · decided by the author (proposal accepted with changes)
- **Element.** `edu.docs` holds a **static copy** of one imported page (Markdown in the payload,
  FORMATS §1), plus `origin` (source, tool, symbol, version, sections, date), `highlight` words and
  the window with `scroll_pt`. It is an `edu.markdown` with extra fields, so layout, themes,
  presets and the on-slide editor are reused. A page fits in tags (cap to be fixed in P5.4, about
  256 KiB), so this part **does not wait for Phase 4b**; only whole-library bundles do (P5.7).
- **Sources** (author: "an action button that lets me choose the tool, triggered only by hand"):
  one **Import Documentation** action (Edu tab and the element's context menu) where the user
  chooses Python introspection (an env of `tools.toml`, as the legacy `pyhelp`/`cvhelp`), a folder
  of Dash/Zeal docsets, or a command (`man`, `--help`, `Get-Help`). Nothing runs on open or by
  itself; the user's choice in the dialog is the confirmation for their own `tools.toml` entries;
  entries from a deck's embedded copy go through the trust request of D-056/D-059. Docsets are
  only read. Reimport is explicit, shows what changes and asks, since it replaces hand edits.
- **Normalisation in Rust** (`edu-docs::normalize`), not in the Python provider as ARCHITECTURE
  first said: the three sources share rules and tests. The Python side only dumps signature,
  docstring and module version as JSON.
- **Docsets (as built, P5.3b).** No page cache: `tarixIndex.db` stores each file's deflate block
  offset, so a page is inflated straight from there (< 2 s on every docset tried). One folder
  setting `[docs] docsets`, not one provider per folder. HTML is read by our own lenient parser
  (`tl` lacks parent links and entities; `scraper` pulls MPL-2.0 `cssparser`). SQLite through
  `rusqlite` with the bundled, public-domain SQLite, desktop only.
- **Docsets (plan).** Both index schemas (`searchIndex`; Core Data `ZTOKEN` as in OpenCV, Python 3, C++);
  pages from `Documents/` or `tarix.tgz` (streaming the OpenCV archive took ~10 s, so pages are
  cached per docset in the user cache folder). HTML → Markdown takes the block at the symbol's
  anchor, with rules for Doxygen, Sphinx and cppreference. Needs an SQLite reader and an HTML
  parser: licences checked against the standard before adding them (rule 26).
- **Editing** (author: "Markdown + simplified WYSIWYG, only colours, font and format from the
  context menu"): the on-slide field stays Markdown; a context menu on its selection applies colour
  (theme colour slots, or `#rrggbb`), font and bold/italic/underline/strike/code/highlight, written
  as markup (`==…==`, `[…]{color=…}` spans). The slide shows the result. Shared with `edu.markdown`.
  Editing directly on the rendered text is not planned.
- **Images** become placeholders until Phase 4b. **Formulas** are converted to Typst where the
  converter knows every command, written as `$…$` / `$$…$$` (Typst is the default notation of
  `$`, F7a); otherwise they stay as LaTeX *text*: a code span `` `$…$` `` or a ```` ```latex ````
  block, so `$` never holds LaTeX that would be read as Typst. AsciiMath output is not needed.
  On the author's 127 docstrings (cv2, numpy, scipy, sklearn, keras) all 305 formulas convert.
- Multi-letter names in formulas (`dst`, `maxRadius`) become Typst text (`"dst"`), since Typst
  would read them as one unknown variable; two lowercase letters stay a product (`jk`).
- **Scroll.** Editor: the wheel over the selected element changes the saved `scroll_pt` (a
  command). Show: wheel, or ↑/↓/PgUp/PgDn after Tab, with a visible scroll bar; not saved. Also for
  `edu.markdown`. Other apps and exports show the window at the saved position.
- **Order:** normalisers + Python source, then the element with scroll, then docsets, then command.

## D-062 — Single-file read-only viewer for students; library tree from the folders
Date: 2026-12-21 · Refs: F10b, F11b, O8, F5c · decided by the author
- **Problem.** The web build opened as `file://` stays on "Loading": browsers refuse module
  scripts and `.wasm` fetches from `file://`. On the author's PC or a teaching server `serve.cmd`
  (or the P4.7 server) is fine; students should get **one file**, and PDF cannot keep scrolling or
  walkthrough steps.
- **Decision.** An export **Single-File Viewer** (`.html`): a viewer-only wasm build (no editor,
  no PPTX/PDF writers), the deck and only its fonts, all inline. Inline scripts and
  `WebAssembly.instantiate(bytes)` need no fetch, so the file opens from `file://`. The wasm is
  stored gzip-compressed in base64 and inflated with the browser's `DecompressionStream`.
- **Size.** Today's editor wasm is 92 MB (80 MB code, 12.6 MB data, 31 MB gzipped). A viewer
  build without the editor, with LTO, `opt-level = "z"` and wasm-opt, plus subset fonts, should be
  far smaller; measured in P6.5 before committing to a size goal.
- **Rule 11.** The page needs a few lines of loader JavaScript besides wasm-bindgen's generated
  glue. It is exported *output* (as F10 already allows), generated from a template by the Rust
  exporter, not app code; the PR will say so. **Authorised by the author 2026-12-21** for the
  single-file viewer only: it is an export format, like PDF, not DeckCraft Edu itself. The app
  and every other Edu crate stay Rust only.
- **Library tree (O8).** Without `library.toml`, the library is everything under the root
  (folders → course/topic/lesson, decks, code, data). **Save Library Tree** writes the full tree
  as `library.toml`; the author simplifies it by hand and, when present, it wins. Home page and
  contents index are decided when Phase 6b starts.

## D-063 — `edu.docs` as built: the Markdown kind twice, a 64 KiB page cut at sections
Date: 2026-12-21 · Refs: F6, P5.4, D-061 · decided while building (author away; review welcome)
- **One drawing, two kinds.** `edu-markdown` registers `MarkdownKind` for `edu.markdown` and for
  `edu.docs`; the payload is `MarkdownData` (its `other` keeps `origin`). `edu.insertDocs` inserts
  the docs kind; `edu.updateMarkdown`, the Markdown pane, on-slide editing and resizing work on both.
- **Highlights** (`highlight: [word]`) belong to both kinds: whole words, case-sensitive, drawn on
  a background mixed from the theme's accent and the paper (no fixed colour), never in fenced code.
- **Page size.** The same 64 KiB limit as `edu.markdown` instead of the ~256 KiB D-061 guessed:
  a page that long does not fit a slide, a single limit keeps one check, and the importer keeps
  the page's first whole sections that fit and ends with a note naming the sections left out
  ("Import fewer sections to see them"). Revisit with scrolling (P5.5) if whole pages are wanted.
- **Commands in `edu-app`.** `edu.importDocs` (lookup + insert, one undo step) and
  `edu.docsReimport` (answers added/removed lines; replaces only with `confirm`) compose the
  `edu-docs` and `edu-markdown` commands, as `edu.convert` does. `origin.imported` is UTC RFC 3339
  from `chrono` (desktop only).

## D-064 — Documentation commands: `[docs.providers]`, `{symbol}` in args only
Date: 2026-12-21 · Refs: F6, P5.3c, D-061, C5 · decided while building (author asked for man pages in the demo)
- A provider is a runner-shaped entry `[docs.providers.<name>]` of the **user's** `tools.toml`
  (`man`, `python3 -m pydoc`, PowerShell `Get-Help`); a deck's embedded tools never carry them.
  `edu.docsProviders` lists them; `edu.docsLookup {source: "command", provider, symbol}` runs one
  (≤ 30 s, no stdin) only when asked.
- `{symbol}` is replaced in `args` only, never in `cmd` (the name looked up must not choose the
  program), and the symbol must be letters, digits and `_ . : + -`, not starting with `-` (no
  option injection, one argument).
- `normalize::man` reads man output: overstrike removed, groff hyphens (U+2010/U+2212) as `-`,
  words hyphenated at line ends joined, justified spaces squeezed, body indentation = the most
  common one (subheadings sit left of it). NAME → Brief, SYNOPSIS → Signature, option heads
  (leading `-` words) → Parameters, EXIT STATUS → Returns, EXAMPLES, SEE ALSO, others by title. A
  text without man headings (`--help`, pydoc of a function) becomes one Description text block.

## D-065 — Edu panes as tabs of one Edu pane
Date: 2026-12-21 · Refs: F14b, UX15 · author's choice (of: tabs for every pane, which needs a seam in upstream's dock)
- Upstream shows one task pane at a time. Edu registers **one** extension pane (`edu`) whose body
  is a tab bar plus the active tab's body (the existing pane bodies, unchanged). The old pane ids
  stay as aliases that open the Edu pane on that tab (commands, ribbon buttons, saved views).
- Selection follows: when the Edu pane is open and the selection becomes an Edu element, its tab
  comes forward (once per selection change, so the user can still switch tab by hand).

## D-066 — Labels are shape names
Date: 2026-12-21 · Refs: F14c, UX16 · author's request, design decided while planning
- A label is the shape's name (upstream's Selection pane and `shape.rename` already edit it), so
  no new field and PowerPoint keeps it. Prefixes: `code`, `md`, `doc`, `diag`, `con`, `run`, `fig`;
  the number is the lowest free one in the deck. Given at insert when the shape has no name;
  names other than the default are never changed.
- Links keep shape ids in payloads (renames don't break them); panes show and pick by label.
- The tag over the selection is drawn by the Edu canvas hook (editor only) with theme tokens.

## D-067 — More palettes and Edu application themes
Date: 2026-12-21 · Refs: F8b, UX17, UX18 · author's request (code and application colours; rounder, compact, contrast, grouping)
- Code palettes are our own values (Solarized's published palette is free to use), each checked
  with the existing contrast function in a test (4.5:1 on background and band).
- Application themes are `craft-design-theme` files (seeds, `shape.radius`, compact size) shipped
  in `edu/themes/` and copied into the suite theme folder by `edu.installThemes` on request; no
  change to upstream or craft-libs. Names are our own (hue words), no product names.
- 2026-12-21 (as built): DeckCraft does not read the suite theme library, so the Edu themes are
  embedded in `edu-ui` and applied through a new `root` hook of seam S5 (`RootEnv::library_theme`
  / `set_theme` / `density`), with Craft's built-ins offered too; the choice lives in `look.json`
  beside `tools.toml`, not in the deck. No `edu.installThemes`. The choice is window-only (no
  headless meaning), so it has no engine command.

## D-068 — Figures from code
Date: 2026-12-21 · Refs: F5g, UX19 · author's choice (a linked figure element, not images in the console)
- Opt-in per runner (`figures = true`). The run gets an empty temp folder in `EDU_FIGURES`; for
  Python the runner also sets `MPLBACKEND=Agg` and puts a small startup hook on `PYTHONPATH` that
  saves each `plt.show()` figure there. After the run the newest PNG/SVG goes into the
  `edu.figure` linked to the block (inserted on first capture), one undo step.
- 2026-12-21 (as built): a figure is a plain picture (`fig#n`) with the tag `EDU_FIGURE_OF=<block
  id>`, not an Edu payload kind: it needs no redraw (its image is the capture), stays a normal
  picture in PowerPoint and exports, and repair ignores it. The backend is a module
  (`MPLBACKEND=module://edu_figures`, an Agg canvas whose `show()` and exit save PNGs at 150 dpi)
  written into the run's figure folder, which is also on `PYTHONPATH`. The next run replaces the
  picture's media and keeps its place and size; the folder is removed after the run. The first
  capture goes right of the block (or the slide's right half), keeping the image's aspect.

## D-069 — Format bar marks are inline HTML
Date: 2026-12-21 · Refs: F6, P5.6, UX20 · changes the markup planned in D-061
- The on-slide format bar writes `**…**`, `*…*`, `~~…~~`, `` `…` `` and, for what Markdown has no
  syntax for, inline HTML: `<u>`, `<mark>`, `<span style="color: accent2; font-family: 'X'">`.
  `pulldown-cmark` has no `==…==` or `{…}` attribute spans, and inline HTML is plain CommonMark that
  other viewers (and a later HTML export) show. Colours name the deck's theme slots
  (`text1`…`accent6`), so they follow the theme; `#rrggbb` is read too.
- A mark already round the selection is removed (toggle); a span's property is replaced, never
  nested. A selection over several lines is formatted per line after the list/quote/heading marker.
- A bar (toolbar) over the field, not a context menu: craft's `TextField` exposes no selection
  and a menu would take the focus; the bar's buttons keep the focus (`PressFocus::Keep`).

## D-070 — Deck tools are trusted per presentation, like Office macros
Date: 2026-12-22 · Refs: F4, F4c, C5, UX21 · extends D-005
- Enabling a deck's tools no longer means copying them into `tools.toml`. The deck's entries the
  user lacks are used for that deck only, after one confirmation that shows their commands (C5).
- The confirmation is remembered in `trust.json` beside `tools.toml`: a list of hashes of the
  deck's tools copy. The hash covers the commands, so a changed copy asks again; the deck's file
  path is not needed and not stored. A setting turns remembering off (session-only trust, ask at
  every open) and a button forgets every remembered hash. The web build keeps trust per session.
- On open, an untrusted deck with tools shows a message bar (not a modal): the presenter can still
  read and edit the deck; Run asks the same question if the bar was ignored.
- "Also Copy to My Tools" stays as an explicit, separate action.

## D-071 — Show edits are queued and temporary
Date: 2026-12-22 · Refs: F5, F5h, UX22
- The show overlay sees the deck read-only (seam S5), so an edit or a Run in the show is queued
  and applied by the `frame` hook through the usual commands, which keeps them headless-capable.
- Before the first show edit the block's original source is kept; when the show ends a dialog
  asks whether to keep the changes. Discard (the default, also on Esc) restores the originals.
  Console output and figures from show runs stay, like any run.
- Trigger: a click on the block (the author's choice); keyboard reaches it with Tab + Enter.
- 2026-12-22 (as built): the end-of-show question is a bar in the editor, and the originals are
  restored *before* it is answered; **Keep the Changes** writes the show's text again. So a deck
  saved without an answer keeps its original code, and the bar can simply be closed. Blocks are
  egui widgets that sense clicks, so the show's own click does not advance on them (on an
  interactive block, keys still step the highlights). The field is drawn in an `egui::Area` whose
  layer is scaled (`set_transform_layer`) to the block's code size, so it reads like the slide.

## D-072 — Run buttons and scroll bars on Edu elements
Date: 2026-12-22 · Refs: F5i, F7b, UX23, UX24, P5.5
- Run: every button is a way to call `edu.run` on the block (or on a console, which runs its
  block); in the show the overlay queues it and `frame` applies it (D-071). The ▶ on a block in
  the show is a separate focusable button (named "Run <label>"), so a click on the block itself
  still opens the edit field.
- Scroll is part of the element's view, so the picture, PPTX and exports show the same window:
  code keeps scrolling by whole lines (`view.first_line`), Markdown and documentation get
  `view.scroll_pt`. One command, `edu.scrollElement {id, lines?|pt?|to?}`, clamps to the content
  and redraws (one undo step), so automation can scroll too.
- The show never writes the deck for a scroll: the overlay keeps a per-element offset for the
  show and paints that window itself over the slide picture (as interactive code blocks already
  do, D-040); the next show starts at the saved position.
- The bar is drawn only when the content is longer than the window, on the element's right edge,
  in theme colours over the editor and in the show's dark-bar look in the show.
- As built (UX24): no `edu.scrollElement`. `edu.updateCode {first_line}` (at most the last line)
  and `edu.updateMarkdown {scroll_pt}` (kept within the text; the answer gives `scroll_pt` and
  `content_pt`) do it, one undo step each, so automation scrolls with the commands it already
  has. The bar stops when the last line reaches the window's bottom. The show does what UX22
  does for edited code: it scrolls the editor's copy and puts the saved positions back when the
  show ends, instead of painting its own window. Editor: the bar is a widget in the canvas's own
  layer after the canvas (a foreground `Area` let the canvas move the shape under a drag); the
  wheel scrolls over the bar only, so the wheel elsewhere still scrolls the view. Show: the wheel
  over a long element, or ↑/↓/PgUp/PgDn/Home/End while its bar or its "Edit code" button has the
  focus, scrolls it; `show_step` puts the show back where it was. The show takes line notches out
  of egui's `events`, so the wheel is read from `InputState::raw`.

## D-073 — Run lifetime: show end by default, a per-block timeout
Date: 2026-12-22 · Refs: F5j, F5d, UX25
- Decided by the author: a program started by Run on a code block stops when the show ends.
  The block's `timeout_s` refines it: `0` stops it when its slide is no longer shown, `N` > 0
  caps it at N seconds (the runner's `timeout_s` still applies when the block sets none). Outside
  a show, runs keep today's behaviour (the runner's timeout, Stop).
- The show bar gets a **Programs** button: the running programs of the deck (code runs, launch
  buttons, the interactive console) with Stop for each; it is the presenter's way out of a
  program that hangs or was left running.
- This is the first part of F5d; frame pipes and the escalating stop stay for F12.
- As built (UX25): the 0-limit check runs in the show overlay each frame (block's slide ≠ shown
  slide → stop), so a show that starts elsewhere stops it at once too. The list is painted over
  the slide's top-right corner (a craft `Button` per Stop). The upstream show bar was a fixed 520
  points; seam S5 lets extensions widen it (`show_bar_room`) instead of squeezing the toggle.

## D-074 — Our own math engine in a replaceable crate
Date: 2026-12-22 · Refs: F7, F7a, F7d, O3, D-046, D-047, UX26
- Decided by the author: formulas are laid out by our own engine, in its own crate `edu-math`,
  behind a small interface (`MathEngine`: formula source + notation + size + colours → drawing or
  error), so Markdown and documentation don't depend on the engine. It can be replaced later by
  Typst (if a future licence policy admits its data) or an equivalent library with a compatible
  licence.
- The same interface allows an external renderer from `tools.toml` (like diagram renderers,
  D-048) to draw a formula; the hook is designed now and not wired to any tool yet.
- Scope of the first engine: the Typst-math notation the author chose (F7a) — fractions,
  sub/superscripts, roots, Greek letters and operator symbols, big operators with limits,
  matrices and cases, growing delimiters, accents; inline and display. Anything else is reported
  per formula and drawn as marked source, as today (rule 15). AsciiMath follows as a translator.


## D-075 — Pane text controls rebuilt from Home's widgets, not Home's group
Date: 2026-12-22 · Refs: F1d, UX28
- Author: reuse Home's Font controls for code and Markdown if possible, else rebuild them in the
  panes. Home's group runs `format.font`/`format.size`, which work on slide text; making them
  drive Edu elements would need seams in upstream's format commands and their `enabled` rules.
  So the panes get the same craft widgets (font picker, size field with `format::SIZES` presets,
  grow/shrink buttons) bound to `edu.updateCode` / `edu.updateMarkdown`. No new seam.
- As built (2026-12-22, UX28): the panes already used Home's font box (`fields::font`); the size
  is now Home's size box (type or pick one of `format::SIZES`) with Increase/Decrease Font Size
  buttons stepping through the same sizes (`fields::size`; upstream's step function is private,
  so its 8 lines are repeated). Changes go to the draft and apply with Apply, as every pane
  field (D-050). The code pane's checkbox reads "Animate highlights".

## D-076 — Edu tab: Settings and Import/Export drop-downs
Date: 2026-12-22 · Refs: F14d, UX27
- Author: a gear **Settings** drop-down for configuration and maintenance (Tools pane, theme,
  density, Check, Repair, Redraw All, Label All) and an **Import/Export** drop-down. The
  **Elements** and **Look** groups go away; Insert, Run and Panes stay.
- Import inserts from files through existing commands (`edu.insertCode` with `path`,
  `edu.insertMarkdown` with the file's text, upstream `insert.picture`, the Documentation pane,
  `edu.importTools`). Export adds one command, `edu.exportElement {id, path, format}` (`source`:
  the code text or the Markdown source; `svg`/`png`: the element's fallback picture), and calls
  upstream's PDF export for the presentation.
- As built (2026-12-22, UX27): ribbon groups **Import/Export** and **Settings** (gear) replace
  Elements and Look. Theme and density are submenus with radio marks (a select inside a popup
  menu would open a popup over a popup). Import: Code from File (desktop: a file-backed block;
  web: its text), Markdown from File, Picture (`app.insertPictureDialog`), Documentation Page and
  Tools from File (they open their panes: tools need the listed-commands confirmation, C5).
  Export: element source / SVG / PNG through `edu.exportElement` (`path` writes, desktop; without
  it the answer carries the content), disabled on the web for now; the presentation as PDF
  through upstream's `export_as("pdf")`.

## D-077 — Math coverage chosen from arXiv command frequencies
Date: 2026-12-22 · Refs: F7d, UX26
- Author: cover a solid share of the formulas of scientific papers without a complicated engine.
  Source: Writefull's count of LaTeX commands in 300,000 arXiv papers (top 100,
  blog.writefull.com/the-100-most-frequent-latex-commands). Every math command in that list is
  covered — `\frac`/`\over`, `\left`/`\right`/`\big`, Greek letters, `\sum`, `\int`,
  `\partial`, `\sqrt`, accents (`\bar`, `\hat`, `\tilde`, `\vec`, `\dot`, `\overline`),
  `\langle`/`\rangle`, `\cdot`, `\times`, `\pm`, `\in`, `\infty`, `\leq`, `\equiv`,
  `\otimes`, `\dagger`, `\prime`, `\ell`, arrows, `\sin`/`\cos`/`\ln`, fonts (`\mathrm`,
  `\mathbf`, `\mathcal`, `\rm`, `\cal`, `\text`, `\mbox`), spaces (`\quad`, `\qquad`) —
  with their families (all Greek, relations, arrows, big operators, functions, delimiters) and
  matrices/cases environments.
- One layout engine for every notation: Typst math is parsed to the engine's tree; LaTeX goes
  through the existing LaTeX → Typst converter (moved from `edu-docs` to `edu-math`), so docs
  importer and engine share one table. AsciiMath follows the same path later.
- Glyphs come from the bundled fonts (text family for letters and digits, Noto Sans Symbols 1/2
  and the serif families for operators); radicals, fraction bars and growing delimiters are drawn
  as paths, so no math font is needed (none is in craft-fonts).
- As built (2026-12-22): the bundled fonts lack ~70 common symbols (∀ ∃ ∈ ⊂ ⊆ ∪ ⊕ ⊗ ⟨⟩ ⇒ ⟶ ↦ ⋯
  ∇ ∅ ∥ ≃ ≅ …; only system fonts such as DejaVu have them), so `edu-math::drawn` draws them as
  strokes or composes them from glyphs that exist (`≪` = two `<`, `∐` = `∏` turned over, `∬` =
  two `∫`): the same picture on every platform. Order: formula family → bundled symbol fonts →
  drawn → system fallback → hollow box, reported as missing. Formulas are set in Liberation Serif
  whatever the text's family, as in papers. Markdown tries Typst first and LaTeX when Typst
  refuses a source with a `\`. Nesting deeper than `MAX_NEST` (64 groups or chained `/`) is an
  error, not a stack overflow. Typst names added on the way: `dif`/`Dif`, `NN ZZ QQ RR CC HH PP`.

## D-078 — AsciiMath, notation markers and the element's `math` setting (as built)
Date: 2026-12-22 · Refs: F7a, D-043, D-077, P3.3b
- `edu-math::asciimath` translates AsciiMath to Typst math, as `latex` does for LaTeX, so one
  layout engine draws all three notations. Own code from the public grammar (E ::= I E | I/I E,
  I ::= S_S^S, S ::= symbol | l E r | unary S | binary S S): a table of names (with the LaTeX-style
  aliases AsciiMath accepts), longest match, one letter per variable. Brackets around a fraction's
  parts, a script or a function's argument only group and are dropped; two or more bracketed rows
  make a matrix (`[[a,b],[c,d]]`), and `{(…),(…):}` makes cases. AsciiMath names the engine
  can't draw yet (`color`, `cancel`, `bigwedge`, `diamond`, `-<`, `>->`…) are an error, never
  read as letters.
- Markers in Markdown text: `asciimath:[…]`, `latexmath:[…]`, `typstmath:[…]` and `stem:[…]`
  (brackets inside balance). They are rewritten to `$…$` with a private-use character carrying the
  notation before the Markdown parser runs, so `*` and `_` inside are not emphasis; code spans
  and fenced code keep markers as text.
- Display fences: ` ```asciimath `, ` ```latexmath `, ` ```typstmath `, ` ```math ` (LaTeX, as on
  GitHub) and ` ```stem `. Changed from D-043's ` ```typst ` / ` ```latex `: those info strings
  already mean "show this Typst/LaTeX source as code", and a deck with such a code fence must not
  turn into a formula.
- Element/preset `style.math` (`typst`, `latex`, `asciimath`; unset = automatic) sets the
  notation of `$…$` and `stem:[…]`; a marker or fence always wins. Automatic: `$…$` is Typst,
  then LaTeX when Typst refuses a source with a `\`; `stem:` is AsciiMath, as in AsciiDoc
  (D-043 had Typst as the default; changed so that `stem:` means what it means elsewhere).
- `$…$` never falls back to AsciiMath by itself: almost any text is valid AsciiMath
  (`frobnicate(x)` is ten italic letters), so a mistyped Typst name would be drawn instead of
  reported. An existing test caught this during the work.
- Markdown pane: a **Formulas** select (Automatic, Typst, LaTeX, AsciiMath) beside the code theme.

## D-079 — Lesson model and lesson folder (P6.1, as built)
Date: 2026-12-22 · Refs: F10, F11, P6.1 · decided while building (author away; review welcome)
- **Chapters are the deck's sections** (upstream `Presentation::sections`), in order; slides
  before the first section (or all, without sections) form a first chapter named after the
  lesson (the deck's file name). The chapter text is each slide's speaker notes as written;
  P6.2/P6.3 decide how notes become prose (Markdown in notes is the natural choice).
- **Files** an element uses: a file-backed code block's `source.path`, a launch button's `file`.
  Pictures, Markdown, docs pages and diagrams live inside the deck.
- **Lesson folder**: a new or empty folder only (never overwrite or delete); the deck as it is in
  memory, so unsaved edits go along and the original file is untouched; files at the same
  relative paths, so no path is rewritten (FORMATS §5). A path outside the deck's folder can't
  keep its meaning in the copy: reported as `outside`, not copied, and the status bar names it.
  The command needs a saved deck (relative paths need its folder) and the desktop.
- **Open (P6.3):** the plan made PDF chapters with Typst, which the licence allowlist rules out
  (D-046). Options to put to the author: (a) our own chapter layout (the `edu-markdown` column
  layout already gives glyph outlines) written through upstream's `pdf` crate; (b) HTML first
  (P6.2), with PDF from the browser's print; (c) chapters as a "notes page" PDF from upstream's
  notes layout, extended.

## D-080 — Lesson web page (P6.2, first part, as built)
Date: 2026-12-22 · Refs: F10, P6.2, D-079 · decided while building (author away; review welcome)
- **One `index.html`** plus `slides/slide-NNN.png` in a new or empty folder: contents (chapters =
  sections), then per visible slide its picture (upstream `render_png`, 1.5 px/pt by default), its
  speaker notes and its Edu elements' text. Hidden slides are left out. One page, not a site:
  simplest to send, print or put on a course page; a multi-page site can come with P6.6/F11b.
- **Notes are Markdown**, read by `edu-markdown`'s own parser and written as HTML by our writer, so
  notes, slides and the HTML agree (same formula markers, same inline HTML subset; anything else is
  shown escaped as code). No HTML writer dependency. Formulas: `edu-math` paths as inline SVG sized
  in em (`currentColor`, `role="img"`, the source as `aria-label`); one that can't be typeset stays
  as source and is listed in the answer's `unset` and the status bar. Links: the parser now keeps
  each target (`Doc::links`, indexed from `Inline::href` so the style stays `Copy`); the page
  writes web, mail, in-page and relative targets and drops other schemes (`javascript:`, `data:`,
  `file:`), keeping the text.
- **Code blocks** keep their theme and highlighted lines (bands); their language in the summary.
  A short inline script adds **Copy** buttons (F10 allows script in exported output); without it the
  page is complete. No run buttons yet: the page says code runs in the desktop app (P4.7 adds them).
- Markdown and documentation elements are collapsible (`<details>`), open on print.

## D-081 — `edu-runner` (P4.7): proposal for the author (not decided)
Date: 2026-12-22 · Refs: F5c, D-014, D-060, C5 · **proposed while the author was away; needs approval**
D-060 fixed the shape (the user starts it, 127.0.0.1 only, the user's `tools.toml` runners only,
token, Origin check, the web build also works without it). Proposed details:
- **Crate** `edu-runner`, a desktop binary (`edu-runner [--port N] [--web DIR]`), over `edu-tools`
  (plans, runs, output records exist already). HTTP/1.1 on `std::net` with a small own request
  reader (localhost, bounded headers and bodies, one thread per connection), so no server
  dependency; output by **polling** (`GET …?from=n`, every 100 ms, as the console repaints)
  instead of WebSocket (no handshake code, no extra crate). The web build's files are served from
  `--web DIR` (default: the `web/` folder beside the binary).
- **Token**: 128 random bits from the OS (`getrandom`, already in the lock file through other
  crates, MIT/Apache) printed in the start URL as a **fragment** (`http://127.0.0.1:N/#token=…`):
  fragments are not sent to servers, kept out of logs and Referer. The page keeps it in memory and
  sends `Authorization: Bearer …` on every API call; static files need no token (they hold no
  secret). Checks on every API call: token (constant-time compare), `Host` is `127.0.0.1:N` or
  `localhost:N` (DNS rebinding), `Origin` absent or the same origin.
- **API** (JSON): `GET /api/tools` → runner and env names (never their commands);
  `POST /api/run {language, code, runner?, env?}` → `{run}`; `GET /api/runs/{id}?from=n` →
  `{lines, dropped, state, stdin, prompt}`; `POST /api/runs/{id}/stdin {line}`;
  `POST /api/runs/{id}/stop`. A run is planned exactly as in the app (same `tools.toml`, same
  temporary file, same time limits); the page sends code, never a command line.
- **Deck tools over the web**: refused at first (the page can't show the trust bar's guarantees
  to the server); the user's own `tools.toml` only. *Author to decide* whether to allow them with a
  confirmation typed in the runner's terminal.
- **Web client**: `edu-tools::run` gets a wasm backend calling the API with `web-sys` `fetch`
  (Rust, no handwritten JavaScript; rule 11), enabled only when the page was opened from
  `edu-runner` (same origin and a token in the URL); otherwise Run stays disabled and says why.
- **Exported lesson page** (P6.2): the same detection turns its "needs the desktop app" notes
  into Run buttons when served by `edu-runner --web <lesson folder>`.
- Open for the author: (1) polling vs WebSocket, (2) deck tools over the web, (3) whether
  `edu-runner` also serves exported lesson pages (one tool for both) — proposed yes.

## D-082 — PDF chapters from the notes (P6.3)
Date: 2026-12-22 · Refs: F10, P6.3, D-079 · **decided by the author** (answers the D-079 open point)
- **Headings**: a slide made with the section-header layout is a **level-1** heading (its title);
  every other visible slide is a **level-2** heading with the slide's title.
- **Citations**: a notes paragraph that names an element label (`code#1`, `fig#2`, `md#1`,
  `doc#1`, `diag#1`, …: the labels of F14c) gets that element **at the end of the paragraph**:
  code as highlighted text, figures/pictures/diagrams as pictures, Markdown and docs as their
  text. Text and pictures so form one paragraph.
- **No citation** in the slide's notes: the **slide picture first**, then the notes under it.
- How (building it): our own page layout through upstream's `pdf` crate, reusing the
  `edu-markdown` layout for text and formulas (Typst is not on the licence allowlist, D-046).

## D-083 — Import of AsciiDoc lessons (F11c, Phase 6b L0)
Date: 2026-12-22 · Refs: F11c, F11b, D-020, C5 · asked by the author; mapping chosen while building
- **Why now**: to try the library (F11b) on the author's real lessons (Asciidoctor + reveal.js,
  custom Ruby macros of the author's own `asciiDocMacro.rb`).
- **Parser**: our own subset reader in a new `edu-adoc` crate, no dependency (no AsciiDoc crate on
  the licence list is needed for the subset; Asciidoctor itself is Ruby). Line based: document
  title and attributes, `==`/`===` titles, paragraphs, lists, delimited blocks (`----`, `....`,
  `--`, `++++`, `____`, `|===`), block attributes and roles, block macros, `include::`.
- **Mapping**: `==` → slide (title-only layout); a `==` directly followed by `===` slides becomes a
  section with a section-header slide (reveal.js vertical stack); `===` → slide. Paragraphs and
  lists → one `edu.markdown` element per slide (AsciiDoc inline markup turned into Markdown;
  `stem:[…]`/`latexmath:[…]` kept, our Markdown reads them; `[stem]` blocks → math fences).
  `[source,lang]` → `edu.insertCode`; `include::file[]` of a source file → file-backed block when
  the file exists (else inline with a note); `pycode::file[fname=f]` → file-backed block on that
  function's region. `image::` → picture when the file exists, else a note. `pyexe::file[title=…]`
  → launch button. `cvhelp::`/`pyhelp::`/`pydoc::`/`include::cvhelp://` → an `edu.markdown`
  placeholder naming the symbol, to import with Import Documentation (C5: nothing runs while
  importing). `[graphviz]`/`[plantuml]`/`[mermaid]` blocks → `edu.diagram`. `[.notes]` blocks →
  speaker notes. Style roles (`[.bBlack.sN3]`), `video::`, tables, `ifeval`, `include::` of
  `.adoc` style files: skipped and counted in the answer's `skipped` list (rule 15).
- **Layout**: elements stack top to bottom under the title in the slide's free area; the
  Markdown text first, then code/diagrams/pictures; heights from a simple line estimate. The
  author arranges them afterwards.
- **Folder import**: `edu.importAsciidocFolder {source, target}` mirrors the folder tree
  (`Ch1.Introduction/1.03.PythonOpenCV.adoc` → `target/Ch1.Introduction/1.03.PythonOpenCV.deckcraft`),
  copies nothing else; a deck's relative paths point back into `source` through `../` only when
  the import is given the same root (first version: paths are made relative to the new deck).

## D-084 — Preview feedback 7 (author, 2026-12-22)
Refs: UX29–UX32, F5h, F6, F7b, D-068, D-071
- **UX29 show console controls**: a console on the shown slide gets a top strip (drag to move;
  focused: arrows move, Shift+arrows resize), a bottom-right grip (drag to resize) and **Close**
  (hidden for the rest of the show). Changes go through `shape.setBounds`/`shape.visible` and are
  put back at the show's end, as code edits (D-071).
- **UX30 docs import**: the preview field has a maximum height and scrolls; source, symbol and
  Import move to the top of the pane so they are always reachable; the preview text is editable
  and the edited text is what Insert puts on the slide.
- **UX31 diagram templates**: a two-level select (language ▸ example) under the source; examples
  are our own small diagrams covering each language's main kinds (Graphviz: graph, digraph,
  clusters, records; PlantUML: sequence, class, activity, state, use case, component; Mermaid:
  flowchart, sequence, class, state, ER, Gantt, pie, mindmap). Choosing one fills the source (asks
  before replacing an edited source) and sets the language.
- **UX32 figures**: D-068 used only the newest PNG of a run. Now every PNG of the run, in the order
  written, goes to the block's linked pictures: the first to `fig#n`, the next to pictures linked
  with an order number (tag `EDU_FIGURE_OF=<block>` plus `EDU_FIGURE_N=<k>`), new ones placed
  beside the previous one. **Insert Figure** (Edu tab ▸ Insert, context menu on a code block) adds
  an empty linked picture for the selected block, so the author places and sizes it before the
  first run.
- The exported page keeps its **Copy** buttons (author).

**D-083 amendment · 2026-12-22 · as built.** Diagram blocks are kept as their source in a
Markdown code block (drawing needs a renderer, which runs only on request, C5): the author turns
them into diagrams with the Diagram pane. Pictures are copied into the deck (read from their full
path); web pictures are not downloaded, they stay as a link. Source files and programs are found
beside the lesson, in `imgs/` (pictures) and up to three folders above it (the lessons' `pyexe`
paths start at the course root); the deck refers to them relative to its own folder. A `==` slide
with nothing on it and `===` slides after it becomes a section-header slide; every `==` opens a
section. An indented paragraph is a literal block (code, `text`). Text before the first title goes
to the title slide's notes. Tried on a copy of the author's PerceptionML lessons (Ch1, Ch2, Ch5,
Ch6, 33 lessons): no step failed; e.g. *Image Filters* gives 57 slides, 30 pictures, 10 code
blocks, 5 launch buttons, 13 documentation placeholders; left out: style includes, `arrow::`,
`video::`, HTML passthrough.

## D-085 — Style-aware AsciiDoc import (F11c, author 2026-12-22)
**Context.** The first import (D-083) ignored the lessons' styles: box roles (`sN2`, `sN23`, `w50`…),
colour roles (`tColor`, `bColor`, `bgColor`), sizes (`font26`, `h300`, `p80`) and the reveal.js
theme, so pictures and text lost their places and slides overflowed. The author: reveal.js slide
sizes are only nominal; fixed-size pictures are scaled by real size / nominal size.
**Decision.**
- `edu-adoc::pre` expands the lesson like Asciidoctor before parsing: `include::` of `.adoc` files
  (recursive, relative to the includer), attribute entries and references, `ifdef`/`ifndef`/
  `ifeval` (and one-line `ifdef::x[text]`); `<style>` passthrough blocks are collected as CSS.
  Attributes come from the defaults of the revealjs backend, `.asciidoctorconfig(.adoc)` files from
  the root down to the lesson (nearer wins) and the command's `attributes` (e.g. `mystyle`).
- `edu-adoc::css` reads the class rules it needs (widths and `calc()`, heights, max-height,
  inline-block, float, border, radius, padding, margin, background with alpha, colour, font size,
  `transform: scale`, text alignment, `overflow`) with `svgtypes` for colours, and a `Theme` from
  the reveal.js theme CSS (`--r-*` variables: background colour and picture, text/heading/link
  colours, fonts, heading sizes and case, block margin) plus the highlight.js theme (dark or light
  code). Fonts not installed fall back to the deck's main font.
- `edu-adoc::flow` lays a slide out on the nominal canvas (`revealjs_width`×`revealjs_height`)
  the way reveal.js does: boxes in order, `inline-block` boxes in centred rows, floats beside what
  follows, content centred vertically; then the canvas plus reveal's margin is mapped onto the
  960-pt slide. A slide taller than the canvas is shrunk uniformly (reveal would overflow) and
  listed in the answer (`shrunk`).
- Listings take 90 % of the column at 0.55 em like reveal's `pre`. A listing is shrunk to fit its
  width and height while it stays ≥ 60 % of its size (new code-block option **Shrink text to fit**,
  `fit`, never larger than its size); beyond that, or in a scrolling box (`overflow: auto`), it is
  a window at its size, long lines wrapping, that scrolls. A box of fixed height gives a lone
  listing its height.
- Markdown elements gain `align` (left/center/right/justify) and `color`, used for the roles.
**Not reproduced.** `%step` fragments (shown at once), the theme's footer, overflow (shrunk instead),
fonts not installed (League Gothic → main font), web pictures (a link), docs macros (placeholders).

## D-086 — Python without a runner; pictures on the web downloaded on import (author 2026-12-22)
**Context.** The author's Windows `tools.toml` had environments but no runner, so Run and launch
buttons of the imported lessons said no runner runs `.py` files. Imported lessons showed pictures
on the web as links (D-083).
**Decision.**
- `Tools::runner_or_python`: when no runner lists the file's extensions and they are Python's,
  a built-in runner (`python (built in)`: `{python} -u {file}`, console input, figures,
  `-i -q -u` for the show's console) runs on the environment chosen for the block or button, else
  the one marked `default = true` (Tools pane: "Run Python files here when no runner is set for
  them"), else the first Python environment of the app's platform, else any it can start. A
  runner the user defines always wins; a runner *named* but missing is still an error. C5 holds:
  the interpreter comes from the user's own environments.
- `edu.importAsciidoc(Folder)` download pictures (and slide backgrounds) on the web by default
  (`download_pictures: false` keeps links): `edu_tools::web::get` (shared with Kroki: OS
  certificate checks, 20 s, 20 MB), only `http(s)`, only real pictures (a page in their place is
  refused); each address once, into `$TMP/deckcraft-edu-web`, then copied into the deck like a
  local picture. A failure keeps the link and is listed in `missing` with the reason.

## D-087 — The user's default Python wins over a deck's Python runner; environments run activated (author 2026-12-23)
The author ticked an environment as default Python and still saw a Python without `cv2`. The
built-in runner picked the right interpreter headlessly (Windows CLI, author's `tools.toml`), so
two gaps remained: a trusted presentation's Python runner (e.g. the demo decks', on a WSL
environment) beat the user's mark, and a conda environment started by path lacks its
`Library\bin` folders and runs `python` subprocesses from the system `PATH`.
- `Tools::add_deck`: when the user marks a Python environment `default` and has no Python
  runner of their own, a deck's Python runners are not added (its other entries are).
- `plan`: an environment without `activate`, started on this computer (not across WSL), gets
  its folders first on `PATH` (Windows: the folder, `Library\mingw-w64\bin`, `Library\usr\bin`,
  `Library\bin`, `Scripts`, `bin`; Linux: the interpreter's folder), before the `PATH` there was.
- The checkbox reads "Default Python: run Python code here unless one of my runners runs it".

## D-088 — SVG pictures draw their text and embedded pictures (amends D-029; author 2026-12-23)
Slides of 2.03 (pictures exported as SVG by a slide tool) lacked their labels and photos: D-029
drew no `<text>` and no `<image>`. Seam S2 now enables craft-svg's `tree-render` (bounded
resvg with text and raster images, the craft-libs path) instead of `draw`:
- text: a usvg `FontResolver` over `FontDb::global()` (`document_face`, the same substitutes as
  slide text; `fallback_for` per missing character); face bytes are handed over without copying;
- `<image>`: `data:` addresses only, through craft-svg's `ImageResolver` (16 MiB of embedded
  SVG, 2 levels, 40 M pixels); linked files are never read;
- new locked crates: `fontdb` (MIT), `jpeg-encoder` ((MIT OR Apache-2.0) AND IJG, with the IJG
  statement in `NOTICE`/`ATTRIBUTION.md`), `qoi`, `unicode-vo`, `xmlwriter`, craft-libs codecs.

## D-089 — AsciiDoc import looks documentation blocks up with the Default Python (author 2026-12-23)
`cvhelp`/`pyhelp`/`pydoc` blocks were left as notes (C5: nothing runs on import); the author
wants them imported. The import now calls `edu.importDocs` (Python source) for each, with the
environment the user ticked Default Python (D-087), or the one named by `docs`; `docs: false`
or no ticked environment keeps the note, which now says why. This runs only the user's own
interpreter on a symbol name, like the course's `cvhelp.py` (import the module, read its
help); no code of the lesson runs. A failed lookup is listed and leaves the note. Docsets were
tried first (they run nothing), but the OpenCV docset answers C++ overloads (`cv::gapi::…`),
not the `cv2` signatures the lessons show.

## D-090 — Wide slides from an AsciiDoc lesson (author 2026-12-23)
The author wants the imported lessons to fill a 16:9 screen. A slide show can't reflow a slide,
so the shape is chosen at import: `aspect` (`"canvas"`, the default, or a ratio such as
`"16:9"`) widens the slide while the content keeps reveal.js's scale and is centred, and the
theme's background spans the width, which is what reveal.js shows on such a screen. The menu has
"… as 16:9 Slides…" entries beside the lesson and folder imports.

## D-091 — Lesson library: course folder, Lessons pane and show panel (2026-12-23)
The author asked how to move through the whole lesson tree. A new `edu-library` crate (L6,
registered by `edu-app`) holds the model and four headless commands: `edu.libraryOpen {root}`
(remembered in `library.json` beside the user's `tools.toml`), `edu.libraryContents {path}`
(chapters and slide titles from `edu-export`'s lesson outline, cached by file time),
`edu.librarySearch {query}` (deck names first, then slide titles; every word must match) and
`edu.libraryGoTo {path, slide}` (`file.open` then `slide.go`). Paths are relative to the root;
`..` and absolute paths are refused, and the automation read root applies. The tree is
everything under the root (hidden folders skipped, natural order: `2.10` after `2.9`); the
`library.toml` override of L1 is not done yet. The GUI is a **Lessons** pane and, in the slide
show, a panel toggled by Ctrl+L or the control bar (keyboard-first: the find field takes focus;
Esc closes). Choosing a slide of another deck during a show opens that deck and restarts the
show there, because a show is bound to one document. A launch button whose program is a
`.deckcraft` file (no code block) opens it instead of running anything (C5 unaffected: no
program starts). Nothing is written to the course folder.

**D-084 amendment · 2026-12-23 · UX32 as built.** `place` fills figure `k` (tag `EDU_FIGURE_N`,
absent = 1) with the run's `k`-th PNG; a missing one is created after figure `k-1` (right of it,
else below, else offset, always on the slide) and labelled `<first label>.k`. Figures beyond the
run's count keep their last picture (deleting would lose the author's placement). `edu.insertFigure
{id}` adds the block's next figure as a dashed placeholder (SVG + PNG) until a run fills it.
`edu.runOutput` answers `figures` (all ids) beside `figure` (the first).

**D-082 amendment · 2026-12-23 · P6.3 as built.** `edu-export::book` lays the lesson out in a
presentation of its own (a second `Session`, paper-sized pages, 56 pt margins), with
`edu.insertMarkdown` blocks measured by `edu-markdown` (so formulas work) and pictures (slide
renders at 2 px/pt, copies of cited elements with their SVG), then writes it with upstream's
`pdf::export` — no seam. Headings wait for the block they introduce, so none ends a page; a
heading equal to the previous one is not repeated. Each page has a hidden title (the heading it
continues), which upstream turns into the page's bookmark: a bookmark per page, not per heading,
until a seam lets the export take an outline. Text is drawn as pictures (Edu Markdown), so only
those words are not searchable in the PDF. Figure numbering per chapter is left for later.

**D-091 amendment · 2026-12-23 · L1 as built.** `library.toml` (FORMATS §7) is groups of paths,
written by `edu.librarySaveTree` from the current list (never over an existing file unless
`replace`), then edited by hand. When present it is the whole library (only what it names, in
its order); bad entries are left out and reported, an unreadable file falls back to the folders
with a warning (rule 15: the pane shows it). TOML, like `tools.toml`, so the author edits one
syntax.

## D-092 — Book syntax in speaker notes (F15; author 2026-12-23, syntax chosen while building)
The author wants the slides' notes to carry the documented text, with pictures, code, tables,
Markdown and documentation cited in it "as LaTeX does for figures", so one lesson exports as a
book. Notes stay Markdown (D-080); the book syntax adds (FORMATS §8):
- **Headings** `#`, `##`, `###` → book levels 1–3. A slide whose notes have a heading gets no
  automatic title heading; otherwise D-082 holds (section-header slide → 1, other slides → 2).
- **Placement** `![Caption](@label)` alone in a paragraph: the element with that label (F14c:
  `code#1`, `fig#2`, `md#1`, `doc#1`, `diag#1`, `con#1`, `run#1`; `fig#3.2` for a run's second
  figure) is placed there as a numbered float with the caption. `@slide` is the slide picture.
  A relative path (`imgs/x.png`) is a picture file of the lesson folder.
- **Reference** `@label` in running text → "Figure 2.3" / "Listing 2.1" / "Table 2.2" (numbered
  per level-1 chapter, words in the export language); a link in HTML and DOCX. A referenced
  element never placed is placed after the first paragraph that cites it (the LaTeX float rule).
  A bare label without `@` keeps the D-082 behaviour.
- **Fenced divs**: `::: it` / `::: en` (any language code) hold one language; text outside a
  language div is common. `::: speaker` holds what is said but never exported.
- Kinds → captions: code → Listing; pictures, figures, diagrams, slide → Figure; a Markdown
  element made only of a table → Table; Markdown, docs, consoles → Box.
Why: Markdown image syntax and pandoc-style `@` references are what an author already knows;
the notes stay readable as plain text and the slide show shows them unchanged.

## D-093 — One book model, three writers (F15, P6.2/P6.3 extended)
- `edu-export::notes` parses the notes into a document model (`book::Doc`: headings, paragraphs
  of Markdown inlines, floats with number and caption, language filter applied); `edu.exportBook
  {path, format?, lang?, scope: "deck"|"library", paper?}` (format from the extension:
  `.html`, `.docx`, `.pdf`). The library scope follows `library.toml` (D-091): one chapter per deck.
- **PDF**: the P6.3 page layout, fed from the model (numbered captions; bookmarks per heading).
- **HTML**: one `index.html` + `media/` (pictures as files, formulas as inline SVG as in D-080,
  code highlighted with Copy).
- **Word**: `craft-docx` on `craft-wordmodel` (storytold/craft-libs, same `rev`; rule 9: reuse
  the shared codec instead of writing OOXML here): headings as Heading 1–3 styles, paragraphs,
  pictures as inline images, code as monospace paragraphs with the highlight colours, formulas as
  PNG pictures (native Word equations later), captions with their numbers.

## D-094 — Integrated course library from both course folders (F11d; author 2026-12-23)
Sources: the newer `Classroom25_30/Documents/chapters` (lessons `CV_*`, `DL_*`, `OS_1`,
`LVM*`, `Extra_DL`, `Drones`: `pres.adoc` slides in English + `ita.adoc`/`eng.adoc` chapters)
and the older `PerceptionML/Lessons` (`Ch1`–`Ch6`, `CorsiSpeciali`, `PhDHealthPYIntro`). Both are
read only. A newer lesson replaces the older one it covers (matched by shared pictures and
titles: e.g. `CV_3` ↔ `2.02`, `CV_9` ↔ `2.09`+`2.10`, `DL_2/SKL1` ↔ `3.04`); older lessons not
covered are kept. The mapping is written once into a **`course.toml`** (FORMATS §9) at the root
of the new library, which the author can edit and re-import: `edu.importCourse {manifest,
target}` imports each entry (slides + chapters + assets), copies `imgs/`, `demo/` and the
scripts that `pyexe` names (also from the older tree), and writes `library.toml`. A lesson with a
chapter and no slides gets slides from the chapter.

## D-095 — Logical environments for the lessons' programs (F11d, F4b)
Lessons name a logical environment (`opencv`, `keras`, `torch`), set per lesson in `course.toml`.
`tools.toml` gains `[aliases]`: `opencv = ["winmambadevel", "wsl_med"]` — the first candidate that
can start on this computer wins (Windows app: a Windows env, else a `platform = "linux"` env run
through `wsl.exe`; Linux app: a Linux env, else a Windows env through interop). *Amended in B12:* the
alias's own order decides among the candidates that can start (from WSL, `winmambadevel` before
`wsl_med` when listed first: webcam demos need Windows), not the host's platform. An env name that
is not an alias keeps its meaning; an unknown one falls back to the Default Python (D-087) with a
note in the console. Nothing runs on import (C5).

## D-096 — Wheel and touchpad never turn slides in the show (F7e; author 2026-12-23)
In the show, the frame's slide move is undone by the Edu `show_step` hook when the frame's only
input was a wheel or touchpad scroll (no key, no click), so no seam is needed; scrollable
elements keep the wheel (UX24). Setting `show_wheel_turns` (default false) restores upstream's
behaviour (Edu ▸ Settings ▸ Wheel Turns Slides in the Show, kept in `look.json`).
Text size: `edu.textSize {id, by}` (code, Markdown, docs; from the size shown, 6–72 pt, one undo
step). The Documentation pane shows the selected page's size with Smaller/Larger and gets a
"Text size" for new pages (14 pt, not the slide text's 20 pt); in the show Ctrl+[ / Ctrl+] (the
font shrink/grow keys of office apps) act on the element under the pointer. Unlike scroll
positions the size is kept after the show: a size that is too big stays wrong next time.

## D-097 — AsciiMath: LaTeX-style backslashes (F7a; author 2026-12-23)
Lessons write `stem:[\theta]`, `\sum`, `\mu m`, `\]`: MathJax's AsciiMath reads `\name` as the
symbol, and `\]`/`\[` are AsciiDoc's escaped brackets. Our translator drew the backslash. Now a
`\` before a symbol name of the AsciiMath table is dropped (`\hbar`, `\mathbf` get table entries),
`\[`/`\]`/`\{`/`\}` are the bracket, `\ ` is a space; a lone `\` before anything else stays visible.

## D-098 — Chapter files merged into the notes on import (F15, F11d; B10, 2026-12-23)
The newer course keeps `pres.adoc` (slides) beside `ita.adoc` / `eng.adoc` (the chapter, in full).
`edu.importAsciidoc` merges them by default when the lesson is the only non-chapter `.adoc` in its
folder (with `P1.adoc`, `P2.adoc` and one `ita.adoc`, whose chapter is whose is unknown: pass
`chapters: [{path, lang}]`). Alignment is greedy and never goes back: a section goes to the next
slide showing one of its pictures (file names compared), else the next slide with its title,
else the slide of the section before; sections before the first match go to the title slide.
Each slide's own notes move into `::: speaker` (in every slide, once a chapter is merged), the
chapter text into `::: it` / `::: en`. Chosen over a fuzzy text match: pictures are the one thing
both files share exactly (the survey found every new lesson maps to the old ones by pictures).
In the export model a lesson whose notes have headings is "book-driven": the notes make the whole
outline, so slides with no chapter text add nothing (no automatic heading, no slide picture).
The folder import skips chapter files it merges. Block titles above pictures (`.Caption`) are now
read as the picture's caption (books) instead of bold text before the next paragraph.

## D-099 — Building the integrated library (F11d; B13, 2026-12-23)
- The older `Demo` folders are large (Ch2 465 MB, Ch4 909 MB, PhD 1.2 GB): they are not copied.
  Newer lessons copy their own `imgs`/`demo` (small) beside the deck; a file a lesson names but
  lacks is looked up by name in `search` folders (older `Demo`, every older `imgs`,
  `Ch4.DesignFramework/Demo/KerasVision`) and used where it is. Older lessons keep pointing at
  their sources in place (read only).
- Slides too full for a readable size (chapter files imported as slides): elements keep 8 pt
  (at most 96 pt) and sides of 12–9900 pt; their Markdown and code scroll in the show.
  CSS `font-size: 50%` is half the parent's type (was taken as half the box width).
- One Python runner for all platforms: a runner whose `cmd` is `{python}` runs where its
  environment is (a Windows env from WSL through interop, a WSL env from Windows through
  `wsl.exe`); `Host::runs` now lets Windows start Linux tools that way. A code block's or launch
  button's own env (a lesson's logical name) that this computer can't resolve gives way to the
  runner's `default_env`; an `env` passed to `edu.run` must exist.
- Library layout: `00.Setup`, `01.Python`, `02.Vision`, `03.MachineLearning`, `04.DeepLearning`,
  `05.Backends`, `06.Medicine`, `07.Special`; lessons with several slide files and one chapter
  (`DL_1`, `DL_2`, `Extra_DL`) import the chapter as its own lesson (`…Capitolo`).
- Image captions in notes may hold brackets and links: a placement's target is after the last `](`.

## D-100 — LaTeX written where AsciiMath is expected (F7a; author 2026-12-23b)
- AsciiDoc's `stem` means AsciiMath, but the course writes LaTeX in `[stem]` blocks too
  (`\begin{pmatrix}`, `\frac{a}{b}`, `\mathbf{K}`): read as AsciiMath it drew letters
  (`beg ∈ {±a tr ix}`). The math engine now reads AsciiMath source as LaTeX when it has an
  environment, `\left`/`\right` or a command with a braced argument; `\pi`, `(2\pi)/(\lambda)` and
  `\sqrt(x)` stay AsciiMath (D-097). This fixes decks already imported, without re-importing.
- Import: `[stem, latexmath]` (or `latex`) and `[stem]` under `:stem: latexmath` become
  ```` ```latexmath ```` fences.

## D-101 — Documentation lookups without a Default Python (F7d; author 2026-12-23b)
- The import looked documentation up only with the environment marked Default Python and left
  a note when none was marked. Now it tries the user's environments (tools.toml only, C5): the
  Default Python first, then those of this computer's platform, then the others it can start,
  and keeps the first that has the module for the module's later symbols (for the run of the
  app). Once an environment served a module, a failed symbol is the symbol's fault: no other
  environment is tried for it.

## D-102 — Book pages and code colours (F15; author 2026-12-23b)
- PDF: a block that doesn't fit what is left of a page moves to the next page when short
  (≤ 6 lines); a longer one is split, first at its blank lines, then at its lines, with at least
  3 lines at a page's bottom. A code listing repeats its fence (and stays coloured), a table its
  header; formula fences and paragraphs holding a fence are never cut.
- Listings (floats with code) are set as coloured text in the PDF too, named as the element, so
  they can run over pages; the slide's picture of a code block is no longer used there.
- HTML colours the notes' fenced code as the slides do; Word colours every code line (the
  highlighter's spans become coloured runs on the `Code` paragraphs `craft-markdown` makes).

## D-103 — Show buttons, console scrollback, Lessons tree (UX; author 2026-12-23b)
- Show: left of a block's (or console's) ▶, a ■ Stop while its run lives and an environment
  pill that lists the user's `tools.toml` environments; the choice holds for that block until
  the show ends and goes to `edu.run {env}` (the deck is not changed). A console closed in the
  show (hidden) loses its buttons and its scroll bar.
- Consoles keep the last N lines of a run (Settings ▸ Console Lines Kept: 100/200/500/1000/2000,
  default 200, in `look.json`); files may hold up to 2000 lines / 256 KB. `ConsoleData.back`
  (lines scrolled up from the end; a new run resets it) is set by the scroll bar through
  `edu.updateConsole {back}`.
- Lessons pane: craft `List` in tree mode (folders closed until opened or while finding;
  chapters as section rows). Double click / Enter on a presentation opens its first slide; a
  click on a slide goes there. The same tree is a section of the Home page / start screen
  through a new S5 hook `Extension::home`.

## D-104 — Figures handled in the show like consoles (UX; author 2026-12-23c)
- The pictures a run draws (matplotlib, `edu.figure`) get the show console's strip: drag or
  arrow keys move, the corner grip (or Shift+arrows) resizes keeping the proportions, Close
  hides. Same temporary rule as consoles (D-084): put back when the show ends. Through
  `shape.resize` + `shape.move` and `shape.visible`, so automation can do the same.

## D-105 — Links to course folders instead of copies (author 2026-12-23c)
- `course.toml`: an asset `{from, to, link = true}`, `link_assets = true` for all, and
  `[[link]] {from, to}` for links in the library itself (demos that open `../../media` from
  their folder). `edu.importAsciidoc` takes `assets[].link` / `link_assets`.
- `edu_tools::link::make`: symlink on Unix (Linux, macOS, WSL); on Windows `symlink_dir` (needs
  Developer Mode) else a junction through `cmd /C mklink /J` (no rights needed; avoids an
  `unsafe` reparse-point call or a new dependency). Something at `to` is kept; a folder that
  cannot be linked is copied. A re-run of `edu.importCourse` adds missing links to kept decks.
- Limit, said in FORMATS §9: Windows programs cannot follow Linux symlinks (checked: `type` on
  `\\wsl.localhost\…\link\f.txt` fails), so a Windows Python started from WSL needs copies. A
  program run through a link reads and may write the source folder: links are opt-in.

## D-106 — Show slide number; most open presentations (author 2026-12-23c)
- Edu Settings ▸ **Slide Number in the Show** (off by default): "current / total" at the bottom
  right of the shown slide, hidden slides not counted; announced as "Slide n of N".
- Edu Settings ▸ **Most Open Presentations** (No Limit, 3, 5, 8, 12, 20; saved in `look.json`
  as `max_open`, 0 = no limit). When the count goes above it, the frame hook runs
  `edu.closeOldest {keep}`: the session's documents are in opening order, so the first ones
  close first (FIFO). The active presentation and any with unsaved changes are never closed
  (closing would lose work); the status line says how many were closed and kept. It acts right
  after the new one opens (the engine has no "before open" hook, and a seam for it is not
  worth it: the peak lasts one frame).

## D-107 — The user's own templates (B26; author 2026-12-23c)
- DeckCraft's starter templates are code (`engine::templates`, seeds on built-in themes); a
  course template is a whole deck (masters, background pictures, fonts). So templates are
  presentation files in a `templates` folder: beside the user's `tools.toml` and beside the
  program (a portable copy carries its own). `edu.templates` lists them; `edu.newFromTemplate
  {path}` opens one as a new untitled presentation (the file is never written).
- Shown as **Your Templates** tiles (first slide drawn by `deckcraft-render`) on the New page,
  after the starter templates (new seam S5 hook `Extension::new_page`), and on Home when there
  are some. Not compiled into the program: the course template carries the author's course
  artwork, which stays out of the repository.
- The classroom template `Lezione Computer Vision.deckcraft` (4 slides: title, section, text and
  formula, code) is made from an imported lesson (its masters and band) with
  `deckcraft-cli run`, saved through `.pptx` so only the media in use are kept (590 KB instead of
  20 MB: `.deckcraft` saving keeps media of deleted slides, an upstream behaviour).
- Show strips (D-084, D-104): a press, drag or release on a strip or grip no longer reaches the
  show as a click that turns the slide (`show_step` keeps the state while one of ours is hot).
