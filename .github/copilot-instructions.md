<!-- Generated from CLAUDE.md by scripts/sync-agent-instructions.mjs. Edit CLAUDE.md, not this file. -->

# bandicroc.traffic: Road Hierarchy Traffic Simulator

A relaxing, professional educational game for Windows (D33). You learn traffic engineering jargon as you play: import a city from OpenStreetMap (test city: Poznań) or build your own, paint zones, build and change roads, and see whether your corrections fix the traffic and **why**. Teaching the road hierarchy (road classes) is a main goal.

**Priorities, in order:** (1) learning content (clickable terms and formulas, glossary by topic behind a book icon, the road guy who only reacts when clicked, study quiz), (2) looks (a cosy, pretty top-down map), (3) simulation (the real four-step model, simple and readable). The simulation must still be correct maths and smooth on weak hardware; the core loop (paint zones → calculate → see the jam → fix it → see why) is never cut.

**Goal (MVP by the beginning of June 2027; the plan uses 32 plan weeks to ~2027-03-03, the rest is buffer, D42):** a bilingual (PL/EN) game with Polish and US road-class modes: a cosy map from any `.osm.pbf`, level choice (Beginner/Student/Professional), a glossary and study quiz (terms + formula maths), road and zone editing on a user-drawn study area, a four-step car model (fixed trips per painted zone, gravity, fixed car share, BPR user equilibrium), V/C and LOS with explanations, flow particles, about eight main puzzles, then a free sandbox; shipped as a Windows installer.

---

## Documentation map (read a file only when the step needs it)

| File | Holds | Read when |
|---|---|---|
| `README.md` | Install and usage guide for new users (English): requirements, installation, controls, where data is stored. Update it at the end of every phase, and in the same step whenever install or run steps, requirements or data locations change | a phase is finished, or the install steps change |
| `SPEC.md` | Living spec (English), one page: what and for whom, screens and stored data, definition of done, what we don't do. Update it when a screen, stored field, MVP goal or cut changes | planning, or the project's scope changes |
| `docs/plan.md` | Build plan (re-planned in D33): vision, phases C/L/V/B/S/G, every step's "You should see" test and "Built" notes, extras, cut rule | starting or finishing a step |
| `docs/requirements.md` | All agreed requirements (audience, cities, profiles, model, editing, results, visual style, road appearance, colour accessibility) | a step touches that feature |
| `docs/architecture.md` | Tech stack, process/thread model, crate layout, data model, model pipeline, junctions, large cities, diagnostics, education layer, testing strategy, profile file contents | adding a crate, changing the pipeline or a subsystem |
| `docs/parameters.md` | Every model and drawing parameter with value, source and status (draft/verified/calibrated) | adding or changing any value |
| `docs/decisions.md` | Full decision log D1–D47 with reasons | making a decision (next: D48) or questioning an old one |
| `docs/road-graphics.md` | Design of the road mesh (`tm-roadgfx`), its drawing layer, base map smoothing, debugging, open points for 1.3b/1.3c (the new road system `tm-roads` is described in its crate docs and `docs/plan.md` C2) | working on map drawing |
| `docs/open-items.md` | Open questions, assumptions, missing source documents | planning, or when a source/value is unclear |
| `data/glossary/terms.json` | Glossary (PL/EN, levels 1–5), validated by `glossary.schema.json` | adding terms for a new concept |
| `data/profiles/pl.json` | Poland profile (classes, speeds, capacities, OSM rules, LOS bounds, drawing values) | country-specific values |

Section numbers used in older text (§2 requirements, §3 architecture, §4.2–4.3 testing/profile, §5 parameters, §6 plan, §7 decisions, §8 open items) refer to these files.

---

## Working agreement (rules)

