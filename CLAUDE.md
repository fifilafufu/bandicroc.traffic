# bandicroc.traffic: Road Hierarchy Traffic Simulator

An educational Windows desktop app. Users learn **why road hierarchy matters** by seeing how network design causes or prevents congestion, using a real city imported from OpenStreetMap and a proper four-step travel demand model.

**Priorities, in order:** (1) correct simulation, (2) educational value, (3) performance on weak hardware, (4) visuals.

---

## 1. Working agreement (how we build this)

- **Small, testable steps, one feature at a time.** Each step in the build plan (§6) has a "✅ You should see" line, which is the user's acceptance test. A step is done only when:
  1. its automated tests pass (`cargo test` for the core, `npm test` for the UI where relevant),
  2. the user has run the app and confirmed the "You should see" behaviour,
  3. this file is updated (step status, any new decisions, any new or changed model parameters),
  4. **everything the step adds works in both Polish and English** (UI strings, messages, explanations), with no missing keys,
  5. **every new concept the step introduces has a glossary entry in PL and EN** (term, short definition, level), so the vocabulary trainer grows with the app.
- **Bilingual support and the vocabulary trainer are core features.** They are part of the minimum version and are never postponed to "later".
- Briefly explain key decisions when making them, and log them in §7 (Decision log).
- Never hardcode country-specific traffic engineering values in the core. They belong in a **profile file** (§4.3).
- Every parameter used by the model is listed in §5 with its source and status (`draft` / `verified` / `calibrated`).
- **No silent failures.** Errors become clear bilingual messages, never crashes or freezes.
- The user is not expected to write Rust. They run `cargo test` / `npm run tauri dev` and check results.
- **Before every commit, run `cargo test --workspace` and `npm test` on the files being committed** (not only earlier in the step), and commit only if both pass.
- **Undoing a test edit:** tell the user to undo their own edit (Ctrl+Z, or retype the value). Suggest `git checkout <file>` only when that file has no uncommitted work, since it restores the last commit and silently discards everything newer (this lost the 1.1 profile once; repaired in `ef82362`).

---

## 2. Requirements summary (agreed with the user)

### Audience and language
- **Students first** (transport and urban planning terminology: V/C, LOS, BPR, equilibrium, explained in place).
- **General public** reach the student level through a **vocabulary trainer**. This is a core feature, not an extra: terms are taught step by step, then unlocked in the main app.
- **Fully bilingual, Polish and English**, switchable at any time without a restart. This covers UI, explanations, glossary, profile names and error messages.

### Platform
- Windows 10 and Windows 11 desktop, packaged with Tauri.
- Must run smoothly on **low-end school laptops** (integrated GPU, 4–8 GB RAM, 2–4 cores).
- No crashes and no freezes: heavy work runs in background threads, errors are handled gracefully, the app autosaves, and the simulation core has automated tests.

### Cities
- Any city worldwide with OSM data, of any size. Poznań, Poland is the test city.
- Import: **online** (search a city or draw an area, download via Overpass) **or offline** (`.osm.pbf` file). Imported cities are cached locally, so the app works offline after the first import.
- Large cities adapt automatically: zones are aggregated and the lowest road classes are simplified to stay within a performance budget.

### Country profiles
- Road classification, capacities, speeds, access rules, OSM auto-classification rules, junction rules, trip rates, household sizes and so on are loaded from a profile file. **The core is profile-agnostic.**
- **Poland first:** classes A, S, GP, G, Z, L, D per *Warunki techniczne, jakim powinny odpowiadać drogi publiczne*.
- **USA later:** FHWA functional classification (Interstate, Other Freeways & Expressways, Other Principal Arterial, Minor Arterial, Major Collector, Minor Collector, Local).
- Users can edit road classes (in the app and in the profile).

### Simulation: four-step model
- **Periods:** full day split into **night, AM peak, midday, PM peak, evening**. Each period has its own demand (time-of-day factors per purpose) and its own equilibrium. There is a **time-of-day slider** and a **daily total (AADT-style) view**. AM peak is built first.
- **Trip generation** by purpose: home–work (HBW), home–shopping (HBShop), home–school (HBSch), home–other (HBO), non-home-based (NHB).
- **Trip distribution:** gravity model.
- **Mode choice:** car, public transport, walking, cycling.
- **Assignment:** user equilibrium for cars (with trucks as a second class, using PCE); frequency-based transit assignment.
- **External traffic:** external zones at boundary crossings of major roads, for inbound, outbound and through traffic.
- **Freight:** separate truck trip generation from industrial areas, logistics centres and raw-material sources (quarries, farms, forests, ports) to industry and to shops/commercial zones. Trucks are counted as PCE > 1.
- **Junctions:** link BPR delay plus **flow-dependent node delay** by junction type (§3.6). The design stays open for full turn-level delays later.
- **TAZs** are generated automatically from OSM buildings and land use.
- **Recalculation after an edit takes seconds, not minutes**, for a Poznań-sized city.

### Demand data
- Population and jobs are estimated from OSM (building footprint × levels × use). Optional calibration: **GUS** (Poland), **US Census / LEHD** (USA).
- **User-built neighbourhoods:** students place buildings on empty land and connect roads. Residents, jobs and trips are estimated from building type and size using standard values from the profile:
  - housing: dwellings per building type × average household size,
  - jobs: floor area per employee by use,
  - trips: ITE-style trip rates per dwelling or per m² by land use.
  - The app **shows residents, jobs and generated trips for each new building**.

### Editing
- Build, delete and reclassify roads and ramps.
- Zoning: residential, commercial, industrial, office.
- Junctions: place, change and upgrade any junction (e.g. signalised crossroads → roundabout). Show which junction types suit which road-class combinations.
- Public transport: edit OSM/GTFS lines and headways. Create new lines from scratch (draw the route along roads, place stops, pick a vehicle type (bus/tram/minibus) with its capacity, set the frequency per period). New lines enter mode choice and transit assignment, and the app shows mode shift and crowding (overcrowded or empty).

