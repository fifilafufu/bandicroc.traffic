# Architecture

Moved from CLAUDE.md §3 (and §4.2–4.3). Read when a step adds a crate, changes the pipeline, or touches junctions, diagnostics or the education layer.

### 3.1 Tech stack (decision: the user's preferred stack, plus a Rust core)

| Layer | Choice | Why |
|---|---|---|
| Shell | **Tauri 2** | Much lighter than Electron (RAM and disk), which matters for school laptops. Uses the system WebView2 on Win10/11. |
| Simulation core | **Rust** (workspace of plain crates, no Tauri dependency) | Equilibrium assignment on 40–80k links × ~1000 zones × 5 periods in seconds needs native speed and multi-threading (`rayon`). Pure crates are unit-testable with `cargo test` and reusable for a future microsim or CLI. |
| UI | **TypeScript + React + Vite** | Mature ecosystem, and `react-i18next` for live PL/EN switching. Small state store (Zustand). |
| Map | **MapLibre GL JS** (camera, base style, labels) + **deck.gl** (data layers, interleaved via `MapboxOverlay`) | Matches the user's preference. Everything is drawn from our own imported data, so **no online tile server is needed** and it works offline. |
| Particles | Custom deck.gl layer, **animated in the vertex shader** (positions computed on the GPU from link geometry + time) | The CPU does no per-frame work, so it is smooth on integrated GPUs. |
| OSM parsing | Rust `osmpbf` (offline .pbf) + Overpass API (online) + Nominatim (city search) | Both import paths produce the same intermediate format. |
| GTFS | Rust `gtfs-structures` | Frequencies per period from real timetables. |
| Project storage | **SQLite** (`rusqlite`), one file per project | Transactional autosave, crash-safe, edit log for undo/redo. |
| Profiles, glossary, translations | **JSON + JSON Schema** validation | Human-editable, validated on load with clear error messages. Shared by Rust and TS. |
| Tests | `cargo test` (core, with analytical and benchmark networks), Vitest (UI logic) | |

**Considered and rejected**
- *All-TypeScript core in Web Workers:* simpler (one language), but 3–10× slower, and memory per matrix is harder to control. That puts the "seconds" target and low-end PCs at risk.
- *Electron:* heavier on RAM and disk; no benefit for us.
- *Native Rust UI (egui/Bevy):* weaker text, i18n and map tooling; much more custom work for the visuals.

**Windows 10 note:** older Win10 installs may lack WebView2. The installer embeds the **WebView2 offline installer** so school machines without internet still work. If WebGL2 is unavailable (very old GPU drivers), the app shows a clear message instead of a blank map.

### 3.2 Process and thread model

```
┌─────────────── WebView2 (UI thread) ────────────────┐
│ React UI · MapLibre + deck.gl · i18n · glossary     │
│ Never runs heavy computation.                       │
└──────────────▲──────────────────────┬───────────────┘
   events: progress, results ready   │ commands (Tauri IPC)
   binary buffers (Float32Array)      │
┌──────────────┴──────────────────────▼───────────────┐
│ src-tauri (app crate): command handlers, job queue  │
│  • one background "sim worker" thread + rayon pool  │
│  • cancellation tokens, panic catching → error msg  │
│  • autosave to SQLite                               │
└──────────────┬──────────────────────────────────────┘
               │ plain Rust API (no Tauri types)
┌──────────────▼──────────────────────────────────────┐
│ Core crates (see 3.3)                               │
└─────────────────────────────────────────────────────┘
```

- Big arrays (link volumes, speeds, geometry) go to the UI as **raw binary IPC responses**, not JSON.
- Every long job reports progress and can be cancelled. A newer edit cancels an older running calculation.
- `catch_unwind` around every job. A failure becomes a user-facing message ("Assignment did not converge…", "OSM file has no roads in this area…") plus a log entry. It never crashes the app.
- The UI caps the rate at 60 fps and pauses on `visibilitychange` / blur / minimise.

### 3.3 Rust workspace layout (planned)