- **Small, testable steps, one feature at a time.** Each step in `docs/plan.md` has a "✅ You should see" line, which is the user's acceptance test. A step is done only when:
  1. its automated tests pass (`cargo test --workspace` for the core, `npm test` for the UI),
  2. the user has run the app and confirmed the "You should see" behaviour,
  3. the docs are updated (step status in `docs/plan.md` and "Current status" below, decisions in `docs/decisions.md`, values in `docs/parameters.md`, the status line in `SPEC.md`; if the step changes how to install or run the app, its requirements or where data is stored, also `README.md`),
     and **at the end of every phase** (C, L, V, B, S, G) `README.md` is brought up to date: current status, features (built / in progress / planned), usage, controls, limitations,
  4. **everything the step adds works in both Polish and English** (UI strings, messages, explanations), with no missing keys,
  5. **every new concept the step introduces has a glossary entry in PL and EN** (term, short definition, level), so the vocabulary trainer grows with the app.
- **Bilingual support and the vocabulary trainer are core features**, never postponed to "later".
- **Project documents are in English only** (`README.md`, `SPEC.md`, `docs/`, this file); the app itself, its messages and the glossary stay fully PL/EN (D46). Polish names of places, streets and regulations stay as they are.
- Briefly explain key decisions when making them, and log them in `docs/decisions.md`.
- Never hardcode country-specific traffic engineering values in the core. They belong in a **profile file** (`data/profiles/<country>.json`).
- Every parameter used by the model or the map is listed in `docs/parameters.md` with its source and status.
- **No silent failures.** Errors become clear bilingual messages, never crashes or freezes.
- The user is not expected to write Rust. They run `cargo test` / `npm run tauri dev` and check results.
- **Before every commit, run `cargo test --workspace` and `npm test` on the files being committed** (not only earlier in the step), and commit only if both pass.
- **Undoing a test edit:** tell the user to undo their own edit (Ctrl+Z, or retype the value). Suggest `git checkout <file>` only when that file has no uncommitted work, since it restores the last commit and silently discards everything newer (this lost the 1.1 profile once; repaired in `ef82362`).

## Requirements in brief (details: `docs/requirements.md`)

- **Audience:** everyone, professional in tone; the user picks Beginner/Student/Professional, and the main puzzles teach real professional jargon. **Fully bilingual PL/EN**, switchable without a restart.
- **Learning layer:** clickable terms and formulas (explanation, connected terms, simple picture); book icon → glossary by topic; the road guy gives hints only when clicked, never pops up; opening either never resets the map; study quiz mixing term and maths questions.
- **Platform:** Windows 10/11 (Tauri), smooth on **low-end school laptops** (iGPU, 4–8 GB RAM); heavy work in background threads; no crashes, autosave.
- **Model (MVP):** four-step on a user-drawn study area: painted zones generate fixed trips per zone type, gravity distribution, fixed car share, BPR user-equilibrium assignment; particles show flows; colours **and numbers** explain congestion. Five periods of the day (night, AM peak, midday, PM peak, evening) with a time slider (D39). Mode choice, freight, junction delay, building-based demand are extras. Recalculation in seconds.
- **Country profiles:** Poland (classes A, S, GP, G, Z, L, D per *Warunki techniczne*) and USA (FHWA classes) both in the MVP; the core is profile-agnostic.
- **Colour accessibility (the user is partly colour-blind, teal/green):** every colour customisable with tested presets (Default, Deuteranopia, Protanopia, Tritanopia); never colour alone (width, dash pattern, numbers, letters).
- **Looks (cosy map, built first):** warm, pretty, flat top-down; grey asphalt (one colour when zoomed in, class colours only at city scale); width from real lanes; thin kerb outline; markings white in PL mode, yellow centre + white lane/edge lines in US mode; sidewalks on residential roads; generalised geometry that keeps the real shape; roundabouts as best-fit circles or ellipses; no artefacts (blobs, seams, spikes, outlines inside junctions); bridges drawn level by level; lane editing in the MVP.

