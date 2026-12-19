# STATUS — resume pointer

**Updated:** 2026-12-19 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Phase 0: P0.1–P0.6 done. Upstream synced (68caaba7, no new commits). O5 decided as **D-022**: an Edu
element is a `Picture` with `EDU_KIND`/`EDU_VERSION`/`EDU_PAYLOAD` shape tags (D-002 superseded).
SEAMS.md S1–S6 rewritten with exact files/lines; Phase 1 tasks in ROADMAP.md adjusted.

## In progress
_Nothing._

## Next action
P0.7: verify the Windows build from WSL.
1. Read `edu/scripts/build-windows.sh` and DEVELOPER_GUIDE §G; run it (gnu target
   `x86_64-pc-windows-gnu`; needs `rustup target add` and mingw-w64, ask the author before `apt`).
2. If it fails, try `cargo xwin` (MSVC). Record the outcome as D-023 and close O4 in VISION.md.
3. Then P0.8 (WSL interop for runners: Windows `python.exe` from WSL, `-u` streaming, Stop of the
   process tree, cwd on the Linux file system, conda env DLL paths) — needs the author's Windows
   Python/conda install; ask for the paths.
After P0.8: `check.sh --full`, close Phase 0, start P1.1.

## Pending decisions / blockers
- O1 product name (not blocking). O4 in P0.7, O3 in Phase 3. O2 and O5 closed by D-022.
- `../craft-fonts` is missing: builds embed no craft-fonts (warning from `crates/fonts/build.rs`). Author: clone storytold/craft-fonts beside the repo if renders should match upstream.
