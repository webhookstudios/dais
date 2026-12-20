<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/io.github.webhookstudios.Dais.png" width="128" height="128" alt="Dais icon: a teal tile with a presentation screen on a stand showing a bar chart">
</p>

<h1 align="center">Dais</h1>

<p align="center">
  <b>Make slides that look finished from the first click. A fast presentation app built in Rust by Webhook Studios.</b>
</p>

<p align="center">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-1D665D?style=flat-square&logo=rust&logoColor=white">
  <img alt="Runs on macOS, Windows, Linux, BSD and the web" src="https://img.shields.io/badge/runs%20on-macOS%20%C2%B7%20Windows%20%C2%B7%20Linux%20%C2%B7%20BSD%20%C2%B7%20Web-247268?style=flat-square">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-1D665D?style=flat-square">
  <img alt="Agent-drivable over MCP" src="https://img.shields.io/badge/agents-MCP%20%C2%B7%20CLI-247268?style=flat-square">
</p>

<p align="center">
  <a href="#the-sedge-interface">Interface</a> ·
  <a href="#what-dais-adds">What Dais adds</a> ·
  <a href="#designs-and-templates">Designs and templates</a> ·
  <a href="#what-works-today">Capabilities</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#for-agents-cli-and-mcp">For agents</a> ·
  <a href="#license-and-credits">License and credits</a>
</p>

<p align="center">
  <img src="docs/images/editor.png" width="860" alt="Dais editing the Northern Lights sample deck: the header bar, the icon rail on the left, the Home toolbar on top, slide thumbnails and the title slide in the Sedge design">
</p>

## The Sedge interface

Dais uses **Sedge**, the shared look of the Webhook Studios apps:

- **Header bar.** The main menu, the presentation's name with its save state (`Saved`, `Edited`, `Not saved`), Undo, Redo and Find, then Comments, Format, the theme swatch, Export and Present.
- **Icon rail.** One button per toolbar down the left edge: Home, Insert, Draw, Design, Transitions, Animations, Slide Show, Record, Review and View. When you select a shape, picture, table, chart, diagram or video, its own toolbar joins the rail below a divider. Templates and Help sit at the foot.
- **Toolbar on top.** The chosen toolbar's tools in one compact card above the slide, icon-first with names on hover.
- **Twelve themes.** Sedge, Birch, Blossom, Driftwood, Dusk, Ember, Lantern, Meadow, Midnight, Moss, Sky and Slate, each in light and dark, previewed as you hover them.
- **First-run setup.** Pick a theme, light or dark, the design and slide shape new decks start with, your name for comments and your units. `Change defaults…` in the main menu brings it back.
- **Built-in help.** Short, searchable articles and step-by-step guides.
- **An AI Assistant (optional).** Ask it to write notes, add slides or check accessibility; every change it proposes waits for Apply and undoes in one step. It works with Claude, other services or a model on your own computer, with your own key.

<p align="center">
  <img src="docs/images/start.png" width="860" alt="The Dais start screen: New presentation, Open, Add a template, the designs, your templates and starter decks">
</p>

## What Dais adds

Dais started from DeckCraft's presentation engine (its slides, file formats and commands) and is its own app on top. What you see and touch is new:

- **A new interface.** The Sedge header, icon rail and toolbar card replace the ribbon.
- **Ten designs of our own**, with their own background art, title and section slides.
- **Your templates folder.** Every deck saved in `Dais Templates` shows on the start screen, and flips through its slides as you point at it.
- **Record.** Record yourself presenting, camera and voice, one clip per slide.
- **Online video.** Paste a link: video files are downloaded into the deck, and YouTube and Vimeo videos play during the slide show.
- **Charts from your numbers.** Edit a chart's data in a grid, or fill it from cells of a spreadsheet file.
- **Picture-first menus.** Chart types, diagram layouts, decorative text and picture corrections are chosen from thumbnails.
- **Assistant.** Write notes, add slides or check accessibility, with your own key or a model on your own computer. Every change waits for Apply and undoes in one step.
- **Setup and Help.** A short welcome on first run, and searchable guides on the rail.
- **Shared themes.** Twelve themes, light and dark; pick one in Dais and every Webhook Studios app that follows it changes too.
- **Its own icons, app icon and installers** for Windows, Mac and Linux.