## Architecture in brief (details: `docs/architecture.md`)

Tauri 2 shell · Rust core in pure crates (`crates/tm-*`, no Tauri dependency) · React + TypeScript + Vite UI · MapLibre (base map) + deck.gl (roads, custom layers) · no tile server, everything drawn from imported data · binary IPC for large arrays · one background job worker (`tm-jobs`) with progress, cancel and panic → message · messages from Rust as keys + parameters (`tm-msg`), translated in the UI · profiles/glossary/i18n as JSON + JSON Schema.

## Key decisions (one line each; full log: `docs/decisions.md`)

- D1 Rust core + Tauri 2 + React/MapLibre/deck.gl. D2 static macroscopic model; particles are only a visualisation.
- D3 Bi-conjugate Frank–Wolfe with warm start. D4 select-link by replaying FW steps. D5 junction delay on approaches (diagonalised). D6 centroid connectors only to L/D/Z.
- D11 MVP = Phases 0–7; everything else is an ordered extra. D12 fixed car share until mode choice (E2). D15 particles in the MVP.
- D13/D18 bilingual from the start: Rust message keys, automated key and hard-coded-text checks.
- D19/D21 colour palettes computed and tested for colour-vision deficiencies; customisable per theme.
- D25 profiles loaded and validated in Rust with bilingual field-level errors. D26/D28 OSM import and classification rules (official tag → road number → category → OSM type, lane upgrade, route continuity, ramps).
- D35 road consistency: real levels only, lane rule with turn lanes, common join points, geometry checks.
- D34 road geometry: spines through junctions, one lane width, design-value tapers without bulges, centreline within 1.5 m of OSM, fitted roundabouts, profile-driven markings, bridge shadows (format BCR5).
- D33 re-plan: relaxing professional learning game; learning → looks → simulation; cosy map first; painted zones + study area; US mode in the MVP; many model features moved to extras.
- D37 regulation cross-sections and markings (PL WT 2022, Dz.U. 2019 poz. 2311 annex 2), lane limits as warnings, tidying for robust junctions.
- D36 road system first: a clean road model (`tm-roads`) checked in a Sandbox, OSM roads converted into it later (C4); edits are stateless (model + edit → model).
- D46 project documents in English only; the app stays PL/EN.
- D45 the app opens on a main screen (City, Sandbox, Glossary coming soon); the dev launcher allows one launch at a time.
- D43 ramps: one-way roads meeting a road at under 30° on the right of its traffic join or leave it along an added lane (WR-D-32-2 lengths in the profile), built from lane-level connections.
- D42 deadline: beginning of June 2027; ramps (acceleration/deceleration lanes), climbing ramps, smooth curves and an interchange set come before the toolbar (C3.3–C3.6); templates are extra E10.
- D41 joining roads of different widths: left / centred / right (pointer side or Tab); edge-aligned = the narrower road is a lane-level branch, whichever came first; the step is an open lane end.
- D40 road shape fixes: all-lanes pick = plain join; branches turn on one arc; ordinary forks meet in a kerb point (gores only on A/S/GP); side roads turned to ≥ 60° at junctions.
- D39 time of day in the MVP: five periods with their own demand and equilibrium, a slider and a whole-day view (new step S3b).
- D38 lane-level connections: a road can continue some lanes of a road end; clean splits/merges with P-21 gores and island noses; snapping by kind (Alt off); the drawing preview is the real result from Rust (ghost, red with the reason).
- D31 road graphics built in Rust as triangles (strokes, tapers, junction shapes, outward vectors) and drawn by a custom deck.gl layer; +1 week in Phase 1. D32 junction shapes per node with an independent shape check (Poznań: 0 failures); one asphalt colour in the detailed view.

## Conventions