### Results and explanation
- Roads coloured by V/C and LOS. Click any road for its numbers.
- **LOS legend:** each letter with its colour and line style, a one-line description and the V/C range used in this model (from the country profile); clicking a letter opens its glossary entry. Terminology: "level of service (LOS)" in English, "poziom swobody ruchu (PSR)" in Polish.
- **Why is it congested?** Select-link analysis shows which OD flows use the road, and **hierarchy diagnostics** show whether traffic is on a road of the wrong class (through traffic on local roads, rat-running, short local trips loading expressways).
- **Flow particles:** a visualisation of equilibrium flows, **clearly labelled as such, not as vehicles**.
  - density ∝ assigned volume (per mode or class),
  - speed = congested link speed from BPR,
  - colour by **origin zone type** (default), or by **mode**, or by **trip purpose** (toggle),
  - GPU-rendered, quality setting low/medium/high caps the particle count, max 60 fps, paused when the window is minimised or unfocused.
- The architecture stays open for a real microsimulation later.

### Visual style
- Minimalist, flat, top-down 2D vector view. Calm, uncluttered.
- Off-white background; grey roads with width by class; buildings in pastel colours by use with soft drop shadows (more saturated than the particles).
- Particles are tiny and pastel, coloured by origin zone type: residential = green, commercial = blue, industrial = yellow, office = purple, external/through = grey.
- Editing mode: roads and ramps get black outlines, with node dots at vertices and junctions.
- V/C and LOS colours are **colour-blind safe** and readable on the pastel palette.
- **Dark mode** uses the same logic.

### Colour accessibility (user requirement; the user is partly colour-blind on the teal/green side)
- **All colours are customisable** in a Settings panel:
  - **Presets:** Default, Deuteranopia, Protanopia, Tritanopia. Each preset is computed and tested for its deficiency (`npm test`), in both light and dark themes.
  - **A colour picker for every colour category:** congestion levels (V/C, LOS), road classes, zones, particles by origin, particles by mode. Each category gets its picker in the step that first uses it (LOS in 0.4, road classes in 1.2, zones in 1.3, particles in 4.4). Each colour can be reset to the preset value.
- **Never rely on colour alone:** congestion is also shown by **line thickness and dash pattern** (lighter traffic = thinner, gapped lines; heavier = thicker, solid), and values are always readable as **numbers** (LOS letter and V/C on hover/click, legend with letters).
- Settings are **saved between sessions** and apply **instantly, without a restart**.

---

## 3. Architecture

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

---

## 4. Conventions

### 4.1 Code
- Rust: `cargo fmt` and `clippy` clean. Core crates take no Tauri dependency and use no `unwrap()` on user data (return `Result` with typed errors).
- Units are explicit in names: `length_m`, `speed_kmh`, `time_s`, `flow_pcu_h`, `cap_pcu_h`.
- TS: strict mode. No string literals in the UI; everything goes through i18n keys.

### 4.2 Testing strategy
- **Analytical cases:** two parallel routes with a known UE split; Braess network (UE and the paradox).
- **Benchmark:** Sioux Falls (published UE objective and link flows) for the road assignment.
- **Conservation tests:** totals in = totals out at every stage (trips generated = distributed = mode-split = assigned).
- **Regression:** Poznań fixture extract with snapshot of key totals and runtime.
- **Performance test:** Poznań AM peak full recalculation time, logged per step. Targets: ≤ 10 s full run and ≤ 3 s warm-start after a single edit, on a mid-range laptop. Re-check on a low-end machine at milestones.

### 4.3 Profile file (`data/profiles/<country>.json`)
Contains: road classes (key, PL/EN name, hierarchy rank, colour/width, lanes default, free-flow speed, capacity per lane, BPR α/β, allowed modes, truck access), OSM → class auto-classification rules (tags, ref patterns, `highway=*`, `ref` prefixes like `A`/`S`/`DK`, plus fallbacks), junction types and suitability matrix, minimum junction spacing per class, LOS thresholds, PCE values, trip rates by land use and purpose, household sizes, floor area per job, time-of-day factors, default headways and vehicle capacities, mode-choice parameters, glossary of country-specific terms.

### 4.4 Prerequisites (dev machine)
Rust (MSVC toolchain), Visual Studio Build Tools (C++ workload), Node.js LTS, WebView2 runtime (preinstalled on Win11).
Verified on the dev machine (2026-10-20): Rust 1.99.1, Node 24.22, npm 11.19, WebView2 155, Git 2.55. The repository uses branch `main`; the commit identity is set in the repo-local Git config.

### 4.5 Commands and layout (from step 0.1)
- `npm install`: install UI dependencies (once).
- `npm run tauri dev`: run the app with hot reload (Vite on port 1420 + Rust shell).
- **Desktop shortcut** "bandicroc.traffic (dev)": runs `scripts/dev-launch.ps1` with a hidden console. Output goes to `target/dev-launch.log`. If the app is already running, or the start fails, a PL/EN message box appears and the log opens. Recreate it with `powershell -ExecutionPolicy Bypass -File scripts\create-desktop-shortcut.ps1`.
- `cargo test --workspace`: core tests. `npm test`: UI tests (Vitest). `npx tsc --noEmit`: type check.
- `npm run tauri build`: NSIS installer (configured with the WebView2 offline installer).
- **Log file:** `%LOCALAPPDATA%\com.bandicroc.traffic\logs\bandicroc.log` (Rust and UI errors, panics with backtrace; 5 MB per file, 5 files kept). Dev-server output is in `target/dev-launch.log` when started from the shortcut.
- Layout: root `Cargo.toml` is the workspace (`src-tauri` + `crates/*`); root `package.json` + `vite.config.ts` build the UI from `ui/` into `dist/`. Dependencies are compiled with `opt-level = 2` in dev builds so simulations stay fast while developing.
- Icons in `src-tauri/icons/` are a placeholder (three roads of different width), generated with `npx tauri icon <png>`.

