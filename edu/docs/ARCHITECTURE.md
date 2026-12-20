# DeckCraft Edu — Architecture

> **How** the requirements in [VISION.md](VISION.md) are realised. Keep this file in sync with the
> code: when a design changes, update this file and add an entry to [DECISIONS.md](DECISIONS.md).

## 1. Upstream in one page (as of 2026-12)

- Cargo workspace. Crates are layered and the layering is enforced by `cargo xtask layers`:
  L0 `geom`, `color` · L1 `model`, `fonts` · L2 `text`, `media`, `anim`, `format` ·
  L3 `render`, `pptx`, `ppt` · L4 `pdf` · L5 `engine` · L6 `ui-egui`, `mcp`.
  Apps: `apps/deckcraft` (desktop), `apps/deckcraft-cli`, `apps/deckcraft-web` (WASM, trunk).
- Slides are rasterised on the CPU (`vello_cpu`) into a pixmap. egui shows that pixmap as a texture.
- Elements are a **closed enum** `ShapeKind` (preset/custom shape, picture, table, chart, group,
  connector, ink, media, SmartArt, `Opaque`). PPTX content that DeckCraft doesn't understand
  round-trips through `Opaque` / `raw_ext`.
- **Commands**: one file per command in `crates/engine/src/cmd/*` (`CommandSpec`: id, label,
  placement, shortcut, `enabled`, `run`). The UI, CLI, JSON control channel (127.0.0.1:7990) and
  MCP all go through `Session::execute`.
- Native file format `.deckcraft` = zip(`mimetype`, `presentation.json`, `media/<id>`, `chart-parts/<n>`).

### Upstream map (Phase 0 study, upstream at 68caaba7, craft-libs rev c7f3ca3)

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
| App entry points | `apps/deckcraft/src/main.rs:310`, `apps/deckcraft-cli/src/main.rs:53`, `apps/deckcraft-web/src/web.rs:56` | `edu_code::register()` at the top of each `main` (desktop, CLI) and of `start` (web), before the first `command_specs()` (S6, applied in P1.6). |

**Finding that led to D-022**: a picture with Edu tags round-trips through `.deckcraft` and PPTX
and opens in unmodified DeckCraft, while a new `ShapeKind` variant breaks opening in upstream builds
and needs a mapping in `craft_pptx` anyway.

## 2. Core idea: an Edu element is a tagged picture (D-022)

No new element type upstream. An Edu element is an ordinary `ShapeKind::Picture` whose shape tags
say what it is:

```text
Shape {
  kind: Picture { fill: PictureFill {
      media: <PNG fallback>,          // what any DeckCraft or PowerPoint shows
      svg:   Some(<SVG fallback>),    // seam S1; drawn when present (S2), written as svgBlip (S3)
      .. } },
  tags: [ ("EDU_KIND", "edu.code"),   // the element kind
          ("EDU_VERSION", "1"),       // payload schema version, migrated by the owning crate
          ("EDU_PAYLOAD", "{…}") ],   // compact JSON envelope (FORMATS.md §1)
  ..
}
```

**The fallback is the canonical static rendering.** Upstream code never needs to understand
Edu elements: it draws, prints and exports a picture. Edu crates regenerate the fallback whenever
the payload or style changes, and re-validate an element when they meet it, because upstream may
have cropped, recoloured or replaced the picture while keeping the tags. This keeps the seams small
and makes the whole design degrade gracefully (C3): an Edu deck opened in upstream DeckCraft or in
PowerPoint shows the pictures, and the tags survive their saves.

**Second carrier, later (D-024):** `ShapeKind::Extension { kind, version, payload, media, fallback }`
for content too large or binary for tags (doc bundles). It is complementary: `edu-core` hides the
carrier behind one element API, and PPTX export writes it as a tagged picture. Planned in Phase 4b.