- Rust: `cargo fmt` (120 columns, `rustfmt.toml`) and `clippy` clean. Core crates take no Tauri dependency and use no `unwrap()` on user data (return `Result` with typed errors).
- Units are explicit in names: `length_m`, `speed_kmh`, `time_s`, `flow_pcu_h`, `cap_pcu_h`.
- TS: strict mode. No string literals in the UI; everything goes through i18n keys (`data/i18n/pl.json`, `en.json`).

## How to run and test

- Prerequisites (verified 2026-10-20): Rust 1.99 (MSVC), VS Build Tools (C++), Node 24 / npm 11, WebView2, Git. Branch `main`; commit identity in the repo-local Git config.
- `npm ci` once (installs the exact versions in `package-lock.json`; `npm install` only when adding a package); `npm run tauri dev` runs the app with hot reload (Vite on port 1420 + Rust shell).
- **Desktop shortcut** "bandicroc.traffic (dev)": runs `scripts/dev-launch.ps1` with a hidden console; output in `target/dev-launch.log`; before starting it frees port 1420 (a leftover Vite/bandicroc dev server is stopped; anything else holding the port is named in a PL/EN message); if the app is already running or the start fails, a PL/EN message box appears and the log opens. `-PortCheckOnly` only frees the port and prints the result. **Always stop a browser-preview dev server when done with it.** Recreate with `powershell -ExecutionPolicy Bypass -File scripts\create-desktop-shortcut.ps1`.
- Tests: `cargo test --workspace` (core), `npm test` (UI, Vitest: also i18n key parity, hard-coded text, palette and schema checks), `npx tsc --noEmit` (types), `cargo clippy --workspace --all-targets`.
- **Real-data test:** `osm/` (not in Git) holds `Poznan.osm.pbf` (BBBike, ODbL). `cargo test -p tm-osm --release -- --ignored --nocapture` imports it, prints stats and timing, checks A2/S5/S11 classes, builds the road mesh, **fails if any junction shape fails the shape check**, and writes `osm/Poznan.mesh.bin`, `Poznan.info.json`, `Poznan.basemap.json` for the browser preview (dev hook `window.__bandicroc.loadCity(mesh, info, baseMap)`, files from `/@fs/D:/.dev/bandicroc.traffic/osm/`).
- Junction debugging: `cargo run -p tm-osm --release --example junction -- osm/Poznan.osm.pbf <osm way id> [--all]`. Anything seen on the map: `--example near -- osm/Poznan.osm.pbf <lon> <lat> [radius_m] [--sections]` (edges and drawn pieces around a point). Classification debugging: `--example inspect -- osm/Poznan.osm.pbf "<road name>"`.
- City cache: `%LOCALAPPDATA%\com.bandicroc.traffic\networks\*.network` (safe to delete; bump `NETWORK_FORMAT_VERSION` in `tm-network` when the cached data changes).
- Log file: `%LOCALAPPDATA%\com.bandicroc.traffic\logs\bandicroc.log` (Rust and UI errors, panics with backtrace).
- `npm run tauri build`: NSIS installer with the WebView2 offline installer. Pushing a tag `v*` makes GitHub Actions build it and publish a Release (D47).
- Layout: root `Cargo.toml` = workspace (`src-tauri` + `crates/*`), dependencies and `tm-osm`/`tm-roadgfx` built with `opt-level = 2` in dev; root `package.json` + `vite.config.ts` build `ui/` into `dist/`; data in `data/` (profiles, i18n, glossary).

## Working as an AI assistant (Claude Code, GitHub Copilot or any other)