---

## 5. Model parameters (initial, all to be verified)

Status: `draft` = sensible literature default, not yet checked against the source; `verified` = checked against the cited source; `calibrated` = tuned to observed data.

| Parameter | Initial value | Source / note | Status |
|---|---|---|---|
| BPR function | `t = t0 · (1 + α (V/C)^β)` | Bureau of Public Roads (1964) | verified (form) |
| BPR α, β (default) | 0.15, 4 | BPR default; per-class overrides in profile | draft |
| Assignment convergence | relative gap ≤ 1e-4, max 200 iterations (preview: 1e-3) | common practice | draft |
| PCE truck (rigid / articulated) | 2.0 / 2.5 | HCM-style level-terrain values; check Polish guidelines | draft |
| PCE bus | 2.0 | | draft |
| LOS by V/C | Upper bounds, inclusive: A ≤ 0.60, B ≤ 0.70, C ≤ 0.80, D ≤ 0.90, E ≤ 1.00, F > 1.00 | simplified V/C-based scheme, in `data/profiles/pl.json` (`los.upperBounds`); check against Polish capacity guidelines in 1.1 | draft |
| Avg. household size (PL) | ~2.5 persons | GUS NSP 2021, verify exact value | draft |
| Floor area per employee | office ~20 m², retail ~40 m², school (per staff/pupil from profile), warehouse ~150 m², factory ~70 m² | planning norms, verify per source | draft |
| Trip rates | per purpose and land use, ITE-style | to be filled in step 3.3 (PL: KBR Poznań/Warszawa reports; US: ITE / NHTS) | todo |
| Fixed car share per purpose (MVP only) | per purpose, from the profile | KBR Poznań modal split; replaced by mode choice in E2 | todo |
| Gravity deterrence a, b | per purpose | to be fitted to target mean trip lengths | todo |
| Time-of-day factors | per purpose × 5 periods | KBR / NHTS | todo |
| Mode choice coefficients | time, wait, walk, cost, ASCs | literature defaults, ASCs calibrated to the Poznań modal split from the KBR | todo |
| PL design speed ("prędkość do projektowania"), km/h, rural / street | A 140/–, S 130/–, GP 110 (100 one carriageway)/70, G 100/60, Z 80/50, L 60/40, D 40/30 (+ allowed alternatives) | Dz.U. 2022 poz. 1518 § 13, GP rural per Dz.U. 2025 poz. 1352 (in force 22.10.2025); checked against the official text, guarded by `design_speeds_match_the_regulation` | verified |
| PL standard lanes per direction | A, S, GP 2; G, Z, L, D 1 | § 15 ust. 1 and 4 (standard cross-sections); OSM lane tags override | verified |
| PL standard class per administrative category | national → A/S/GP (GP for non-motorways), voivodeship → G, county → Z, municipal → L (D for residential streets via OSM type) | § 12 ust. 3; road number patterns (`^\d{1,2}$`, `^\d{3}$`, `^\d{4}[A-Z]$`, `^\d{6}[A-Z]$`) are a draft heuristic | verified (mapping) / draft (patterns) |
| PL connections of A and S | A ↔ A, S, GP, G; S ↔ A, S, GP, G, Z; always via interchange | § 57 ust. 1 | verified |
| PL free-flow speed, km/h, urban / rural | A 110/130, S 100/120, GP 60/100, G 50/90, Z 40/80, L 35/60, D 25/40 | legal limits (PoRD art. 20) and design speeds, lowered in towns for junctions/parking; OSM maxspeed overrides (1.2) | draft |
| PL lane capacity, pcu/h/lane, urban / rural | A 1900/2000, S 1800/1900, GP 1500/1700, G 1100/1400, Z 800/1200, L 600/900, D 400/600 | effective link capacity incl. typical junction effects (until E1); to check against "Metody oceny warunków ruchu i obliczania przepustowości" (2019) | draft |
| PL OSM classification | `highway:class:pl` tag → motorway/trunk by `ref` (A…/S…) → administrative category (tag or number) → OSM highway type (trunk/primary → GP, secondary → G, tertiary → Z, unclassified → L, residential/living_street → D) | OSM wiki + § 12; service, track, footway etc. are not in the car network | draft |

---

## 6. Build plan

