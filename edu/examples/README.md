# DeckCraft Edu examples

| File | What it shows |
|------|---------------|
| `code-blocks.cmds` | A five-slide deck of code blocks: line numbers, a highlighted band, a dark window that starts at line 18 of a long listing, and C, Rust, Bash and YAML side by side. One engine command per line (`deckcraft-cli run --cmd-file`). |
| `build-demo.sh` | Builds the deck as `.deckcraft` and `.pptx` and renders every slide to PNG. |

```bash
edu/examples/build-demo.sh            # writes target/edu-demo/
edu/examples/build-demo.sh /tmp/demo  # or another folder
```

Open `code-blocks.deckcraft` in the desktop app, right-click a code block ▸ **Code Block…** to edit it,
or drag a handle to show more or fewer lines. Open `code-blocks.pptx` in PowerPoint to see the SVG
pictures; DeckCraft without Edu shows the PNG pictures.

The decks are generated, not committed: the command file is the source.