## Designs and templates

- **Ten designs of our own**, each with background art on its slide master and its own title and section slides: Sedge, Chalkboard, Ledger, Crayon Box, Archive, Easel, Boardroom, Summit, Nebula and Violet. Blank presentations stay plain.
- **Starter decks** for briefings, lessons, pitches, field notes and talks.
- **Your own templates.** Dais keeps a templates folder (`Dais Templates` in your Documents folder). Every `.pptx`, `.potx` or `.deckcraft` file saved there shows in the gallery; delete the file and it is gone. Rest the pointer on a template to flip through its slides. **Add a template** shows the folder and points to free template sites. Dais is not affiliated with those sites; their templates follow their own licenses.

<p align="center">
  <img src="docs/images/designs.png" width="860" alt="The Design toolbar showing Dais's designs as thumbnails over a process diagram slide">
</p>

## What works today

- **Make decks**: slide masters and eleven layouts, designs with color and font schemes, sections, notes, comments, headers and footers, custom slide sizes.
- **Draw**: 150+ preset shapes with adjust handles, connectors that stay glued, freeform, curve and scribble tools, merge shapes, gradient, picture and pattern fills, outlines with dashes and arrowheads, shadows, glow, soft edges and reflections.
- **Write**: in-place text editing with full font and paragraph formatting, bullets and numbering, columns, autofit, vertical text, fields and hyperlinks.
- **Add content**: pictures with crop and corrections, tables with styles, charts, diagrams, icons, equations, audio and video. Menus show each choice as a picture first: chart types, diagram layouts, decorative text styles and picture corrections.
- **Charts from your numbers**: edit a chart's data in a spreadsheet-style grid (right-click a chart), or make one from cells of a .xlsx, .xls, .ods or .csv file.
- **Online video**: paste a link to a video file and it is downloaded into the deck; a YouTube or Vimeo video plays on its slide during the slide show (with an internet connection).

<p align="center">
  <img src="docs/images/chart-data.png" width="860" alt="Edit Chart Data: a chart's numbers in a spreadsheet-style grid with column letters, row numbers and a live preview">
</p>
- **Present**: transitions, entrance, emphasis, exit and motion-path animations, full-screen slide show, presenter view, pen, rehearsed timings and media playback.
- **Exchange files**: open and save `.pptx`, `.potx` and `.ppsx`; open 97–2003 `.ppt`, `.pot` and `.pps` files; export PDF (slides, notes pages, handouts), PNG, JPEG, an animated GIF and outlines. AutoRecover keeps unsaved work.
- **Automate**: 200+ commands with undo, all scriptable from the CLI, a JSON control channel and an MCP server.

## Quick start

```sh
cargo run --release -p dais -- --sample
```

On Linux you need the ALSA, Wayland and X11 development packages (`libasound2-dev`, `libwayland-dev`, `libxkbcommon-dev`). Settings live in `~/.config/dais` (Linux), `~/Library/Application Support/Dais` (macOS) or `%APPDATA%\Dais` (Windows).

## For agents: CLI and MCP

Every action is a command with a stable id. The same registry drives the toolbars, keyboard shortcuts, command search, `dais-cli`, the JSON control channel and the MCP server.

```sh
dais-cli run --cmd 'file.new={"theme":"Nebula"}' --cmd 'slide.new={"layout":"title","title":"Launch night"}' --export title.png
dais-cli mcp --automation-read-root ~/Decks --automation-write-root ~/Decks
```

`file.userTemplates` lists the templates folder and `file.new {"file": path}` starts a deck from one. See [docs/mcp.md](docs/mcp.md) and [docs/control-protocol.md](docs/control-protocol.md).

## License and credits

Dais is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

Dais is built on **DeckCraft** by the ArtCraft Team and the DeckCraft contributors (MIT OR Apache-2.0). Their copyright notice is kept in [NOTICE](NOTICE), and every bundled asset is listed in [ATTRIBUTION.md](ATTRIBUTION.md). Dais is an independent project by Webhook Studios and is not affiliated with or endorsed by the ArtCraft Team.