```
crates/
  tm-profile/   profile schema, loading, validation (PL, US)
  tm-osm/       OSM import (.pbf + Overpass) → raw features; classification via profile rules
  tm-network/   directed road graph (CSR), links, nodes, junctions, simplification, topology checks
  tm-zones/     TAZ generation, centroid connectors, external zones, land use, pop/jobs estimation
  tm-demand/    trip generation, distribution (gravity), mode choice, time-of-day, freight
  tm-assign/    road UE (multi-class: car, truck), node delays, select-link, transit assignment
  tm-transit/   transit network (OSM routes, GTFS, user lines), headways, vehicle types
  tm-diag/      hierarchy diagnostics, explanation generation (keys, not text, for i18n)
  tm-project/   SQLite project file, edit log, undo/redo, autosave, city cache
  tm-core/      façade: Scenario → run pipeline → Results; warm-start, incremental recalc
  tm-msg/       translatable messages (key + typed params: num / text / key), used by every crate
  tm-jobs/      background job runner: worker thread, progress events, cancellation, panic → message
  tm-roads/     clean road system (D36): road model (centrelines of lines and arcs, lanes, class, level),
                Sandbox edits (stateless: model + edit → model), generated surfaces, junctions, markings,
                bridge lift and geometry checks; mesh format BCR5 shared with the map layers
  tm-roadgfx/   road graphics from raw OSM geometry (paused by D36, replaced in C4)
src-tauri/      Tauri app: commands, job queue, IPC
ui/             React + MapLibre + deck.gl front end
data/
  profiles/     pl.json, us.json (+ JSON Schema)
  i18n/         pl.json, en.json (UI strings)
  glossary/     terms (PL/EN), levels, quiz items, links to map demos
tests/fixtures/ tiny OSM extracts, Braess, Sioux Falls, two-route analytic cases
```

**Extensibility hook for microsimulation:** `tm-core` defines a `TrafficEngine` trait (`run(scenario, period) -> LinkResults`). Static equilibrium is the first implementation. A microsim engine can be added later without touching the UI or demand code.

### 3.4 Data model (key entities)

- **Node:** id, position, junction (type, control, legs, turn bans, inferred/explicit flag).
- **Link** (directed): from/to node, geometry, length, road class (profile key), lanes, free-flow speed, capacity (pcu/h), allowed modes (car/truck/bus/bike/walk), OSM source id, user-edited flag.
- **Zone:** polygon, type mix (residential/commercial/industrial/office/…), population, jobs by sector, school places, retail floor area, centroid, connectors. Also **external zones** at boundary crossings.
- **Building:** footprint, levels, use, estimated dwellings/residents/jobs (OSM or user-placed).
- **Transit line:** mode/vehicle type, capacity, route (link sequence), stops, headway per period.
- **Scenario** = network + zones + transit + profile overrides + parameters. Edits are stored as an **edit log** on top of the imported base, which gives undo/redo, a "compare with base" view, and autosave.

### 3.5 Model pipeline (per period)

1. **Generation:** productions and attractions per zone and purpose, from profile trip rates × (dwellings, residents, jobs by sector, floor area, school places). Balanced per purpose. Freight generation and attraction come separately from industrial/logistics/raw-material zones.
2. **Distribution:** gravity model. HBW is **doubly constrained** (Furness/IPF), the other purposes are **singly constrained** (production). Deterrence function `f(c) = c^a · e^(b·c)` per purpose, where `c` is the mode-choice logsum or the generalised car cost.
3. **Mode choice:** multinomial logit (nested logit is an option later) with utilities from skims: in-vehicle time, wait, walk/access, transfers, cost, distance (bike/walk). Alternative-specific constants are calibrated to a target modal split.
4. **Time of day:** daily purpose matrices × period factors (and direction factors) → period OD matrices.
5. **Assignment:**
   - **Road:** multi-class (car, truck in PCE) static user equilibrium, **Bi-conjugate Frank–Wolfe** first (simple, robust, low memory). Convergence uses relative gap (target 1e-4, tunable). **Warm start** from the previous solution after edits. An origin-based algorithm (Algorithm B / TAPAS) is a later upgrade if more speed is needed.
   - **Transit:** frequency-based **optimal strategies** (Spiess & Florian), with crowding as an output first and as feedback later.
6. **Feedback:** congested skims → distribution and mode choice, with averaging of the OD matrices (MSA), a few loops until the matrices are stable.

**Flow decomposition for colouring:** during assignment we also track link flows split by origin zone type, mode/class and purpose. Frank–Wolfe combines all-or-nothing loads linearly, so the extra vectors are updated with the same step size. This is cheap: ~5–15 extra float vectors.

