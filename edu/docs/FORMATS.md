# DeckCraft Edu — Data formats

> Every format here is **versioned**. Changing a schema means bumping its version, adding a
> migration in the owning crate and recording it in [DECISIONS.md](DECISIONS.md).

## 1. Extension payload envelope (stored in the `EDU_PAYLOAD` shape tag, D-022)

```jsonc
{ "kind": "edu.code", "version": 1, "data": { /* kind-specific, see below */ } }
```
The same `kind` and `version` are also stored in the `EDU_KIND` and `EDU_VERSION` tags, so an element
can be recognised without parsing the payload. On mismatch the payload wins and the tags are rewritten.

### `edu.code` v1
```jsonc
{
  "language": "python",                 // language name or file extension, any case (D-031); other = plain text
  "text": "…",                          // inline code; for file-backed code, the snapshot
  "source": {                           // optional: present only for file-backed code
    "path": "examples/filters.py",      // relative to the deck file, always forward slashes
    "select": { "region": "gauss" },    // or { "symbol": "main" } or { "lines": [12, 40] } or {} for the whole file
    "hash": "sha256:…"                  // hash of the selected text when the snapshot was taken
  },
  "runner": "python",                   // optional: tools.toml runner; empty = by the language
  "env": "tf215",                       // optional: tools.toml environment; empty = the runner's default
                                        // (a run's own choice, then these, then the console's, UX2)
  "style": { "preset": "code-small",    // optional: named preset defined at deck level (F8)
             "font": "…", "size_pt": 14, "theme": "…", "line_numbers": true,
             "wrap": false, "scroll_x": true, "scroll_y": true },
  "view": { "width_pt": 480, "height_pt": 200,   // optional: the window on the code (D-033);
            "first_line": 12 },                  // absent = natural size; first_line 1-based, default 1
  "highlight": [[3, 5], [9, 9]],        // optional: 1-based inclusive line ranges drawn on a band
  "interactive": true,                  // optional (P2.6d): in the slide show, one highlight range per advance
  "timeout_s": 0,                       // optional (UX25): absent = a run lives until the show ends; 0 = until the
                                        // show leaves the block's slide; N = at most N s (replaces the runner's limit)
  "steps": [ … ]                        // reserved for walkthrough steps (F1b, O7); not read yet
}
```
File-backed code (P2.2–P2.3): `source.path` is stored relative to the deck's folder with `/`
(absolute only while the deck has never been saved); `source.hash` is `sha256:<hex>` of the
selected text when `text` was last read from the file. `hash ≠ sha256(text)` means the code was
edited on the slide; the file's selected text hashing differently means the file changed (drift).
Write-back (`edu.writeSource`) is refused on drift, and afterwards stores the new hash.
Resolution: the stored path, then a file with the same name under the deck's folder (four levels,
hidden and build folders skipped) that still has the selection (relink), else the snapshot.

Implemented in v1 (P1.6, P1.6b): `language`, `text`, `style.font` (default Courier New),
`style.size_pt` (default 14, 4–200), `style.theme` (`light` default, `dark`, `deck`: the deck theme's
light 1 background, dark 1 text and accents, each raised to 4.5:1 contrast — P2.6c), `style.line_numbers`
(default false), `view` and `highlight`; `style.wrap` (P2.6, default false: long lines are cut at
the window's edge; true: they continue on the next rows, which have no number and share the line's
band; `first_line` and `highlight` still count file lines). `scroll_x`/`scroll_y` are reserved for
the slide-show overlay (F1b/F12) and not read yet. The fallback pictures are always drawn at `view`'s size,
which equals the shape's size, so they are never stretched; text outside the window is cut. Every other key is kept unchanged on
rewrite (`#[serde(flatten)]`), so later fields never get lost by an older build.

`style` fields are optional. Resolution order: element field → preset → defaults (P2.6). The same
`style` shape is reused by every kind. Presets live in the deck-level Edu settings, stored as JSON
in the presentation tag `EDU_SETTINGS` (PowerPoint `p:custDataLst`, kept by DeckCraft and
PowerPoint; checked through a PPTX round trip):
`{ "presets": { "code-small": { "size_pt": 11, "line_numbers": false } }, "env": "devel" }`.
Unknown keys are kept. An element naming a preset the deck doesn't have is refused when drawn.

