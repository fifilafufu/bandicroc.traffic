# bandicroc.traffic: Road Hierarchy Traffic Simulator

An educational Windows desktop app. Users learn **why road hierarchy matters** by seeing how network design causes or prevents congestion, using a real city imported from OpenStreetMap (test city: Poznań) and a proper four-step travel demand model.

**Priorities, in order:** (1) correct simulation, (2) educational value, (3) performance on weak hardware, (4) visuals.

**Goal (4 months, MVP by ~2027-02-19):** a bilingual (PL/EN) app with a vocabulary trainer that imports a city from `.osm.pbf`, runs the AM-peak car model, shows V/C and LOS, animates equilibrium flows with GPU particles, explains congestion (select-link, hierarchy diagnostics), lets users edit roads, zoning and buildings and recalculate in seconds, and ships as a Windows installer. It should look like a flat, top-down *Cities: Skylines II* with real traffic engineering maths underneath.

---

## Documentation map (read a file only when the step needs it)

| File | Holds | Read when |
|---|---|---|
| `docs/plan.md` | Full build plan: phases, weeks, every step's "You should see" test and "Built" notes, extras E1–E10, cut-line rule | starting or finishing a step |
| `docs/requirements.md` | All agreed requirements (audience, cities, profiles, model, editing, results, visual style, road appearance, colour accessibility) | a step touches that feature |
| `docs/architecture.md` | Tech stack, process/thread model, crate layout, data model, model pipeline, junctions, large cities, diagnostics, education layer, testing strategy, profile file contents | adding a crate, changing the pipeline or a subsystem |
| `docs/parameters.md` | Every model and drawing parameter with value, source and status (draft/verified/calibrated) | adding or changing any value |
| `docs/decisions.md` | Full decision log D1–D32 with reasons | making a decision (next: D33) or questioning an old one |
| `docs/road-graphics.md` | Design of the road mesh (`tm-roadgfx`), its drawing layer, base map smoothing, debugging, open points for 1.3b/1.3c | working on map drawing |
| `docs/open-items.md` | Open questions, assumptions, missing source documents | planning, or when a source/value is unclear |
| `data/glossary/terms.json` | Glossary (PL/EN, levels 1–5), validated by `glossary.schema.json` | adding terms for a new concept |
| `data/profiles/pl.json` | Poland profile (classes, speeds, capacities, OSM rules, LOS bounds, drawing values) | country-specific values |

Section numbers used in older text (§2 requirements, §3 architecture, §4.2–4.3 testing/profile, §5 parameters, §6 plan, §7 decisions, §8 open items) refer to these files.

---

## Working agreement (rules)

- **Small, testable steps, one feature at a time.** Each step in `docs/plan.md` has a "✅ You should see" line, which is the user's acceptance test. A step is done only when:
  1. its automated tests pass (`cargo test --workspace` for the core, `npm test` for the UI),
  2. the user has run the app and confirmed the "You should see" behaviour,
  3. the docs are updated (step status in `docs/plan.md` and "Current status" below, decisions in `docs/decisions.md`, values in `docs/parameters.md`),
  4. **everything the step adds works in both Polish and English** (UI strings, messages, explanations), with no missing keys,
  5. **every new concept the step introduces has a glossary entry in PL and EN** (term, short definition, level), so the vocabulary trainer grows with the app.
- **Bilingual support and the vocabulary trainer are core features**, never postponed to "later".
- Briefly explain key decisions when making them, and log them in `docs/decisions.md`.
- Never hardcode country-specific traffic engineering values in the core. They belong in a **profile file** (`data/profiles/<country>.json`).
- Every parameter used by the model or the map is listed in `docs/parameters.md` with its source and status.
- **No silent failures.** Errors become clear bilingual messages, never crashes or freezes.
- The user is not expected to write Rust. They run `cargo test` / `npm run tauri dev` and check results.
- **Before every commit, run `cargo test --workspace` and `npm test` on the files being committed** (not only earlier in the step), and commit only if both pass.
- **Undoing a test edit:** tell the user to undo their own edit (Ctrl+Z, or retype the value). Suggest `git checkout <file>` only when that file has no uncommitted work, since it restores the last commit and silently discards everything newer (this lost the 1.1 profile once; repaired in `ef82362`).

## Requirements in brief (details: `docs/requirements.md`)

- **Audience:** students first; the general public reach that level through the **vocabulary trainer**. **Fully bilingual PL/EN**, switchable without a restart.
- **Platform:** Windows 10/11 (Tauri), smooth on **low-end school laptops** (iGPU, 4–8 GB RAM); heavy work in background threads; no crashes, autosave.
- **Model:** four-step (generation by purpose, gravity distribution, mode choice, user-equilibrium assignment) with periods, external traffic, freight and junction delays; MVP = AM peak, cars, fixed car share per purpose. Recalculation after an edit in seconds.
- **Country profiles:** Poland first (classes A, S, GP, G, Z, L, D per *Warunki techniczne*), USA later; the core is profile-agnostic.
- **Colour accessibility (the user is partly colour-blind, teal/green):** every colour customisable with tested presets (Default, Deuteranopia, Protanopia, Tritanopia); never colour alone (width, dash pattern, numbers, letters).
- **Road appearance is very important:** flat city-builder look; one asphalt colour when zoomed in, class colours only at city scale; width from real lanes; thin kerb outline; Polish markings; smooth geometry; no artefacts (blobs, seams, spikes, outlines inside junctions); bridges drawn level by level; roundabouts as rings; lane editing in the MVP; turn lanes with E1.

## Architecture in brief (details: `docs/architecture.md`)

