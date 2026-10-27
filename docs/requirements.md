# Requirements (agreed with the user)

Moved from CLAUDE.md §2. Read when a step touches the feature in question. Revised 2026-10-26 (D33): the app is a relaxing, professional educational game; the MVP model is simplified (painted zones, study area) and the full model below is kept as the long-term target for the extras.

### Vision and game
- A **relaxing educational game** where you learn professional traffic engineering jargon as you play. No timers, no game over.
- **Teaching the road hierarchy** (road classes) is one of the main goals.
- The user can **import their own map** (`.osm.pbf`), **build roads**, **paint zones**, make corrections to a city, recalculate, and see **whether** the change fixes the traffic and **why**.
- **Levels:** at first start the user chooses Beginner, Student or Professional (changeable later). The level changes the depth of hints and the quiz difficulty. Everyone who beats the **main puzzles** leaves knowing professional terminology. After the puzzles the app stays a **free sandbox**.
- **Priorities:** (1) learning content, (2) looks, (3) simulation. The simulation must still be correct maths; the order decides what is built first and cut first.

### Learning layer (priority 1)
- **Clickable terms and formulas** everywhere: each opens an explanation with connected terms and a simple picture. In a formula every symbol is clickable.
- **Book icon** opens a **glossary grouped by topic** (e.g. Road hierarchy, Road safety, Capacity & delay, Junctions, Demand, Network design), with search.
- **The road guy:** a little character the user can click whenever they want a hint or an explanation (why something works or doesn't, how to fix the first traffic jam). **He never pops up on his own or interrupts.**
- Opening the glossary or the road guy **never resets the map or loses the user's work**.
- **Study mode (vocabulary trainer):** a quiz of short questions mixing terms (e.g. "which road class has a speed limit of X km/h?", values taken from the active profile) and maths using the formulas (V/C, BPR, LOS from V/C, travel time, pcu), with worked solutions, so the user memorises both terms and formulas. Spaced repetition; progress saved.
- **Road safety** is taught through the glossary and the quiz only (there is no safety model, so no safety puzzle).

### Audience and language
- **Professional in tone**, for everyone: the general public, students and professionals each pick their level; the vocabulary is the real professional terminology (V/C, LOS, BPR, equilibrium, road classes), explained in place.
- **Fully bilingual, Polish and English**, switchable at any time without a restart. This covers UI, explanations, glossary, profile names and error messages.

### Platform
- Windows 10 and Windows 11 desktop, packaged with Tauri.
- Must run smoothly on **low-end school laptops** (integrated GPU, 4–8 GB RAM, 2–4 cores).
- No crashes and no freezes: heavy work runs in background threads, errors are handled gracefully, the app autosaves, and the simulation core has automated tests.

### Cities
- Any city worldwide with OSM data, of any size. Poznań, Poland is the test city.
- Import: **offline** (`.osm.pbf` file) in the MVP; **online** (search a city or draw an area, download via Overpass) is extra E6. Imported cities are cached locally.
- The model runs on a **study area the user draws**, so it stays readable and fast on weak hardware. Automatic adaptation of very large cities is extra E7.

### Country profiles
- Road classification, capacities, speeds, access rules, OSM auto-classification rules, junction rules, trip rates, household sizes and so on are loaded from a profile file. **The core is profile-agnostic.**
- **Poland first:** classes A, S, GP, G, Z, L, D per *Warunki techniczne, jakim powinny odpowiadać drogi publiczne*.
- **USA in the MVP (step V1):** FHWA functional classification (Interstate, Other Freeways & Expressways, Other Principal Arterial, Minor Arterial, Major Collector, Minor Collector, Local).
- Users can edit road classes (in the app and in the profile).

### Simulation: four-step model
**MVP (D33):** the real four-step model, simple and readable at small scale: painted zones generate a **fixed number of trips** per zone type and purpose (profile values) → gravity distribution → **fixed car share** per purpose → user-equilibrium car assignment with the **BPR** function, inside the user's study area, **for each of the five periods of the day** (D39: rush hours and the quiet night matter for teaching); flow particles show the traffic; congestion is shown with colours **and numbers** that explain where and why it forms. Everything else in this section is the long-term target and lives in the extras (E1, E2, E5, E8).

- **Periods:** full day split into **night, AM peak, midday, PM peak, evening**. Each period has its own demand (time-of-day factors per purpose) and its own equilibrium. There is a **time-of-day slider** and a **daily total (AADT-style) view**. AM peak is built first. In the MVP (D39).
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
**MVP (D33):** demand comes from **painted zones** (residential, commercial, industrial, office) with fixed trips per zone type from the profile. The building-based estimates and calibration below are extra E8.

- Population and jobs are estimated from OSM (building footprint × levels × use). Optional calibration: **GUS** (Poland), **US Census / LEHD** (USA).
- **User-built neighbourhoods:** students place buildings on empty land and connect roads. Residents, jobs and trips are estimated from building type and size using standard values from the profile:
  - housing: dwellings per building type × average household size,
  - jobs: floor area per employee by use,
  - trips: ITE-style trip rates per dwelling or per m² by land use.
  - The app **shows residents, jobs and generated trips for each new building**.

### Editing
- Build, delete and reclassify roads and ramps; change lanes per direction (MVP).
- Zoning: residential, commercial, industrial, office.
- Paint zones and draw the study area (MVP).
- Junctions (extra E1): place, change and upgrade any junction (e.g. signalised crossroads → roundabout). Show which junction types suit which road-class combinations.
- Public transport (extra E2): edit OSM/GTFS lines and headways. Create new lines from scratch (draw the route along roads, place stops, pick a vehicle type (bus/tram/minibus) with its capacity, set the frequency per period). New lines enter mode choice and transit assignment, and the app shows mode shift and crowding (overcrowded or empty).

### Results and explanation
- Roads coloured by V/C and LOS. Click any road for its numbers.
- **LOS legend:** each letter with its colour and line style, a one-line description and the V/C range used in this model (from the country profile); clicking a letter opens its glossary entry. Terminology: "level of service (LOS)" in English, "poziom swobody ruchu (PSR)" in Polish.
- **Why is it congested?** Select-link analysis shows which OD flows use the road, and **hierarchy diagnostics** show whether traffic is on a road of the wrong class (through traffic on local roads, rat-running, short local trips loading expressways).
- **Flow particles:** a visualisation of equilibrium flows, **clearly labelled as such, not as vehicles**.
  - density ∝ assigned volume (per mode or class),
  - speed = congested link speed from BPR,
  - colour by **origin zone type** (MVP); colour by **mode** or **trip purpose** is extra E9,
  - GPU-rendered, quality setting low/medium/high caps the particle count, max 60 fps, paused when the window is minimised or unfocused.
- The architecture stays open for a real microsimulation later.

### Visual style
- **Cosy and pretty** (user requirement, D33): a flat, top-down 2D vector map that makes you want to stay. Calm, uncluttered, warm. Built early (Phase C) so every later step is tested on a pleasant map.
- Warm off-white background; **grey asphalt**; roads with width from lanes; **sidewalks on residential roads** (from OSM `sidewalk` tags, else a per-class default; never on motorways and expressways); buildings in pastel colours by use with soft drop shadows (more saturated than the particles).
- Particles are tiny and pastel, coloured by origin zone type: residential = green, commercial = blue, industrial = yellow, office = purple, external/through = grey.
- Editing mode: roads and ramps get black outlines, with node dots at vertices and junctions.
- **Road appearance is very important (user requirement).** Clean, flat city-builder look like *Cities: Skylines II* from above:
  - simple class-width lines at city scale, detailed roads when zoomed in;
  - **one asphalt colour** for every road and junction in the detailed view (width shows how big a road is; no colour differences between classes or segments); class colours only in the simple city-scale view and in the colour settings; width from the real number of lanes, a thin darker kerb outline matching the palette (light in dark mode, so roads stay clearly visible);
  - markings from the active profile: in **Polish mode white** like real Polish roads (dashed lines between lanes, solid edge lines, solid or double lines between opposite directions where appropriate); in **US mode yellow centre lines between opposite directions and white lane and edge lines**;
  - **generalised, not raw** geometry that keeps the real shape and proportions: curves are cleaned up and smoothed but never reshaped (a bounded distance from the real centreline); never jagged;
  - **no rendering artefacts:** consecutive OSM ways with the same properties are one continuous road (no blobs where a way is split); lane-count changes taper smoothly over a realistic distance; ramps and merging lanes blend seamlessly; each at-grade junction is one clean shape with rounded kerb corners and a single outline around it (no outlines or overlaps inside);
  - **grade separation:** roads are drawn level by level using OSM `bridge`/`tunnel`/`layer`, lower levels first, each level with its own outline, so a bridge clearly passes over the road below; roads on different levels never merge visually;
  - **roundabouts** (`junction=roundabout`) replaced by the smooth shape that best fits them: a true circle if round, a true ellipse if oval, never forced into a circle;
  - smooth on low-end PCs.
- **Lane interaction (user requirement, MVP, step B2):** click a road and change the number of lanes per direction; capacity (and later the simulation) updates, and the road is redrawn immediately with correct markings and smooth tapers.
- **Turn lanes (with E1):** turn lanes with arrows, and a junction view showing turning movements as coloured arrows.
- **Base map (user request, 1.2):** water (rivers, lakes, the Warta), forests and other green areas from OSM in muted pastels under the roads, included in the colour settings. Outlines are smoothed like the roads (simplified, then corners rounded, staying in place); rivers drawn as lines are smooth and have a realistic width.
- V/C and LOS colours are **colour-blind safe** and readable on the pastel palette.
- **Dark mode** uses the same logic.

### Colour accessibility (user requirement; the user is partly colour-blind on the teal/green side)
- **All colours are customisable** in a Settings panel:
  - **Presets:** Default, Deuteranopia, Protanopia, Tritanopia. Each preset is computed and tested for its deficiency (`npm test`), in both light and dark themes.
  - **A colour picker for every colour category:** congestion levels (V/C, LOS), road classes, zones, particles by origin, particles by mode. Each category gets its picker in the step that first uses it (LOS in 0.4, road classes in 1.2, zones in 1.3, particles in 4.4). Each colour can be reset to the preset value.
- **Never rely on colour alone:** congestion is also shown by **line thickness and dash pattern** (lighter traffic = thinner, gapped lines; heavier = thicker, solid), and values are always readable as **numbers** (LOS letter and V/C on hover/click, legend with letters).
- Settings are **saved between sessions** and apply **instantly, without a restart**.
