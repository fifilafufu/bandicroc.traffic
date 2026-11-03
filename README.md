# Bandicroc Traffic

A relaxing, professional educational game for Windows 10/11 (PL/EN): on a real OpenStreetMap city or your own map you build roads and see where traffic jams form and why, learning the road hierarchy and traffic engineering jargon along the way. It is for school and university students interested in urban and transport planning, and for anyone curious about how city traffic works.

<!-- Screenshot: add the image here, e.g. ![Bandicroc Traffic](docs/images/screenshot.png) -->

## Current status

- Version 0.1.0, early development. A Windows installer of each tagged version is on the [Releases page](https://github.com/fifilafufu/bandicroc.traffic/releases).
- In progress: step C3, the Sandbox. Sub-step C3.3 (ramps merging on and leaving along a road, with an added lane) is built and waiting for its check.
- Next: C3.4 climbing ramps, C3.5 smooth curves, C3.6 interchange set, C3.7 bottom toolbar, then C4 OpenStreetMap roads in the new road model.
- MVP target: the beginning of June 2027. Details: [`docs/plan.md`](docs/plan.md).

## Features

**Built**

- Main screen: after start you choose City, Sandbox or Glossary (coming soon); the "Main screen" button in the top bar leads back to it.
- Top bar: City / Sandbox switch, country profile, theme (Auto, Light, Dark), PL/EN language without a restart, settings.
- Colour settings: Default, Deuteranopia, Protanopia and Tritanopia presets, custom colours per theme, level of service (LOS) legend. Colour is never the only cue.
- Poland country profile: road classes A, S, GP, G, Z, L, D with their values and sources, a "Reload" button.
- Term cards: every underlined word opens an explanation and related terms.
- Progress bar with cancel, and clear error messages in Polish and English.

**In progress**

- City map: open an `.osm.pbf` or `.osm` file, cosy map, click a road to see its road card (class and why, lanes, speed, capacity). Opening the same file again is fast thanks to the cache.
- Sandbox: draw roads, curves and roundabouts, bridges and tunnels, split and delete roads, undo/redo, attach to chosen lanes, ramps with a taper, snapping, a preview of the road being built.

**Planned features**

- Book (glossary by topic), level choice (Beginner, Student, Professional), the road guy who gives hints.
- Study mode with a quiz on terms and maths, a road hierarchy view.
- Painting zones and the study area, the four-step traffic model, V/C and LOS results with a time-of-day slider, flow particles.
- About 8 main puzzles, a project file with autosave, US road-class mode, an installer.

## Requirements

- Windows 10 or Windows 11, 64-bit.
- Microsoft Edge WebView2 Runtime (built into Windows 11, and usually present on an up-to-date Windows 10).
- To run from source:
  - Git;
  - Node.js 24 with npm 11 (tested with Node 24.22.0 and npm 11.19.1; Vite and Vitest need at least Node 22.12);
  - Rust stable with the MSVC toolchain (tested with Rust 1.99.1; Tauri 2 needs at least Rust 1.90);
  - Visual Studio Build Tools with the "Desktop development with C++" workload.
- Main libraries (installed automatically, see `package.json` and `Cargo.toml`): Tauri 2, React 19, MapLibre GL 6, deck.gl 9, i18next 26, Vite 8, Vitest 5, TypeScript 7.

## Installation

**Easiest: the installer.** Open the [Releases page](https://github.com/fifilafufu/bandicroc.traffic/releases), download `bandicroc.traffic_<version>_x64-setup.exe` from the newest release and run it. Nothing else needs to be installed (WebView2 is included). The installer isn't code-signed, so Windows SmartScreen may warn you: click **More info → Run anyway**.

**From source** (for development). Type the commands in PowerShell.

**1. Install the tools** (once per computer). Open a new PowerShell window afterwards.

```powershell
winget install --id Git.Git -e
```

```powershell
winget install --id OpenJS.NodeJS.LTS -e --version 24.22.0
```

```powershell
winget install --id Rustlang.Rustup -e
```

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

If WebView2 is missing (usually only on an older Windows 10):

```powershell
winget install --id Microsoft.EdgeWebView2Runtime -e
```

Check the versions:

```powershell
git --version; node --version; npm --version; rustc --version
```

**2. Get the project and its dependencies.** `npm ci` downloads the JavaScript packages, including the Tauri command line tool. The Rust packages download by themselves on the first run.

```powershell
git clone https://github.com/fifilafufu/bandicroc.traffic.git
```

```powershell
cd bandicroc.traffic
```

```powershell
npm ci
```

**3. Start the app.** The first start compiles the Rust part and can take several minutes. Later starts are fast.

```powershell
npm run tauri dev
```

Close the app by closing its window (or Ctrl+C in PowerShell).

**Second route: build the installer.** This makes an NSIS installer with the WebView2 offline installer: `target\release\bundle\nsis\bandicroc.traffic_0.1.0_x64-setup.exe` (about 210 MB). The first build downloads NSIS and the WebView2 installer.

```powershell
npm run tauri build
```

**Tests (optional):**

```powershell
npm test
```

```powershell
cargo test --workspace
```

## Usage

**Starting.** Run `npm run tauri dev` in the project folder. A window called "bandicroc.traffic" opens.

**A city file.** Download an OpenStreetMap extract as an `.osm.pbf` file:

- one city from BBBike: https://download.bbbike.org/osm/
- whole regions from Geofabrik: https://download.geofabrik.de/ (much larger files).

**City mode.**

1. In the top bar, choose "City".
2. Click "Open OSM file…" and choose an `.osm.pbf` (or `.osm`) file.
3. The status bar at the bottom shows the progress. You can cancel the import.
4. Drag the map with the mouse, zoom with the wheel or with the + and − buttons in the bottom right corner. The map does not rotate.
5. Click a road to see its road card: class and why it has that class, lanes, free-flow speed, capacity.
6. The "File: …" button in the top bar opens another file. On the next start the app opens the last file by itself.

In progress: the look of city roads. OSM roads move to the new road model in step C4.

**Sandbox mode.** In the top bar, choose "Sandbox". The tools panel is on the left:

- **Road:** click the start, then the end. Ending on another road makes a T-junction; crossing a road on the same level makes a crossroads.
- **Curve:** click the start, the bend point, then the end.
- **Roundabout:** click the centre. Roads on the same level that cross the ring join it. Set the radius in the panel (8–60 m).
- **Select:** click a road to change its class, lanes and level, or to delete it.
- **Split:** click a road to cut it in two.
- For a new road you set the class, the lanes in each direction (up to 6) and the level: Ground, Bridge or Tunnel.
- A one-way road meeting a road at a shallow angle from the right becomes a ramp. "Ramp taper (m)" sets the taper length.
- Snapping: Ends, Lanes, 15°, Parallel, Grid (5 m). Each one can be turned on or off.
- Undo, Redo, Clear all. If a road has more lanes than the regulation allows, a note appears, but nothing is blocked.
- The preview shows the road being built. It turns red, with the reason, if the road cannot be built.

In progress: climbing ramps, smooth curves, an interchange set, a bottom toolbar.

**Top bar.** From the left: the app name and the "Main screen" button (both lead back to the main screen), the City / Sandbox switch, the file button (City mode only, after a file is open), "Profile: Poland", the theme (Auto, Light, Dark), the language (PL, EN), the gear icon (settings).

**Settings.** Choose a colour preset (Default, Deuteranopia, Protanopia, Tritanopia) or your own colours, with the colour picker or a `#RRGGBB` code. Each theme has its own colours. "Reset" goes back to the preset colour.

**Country profile.** The "Profile: Poland" button shows the road classes with speeds, lanes, capacity and the sources of the values, and the rules that give OSM roads their class. Click a class code to open its term card. Only the Poland profile is available. The US profile is planned.

**Term cards.** Click an underlined word (or press Enter or Space on it). The card shows the explanation and related terms. Planned: the book with the glossary by topic, and study mode with a quiz.

## Controls and keyboard shortcuts

| Key or action | Where | What it does |
|---|---|---|
| Drag with the left button | map | moves the map |
| Mouse wheel, + and − buttons | map | zooms in and out |
| Click a road | City, Sandbox (Select) | shows the road and its settings |
| Esc | Sandbox | cancels the road being drawn, then clears the selection |
| Right-click | Sandbox | cancels the road being drawn |
| Ctrl+Z | Sandbox | undo |
| Ctrl+Y or Ctrl+Shift+Z | Sandbox | redo |
| Delete | Sandbox | deletes the selected road |
| Tab | Sandbox, at the end of a road with a different lane count | changes the alignment: left edge, centred, right edge |
| Hold Alt | Sandbox | turns snapping off for a moment |
| Enter or Space | underlined term | opens the term card |
| Esc | term card, settings, country profile, error dialog | closes the window |

## Where data is stored

All app folders are in `%LOCALAPPDATA%\com.bandicroc.traffic\`.

- **Settings and the Sandbox:** in the app's browser storage (WebView2) in `EBWebView\`. This holds the language, theme, colours, snapping switches, ramp taper, last OSM file and the roads drawn in the Sandbox. Deleting this folder deletes the settings and the Sandbox drawing. A project file with autosave is planned.
- **City cache:** `networks\*.network`, the road network built from the OSM file. It is safe to delete. It is rebuilt the next time you open the file.
- **Error log:** `logs\bandicroc.log`.
- **Fixed, read-only data in the project's `data\` folder:** the country profile `data\profiles\pl.json`, the glossary `data\glossary\terms.json`, the translations `data\i18n\pl.json` and `en.json`, and the JSON schemas that check them. The app does not change them.

## Project structure

```text
bandicroc.traffic/
├── crates/              Rust core, with no dependency on Tauri
│   ├── tm-roads/        the Sandbox road model and its geometry
│   ├── tm-osm/          OpenStreetMap import (.osm.pbf, .osm)
│   ├── tm-network/      road network: nodes, edges, links
│   ├── tm-roadgfx/      road surfaces and junction shapes for the city map
│   ├── tm-profile/      loading and checking country profiles
│   ├── tm-project/      city cache (later the project file)
│   ├── tm-jobs/         background jobs with progress and cancel
│   ├── tm-msg/          messages as keys for translation
│   ├── tm-core/         common entry point to the core
│   └── tm-assign/ tm-demand/ tm-diag/ tm-zones/   traffic model (planned)
├── src-tauri/           Tauri 2 app window and commands for the UI
├── ui/                  user interface: React, TypeScript, MapLibre, deck.gl
├── data/
│   ├── profiles/        country profile (pl.json) and its schema
│   ├── glossary/        PL/EN glossary of terms and its schema
│   └── i18n/            UI translations (pl.json, en.json)
├── docs/                plan, requirements, architecture, parameters, decisions
├── scripts/             desktop shortcut, launcher, preview bridge, instruction copies
├── osm/                 local OSM files for tests (not in Git)
├── SPEC.md              living spec of the project
├── CLAUDE.md            working rules (AGENTS.md and .github/ are copies)
├── Cargo.toml           Rust workspace
├── package.json         npm scripts and JavaScript dependencies
└── vite.config.ts       UI build (Vite)
```

## Limitations

Outside the MVP are, among others: transport modes other than the car, freight, junction delays and traffic signals, demand from population data, downloading cities from the internet, microsimulation, a road safety model, a road class parameter editor, very large cities, time pressure, countries other than Poland and the USA, and systems other than Windows. Full list: [`SPEC.md`](SPEC.md), section 4.

Today also: only the Poland profile works, the Sandbox has no project file yet, and there is no traffic model or results yet.

## Documentation

- [`SPEC.md`](SPEC.md): the living spec: what and for whom, screens, data, definition of done, what we don't do.
- [`docs/plan.md`](docs/plan.md): the step-by-step build plan, with a "You should see" test for every step.
- [`docs/requirements.md`](docs/requirements.md): all agreed requirements.
- [`docs/decisions.md`](docs/decisions.md): the decision log with reasons.
- [`CLAUDE.md`](CLAUDE.md): working rules for the project, running and testing.

## How to report bugs

Report a bug as an issue on GitHub: https://github.com/fifilafufu/bandicroc.traffic/issues. The repository is private for now; issues will be open once it is public. Describe what you did and what happened, and attach a screenshot and the file `%LOCALAPPDATA%\com.bandicroc.traffic\logs\bandicroc.log`.

## License

PolyForm Noncommercial 1.0.0, see [`LICENSE`](LICENSE).

---

Map data: © OpenStreetMap contributors (ODbL).
