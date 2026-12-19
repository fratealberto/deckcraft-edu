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
| S1 | `crates/model/…` | `ShapeKind::Extension(ExtensionShape)` | planned (Phase 1) | yes |
| S2 | `crates/render/…` | Draw the extension fallback (SVG) | planned (Phase 1) | yes |
| S3 | `crates/format/…` | Persist extension shapes and their media in `.deckcraft` | planned (Phase 1) | yes |
| S4 | `crates/pptx/…` | Write/read picture + `svgBlip` + shape tags for extension shapes | planned (Phase 1) | yes |
| S5 | `crates/ui-egui/…`, `crates/engine/…` | Registry hook: overlays, property panels, commands from external crates | planned (Phase 1) | yes |
| S6 | `Cargo.toml`, `xtask/src/layers.rs`, `apps/*` | Add `edu-*` crates to the workspace, layers and apps | planned (Phase 1) | no |
