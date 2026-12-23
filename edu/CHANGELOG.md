# Changelog — DeckCraft Edu

All notable user-visible changes of the Edu extension. Upstream DeckCraft changes are not listed here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Requirement IDs refer to `docs/VISION.md`.

## [Unreleased]
### Fixed (2026-12-23c)
- Slide show: resizing a console with its corner grip no longer turns the slide.

### Fixed (2026-12-23b)
- LaTeX formulas written in AsciiDoc `[stem]` blocks (matrices, `\frac`) are drawn as LaTeX
  instead of letters, in slides and in the PDF, HTML and Word books.
- Books: long code listings and long text run over PDF pages instead of being cut off; code is
  coloured in the HTML and Word books as on the slides.
- Slide show: a console closed in the show no longer leaves its ▶ button and scroll bar.
- Slide show: running a Python block a second time no longer fails with "no runner python
  (built in) in tools.toml" when tools.toml has Python environments but no Python runner.
- Slide show: the Lessons panel (Ctrl+L) shows the same compact tree as the Lessons pane.

### Added (2026-12-23c)
- Your Templates: presentation files in the `templates` folder beside `tools.toml` (or beside
  the program) are listed on the New page and on Home; a click makes a new presentation of one.
- Settings ▸ Slide Number in the Show: "current / total" at the bottom of the show.
- Settings ▸ Most Open Presentations: opening one more closes the oldest saved presentations
  (never the one in front, never one with unsaved changes); No Limit by default.
- Slide show: the figures a run draws can be moved, resized (keeping their proportions) and
  closed, like a console; they go back when the show ends.
- Course import: `link = true` on an asset, `link_assets = true`, and `[[link]]` entries make
  links to the course's folders (symbolic links; junctions on Windows) instead of copies, so
  demos find shared media and example files.

### Added (2026-12-23b)
- Slide show: a Stop button beside a running block's ▶, and an environment button that runs the
  block in another environment of `tools.toml` for the rest of the show.
- Consoles keep the last 200 lines of a run (Settings ▸ Console Lines Kept) and scroll back
  through them with a scroll bar or the wheel.
- Lessons: a compact tree (folders, presentations, chapters, slides); a double click opens a
  presentation at its first slide; the Lessons tree is also on the Home page and start screen.
- AsciiDoc import: documentation is looked up in the first of your Python environments that has
  the module when none is marked Default Python.

### Added
- One Python runner serves Windows and WSL environments: it runs on the environment's platform
  (from Windows, WSL environments start through `wsl.exe`). A lesson's environment this computer
  doesn't know gives way to the runner's own.
- `tools.toml` `[aliases]`: logical environments (`opencv = ["winmambadevel", "wsl_med"]`) that
  each computer resolves to the first environment it can start; unknown names run on the Default
  Python. Course lessons carry their `env` into code blocks and launch buttons.
- `edu.importCourse {manifest, target}` builds a lesson library from a `course.toml`: slides,
  chapters and asset folders per lesson, `library.toml` in order, existing decks kept.
  `edu.importAsciidoc` takes `assets` (folders copied beside the deck first).
- AsciiDoc import merges a **chapter file** beside the lesson (`ita.adoc`, `eng.adoc`) into the
  speaker notes as book text, section by section on the slides that show its pictures; slide
  pictures get labels (`img#1`…) the text cites. Picture captions (`.Title` above an image) are
  kept for books.
- AsciiDoc import: the course's `arrow::[…]` macro becomes a block arrow (size, rotation, colour)
  and `clsstyle::name[…]` class rules style the boxes using them.
- **Lesson as Book…** and **Library as Book…** (Edu ▸ Import/Export) write a PDF, a Word
  document or a web page, by the file type chosen. Speaker notes can now say where things go:
  `#`/`##` headings, `![Caption](@code#1)` places an element (or `@slide`, or a picture file) as a
  numbered figure, listing, table or box, and `@fig#2` in the text becomes "Figure 2.3" (a link in
  HTML and Word). An element cited but never placed follows the paragraph that first cites it.
  `::: it` / `::: en` blocks keep one language (**Book Language**: as the notes say, Italian,
  English); `::: speaker` blocks stay out of the book. Automation: `edu.exportBook`,
  `edu.exportLibraryBook`.