Interactivity (scrolling, editing, run buttons, docs browsing) is an **egui overlay** placed over
the element's rectangle when the slide is shown at 1:1 in the editor or in the slideshow. The
overlay is provided by the Edu crate through a registry (seam S5).

```
 payload ──(edu crate: layout + highlight/markdown/math)──► SVG fallback ──► upstream render/PDF/PPTX
    ▲                                                                         
    └── egui overlay (edit / scroll / run) ◄── user interaction in editor or slideshow
```

## 3. Crates (all under `crates/`, the package name equals the folder name)

| Crate | Layer (target) | Responsibility | Desktop-only parts |
|-------|----------------|----------------|--------------------|
| `edu-core` | L4 (D-030) | Payload envelope and `EDU_*` tags (`element`), `ExtensionKind` trait + registry (`registry`), fallback helpers: coloured text lines → SVG with text as paths + PNG (`fallback`); later: source resolution cascade, region parser, snapshot/hash | file watching |
| `edu-code` | L6 (uses `engine`) | `edu.code`: own lexer (`highlight`, D-031), payload schema + `ExtensionKind` (`kind`), command `edu.insertCode` (`command`, D-032), `register()` | — |
| `edu-markdown` | L3 | `edu.markdown`: Markdown → layout → SVG (check craft-libs `craft-markdown`/`craft-math` first, else comrak; math O3) | — |
| `edu-docs` | L3 | `edu.docs`: doc bundle import/index/search, page rendering (reuses `edu-markdown`) | importer runs external commands |
| `edu-tools` | L3 | `tools.toml` model (`toml_edit`), environments, WSL↔Windows interop (path translation, process-tree stop), embedded copy, trust/import flow, process runner, external renderers (Kroki/CLI). Owns kinds `edu.console`, `edu.launch`, `edu.diagram`. | **runner, renderers** (`cfg(not(target_arch = "wasm32"))`) |
| `edu-runner` | bin | Local runner service (F5c): thin HTTP + WebSocket front-end over `edu-tools`, for the web build and exported HTML. Built for Linux; Windows build only for non-WSL users. | whole crate (desktop) |
| `edu-export` | L4 | Lesson model → HTML site and Typst → PDF chapters; lesson-folder packaging (F11) | — |
| `edu-ui` | L6 | egui overlays, property panels, style presets, tools editor, console, docs browser; registers commands | — |

Rules: dependencies only point downwards; there are no cycles between Edu crates; shared logic
lives in `edu-core` (no duplication). Exact layer placement is checked against `xtask/src/layers.rs`.
A crate that defines engine commands depends on `engine` (L5), so it sits at L6 and registers its
`CommandSpec`s through seam S4 from the apps; `edu-ui` depends on `ui-egui` through an
`INTRA_LAYER_ORDER` entry (seam S6).

## 3b. How Edu plugs into DeckCraft (diagrams)