Tauri 2 shell · Rust core in pure crates (`crates/tm-*`, no Tauri dependency) · React + TypeScript + Vite UI · MapLibre (base map) + deck.gl (roads, custom layers) · no tile server, everything drawn from imported data · binary IPC for large arrays · one background job worker (`tm-jobs`) with progress, cancel and panic → message · messages from Rust as keys + parameters (`tm-msg`), translated in the UI · profiles/glossary/i18n as JSON + JSON Schema.

## Key decisions (one line each; full log: `docs/decisions.md`)

- D1 Rust core + Tauri 2 + React/MapLibre/deck.gl. D2 static macroscopic model; particles are only a visualisation.
- D3 Bi-conjugate Frank–Wolfe with warm start. D4 select-link by replaying FW steps. D5 junction delay on approaches (diagonalised). D6 centroid connectors only to L/D/Z.
- D11 MVP = Phases 0–7; everything else is an ordered extra. D12 fixed car share until mode choice (E2). D15 particles in the MVP.
- D13/D18 bilingual from the start: Rust message keys, automated key and hard-coded-text checks.
- D19/D21 colour palettes computed and tested for colour-vision deficiencies; customisable per theme.
- D25 profiles loaded and validated in Rust with bilingual field-level errors. D26/D28 OSM import and classification rules (official tag → road number → category → OSM type, lane upgrade, route continuity, ramps).
- D31 road graphics built in Rust as triangles (strokes, tapers, junction shapes, outward vectors) and drawn by a custom deck.gl layer; +1 week in Phase 1. D32 junction shapes per node with an independent shape check (Poznań: 0 failures); one asphalt colour in the detailed view.

## Conventions

- Rust: `cargo fmt` (120 columns, `rustfmt.toml`) and `clippy` clean. Core crates take no Tauri dependency and use no `unwrap()` on user data (return `Result` with typed errors).
- Units are explicit in names: `length_m`, `speed_kmh`, `time_s`, `flow_pcu_h`, `cap_pcu_h`.
- TS: strict mode. No string literals in the UI; everything goes through i18n keys (`data/i18n/pl.json`, `en.json`).

## How to run and test

- Prerequisites (verified 2026-10-20): Rust 1.99 (MSVC), VS Build Tools (C++), Node 24 / npm 11, WebView2, Git. Branch `main`; commit identity in the repo-local Git config.
- `npm install` once; `npm run tauri dev` runs the app with hot reload (Vite on port 1420 + Rust shell).
- **Desktop shortcut** "bandicroc.traffic (dev)": runs `scripts/dev-launch.ps1` with a hidden console; output in `target/dev-launch.log`; if the app is already running or the start fails, a PL/EN message box appears and the log opens. Recreate with `powershell -ExecutionPolicy Bypass -File scripts\create-desktop-shortcut.ps1`.
- Tests: `cargo test --workspace` (core), `npm test` (UI, Vitest: also i18n key parity, hard-coded text, palette and schema checks), `npx tsc --noEmit` (types), `cargo clippy --workspace --all-targets`.
- **Real-data test:** `osm/` (not in Git) holds `Poznan.osm.pbf` (BBBike, ODbL). `cargo test -p tm-osm --release -- --ignored --nocapture` imports it, prints stats and timing, checks A2/S5/S11 classes, builds the road mesh, **fails if any junction shape fails the shape check**, and writes `osm/Poznan.mesh.bin`, `Poznan.info.json`, `Poznan.basemap.json` for the browser preview (dev hook `window.__bandicroc.loadCity(mesh, info, baseMap)`, files from `/@fs/D:/.dev/bandicroc.traffic/osm/`).
- Junction debugging: `cargo run -p tm-osm --release --example junction -- osm/Poznan.osm.pbf <osm way id> [--all]`. Classification debugging: `--example inspect -- osm/Poznan.osm.pbf "<road name>"`.
- City cache: `%LOCALAPPDATA%\com.bandicroc.traffic\cache\networks\*.network` (safe to delete; bump `NETWORK_FORMAT_VERSION` in `tm-network` when the cached data changes).
- Log file: `%LOCALAPPDATA%\com.bandicroc.traffic\logs\bandicroc.log` (Rust and UI errors, panics with backtrace).
- `npm run tauri build`: NSIS installer with the WebView2 offline installer.
- Layout: root `Cargo.toml` = workspace (`src-tauri` + `crates/*`), dependencies and `tm-osm`/`tm-roadgfx` built with `opt-level = 2` in dev; root `package.json` + `vite.config.ts` build `ui/` into `dist/`; data in `data/` (profiles, i18n, glossary).

## Current status

- **Done (confirmed by the user):** Phase 0 (0.1–0.5), step 1.1 Poland profile.
- **Built and partly confirmed ("the import works"), committed with 1.3a:** step 1.2 offline OSM import + local cache + base map + classification fixes.
- **Current step: 1.3a Clean road surfaces** (user's road-appearance requirement; plan impact in `docs/plan.md`, D31). Second round done after the user's check: junction spike fixed (per-node shapes + shape check, Poznań 0 failures), one asphalt colour in the detailed view, roads flow into junctions, smoothed base map with metric river widths, stronger dark-mode kerb. All tests, clippy and the type check pass; checked in the browser preview. **Waiting for the user's check in the app window.**
- **Next:** 1.3b Polish road markings and roundabouts → 1.3c lane editing → 1.4 buildings and land use → 1.5 project file → 1.6 network checks → Phase 2 (assignment engine).
- **Timeline:** Phase 1 = weeks 3–5 of 18 on paper (17-week budget), covered by time gained before the planned start (2026-10-26); cut-line checks at the end of weeks 7, 10 and 14.
