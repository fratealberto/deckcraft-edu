# LOG — session journal (append-only, newest at the bottom)

Entry format:
```
## YYYY-MM-DD — <short title>
- Done: …            (requirement/decision IDs)
- Why: …
- Open: …
- Next: …
```

## 2026-12-19 — Design discussion and project kit
- Done: analysed upstream (pure Rust, egui, vello_cpu, closed `ShapeKind`, `Opaque`/`raw_ext`
  round-trip, command registry, WASM build, rules that forbid JS and webviews). Agreed on requirements
  F1–F10 and constraints C1–C6. Recorded decisions D-001…D-012. Wrote the project kit: docs, progress
  files, scripts (bootstrap, sync, check), Claude Code skills, and a manual-only CI workflow.
- Why: allow work to proceed in short sessions and to absorb upstream updates with minimal merge effort.
- Open: O1 product name; O2 PPTX payload location / `svgBlip` support; O3 math renderer.
- Next: author runs DEVELOPER_GUIDE §A, then `/edu-resume` in the WSL clone (Phase 0).

## 2026-12-19 — Legacy toolchain review and scope refinements
- Done: reviewed the legacy Asciidoctor/reveal.js toolchain (`tools/`: Ruby macros pycode, cvhelp,
  pyhelp, pydoc, runcode, pyexe, wstyle, clsstyle, smartdiv/span, arrow, fignums; Python cvhelp.py,
  pyhelp.py, getFunctionLines.py, flaskServer.py, adoc2rjs.py, topdf.py; manage.sh). Added F4b, F5b,
  F5c, F7b, F11 and extended F2, F6, F8, F10. Decisions D-013…D-021. Replaced the Claude Code
  terminal setup with VS Code Remote-WSL + extension. Added DEVELOPER_GUIDE §G and `build-windows.sh`.
- Why: keep what worked in the legacy workflow (symbol extraction, Windows interpreters for the
  webcam, demo launch with Stop, doc excerpts, Kroki, reusable styles, figure numbering) and fix its
  weak points (0.0.0.0 server running arbitrary code, shell-string commands, post-export path rewriting,
  browser-based PDF).
- Open: O1–O4. Legacy AsciiDoc import and bilingual decks postponed (D-020).
- Next: unchanged. Author runs DEVELOPER_GUIDE §A, then `/edu-resume` in the WSL clone.
