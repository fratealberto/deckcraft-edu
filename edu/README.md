# DeckCraft Edu

*(Internal working name. See open question O1 in [docs/VISION.md](docs/VISION.md).)*

An extension of the open-source [DeckCraft](https://github.com/storytold/deckcraft) presentation
app for **teaching programming**. You build lessons visually, as in any slide editor, and add
elements that ordinary presentation software doesn't have:

| Element / feature | What you can do | Status |
|-------------------|-----------------|--------|
| **Edu tab** | The **Edu** ribbon tab inserts a code block, Markdown text, diagram or launch button on any slide (an empty one too), opens the Edu panes (**Panes** menu), imports and exports (**Import/Export** menu: code, Markdown, pictures, documentation and tools in; an element's source, SVG or PNG, the presentation as PDF, the **Lesson Folder** — a copy of the saved deck with the files its code blocks and launch buttons use, at the same relative paths — or the **Lesson as Web Page** — an `index.html` with contents, every visible slide's picture, its speaker notes (Markdown and formulas) and its code with Copy buttons — out) and holds the **Settings** menu (gear: Tools pane, interface theme, density, and Check, Repair, Redraw All, Label All for the deck's Edu elements). Its buttons are large (icon over name) and shrink only when the window is too narrow | **usable** |
| **Code block** | Syntax-highlighted code (22 languages, light and dark themes, line numbers, highlighted lines); edit it in the **Code Block** pane (right-click ▸ Code Block…; font, and size typed, picked from the Home tab's sizes or stepped with A↑/A↓) or on the slide (double-click; Esc applies); resize to show more or fewer lines. Or show a file, a named region, a Python function/class or lines X–Y, and refresh it when the file changes, or write code edited on the slide back to the file (with a preview of the changes). **Reindent** (in the pane) fixes the indentation: by nesting for brace languages, rescaled to 4 spaces for Python and others. With **Animate highlights**, each advance in the slide show highlights the next range | **usable** |
| **Live source link** | See when the source file changed or moved, refresh the slide; edit the code in the slide and save it back to the file (write-back: planned) | **partly usable** |
| **Run button + console** | Select a code block and press **Run Code** (Edu tab, or right-click): it runs with a runner from your `tools.toml` (Python, Node, gcc…; Windows interpreters from WSL too) and its output appears live in a console under the block; type into the console when the program asks for input; **Stop** ends it and everything it started. The console keeps the last output, with the exit code and the line of the error. With `figures = true` on the runner, every matplotlib figure (or PNG written to `EDU_FIGURES`) of a run goes on the slide in order, beside the block, as `fig#1`, `fig#1.2`, `fig#1.3`…, each replaced in place by the next run; **Figure** (Edu tab ▸ Run, or right-click the block ▸ Insert Figure) adds an empty one first so you can place and size it. Pictures a run no longer makes stay as they were | **usable** (needs a runner) |
| **Launch button** | A button on the slide that starts a demo program of the lesson's folder (for example `demo/webcam.py --camera 0`) with a runner from your `tools.toml`: click it in the slide show to start the program, click again to stop it (by keyboard: Tab to the button, then Enter). Edu tab ▸ Launch Button opens the **Launch Button** pane (file, arguments, label, runner, environment, one instance at a time); save the presentation first, since the file is relative to its folder. **Program** can also be a code block of the slide: the button then runs that block's code, with the block's runner and environment unless the button names its own. Programs stop when the show ends | **usable** (needs a runner) |
| **Console in the show** | During the slide show press **Ctrl+J** (or **Console** in the show's control bar) to open an interactive console (Python, or any runner of your `tools.toml` given `repl` arguments) over the slide, in the lesson folder; type a line and Enter, Up/Down recall the lines sent before. A launch button's program shows in the same console, and you answer its questions (`input()`) there. **Minimize** (˅) keeps only a small strip, which says "Waiting for input" when the program asks something; Ctrl+J, the Console button or ˄ open it again. **Close** (×) stops the interactive console; a launched program keeps running until its button stops it. Ending the show stops both. A button's *Console* setting (Launch Button pane) chooses open, minimized or none | **usable** (needs a runner) |
| **Scroll bars** | A code block, Markdown text or documentation page longer than its window shows a bar on its right edge. In the editor, select it and drag the bar, click above or below the thumb, or turn the wheel over the bar: the position is saved. In the slide show, turn the wheel over the element, drag its bar, or Tab to it and use ↑/↓/Page Up/Page Down/Home/End; the show's scrolling is undone when the show ends | **usable** |
| **Run buttons** | A round ▶ on each code block and console in the slide show runs the code (again) without editing it; while you edit a code block on the slide (double-click), a ▶ beside the field applies the text and runs it | **usable** |
| **Programs in the show** | Programs started by **Run** stop when the slide show ends. A code block's **Time limit (s)** (Code Block pane) shortens that: 0 stops its program when the show leaves the block's slide, a number stops it after that many seconds. **Programs (n)** in the show's control bar lists the running programs (code blocks, launch buttons, the console) with their time and command, each with **Stop** | **usable** |
| **Edit code in the show** | In the slide show, click a code block (or Tab to it and press Enter): an edit field opens on it at the slide's size. **Run** (Ctrl+Enter) applies the text and runs the block, so its console and figures show the result; **Done** (Esc) closes the field. When the show ends the code goes back as it was and a bar offers **Keep the Changes**; console output stays | **usable** |
| **Tools settings** | The **Tools** pane (Edu tab ▸ Panes ▸ Tools Pane) lists the environments (interpreters; tick **Default Python: run Python code here unless one of my runners runs it** on one, and Python code, launch buttons and the show's console run there when no runner of yours handles `.py` files — also in presentations that carry their own Python runner; without a tick the first environment for this computer is used; the program runs with the environment's folders first on `PATH`, as an activated environment would), runners, diagram renderers and documentation providers (`[docs.providers]`, e.g. `man {symbol}`) of your `tools.toml`: add, edit, delete, and **Test** one (a program runs with `--version`; a renderer draws a small diagram). Saving changes only that entry; your comments stay. In an Arguments field, `"…"` keeps spaces in one argument and `\"` writes a quote. **Embed Tools in Presentation** puts a copy of the runners and environments the deck uses into the deck; on another PC, the pane lists the ones you lack and imports one after showing its command and asking you to confirm. You can also just **use** them without importing, like Office macros: a presentation carrying tools you lack opens with a bar listing their commands; **Enable Tools** there (or **Use the Deck's Tools** in the Tools pane, or the request in the slide show when a button needs them) lets this presentation run them, even with no `tools.toml` at all, and is remembered for the next opening (a changed set of tools asks again). **Trusted presentations** in the Tools pane turns remembering off or forgets them all. **Also Copy to My Tools** adds them to your file too. Your own entry always wins over the deck's. **Import Tools from File…** (pick a **Tools file**, e.g. the course's `tools.toml`) shows what its entries run, then puts them in the presentation only, ready to use; your `tools.toml` is not changed | **usable** |
| **Markdown text** | Headings, emphasis, links, lists with task boxes, quotes, highlighted code fences and tables, laid out in the element's width (resize to reflow). Double-click it to edit the Markdown on the slide (Esc applies), or use the **Markdown Text** pane (right-click ▸ Markdown Text…; with nothing selected the pane inserts a new one) for font, size, code theme and preset. Formulas: `$…$` inline and `$$…$$` on their own line, in Typst math or LaTeX (fractions, scripts, sums and integrals with limits, roots, accents, matrices, cases and systems of equations, Greek, number sets, relations and arrows); AsciiMath too, named in the text as `asciimath:[…]` (also `latexmath:[…]`, `typstmath:[…]`, `stem:[…]`) or as a ` ```asciimath ` block (` ```latexmath `, ` ```typstmath `, ` ```math `); the pane's **Formulas** setting picks the notation of `$…$` for the whole element. One that can't be typeset stays as marked source and the status bar says why. In the slide show its links open in your browser (click, or Tab to one and press Enter; `http`, `https` and `mailto` only) | **partly usable** |
| **Diagrams** | Graphviz, Mermaid, PlantUML, D2 and other text diagrams, drawn by a renderer you configure (a [Kroki](https://kroki.io) server or a local program, see below). The picture is kept in the deck, so it opens and exports offline; labels are real outlines, so they look the same everywhere. Double-click a diagram to edit its source on the slide (Esc renders it again), or use the **Diagram** pane (right-click ▸ Diagram…; with nothing selected the pane inserts one) | **usable** (needs a renderer) |
| **Library docs** | Import and browse API documentation (e.g. OpenCV, NumPy, PyTorch) right inside a lesson. **Edu tab ▸ Documentation** opens the **Documentation** pane: choose a source (a Zeal/Dash docset of your docsets folder, a Python environment of `tools.toml`, which runs that Python, or a documentation command such as `man` from `[docs.providers]` of `tools.toml`), type a symbol (e.g. `cv2.GaussianBlur`; a docset suggests matching names as you type), **Look Up**, untick the sections you don't want, list words to **Highlight**, and **Insert on Slide**. The page then edits, resizes and restyles like Markdown text. With a page selected, **Check the Source** shows what changed upstream and **Replace the Text** takes it (your edits to it are lost). A page too long for a slide keeps its first whole sections and says which it left out. The pane also browses doc bundle folders (`edu.docsOpen`, `edu.docsSearch`, `edu.docsPage`). Not yet: scrolling a long page, formatting from a context menu | **usable** (desktop) |
| **Format bar** | Double-click a Markdown text or documentation page, select some text: a bar over it sets bold, italic, underline, strike, code, highlight, a theme colour or a font (or clears them). The text stays Markdown: the bar writes the marks for you (`**…**`, `<u>…</u>`, `<span style="color: accent2">…</span>`); press a button again to remove its format. Esc shows the result on the slide | **usable** |
| **Edu pane, labels** | The Edu panes are tabs of one **Edu** pane (Code, Console, Markdown, Diagram, Launch, Docs, Tools): selecting an Edu element brings its tab forward, a double-click opens it. Every element has a label (`code#1`, `con#1`, `md#1`…) shown in a tag over the selected element and editable in the tab's **Label** field; a console's tab picks the code block it runs by label, a code block's tab lists who uses it. **Label All** (Edu tab ▸ Settings) labels elements made before | **usable** |
| **Look** | Edu tab ▸ Settings ▸ Interface Theme / Density: the interface theme (DeckCraft's, five Edu themes with rounder corners, or Craft's themes such as Solarized Dark, Adwaita, Breeze) and the density (compact or roomy); Light/Dark stays in DeckCraft's settings. Code blocks have 15 colour themes (light, dark, deck, Solarized light/dark, ocean, forest, amber, violet and rose, each light and dark) | **usable** |
| **Lessons** | **Edu tab ▸ Course ▸ Lessons** opens the **Lessons** pane: pick the course folder (**Browse**, **Open**; remembered), and every presentation under it is listed by folder; click one to see its slides (▸ ▾), and a slide to open that presentation there. **Search Slides** finds lessons and slide titles containing all the words typed. In the slide show, **Lessons** in the control bar (or **Ctrl+L**) opens the same list over the slide, with the cursor in its find field; a slide of another lesson opens that lesson and the show continues there; Esc closes the list. A launch button whose program is a `.deckcraft` file opens that presentation. **Save Library Tree** writes the list as `library.toml` in the course folder; edit it (order, group names, lessons left out) and the pane follows it. Not yet: a start page | **usable** (desktop) |
| **Lesson export** | **Lesson as Book…** / **Library as Book…** (Edu ▸ Import/Export) write the lesson, or every lesson of the library as one chapter each, as a PDF (A4), a Word document or a web page (`index`-style page plus a `<name>_files` folder), by the file type chosen. The book has the lesson title, a heading for each section and slide, then the speaker notes as text with formulas. Notes can direct the book (`edu/docs/FORMATS.md` §8): `#`/`##`/`###` headings replace the automatic ones; `![Caption](@code#1)` on its own line places that element as a numbered figure, listing, table or box (`@slide` places the slide picture, `imgs/x.png` a picture file); `@fig#2` in the text becomes "Figure 1.3" (a link in HTML and Word); an element cited but never placed follows the first paragraph citing it; `::: it` … `:::` / `::: en` … `:::` keep one language (**Book Language** submenu) and `::: speaker` text stays out. Notes without these keep the old behaviour (an element named in a paragraph follows it; otherwise the slide picture first). Unknown labels are reported in the status bar. Automation: `edu.exportBook {path, format?, lang?, paper?, orientation?, deck?}`, `edu.exportLibraryBook {path, format?, lang?, folder?, title?, paper?}`; `edu.exportLessonPdf` still works. Not yet: a PDF bookmark per heading (each page has one); the window waits while a long book is laid out | **usable** (desktop) |
| **Styling** | Fonts, colours, syntax themes, line numbers, scrolling, all from the editor | planned |

## Compatibility

Decks stay ordinary DeckCraft / PowerPoint files. People using standard DeckCraft, PowerPoint or
LibreOffice see every Edu element as a sharp vector image. They can't edit or run it, but nothing
is lost: when the deck comes back to DeckCraft Edu the elements are interactive again.

## Platforms

Linux (including WSL2 on Windows), Windows, macOS and the web version (in the browser, code
runs are not available).

## Installing

No release yet. Build from source: see [docs/DEVELOPER_GUIDE.md](docs/DEVELOPER_GUIDE.md).

## Windows and WSL

The Windows app reads `%APPDATA%\deckcraft-edu\tools.toml`; inside WSL the app reads
`~/.config/deckcraft-edu/tools.toml`. They are two separate files: copy your environments and
runners to the one of the app you start (a Windows entry can launch WSL programs with
`platform = "linux"`, and the reverse).

## Diagram renderers

Diagrams are drawn by a renderer listed in your `tools.toml` (Linux: `~/.config/deckcraft-edu/tools.toml`,
Windows: `%APPDATA%\deckcraft-edu\tools.toml`, macOS: `~/Library/Application Support/deckcraft-edu/tools.toml`):

```toml
[renderers.kroki]
label = "Kroki"
urls = ["http://localhost:8000", "https://kroki.io"]   # tried in order

[renderers.dot]
label = "Graphviz (local)"
cmd = "dot"
args = ["-Tsvg"]                                        # reads the source on stdin, writes SVG
```

A render runs only when you insert or change a diagram, never when a deck opens. With a public
server such as kroki.io, the diagram source is sent to that server.

## Importing AsciiDoc lessons
**Edu ▸ Import/Export ▸ AsciiDoc Lesson…** turns an Asciidoctor / reveal.js lesson into a
presentation saved beside it (same name, `.deckcraft`); **AsciiDoc Lessons in a Folder…** does it
for every lesson under a folder, so a course tree becomes a tree of presentations. Each `==` and
`===` title is a slide and each `==` a section; text and lists become Markdown text (formulas
kept), listings and included source files code blocks (`pycode::file[fname=f]` shows only that
function), `pyexe::` launch buttons, `arrow::[width=…,height=…,rotate=…,color=…]` block arrows,
`[.notes]` speaker notes; `clsstyle::name[css]` class rules style the boxes that use them.
A chapter file beside the lesson (`ita.adoc`, `eng.adoc`; when the lesson is the only other
`.adoc` in its folder) is merged into the notes as book text (`::: it`, `::: en`): each section goes
to the slide showing its pictures (else the one with its title), the slide's pictures are cited
as `@img#n`, and the slide's own notes are kept as speaker notes. **Lesson as Book…** then exports
the chapter text with the slides' pictures numbered. `chapters: false` turns this off.

A whole course is built into a library from a `course.toml` (`edu/docs/FORMATS.md` §9) with the
automation command `edu.importCourse {manifest, target}`: each lesson's slides and chapters are
imported into its library folder, its `imgs`/`demo` folders copied beside the deck (so launch
buttons and code files point inside the library), and `library.toml` lists them in the
manifest's order. Existing decks are kept, so a re-run adds only new lessons. No menu yet.
A lesson's `env` (say `opencv`) is written into its code blocks and launch buttons; add
`[aliases]` to your `tools.toml` (`opencv = ["winmambadevel", "wsl_med"]`) and each computer
runs it with the first of those environments it has (from Windows, a WSL environment runs through
`wsl.exe`). A name your `tools.toml` doesn't know runs with the **Default Python**. `cvhelp`/`pyhelp`/`pydoc` become
documentation pages, looked up with the environment ticked **Default Python** in the Tools pane
(that interpreter imports the module, as the course's `cvhelp.py` does; `docs: false` or no ticked
environment leaves a box naming the symbol instead). Diagram blocks keep their source (draw them
with the Diagram pane). No code of the lesson runs while importing, and an existing presentation
is never overwritten. The status bar says what
was left out (videos, HTML blocks) and which files were not found. Pictures on the web are
downloaded and put in the presentation (`download_pictures: false` keeps them as links); one that
can't be downloaded (a dead link, a site refusing programs) stays a link and is listed.

The import reads the lesson's styles as Asciidoctor and reveal.js would: included `.adoc` style
files, attributes and `ifdef`s, the reveal.js theme (slide size, colours, fonts, background) and
the CSS classes used as roles (box widths and heights, boxes side by side, borders, backgrounds,
text colours and sizes, alignment). Attributes you pass to `asciidoctor-revealjs -a name` go in a
`.asciidoctorconfig` file in the course folder (e.g. a line `:mystyle:`); every such file from the
course root down to the lesson is read. A slide too full for the page is shrunk and listed.
reveal.js fits the lesson's canvas to whatever screen shows it and lets the background fill the
rest; **AsciiDoc Lesson as 16:9 Slides…** (and the folder variant; `aspect: "16:9"`, `"16:10"`)
does the same for a wide screen: wider slides, the content centred, the background across.
Not reproduced: step-by-step reveals (everything shows at once), the theme's footer, fonts you
don't have installed (the main font is used).

## Safety

Opening a deck never runs anything. Commands come only from *your* tools settings. If a deck brings
tool definitions you don't have, the status line says so; the Tools pane shows each one's command
and imports it only after you confirm.

## Licence

Same as upstream DeckCraft: MIT or Apache-2.0, at your option. The ArtCraft/DeckCraft names and logos
are upstream trademarks and are not covered by that licence.
