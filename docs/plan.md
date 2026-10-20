# Build plan

Moved from CLAUDE.md §6. Full plan with each step's acceptance test ("You should see") and what was built. Update the step status and its "Built" note when a step is done.

Legend: ⬜ not started · 🟨 in progress · ✅ done. Each step lists **✅ You should see** (the user's acceptance test).

### 6.0 Time budget: 4 months (≈ 17 weeks, from 2026-10-26 to ~2027-02-19)

- **🎯 MVP = Phases 0–7**, which must be done within the 4 months. Weeks are planned estimates. Since flow particles moved into the MVP (D15), **there is no dedicated buffer week**; the cut-line rule below is the safety margin.
- **➕ Extras = Phases E1–E10**, built after the MVP in the order listed, as time allows.
- **Look and feel goal:** a flat, top-down *Cities: Skylines II*-like experience with pure traffic engineering maths underneath. Seeing traffic move matters, so the flow particles are part of the MVP.
- **What the MVP is:** a bilingual (PL/EN) app with a vocabulary trainer. It imports Poznań (or another city of similar size) from a `.osm.pbf` file and runs the AM-peak car model (generation → gravity distribution → fixed mode share → user-equilibrium assignment). It shows V/C and LOS, **animates the equilibrium flows with GPU particles**, and explains congestion with select-link and hierarchy diagnostics. Users can edit roads, zoning and buildings and recalculate in seconds. It ships as a Windows installer.
- **Mode share in the MVP:** person trips are turned into car trips with a **fixed car share per purpose from the profile**, until real mode choice arrives in E2. This is labelled in the UI.
- **Cut-line rule:** progress is checked at the end of weeks 7, 10 and 14 (moved by one week with the road graphics, see below). If the MVP is more than one week behind, these move to the extras in this order: (1) the particle colour toggles for mode and purpose (colouring by origin zone type stays), (2) step 6.2's user-placed buildings (zoning edits stay). Phase 5 (trainer + bilingual) and step 4.4 (particles) are never cut.

| Phase | Content | Weeks | Scope |
|---|---|---|---|
| 0 | Foundations + bilingual infrastructure | 1–2 | 🎯 MVP |
| 1 | Network and map (offline import) + **road graphics** (1.3) | 3–5 | 🎯 MVP |
| 2 | Assignment engine on known networks | 6–7 | 🎯 MVP |
| 3 | Zones and demand, AM-peak car model on Poznań | 8–10 | 🎯 MVP |
| 4 | Explanation + flow particles: select-link, hierarchy diagnostics, animated flows | 11–13 | 🎯 MVP |
| 5 | Vocabulary trainer + full bilingual completeness | 14–15 | 🎯 MVP |
| 6 | Editing: roads, zoning, user buildings | 16–17 | 🎯 MVP |
| 7 | MVP release: installer, low-end test, polish | 18 | 🎯 MVP |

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

**Timeline effect of the road graphics (decided 2026-10-20, D31):** step 1.3 (road graphics incl. lane editing) adds about one week, so the plan on paper is 18 weeks against a 17-week budget. This is covered by time already gained: Phase 0 and steps 1.1–1.2 were finished before the planned start date (2026-10-26). The cut-line checks move to the end of weeks 7, 10 and 14. If the project is still more than one week behind at a check, the first things to simplify are the double centre lines and taper detail of 1.3b (plain solid lines and shorter tapers), before the existing cut-line items.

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

### Phase 1: Network and map + road graphics (weeks 3–5)
- ✅ **1.1 Poland profile.** Schema + `pl.json` (classes A…D with PL/EN names, speeds, capacities, OSM rules) with values checked against the WT regulation; validation errors are readable and bilingual.
  ✅ You should see: a "Profile" panel listing the Polish classes with their parameters in both languages; breaking the JSON gives a clear error naming the field.
  Built: crate `tm-profile` (typed profile, unknown fields rejected, semantic validation, bilingual errors with field paths, OSM classifier with patterns compiled once), full `data/profiles/pl.json` with per-group status and sources, Tauri `get_profile` / `reload_profile` (dev reads `data/profiles/pl.json` directly, release reads the bundled resource; a broken profile keeps the last good one), "Profil: Polska" button and panel (classes with verified/draft badges, connections, categories, OSM rules in words, sources), glossary entries for the 7 classes, design speed, road category and interchange.
- 🟨 **1.2 Offline OSM import (.pbf) of roads + local cache.** Directed graph, lanes, oneway, maxspeed, classification via profile rules. Road class colours (defaults from the profile) join the colour settings and presets.
  ✅ You should see: Poznań roads drawn grey, width by class; road class colours editable in Settings; clicking a road shows class, lanes, speed, capacity and OSM id; motorway A2 and S5/S11 are classed A/S; a second open is faster (cache).
  Built: `tm-network` (nodes, edges for drawing, directed links; binary geometry format), `tm-osm` (two-pass `.osm.pbf` reader + `.osm` XML reader → classify with the profile, split ways at junctions and at missing nodes, ramps take the class of the most important road they serve, lanes/speed/capacity per direction, urban/rural from zone codes or limits), city cache in `tm-project` (postcard, keyed by file + profile, atomic writes), Tauri `import_osm` job with stages and Cancel, `network_info` / `network_geometry` (raw bytes; replaced by the road mesh in 1.3a) / `edge_info`; UI: full-window MapLibre + deck.gl map (no tile server, transparent background follows the theme, 6 px picking radius, OSM attribution), welcome card with "Open OSM file…", road info card, last file reopened at start-up, road class greys in Settings. Real data (BBBike Poznań, 44 MB): 41,819 edges / 72,759 links in ~1.4 s (release); A2 100 % class A, S5 and S11 97 % class S (the rest are interchange ramps that OSM mappers tagged `highway:class:pl=A`, which the importer follows on purpose).
- 🟨 **1.3 Road graphics** (user requirement, §2 "Road appearance"). Road surfaces are built as geometry in Rust (crate `tm-roadgfx`) once per city: continuous strokes, generalised centrelines, surfaces with per-point width, junction shapes, kerb outlines, per level. The UI draws the prepared triangles at street scale and simple lines at city scale.
  - 🟨 **1.3a Clean road surfaces (the four bugs).** Consecutive ways with the same properties merged into one continuous road; centrelines simplified and corners rounded (limited per class); butt ends; lane-count changes tapered over a class-dependent distance; each at-grade junction one shape with rounded kerb corners and a single outer outline; ramps and merges blended through the junction shapes; roads drawn level by level (`bridge`/`tunnel`/`layer`), each level with its own outline; lane markings temporarily off (they return in 1.3b).
    ✅ You should see: at the A2 interchange no blobs, bridges clearly over the roads below, ramps joining smoothly; at a normal crossroads one clean junction shape with rounded corners and no lines inside; lane-count changes widen smoothly; no jagged roads.
    Built: crate `tm-roadgfx` (strokes through every node where only two edges meet; Douglas–Peucker 0.75 m then corner rounding with the class radius; widths from lanes × lane width with smoothstep tapers; junction shapes from the legs' kerb lines with Bézier kerb corners, nearby junction nodes clustered so dual-carriageway crossings are one shape; legs keep their full surface up to the node, so merging ramps overlap instead of leaving gaps; an *outward* vector per vertex for the outline), binary format "BCR2" grouped by level, Tauri `road_mesh_bytes` (built at load, ~0.1 s for Poznań: 32k strokes, 16k junctions, 0.99 M vertices, 0.89 M triangles, 23 MB). UI: custom deck.gl `RoadMeshLayer` (uploads the buffers once; per level a kerb pass grown outward by the kerb width, then the surfaces; the same growth by a few pixels per class gives the line style at city scale, fading out between zoom 14 and 15.5), picking by edge index in the shader, selected road outlined in the accent colour, tunnels faded towards the page colour. The old per-edge path drawing and its "BCG2" geometry were removed. 15 Rust tests (strokes, crossroads, T-junction, tapers, smoothing, bridges, bridge joints, dual-carriageway cluster, merging ramp coverage, byte layout) + UI decoder and style tests. Glossary: lane, lane taper, kerb radius, grade separation (PL/EN). **Fixes after the user's second check:** (1) junction shapes rebuilt per node from the legs' straight stretches, with corners taken from the drawn road surface, kerb curves only where their control point lies between the two roads, an independent shape check and a minimal fallback (Poznań: 18 471 junctions, 1 in minimal form, 0 failing; the spike at 28 Czerwca 1956 came from the old multi-node cluster shapes, replaced by per-node shapes plus filled faces between short links); (2) one asphalt colour in the detailed view, class colours only at city scale, asphalt and kerb colours in Settings; (3) roads flow into junctions without a kerb across their ends (the city-scale line has its own outward vectors, format "BCR3"); (4) water, forest and park outlines simplified and rounded, 6-decimal GeoJSON, metric river widths; (5) dark-mode kerb light grey, at least 1.5 px. New profile fields `display.laneWidthM / kerbRadiusM / curveRadiusM / taperLengthM` (parameter group "displayGeometry", draft).
  - ⬜ **1.3b Polish road markings and roundabouts.** White markings from the profile's rules: dashed lane lines, solid edge lines, single or double solid lines between directions; markings follow tapers and stop at junctions; roundabouts as proper rings; city-scale lines and street-scale roads blend; performance check.
    ✅ You should see: markings like on Polish roads; roundabouts as rings; zooming in and out stays smooth.
  - ⬜ **1.3c Lane editing.** Click a road → change lanes per direction → capacity recalculated and shown at once; the road is redrawn with correct markings and tapers (the simulation recalculates once it exists, 3.6/6.1). Edits are kept in memory until the project file (1.5) stores them.
    ✅ You should see: change Aleja Niepodległości from 2 to 3 lanes per direction; the card shows the new capacity and the road widens with tapers at both ends.
- ⬜ **1.4 Buildings and land use.** Pastel buildings by use with soft shadows; land use areas. Zone colours (residential, commercial, industrial, office) join the colour settings and presets.
  ✅ You should see: the calm, flat style from §2; dark mode works too; zone colours editable in Settings and covered by the colour-blind presets.
- ⬜ **1.5 Project file, autosave, undo/redo baseline** (stores lane edits from 1.3c too).
  ✅ You should see: kill the app during work, reopen, and the project is restored.
- ⬜ **1.6 Network cleaning and checks.** Degree-2 collapse, island detection, connectivity report.
  ✅ You should see: a report "N links, M nodes, K disconnected fragments" with fragments highlighted.

### Phase 2: Assignment engine on known networks (weeks 6–7)
- ⬜ **2.1 CSR graph + parallel Dijkstra + tests.**
  ✅ You should see: `cargo test` passes, including shortest-path tests on hand-made networks.
- ⬜ **2.2 BPR + Bi-conjugate Frank–Wolfe**, validated on the two-route case, Braess and Sioux Falls.
  ✅ You should see: `cargo test` passes with Sioux Falls within tolerance of the published UE; a built-in **Braess demo** in the app showing that adding a road increases travel time.
- ⬜ **2.3 Results display.** V/C and LOS colouring plus the thickness/dash encoding from 0.4, click-for-numbers, hover labels with LOS letter and V/C, legend.
  ✅ You should see: Sioux Falls / Braess coloured by V/C with a readable, colour-blind-safe legend in PL and EN; congestion also visible in greyscale (thickness and dashes); hovering a link shows its V/C as a number.

### Phase 3: Zones and demand, AM-peak car model on Poznań (weeks 8–10)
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

### Phase 4: Explanation + flow particles (weeks 11–13)
- ⬜ **4.1 Select-link analysis.**
  ✅ You should see: click a congested road → panel with top OD flows, desire lines, purpose/origin shares.
- ⬜ **4.2 Hierarchy diagnostics + explanation text** (message keys, PL/EN).
  ✅ You should see: a congested local street flagged "through traffic / rat-running" with an explanation sentence in the current language; switching language translates it instantly.
- ⬜ **4.3 Terms in results.** Every number and label in the results panels (V/C, LOS, BPR, free-flow speed, equilibrium, select-link…) is a glossary-linked term.
  ✅ You should see: hover any results term for a definition, click it to open the glossary entry.
- ⬜ **4.4 Flow particles** (custom deck.gl layer, positions animated in the vertex shader; quality setting low/medium/high caps the particle count; 60 fps cap; paused when minimised or unfocused). Strictly data-driven: density ∝ assigned volume, speed = congested BPR speed. Colour by **origin zone type** (default), with toggles for **mode** and **trip purpose** (in the MVP, modes are car and external/through; E2/E5 add the rest). A visible label says "visualisation of equilibrium flows, not individual vehicles" (PL/EN, glossary-linked). Particle colours by origin and by mode join the colour settings and presets.
  ✅ You should see: Poznań alive with tiny pastel particles; busy roads denser, congested roads visibly slower; particles from industrial areas yellow, residential green, through traffic grey; smooth on "high" on a laptop iGPU; CPU usage drops to ~0 when minimised; after an edit and recalc the particles follow the new flows.

### Phase 5: Vocabulary trainer + full bilingual completeness (weeks 14–15), core and never cut
- ⬜ **5.1 Glossary content.** ~60 terms in 5 levels (basic → road hierarchy → capacity and delay → demand modelling → assignment). Each has PL/EN term, short and long definition, formula where relevant, related terms and a "show me on the map" link. Polish terms follow official usage (WT, Polish traffic engineering textbooks). Already in the data (step 0.4): "level of service (LOS)" / "poziom swobody ruchu (PSR)" and one entry per level LOS/PSR A–F; the trainer must include them.
  ✅ You should see: a glossary browser with search, levels and filters in both languages; "show me on the map" zooms to an example (e.g. a GP road, a congested link).
- ⬜ **5.2 Vocabulary trainer v1.** Flashcards with spaced repetition (Leitner boxes), multiple-choice quizzes, per-level progress stored locally, works in PL or EN (and PL↔EN term pairs as an option).
  ✅ You should see: start level 1, answer cards, close the app, reopen, and progress plus the next due cards are kept.
- ⬜ **5.3 Map quizzes + unlocking.** Questions on the real map ("which road is wrong class?", "click a collector road", "which link has V/C > 1?"). Learned terms are marked "unlocked" in the main app. A **beginner mode** in the main app shows plain-language labels for terms not yet learned.
  ✅ You should see: answer a map quiz on Poznań; after finishing level 2, road-hierarchy terms appear as normal terms instead of plain-language hints.
- ⬜ **5.4 Bilingual completeness audit.** Every screen, error message, explanation, profile name, glossary entry and the installer checked in both languages. Text fits in both (Polish is often longer). A terminology list keeps translations consistent.
  ✅ You should see: a click-through of every screen in PL and then EN with no English left in PL mode (or vice versa), no cut-off text, and `npm test` key check green.

### Phase 6: Editing (weeks 16–17)
- ⬜ **6.1 Road editing** (build/delete/reclassify, ramps, outlines and node dots in edit mode) + incremental warm-start recalc.
  ✅ You should see: delete a Warta bridge → within seconds traffic reroutes and the panel explains where it went; undo restores it.
- ⬜ **6.2 Zoning and user-placed buildings** with residents/jobs/trips shown per building.
  ✅ You should see: build a housing estate on empty land, connect it only with a local road, and watch that road fail; add a collector and see the improvement.

### Phase 7: MVP release (week 18)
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
- ⬜ **E1.4 Turn lanes and junction view** (user request). Turn lanes from OSM `turn:lanes` (and editable), drawn with white arrows on the road; a junction view showing turning movements as coloured arrows (volume by thickness).
  ✅ You should see: turn arrows on approach lanes at a crossroads; opening the junction view shows each movement as an arrow.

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