- **The wheel and the touchpad no longer turn slides in the show**: they scroll code, Markdown
  and documentation only; keys and clicks move between slides. Edu ▸ Settings ▸ **Wheel Turns
  Slides in the Show** brings the old behaviour back.
- **Text size of documentation pages**: the Documentation pane shows the selected page's size with
  Smaller/Larger buttons, and new pages get a **Text size** (14 pt to start). In the slide show,
  **Ctrl+[** / **Ctrl+]** make the code, Markdown or documentation under the pointer a point
  smaller or larger (one undo step each). Automation: `edu.textSize {id, by}`.
- **Lessons** pane (Edu tab ▸ Course ▸ Lessons, or Panes ▸ Lessons Pane): choose the course
  folder once, then see every presentation under it by folder, open one, expand it to its slides
  and jump to any of them; **Search Slides** finds lessons and slide titles by words.
- In the slide show, **Lessons** (control bar, or Ctrl+L) opens the same list over the slide:
  picking a slide of another lesson opens it and the show goes on from there. Esc closes it.
- A **launch button whose program is a `.deckcraft` file** opens that presentation (in the show,
  it is shown from its first slide), so a lesson can link to the next one.
- **Save Library Tree** (Lessons pane) writes the course's order as `library.toml`; edit it to
  reorder lessons, rename groups or leave lessons out, and the Lessons pane and show panel follow it.
- **Several figures per run**: every matplotlib figure (or PNG in `EDU_FIGURES`) of a run goes
  on the slide, in order: `fig#1`, then `fig#1.2`, `fig#1.3`… beside each other; the next run
  replaces them in place. **Figure** (Edu tab ▸ Run, or right-click a code block ▸ Insert Figure)
  adds an empty figure first, to place and size it before running.
- **Lesson as Book PDF…** (Edu ▸ Import/Export; now **Lesson as Book…**): the lesson as chapters on A4 pages — a heading
  per section and per slide, the speaker notes as text with formulas; a notes paragraph naming
  an element (`code#1`, `fig#2`…) is followed by it, a slide whose notes name none shows its
  picture first. A bookmark per page.
- **Links open in the slide show**: in Markdown text and documentation pages, click a link (or
  Tab to it and press Enter) to open the web page or mail address in your browser. Only
  `http`, `https` and `mailto` links are active.
### Changed
- AsciiDoc import: crowded slides keep readable type (their text scrolls in the show) and
  `font-size: 50%` classes are half the surrounding type; captions with links place their picture.
- **Formulas imported from AsciiDoc lose the stray backslash**: `stem:[\theta]`, `\sum`, `\mu m`
  draw the symbol, and escaped brackets (`\]`) inside `stem:[…]` close matrices as in Asciidoctor.
- **AsciiDoc Lesson as 16:9 Slides…**: wide slides for a wide screen, content centred and the
  background across, as reveal.js shows a lesson there.
- AsciiDoc import: **`cvhelp`/`pyhelp`/`pydoc` blocks become documentation pages**, looked up
  with the environment ticked Default Python; without one, the box left says why.
- **SVG pictures show their text and the photos inside them** (e.g. drawings exported from a
  slide tool); pictures linked from outside the SVG are still not read.