- This file is the one source of instructions. `AGENTS.md` and `.github/copilot-instructions.md` are copies made by `node scripts/sync-agent-instructions.mjs`; edit only `CLAUDE.md`, then run the script (`npm test` fails while the copies differ).
- The user is partly colour-blind (teal/green), not a programmer, and checks every step by running the app. Explain decisions in plain words, show results as images, and never say a step is done before the user confirms it.
- Read only the docs a step needs (documentation map above). Log decisions in `docs/decisions.md`, values in `docs/parameters.md`, step notes in `docs/plan.md`, and keep "Current status" below up to date.
- Seeing the roads without the app: `cargo run -p tm-roads --release --example render` draws every Sandbox case to `target/screenshots/sandbox/*.png` with its problem count (env `ONLY=<prefix>` for some cases, `SCALE`, `VIEW`; `-- model.json` for a saved model). `--example junctions -- model.json` prints junctions and problem markings. Look at the images before reporting a drawing change.
- The browser preview (`npm run dev`, port 1420) runs the UI with a dev-only bridge to the Rust core (`scripts/vite-core-bridge.ts`); dev hooks: `window.__sandbox` (edits, tools, `pointerMove`, `mapClick`), `window.__map`, `window.__bandicroc.loadCity(...)`. **Always stop it when done**: a leftover server on port 1420 blocks the user's desktop launcher. The bridge builds its Rust helper only once per server start: after changing Rust code, run `cargo build -p tm-roads --release --example core` (or restart the server), or the preview shows the old behaviour. If port 1420 is already taken by the user's running app, use that server (`navigate` to http://localhost:1420) and never stop it.
- Before every commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets` (no warnings), `cargo test --workspace`, `npm test`, `npx tsc --noEmit`. Commit only when the user asks; the remote is `origin` (github.com/fifilafufu/bandicroc.traffic, private), branch `main`.

## Current status

- **Re-planned on 2026-10-26 (D33).** New phases in `docs/plan.md`: C cosy map → L learning layer → V shapes + US mode → B building → S simulation → G puzzles + release.
- **Done before the re-plan (confirmed by the user):** Phase 0 (0.1–0.5), step 1.1 Poland profile. **Built, partly confirmed:** 1.2 offline OSM import + cache + base map; 1.3a clean road surfaces (continued as C1).
- **C1 Grey asphalt and a cosy palette:** built; the user approved the colours.
- **C2-old (OSM road drawing) paused by D36** after the user's third check (messy junctions, lanes not lining up). New order: **C2 clean road system (`tm-roads`) → C3 Sandbox → C4 OSM roads converted into the same model** (only after the user confirms the Sandbox).
- **C2 + C3 second round (D37) built:** regulation cross-sections and markings, flow arrows, lane-limit warning, robust junctions (`tidy`), sharper shadows. Debug tools: `--example render [-- model.json]`, `--example junctions -- model.json`.
- **Current step: C2 + C3 built, waiting for the user's check** in the app window (City/Sandbox switch in the top bar). All tests, clippy and the type check pass; the Sandbox cases render with 0 geometry problems (`cargo run -p tm-roads --release --example render` → `target/screenshots/sandbox/`). Third round (D38) built: lane-level connections with clean splits and merges (P-21 gores, island noses), snapping toolbar with Alt, ghost preview from Rust (`sandbox_preview`, `sandbox_info`). Fourth round planned in small chunks C3.1–C3.7 (`docs/plan.md`): **C3.1 road shape fixes (D40) and C3.2 joining roads of different widths (D41) done, confirmed by the user**; **C3.3 ramps merging on and leaving along a road built (D43), waiting for the user's check**; then C3.4 climbing ramps, C3.5 smooth curves, C3.6 interchange set, C3.7 bottom toolbar (D42). Launcher fix (port 1420) still to be tested by the user. **Main screen (D45) built, waiting for the user's check:** the app opens on a choice of City, Sandbox or Glossary (coming soon); the launcher no longer breaks a start that is still running when clicked twice.
- **Next:** C4 OSM conversion → C5 sidewalks → C6 buildings, land use and trees → Phase L.
- **Timeline:** deadline the beginning of June 2027 (D42); 32 plan weeks planned to ~2027-03-03 (the user does a plan week in about 4 days), about 3 months of buffer; checks at the end of plan weeks 11, 17 and 23.
