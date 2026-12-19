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

### Upstream map (fill in during Phase 0, the PoC depends on it)

| Concern | Upstream location | Notes |
|---------|-------------------|-------|
| `ShapeKind` definition | `crates/model/src/…` | TBD |
| Picture rendering (raster/SVG?) | `crates/render/src/…` | TBD: does it already draw SVG? |
| `.deckcraft` read/write | `crates/format/src/…` | TBD: how are unknown fields handled? |
| PPTX picture + `extLst` + shape tags | `crates/pptx/src/…` | TBD: `svgBlip`, `custDataLst` support? |
| Command registry | `crates/engine/src/cmd/` | TBD: is registration static or extensible? |
| Properties/side panels | `crates/ui-egui/src/…` | TBD |
| Theme tokens | `crates/ui-egui/…` / `craft` | TBD |
| Layer rules | `xtask/src/layers.rs` | TBD: how to place `edu-*` crates |

## 2. Core idea: one generic extension element

Instead of one upstream change per feature, add **one** generic element (seam S1):

```rust
ShapeKind::Extension(ExtensionShape)

struct ExtensionShape {
    kind: String,              // "edu.code", "edu.markdown", "edu.docs", "edu.console"
    version: u32,              // payload schema version, migrated by the owning crate
    payload: serde_json::Value,// element data, opaque to upstream
    fallback: FallbackRef,     // media id of the SVG (+ PNG) rendering
}
```

**The fallback SVG is the canonical static rendering.** Upstream code never needs to understand
Edu elements. It only draws the fallback (on screen, in PDF, as a PNG export and in PPTX). Edu
crates regenerate the fallback whenever the payload or style changes. This keeps the seams small
and makes the whole design degrade gracefully (C3).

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
| `edu-core` | L2–L3 | Payload envelope, `ExtensionKind` trait + registry, fallback generation helpers (SVG building, text→paths, PNG), source resolution cascade, region parser, snapshot/hash | file watching |
| `edu-code` | L3 | `edu.code`: syntect highlighting → SVG; style model | — |
| `edu-markdown` | L3 | `edu.markdown`: comrak → layout → SVG; math via Typst/mitex (O3) | — |
| `edu-docs` | L3 | `edu.docs`: doc bundle import/index/search, page rendering (reuses `edu-markdown`) | importer runs external commands |
| `edu-tools` | L3 | `tools.toml` model (`toml_edit`), environments, WSL↔Windows interop (path translation, process-tree stop), embedded copy, trust/import flow, process runner, external renderers (Kroki/CLI). Owns kinds `edu.console`, `edu.launch`, `edu.diagram`. | **runner, renderers** (`cfg(not(target_arch = "wasm32"))`) |
| `edu-runner` | bin | Local runner service (F5c): thin HTTP + WebSocket front-end over `edu-tools`, for the web build and exported HTML. Built for Linux; Windows build only for non-WSL users. | whole crate (desktop) |
| `edu-export` | L4 | Lesson model → HTML site and Typst → PDF chapters; lesson-folder packaging (F11) | — |
| `edu-ui` | L6 | egui overlays, property panels, style presets, tools editor, console, docs browser; registers commands | — |

Rules: dependencies only point downwards; there are no cycles between Edu crates; shared logic
lives in `edu-core` (no duplication). Exact layer placement is checked against `xtask/src/layers.rs`.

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
kills the Windows process tree (`taskkill.exe /T /F` if a plain kill is not enough). From Windows,
`platform = "linux"` goes through `wsl.exe -e`. No server is involved on the desktop.

**Runner service (F5c, D-014)**: a browser can't spawn processes, so the web build and exported
HTML call `edu-runner` on `127.0.0.1`. The service reuses `edu-tools`, so the logic exists once.
A Linux binary in WSL also serves a browser on Windows (localhost forwarding) and can still launch
Windows interpreters for webcam demos.

**Docs (F6)**: an external provider (from `tools.toml` `[docs.providers.*]`) writes a doc bundle →
it is imported into the deck as media → `edu.docs` element shows the tree, search and pages.
Normalisation of heterogeneous docstrings happens **in the Python provider**, where docutils and
napoleon are available. The Rust side only consumes the normalised format.

**Export (F10)**: deck + notes → intermediate *lesson model* → (a) static HTML site with optional
JS for interactivity in the output, (b) Typst document → PDF with chapters from notes, bookmarks and
attachments. Slide-only PDF reuses upstream `pdf`, with vector fallbacks.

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

## 6. Seams (planned; the authoritative list is [SEAMS.md](SEAMS.md))

S0 `CLAUDE.md` import line · S1 `ShapeKind::Extension` in `model` · S2 draw the fallback in
`render` · S3 persist in `format` · S4 PPTX mapping (picture + `svgBlip` + tags) · S5 UI hook for
overlays, panels and command registration · S6 register `edu-*` crates in the workspace and layers.
