# DeckCraft Edu — Libraries (crates) and Rust notes

> Rule: **reuse before writing.** Before adding a crate, check (1) upstream workspace crates,
> (2) crates already in `Cargo.lock` / `[workspace.dependencies]`, (3) craft-libs. Only then
> look at crates.io. Every new dependency must have a licence on upstream's allowed list
> (MIT, Apache-2.0, BSD, Zlib… see upstream `AGENTS.md`), must build for `wasm32` (or be
> `cfg`-gated to desktop), and must get a row here with the reason.

## Candidate crates (status: proposed → adopted / rejected)

| Crate | Purpose | Why this one | WASM | Status |
|-------|---------|--------------|------|--------|
| `serde`, `serde_json` | Payload (de)serialisation | De facto standard; workspace dependencies upstream already uses | ✔ | adopted (edu-core) |
| own lexer (`edu-code/src/highlight.rs`) | Syntax highlighting (F1) | No crate: ~12 languages through keyword/comment/string tables, our own palettes (D-031). | ✔ | adopted (P1.6) |
| `syntect` | Syntax highlighting (F1) | The crate is MIT, but its bundled grammars (sublimehq/Packages) use a custom permissive licence that is not on the Craft allowlist (AGENTS.md rule 26). | ✔ (fancy) | rejected (D-031) |
| `two-face` | Extra syntaxes/themes for syntect | Grammars collected from many sources and licences; depends on syntect. | ✔ | rejected (D-031) |
| `craft-markdown`, `craft-math`, `craft-latex` (craft-libs) | Markdown, equations (OMML/MathML/LaTeX math/UnicodeMath), LaTeX documents | Found in craft-libs during P1.6: **check these first** for F7/F10 (rule "reuse before writing", AGENTS.md rule 9) before `comrak`/`typst`. | ? | evaluate (Phase 2–3) |
| `comrak` | Markdown + GFM tables (F7) | CommonMark-compliant, has a math (`$`) extension, gives an AST | ✔ | not used: `pulldown-cmark` is smaller and enough |
| `pulldown-cmark` 0.13 (no default features) | Markdown parsing (F7, P3.2) | CommonMark + GFM tables, strikethrough, task lists, `$` math events; MIT, deps MIT/Apache/Unlicense, no embedded data; pure Rust, WASM. `craft-markdown` (craft-libs) targets the Word model and has no math. | ✔ | adopted (D-047) |
| `typst` + `typst-svg` | Math (and later PDF chapters, F10) | Best pure-Rust typesetting. Crates all allowlisted, but `typst-library` embeds LPPL/MPL hyphenation patterns, the syntect/two-face grammars and CC-BY-SA-3.0 CSL styles (rule 26); 33.6 MB WASM, 9.0 MB gzipped. | ✔ | blocked (D-046) |
| `mitex` | LaTeX math → Typst math | Lets authors keep writing LaTeX. Its output calls functions of the mitex Typst package (Apache-2.0, to vendor), which imports `xarrow` (GPL-3.0: must be replaced by our own code). | ✔ | deferred by the author (D-045): final to-do list |
| AsciiMath → Typst | AsciiMath notation (F7a) | Existing crate if maintained and allowlisted, else our own small translator (D-042) | ✔ | to evaluate in P3.1 |
| `craft-svg` (craft-libs, feature `tree-render`, D-088) | Draw SVG pictures in `render` (seam S2), with their text and `data:` pictures; brings `fontdb` (MIT) and craft-image-codecs (`jpeg-encoder`: IJG, stated in `NOTICE`) | The craft-libs bounded entry point to usvg/resvg 0.48.1, already in `Cargo.lock` through the UI; its manifest asks apps to use it instead of usvg directly. MIT OR Apache-2.0. | ✔ | adopted (P1.3) |
| `usvg` / `resvg` | Parse/convert SVG, text→paths, PNG fallback | Only through the `craft-svg` re-exports (never a direct dependency). | ✔ | via craft-svg |
| `toml_edit` 0.25 (feature `serde`) | Edit `tools.toml` preserving comments (F4, P4.1) | Format-preserving, unlike `toml`; already in `Cargo.lock` through `toml`; MIT OR Apache-2.0. | ✔ | adopted (edu-tools) |
| `directories` | User config paths per OS | Not needed: `edu_tools::config::user_path` follows XDG / APPDATA / macOS in a few lines | n/a | not used |
| `sha2` | Snapshot/source hashes | Check whether upstream already has a hash crate and use that | ✔ | proposed |
| `sha2` 0.10 | Hash of file-backed snapshots (P2.3, D-036) | Already in `Cargo.lock` through craft-automation; MIT OR Apache-2.0; pure Rust, WASM. | ✔ | adopted (P2.3) |
| `similar` | Diffs for write-back preview (F3) | Simple API, used by `insta` | ✔ | not used: licence not verifiable against the allowlist offline; own LCS line diff in `edu_code::diff` (D-038) |
| own AsciiDoc reader (`edu-adoc`) | Import of Asciidoctor/reveal.js lessons (F11c) | No crate: a line-based reader for the subset lessons use, plus inline markup → Markdown (D-083). Asciidoctor itself is Ruby. | ✔ (parser; the commands are desktop only) | adopted (L0) |
| own folder scan (`edu-library`) | Lesson library (F11b, D-091) | No crate: `std::fs` walk (depth 8, 5000 decks), natural sort, a JSON file (`serde_json`) for the remembered root; `toml` (already used by `edu-tools`) for `library.toml`. | ✔ (model; reading files is desktop only) | adopted (L1, L2) |
| `svgtypes` 0.16 | CSS colours (`#rgb`, `rgb()`, `rgba()`, names) in the AsciiDoc import's style reader (D-085) | Already in `Cargo.lock` through `usvg`; MIT OR Apache-2.0; pure Rust, WASM. | ✔ | adopted (edu-adoc) |
| `image` (workspace) | Picture sizes and compositing the theme's background picture over its colour (D-085) | Upstream workspace dependency. | ✔ | adopted (edu-adoc) |
| `notify` | Watch source files for changes | Standard cross-platform watcher | — | proposed (desktop) |
| `thiserror` | Error enums | Already used upstream, so stay consistent | ✔ | adopted (edu-core) |
| `tiny_http` + `tungstenite` | `edu-runner` HTTP + WebSocket (F5c) | Small, synchronous, few dependencies. The alternative `axum` + `tokio` is more capable but heavy for a localhost helper. Check whether upstream's control channel already has a reusable server. | — | evaluate |
| `wait-timeout` / std `Child` | Process timeouts and kill | std only (P4.4): a watcher thread polls `try_wait`; Unix `process_group(0)` + `kill -KILL -<pgid>`; `taskkill /T /F` for Windows | — | std (no crate) |
| `ureq` 3 (rustls, ring, platform verifier) | Kroki HTTP calls (F7b, P3.5) and pictures on the web downloaded by the AsciiDoc import (`edu_tools::web`, D-086) | Blocking, small, rustls; already in `Cargo.lock` through craft-libs with these features, so no new package; MIT OR Apache-2.0. | — (desktop only) | adopted (edu-tools) |
| `toml` 1 | Read `tools.toml` (P3.5) | Already in `Cargo.lock` through craft-libs; MIT OR Apache-2.0. Editing with comments kept still needs `toml_edit` (P4.1). | ✔ | adopted (edu-tools) |
| `roxmltree` 0.21 | Read a rendered SVG to outline its `<text>` (P3.5, D-048) | Read-only XML tree with byte ranges, DTDs refused; already in `Cargo.lock` through craft-svg; MIT OR Apache-2.0. | ✔ | adopted (edu-diagram) |
| `chrono` (workspace, feature `clock`) | The date an imported documentation page records (`edu-app`, P5.4) | Already upstream's date crate (AGENTS rule 12); `clock` only on desktop, where lookups run. MIT OR Apache-2.0 | — (desktop only) | adopted (edu-app) |
| `rusqlite` 0.38 (feature `bundled`, no defaults) | Read Zeal/Dash docset indexes `docSet.dsidx`, `tarixIndex.db` (P5.3b) | Safe SQLite API; `bundled` compiles SQLite itself, so no system library is needed on Windows/macOS. MIT; `libsqlite3-sys` MIT; SQLite is public domain; `fallible-*-iterator` MIT OR Apache-2.0. Desktop only (`cfg(not(wasm32))`); opened read-only with `?immutable=1`. | — (desktop only) | adopted (edu-docs) |
| `flate2` 1 | Inflate one page out of a docset's `tarix.tgz` (P5.3b) | Already in `Cargo.lock`; MIT OR Apache-2.0. `tarixIndex.db` gives the deflate block offset, so a raw `DeflateDecoder` reaches the tar header without unpacking the archive or keeping a cache. | ✔ | adopted (edu-docs) |
| own HTML reader (`edu-docs/src/source/html.rs`) | Docset pages (Doxygen, Sphinx, cppreference, rustdoc…) → `Doc` (P5.3b) | Lenient arena tree with parent links and entity decoding, ~1000 lines. `tl` was tried: no parent links, no entity decoding. `scraper`/`html5ever` rejected: `cssparser` is MPL-2.0, not on the allowlist. | ✔ | adopted (edu-docs) |
| `craft-markdown`, `craft-wordmodel`, `craft-docx` (craft-libs, workspace rev) | Word export of the book (F15, D-093) | The craft-libs Markdown → Word model → `.docx` path, so Edu writes no OOXML. MIT OR Apache-2.0. They bring `craft-flow`, `craft-html`, `craft-math`, `craft-offcrypto` (craft-libs) and the RustCrypto crates `aes`, `cipher`, `sha1`, `sha2`, `hmac`, `digest` and helpers (MIT OR Apache-2.0) used by `.docx` encryption, which Edu does not call. Desktop only in `edu-export`'s manifest. | — (desktop only here) | adopted (edu-export) |
| own math crate `edu-math` | Formula notations and layout (UX26, D-074, D-077) | Typst-math parser, LaTeX → Typst converter, TeX-like layout to `kurbo` paths behind the `MathEngine` trait; glyphs from `deckcraft-fonts` (craft-fonts), symbols those lack drawn as strokes. No new dependency. | ✔ | adopted (edu-math, edu-docs) |