**Select-link:** we record the Frank–Wolfe step sizes. On a select-link request we **replay** the iterations, tracking which ODs load the chosen link. This is exact for the computed solution and only runs on demand.

### 3.6 Junctions

- **Types:** T, crossroads, multi-leg, staggered; uncontrolled, priority (give way/stop), all-way stop, signalised; roundabouts (single-lane, multi-lane, turbo, mini); grade-separated (diamond, cloverleaf, partial cloverleaf, trumpet, directional) plus on/off ramps and merges.
- **Model:** delay is attached to each **incoming approach link** as a function of approach flow and conflicting flow, using a per-type formula (HCM-style; Polish methods where they exist, e.g. the GDDKiA/MIiR capacity guidelines). Conflicting flows make costs non-separable, so we use **diagonalisation** (cross-flows fixed within an iteration, updated between iterations). Grade-separated interchanges are modelled as ramps and merges (links with their own capacities), not node delay.
- **Inference:** use OSM tags (`highway=traffic_signals`, `junction=roundabout`, `stop`, `give_way`, turn restriction relations) where present. Otherwise infer from the road classes meeting (rules in the profile).
- **Teaching:** the profile holds a **suitability matrix** (road class pair → allowed/recommended/discouraged junction types, minimum junction spacing per class). The UI flags violations.
- Turn-level delays (a full turn graph) can be added later. The approach-based design keeps the data needed for it (turn bans and legs are stored).

### 3.7 Large-city adaptation

Performance budget (initial, tune in step 3.7): ≤ ~1,000 internal zones, ≤ ~80k directed links in the assignment graph. If an import exceeds this:
1. Collapse degree-2 nodes (pure geometry nodes) — this is always done.
2. Remove the lowest classes (D, then L) from the assignment graph. They become part of the zone and are reached via connectors, but stay visible on the map.
3. Aggregate zones (merge neighbours with similar land use) to the zone budget.
The app shows a notice saying what was simplified and why. That notice is itself a teaching point.

Memory: never keep all purpose × mode × period matrices at once. Store daily matrices per purpose and build period/mode matrices on the fly. Use `f32` throughout.

### 3.8 Hierarchy diagnostics ("why is this road congested?")

For a selected link, report:
- V/C, LOS, free-flow vs congested speed, volume by class (car/truck/transit vehicles), and junction delay.
- **Select-link:** top OD pairs and zones, desire lines on the map, and share by purpose and origin type.
- **Wrong-class flags** (thresholds in the profile):
  - **Through traffic on local roads (L/D):** a high share of flow whose origin and destination are both outside the road's catchment, i.e. rat-running.
  - **Hierarchy skipping:** paths that step down a class and back up (e.g. GP → L → GP) to avoid a congested junction.
  - **Short local trips on A/S:** a high share of very short trips loading an expressway.
  - **Connectivity mismatches:** a class connected to a class two or more levels away (e.g. D directly onto GP), or a junction type unsuitable for the class pair.
- An explanation sentence is generated from **message keys + parameters** (translated in the UI), e.g. *"62% of traffic on this local street is passing through. Neither its origin nor its destination is nearby. A missing link in the collector network (Z) is the likely cause."*

### 3.9 Education layer

- **Glossary** (PL/EN): each term has a short definition, a longer explanation, a formula where relevant, a "show me on the map" demo link, a difficulty level and related terms.
- **Vocabulary trainer:** levels (basic → road hierarchy → capacity and delay → demand modelling → assignment), flashcards with spaced repetition (Leitner boxes), quizzes (multiple choice, match the term to the picture, "which road is wrong class?" on a real map). Progress is stored locally.
- Terms in the main UI are underlined. Hover shows the definition, click opens the glossary.
- **Guided scenarios** (later): e.g. Braess paradox, "close a bridge", "add a ring road", "build a housing estate without a collector".

## Testing strategy and profile file

