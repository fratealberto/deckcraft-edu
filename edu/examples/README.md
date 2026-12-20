# DeckCraft Edu examples

| File | What it shows |
|------|---------------|
| `showcase.cmds` | **The showcase deck**: one slide per Edu feature, grown at each roadmap step so progress can be followed in the GUI. Slides for features still in progress say so. |
| `diagrams.cmds` | The showcase's diagram slide (Graphviz and Mermaid). `build-demo.sh` adds it only when your `tools.toml` names a renderer (see `edu/README.md`, "Diagram renderers"); otherwise it says so and skips it. |
| `src/lesson.py` | The source file the showcase's file-backed code blocks read (a `#region` and a class method). |
| `code-blocks.cmds` | A five-slide deck of code blocks: line numbers, a highlighted band, a dark window that starts at line 18 of a long listing, and C, Rust, Bash and YAML side by side. |
| `build-demo.sh` | Builds both decks as `.deckcraft` and `.pptx`, renders every slide to PNG, and with `--open` starts the desktop app on the showcase. |

The command files hold one engine command per line (`deckcraft-cli run --cmd-file`).

```bash
edu/examples/build-demo.sh --open        # build into target/edu-demo/ and open the showcase
edu/examples/build-demo.sh /tmp/demo     # only build, into another folder
```

In the app, double-click a code block to edit it on the slide, or right-click ▸ **Code Block…**
for the pane; press F5 (slide show) and → to step through the interactive highlights. Edit
`target/edu-demo/src/lesson.py` and use **Refresh from File** to see file-backed blocks follow it.
Open the `.pptx` files in PowerPoint to see the SVG pictures; DeckCraft without Edu shows the PNG pictures.

The decks are generated, not committed: the command files are the source.