Also used by `edu-core` from the workspace: `deckcraft-model`, `deckcraft-fonts` (shaping, glyph outlines), `deckcraft-render` (`rasterize_svg`), `image` (PNG), `kurbo` (paths). Tools: `cargo-nextest` (installed 2026-12-20; `cargo xtask ci` uses it to run tests in parallel).

Rejected / avoided: webview-based renderers (KaTeX, Mermaid.js), which break C2 · `tree-sitter`
for now (C code, awkward on WASM; reconsider for smart navigation).

## Rust primer for this project (read once)

Learning resources: *The Rust Programming Language* (the "Book"), *Rust by Example*, `rustlings`
exercises, and `cargo doc --open` for this workspace's own API docs.

| Concept | Where you will meet it here |
|---------|-----------------------------|
| Ownership and borrowing (`&T`, `&mut T`) | Passing slides/payloads to renderers without copying |
| `Result<T, E>` + `?` | All I/O (files, processes, zip). No `unwrap()` outside tests. |
| `enum` + `match` | `ShapeKind`, payload kinds, resolution states |
| Traits and `Box<dyn Trait>` | `ExtensionKind` registry: each Edu crate registers an implementation |
| `serde` derives | `#[derive(Serialize, Deserialize)]` on payload structs |
| `cfg` attributes | `#[cfg(not(target_arch = "wasm32"))]` to gate desktop-only code |
| Threads and channels (`std::sync::mpsc`) / `Arc<Mutex<_>>` | Running processes without freezing the UI |
| Workspaces and features | `Cargo.toml` at the root, one crate per folder, optional features |
| Immediate-mode GUI (egui) | The UI is rebuilt every frame from state; state changes go through commands |

## Module documentation template (mandatory for every `edu-*` crate and major module)

```rust
//! # <crate/module name> — <one-line purpose>
//!
//! ## What it does
//! ## Libraries used and why
//! - `syntect`: … (alternative considered: … , rejected because …)
//! ## Rust concepts used here
//! - e.g. "trait objects: the registry stores `Box<dyn ExtensionKind>` so crates can plug in kinds".
//! ## Upstream touch points
//! - Seams used (S1, S5 …) and which upstream APIs we depend on: what breaks if they change.
```
