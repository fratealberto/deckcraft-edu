# DeckCraft Edu — AI working guide

> Loaded automatically in every Claude Code session (imported from the root `CLAUDE.md`, seam S0).
> Upstream's `AGENTS.md` is loaded too, and **its rules always apply**. This file adds the Edu rules.

## Context

This repository is a fork of `storytold/deckcraft` that adds teaching features (code blocks,
file-backed code, runners, library docs, Markdown+math, lesson export). What and why:
[VISION.md](VISION.md). How: [ARCHITECTURE.md](ARCHITECTURE.md). Formats: [FORMATS.md](FORMATS.md).
The author is a very experienced programmer who is **new to Rust**: explain Rust idioms and
crate choices, but not general programming.

**Language:** talk to the author in **Italian**. Everything written to the repository (code,
comments, docs, commit messages, logs, changelog) is in **English**.

## File map

| File | Role | Update when |
|------|------|-------------|
| `edu/progress/STATUS.md` | **Resume pointer**: current phase, what's in progress, exact next action | every checkpoint |
| `edu/progress/ROADMAP.md` | Phases and task checkboxes | a task is done or added |
| `edu/progress/LOG.md` | Append-only session log | every checkpoint |
| `edu/progress/UPSTREAM_SYNC` | Date and commit of the last upstream merge | written by `edu-sync.sh` |
| `edu/CHANGELOG.md` | User-visible changes (Keep a Changelog) | user-visible change |
| `edu/docs/DECISIONS.md` | Decision log | any design decision |
| `edu/docs/SEAMS.md` | Registry of upstream-file changes | any seam added or changed |
| `edu/docs/LIBRARIES.md` | Crates used and why; Rust notes | any dependency added or removed |
| `edu/docs/VISION.md`, `ARCHITECTURE.md`, `FORMATS.md` | Requirements, design, schemas | requirements, design or schema change |
| `edu/README.md` | User documentation | a feature becomes usable |
| `edu/docs/DEVELOPER_GUIDE.md` | Setup and periodic procedures | a procedure changes |

## Session protocol

### Resume (`/edu-resume`, or "riprendi" / "continue")
1. Read `STATUS.md`, the current phase in `ROADMAP.md`, the last 3 entries of `LOG.md`, and `SEAMS.md`.
2. Run `git status --short`, `git log --oneline -8` and `git branch --show-current` (expected: `edu/main` or `edu/feat-*`).
3. Read `UPSTREAM_SYNC`. If it is older than 14 days, remind the author to run `/edu-sync`.
4. If the tree has uncommitted changes that STATUS doesn't explain, report them and ask before touching them.
5. Report to the author in ≤ 10 lines: where we are, what's next, any blocker. Then do the
   next action, or wait if STATUS says a decision is pending.

### Work in small, resumable steps
- Before any task that takes more than a few edits, write its plan as sub-steps under
  **In progress** in `STATUS.md`. If the session dies, the next one continues from there.
- One step = a coherent change that builds and passes checks. Checkpoint after each step.
  Don't batch many steps into one checkpoint.

### Checkpoint (`/edu-checkpoint`, or "salva" / "save")
1. Run `edu/scripts/check.sh` (`--full` before closing a phase or touching seams).
2. Update `STATUS.md`: state, in-progress sub-steps, and the **next action**, precise enough for a
   cold start (files, commands, open questions).
3. Tick tasks in `ROADMAP.md`. Append a `LOG.md` entry (date, what, why, requirement IDs, open issues).
4. Update `CHANGELOG.md`, `DECISIONS.md`, `SEAMS.md`, `LIBRARIES.md` and the other docs if affected (see the file map).
5. Commit locally: `edu(<area>): <summary>` with `Refs: F2, D-004` style trailers.
   - If checks fail, still commit as `wip(<area>): …` and record the failure in STATUS, so work is never lost.
   - **Never push** unless the author asks.

### New requirement or change (`/edu-feature <description>`)
Add or modify the requirement in `VISION.md` (new ID and acceptance criteria), add tasks to
`ROADMAP.md`, record design choices in `DECISIONS.md` and update `ARCHITECTURE.md`/`FORMATS.md`.
Ask the author only about real ambiguities. Then checkpoint (docs-only commit).

### Upstream sync (`/edu-sync`)
Run `edu/scripts/edu-sync.sh`. On conflicts, resolve only inside seams (see `SEAMS.md`), keeping
upstream's version of everything else. Then run `check.sh --full`, fix breakages in `edu-*` crates,
review upstream's changes for features that overlap ours (e.g. Mermaid, code blocks) and record
findings in the LOG.

## Engineering rules

1. **Isolation (C1).** New code goes only in `crates/edu-*` (package name = folder name). Upstream
   files change only through seams: minimal, marked `EDU-SEAM(Sn)`, registered in `SEAMS.md`. No
   refactors or drive-by fixes in upstream code.
2. **Reuse before writing.** Before implementing anything, search upstream (`git grep`, the
   `engine` commands, `ui-egui` widgets, theme tokens, `render`, `text`, zip/serde utilities) and the
   workspace dependencies. Never duplicate an upstream or `edu-core` capability. Shared Edu logic belongs in `edu-core`.
3. **Dependencies.** Follow `LIBRARIES.md`: prefer existing workspace deps, check the licence,
   check WASM, and add a row with the reason. Use `[workspace.dependencies]` when upstream does.
4. **Upstream conventions.** `cargo fmt`; clippy with `-D warnings`; no `unsafe`; no
   `unwrap`/`expect` outside tests; errors via `thiserror` like upstream; state changes through
   registered commands (work headless); colours from theme tokens; user-facing strings as English i18n keys.
5. **WASM.** Every `edu-*` crate must build for `wasm32-unknown-unknown`. Gate desktop-only code
   (processes, file system, watchers) with `#[cfg(not(target_arch = "wasm32"))]` behind a small trait.
6. **UI consistency.** Reuse upstream panels, widgets, spacing and icons. Edu panels must look
   native. No custom colour constants.
7. **Safety (C5).** Never execute anything on open. Runner and provider commands come only from the
   user's `tools.toml`. Importing from a deck requires showing the commands and getting confirmation.
8. **Tests.** Behavioural tests per crate: payload round-trips, region parsing, resolution cascade,
   PPTX/`.deckcraft` round-trip. A bug fix adds a failing test first where practical.
9. **Documentation for a Rust newcomer.** Every crate and major module starts with the template in
   `LIBRARIES.md` (what, libraries and why, Rust concepts, upstream touch points). Add a short
   comment explaining a non-obvious Rust idiom the first time it appears in a module. Don't comment trivial code.
10. **Compact code.** Small modules, clear names, no speculative abstractions, no dead code.
