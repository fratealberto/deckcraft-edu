# DeckCraft Edu — Architecture

> **Who this is for.** A programmer who knows programming well but is new to this code base, and
> possibly to Rust. It explains the context and goals, how upstream DeckCraft works in the parts
> that matter, how the Edu extension is designed, **every upstream piece we changed and what it
> does inside DeckCraft**, and how to add or change features without breaking upstream
> compatibility. *What* we build and why is in [VISION.md](VISION.md); file and payload schemas in
> [FORMATS.md](FORMATS.md); individual choices in [DECISIONS.md](DECISIONS.md) (`D-0xx`).
>
> **Keep it true.** When a design changes, update this file in the same commit and add a decision.

**Contents**
1. [Context and goals](#1-context-and-goals)
2. [DeckCraft in depth: the parts Edu builds on](#2-deckcraft-in-depth-the-parts-edu-builds-on)
3. [The Edu design](#3-the-edu-design)
4. [What we changed inside DeckCraft (seams)](#4-what-we-changed-inside-deckcraft-seams)
5. [The Edu crates](#5-the-edu-crates)
6. [Diagrams](#6-diagrams)
7. [Key flows](#7-key-flows)
8. [How to extend: a cookbook](#8-how-to-extend-a-cookbook)
9. [Platform matrix](#9-platform-matrix)
10. [Glossary](#10-glossary)

---

## 1. Context and goals

### 1.1 What DeckCraft is
[DeckCraft](https://github.com/storytold/deckcraft) is a presentation editor written entirely in
Rust, aiming at PowerPoint parity. It runs as a desktop app (Linux, Windows, macOS, FreeBSD), as a
command-line tool (`deckcraft-cli`: render, convert, run commands, serve MCP) and in the browser
(the same code compiled to WebAssembly). It reads and writes its own `.deckcraft` format and
PowerPoint `.pptx`, imports old `.ppt`, and exports PDF, PNG and GIF. The user interface is drawn
with egui (an immediate-mode GUI library); slides are drawn on the CPU into a bitmap.

DeckCraft belongs to the **Craft** family of apps (same owner, same rules: the shared `AGENTS.md`)
and uses the shared library repository **craft-libs** for parsers and codecs (PPTX/DrawingML
reading and writing, SVG, PDF writing, fonts…).

### 1.2 What Edu adds, and why
The author teaches programming and used to write lessons in Asciidoctor and Slidev with custom
extensions: good output, but text-only editing and fragile tooling. **DeckCraft Edu** is a fork
that adds teaching features to a WYSIWYG editor while staying compatible with upstream DeckCraft
and PowerPoint:

- **code blocks** with syntax highlighting, line numbers and highlighted lines, inline or linked to
  a source file (named regions, symbols), editable in place with write-back (F1–F3);
- **running code** through configured interpreters, including Windows Python from WSL for webcam
  demos, with output in the slide (F4, F4b, F5, F5b, F5c, F5d, F12);
- **library documentation** browsable inside a slide (F6), **Markdown + math** (F7), diagrams from
  text (F7b), styles and presets (F8);
- **compatibility**: every Edu element is also a faithful static picture for other apps (F9);
- **lesson export** to HTML and PDF chapters (F10) and self-contained lesson folders (F11).

The requirement IDs (`F…`, `C…`, `O…`) are defined in [VISION.md](VISION.md).

### 1.3 Constraints, and what they mean in practice

| Constraint | In practice |
|------------|-------------|
| **C1 Track upstream cheaply** | New code lives only in `crates/edu-*`. An upstream file is changed only through a *seam*: a minimal, marked (`EDU-SEAM(Sn)`) and registered change ([SEAMS.md](SEAMS.md)). Upstream is merged regularly (`/edu-sync`); seams are where conflicts can happen, so they must stay few and small. |
| **C2 Follow upstream rules** | Pure Rust, no webviews or handwritten JS, no `unsafe`, clippy with `-D warnings`, no `unwrap`/`expect` outside tests, state changes only through registered commands, user text as English i18n keys, and **the WASM build keeps working**. |
| **C3 Graceful degradation** | A deck with Edu elements opens in upstream DeckCraft, PowerPoint and LibreOffice and shows a faithful static picture of every element; their saves keep the Edu data. |
| **C4 Platforms** | Linux/WSL2 first, then Windows/macOS desktop and the web build. Desktop-only code (processes, file system) is `cfg`-gated. |
| **C5 Safety** | Opening a deck never runs anything; tools come only from the user's `tools.toml`. |
| **C6 Proof of concept first** | Build it in the fork, then propose the generic hooks upstream. |

### 1.4 Where we are
Phase 0 (setup, upstream study, Windows cross-build, runner experiments) is done. Phase 1 builds the
first element, `edu.code`: the picture carrier and its seams (S1–S4, S6), `edu-core`, `edu-code`
with the `edu.insertCode` and `edu.updateCode` commands. They work from the CLI and MCP; the GUI
panel and overlays come with P1.8. The exact state is in `edu/progress/STATUS.md` and
`ROADMAP.md`.

---

## 2. DeckCraft in depth: the parts Edu builds on

### 2.1 Workspace, crates and layers
A Rust **crate** is a compilation unit (a library or a program); a **workspace** builds many crates
together with one `Cargo.lock`. DeckCraft's crates are in `crates/`, the programs in `apps/`.
Crates are arranged in **layers**: a crate may only depend on crates in lower layers, and
`cargo xtask layers` (table in `xtask/src/layers.rs`) fails the build otherwise. This keeps, for
example, the document model free of any GUI code, so the CLI and the web build reuse everything.

| Layer | Crate (`deckcraft-…`) | What it does | Edu relation |
|-------|-------------------|--------------|--------------|
| L0 | `geom` | Units (EMU, points), transforms, preset shape geometry, hit testing | used indirectly |
| L0 | `color` | RGB/HSL, theme colour slots, colour transforms | — |
| L1 | `model` | The document: presentation, masters, layouts, slides, shapes, text, themes, animations | **changed (S1)**: `PictureFill.svg` |
| L1 | `fonts` | Font database (bundled craft-fonts + system fonts), Office font substitutes, metrics, outlines, shaping | used by `edu-core` to turn text into paths |
| L2 | `text` | Text layout: shaped lines, bullets, alignment, autofit | — |
| L2 | `media` | Audio/video probing and decoding, playback mixer | — |
| L2 | `anim` | Slide-show timing: animation sequences, transitions | future (walkthrough steps, O7) |
| L2 | `format` | The `.deckcraft` file (zip of JSON + media) | unchanged; tests only (S1) |
| L3 | `render` | Draws slides into pixels with `vello_cpu`: fills, pictures, text, tables, charts | **changed (S2)**: draws SVG pictures |
| L3 | `pptx` | PPTX import/export (model ↔ craft-libs `craft-pptx`) | **changed (S3)**: SVG ↔ `svgBlip` |
| L3 | `ppt` | Old PowerPoint 97–2003 import | — |
| L4 | `pdf` | PDF export (slides, notes, handouts) | — (pictures go in as raster) |
| L4 | **`edu-core`** | Edu shared logic | **new** |
| L5 | `engine` | Sessions, undo history, selection, the command registry, pointer tools | **changed (S1, S4)** |
| L6 | `ui-egui` | The egui user interface (ribbon, panes, canvas) | S5 (extensions: panes, menu, canvas layer, frame); S5a (repair notice) |
| L6 | `mcp` | MCP server (JSON-RPC over stdio) for AI agents | unchanged, reaches Edu commands |
| L6 | **`edu-code`** | Code blocks | **new** |
| apps | `deckcraft`, `deckcraft-cli`, `deckcraft-web` | Desktop, command line, browser | **changed (S6)**: register Edu |

### 2.2 The document model (`crates/model`)
A `Presentation` holds masters, layouts and **slides**; a slide holds a list of **shapes**. The
types are plain Rust structs and enums with `serde` derives, so the same types are saved directly
as JSON in `.deckcraft`.

- `Shape` has an `id` (`ShapeId`, unique in the presentation), a `name`, an alt text `descr`, a
  position and size `xfrm` (`Xfrm {x, y, w, h, rot, flips}` in points), a `kind`, and **`tags`**:
  a list of `(name, value)` string pairs that DeckCraft keeps but does not interpret (PowerPoint has
  the same concept: shape tags). Edu stores its data there.
- `ShapeKind` says what the shape is: a preset or custom shape, a **picture**, a table, a chart, a
  group, a connector, ink, media, SmartArt, or `Opaque` (PPTX content kept as XML). It is a
  *closed* enum: adding a variant forces changes all over upstream, which is why Edu does not add
  one now (D-022).
- `ShapeKind::Picture { fill: PictureFill }`: `PictureFill.media` points at the image, plus crop,
  recolour and artistic-effect settings. Edu added `svg` (S1, see §4).
- **Media** (images, audio, video) are stored once in `Presentation.media`; shapes refer to them by
  `MediaId`. `add_media(name, content_type, bytes)` adds an item (identical bytes are shared) and
  returns its id. Media nobody refers to are dropped: `engine/src/media_refs.rs` walks every place
  that can hold a `MediaId`, so a new such field must be reported there (S1 did that).

### 2.3 The engine: sessions, commands, undo (`crates/engine`)
`Session` is the running editor state without any GUI: the open documents (`DocState`: the
presentation, the selection, the undo/redo history, the file path), preferences, clipboard and the
active tool. Every frontend owns one `Session`.

**Everything that changes a document is a command.** A command is a `CommandSpec`: an id such as
`shape.insert`, a label, a menu place, an optional shortcut, a *params doc* (a short schema shown by
`deckcraft-cli describe` and MCP `list_commands`), an `enabled` function (is it available now?) and
a `run` function. Upstream keeps one file per command family in `crates/engine/src/cmd/`.
`command_specs()` builds the list once (in a `OnceLock`, Rust's "initialise on first use"
cell) and `find_command(id)` looks one up.

`Session::execute(id, params)` is the single entry point, used by the GUI buttons and keys, by
`deckcraft-cli run`, by the JSON control channel and by the MCP server. It:
1. finds the command and checks `enabled`;
2. remembers the current document (an `Arc<Presentation>`: a shared, reference-counted pointer);
3. calls `run`, which changes the document through `Session::edit(|doc, selection| …)`.
   `edit` clones the presentation, lets the closure change the clone, then swaps it in
   (copy-on-write). Commands may call other commands; only the outermost one counts;
4. if `run` fails, puts the old document back, so **a failed command changes nothing**;
5. if the document changed, pushes the old one on the undo stack: **one command = one undo step**.

This is why AGENTS.md rule 14 asks every feature to be a command: the GUI, the CLI and AI agents
then all get it for free and behave the same. Upstream tests run every command with hostile
parameters (`engine/src/tests.rs`) to make sure none panics.

### 2.4 Frontends
- **`ui-egui`** (desktop and web): ribbon, side panes, the slide canvas with selection handles and
  overlays, the slide show. Buttons call `Session::execute`. Panes are chosen by id
  (`Pane::Task`), overlays are a fixed sequence of calls in `canvas.rs` (S5 will add a registry).
- **`deckcraft-cli`**: `render` (slides to PNG), `convert`, `run` (run commands on a deck, then save
  or export: our main headless test bench), `describe`/`commands`, and `mcp`.
- **Control channel**: `deckcraft --control 7990` accepts JSON lines on `127.0.0.1:7990` to drive the
  running app (`docs/control-protocol.md`).
- **MCP**: `deckcraft-cli mcp --automation-read-root DIR --automation-write-root DIR` exposes
  generic tools (`list_commands`, `run_command`, open/save/export…) to AI agents.

### 2.5 Rendering (`crates/render`)
`render` turns a slide into pixels with `vello_cpu` (a CPU vector renderer). Shapes are painted in
order; text goes through `text` and `fonts`. A picture is painted by `paint::picture`, which asks
`images::decode_at` for a bitmap of the needed size (raster formats through the `image` crate,
EMF/WMF rasterised, and since S2 **SVG** rasterised through craft-svg); decoded bitmaps are cached.
The GUI shows the resulting bitmap as a texture. PDF export embeds pictures as raster images.

### 2.6 Files
- **`.deckcraft`** (`crates/format` → craft-libs `craft-deckcraft-format`): a zip with
  `presentation.json` (the model, through serde) and `media/<id>`. Unknown JSON *fields* are ignored
  when reading, which is what lets an older or upstream build open a file with Edu's extra `svg`
  field; but an unknown `ShapeKind` *type* would make the file fail to open.
- **PPTX** (`crates/pptx/src/convert.rs` maps the model to and from craft-libs `craft-pptx` /
  `craft-drawingml`, which do the XML). Shape tags become PowerPoint tags (`p:custDataLst`,
  `ppt/tags/tagN.xml`), which PowerPoint is expected to keep (checked by hand in P1.7). A picture can carry an SVG next to its PNG
  (`asvg:svgBlip`, the way PowerPoint itself stores SVG pictures).

### 2.7 Upstream map (Phase 0 study, upstream at 68caaba7, craft-libs rev c7f3ca3)
Exact places, found while studying upstream; line numbers drift with upstream changes.

| Concern | Upstream location | Notes |
|---------|-------------------|-------|
| `ShapeKind` definition | `crates/model/src/lib.rs:296-337` | Internally tagged serde enum (`"type"`), no `#[serde(other)]` fallback. Exhaustive matches without `_`: `model/src/lib.rs:484` (`kind_name`), `engine/src/media_refs.rs:145` (media walker), `pptx/src/convert.rs:1807` (`shape_kind_to`). Others use `matches!`/`_ =>`; check `engine/src/tools/hit.rs:283` and `render/src/renderer.rs:779`. |
| Shape side data | `Shape.tags: Vec<(String,String)>` (`model/src/lib.rs:365`), `Shape.raw_ext` (368) | `tags` round-trip in `.deckcraft` and PPTX (`p:custDataLst` → `ppt/tags/tagN.xml`, 64 MiB cap, test `pptx/tests/it/tags.rs`). Precedent: `engine/src/icons.rs:15` marks shapes with a tag. Shape `raw_ext` is **not** written to PPTX (model-only). |
| Media | `Presentation.media: Vec<MediaItem>`, `add_media` (`model/src/lib.rs:950-1115`) | Bytes kept out of JSON, deduplicated by content; ids share one space with shapes. A new `MediaId` field must be reported in `engine/src/media_refs.rs` or it is pruned. |
| Picture rendering | `render/src/paint.rs:190` `paint::picture` → `render/src/images.rs:124` `decode_at` | Raster through `image` (png/jpeg/gif/webp/tiff/bmp), EMF/WMF rasterised at the target size by `render/src/metafile.rs:36`, global LRU cache. **No SVG upstream** (SVG media drew as the "missing" box); Edu seam S2 adds `render/src/svg.rs`. A vector format can be added the way `metafile.rs` is (one branch in `decode_at`). |
| SVG libraries | craft-libs `craft-svg` (features `tree`, `draw`) → usvg/resvg 0.48.1 | Already in `Cargo.lock` through the `craft` UI facade; craft-svg's manifest asks apps to use it rather than usvg directly. |
| PDF | `crates/pdf/src/lib.rs:518` | Slides are raster images plus an invisible text layer; a PNG fallback is enough. |
| `.deckcraft` read/write | `crates/format/src/lib.rs` → craft-libs `craft-deckcraft-format` | Serde directly on model types. Unknown **fields** are ignored; an unknown `ShapeKind` **type** makes the file fail to open (reported Damaged). `VERSION = 1` is written, not checked. |
| PPTX picture / svgBlip / tags | `crates/pptx/src/convert.rs` (model ↔ `craft_pptx`), writer/reader in craft-libs `craft-pptx`, `craft-drawingml` | `craft-drawingml` reads and writes `asvg:svgBlip` (`PictureFill.svg`), but DeckCraft drops it (`convert.rs:184`, the model's `PictureFill` has no `svg`). `craft_pptx::ShapeKind` is a closed copy of the model enum. `Opaque` re-emits kept XML only for `graphicFrame/sp/grpSp/cxnSp` roots, and its preview `p:pic` has no tags. |
| Command registry | `crates/engine/src/cmd.rs:44` `CommandSpec` (all fields `pub`), `cmd.rs:161` `command_specs()` | Closed: a `OnceLock` filled from 28 hard-coded `module::specs()` calls; `cmd!` and the param helpers are `pub(crate)`. Registering from outside needs a seam (e.g. `register_specs()` read in `get_or_init`, called before the first `command_specs()`; GUI apps first call it at `ui-egui/src/app.rs:132`). Engine tests run every spec with hostile params (`engine/src/tests.rs:1834`). Mutation: `Session::edit` (copy-on-write, undo when the doc `Arc` changes). |
| Properties/side panels | `crates/ui-egui/src/panels.rs:58` `Pane::Task(String)` | `view.pane {"pane": id}` opens any id, but the title (`panels.rs:83`) and body (`panels.rs:156`) are closed matches: one line each per new pane. Dialogs: static `FORMS` table, `pub(crate)` (`dialogs.rs:145`). Ribbon: hand-written per tab (`ribbon.rs:207`); `CommandSpec.menu` feeds only the palette and keymap. |
| Canvas overlays | `crates/ui-egui/src/canvas.rs:42-146` | Fixed sequence of `module::show(app, ui, space)` calls; template `canvas/find.rs`. One call line per overlay. |
| Theme tokens | craft facade roles (`draw.role(\|c\| c.accent.solid)`, `TypeRole`), `crates/ui-egui/src/sizes.json` via `theme::root_env()` | The `Tokens` struct in `ui-egui/src/theme.rs` is legacy (used only in `effect_presets.rs`); new code uses the craft roles. |
| Layer rules | `xtask/src/layers.rs:35` `TABLE` | An unregistered crate is an error. Dependencies go strictly downwards; same-layer edges only through `INTRA_LAYER_ORDER` (empty). egui only at L6+. Apps are `Exempt`. |
| Workspace | `Cargo.toml` | `members = ["crates/*", …]` (glob: `crates/edu-*` join automatically); `[workspace.dependencies]` holds the internal path crates; lints `[lints] workspace = true`. |
| App entry points | `apps/deckcraft/src/main.rs:310`, `apps/deckcraft-cli/src/main.rs:53`, `apps/deckcraft-web/src/web.rs:56` | `edu_app::register()` at the top of each `main` (desktop, CLI) and of `start` (web), before the first `command_specs()` (S6, applied in P1.6). |


**Finding that led to D-022**: a picture with Edu tags round-trips through `.deckcraft` and PPTX
and opens in unmodified DeckCraft, while a new `ShapeKind` variant breaks opening in upstream builds
and needs a mapping in `craft_pptx` anyway.

---

## 3. The Edu design

### 3.1 Core idea: an Edu element is a tagged picture (D-022)
Upstream knows nothing about code blocks, and we do not want to teach every upstream module about
them (C1). So an Edu element is an **ordinary picture shape** with three extra tags:

```text
Shape {
  kind: Picture { fill: PictureFill {
      media: <PNG fallback>,          // what any DeckCraft, LibreOffice, old reader shows
      svg:   Some(<SVG fallback>),    // seam S1; drawn when present (S2), written as svgBlip (S3)
      .. } },
  tags: [ ("EDU_KIND", "edu.code"),   // the element kind
          ("EDU_VERSION", "1"),       // payload schema version
          ("EDU_PAYLOAD", "{…}") ],   // compact JSON envelope (FORMATS.md §1): the real content
  ..
}
```

Everything upstream does with pictures keeps working on Edu elements for free: select, move, copy,
group, z-order, animate, undo, save, export, print. Edu code recognises an element by its tags,
reads the payload (e.g. the code text, language, style) and **redraws the pictures from it**
whenever something changes.

The **payload is the truth; the pictures are a cache.** Upstream or another app may crop, recolour
or replace the picture while keeping the tags; Edu can always rebuild the pictures from the payload
(`ExtensionKind::fallback`). If the short tags `EDU_KIND`/`EDU_VERSION` disagree with the payload
(another app edited one), the payload wins and they are rewritten (`element::repair_tags`).

Checked in P1.7 with an unmodified upstream build: it opens Edu decks (`.deckcraft` and PPTX),
draws the PNGs and keeps every payload, but **drops `svg` when it saves** (it does not know the
field). PowerPoint keeps the tags and the SVG but saved our pictures **without the PNG**; DeckCraft's
PPTX reader (craft-drawingml `blip_fill`) can't read an SVG-only picture, so the element comes back
as an empty rectangle that still carries its `EDU_*` tags (`element::is_stripped`).

Both cases are repaired **on request** (D-034): `edu-core::repair::scan` lists what is out of date
(`no_vector`, `no_picture`, `resized`, `reshaped`, `tags`, `outdated`; unreadable elements are only
reported), `repair` redraws from the payload. The commands `edu.check` / `edu.refresh` (crate
`edu-app`) expose this headless, and the GUI offers a **Repair** notice when a document opens (seam
S5a). A window kind tells the scan its size matters through `ExtensionKind::fit`.

### 3.2 The payload envelope and versions
`EDU_PAYLOAD` holds `{"kind": "edu.code", "version": 1, "data": {…}}`. `data` belongs to the kind's
crate, which also owns its version: a crate that changes its schema in an incompatible way bumps
the version and implements `ExtensionKind::migrate` from older versions. Compatible additions need
no bump: unknown keys are **kept** when an element is rewritten (`#[serde(flatten)]`), so an older
build never deletes fields a newer build wrote. Schemas are in [FORMATS.md](FORMATS.md).

### 3.3 The fallback pictures (D-029, D-030, D-033)
Each element carries an **SVG** (vector, sharp at any zoom, drawn by DeckCraft with S2 and by
PowerPoint) and a **PNG** at 2 px per point (for LibreOffice, older readers and upstream builds).
Text is written into the SVG as **outlines** (paths) taken from the same fonts DeckCraft uses, so it
looks identical everywhere and needs no font on the viewer's machine (and the SVG renderer in use
does not draw `<text>` anyway). `edu-core::fallback` builds both from coloured text lines.

A code block is a **window** on the code (D-033): its size decides how many lines and columns show,
at an unchanged type size; the pictures are always drawn at exactly the shape's size, so they are
never stretched. Resizing is followed by `edu.updateCode`, which redraws.

### 3.4 Interactivity (planned, P1.8)
Scrolling, editing in place, run buttons and docs browsing will be **egui overlays** drawn over the
element's rectangle in the editor and the slide show, provided by Edu crates through a registry
(seam S5). The overlays only *show* and *collect input*; anything that changes the deck still goes
through commands, so it also works headless.

```
 payload ──(edu crate: layout + highlight/markdown/math)──► SVG + PNG ──► upstream render/PDF/PPTX
    ▲
    └── egui overlay (edit / scroll / run) ◄── user interaction in editor or slide show
```

### 3.5 A second carrier, later (D-024)
Tags suit small payloads. For large or binary content (documentation bundles) a
`ShapeKind::Extension {kind, version, payload, media, fallback}` variant is planned (Phase 4b,
seams S7–S9). It complements the picture: `edu-core` will hide which carrier an element uses, and
PPTX export will still write a tagged picture.

---

## 4. What we changed inside DeckCraft (seams)

Each seam below says what the upstream piece normally does, what changed, and why. In the code,
search `EDU-SEAM(Sn)`; the authoritative list with exact files is [SEAMS.md](SEAMS.md).

### S0 — `CLAUDE.md`: the AI guide
Upstream's `CLAUDE.md` imports `AGENTS.md` for AI assistants. We append one line importing
`edu/docs/AI_GUIDE.md`. Fork only.

### S1 — `PictureFill.svg`: a picture can carry a vector version
- **Upstream role.** `PictureFill` (`crates/model/src/style.rs`) describes the image of a picture
  shape: which media item, crop, recolour, artistic effect.
- **Change.** A new optional field `svg: Option<MediaId>` holds an SVG version of the same picture
  (serde skips it when empty, so files without it are byte-identical).
- **Knock-on changes, each one line.** `engine/src/media_refs.rs` reports the new reference, or the
  SVG media would be dropped as unused. `picture.change` (replace picture) and *Remove Background*
  clear `svg`, because the vector would show the old image; Compress Pictures keeps it (same image)
  (D-028). A test literal in `pptx/tests` gains `svg: None`.
- **Effect on non-Edu decks.** None: the field is absent.
- **Tests.** Native save/load keeps the field; media walker sees it; changing the picture drops it.

### S2 — SVG pictures in the renderer
- **Upstream role.** `render` decodes picture media into bitmaps (`images::decode_at`) and paints
  them (`paint::picture`). Upstream had no SVG support: an SVG picture showed the "missing" box.
- **Change.** New `render/src/svg.rs` parses SVG through craft-libs `craft-svg` with strict limits
  (size, depth, no external files, no DTD) inside `catch_unwind`, and rasterises at the size the
  slide needs; `decode_at` gains an SVG branch; `paint::picture` prefers `PictureFill.svg` when
  present (except while an artistic effect is shown). `rasterize_svg` is exported for `edu-core`.
  Root `Cargo.toml` and `render/Cargo.toml` add the `craft-svg` dependency (already in the lock
  through the UI).
- **Effect on non-Edu decks.** SVG pictures inserted by users now draw (an upstream improvement).
- **Tests.** SVG pictures draw; the vector is preferred unless an artistic effect is set; broken
  SVGs draw nothing and never panic.

### S3 — PPTX keeps the SVG (`svgBlip`)
- **Upstream role.** `pptx/src/convert.rs` maps model types to and from craft-libs' PPTX types.
  craft-drawingml already reads and writes `asvg:svgBlip`, but the mapping dropped it.
- **Change.** Two lines map `PictureFill.svg` ↔ craft's `PictureFill.svg`.
- **Effect.** PowerPoint should show the crisp SVG and LibreOffice the PNG, both keeping the tags
  (expected from the formats; confirmed by hand in P1.7).
- **Tests.** `pptx/tests/it/svg_blip.rs` round-trips a picture with SVG and tags; `edu-code`'s
  integration tests save and reopen a code block as `.deckcraft` and PPTX through the engine's
  `file.saveBytes`/`file.openBytes` and edit it afterwards (P1.7).

### S4 — Commands from outside the engine
- **Upstream role.** `command_specs()` (`engine/src/cmd.rs`) builds the fixed list of commands
  from the engine's own modules.
- **Change.** `register_specs(provider)` stores functions that return extra `CommandSpec`s; the
  registry appends them when it is built. A registration after that is refused with an error (it
  would otherwise be lost silently). Re-exported from `engine/src/lib.rs`.
- **Effect.** Edu commands are ordinary commands: palette, CLI `run`/`describe`, control channel and
  MCP all see them; undo and rollback work as for built-ins.
- **Tests.** Extras follow built-ins; a late registration is refused.

### S5 — UI extensions: panes, menu items, canvas layer, frame hook (applied, P1.8 and P2.4, D-035, D-037)
- **Change.** New file `crates/ui-egui/src/extensions.rs`: `Extension {panes, shape_menu, canvas, frame}`
  and `register_extension`. Four one-line hooks: `canvas.rs` calls `canvas` right after
  `handles::show` (drawn over the slide, with the `CanvasSpace` that maps slide points to the screen); `panels.rs` asks it for the title and body of a
  `Pane::Task` id upstream doesn't know; `canvas/context_menu.rs` calls `shape_menu` at the end of
  the selection's items; `app.rs` calls `frame` once per frame next to the repair offer, before the
  commands' requests to the window (`Session::ui_requests`) are acted on; `show/ui.rs` calls
  `show_step` (after the frame's input, before the move is played) and `show_overlay` (after the
  slide picture) in the slide show (P2.6d).
- **Effect.** All Edu window code lives in `edu-ui`; `ui-egui` knows nothing of Edu. An extension
  changes the deck only through commands, like upstream's panes.
- **Next (F1b, F12).** Slide-show overlays: the slide is drawn in `show/ui.rs:208-223`
  (`with_canvas_space` → `RasterDisplay::…show_at(ui, pass.rect)`); an `overlay` entry in
  `Extension` would be called right after, with `pass.rect` and the slide index.

### S5a — Repair offer when a document opens (applied, P1.8a, D-034)
- **Change.** New file `crates/ui-egui/src/edu_repair.rs`; in `lib.rs` the module and a
  `SlideApp.edu_repair` field; in `app.rs` the field's init, a call to `edu_repair::offer` right after
  upstream's missing-fonts notice (`shell_body_end`), and `edu_repair::answer` on the output of
  `NoticeCenter::show`, which upstream ignored.
- **How.** Once per document uid, `offer` runs `edu.check` **by command id** (so `ui-egui` needs no
  Edu crate: without the Edu commands the call fails and nothing shows). With repairable elements it
  posts a sticky warning notice whose action is **Repair**; `answer` runs `edu.refresh` through
  `SlideApp::run` (one undo step) and reports how many were repaired. Closing the notice changes
  nothing. Text goes through `tl!`/`tn` (English keys); the notice is read by screen readers through
  craft's toast live region and its action is a focusable link.

### S6 — Workspace, layers and start-up registration
- **Change.** `xtask/src/layers.rs` places `edu-core` at L4, `edu-code` and `edu-app` at L6, with
  `INTRA_LAYER_ORDER` letting `edu-app` use `edu-code`; root `Cargo.toml` adds both to the workspace
  dependencies; each app's `Cargo.toml` depends on `edu-app` and its entry point (`main` for desktop
  and CLI, `start` for web) calls `edu_app::register()` first, before anything builds the command
  registry. A registration error is logged, never fatal.
- **Next kinds.** A new kind crate is registered inside `edu_app::register()`: the apps don't change.

### S7–S9 — The `Extension` carrier (planned, Phase 4b, D-024)

---

## 5. The Edu crates

Rules: Edu crates live in `crates/edu-*` (package name = folder name); dependencies point down the
layers; shared logic lives in `edu-core`, never duplicated. A crate that uses `edu-core` sits at L4
or above; a crate that defines engine commands depends on `engine` (L5) and so sits at L6.
Every crate and major module starts with a header (what, libraries and why, Rust concepts, upstream
touch points), see [LIBRARIES.md](LIBRARIES.md).

### 5.1 `edu-core` (L4, D-030): what every element kind shares
- **`element`** — recognise and (de)serialise elements. `TAG_KIND`/`TAG_VERSION`/`TAG_PAYLOAD`,
  `Envelope {kind, version, data}`, `is_element(shape)`, `read(shape) -> Result<Option<Envelope>>`
  (`Ok(None)` = not an Edu element, `Err` = an element with a broken payload), `write(shape,
  envelope)` (keeps other tags), `repair_tags(shape)` (payload wins).
- **`registry`** — the `ExtensionKind` trait (`kind()`, `version()`, `migrate()`, `fallback()`) that
  each kind implements, and a process-wide registry (`register`, `get`) so generic code can redraw
  or migrate any element without knowing its kind.
- **`fallback`** — coloured text to pictures: `Span {text, color}`, `TextStyle` (font family,
  size, line height, padding, background), `TextBlock` (lines + window size, first line, line-number
  colour, highlighted ranges and band colour), `text_block()`/`text_lines()` → `Fallback {svg, png,
  width_pt, height_pt}`, and `png()` (rasterise an SVG through `deckcraft_render::rasterize_svg`).
- **`Error`** — one `thiserror` enum for the crate (missing/bad payload, not a picture, unknown kind,
  unsupported version, fallback failure, invalid data).

### 5.2 `edu-code` (L6): code blocks (F1)
- **`highlight`** — our own table-driven lexer (D-031; syntect's bundled grammars have a licence
  outside the Craft allowlist). `highlight(text, language, theme) -> Highlighted {lines, background,
  band, muted, syntax}`. Submodules: `lang` (one `Lang` table per language: comments, quotes, escape
  rules, keywords, flags such as `dollar_vars`), `lexer` (the core and the code/CSS modes), `markup`
  (HTML/XML/SVG by tags, Markdown and AsciiDoc by lines, embedded code coloured in its own
  language), `tests`. Palettes `light` and `dark`, every colour at least 4.5:1 on background and band.
- **`kind`** — the `edu.code` v1 payload: `CodeData {language, text, style: CodeStyle {font, size_pt,
  theme, line_numbers}, view: Option<View {width_pt, height_pt, first_line}>, highlight, other}`,
  `check()` (limits: 64 KiB text, 4–200 pt, windows 1–10 000 pt, ranges), `fallback(data)` and the
  `Code` type implementing `ExtensionKind`.
- **`command`** — `edu.insertCode` and `edu.updateCode` (§7 and FORMATS.md). Both build the pictures
  first, then make one `Session::edit`: add PNG and SVG media, set the picture, write the envelope.
- **`register()`** — puts `Code` in the kind registry and the commands in the engine registry (S4).

| Command | Parameters | Result |
|---------|------------|--------|
| `edu.insertCode` | `text`, `language?`, `font?`, `size?`, `theme?` (`light`/`dark`), `line_numbers?`, `highlight?` (`[3, [5,7]]`), `first_line?`, `rect?` (`[x,y,w,h]`, the window; default: natural size cut to 90 % of the slide) | `{id, syntax}`; the new block is selected |
| `edu.updateCode` | `id` plus any of the above (`highlight: []` clears); without `rect`, redraws at the shape's current size | `{id, syntax}` |
| `edu.sourceStatus` | — | `{blocks: [{slide, id, path, select, file: ok/changed/relinked/missing/broken, detail, edited}]}` |
| `edu.refreshSource` | `ids?`, `force?` | `{refreshed, unchanged, skipped: [{id, reason}]}`, one undo step |
| `edu.redraw` | `ids?` | `{redrawn}`, one undo step (edu-app, D-041) |
| `edu.convert` | `id`, `to` (`code`/`markdown`/`text`), `language?` | `{id}`: a text box, Markdown or code element replaced in place by the other kind, text kept (Markdown ↔ code through one fenced block), one undo step (edu-app, UX7) |
| `edu.presets` | — | `{presets, used: {name: [id]}}` (edu-app) |
| `edu.setPreset` | `name`, `style` (null deletes) | `{name, redrawn}`, one undo step (edu-app, D-039) |
| `edu.writeSource` | `id`, `confirm?` | `{path, changed, diff, written}`; writes only with `confirm` (D-038) |
| `edu.insertMarkdown` | `text`, `font?`, `size?`, `theme?`, `preset?`, `rect?` | `{id, formulas, warning?}`; default size: the text's width (≤ 80 % of the slide) and height (D-047) |
| `edu.updateMarkdown` | `id` (`edu.markdown` or `edu.docs`), same fields, `highlight?`, `origin?` | `{id, formulas, warning?}`; the height follows the text when it did |
| `edu.insertDocs` | `text`, `origin?`, `highlight?`, and the fields of `edu.insertMarkdown` | `{id, formulas, warning?}`; an `edu.docs` element (D-063) |
| `edu.importDocs` | `source` (`python` + `env` / `docset` + `docset`), `symbol`, `sections?`, `highlight?`, `rect?` | `{id, symbol, version, sections, left_out, formulas}`; lookup + insert, one undo step (edu-app) |
| `edu.docsReimport` | `id`, `confirm?` | `{changed, added, removed, replaced}`; replaces the text only with `confirm` (edu-app) |
| `edu.reindentCode` | `id`, `width?` (1–16, default 4) | `{id, syntax?, changed}`; one undo step (F1c, D-050) |
| `edu.run` | `id` (code block or console), `runner?`, `env?`, `wait?` (s, ≤ 600) | `{console, run, runner, command, state?, status?, lines?}`; creates the console (one undo step) and starts the run (D-053) |
| `edu.runOutput` | `id` (console), `store?` | `{run?, state, status, lines, dropped, stdin}`; `store` puts a finished run's output in the console (not an undo step) |
| `edu.stopRun` / `edu.sendInput` | `id`, (`text`) | runtime only, no document change |
| `edu.updateConsole` | `id`, `runner?`, `env?`, `size?`, `font?`, `rect?` | `{id}`; redraws the window at the shape's size |
| `edu.insertLaunch` | `file` or `block` (a code block's id, UX10), `label?`, `args?`, `runner?`, `env?`, `single_instance?`, `size?`, `rect?` | `{id}`; a launch button (D-054) |
| `edu.updateLaunch` | `id` + the same fields | `{id}` |
| `edu.launch` / `edu.stopLaunch` | `id` | `{run, command}` / `{stopped}`; runtime only (single instance: stops the running one first) |
| `edu.launchStatus` | `id` | `{running, run?, state?, status?, lines?}` (last 50 lines) |
| `edu.runners` | — | `{runners: [{name, label, platform, extensions, default_env}], envs: [{name, label, platform}]}` |
| `edu.tools` | — | `{path, exists, envs: {name: entry}, runners: {name: entry}, renderers: {name: entry}}` read from the file |
| `edu.setTool` / `edu.removeTool` | `section` (`envs`\|`runners`\|`renderers`), `name`, `entry` (set), `rename_from?` | `{path}` / `{removed, path}`; one table changed, comments kept; needs a write root under automation (D-055) |
| `edu.testTool` | `section`, `name`, `language?`, `text?` | `{ok, command, state, status, lines}`: the program with `--version`; a renderer draws a small Graphviz graph (or `text`) |
| `edu.embedTools` | — | `{runners, envs, unknown}`: copies the entries the deck uses into `EDU_SETTINGS.tools` (one undo step, D-056) |
| `edu.deckTools` | — | `{entries: [{section, name, state: missing\|same\|different, command, entry}]}` |
| `edu.embedToolsFrom` | `path`, `confirm?` | `{entries: [{section, name, command}], embedded}`; adds another `tools.toml`'s envs and runners to the deck's copy (same name replaced) and lets this open deck use them; without `confirm` only lists; one undo step (UX8) |
| `edu.importTools` | `entries: [{section, name}]`, `confirm: true`, `replace?` | `{imported, path}`; writes the user's file (write root under automation) |
| `edu.replStart` / `edu.replSend` / `edu.replOutput` / `edu.replStop` | `runner?` / `text` / — / — | the show's interactive console (one per app, D-057); runtime only |
| `edu.renderers` | — | `{path, renderers: [{name, label, kind}]}` from the user's `tools.toml` (edu-diagram) |
| `edu.insertDiagram` | `language`, `source`, `renderer?`, `rect?` | `{id, by}`; renders now (desktop); default: the diagram's aspect in 60 % of the slide (D-048) |
| `edu.updateDiagram` | `id`, `source?`, `language?`, `renderer?`, `render?`, `rect?` | `{id, by?}`; renders again on change; keeps place and width, takes the new aspect |

File-backed code (P2.1–P2.3, D-036): `source` (pure text: regions, Python symbols, line ranges,
common indentation removed) and `file` (resolve the path from the deck's folder, relink by name,
sha256 hashes; reads through `deckcraft_engine::io::read_file`, so automation roots apply).
`edu.insertCode`/`edu.updateCode` also take `path` and `select`.

### 5.3 `edu-app` (L6): what the apps register, and commands for every kind
- **`register()`** — calls each kind crate's `register()` (now `edu_code`) and adds the generic
  commands; the apps call only this (S6).
- **`edu.check`** / **`edu.refresh`** — over `edu_core::repair` (D-034, §3.1).

| Command | Parameters | Result |
|---------|------------|--------|
| `edu.check` | — | `{elements, repairable, findings: [{slide, id, kind, problems, error?}]}` |
| `edu.refresh` | `ids?` (default: every repairable element) | `{repaired: [id]}`, one undo step; nothing changes when nothing needs it |

### 5.4 `edu-ui` (L6): Edu in the window
- **`register()`** — `edu_app::register()` plus the S5 extension; desktop and web call it (S6),
  the CLI calls `edu_app::register()`.
- **`md_pane`** — the **Markdown Text** task pane (`view.pane {pane: "edu.markdown"}`, or "Markdown
  Text…" in the context menu): Markdown source (coloured), style preset, font, size, code theme;
  **Apply** runs `edu.updateMarkdown`, or `edu.insertMarkdown` with nothing selected. The on-slide
  overlay and the resize redraw (`fit`) serve both element kinds (D-047).
- **`console`** — runs in the window (D-053): the live output of a running console painted over it
  (egui text, the console's colours), an input field while the program reads stdin, storing the
  output when the run ends (`frame`), Run/Stop for the selection (Edu tab, context menu), and
  `leave` (seam S5 `Extension::leave`) stops every run when the app closes.
- **`tab`** — the **Edu** ribbon tab (seam S5 `ExtensionTab`, D-049): Run (Run Code, Stop), Insert (Code Block and
  Markdown Text: an empty element in the middle of the slide, then the on-slide editor and the
  pane; Diagram: `edit.deselect` + the Diagram pane), Panes (`view.pane`), Elements (`edu.check`,
  `edu.refresh`, `edu.redraw`, results in the status line).
- **`diag_pane`** — the **Diagram** task pane (`view.pane {pane: "edu.diagram"}`, or "Diagram…"):
  language, renderer (from `edu.renderers`), source; **Render** runs `edu.updateDiagram` with
  `render: true`, or `edu.insertDiagram`. Without a renderer it says where to add one. The
  overlay edits the source on the slide too (D-048).
- **`pane`** — the **Code Block** task pane (`view.pane {pane: "edu.code"}`, or "Code Block…" in the
  canvas context menu of a block): code (monospace; Tab moves focus, UX1), language, theme, font, size, line
  numbers, highlighted lines (`3, 5-7`), first line shown; **Apply** runs `edu.updateCode`,
  **Revert** reloads the block. With no block selected the same form inserts one
  (`edu.insertCode`). The draft lives in egui memory, so typing changes nothing until Apply.
- **`overlay`** — editing the code on the slide (D-037): a double-click on a code block (the engine
  asks for the Format pane; `frame` turns that request into the editor) or "Edit Code on Slide" in
  its context menu opens a monospace, multi-line field over the block, coloured by
  `highlight::classes` with theme inks. Esc or a click elsewhere applies it with `edu.updateCode`
  (one undo step); Undo restores the old code. The pane's draft reloads when the block changes.
- **`show`** — interactive highlights in the slide show (D-040): `show_step` holds the show on the
  slide while regions are left (restores the position copied at frame start), `show_overlay`
  paints the block with the current region only, rasterized at screen size.
- **`fit`** — after each new undo step (not Undo/Redo), selected code blocks whose size no longer
  matches their window are redrawn (`edu.updateCode`) and that step is folded into the edit's step:
  one Undo restores size and picture together (D-035).

### 5.5 Planned crates

| Crate | Layer (target) | Responsibility | Desktop-only parts |
|-------|----------------|----------------|--------------------|
| `edu-markdown` | L6 (kind + commands) | `edu.markdown`: pulldown-cmark → blocks → own column layout → SVG glyph outlines (D-047); fenced code via `edu-code`'s highlighter; formulas via `edu-math` | — |
| `edu-math` | L1 (no engine dependency) | Formula engine behind `MathEngine` (D-074): Typst-math parser → `Node` tree, LaTeX and AsciiMath → Typst converters (D-078), TeX-like layout to `kurbo` paths with craft-fonts glyphs and drawn symbols (D-077); `engine()` picks the built-in one, the place to plug another library or an external tool | — |
| `edu-docs` | L6 | **exists, partly** (P5.1/P5.3, D-058): `bundle` (open and check a bundle folder), `page` (sections, excerpts, `edu:` links), `search`; commands `edu.docsOpen`, `edu.docsSearch`, `edu.docsPage` (stateless, by folder path). Since P5.2/P5.3 (D-061): `normalize` (Doxygen, NumPy/Google/Sphinx docstrings, RST → sectioned Markdown; OpenCV macros + LaTeX → Typst), `source::python` (dumper run with a `tools.toml` env), `source::docset` (Dash/Zeal index, both schemas; pages from `Documents/` or `tarix.tgz`; desktop only) and `source::html` (own lenient HTML reader → `Doc`); `source::command` (a `[docs.providers]` command such as `man {symbol}`, read by `normalize::man`; D-064); commands `edu.docsLookup`, `edu.docsets`, `edu.docsetSearch`, `edu.docsSetFolder`, `edu.docsProviders`. The `edu.docs` element is `edu-markdown`'s kind registered a second time, imported by `edu-app` (`edu.importDocs`, D-063) | Python and command sources run through `edu-tools`; docsets are only read |
| `edu-console` | L6 (kind + commands) | **exists** (P4.5): `edu.console` (last output as a terminal-like window), `edu.run`, `edu.runOutput`, `edu.stopRun`, `edu.sendInput`, `edu.updateConsole`; consoles map to runs in a process-wide table, outside the document (D-053). **P4.6**: `launch` (`edu.launch` button and its commands, `edu.runners`; D-054). **P4.2**: `tools` (Tools pane commands, D-055). **P4.3**: `deck_tools` (embedded copy, import; D-056). **P4.5c**: `repl` (show console, D-057) | runs through `edu-tools` |
| `edu-diagram` | L6 (kind + commands) | **exists** (P3.5): `edu.diagram`, `edu.renderers`/`insertDiagram`/`updateDiagram`; `outline` turns SVG `<text>` into glyph paths (D-048) | rendering through `edu-tools` |
| `edu-tools` | L4 (logic) | **exists** (P3.5, P4.1, P4.4): `config` (envs, runners, providers, renderers; `runner_for` by extension), `edit` (`toml_edit`: set/remove one entry keeping comments; atomic save), `platform` (host incl. WSL, path translation both ways), `plan` (placeholders, WSLENV, PYTHONUTF8, activation prefix, `wsl.exe -e`), `run` (start/stream/stdin/timeout/Stop of whole process trees, run registry; D-051), `render` (Kroki/CLI). The embedded copy and its import are commands of `edu-console` (D-056); the kinds live in L6 crates | **runner, renderers** (`cfg(not(target_arch = "wasm32"))`) |
| `edu-runner` | bin | Local runner service (F5c): thin HTTP + WebSocket front-end over `edu-tools`, for the web build and exported HTML | whole crate (desktop) |
| `edu-export` | L6 (kind-free commands) | Lesson model (chapters from sections, slides with notes and Edu elements, their files; `edu.lessonModel`) lesson-folder packaging (`edu.exportLessonFolder`, F11, D-079) and the lesson as one web page (`edu.exportLessonHtml`, `html.rs`, D-080: notes and element text through `edu-markdown`'s parser, formulas as SVG from `edu-math`, code through `edu-code`'s highlighter); later PDF chapters (P6.3) | — |

Layers are checked against `xtask/src/layers.rs` when each crate is created. Later UI (style
presets, tools editor, console, docs browser, overlays) goes into `edu-ui`.

---

## 6. Diagrams

Colour code: **upstream** (grey) is DeckCraft code used as it is; **modified** (orange) is an
upstream crate or type changed by a seam; **new** (green) is Edu code; **planned** (dashed) is
designed but not written. Rust has no inheritance, so **derived** means either a type that
*implements* a trait (`Code` implements `ExtensionKind`) or an upstream value *specialised by
convention* (an Edu element is a `Shape` whose tags say what it is; `edu.insertCode` is a
`CommandSpec` value registered from outside the engine).

### Layers: new, modified and planned crates

Arrows point from a crate to what it uses (always downwards, checked by `cargo xtask layers`).
Only the edges that matter for Edu are drawn.

```mermaid
flowchart TB
  classDef upstream fill:#eef1f5,stroke:#8a94a3,color:#1f2328
  classDef seam fill:#ffe3b8,stroke:#c77700,color:#1f2328
  classDef new fill:#cdeccd,stroke:#2e7d32,color:#1f2328
  classDef planned fill:#ffffff,stroke:#2e7d32,stroke-dasharray:5 4,color:#1f2328
  classDef lib fill:#e8e0f5,stroke:#6a4fa3,color:#1f2328

  subgraph L7["L7 apps (S6: edu_app::register() first thing)"]
    app["deckcraft (desktop)"]:::seam
    cli["deckcraft-cli (run, mcp)"]:::seam
    web["deckcraft-web (wasm)"]:::seam
  end
  subgraph L6["L6"]
    uiegui["ui-egui<br/>S5 extensions · S5a repair notice"]:::seam
    eduapp["edu-app<br/>register() · edu.check · edu.refresh"]:::new
    mcp["mcp"]:::upstream
    educode["edu-code<br/>edu.code kind · lexer · edu.insertCode"]:::new
    eduui["edu-ui<br/>Code Block pane · redraw after resize"]:::new
  end
  subgraph L5["L5"]
    engine["engine<br/>S1 media refs, picture.change · S4 register_specs"]:::seam
  end
  subgraph L4["L4"]
    pdf["pdf"]:::upstream
    educore["edu-core<br/>envelope · tags · kind registry · fallback"]:::new
  end
  subgraph L3["L3"]
    render["render<br/>S2 svg.rs, rasterize_svg"]:::seam
    pptx["pptx<br/>S3 svg ↔ svgBlip"]:::seam
    ppt["ppt"]:::upstream
  end
  subgraph L2["L2"]
    format["format (.deckcraft)"]:::upstream
    text["text"]:::upstream
    media["media"]:::upstream
    anim["anim"]:::upstream
  end
  subgraph L1["L1"]
    model["model<br/>S1 PictureFill.svg"]:::seam
    fonts["fonts"]:::upstream
  end
  subgraph L0["L0"]
    geom["geom"]:::upstream
    color["color"]:::upstream
  end
  craftsvg["craft-svg (craft-libs)"]:::lib

  app --> eduui
  cli --> eduapp
  web --> eduui
  eduapp --> educode
  eduapp --> educore
  eduapp --> engine
  uiegui -. "edu.check / edu.refresh by id" .-> eduapp
  app --> uiegui
  cli --> mcp
  eduui --> eduapp
  eduui --> uiegui
  eduui --> educode
  educode --> educore
  educode --> engine
  engine --> pdf
  engine --> pptx
  engine --> format
  educore --> render
  educore --> fonts
  educore --> model
  render --> craftsvg
  render --> model
  pptx --> model
  format --> model
  model --> geom
  model --> color
```

### Types: new, derived and modified

```mermaid
classDiagram
  direction LR

  class Shape {
    <<upstream · model>>
    +id: ShapeId
    +name, descr: String
    +xfrm: Option~Xfrm~
    +kind: ShapeKind
    +tags: Vec~(String, String)~
  }
  class PictureFill {
    <<modified S1 · model>>
    +media: MediaId
    +svg: Option~MediaId~ (new)
    +crop, artistic, …
  }
  class Presentation {
    <<upstream · model>>
    +media: Vec~MediaItem~
    +add_media(name, type, bytes) MediaId
    +alloc_id() u32
  }
  class Session {
    <<upstream · engine>>
    +execute(id, params) Value
    +edit(f) T
  }
  class CommandSpec {
    <<upstream · engine>>
    +id, label, menu, params
    +enabled: fn
    +run: fn
  }
  class CommandRegistry {
    <<modified S4 · engine::cmd>>
    +command_specs() [CommandSpec]
    +find_command(id) CommandSpec
    +register_specs(SpecProvider) (new)
  }
  class SvgDrawing {
    <<modified S2 · render>>
    decode_at(): SVG branch (new)
    paint::picture(): prefers svg (new)
    +rasterize_svg(bytes, side) (new)
  }
  class PptxConvert {
    <<modified S3 · pptx>>
    picture_fill_to/from: svg ↔ svgBlip
  }

  class EduElement {
    <<derived · a tagged picture Shape>>
    kind = Picture(PictureFill: PNG + SVG)
    tags EDU_KIND, EDU_VERSION, EDU_PAYLOAD
  }
  class EduInsertCode {
    <<derived · CommandSpec values>>
    edu.insertCode → insert_code()
    edu.updateCode → update_code()
  }

  class Envelope {
    <<new · edu-core::element>>
    +kind: String
    +version: u32
    +data: Value
    +read(Shape) Option~Envelope~$
    +write(Shape, Envelope)$
    +repair_tags(Shape)$
  }
  class ExtensionKind {
    <<interface · new · edu-core::registry>>
    +kind() str
    +version() u32
    +migrate(Envelope) Envelope
    +fallback(Envelope) Fallback
  }
  class KindRegistry {
    <<new · edu-core::registry>>
    +register(ExtensionKind)$
    +get(kind) ExtensionKind$
  }
  class Fallback {
    <<new · edu-core::fallback>>
    +svg: bytes
    +png: bytes
    +width_pt, height_pt
    +text_block(TextBlock) Fallback$
    +text_lines(lines, TextStyle) Fallback$
  }
  class Code {
    <<derived · implements ExtensionKind · edu-code>>
  }
  class CodeData {
    <<new · edu-code::kind>>
    +language, text: String
    +style: CodeStyle (font, size, theme, line_numbers)
    +view: Option~View~ (window: size, first line)
    +highlight: Vec~[from, to]~
    +other: Map (unknown keys kept)
  }
  class Highlighter {
    <<new · edu-code::highlight>>
    +highlight(text, language, theme) Highlighted
    Lang tables · Lexer (code, CSS, markup, Markdown, AsciiDoc)
  }

  Shape *-- PictureFill : kind = Picture
  Shape <|-- EduElement : specialised by tags
  CommandSpec <|-- EduInsertCode : a value of
  CommandRegistry o-- CommandSpec
  CommandRegistry o-- EduInsertCode : via register_specs (S4)
  ExtensionKind <|.. Code : implements
  KindRegistry o-- ExtensionKind
  EduElement ..> Envelope : EDU_PAYLOAD
  Code ..> CodeData : reads
  Code ..> Highlighter : colours
  Code ..> Fallback : builds
  Fallback ..> SvgDrawing : rasterize_svg → PNG
  EduInsertCode ..> Session : edit()
  Session ..> Presentation : add_media, push shape
  Presentation o-- Shape
  PptxConvert ..> PictureFill : svg ↔ svgBlip
  SvgDrawing ..> PictureFill : draws svg first
```

### Flow of `edu.insertCode` (P1.6)

```mermaid
sequenceDiagram
  autonumber
  participant C as GUI · deckcraft-cli run · MCP run_command
  participant S as engine::Session (upstream)
  participant R as command registry (S4)
  participant I as edu-code insert_code (new)
  participant K as edu-code kind + highlight (new)
  participant F as edu-core fallback (new)
  participant RS as render::rasterize_svg (S2)
  participant P as Presentation (upstream)
  Note over R: at start-up each app calls edu_app::register() (S6):<br/>kind into the Edu registry, specs into the engine registry
  C->>S: execute("edu.insertCode", params)
  S->>R: find_command(id)
  R-->>S: CommandSpec (built-ins, then extras)
  S->>I: run(session, params)
  I->>K: kind::fallback(CodeData)
  K->>K: highlight: lexer → coloured spans
  K->>F: text_lines(lines, style)
  F->>F: glyph outlines (fonts) → SVG paths
  F->>RS: rasterize_svg(svg, side)
  RS-->>F: RGBA → PNG
  F-->>I: Fallback {svg, png, size}
  I->>S: edit(closure on doc and selection)
  S->>P: add_media(PNG), add_media(SVG), alloc_id()
  S->>P: push Picture {media, svg} with EDU_* tags
  S-->>C: {id, syntax} — one undo step, rolled back on error
```

### Where an Edu element goes

```mermaid
flowchart LR
  classDef upstream fill:#eef1f5,stroke:#8a94a3,color:#1f2328
  classDef seam fill:#ffe3b8,stroke:#c77700,color:#1f2328
  classDef new fill:#cdeccd,stroke:#2e7d32,color:#1f2328

  el["Edu element<br/>picture: PNG + SVG<br/>tags: EDU_*"]:::new
  dc[".deckcraft<br/>format: tags + svg field (no seam)"]:::upstream
  px["PPTX<br/>S3: svgBlip · p:custDataLst tags"]:::seam
  rd["render<br/>S2: SVG first, else PNG"]:::seam
  pdf["PDF export<br/>raster picture"]:::upstream
  view["editor · slideshow · PNG export"]:::upstream
  pp["PowerPoint: draws the SVG, keeps the tags,<br/>saves SVG only (drops the PNG)"]:::upstream
  up["unmodified DeckCraft: draws the PNG,<br/>keeps the tags, drops svg on save"]:::upstream
  rebuild["Edu: edu.check → Repair notice → edu.refresh<br/>rebuilds both pictures from the payload"]:::new

  el --> dc
  el --> px
  el --> rd
  el --> pdf
  rd --> view
  px --> pp
  dc --> up
  up -.-> rebuild
  pp -.-> rebuild
```

---

## 7. Key flows

**Life of a code block (implemented).** `edu.insertCode` reads the parameters into a `CodeData`,
colours the text (`highlight`), lays it out in a window and draws SVG + PNG (`edu-core::fallback`),
then in one `Session::edit` adds both media, creates the picture shape with the envelope in its tags
and selects it. Saving writes the tags and both media (`.deckcraft` as is, PPTX through S3).
Reopening needs nothing special: it is a picture. `edu.updateCode` reads the envelope back, applies
the changes, redraws at the shape's size and replaces the media; the old media are dropped as unused.
The sequence diagram in §6 shows the calls.

**Source resolution (F2)**: `path` (relative to the deck) → if missing, search the deck's folder
tree for the same file name containing the same region → if not found, use the embedded `snapshot`.
The UI shows a badge: `linked` / `modified on disk` / `relinked?` / `snapshot only`. On the web
build it is always the snapshot.

**Write-back (F3, implemented P2.5, D-038)**: edit on the slide or in the pane → `edu.writeSource
{id}` returns the unified diff (own line diff, `edu_code::diff`) of the file before and after →
the pane shows it with **Write** / **Cancel** → `edu.writeSource {id, confirm: true}` checks that
the file is where the block read it, unchanged since (hash) and not read-only, puts the block's
code in place of its part only (`source::replace`: indentation and line endings kept; refused for
a repeated region or one with other markers inside) and writes atomically through
`deckcraft_engine::io::write_file` (automation write root) → new hash and snapshot in the block.
Undo restores the block, not the file.

**Tools (F4/F5)**: lookup by runner *name* in the user `tools.toml` → if missing, offer the deck's
embedded copy (show commands, require confirmation) → spawn the process with placeholders
expanded → stream output to `edu.console`. The deck stores tool names, never trusted paths.

**Cross-OS execution (F4b, decision D-013)**: what matters is *where the interpreter process runs*,
not where the app runs. From WSL a runner with `platform = "windows"` starts the Windows executable
directly through WSL interop: arguments that are paths are translated with `wslpath -w`, and Stop
kills the Windows process tree with `taskkill.exe /T /F /PID <windows pid>` before the WSL-side
process: a plain kill leaves the children running (P0.8, D-026). Windows tools get their `env_vars`
through `WSLENV`, Windows Python gets `PYTHONUTF8=1`, and CRLF line ends are stripped. From Windows,
`platform = "linux"` goes through `wsl.exe -e`. No server is involved on the desktop.

**Runner service (F5c, D-014)**: a browser can't spawn processes, so the web build and exported
HTML call `edu-runner` on `127.0.0.1`. The service reuses `edu-tools`, so the logic exists once.
A Linux binary in WSL also serves a browser on Windows (localhost forwarding) and can still launch
Windows interpreters for webcam demos.

**Live demos (F12, F5d; later, D-027)**: demo process (Windows Python + injected shim) → JPEG
frames on stdout → `edu-ui` overlay texture on the slide; the shim reports its Windows PID and
exits when the pipe closes. `edu-ui` watches the displayed slide and stops processes whose
`lifetime` has ended (pipe close → `quit` → `taskkill /T /F`).

**Docs (F6, reworked in D-061)**: the user presses **Import Documentation**, picks a source and a
symbol → the source gives raw material (Python: signature + docstring dumped by a small script run
with a `tools.toml` env; docset: the HTML block at the symbol's anchor; command: its text output) →
`edu-docs::normalize` (Rust) turns it into one sectioned Markdown page → `edu.docs` stores it as
static text in its payload (an `edu.markdown` with `origin`, `highlight` and scroll). Normalising in
Rust, not in the Python provider (the earlier plan), lets the three sources share the rules and
the tests. Whole-library bundles stored in the deck come after Phase 4b (P5.7).

**Export (F10)**: deck + notes → intermediate *lesson model* → (a) static HTML site with optional
JS for interactivity in the output, (b) Typst document → PDF with chapters from notes, bookmarks and
attachments. Slide-only PDF reuses upstream `pdf`, with vector fallbacks.

**Headless reach (AGENTS rule 14)**: every Edu action that changes a deck is an engine command
registered through seam S4, so `deckcraft-cli run`, the JSON control channel and the MCP server
(`list_commands`, `run_command`) reach it with no Edu-specific tool. Each binary calls the Edu
registration at the top of `main` (S6). Overlays and panels are UI only; their effects go through
commands. A future AsciiDoc converter (D-020) can therefore drive `deckcraft-cli mcp`/`run`.

---

## 8. How to extend: a cookbook

Before any task: plan the sub-steps in `edu/progress/STATUS.md`, search upstream and `edu-core` for
something to reuse, and finish with a checkpoint (`edu/scripts/check.sh`, docs, local commit); see
[AI_GUIDE.md](AI_GUIDE.md) and [DEVELOPER_GUIDE.md](DEVELOPER_GUIDE.md).

### 8.1 Add a language to the highlighter
1. In `crates/edu-code/src/highlight/lang.rs` add keyword/type lists and one `Lang` entry to
   `LANGS`, starting from the closest existing one (`Lang { name: "Kotlin", aliases: &["kotlin",
   "kt"], keywords: &[KT_KW], ..C_LIKE }`). Aliases are lower case and must be unique (a test checks).
2. If the language needs a rule no flag covers, add a flag to `Lang` (default in `BASE`) and handle
   it in `lexer.rs` (code-like) or `markup.rs` (structure by lines or tags).
3. Add a test in `highlight/tests.rs` asserting the classes of a few typical tokens. The sweep test
   already checks the new language never changes or loses text on broken input.

### 8.2 Add a field to `edu.code`
1. Add it to `CodeData`/`CodeStyle`/`View` in `kind.rs` with `#[serde(default, skip_serializing_if
   = …)]`, so old payloads still read and unset fields don't bloat new ones. No version bump for a
   compatible addition; an incompatible change bumps `VERSION` and implements `migrate`.
2. Validate it in `CodeData::check` (limits keep hostile input harmless) and use it in `fallback`.
3. Accept it in `Params::apply` (`command.rs`) and describe it in both params docs.
4. Document it in FORMATS.md; test the stored value and its visible effect (tests/it/main.rs).

### 8.3 Add a new element kind (e.g. `edu.markdown`)
1. Create `crates/edu-markdown` (it joins the workspace by the `crates/*` glob) with
   `[lints] workspace = true`, the crate header and deny attributes (copy `edu-code/src/lib.rs`).
2. Register its layer in `xtask/src/layers.rs` (seam S6; L6 if it defines commands).
3. Implement `ExtensionKind` (kind id, version, `fallback` from the payload, reusing
   `edu_core::fallback` or adding shared helpers there).
4. Write its commands like `edu-code/src/command.rs`; expose `register()`.
5. Call its `register()` from `edu_app::register()` (the apps don't change).
6. Integration tests in `tests/it/main.rs`: insert, update, undo, hostile parameters, picture size.
7. Check headless reach: `deckcraft-cli describe <id>`, `run --cmd`, MCP `run_command`.

### 8.4 Add a command
A `CommandSpec` in the kind crate's `specs()`: id `edu.<verb><Object>`, English label (an i18n key),
`menu: &[]` until the UI has a place for it, a params doc in the engine's syntax (`?` optional,
unspaced `a|b` alternatives, `(…)` remarks, `→` result), `enabled` (e.g. `has_slide`) and `run`.
In `run`: validate everything first and refuse bad input with `EngineError::BadParams`; compute
pictures before editing; change the document in **one** `Session::edit`. Never panic (no
`unwrap`/`expect`): the engine rolls back on error, so returning an error is always safe.

### 8.5 When upstream must change: add a seam
Only when no extension point exists. Keep it to a hook, a field or a registration call; put the
logic in an Edu crate. Mark every touched spot `EDU-SEAM(Sn)` (`#` in TOML, `<!-- -->` in Markdown),
add or update the row in SEAMS.md and the summary in §4, add a test that fails without the seam,
and run `edu/scripts/check.sh --full` (all workspace tests, layers, WASM). Never reformat or fix
upstream code beside a seam.

### 8.6 Checks and tests
- `edu/scripts/check.sh` (quick: format, clippy and tests of the changed crates) after each step;
  `--full` (the upstream CI: every crate, doctests, assets, layers, WASM; about 2–4 minutes with
  cargo-nextest) when seams change or a phase closes.
- Unit tests sit next to the code (`#[cfg(test)] mod tests`); integration tests are one binary per
  crate in `tests/it/main.rs`. Tests check behaviour and relations ("wider than", "unchanged"),
  not exact values we chose, and never timings (AGENTS.md rules 27–31).
- Visual check headless: `deckcraft-cli run --cmd-file cmds.txt --export out.png`.

### 8.7 After an upstream sync
`/edu-sync` merges upstream; conflicts can only be in seams. Then: re-check the line references in
SEAMS.md and §2.7, run `check.sh --full`, and read upstream's new commits for features that overlap
ours (upstream solutions are preferred).

---

## 9. Platform matrix

| Feature | Linux/WSL2 | Windows | macOS | Web |
|---------|:---:|:---:|:---:|:---:|
| Edu elements display/edit | ✔ | ✔ | ✔ | ✔ |
| File-backed code | ✔ | ✔ | ✔ | snapshot only |
| Write-back | ✔ | ✔ | ✔ | — |
| Run tools | ✔ (also Windows interpreters through interop) | ✔ (also through WSL) | ✔ | through `edu-runner` |
| Diagrams (external renderer) | ✔ | ✔ | ✔ | cached SVG only |
| Doc import (provider) | ✔ | ✔ | ✔ | import a prebuilt bundle only |
| Export HTML/PDF | ✔ | ✔ | ✔ | ✔ (where upstream supports file saving) |


---

## 10. Glossary

| Term | Meaning |
|------|---------|
| **Seam** | A minimal, marked and registered change to an upstream file (C1, SEAMS.md). |
| **Element kind** | A type of Edu element (`edu.code`, later `edu.markdown`…), implemented by one crate through `ExtensionKind`. |
| **Envelope / payload** | The JSON `{kind, version, data}` in the `EDU_PAYLOAD` tag; `data` is the kind's own content. |
| **Fallback** | The static pictures (SVG + PNG) of an element, rebuilt from the payload; what other apps show. |
| **Window / view** | The visible part of a code block: size and first line; the type size never follows it (D-033). |
| **Tags** | `Shape.tags`, name/value strings kept by DeckCraft and PowerPoint (`p:custDataLst`). |
| **Media / `MediaId`** | Bytes (images, audio…) stored once per presentation and referenced by id. |
| **`CommandSpec`, command** | A registered action with id, params doc, `enabled` and `run`; the only way to change a deck. |
| **`Session`** | The editor state without GUI: documents, selection, undo history. |
| **Copy-on-write** | `Session::edit` changes a clone of the presentation and swaps it in; the old one becomes the undo step. |
| **Layer** | A crate's level (L0–L6, apps); dependencies only point downwards (`cargo xtask layers`). |
| **Points (pt), EMU** | 1 pt = 1/72 inch, DeckCraft's unit; PPTX uses EMU (12 700 per pt). |
| **craft-libs** | The shared Craft library repository (PPTX, SVG, PDF, fonts…), pinned at one `rev`. |
| **`Arc`, `OnceLock`, trait** | Rust: shared reference-counted pointer; a value initialised once on first use; an interface a type implements. |