The diagrams use one colour code. **Upstream** (grey): DeckCraft code used as it is.
**Modified** (orange): an upstream crate or type changed by a seam (`Sn`, see [SEAMS.md](SEAMS.md)).
**New** (green): Edu code in `crates/edu-*`. **Planned** (dashed): designed, not written yet.
Rust has no inheritance, so **derived** below means either a type that *implements* an upstream or
Edu trait, or an upstream value *specialised by convention* (an Edu element is a `Shape` whose tags
say what it is; `edu.insertCode` is a `CommandSpec` value registered from outside the engine).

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

  subgraph L7["L7 apps (S6: edu_code::register() first thing)"]
    app["deckcraft (desktop)"]:::seam
    cli["deckcraft-cli (run, mcp)"]:::seam
    web["deckcraft-web (wasm)"]:::seam
  end
  subgraph L6["L6"]
    uiegui["ui-egui<br/>S5 panes + overlays (planned)"]:::upstream
    mcp["mcp"]:::upstream
    educode["edu-code<br/>edu.code kind · lexer · edu.insertCode"]:::new
    eduui["edu-ui<br/>overlays, panels"]:::planned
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

  app --> educode
  cli --> educode
  web --> educode
  app --> uiegui
  cli --> mcp
  eduui -.-> educode
  eduui -.-> uiegui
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
    <<derived · CommandSpec value>>
    id = "edu.insertCode"
    run = insert_code()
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
    +text_lines(lines, TextStyle) Fallback$
  }
  class Code {
    <<derived · implements ExtensionKind · edu-code>>
  }
  class CodeData {
    <<new · edu-code::kind>>
    +language, text: String
    +style: CodeStyle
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
  Note over R: at start-up each app calls edu_code::register() (S6):<br/>kind into the Edu registry, specs into the engine registry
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
  pp["PowerPoint: draws the SVG<br/>LibreOffice: draws the PNG<br/>both keep the tags"]:::upstream
  up["unmodified DeckCraft: draws the PNG,<br/>keeps the tags, drops svg on save"]:::upstream
  rebuild["Edu: ExtensionKind::fallback<br/>rebuilds both pictures from the payload"]:::new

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

## 4. Key flows

**Source resolution (F2)**: `path` (relative to the deck) → if missing, search the deck's folder
tree for the same file name containing the same region → if not found, use the embedded `snapshot`.
The UI shows a badge: `linked` / `modified on disk` / `relinked?` / `snapshot only`. On the web
build it is always the snapshot.

**Write-back (F3)**: edit in overlay → diff (`similar`) of the region against the current file →
confirmation → check permissions and that the file is unchanged since read (hash) → write the
region only → refresh snapshot and fallback.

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

**Docs (F6)**: an external provider (from `tools.toml` `[docs.providers.*]`) writes a doc bundle →
it is imported into the deck as media → `edu.docs` element shows the tree, search and pages.
Normalisation of heterogeneous docstrings happens **in the Python provider**, where docutils and
napoleon are available. The Rust side only consumes the normalised format.

**Export (F10)**: deck + notes → intermediate *lesson model* → (a) static HTML site with optional
JS for interactivity in the output, (b) Typst document → PDF with chapters from notes, bookmarks and
attachments. Slide-only PDF reuses upstream `pdf`, with vector fallbacks.

**Headless reach (AGENTS rule 14)**: every Edu action that changes a deck is an engine command
registered through seam S4, so `deckcraft-cli run`, the JSON control channel and the MCP server
(`list_commands`, `run_command`) reach it with no Edu-specific tool. Each binary calls the Edu
registration at the top of `main` (S6). Overlays and panels are UI only; their effects go through
commands. A future AsciiDoc converter (D-020) can therefore drive `deckcraft-cli mcp`/`run`.

## 5. Platform matrix

| Feature | Linux/WSL2 | Windows | macOS | Web |
|---------|:---:|:---:|:---:|:---:|
| Edu elements display/edit | ✔ | ✔ | ✔ | ✔ |
| File-backed code | ✔ | ✔ | ✔ | snapshot only |
| Write-back | ✔ | ✔ | ✔ | — |
| Run tools | ✔ (also Windows interpreters through interop) | ✔ (also through WSL) | ✔ | through `edu-runner` |
| Diagrams (external renderer) | ✔ | ✔ | ✔ | cached SVG only |
| Doc import (provider) | ✔ | ✔ | ✔ | import a prebuilt bundle only |
| Export HTML/PDF | ✔ | ✔ | ✔ | ✔ (where upstream supports file saving) |

## 6. Seams (the authoritative list is [SEAMS.md](SEAMS.md))

S0 `CLAUDE.md` import line · S1 `PictureFill.svg` in `model` (+ media walker) · S2 draw SVG
pictures in `render` (craft-svg) · S3 map `svg` ↔ `svgBlip` in `pptx/convert.rs` · S4 command
registration hook in `engine` · S5 UI hooks for panes and canvas overlays · S6 workspace, layers
and app registration calls. Later (D-024): S7–S9 for the `Extension` carrier.