### 4.2 Testing strategy
- **Analytical cases:** two parallel routes with a known UE split; Braess network (UE and the paradox).
- **Benchmark:** Sioux Falls (published UE objective and link flows) for the road assignment.
- **Conservation tests:** totals in = totals out at every stage (trips generated = distributed = mode-split = assigned).
- **Regression:** Poznań fixture extract with snapshot of key totals and runtime.
- **Performance test:** Poznań AM peak full recalculation time, logged per step. Targets: ≤ 10 s full run and ≤ 3 s warm-start after a single edit, on a mid-range laptop. Re-check on a low-end machine at milestones.

### 4.3 Profile file (`data/profiles/<country>.json`)
Contains: road classes (key, PL/EN name, hierarchy rank, colour/width, lanes default, free-flow speed, capacity per lane, BPR α/β, allowed modes, truck access), OSM → class auto-classification rules (tags, ref patterns, `highway=*`, `ref` prefixes like `A`/`S`/`DK`, plus fallbacks), junction types and suitability matrix, minimum junction spacing per class, LOS thresholds, PCE values, trip rates by land use and purpose, household sizes, floor area per job, time-of-day factors, default headways and vehicle capacities, mode-choice parameters, glossary of country-specific terms.

## Code conventions and dev environment (full notes)

### 4.1 Code
- Rust: `cargo fmt` (120 columns, `rustfmt.toml`) and `clippy` clean. Core crates take no Tauri dependency and use no `unwrap()` on user data (return `Result` with typed errors).
- Units are explicit in names: `length_m`, `speed_kmh`, `time_s`, `flow_pcu_h`, `cap_pcu_h`.
- TS: strict mode. No string literals in the UI; everything goes through i18n keys.


### 4.4 Prerequisites (dev machine)
Rust (MSVC toolchain), Visual Studio Build Tools (C++ workload), Node.js LTS, WebView2 runtime (preinstalled on Win11).
Verified on the dev machine (2026-10-20): Rust 1.99.1, Node 24.22, npm 11.19, WebView2 155, Git 2.55. The repository uses branch `main`; the commit identity is set in the repo-local Git config.

### 4.5 Commands and layout (from step 0.1)
- `npm install`: install UI dependencies (once).
- `npm run tauri dev`: run the app with hot reload (Vite on port 1420 + Rust shell).
- **Desktop shortcut** "bandicroc.traffic (dev)": runs `scripts/dev-launch.ps1` with a hidden console. Output goes to `target/dev-launch.log`. If the app is already running, or the start fails, a PL/EN message box appears and the log opens. Recreate it with `powershell -ExecutionPolicy Bypass -File scripts\create-desktop-shortcut.ps1`.
- `cargo test --workspace`: core tests. `npm test`: UI tests (Vitest). `npx tsc --noEmit`: type check.
- **OSM test data:** `osm/` (not in Git) holds `Poznan.osm.pbf` (BBBike extract, ODbL). `cargo test -p tm-osm --release -- --ignored --nocapture` imports it, prints stats and timing, checks A2/S5/S11 classes, builds the road mesh and **fails if any junction shape fails the shape check** (spike, corner off its kerb, fold-over), and writes `osm/Poznan.mesh.bin`, `Poznan.info.json` and `Poznan.basemap.json` for checking the map in the browser preview (dev hook `window.__bandicroc.loadCity(mesh, info, baseMap)`, files fetched from `/@fs/D:/.dev/bandicroc.traffic/osm/`). Junction debugging: `cargo run -p tm-osm --release --example junction -- osm/Poznan.osm.pbf <osm way id> [--all]` prints the roads and junction shapes around a way (and with `--all` every failing junction in the city).
- **City cache:** `%LOCALAPPDATA%\com.bandicroc.traffic\cache\networks\*.network` (safe to delete; rebuilt on the next open).
- `npm run tauri build`: NSIS installer (configured with the WebView2 offline installer).
- **Log file:** `%LOCALAPPDATA%\com.bandicroc.traffic\logs\bandicroc.log` (Rust and UI errors, panics with backtrace; 5 MB per file, 5 files kept). Dev-server output is in `target/dev-launch.log` when started from the shortcut.
- Layout: root `Cargo.toml` is the workspace (`src-tauri` + `crates/*`); root `package.json` + `vite.config.ts` build the UI from `ui/` into `dist/`. Dependencies are compiled with `opt-level = 2` in dev builds so simulations stay fast while developing.
- Icons in `src-tauri/icons/` are a placeholder (three roads of different width), generated with `npx tauri icon <png>`.