`tools` (D-056): a copy of the `tools.toml` entries the deck's consoles and launch buttons use,
`{ "envs": { "<name>": {…} }, "runners": { "<name>": {…} } }`, each entry as in `tools.toml`
(§3). Written by `edu.embedTools` (entries the user lacks are kept) and `edu.embedToolsFrom`.
Runs use the copy's entries the user lacks only once the user enabled them (D-070);
`edu.importTools` copies chosen entries into the user's file after confirmation.

`trust.json` (D-070), beside the user's `tools.toml`: presentations whose tools the user enabled,
`{ "remember": true, "decks": ["sha256:<hex>", …] }`. Each hash is SHA-256 of the deck's `tools`
copy as compact JSON with sorted keys and empty sections left out, so the same entries in any
deck are trusted and a changed copy asks again. `remember: false` keeps enabling for the session
only (and empties `decks`). No file path is stored.

`symbol` selection (Python, v1): `def`/`class` with that name at any nesting level, including
decorators and docstring, up to the next line with smaller or equal indentation. Blank and comment
lines inside are kept, trailing blank lines are dropped. Dotted names select methods: `Class.method`.

### `edu.markdown` v1
```jsonc
{
  "text": "# Title\n\nCommonMark with GitHub tables, ~~strike~~ and - [x] task lists",
  "style": {                 // every field optional (F8): element → preset → deck theme
    "preset": "notes",       // deck-level preset (shared with code blocks' presets map)
    "font": "Inter",         // text and headings; default: the theme's body/heading fonts
    "size_pt": 20,           // body size; headings 1.8× … 1.0×, code 0.85×
    "theme": "deck",         // highlighter theme of fenced code
    "math": "asciimath"      // notation of $…$ and stem:[…]: typst | latex | asciimath (D-078)
  },
  "view": { "width_pt": 430, "height_pt": 380,   // the window: text column width, picture height
            "scroll_pt": 120 }                    // optional (UX24): points scrolled; absent = 0
}
```
Text reflows at the window's width and is cut at its height (never stretched). Formulas
(`$…$` inline, `$$…$$` on their own line) are kept in `text` as written — Typst math, or LaTeX
(tried when Typst refuses a formula with a `\`) — and typeset by `edu-math` when drawn; a formula
the engine refuses is drawn as its source, marked, and reported in the command's `unset`
(D-074, D-077). A formula may name its notation (D-078): `asciimath:[…]`, `latexmath:[…]`,
`typstmath:[…]`, `stem:[…]` inline, and fenced ` ```asciimath `, ` ```latexmath `, ` ```typstmath `,
` ```math ` (LaTeX) or ` ```stem ` blocks on their own line; they stay in `text` as written.
Without a name, `style.math` decides; unset, `$…$` is Typst (then LaTeX) and `stem:` AsciiMath.
Images show their alt text. Unknown keys are kept.

Inline formats (UX20, D-069), in `edu.markdown` and `edu.docs` text: besides Markdown's own
marks, `<u>…</u>` (underline), `<mark>…</mark>` (highlight) and `<span style="color: C;
font-family: F">…</span>`, where C is a theme slot (`text1`, `background1`, `text2`,
`background2`, `accent1`–`accent6`, `hyperlink`, `followed`) or `#rrggbb`/`#rgb`. Other inline
HTML is shown as code.

### `edu.docs` v1
```jsonc
{ "text": "## Signature\n\n…",                // the imported page, edited freely (Markdown, as edu.markdown)
  "origin": {                                  // where it came from, for Reimport (D-061)
    "source": "python",                        // python | docset | command | bundle (later)
    "tool": "devel",                           // tools.toml env / provider name, or the docset name
    "symbol": "cv2.GaussianBlur",
    "version": "4.10.0",                       // library version when the source tells it
    "sections": ["signature", "brief", "parameters"],   // omitted = whole page
    "imported": "2026-12-21T10:00:00Z" },
  "highlight": ["ksize", "sigmaX"],            // words marked wherever they appear (optional)
  "style": { … },                              // as edu.markdown
  "view": { "width_pt": 430, "height_pt": 380, "scroll_pt": 0 } }
```
The element never re-reads its source by itself. Markup added by the simplified WYSIWYG (also in
`edu.markdown`): `==text==` highlight, `[text]{color=accent2}` / `{font="Fira Code"}` /
`{underline}` spans (colours by theme slot name or `#rrggbb`). Images in imported pages are
placeholders (`[figure: name]`) until Phase 4b. Formulas: Typst `$…$` where the converter knows
every command, otherwise LaTeX kept as text (`` `$…$` ``, ```` ```latex ````), see §4.
`view.scroll_pt` (also in `edu.markdown`): the top of the window in the laid-out text (P5.5, not
yet written). `highlight` is also accepted by `edu.markdown`. The text has the same 64 KiB limit as
`edu.markdown`; the importer keeps the first whole sections that fit and ends with a note naming
those left out (D-063).

### `edu.console` v1
```jsonc
{ "source": 260,                 // shape id of the edu.code block it runs
  "runner": "python",            // tools.toml runner (empty: chosen by the block's language)
  "env": "wsl_med",              // optional tools.toml environment
  "output": [ { "s": "info", "t": "$ python3 -u …/snippet.py" },
              { "s": "out",  "t": "hello" },       // s: out | err | in (typed) | info
              { "s": "err",  "t": "Traceback …" } ],
  "status": "exit 1 · 0.4 s · error at line 6 of the code",
  "error_line": 6, "code_hash": "sha256:…",       // the failing line, marked while the code is the same
  "size_pt": 12, "font": "Courier New",            // optional
  "view": [520, 130] }                             // the window, in points
```
The last run's output (at most 300 lines, 64 KiB) is kept, so the slide shows it without running
anything (C5). Opening a deck never runs a console.

### `edu.launch` v1
```jsonc
{ "label": "Webcam demo", "runner": "python-win", "env": "devel",
  "file": "demo/webcam_edges.py", "args": ["--camera", "0"],
  "block": 260,                // instead of `file`: run this code block's code (UX10, optional)
  "single_instance": true,     // a new launch stops the previous one (default true)
  "console": "open",           // "open" (default) | "minimized" | "none" (D-059)
  "size_pt": 18,               // label size (optional)
  "view": [200, 48] }          // the button's size in points (written by the app)
```
- `file`: relative to the deck's folder; `runner`/`env` empty or absent: the runner whose
  `extensions` list the file's, with its `default_env`.
- `block` (optional, instead of `file`): the shape id of a code block of the deck. The button runs
  the block's own file when the block shows all of it unchanged, else a copy of its code, in the
  deck's folder; empty `runner`/`env` take the block's, then its language's runner. A pasted or
  duplicated slide gives the block a new id, so its button must be pointed at it again.
- The working directory is the file's folder; the runner's `timeout_s` does not apply.
- The shape gets the action `PlayMedia` (a click in the show does not advance, D-054).
- `console`: the show's console follows the program: `open` shows it, `minimized` keeps it to
  its title strip until opened, `none` shows nothing. With a console the program's standard input
  is the console's input field (`input()` works; `edu.launchInput` for automation); with `none`
  it reads nothing. Omitted when `open`.
- `style` (an earlier draft) is not implemented; unknown fields are kept.

### `edu.diagram` v1
`{ "renderer": "kroki", "language": "plantuml", "source": "…", "svg": "<svg …>…</svg>" }`

- `renderer`: a `[renderers.<name>]` of the user's `tools.toml` (empty: the only one there).
- `language`: the renderer's language name (`graphviz`, `mermaid`, `plantuml`…; letters, digits, `-`, `_`).
- `source`: at most 64 KiB.
- `svg`: the last render, as text (at most 2 MiB, no `<script>`), with every `<text>` already
  turned into glyph outlines (D-048); the pictures are drawn from it. Opening a deck never renders.

## 2. Region markers (F2)

A region starts and ends on comment lines. Accepted forms (the comment token depends on the language):

| Style | Start | End |
|-------|-------|-----|
| VS Code | `#region name` · `// #region name` | `#endregion` · `// #endregion` |
| Generic | `region: name` | `endregion` |
| Asciidoctor | `tag::name[]` | `end::name[]` |

Marker lines are never shown. Nested regions are allowed, and markers of *other* regions inside a
selected region are hidden too. These are the same rules as Asciidoctor, so existing course
material keeps working.

Implemented (P2.1, `edu-code/src/source.rs`):
- A marker is a whole line: `#region name` / `#endregion` on its own (Python, C#, PowerShell), or
  after a comment opener (`//`, `#`, `--`, `;`, `%`, `'`, `!`, `REM`, `/* … */`, `<!-- … -->`).
  The generic form needs its colon (`# region: name`), so an ordinary comment such as
  `# region of interest` is not a marker. Names are one word (letters, digits, `_`, `-`, `.`).
- `#endregion` / `endregion` close the innermost open region; `end::name[]` closes `name`.
- A tag used several times selects all its occurrences, joined (as Asciidoctor does).
- A missing region is an error that lists the file's regions; an unterminated one is an error.
- Region, symbol and line selections drop the indentation their non-blank lines share (a method
  shows from column 0); the whole file is shown as it is. Line endings are kept.
- Line ranges are 1-based and inclusive; a last line past the end is clamped, a first line past
  the end is an error.

## 3. `tools.toml` v1 (user level: `$XDG_CONFIG_HOME/deckcraft-edu/tools.toml`)

See [../templates/tools.example.toml](../templates/tools.example.toml) and the complete
[../templates/tools.full.example.toml](../templates/tools.full.example.toml) (Windows + WSL envs,
docsets, online and installed renderers).

- `[envs.<name>]`: `label`, `platform` (`"linux"` | `"windows"`), `python` (path to the
  interpreter), `activate` (optional, off by default: `"conda"` adds the env's `Library/bin` etc. to
  `PATH` — not supported yet, refused with a hint, D-052 — or a command prefix such as
  `["mamba", "run", "-n", "X"]`, put before the runner's command), `env_vars{}`. For a Windows
  tool started from WSL the runner passes `env_vars` through `WSLENV` (D-026). `default = true`:
  Python files run on this environment when no runner lists `py` (D-086); without any such runner
  or mark, the first Python environment of the app's own platform is used.
- `[runners.<name>]`: `label`, `platform` (`"linux"` default | `"windows"`), `cmd` (may be
  `"{python}"` = the selected env's interpreter), `args[]`, `env_vars{}`, `cwd`, `extensions[]`,
  `timeout_s`, `stdin` (bool), `default_env`, `repl[]` (arguments that start it interactively
  for the show's console, F5f; a Python runner without them gets `-i -q -u`), `repl_init[]`
  (lines typed in when the interactive console starts), `figures` (bool: pictures the run
  saves go on the slide beside the block, F5g; the run gets `EDU_FIGURES`, and a Python runner
  `MPLBACKEND=module://edu_figures` with that folder on `PYTHONPATH`).
- `[docs] docsets = "…"`: the folder that holds `.docset` folders (Zeal's or Dash's; a Windows
  path is read through `/mnt/<drive>` under WSL). Only read, nothing is run. Set it with
  `edu.docsSetFolder {path}` (checked to hold docsets) or by hand (P5.3b).
- `[docs.providers.<name>]`: `label`, `platform`, `cmd`, `args[]`, `env_vars{}`. Planned in D-061:
  `kind` = `"python"` (introspection with `env`), `"docsets"` (now the single `[docs] docsets`
  folder above) or `"command"` (`cmd`/`args[]` with `{symbol}`, text output).
- `[renderers.<name>]` (diagrams): either `urls = ["http://local-kroki:8000", "https://kroki.io"]`
  (tried in order; `POST {url}/{language}/svg`, `options{}` sent as `Kroki-Diagram-Options-*`
  headers) or `cmd`/`args[]` for a local CLI that reads stdin and writes SVG to stdout;
  `timeout_s` (default 20), `label`.
- A runner whose `cmd` is `{python}` runs on its environment's platform (D-099): one Python
  runner serves Windows and WSL environments.
- `[aliases]` (D-095): logical environments lessons name, each a list of environments, best
  first: `opencv = ["winmambadevel", "wsl_med"]`. Wherever an environment is named (a runner's
  `default_env`, a code block's or launch button's `env`), an alias becomes the first listed
  environment this computer can start (a `platform = "linux"` one through `wsl.exe` from
  Windows, a Windows one from WSL through interop). A name that is neither an environment nor an alias
  runs on the environment marked `default` (Default Python), if any.
- Placeholders: `{file}` (temp or real source file), `{dir}`, `{stem}`, `{deck_dir}`,
  `{module}`, `{outdir}`, `{python}`. `~` is expanded. Path placeholders are translated
  automatically when `platform` differs from the host (WSL ↔ Windows).
- Commands are always an argument list. They never go through a shell unless `cmd` is a shell explicitly.
- The deck embeds a copy of the entries it uses (the same TOML subset, as a media part). Importing it
  always requires confirmation.

## 4. Doc bundle v1 (F6) — produced by external providers

```
bundle/
  manifest.json
  pages/<symbol>.md
  assets/<sha256>.<png|svg>
```

`manifest.json`:
```jsonc
{ "format": "edu-doc-bundle", "version": 1,
  "library": "opencv-python", "library_version": "4.10.0", "generated": "2026-12-19T10:00:00Z",
  "entries": [ { "id": "cv2.GaussianBlur", "kind": "function", "parent": "cv2",
                 "signatures": ["GaussianBlur(src, ksize, sigmaX[, dst[, sigmaY[, borderType]]]) -> dst"],
                 "summary": "Blurs an image using a Gaussian filter.", "page": "pages/cv2.GaussianBlur.md" } ] }
```

Each page uses fixed level-2 headings, so `edu.docs` can show excerpts:
`## Signature` · `## Brief` · `## Description` · `## Parameters` · `## Returns` · `## Raises` ·
`## Notes` · `## Examples` · `## See also`, plus `## Methods` (a class's members) and the
library's own extra sections (`## Attributes`, `## References`, `## Input shape`…). Missing
sections are omitted. Overloads list multiple signatures. Parameters are a list:
`- **name** (*type*) — text`.

Pages that `edu-docs::normalize` writes from a source (D-061) differ from provider bundles in
one point: formulas are **Typst** math (`$…$`, `$$…$$` blocks), since that is the Edu notation;
a formula with a command the converter doesn't know stays LaTeX as text — a code span
`` `$…$` `` or a ```` ```latex ```` block — so it is never misread as Typst. Bundle pages
(below) keep LaTeX and are converted the same way when imported (P5.7).

Page rules. Providers must normalise to these:
- CommonMark + GFM tables. Code in fenced blocks with a language.
- **Math only as `$…$` (inline) and `$$…$$` (display), with LaTeX content.**
  Converters needed: RST `:math:` / `.. math::` (NumPy, PyTorch, JAX), Doxygen `\f$…\f$` / `\f[…\f]`
  (OpenCV), `\\(…\\)` / `\\[…\\]` (TensorFlow/Keras).
- **Images local only**: download remote images, store them in `assets/` by hash, link relatively.
  Plots that can't be generated (`.. plot::`) become a note with the source code.
- Cross references: `[text](edu:cv2.blur)` links to another entry. Unknown targets become plain text.

### OpenCV (Doxygen-derived) normalisation rules
Lessons from the legacy `cvhelp.py`:
- Strip the `. ` prefix that cv2 docstrings put on every line. Lines containing only `.` are paragraph breaks.
- Text before `@brief` is the signature block (one line per overload). `@overload` starts another overload.
- `@brief` → Brief · `@param name text` → a Parameters item · `@return` → Returns · `@note` → Notes ·
  `@sa` → See also (as `edu:` links) · `\par Title` → bold paragraph title · `@code`…`@endcode` →
  fenced block. Detect the language (OpenCV examples are often C++ even in Python docs).
- Math: `\f$…\f$` → `$…$`; `\f[…\f]` (also across several lines) → `$$…$$`.
- **Expand OpenCV's custom LaTeX macros**, because no math engine knows them: `\vecthreethree{9 args}` →
  `\begin{bmatrix}…\end{bmatrix}`, plus the other macros from OpenCV's MathJax config
  (`\vecthree`, `\fork`, `\forkthree`, `\cvarg`, `\matTT`, …). Keep the macro table in the provider, in one place.
- Images `![](pics/x.png)` and `@image html x.png` refer to files that are not in the wheel: fetch
  them from docs.opencv.org for the installed version, or drop them with a note.

## 5. Lesson folder (F11)

```
my-lesson/
  lesson.deckcraft      # or .pptx
  src/                  # file-backed code (F2)
  demo/                 # programs started by edu.launch (F5b)
  imgs/                 # images used by the deck or demos
  export/               # generated output (HTML site, PDFs); safe to delete
```
Every path stored in a deck is relative to the deck's folder. Export copies only the resources
that are referenced and keeps the same relative layout, so no path rewriting is needed.
As built (`edu.exportLessonFolder`, D-079): the target folder must be new or empty; the deck is
written as it is in memory (`.pptx` stays `.pptx`, anything else becomes `.deckcraft`); the
resources are the files of file-backed code blocks and launch buttons; a path that leaves the
deck's folder (`../shared.py`, an absolute path) is listed as `outside` and not copied, a file
that is gone as `missing`.

## 6. Mapping to other formats (F9)

| Target | Representation |
|--------|----------------|
| `.deckcraft` | A picture shape in `presentation.json` with the `EDU_*` entries in `tags`; PNG fallback (`fill.media`) and SVG fallback (`fill.svg`, seam S1) in `media/`. Builds without S1 ignore `svg` and show the PNG. Later (D-024): elements too large for tags use a `ShapeKind::Extension` shape (`"type": "extension"`), which upstream builds cannot open. |
| `.pptx` | `p:pic`: PNG `a:blip` plus an `asvg:svgBlip` extension (SVG). Payload in shape tags (`p:custDataLst` → `ppt/tags/tagN.xml`): `EDU_KIND`, `EDU_VERSION`, `EDU_PAYLOAD` (compact JSON; no chunking, the reader caps a holder's tags at 64 MiB). Decided in D-022. |
| PDF/PNG | Fallback (vector in PDF where upstream allows). |

## 7. `library.toml` — a course library's order (L1, D-091)

Optional, in the course folder the Lessons pane opens. Without it every `.deckcraft` under the
folder is listed, folder by folder in natural order (`2.9` before `2.10`); **Save Library Tree**
(`edu.librarySaveTree`) writes that list here, and from then on the file is the library:

```toml
# The lesson library's order (DeckCraft Edu). …
[[group]]
name = "Ch1.Introduction"          # the caption shown above its presentations
decks = [
    "Ch1.Introduction/1.01.Introduction.deckcraft",   # paths from the course folder, "/" between folders
    "Ch1.Introduction/1.02.Config.deckcraft",
]

[[group]]
name = "Ch2.Vision"
decks = ["Ch2.Vision/2.01.LightAndImaging.deckcraft"]
```

Groups and presentations show in the file's order. A path that is absolute, climbs out of the
folder (`..`) or names a missing file is left out and reported; a file that can't be read lists
the folders instead and says why. Presentations not named in the file are not listed.

## 8. Book notes (F15, D-092)
Speaker notes are Markdown (D-080) with these additions, read by every book export:

```markdown
# Images and colours              ← level-1 heading (chapter); ## and ### for levels 2 and 3
The sensor sends RAW data, see @fig#1 and @code#1.   ← references: "Figure 2.1", "Listing 2.1"

![Typical acquisition pipeline](@fig#1)              ← the element labelled fig#1, numbered, captioned
![The whole slide](@slide)                           ← the slide picture
![Bayer planes](imgs/BayerPlanes.svg)                ← a picture file of the lesson folder

::: it
Testo solo per l'esportazione in italiano.
:::
::: en
Text exported only in English.
:::
::: speaker
Said in class, never exported.
:::
```

- A placement is a paragraph made only of `![…](@label)` or `![…](path)`. Labels are the
  element names of F14c (`code#1`, `fig#2`, `fig#2.2`, `md#1`, `doc#1`, `diag#1`, `con#1`, `run#1`)
  and `slide`.
- Numbering restarts at each level-1 heading: `Figure <chapter>.<n>`; kinds: code → Listing;
  pictures, figures, diagrams, slide → Figure; a Markdown element that is only a table → Table;
  other Markdown, docs and consoles → Box. Words follow the export language (`it`: Figura,
  Listato, Tabella, Riquadro).
- A referenced element never placed is placed after the first paragraph citing it. Without
  headings and placements, D-082 applies (slide title headings; bare labels; slide picture first).
- Divs open with `::: name` and close with `:::` on their own lines; they do not nest.
- When any shown notes of a lesson have a heading, the notes make the whole outline (D-098): no
  automatic section or slide headings and no slide pictures, only what the notes say.
- Pictures an AsciiDoc import puts on slides are labelled `img#1`, `img#2`… (one per file).
  Chapter files merged by the import (D-098) give `==` → `#`, `===` → `##`, `====` → `###`, a
  picture also on a slide → `![caption](@img#n)`, another picture → `![caption](imgs/x.png)` when
  inside the deck's folder (else a text line naming it), listings fenced.

## 9. `course.toml` — building a library from course sources (F11d, D-094)
```toml
version = 1
title = "Elementi di Computer Vision e Analisi di Segnale"   # informative
aspect = "16:9"                          # optional, as edu.importAsciidoc
link_assets = false                      # optional: true links every asset instead of copying it (D-105)

[[link]]                                 # optional, any number: a link in the library itself
from = "/home/…/chapters/media"          # e.g. for demos that open ../../media from their folder
to   = "03.MachineLearning/media"        # inside the library

[[lesson]]
out      = "02.Vision/CV_3.ImageAndColors"         # folder in the library; the deck is <out>/<name>.deckcraft
name     = "CV_3.ImageAndColors"                    # optional: default the last part of `out`
slides   = "/home/…/chapters/CV_3.ImageAndColors/pres.adoc"
chapters = [{ path = "/home/…/chapters/CV_3.ImageAndColors/ita.adoc", lang = "it" }]  # default: found beside `slides`
assets   = ["imgs", "demo", { from = "/home/…/Lessons/Ch2.Vision/Demo", to = "demo" },
            { from = "/home/…/Lessons/Ch3.NeuralNetworks/Demo/CarData", to = "demo/CarData", link = true }]
env      = "opencv"                                 # logical environment of its programs (D-095)
replaces = ["Ch2.Vision/2.02.ImageAndColorRepresentation.adoc"]   # informative
```
Paths are absolute or relative to the manifest. Assets are folders beside `slides` (or `from`
anywhere) copied into `<out>` (or `<out>/<to>`) before the import; a file already there is kept,
so the first asset wins. The deck's code files, launch buttons and book pictures then point
inside `<out>`. `edu.importCourse` keeps decks that exist (a re-run adds only new lessons),
writes `library.toml` in the order of the `[[lesson]]` entries (a group per parent folder of
`out`) and never writes into the source folders.

**Links (D-105).** An asset with `link = true` (or every asset with `link_assets = true`) and
each `[[link]]` become a link to the source instead of a copy: a symbolic link on Linux, macOS
and WSL; on Windows a symbolic link when allowed (Developer Mode), else a directory junction. A
folder that cannot be linked is copied. A re-run adds the links a kept deck lacks; something
already at `to` is kept. A program run through a link reads (and may write) the source folder
itself. Windows programs do not follow Linux links: a Windows Python started from WSL needs
copies, or a library on a Windows drive (junctions).

