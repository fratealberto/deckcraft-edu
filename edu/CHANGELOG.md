# Changelog — DeckCraft Edu

All notable user-visible changes of the Edu extension. Upstream DeckCraft changes are not listed here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Requirement IDs refer to `docs/VISION.md`.

## [Unreleased]
### Added
- Architecture diagrams (Mermaid) in `edu/docs/ARCHITECTURE.md` §3b: layers, types, the
  `edu.insertCode` flow and where an Edu element goes.
- Code blocks (F1, headless for now): command `edu.insertCode {text, language?, font?, size?, theme?, rect?}`
  puts syntax-coloured code on the current slide as a vector picture with a PNG fallback; the code
  travels in the picture's tags. Works from `deckcraft-cli run --cmd` and MCP `run_command`.
  Languages: Python, C, C++, Rust, JavaScript, TypeScript, Java, Go, Bash, PowerShell, MATLAB, JSON, YAML, TOML, INI, CSS, SCSS, HTML, XML, SVG, Markdown and AsciiDoc (code inside HTML, Markdown fences and AsciiDoc
  listings is coloured in its own language); themes `light`, `dark`.
- Project kit: requirements, architecture, formats, developer guide, AI guide, progress tracking,
  setup/sync/check scripts, Claude Code skills, manual CI workflow.