Legend: ⬜ not started · 🟨 in progress · ✅ done. Each step lists **✅ You should see** (the user's acceptance test).

### 6.0 Time budget: 4 months (≈ 17 weeks, from 2026-10-26 to ~2027-02-19)

- **🎯 MVP = Phases 0–7**, which must be done within the 4 months. Weeks are planned estimates. Since flow particles moved into the MVP (D15), **there is no dedicated buffer week**; the cut-line rule below is the safety margin.
- **➕ Extras = Phases E1–E10**, built after the MVP in the order listed, as time allows.
- **Look and feel goal:** a flat, top-down *Cities: Skylines II*-like experience with pure traffic engineering maths underneath. Seeing traffic move matters, so the flow particles are part of the MVP.
- **What the MVP is:** a bilingual (PL/EN) app with a vocabulary trainer. It imports Poznań (or another city of similar size) from a `.osm.pbf` file and runs the AM-peak car model (generation → gravity distribution → fixed mode share → user-equilibrium assignment). It shows V/C and LOS, **animates the equilibrium flows with GPU particles**, and explains congestion with select-link and hierarchy diagnostics. Users can edit roads, zoning and buildings and recalculate in seconds. It ships as a Windows installer.
- **Mode share in the MVP:** person trips are turned into car trips with a **fixed car share per purpose from the profile**, until real mode choice arrives in E2. This is labelled in the UI.
- **Cut-line rule:** progress is checked at the end of weeks 6, 9 and 13. If the MVP is more than one week behind, these move to the extras in this order: (1) the particle colour toggles for mode and purpose (colouring by origin zone type stays), (2) step 6.2's user-placed buildings (zoning edits stay). Phase 5 (trainer + bilingual) and step 4.4 (particles) are never cut.

| Phase | Content | Weeks | Scope |
|---|---|---|---|
| 0 | Foundations + bilingual infrastructure | 1–2 | 🎯 MVP |
| 1 | Network and map (offline import) | 3–4 | 🎯 MVP |
| 2 | Assignment engine on known networks | 5–6 | 🎯 MVP |
| 3 | Zones and demand, AM-peak car model on Poznań | 7–9 | 🎯 MVP |
| 4 | Explanation + flow particles: select-link, hierarchy diagnostics, animated flows | 10–12 | 🎯 MVP |
| 5 | Vocabulary trainer + full bilingual completeness | 13–14 | 🎯 MVP |
| 6 | Editing: roads, zoning, user buildings | 15–16 | 🎯 MVP |
| 7 | MVP release: installer, low-end test, polish | 17 | 🎯 MVP |
| E1 | Junction types and node delay | — | ➕ Extra |
| E2 | Mode choice, walking, cycling, public transport | — | ➕ Extra |
| E3 | Road class parameter editor in the app | — | ➕ Extra |
| E4 | Time of day: five periods, slider, daily view | — | ➕ Extra |
| E5 | Freight | — | ➕ Extra |
| E6 | Online import (city search, Overpass) | — | ➕ Extra |
| E7 | Large-city adaptation | — | ➕ Extra |
| E8 | Guided scenarios | — | ➕ Extra |
| E9 | GUS calibration (PL) | — | ➕ Extra |
| E10 | USA profile + Census/LEHD | — | ➕ Extra |

The architecture (§3) is still designed for the full feature set. The extras plug in without rework (e.g. junction delay attaches to approach links, mode choice slots into the pipeline, periods reuse the AM machinery).

---

## 🎯 MVP (Phases 0–7)

### Phase 0: Foundations + bilingual infrastructure (weeks 1–2)
- ✅ **0.1 Scaffold.** Tauri 2 + Vite + React + TS, Rust workspace with empty crates, `npm run tauri dev`, `cargo test`.
  ✅ You should see: an off-white window titled *bandicroc.traffic* on Win10 and Win11; `cargo test` passes.
- ✅ **0.2 Bilingual infrastructure.** `react-i18next` with `data/i18n/pl.json` + `en.json`. Live language switch without a restart, remembered between sessions. Rust errors and explanations are returned as **message keys + parameters**, never as text (crate `tm-msg`). Number, date and unit formatting per language (e.g. `12 345,6` vs `12,345.6`; Polish does not group 4-digit numbers: `1234,5`). An **automated key check** (`npm test`) fails if any key is missing in either language or if the UI contains a hard-coded string.
  ✅ You should see: a PL/EN switch in the top bar that changes every visible text instantly; numbers change format; `npm test` fails if you delete one key from `pl.json`.
- ✅ **0.3 Theme and glossary skeleton.** Light/dark tokens, colour-blind-safe V/C palette preview. Glossary data format (§3.9) with ~10 seed terms in PL/EN. Underlined terms in the UI show a hover tooltip. Built: theme switch Auto/Light/Dark (remembered; Auto follows Windows), palette in `ui/src/theme/palette.ts` checked by `palette.test.ts`, glossary in `data/glossary/terms.json` (13 terms, levels 1–5) with JSON Schema, `<Term id="…">` component. Click-to-open-glossary comes with the glossary browser (5.1).
  ✅ You should see: switching light⇄dark changes everything instantly; hovering "V/C" shows a definition in the current language.
- ✅ **0.4 Colour settings and accessibility.** Settings panel (gear button) with colour presets Default / Deuteranopia / Protanopia / Tritanopia, a colour picker (plus hex field) and reset for every colour of the categories that exist so far (LOS A–F), "reset all", per-theme colours. Congestion is also encoded by line thickness and dash pattern; LOS letters are always shown with the colours. Saved between sessions, applied instantly. Later steps add their categories (road classes 1.2, zones 1.3, particles by origin and mode 4.4) to the same panel and tests.
  ✅ You should see: a gear button opens Settings; picking the Deuteranopia preset changes the congestion colours instantly; changing one colour with the picker updates the preview at once and survives a restart; "Reset" restores it; the preview shows A–F as lines that get thicker and more solid towards F, each labelled with its letter.
  **LOS legend (added at the user's request):** a legend titled "Level of service (LOS)" / "Poziom swobody ruchu (PSR)" lists each letter with its line style, a one-line description and the V/C range from the active country profile (`data/profiles/pl.json`, draft values), plus a note naming the profile. Clicking a letter opens its glossary entry (`los-a` … `los-f`), which shows the description, explanation, this model's V/C range and related terms. Clicking any underlined term also opens its entry. The legend is reused on the map in 2.3.
  ✅ You should also see: the legend on the main card in both languages; clicking "D" opens "Level of service D (LOS D)" with "In this model: V/C 0.80–0.90"; related terms navigate between entries; Escape closes the entry (and only the entry when Settings is open behind it).
- ✅ **0.5 Background jobs and error handling.** Job queue, progress events, cancellation, panic → bilingual message, logging to a file. Built: crate `tm-jobs` (worker thread, throttled progress, cancel tokens, supersede, `catch_unwind`), Tauri `job` events, status-bar progress with Cancel, error dialog (expected failures in plain language; crashes add the log folder), React error boundary, uncaught UI errors logged; dev-only demo buttons (10 s job, failing job, crashing job).
  ✅ You should see: a demo 10 s job with a progress bar; the UI stays smooth while it runs, Cancel works, and a deliberately failing job shows a friendly error (in the current language) instead of crashing.

### Phase 1: Network and map (weeks 3–4)
- ✅ **1.1 Poland profile.** Schema + `pl.json` (classes A…D with PL/EN names, speeds, capacities, OSM rules) with values checked against the WT regulation; validation errors are readable and bilingual.
  ✅ You should see: a "Profile" panel listing the Polish classes with their parameters in both languages; breaking the JSON gives a clear error naming the field.
  Built: crate `tm-profile` (typed profile, unknown fields rejected, semantic validation, bilingual errors with field paths, OSM classifier with patterns compiled once), full `data/profiles/pl.json` with per-group status and sources, Tauri `get_profile` / `reload_profile` (dev reads `data/profiles/pl.json` directly, release reads the bundled resource; a broken profile keeps the last good one), "Profil: Polska" button and panel (classes with verified/draft badges, connections, categories, OSM rules in words, sources), glossary entries for the 7 classes, design speed, road category and interchange.
- 🟨 **1.2 Offline OSM import (.pbf) of roads + local cache.** Directed graph, lanes, oneway, maxspeed, classification via profile rules. Road class colours (defaults from the profile) join the colour settings and presets.
  ✅ You should see: Poznań roads drawn grey, width by class; road class colours editable in Settings; clicking a road shows class, lanes, speed, capacity and OSM id; motorway A2 and S5/S11 are classed A/S; a second open is faster (cache).
- ⬜ **1.3 Buildings and land use.** Pastel buildings by use with soft shadows; land use areas. Zone colours (residential, commercial, industrial, office) join the colour settings and presets.
  ✅ You should see: the calm, flat style from §2; dark mode works too; zone colours editable in Settings and covered by the colour-blind presets.
- ⬜ **1.4 Project file, autosave, undo/redo baseline.**
  ✅ You should see: kill the app during work, reopen, and the project is restored.
- ⬜ **1.5 Network cleaning and checks.** Degree-2 collapse, island detection, connectivity report.
  ✅ You should see: a report "N links, M nodes, K disconnected fragments" with fragments highlighted.

### Phase 2: Assignment engine on known networks (weeks 5–6)
- ⬜ **2.1 CSR graph + parallel Dijkstra + tests.**
  ✅ You should see: `cargo test` passes, including shortest-path tests on hand-made networks.
- ⬜ **2.2 BPR + Bi-conjugate Frank–Wolfe**, validated on the two-route case, Braess and Sioux Falls.
  ✅ You should see: `cargo test` passes with Sioux Falls within tolerance of the published UE; a built-in **Braess demo** in the app showing that adding a road increases travel time.
- ⬜ **2.3 Results display.** V/C and LOS colouring plus the thickness/dash encoding from 0.4, click-for-numbers, hover labels with LOS letter and V/C, legend.
  ✅ You should see: Sioux Falls / Braess coloured by V/C with a readable, colour-blind-safe legend in PL and EN; congestion also visible in greyscale (thickness and dashes); hovering a link shows its V/C as a number.

### Phase 3: Zones and demand, AM-peak car model on Poznań (weeks 7–9)
- ⬜ **3.1 TAZ generation + centroid connectors** (connect to L/D/Z, never directly to A/S/GP).
  ✅ You should see: zone outlines over Poznań; click a zone for its area and land-use mix.
- ⬜ **3.2 Population and jobs from buildings.**
  ✅ You should see: zone residents and jobs; the city total is within a plausible range of Poznań's real population (shown alongside for comparison).
- ⬜ **3.3 Trip generation by purpose** (trip rates filled into the profile), then a **fixed car share** per purpose.
  ✅ You should see: productions/attractions per zone and purpose; a totals panel (trips per resident, car trips).
- ⬜ **3.4 Gravity distribution** + trip length distribution chart.
  ✅ You should see: mean trip length per purpose; desire lines from a selected zone.
- ⬜ **3.5 External zones** at boundary crossings (inbound/outbound/through).
  ✅ You should see: external zone markers on A2, S5, S11 and the main DK/DW roads, with their volumes.
- ⬜ **3.6 Car assignment on Poznań (AM peak).**
  ✅ You should see: Poznań coloured by V/C with known bottlenecks plausibly congested; run time shown.
- ⬜ **3.7 Performance on Poznań.** Measure and tune to the targets in §4.2.
  ✅ You should see: full run ≤ 10 s, warm start ≤ 3 s on a mid-range laptop; times shown in the app.

### Phase 4: Explanation + flow particles (weeks 10–12)
- ⬜ **4.1 Select-link analysis.**
  ✅ You should see: click a congested road → panel with top OD flows, desire lines, purpose/origin shares.
- ⬜ **4.2 Hierarchy diagnostics + explanation text** (message keys, PL/EN).
  ✅ You should see: a congested local street flagged "through traffic / rat-running" with an explanation sentence in the current language; switching language translates it instantly.
- ⬜ **4.3 Terms in results.** Every number and label in the results panels (V/C, LOS, BPR, free-flow speed, equilibrium, select-link…) is a glossary-linked term.
  ✅ You should see: hover any results term for a definition, click it to open the glossary entry.
- ⬜ **4.4 Flow particles** (custom deck.gl layer, positions animated in the vertex shader; quality setting low/medium/high caps the particle count; 60 fps cap; paused when minimised or unfocused). Strictly data-driven: density ∝ assigned volume, speed = congested BPR speed. Colour by **origin zone type** (default), with toggles for **mode** and **trip purpose** (in the MVP, modes are car and external/through; E2/E5 add the rest). A visible label says "visualisation of equilibrium flows, not individual vehicles" (PL/EN, glossary-linked). Particle colours by origin and by mode join the colour settings and presets.
  ✅ You should see: Poznań alive with tiny pastel particles; busy roads denser, congested roads visibly slower; particles from industrial areas yellow, residential green, through traffic grey; smooth on "high" on a laptop iGPU; CPU usage drops to ~0 when minimised; after an edit and recalc the particles follow the new flows.

### Phase 5: Vocabulary trainer + full bilingual completeness (weeks 13–14), core and never cut
- ⬜ **5.1 Glossary content.** ~60 terms in 5 levels (basic → road hierarchy → capacity and delay → demand modelling → assignment). Each has PL/EN term, short and long definition, formula where relevant, related terms and a "show me on the map" link. Polish terms follow official usage (WT, Polish traffic engineering textbooks). Already in the data (step 0.4): "level of service (LOS)" / "poziom swobody ruchu (PSR)" and one entry per level LOS/PSR A–F; the trainer must include them.
  ✅ You should see: a glossary browser with search, levels and filters in both languages; "show me on the map" zooms to an example (e.g. a GP road, a congested link).
- ⬜ **5.2 Vocabulary trainer v1.** Flashcards with spaced repetition (Leitner boxes), multiple-choice quizzes, per-level progress stored locally, works in PL or EN (and PL↔EN term pairs as an option).
  ✅ You should see: start level 1, answer cards, close the app, reopen, and progress plus the next due cards are kept.
- ⬜ **5.3 Map quizzes + unlocking.** Questions on the real map ("which road is wrong class?", "click a collector road", "which link has V/C > 1?"). Learned terms are marked "unlocked" in the main app. A **beginner mode** in the main app shows plain-language labels for terms not yet learned.
  ✅ You should see: answer a map quiz on Poznań; after finishing level 2, road-hierarchy terms appear as normal terms instead of plain-language hints.
- ⬜ **5.4 Bilingual completeness audit.** Every screen, error message, explanation, profile name, glossary entry and the installer checked in both languages. Text fits in both (Polish is often longer). A terminology list keeps translations consistent.
  ✅ You should see: a click-through of every screen in PL and then EN with no English left in PL mode (or vice versa), no cut-off text, and `npm test` key check green.

### Phase 6: Editing (weeks 15–16)
- ⬜ **6.1 Road editing** (build/delete/reclassify, ramps, outlines and node dots in edit mode) + incremental warm-start recalc.
  ✅ You should see: delete a Warta bridge → within seconds traffic reroutes and the panel explains where it went; undo restores it.
- ⬜ **6.2 Zoning and user-placed buildings** with residents/jobs/trips shown per building.
  ✅ You should see: build a housing estate on empty land, connect it only with a local road, and watch that road fail; add a collector and see the improvement.

### Phase 7: MVP release (week 17)
- ⬜ **7.1 Installer** (NSIS/MSI with WebView2 offline installer, PL/EN installer language).
  ✅ You should see: install on a clean Win10 machine without internet; the app starts in the system language.
- ⬜ **7.2 Low-end test and polish.** Test on a low-end laptop, fix performance and usability issues, and write a short PL/EN user guide.
  ✅ You should see: the whole MVP flow (import → run → explain → edit → trainer) runs smoothly on a low-end laptop.

---

## ➕ Extras (after the MVP, in this order, as time allows)

Each extra follows the same rules as the MVP: tested, bilingual, with glossary terms for new concepts.

### E1: Junctions
- ⬜ **E1.1 Junction detection and type inference** from OSM and road classes.
  ✅ You should see: junction icons by type; click one for its type, control and legs, and whether it was inferred or tagged.
- ⬜ **E1.2 Node delay models per type** (diagonalised), with unit tests per formula.
  ✅ You should see: junction delay in the road info panel; congested signalised junctions visible as delay hotspots.
- ⬜ **E1.3 Junction editing + suitability matrix.**
  ✅ You should see: replace a signalised crossroads with a roundabout → recalc → changed delays; an unsuitable junction for its class pair is flagged.

### E2: Other modes
- ⬜ **E2.1 Walk and bike networks + skims.**
- ⬜ **E2.2 Transit network:** OSM routes + optional GTFS (Poznań ZTM) + headway editing.
  ✅ You should see: tram and bus lines with stops; headway per period editable.
- ⬜ **E2.3 Mode choice + feedback loop** (replaces the fixed car share).
  ✅ You should see: a modal split panel; making transit faster lowers car volumes.
- ⬜ **E2.4 Transit assignment** (optimal strategies) + crowding display.
  ✅ You should see: line loads and an overcrowded/empty indication per segment.
- ⬜ **E2.5 User-created lines** (draw route, stops, vehicle type, frequency per period).
  ✅ You should see: a new tram line → number of people switching from car, and its load profile.

### E3: Road class parameter editor
- ⬜ **E3.1 Road class editor in the app** (edit class parameters such as capacity, speed and BPR α/β, saved as a profile override). Reclassifying individual roads is already in MVP step 6.1.
  ✅ You should see: change the capacity of class G and see the results update.

### E4: Time of day
- ⬜ **E4.1 Five periods** with ToD factors per purpose; per-period assignment (parallel where memory allows).
- ⬜ **E4.2 Time-of-day slider** and daily AADT view.
  ✅ You should see: slide from night to PM peak and watch congestion build and fade; a daily total view.

### E5: Freight
- ⬜ **E5.1 Freight generation/attraction** (industry, logistics, quarries, farms, forests, ports → industry and commercial), truck matrix, PCE, truck access rules, multi-class assignment.
  ✅ You should see: a truck layer; truck share per road; trucks avoiding roads closed to them; a logistics park on a local road causes visible problems.

### E6: Online import
- ⬜ **E6.1 City search (Nominatim), draw an area, Overpass download** into the same cache as 1.2.
  ✅ You should see: type "Poznań", download, close the app, disconnect the internet, reopen — the city loads from the cache.

### E7: Large cities
- ⬜ **E7.1 Large-city adaptation** (§3.7).
  ✅ You should see: a large test city (e.g. Warsaw) imports with a simplification notice and still runs.

### E8–E10: Scenarios, calibration, countries
- ⬜ **E8 Guided scenarios** (Braess, bridge closure, ring road, estate without collector).
- ⬜ **E9 GUS calibration (PL)** for population/jobs.
- ⬜ **E10 USA profile** (FHWA classes, HCM junctions) + Census/LEHD option.
  ✅ You should see: import a US city with correct FHWA classes; switch profile without code changes.

### Later (kept open, not planned yet)
Turn-level junction delays · origin-based assignment (TAPAS) · crowding feedback in transit assignment · microsimulation engine via the `TrafficEngine` trait · more country profiles.

---

## 7. Decision log

| # | Decision | Reason |
|---|---|---|
| D1 | Rust simulation core in pure crates + Tauri 2 + TS/React + MapLibre/deck.gl | Speed for "seconds" recalculation, testability, light footprint for low-end PCs; keeps the user's preferred UI stack. |
| D2 | Static macroscopic model; particles are a data-driven visualisation only | Correct and fast four-step results; particles clearly labelled; microsim possible later via a trait. |
| D3 | Bi-conjugate Frank–Wolfe first, warm start; TAPAS later if needed | Simple, robust, low memory; warm start gives fast recalc after edits. |
| D4 | Select-link via replay of recorded FW steps | Exact for the computed solution, no path storage needed. |
| D5 | Node delay attached to approaches, diagonalisation | Supports all junction types at low cost; keeps the door open to turn-level delays. |
| D6 | Centroid connectors only to L/D/Z | Realistic loading. Zones must not inject traffic directly onto arterials or expressways, or hierarchy effects get distorted. |
| D7 | SQLite project file with an edit log | Crash-safe autosave, undo/redo, compare with the imported base. |
| D8 | JSON + JSON Schema for profiles, glossary and i18n | Editable, validated, shared by Rust and TS. |
| D9 | Five periods with their own demand and equilibrium; AM built first | Peak congestion stays visible; daily view is derived. |
| D10 | No online tile server; everything is drawn from imported data | Offline school use, consistent calm style. |
| D11 | 4-month MVP = Phases 0–7: AM-peak car model, explanations, editing, vocabulary trainer, full PL/EN, installer. Everything else is an ordered extra (E1–E10). | Fits ~16 weeks plus a week of buffer while keeping the core teaching loop (see congestion → understand why → edit → see the effect) complete. Trainer and bilingual support are core by the user's requirement. |
| D12 | Fixed car share per purpose (from the profile) until mode choice (E2) | Lets the MVP produce realistic car volumes without the transit network; clearly labelled in the UI. |
| D13 | Bilingual from step 0.2 on: message keys from Rust, automated missing-key check, every step done in PL+EN | Adding a second language late is expensive and error-prone; building it in from the start costs little. |
| D14 | Glossary grows with every step; trainer UI and content completed in Phase 5 | Terms are written while the concept is fresh; the trainer has real content and map examples to use when built. |
| D15 | Flow particles moved into the MVP (step 4.4); in-app road class parameter editor moved to extras (E3). The buffer week is used for this. | User's goal: it should feel like a flat, top-down Cities: Skylines II with real traffic engineering maths underneath, so seeing traffic move matters. Reclassifying individual roads stays in the MVP (6.1). |
| D16 | Tauri **2** (latest 2.x), not Tauri 3 (alpha only as of 2026-10); React 19, Vite 8, TypeScript 7, Vitest 5; Rust edition 2024 | Stable major versions for school deployment; Tauri 3 can be evaluated once it is stable. |
| D18 | i18n mechanics: Rust returns `tm_msg::Message` (key + params typed `num`/`text`/`key`), translated in `ui/src/i18n/message.ts`; `fallbackLng: false` so a missing key shows as the raw key instead of silently using the other language; English is British (`en-GB` formats, "colour"); language choice is saved in WebView `localStorage` (a per-user convenience, falls back to the system language). `npm test` checks: same keys and placeholders in both files, no empty texts, every `Message::new("…")` / `t("…")` / `msg("…")` key exists in both, and no hard-coded visible text in `.tsx` (JSX text, text attributes) via a Babel AST scan. | Missing translations are caught by tests, not by users; numbers re-format and core messages re-translate instantly on a language switch. |
| D19 | Colour palette rules, enforced by `npm test`: LOS colours have ≥ 3:1 contrast with the background (WCAG 2.1 non-text), body and muted text ≥ 4.5:1, and every pair of LOS colours differs by CIE76 ΔE ≥ 10 under normal vision and simulated protanopia, deuteranopia and tritanopia (Machado et al. 2009). Lightness changes steadily A→F (darker in light mode, brighter in dark mode), so the order survives any colour vision deficiency. Light: #1294D0 #078487 #766803 #783601 #740113 #261869; dark: #0B77A8 #039599 #B29E16 #FC9C4E #FFB4A7 #FFD0E8. | A first hue-based palette failed for deuteranopia (ΔE 1.3); computing and testing the palette makes the colour-blind-safe requirement verifiable instead of assumed. |
| D20 | Glossary format: `data/glossary/terms.json` validated by `glossary.schema.json` (Ajv in `npm test`): id, level 1–5, term/abbr/short/long/formula as {pl, en}, related ids, optional demo. Polish terms follow Polish practice (PSR for LOS, E for pcu, rejon komunikacyjny for TAZ, model czterostadiowy). Rich text in translations uses `<Trans>` with named tags (e.g. `<los>PSR</los>`) mapped to `<Term>`; tests check that tags match between languages and every `<Term id>` exists. | One bilingual source for tooltips now and for the glossary browser and trainer later. |
| D21 | Colour customisation (user requirement, §2 "Colour accessibility"): data colours live in `ui/src/theme/presets.ts` as categories (LOS now; road classes, zones, particles added in their steps) × presets (default, deuteranopia, protanopia, tritanopia) × theme. Colour-blind presets were found by searching hue paths with fixed lightness steps: deuteranopia/protanopia go blue → violet → magenta → red/brown with **no green or teal**; tritanopia goes green → olive → orange → red. `npm test` requires, per preset and theme: ≥ 3:1 contrast, lightness steadily changing A→F, ΔE ≥ 15 under normal vision and the target deficiency, and better separation than the default preset for that deficiency (this caught a first protanopia palette that was worse than the default). Custom colours are stored per theme on top of the preset; switching preset keeps them, "Reset" removes them. Congestion also uses line width (×1.0 → ×3.1, each step ≥ 1.2×) and dash pattern (dotted A → solid D–F) from `theme/encoding.ts`; error states use a dashed border, ⚠ and text, never colour alone. | The user is partly colour-blind (teal/green); presets give a safe starting point, pickers cover personal needs, and redundant encoding means no information depends on colour. |
| D25 | Country profiles are loaded and validated in Rust (`tm-profile`): serde types with `deny_unknown_fields` (typos are errors), `serde_path_to_error` for field paths, and semantic checks (class references, unique keys/ranks, positive values, increasing LOS bounds, valid patterns, known sources). Errors are `Message`s with dedicated keys (missing/unknown field, wrong value, syntax with line/column…) so they translate fully instead of passing serde's English text through. The JSON Schema stays for editor support and is checked by `npm test`. Each parameter group carries `status` (verified/draft/calibrated), sources and a PL/EN note, shown as badges in the profile panel. The OSM category tag name lives in the profile (`osmClassification.categoryTag`), not in code. In dev the profile is read from the project folder so "Reload" shows edits immediately; a failed reload keeps the last good profile. | Country values stay out of code and are traceable to sources; editing mistakes give a precise bilingual message; students see which numbers come from the law and which are model assumptions. |
| D24 | Background jobs: `tm-jobs` (no Tauri dependency) runs jobs one at a time on a named `sim-worker` thread; a job gets a `JobContext` with `progress()` (throttled to one event per 50 ms, the final 100% always sent) and `check_cancelled()`; `submit(kind, supersede, …)` with `supersede` cancels queued and running jobs of the same kind (a newer edit replaces an older calculation). Outcomes: `completed` (summary `Message`), `cancelled`, `failed` (expected problem, `Message`), `crashed` (panic caught by `catch_unwind`, reported as `error.internal`, details logged; the worker keeps running). Large results go into shared app state, not into events. Logging via `tauri-plugin-log` to one file for Rust and UI, with a panic hook that logs location and backtrace; a React error boundary and window error handlers cover the UI. Error dialogs mark errors with ⚠, a dashed border and text, not colour. | Heavy work never blocks the UI; nothing fails silently; one log file makes bug reports from school PCs possible. Tested by 7 runner tests (progress order, throttling, cancel, failure, panic recovery, supersede, event shape), stable over 15 repeated runs. |
| D23 | LOS legend and glossary entries: V/C ranges come from the country profile (`data/profiles/pl.json`, started now with only `los`; step 1.1 extends it and moves loading into Rust `tm-profile`). Bounds are inclusive upper limits checked from A upwards, so V/C = 1.00 is E and anything above is F. Each level has its own glossary entry with `losLevel`, whose short definition is the legend's one-line description (one bilingual source). Glossary entries open in a dialog from legend letters and from any `<Term>` click; Escape closes only the topmost dialog and focus returns to the opener. | Keeps country values out of code, gives students the meaning of each letter in place, and builds trainer content at the same time. |
| D22 | App preferences (language, theme, colours) are stored in WebView `localStorage` and parsed defensively (invalid or corrupted data falls back to defaults, never crashes). Revisit in step 1.4: move them to a settings file in the app data folder via Rust, which also allows fixing the dark-mode start-up flash. | Persistent and simple now; a Rust-side settings file is more robust and is needed anyway with the project file. |
| D17 | Content Security Policy left at `null` in 0.1; a strict CSP (allowing MapLibre's blob workers) is set in step 1.2 when the map arrives | The policy depends on what the map libraries need; setting it with the map avoids guessing now. |

## 8. Open items / assumptions to confirm later
- Source documents for Polish values: WT (Dz.U. 2022 poz. 1518) ✅ read and applied in 1.1 (with the 2025 amendment). Still needed: the Polish capacity method ("Metody oceny warunków ruchu i obliczania przepustowości", 2019, Tom I/II, and MOP for junctions) to verify lane capacities, and KBR Poznań (trip rates, modal split, ToD) for step 3.3. If the user can provide these PDFs, values can move from draft to verified.
- OSM ramps (`*_link`) currently take the class of their own rule (e.g. motorway_link without a number → A); step 1.2 should re-assign each ramp to the class of the road it serves.
- Minimum supported hardware to test on (exact school laptop model, if available).
- Whether the vocabulary trainer progress is per Windows user or per named student profile (default: per Windows user).
- Terminology list (for 5.4), first entries: flow unit PL "E/h" (pojazdy umowne) ↔ EN "pcu/h"; LOS ↔ PSR (poziom swobody ruchu); V/C ↔ stopień obciążenia (X = Q/C); TAZ ↔ rejon komunikacyjny (RK). To verify against Polish capacity guidelines and textbooks in 5.4.
- Dark-mode start-up flash: the Tauri window is created with the off-white background (`tauri.conf.json`), so dark-mode users may see a brief light flash before the page paints. Fix later by setting the window background from the saved theme on the Rust side before the window is shown.

## 9. Current status
Planning complete, with the MVP scope set (D11, D15). Phase 0 ✅ (steps 0.1–0.5 confirmed by the user). Step 1.1 ✅ (panel, PL/EN and glossary links confirmed by the user; the broken-profile error path is covered by 20 Rust tests but was not reported as tried in the app). Current step: **1.2 Offline OSM import** (in progress). MVP deadline ≈ 2027-02-19.
