# DeckCraft Edu — Seams (changes to upstream files)

> A **seam** is the *only* allowed kind of change to a file that comes from upstream.
> Rules:
> 1. Keep it as small as possible: a hook, a variant, a registration call. Logic goes in `edu-*` crates.
> 2. Mark it in code: `// EDU-SEAM(Sn): <why>`. Use `<!-- EDU-SEAM(Sn) -->` in Markdown and `# EDU-SEAM(Sn)` in TOML.
> 3. Register it in the table below. `git grep -n "EDU-SEAM"` must match this table.
> 4. Never reformat, refactor or "fix" upstream code beside a seam. Propose fixes upstream instead.
> 5. After every upstream sync, check the seams whose files changed (`edu-sync.sh` lists them).

| ID | File(s) | Purpose | Status | Upstreamable |
|----|---------|---------|--------|--------------|
| S0 | `CLAUDE.md` | Append `@edu/docs/AI_GUIDE.md` so every AI session loads the Edu guide | applied by bootstrap | no (fork only) |
| S1 | `crates/model/src/style.rs` (`PictureFill.svg`), `crates/engine/src/media_refs.rs` (`picture()` walker), `crates/engine/src/cmd/shape/picture.rs` (`picture_change`), `crates/engine/src/cmd/background.rs` (remove background); tests in `crates/format/src/tests.rs`, `crates/engine/src/media_refs.rs`, `crates/engine/src/tests.rs`; `svg: None` in the exhaustive literal of `crates/pptx/tests/it/roundtrip.rs` | `svg: Option<MediaId>` (omitted from JSON when unset), reported to the media walker, cleared by the commands that replace the picture with a different image (D-028) | applied (P1.2) | yes: fixes lost SVG pictures |
| S2 | `Cargo.toml` (`craft-svg` workspace dependency, feature `draw`), `crates/render/Cargo.toml`, `crates/render/src/lib.rs` (`mod svg`), new `crates/render/src/svg.rs`, `crates/render/src/images.rs` (`decode_at`), `crates/render/src/paint.rs` (`picture`), `crates/render/src/lib.rs` (`pub use svg::rasterize as rasterize_svg`, used by edu-core fallbacks); tests in `crates/render/src/tests.rs` | SVG pictures rasterised at the size needed through craft-svg (bounded parse, resvg), like `metafile.rs`; `paint::picture` draws `fill.svg` when set, decodable and no artistic effect is shown, else `fill.media` (D-028, D-029) | applied (P1.3) | yes: SVG insertion parity |
| S3 | `crates/pptx/src/convert.rs:181-204` (`picture_fill_to` / `picture_fill_from`); test `crates/pptx/tests/it/svg_blip.rs` (registered in `tests/it/main.rs`) | Map model `svg` ↔ `craft_drawingml` `PictureFill.svg` (`asvg:svgBlip`, already read and written by craft-drawingml) | applied (P1.2 mapping, P1.4 test); manual check in PowerPoint/LibreOffice in P1.7 | yes: keeps svgBlip on round trip |
| S4 | `crates/engine/src/cmd.rs` (`SpecProvider`, `register_specs`, `with_extra`, end of `command_specs`, 2 tests), `crates/engine/src/lib.rs` (re-export) | Registration hook: providers stored in a static `Mutex` list appended after the built-in modules when the `OnceLock` registry is built; a registration after that returns `Err` instead of being lost | applied (P1.6a) | yes: external command providers |
| S5 | `crates/ui-egui/src/panels.rs:83-94, 156-167` (pane title/body), `crates/ui-egui/src/canvas.rs:96-110` (overlay sequence) | Registry of external panes (`Pane::Task` id → title, body fn) and canvas overlays (fn called after `handles::show`). Slideshow overlays: to be located in Phase 1 (P1.8) | planned (Phase 1) | yes |
| S6 | `Cargo.toml` (`[workspace.dependencies]` row `edu-code`), `xtask/src/layers.rs` (`TABLE` rows `edu-core` L4, `edu-code` L6), `apps/deckcraft/src/main.rs` (`main`), `apps/deckcraft-cli/src/main.rs` (`main`), `apps/deckcraft-web/src/web.rs` (`start`), the three apps' `Cargo.toml` | Edu crates in the layers and workspace dependencies; `edu_code::register()` first thing in each entry point (an error is logged, never fatal). With a second kind crate, one `edu_*::register()` aggregator replaces the call | applied (P1.1, P1.6d) | no |
| S7 | `crates/model/src/lib.rs:296-337, 484-500` (`ShapeKind`, `kind_name`) | `ShapeKind::Extension` variant (D-024) | planned (Phase 4b) | yes |
| S8 | `crates/engine/src/media_refs.rs:145-176`, `crates/engine/src/tools/hit.rs:283-291`, `crates/render/src/renderer.rs:779-830` | Report Extension media; hit-test and draw its fallback | planned (Phase 4b) | yes |
| S9 | `crates/pptx/src/convert.rs:1807-1836` (`shape_kind_to`) and reader side | Write Extension as a tagged picture (+ kept parts); read it back to Extension when the payload needs it | planned (Phase 4b) | yes |

No seam in `crates/format`: unknown fields are ignored by upstream readers and `svg` is an ordinary
serde field (D-022). Line numbers refer to upstream 68caaba7; re-check them after each sync.
