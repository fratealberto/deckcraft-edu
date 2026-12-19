# STATUS — resume pointer

**Updated:** 2026-12-19 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Phase 0: P0.1–P0.7 done (Windows build verified, D-023). Upstream synced (68caaba7, no new commits). O5 decided as **D-022**: an Edu
element is a `Picture` with `EDU_KIND`/`EDU_VERSION`/`EDU_PAYLOAD` shape tags; D-024 adds
`ShapeKind::Extension` later (Phase 4b) as a complementary carrier. Fonts deferred (D-025, Phase 4c).
SEAMS.md S1–S6 rewritten with exact files/lines; Phase 1 tasks in ROADMAP.md adjusted.

## In progress
_Nothing._

## Next action
P0.8: verify WSL interop for runners (F4b, D-013). Needs the author's Windows Python/conda install:
ask for the path of `python.exe` (and the conda env name), and whether a webcam is attached.
1. From WSL, start the Windows `python.exe -u` on a small script that prints a line per second:
   check stdout streams line by line.
2. Stop: kill the started process; check the Windows process tree is gone (`tasklist.exe`), else
   `taskkill.exe /T /F /PID`.
3. cwd on the Linux file system (`\\wsl.localhost\…` via `wslpath -w`): check relative paths work.
4. conda env: check DLL loading (e.g. `import cv2, numpy`) when started directly vs through `conda run`.
5. Webcam demo (OpenCV window) if available.
Record results in DECISIONS (D-026) and ARCHITECTURE §4 "Cross-OS execution". Then `check.sh --full`,
close Phase 0, start P1.1.

## Pending decisions / blockers
- O1 product name (not blocking). O3 in Phase 3. O2, O5 closed by D-022; O4 by D-023.
- `../craft-fonts` is missing: builds use system fonts. Deferred by D-025 to Phase 4c (after Phases 1, 2, 4).
