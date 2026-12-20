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
| S1 | `crates/model/src/style.rs:168-184` (`PictureFill`), `crates/engine/src/media_refs.rs:29-34` (`picture()` walker) | Add `svg: Option<MediaId>` (`#[serde(default, skip_serializing_if = "Option::is_none")]`) and report it to the media walker so it is kept, remapped and not pruned | planned (Phase 1) | yes: fixes lost SVG pictures |
| S2 | `crates/render/src/images.rs:124-137` (`decode_at`), `crates/render/src/paint.rs:190-213` (`picture`), `crates/render/Cargo.toml` | Rasterise SVG at the target size through craft-svg (`tree`, `draw`), like `metafile.rs` does for EMF/WMF; `paint::picture` prefers `svg` over `media` when it decodes | planned (Phase 1) | yes: SVG insertion parity |
| S3 | `crates/pptx/src/convert.rs:181-204` (`picture_fill_to` / `picture_fill_from`) | Map model `svg` ↔ `craft_drawingml` `PictureFill.svg` (`asvg:svgBlip`, already read and written by craft-drawingml) | planned (Phase 1) | yes: keeps svgBlip on round trip |
| S4 | `crates/engine/src/cmd.rs:161-195` (`command_specs`) | Registration hook: `pub fn register_specs(f: fn() -> Vec<CommandSpec>)` stored in a static list that `get_or_init` reads after the built-in modules; must run before the first `command_specs()` call | planned (Phase 1) | yes: external command providers |
| S5 | `crates/ui-egui/src/panels.rs:83-94, 156-167` (pane title/body), `crates/ui-egui/src/canvas.rs:96-110` (overlay sequence) | Registry of external panes (`Pane::Task` id → title, body fn) and canvas overlays (fn called after `handles::show`). Slideshow overlays: to be located in Phase 1 (P1.8) | planned (Phase 1) | yes |
| S6 | `Cargo.toml` (`[workspace.dependencies]`), `xtask/src/layers.rs:35-66` (`TABLE`, `INTRA_LAYER_ORDER`), `apps/deckcraft/src/main.rs:310`, `apps/deckcraft-cli/src/main.rs:53`, `apps/deckcraft-web/src/web.rs` (`start`), their `Cargo.toml` | Add `edu-*` crates to the workspace dependencies and layers; call `edu_ui::register()` (or `edu_core` for CLI) at the top of each `main` | partly applied: `layers.rs` row for `edu-core` (P1.1). Members come from the `crates/*` glob; a `[workspace.dependencies]` row is added only when a crate is depended on (cargo warns about unused ones) | no |
| S7 | `crates/model/src/lib.rs:296-337, 484-500` (`ShapeKind`, `kind_name`) | `ShapeKind::Extension` variant (D-024) | planned (Phase 4b) | yes |
| S8 | `crates/engine/src/media_refs.rs:145-176`, `crates/engine/src/tools/hit.rs:283-291`, `crates/render/src/renderer.rs:779-830` | Report Extension media; hit-test and draw its fallback | planned (Phase 4b) | yes |
| S9 | `crates/pptx/src/convert.rs:1807-1836` (`shape_kind_to`) and reader side | Write Extension as a tagged picture (+ kept parts); read it back to Extension when the payload needs it | planned (Phase 4b) | yes |

No seam in `crates/format`: unknown fields are ignored by upstream readers and `svg` is an ordinary
serde field (D-022). Line numbers refer to upstream 68caaba7; re-check them after each sync.
