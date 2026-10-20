# Requirements (agreed with the user)

Moved from CLAUDE.md §2. Read when a step touches the feature in question.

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
- **Road appearance is very important (user requirement).** Clean, flat city-builder look like *Cities: Skylines II* from above:
  - simple class-width lines at city scale, detailed roads when zoomed in;
  - **one asphalt colour** for every road and junction in the detailed view (width shows how big a road is; no colour differences between classes or segments); class colours only in the simple city-scale view and in the colour settings; width from the real number of lanes, a thin darker kerb outline matching the palette (light in dark mode, so roads stay clearly visible);
  - white markings like real Polish roads: dashed lines between lanes, solid edge lines, solid or double lines between opposite directions where appropriate;
  - smooth, generalised geometry (OSM centrelines are simplified and their corners rounded, while staying in place); never jagged;
  - **no rendering artefacts:** consecutive OSM ways with the same properties are one continuous road (no blobs where a way is split); lane-count changes taper smoothly over a realistic distance; ramps and merging lanes blend seamlessly; each at-grade junction is one clean shape with rounded kerb corners and a single outline around it (no outlines or overlaps inside);
  - **grade separation:** roads are drawn level by level using OSM `bridge`/`tunnel`/`layer`, lower levels first, each level with its own outline, so a bridge clearly passes over the road below; roads on different levels never merge visually;
  - roundabouts drawn as proper rings;
  - smooth on low-end PCs.
- **Lane interaction (user requirement, MVP):** click a road and change the number of lanes per direction; capacity (and later the simulation) updates, and the road is redrawn immediately with correct markings and smooth tapers.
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