- **Default Python** (Tools pane, Environments) now also wins over a Python runner carried by a
  presentation, and programs run with the environment's folders first on `PATH`, as in an
  activated environment (conda packages find their DLLs; `python` started by a program is the
  environment's).
- The **Code**, **Markdown** and **Diagram source** fields of the Edu panes stop growing at about
  40% of the window's height and scroll inside, so the controls below them stay in view.
- **Python runs with just an environment**: when your tools have no runner for `.py` files,
  code blocks, launch buttons and the show's console use a built-in Python runner on the chosen
  environment, else the one marked **Run Python files here when no runner is set for them**
  (Tools pane, Environments), else the first one for this computer.
- AsciiDoc import: **pictures on the web are downloaded** and put in the presentation; one that
  can't be downloaded stays a link and is listed.
- **AsciiDoc import follows the lesson's styles**: included style files, attributes and
  `ifdef`s are expanded like Asciidoctor; the reveal.js theme gives the slide size, colours,
  fonts and background; box roles (widths, heights, side-by-side boxes, floats, borders,
  backgrounds, text colour and size, alignment, scrolling) place and style the elements; a slide
  too full for the page is shrunk to fit and listed. Attributes can be given to the command
  (`attributes`) or in `.asciidoctorconfig` files, as for Asciidoctor.
- Code block: **Shrink text to fit** makes the text smaller (never larger than its size) so the
  whole listing shows in the block.
- Markdown text: **Paragraphs** alignment (left, centre, right, justified) and a text colour.
- **Import/Export ▸ AsciiDoc Lesson…** and **AsciiDoc Lessons in a Folder…**: an Asciidoctor /
  reveal.js lesson becomes a deck beside it: a slide per `==`/`===` title, a section per `==`,
  text and lists as Markdown (formulas kept), listings and included source files as code blocks
  (`pycode` shows just the named function), pictures, `pyexe` as launch buttons, speaker notes
  from `[.notes]`. Documentation macros become a box to replace with Import Documentation;
  diagram blocks keep their source. Nothing in the lesson runs while importing, and no existing
  file is overwritten. Automation: `edu.importAsciidoc`, `edu.importAsciidocFolder`.
- Slide show: a console on the slide has a **strip above it** — drag it to move the console, or
  Tab to it and use the arrow keys (Shift+arrows resize); a **grip** in its corner resizes it and
  **Close** hides it. Everything goes back as it was when the show ends.
- Documentation pane: **Insert on Slide** and **Highlight** sit above the page; the page is
  **editable** before inserting (cut it where you want; **Undo Edits** goes back), and grows only
  up to a height, then scrolls.
- Diagram pane: **Templates** under the source — choose a language, then an example (28 examples:
  Graphviz, PlantUML, Mermaid, D2, nomnoml, Pikchr, Svgbob, WaveDrom, blockdiag, seqdiag, erd,
  DBML), then **Use Template**; it asks before replacing a source you typed.
  Automation: `edu.diagramTemplates`.
- **Formulas are typeset** in Markdown text and documentation pages: `$…$` inline and `$$…$$` on
  their own line, written in Typst math or LaTeX — fractions, sub- and superscripts, sums and
  integrals with limits, roots, accents, matrices, cases, growing brackets, Greek letters,
  number sets, relations and arrows (the commands most used in scientific papers). A formula
  that can't be typeset stays as marked source and the status bar says which and why. The demo
  has a **Formulas** slide.
- **Import/Export ▸ Lesson as Web Page…**: writes `index.html` and the slide pictures into a new
  folder: contents by section, each visible slide with its speaker notes (Markdown, formulas
  typeset) and its code blocks highlighted with a **Copy** button; Markdown and documentation
  text can be unfolded. Code does not run in the page (it says so). Automation: `edu.exportLessonHtml`.
- **Import/Export ▸ Lesson Folder…**: writes the saved presentation and the files its code blocks
  and launch buttons use into a new folder, at the same relative paths, so the folder can be
  moved or given to students as it is. Files outside the presentation's folder are listed in the
  status bar, not copied. Automation: `edu.exportLessonFolder`, and `edu.lessonModel` gives the
  lesson's chapters (the sections), slides, notes and Edu elements.
- **AsciiMath formulas** in Markdown text: `asciimath:[sum_(i=1)^n i^2]`, matrices as
  `[[a,b],[c,d]]`, cases as `{(x, if x >= 0),(-x, if x < 0):}`. Name the notation of any formula
  with `asciimath:[…]`, `latexmath:[…]`, `typstmath:[…]` or `stem:[…]`, or of a display formula
  with a ` ```asciimath `, ` ```latexmath `, ` ```typstmath ` or ` ```math ` block. Markdown pane:
  **Formulas** sets the notation of `$…$` for the element (Automatic, Typst, LaTeX, AsciiMath).
- Edu tab: **Settings** (gear) gathers the Tools pane, the interface theme and density, and Check,
  Repair, Redraw All and Label All; the Elements and Look groups are gone.
- Code Block and Markdown Text panes: the size box lists the Home tab's sizes and has Increase /
  Decrease Font Size buttons. "Step through highlights in the show" is now **Animate highlights**.

- Tools pane: **Documentation providers** (`[docs.providers]`, the commands whose output is a help
  page, such as `man {symbol}`) can be added, edited, deleted and tested like runners.
- Screen readers hear new console output (editor and slide show consoles): the new lines a
  program prints, summarised when there are many, and the question of a program waiting for input.

### Fixed
- The app closed with an internal error when a Markdown text or documentation page was shorter
  than its box (the scroll bar's range was computed even when there was nothing to scroll).
- Formulas: a system of equations in `\left\{ \begin{aligned} … \end{aligned} \right.` aligns on
  its `=` signs; `\left[ … \right]` and `\left\langle … \right\rangle` grow with their content.
- **Embed Tools in Presentation** no longer removes the presentation's tools that are not in
  your `tools.toml`: they are kept, and yours replace only the entries of the same name.
- Documentation pane: with no docsets folder set yet, it shows a hint instead of an error in
  the status bar.
- Documentation pane: the docsets count was always 0, and the Import section's docset list did
  not update after **Save** (there is also a **Refresh Lists** button now). The Import section
  lists its four steps until the first lookup.
- Runner and Environment lists include the tools embedded in the open presentation (once
  trusted), as runs already did.
- Docset pages: numpydoc parameters keep their type and text (NumPy, SciPy…); a Python signature
  with `=<no value>` is no longer shown as C++; a page title is not shown as Python; `printf`
  finds the page that lists it (`printf, fprintf, …`) before longer names that contain it.
- The folder icon (**Browse…**) beside a path field no longer freezes the app (Windows and Linux):
  the file picker was asked while the window's state was locked.
- The arrow keys move the caret again in the code, Markdown and diagram fields (on the slide and
  in the panes). Tab now moves to the next control in these fields.

### Added
- Edu tab ▸ **Import/Export**: import code or Markdown from a file, a picture, a documentation
  page or tools; export the selected element's source, or its picture as SVG or PNG (desktop),
  and the presentation as PDF. `edu.exportElement` does the element export for automation.
- **Scroll bars** on code blocks, Markdown text and documentation pages longer than their window:
  drag, click or wheel in the editor (saved), wheel, drag or keys after Tab in the slide show
  (undone at the show's end). `edu.updateMarkdown` takes `scroll_pt`.
- **Programs in the show**: **Programs (n)** in the slide show's control bar lists the running
  programs with a **Stop** button each. Programs started from code blocks stop when the show
  ends; a code block's **Time limit (s)** stops them when the slide is left (0) or after N seconds.
- **Run buttons**: a round ▶ on each code block in the slide show runs it without opening the
  edit field; a ▶ on a console runs its block again; editing a code block on the slide (double-
  click) shows a ▶ beside the field that applies the text and runs it.
- **Edit code during the slide show**: click a code block (or Tab to it and press Enter) to edit
  it on the slide; **Run** (Ctrl+Enter) runs the new code and the console and figures update;
  **Done** (Esc) closes the field. Show edits are temporary: at the end of the show the code is
  put back and a bar offers **Keep the Changes**.
- **Presentation tools, like Office macros**: a presentation that carries tools you don't have
  opens with a bar over the slide that lists the commands they run, with **Enable Tools** and
  **Review**. Enabling uses them for that presentation only (nothing is written to your
  `tools.toml`) and is remembered, so the same presentation doesn't ask again after a restart;
  a presentation whose tools changed asks again. Tools pane ▸ **Trusted presentations**: turn
  remembering off (ask at every opening) or **Forget Trusted Presentations**.
- **Edu pane layout**: the seven tabs fit one row (a compact tab bar), and each tab's parts are
  titled sections that fold (Code / Code Block, Markdown / Markdown Text, Import Documentation /
  Docsets / Browse a Documentation Bundle, Your Tools / This presentation's tools…).
- **Format bar** for Markdown text and documentation pages: select text in the on-slide field
  (double-click the element) and a bar appears over it with bold, italic, underline, strike,
  code, highlight, clear formatting, the deck's theme colours and a font list. It writes Markdown
  (`**…**`) or inline HTML (`<u>`, `<mark>`, `<span style="color: accent2">`); pressing a button
  again removes its format. Colours follow the deck's theme.
- **Figures from code**: a runner with `figures = true` (Tools pane: "Pictures it makes
  (matplotlib) go on the slide") puts the pictures a run makes on the slide, beside the code
  block, as a picture labelled `fig#1` ("Made by: code#1"); the next run replaces it and keeps its
  place and size. Python's matplotlib works without changing the code (`plt.show()` or the end of
  the program saves the open figures); other programs can write PNG files into the folder named by
  `EDU_FIGURES`.
- **Interface theme and density** (Edu tab ▸ Look): DeckCraft's own theme, five Edu themes (Ocean,
  Forest, Amber, Violet, Rose: rounder corners, vivid accent, light and dark) or one of Craft's
  built-in themes; compact or roomy. Saved in `look.json` beside `tools.toml`.
- **12 more code colour themes**: `solarized-light`, `solarized-dark` and a light and a dark theme
  in five hues (`ocean`, `forest`, `amber`, `violet`, `rose`), for code blocks and Markdown code;
  every colour is checked to read at 4.5:1 on the background and on highlighted lines.
- **Labels**: every new Edu element gets a short label (`code#1`, `md#1`, `doc#1`, `diag#1`,
  `con#1`, `run#1`), its shape name; the selected element shows it in a small tag over its corner.
  Each Edu tab has a **Label** field to rename it (a label already used is refused). A code block's
  tab says which consoles and launch buttons use it (**Used by**). Edu tab ▸ **Label All** gives
  labels to elements made before (`edu.labelElements`).
- **Console tab**: choose which code block of the slide a console runs (**Runs**, by label);
  `edu.updateConsole` takes `source`. The launch pane's code block choice shows labels too.
- **One Edu pane with tabs** (Code, Markdown, Diagram, Launch, Docs, Tools): every Edu pane now
  shows the tab row and opens in the same place. While it is open, selecting an Edu element brings
  its tab forward; a double-click on an Edu element opens the pane on its tab (and edits code,
  Markdown and diagrams on the slide as before).
- **Documentation from a command** (`man`, `pydoc`, PowerShell `Get-Help`): Documentation pane ▸
  Source ▸ *A command*, from `[docs.providers]` entries of your `tools.toml` (examples in
  `edu/templates/tools.full.example.toml`); man pages become the usual sections (options as
  Parameters). `edu.importDocs` also takes `size`, `font`, `theme`, `preset`.
- **Documentation pages on the slide**: Edu tab ▸ **Documentation** (Documentation pane: source,
  symbol, Look Up, sections, Highlight, Insert on Slide; Check the Source / Replace the Text for a
  selected page). For automation: `edu.importDocs` looks a
  symbol up (Python environment or docset) and inserts the page as an `edu.docs` element, which
  edits, resizes and restyles like Markdown text; `edu.docsReimport` shows what changed in the
  source and replaces the text only when you confirm. `highlight` marks chosen words in Markdown
  text and documentation pages. A page too long for the slide keeps its first whole sections and
  says which it left out.
- A launch button can run **a code block of the slide** (Launch Button pane ▸ **Program**;
  `block` of `edu.insertLaunch`), with the block's runner and environment unless the button names
  its own. **Embed Tools in Presentation** now also carries the runners code blocks name.
- **Import Tools from File…** in the Tools pane (`edu.embedToolsFrom`): another `tools.toml`'s
  environments and runners go into the presentation, not into yours, after you have seen their
  commands; the presentation can use them at once.
- **Convert to Code Block / Markdown Text / Text Box** in the context menu of a text box,
  Markdown or code element (`edu.convert`): the text and the place are kept, one undo brings the
  old element back. A code block becomes a fenced Markdown block and back.
- Edu panes: labels and fields line up in one column; the code, Markdown and diagram source
  fields use the pane's whole width and show a hint while empty; **Font** is the Home tab's font
  box, with monospace fonts first for code and "The theme's fonts" first for Markdown.
- **Runner** and **Environment** in the Code Block pane: each block can run with its own
  interpreter (`runner`/`env` of `edu.insertCode`/`edu.updateCode`); it wins over the choice its
  console remembers.
- **Browse…** (folder icon) beside every file or folder field of the Edu panes: code block file,
  launch button program, docsets and documentation folders, tool interpreter, program and working
  folder.
- **Documentation lookup** for automation and the CLI: `edu.docsLookup` reads a symbol's
  documentation from a Python environment of `tools.toml` (as the old `pyhelp`/`cvhelp`) or from
  Zeal/Dash docsets, and returns one tidy Markdown page (OpenCV formulas converted to Typst).
  Set the docsets folder with `edu.docsSetFolder` or `[docs] docsets` in `tools.toml`;
  `edu.docsets` and `edu.docsetSearch` list and search them. The **Documentation** pane has a
  **Docsets folder** field (for example Zeal's docset folder) with **Save**.
- A presentation's embedded tools run without a `tools.toml` entry once you accept them
  (**Use the Deck's Tools**, in the Tools pane or in the slide show when a button needs them;
  `edu.trustDeckTools`); nothing is written to your file unless you choose **Also Copy to My
  Tools**. A changed copy asks again.
- Edu tab: large buttons (icon over name) that shrink only when the window is too narrow, and one
  **Panes** menu.
- **One console in the slide show for the interactive prompt and launched programs**: a launch
  button's program shows its output there and reads your answers (`input()`); the console can be
  minimized to a strip (which shows "Waiting for input" when the program asks) and restored;
  **Console** button in the show's control bar; button setting `console` (open, minimized,
  none) and `edu.launchInput` for automation.
- A prompt and its answer now share a line in every console (`name? Ada`, `>>> 6*7`).
- **Interactive console in the slide show** (Ctrl+J; `edu.replStart` and friends; Up/Down history): try code live
  in a Python prompt (or another runner with `repl` arguments) over the slide.
- After a failed run, the **line of the error** is marked in the code block (editor and slide
  show) until the code changes.
- **Tools travel with the deck** (`edu.embedTools`, `edu.deckTools`, `edu.importTools`): embed
  the runners and environments a deck uses; on another computer, import them from the Tools
  pane after seeing their commands and confirming.
- Tools pane: diagram renderers can be added, edited, deleted and tested; the pane reads
  `tools.toml` again when it changes on disk.
- Fixed: an argument containing `"` (e.g. a `sh -c` script) was split apart when saved from the
  Tools or Launch Button pane.
- **Tools pane** (`edu.tools`, `edu.setTool`, `edu.removeTool`, `edu.testTool`): edit and test
  the environments and runners of your `tools.toml` inside the app; comments are kept.
- **Library documentation commands** (`edu.docsOpen`, `edu.docsSearch`, `edu.docsPage`): browse,
  search and excerpt a doc bundle folder, and the **Documentation** pane to browse one; sample bundle in
  `edu/examples/docs-sample`. Pages show as Markdown text; no slide element yet.
- Fixed: a launch button not yet shown by its entrance animation (or hidden by an exit) could be
  pressed in the slide show.
- Launch buttons in the slide show work by keyboard (Tab, then Enter) and are read as buttons
  named by their label, with "running" while their program runs.
- **Launch buttons** (`edu.insertLaunch`, `edu.launch`, Edu tab ▸ Launch Button): a button that
  starts a demo program of the lesson's folder with your runner; click it in the slide show to
  start or stop the program; one instance at a time; programs stop when the show ends.
- **Run code** (`edu.run`, Edu tab ▸ Run Code, right-click ▸ Run Code): runs a code block with a
  runner of your `tools.toml` and shows its output live in a console under it; input, Stop
  (the whole process tree, Windows programs from WSL too), timeout; the console keeps the last
  output with the exit code and the line of the error.
- **Edu ribbon tab**: insert a code block, Markdown text or diagram on any slide, open the Edu
  panes, check, repair and redraw the deck's Edu elements.
- **Reindent** button in the Code Block pane and `edu.reindentCode`: indentation by nesting for
  brace languages, rescaled level by level for Python and other languages.
- **Diagrams from text** (`edu.insertDiagram`, `edu.updateDiagram`, `edu.renderers`): Graphviz,
  Mermaid, PlantUML and more, drawn by a Kroki server (URLs tried in order) or a local program
  from your `tools.toml`. The diagram is kept in the deck with its labels as outlines; edit its
  source on the slide (double-click) or in the **Diagram** pane.
- **Markdown on the slide**: double-click a Markdown text to edit its source (Esc applies); the
  **Markdown Text** pane sets font, size, code theme and preset; resizing reflows the text.
- **Markdown text** (`edu.insertMarkdown`, `edu.updateMarkdown`): headings, emphasis, links, lists
  with task boxes, quotes, highlighted code fences and tables, reflowing at the element's width.
  Formulas are shown as their source for now.
- **Showcase deck**: `edu/examples/build-demo.sh --open` builds a deck with one slide per Edu
  feature and opens it in the app.
- **Deck theme for code**: theme `deck` colours a block with the presentation's theme colours, kept
  readable; `edu.redraw` redraws Edu elements after a theme change.
- **Highlights step by step in the slide show**: tick "Step through highlights in the show" (or
  `interactive: true`) and each advance highlights the next range (`3-4, 6`) alone; the editor and
  exports keep showing them all.
- **Style presets** for the whole deck: `edu.setPreset {name, style}` defines one, a block uses it
  with `preset` (Code Block pane: Style preset); changing a preset redraws its blocks in one undo step.
- **Wrap long lines** (Code Block pane checkbox, `wrap: true`): long lines continue on the next rows
  instead of being cut at the block's edge.
- **Write code back to its file**: after editing a file-backed block on the slide, **Write to File…**
  in the Code Block pane shows the changes and writes them on **Write**. Refused when the file
  changed meanwhile, moved or is read-only. Headless: `edu.writeSource {id, confirm?}`.
- **Edit code on the slide**: double-click a code block (or right-click ▸ Edit Code on Slide) to
  type in a coloured code field over it; Esc or a click elsewhere applies, Undo restores the old code.
- **Code from files**: a code block can show a whole file, a named region (`#region`, `region:`,
  `tag::…[]`), a Python function or class (`Shape.area`) or a line range. The Code Block pane shows
  whether the file changed, moved or is missing, and **Refresh from File** updates the block;
  code edited on the slide is never overwritten silently. Headless: `edu.insertCode {path, select}`,
  `edu.sourceStatus`, `edu.refreshSource`.
- Demo deck of code blocks: `edu/examples/build-demo.sh` builds it from `code-blocks.cmds`.
- **Code Block pane** (right-click a code block ▸ Code Block…): edit the code, language, theme,
  font, size, line numbers, highlighted lines (`3, 5-7`) and first line shown, then Apply; with no
  block selected it inserts a new one. Resizing a code block (handles or Size and Position) redraws
  it at the new size instead of stretching it; one Undo restores both.
- Repair of out-of-date Edu pictures (D-034): opening a presentation whose code blocks lost their
  SVG (saved by DeckCraft without Edu) or their picture (saved by PowerPoint) shows a notice with a
  **Repair** button; nothing changes unless you press it, and Undo reverts it. Headless:
  `edu.check` lists the elements and problems, `edu.refresh {ids?}` redraws them.
- Code blocks are a window on the code: `rect` (and resizing followed by `edu.updateCode {id}`)
  chooses how many lines and columns show, at an unchanged type size; `first_line` scrolls.
  Options `line_numbers` and `highlight` (lines drawn on a band). New command `edu.updateCode`.
- Architecture diagrams (Mermaid) in `edu/docs/ARCHITECTURE.md` §6: layers, types, the
  `edu.insertCode` flow and where an Edu element goes.
- Code blocks (F1, headless for now): command `edu.insertCode {text, language?, font?, size?, theme?, rect?}`
  puts syntax-coloured code on the current slide as a vector picture with a PNG fallback; the code
  travels in the picture's tags. Works from `deckcraft-cli run --cmd` and MCP `run_command`.
  Languages: Python, C, C++, Rust, JavaScript, TypeScript, Java, Go, Bash, PowerShell, MATLAB, JSON, YAML, TOML, INI, CSS, SCSS, HTML, XML, SVG, Markdown and AsciiDoc (code inside HTML, Markdown fences and AsciiDoc
  listings is coloured in its own language); themes `light`, `dark`.
- Project kit: requirements, architecture, formats, developer guide, AI guide, progress tracking,
  setup/sync/check scripts, Claude Code skills, manual CI workflow.
