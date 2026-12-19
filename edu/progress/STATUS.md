# STATUS — resume pointer

**Updated:** 2026-12-19 (3rd session) · **Phase:** 0 — Setup · **Branch:** `edu/main`

## State
Bootstrap done (P0.1–P0.3). Upstream study done (P0.4–P0.5): the *Upstream map* in
`edu/docs/ARCHITECTURE.md` §1 lists every touch point with file:line (upstream 68caaba7,
craft-libs c7f3ca3). The study opened **O5** (`VISION.md`): it questions D-002.

## In progress
_Nothing._ Waiting for the author's decision on O5.

## Next action
1. **Author:** decide O5. (A) new `ShapeKind::Extension` variant (D-002), or (B) an ordinary
   `Picture` carrying `EDU_KIND`/`EDU_VERSION`/`EDU_PAYLOAD` shape tags (proposal). Facts for the
   choice: ARCHITECTURE.md §1 "Upstream map" and the note below it.
2. **AI, after the decision:** record it in DECISIONS.md (D-022; mark D-002 superseded if B), update
   ARCHITECTURE.md §2/§6 and FORMATS.md, then P0.6: rewrite SEAMS.md S1–S6 with exact files. With B
   the expected seams are: SVG branch in `render/src/images.rs` `decode_at` (via craft-svg), `svg`
   field on model `PictureFill` + mapping in `pptx/src/convert.rs:181-204` (svgBlip), command
   registration hook in `engine/src/cmd.rs:161`, pane/overlay hooks in `ui-egui/src/panels.rs:83,156`
   and `canvas.rs:96-110`, workspace + `xtask/src/layers.rs` rows.
3. Then P0.7 (Windows build from WSL) and P0.8 (WSL interop for runners).
4. Pending: `/edu-sync` was never run (`UPSTREAM_SYNC` = never).

## Pending decisions / blockers
- **O5 carrier (blocks P0.6 and Phase 1).** O1 product name (not blocking). O2 depends on O5. O4 in P0.7, O3 in Phase 3.
