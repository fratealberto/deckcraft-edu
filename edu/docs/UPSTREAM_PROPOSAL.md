# Draft: extension points for DeckCraft (for an upstream discussion)

> Draft for a GitHub discussion or issue in storytold/deckcraft (DEVELOPER_GUIDE §E). Not sent.
> Before sending: the author approves the text, screenshots come from `edu/examples/build-demo.sh`,
> and the fork link is public.

## Summary
DeckCraft Edu, a fork for teaching programming, adds code blocks and other elements without
changing DeckCraft's model of a slide: an Edu element is an ordinary picture whose tags carry its
source data. To do that it needed a few small, generic changes in DeckCraft. We think they are
useful beyond Edu and would like to offer them upstream, each as its own PR.

## The changes
| # | Change | Why it helps DeckCraft |
|---|--------|------------------------|
| S1 | `PictureFill.svg: Option<MediaId>`: a picture can carry an SVG version next to its raster; the media walker sees it; replacing the picture clears it | Inserted SVG pictures keep their vector form instead of only a raster |
| S2 | Draw `fill.svg` through craft-svg (bounded parse, resvg) at the size needed | Sharp SVG pictures at any zoom and in exports |
| S3 | Map `PictureFill.svg` ↔ `asvg:svgBlip` in PPTX (craft-drawingml already reads and writes it) | SVG pictures survive a PPTX round trip; today they are dropped on save |
| S4 | `register_specs(fn() -> Vec<CommandSpec>)`: commands from other crates join the registry before it is built; a late call returns an error | Plug-ins and forks add commands that the palette, CLI, control channel and MCP all see |
| S5 | `ui-egui` extensions: extra task panes by `view.pane` id, items at the end of the selection's context menu, a per-frame hook | UI for plug-in commands without editing `ui-egui` |

Each change is small (see `edu/docs/SEAMS.md` in the fork for files and tests) and keeps
upstream's behaviour when nothing is registered.

## Related finding
PowerPoint saved SVG pictures without their PNG (`a:blip` with only `asvg:svgBlip`), and
craft-drawingml's `blip_fill` drops such a picture on read (reported to craft-libs separately).

## Questions for maintainers
1. Are S1–S3 welcome as one "SVG pictures" PR, and S4–S5 as an "extension points" RFC first?
2. Should S5 also cover canvas and slide-show overlays (needed for live content), or wait for a
   concrete use?
