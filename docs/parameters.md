# Model and drawing parameters

Moved from CLAUDE.md §5. Every value the model or the map uses, with source and status. Update it whenever a value is added or changed.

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
| Lane width on the map (m) | A 3.75, S 3.75, GP 3.5, G 3.5, Z 3.0, L 2.75, D 2.5 | typical WT values per class, from memory of the regulation; to check against WT § 15 (`display.laneWidthM`, drawing only) | draft |
| Kerb radius at junctions (m) | A 15, S 15, GP 12, G 10, Z 8, L 6, D 5 (the smaller of the two roads counts) | drawing value (`display.kerbRadiusM`) | draft |
| Curve smoothing radius (m) | A 300, S 200, GP 80, G 50, Z 30, L 15, D 10 | drawing value (`display.curveRadiusM`): OSM corners are rounded with at most this radius, never more than half a segment | draft |
| Lane taper length (m) | A 150, S 120, GP 60, G 40, Z 30, L 20, D 15 (the longer of the two edges counts) | drawing value (`display.taperLengthM`), smoothstep centred on the lane change | draft |
| Road graphics constants | simplify 0.75 m; road curves to 3 cm (2°–12° per step); junction legs used only along their straight stretch (≤ 0.1 × half width off the line, 0.1–0.3 m); junction check: corners ≤ 0.35 m from their kerb, curve points ≤ 1.5 × chord + 0.5 m from the chord midpoint, fold-over outside the roads ≤ 2 m²; paved faces between short junction links (≤ crossing width + 12 m, max 40 m) if ≤ 1 200 m² and area/perimeter ≤ 1.5 × road half width; kerb outline 0.2 m (≥ 1.5 px) | in `tm-roadgfx` and `ui/src/map/roadStyle.ts` (not country-specific) | draft |
| PL standard class per administrative category | national → A/S/GP (GP for non-motorways), voivodeship → G, county → Z, municipal → L (D for residential streets via OSM type) | § 12 ust. 3; road number patterns (`^\d{1,2}$`, `^\d{3}$`, `^\d{4}[A-Z]$`, `^\d{6}[A-Z]$`) are a draft heuristic | verified (mapping) / draft (patterns) |
| PL connections of A and S | A ↔ A, S, GP, G; S ↔ A, S, GP, G, Z; always via interchange | § 57 ust. 1 | verified |
| PL free-flow speed, km/h, urban / rural | A 110/130, S 100/120, GP 60/100, G 50/90, Z 40/80, L 35/60, D 25/40 | legal limits (PoRD art. 20) and design speeds, lowered in towns for junctions/parking; OSM maxspeed overrides (1.2) | draft |
| PL lane capacity, pcu/h/lane, urban / rural | A 1900/2000, S 1800/1900, GP 1500/1700, G 1100/1400, Z 800/1200, L 600/900, D 400/600 | effective link capacity incl. typical junction effects (until E1); to check against "Metody oceny warunków ruchu i obliczania przepustowości" (2019) | draft |
| PL OSM classification | `highway:class:pl` tag → motorway/trunk by `ref` (A…/S…) → administrative category (tag or number) → OSM highway type (trunk/primary → GP, secondary → G, tertiary → Z, unclassified → L, residential/living_street → D) | OSM wiki + § 12; service, track, footway etc. are not in the car network; A-number rule before S-number rule (shared "A2;S5;S11" sections are motorway) | draft |
| PL OSM speed zones | PL:urban 50 (urban), PL:rural 90, PL:expressway 120, PL:motorway 140 (rural), PL:living_street 20, PL:zone30 30 (urban); read from `maxspeed`, `maxspeed:type`, `source:maxspeed`, `zone:maxspeed` | Prawo o ruchu drogowym art. 20; OSM wiki | draft |
| Urban/rural rule | zone code decides; else limit ≥ 80 km/h on a class that can be a street (not A/S, not ramps) → rural; else urban | heuristic | draft |
| Free-flow speed from OSM limit | limit × 0.85 (urban) or × 0.95 (rural) | junction/parking friction below the limit; to calibrate in 3.6 | draft |
| Map greys per class (light / dark) | A #6E6A62 / #B4B0A8 … D #B9B5AD / #53514C | `npm test`: ≥ 1.4:1 contrast with the background, ≥ 1.15:1 on water/forest/green, higher classes darker (light) or lighter (dark) | draft |
| PL OSM category codes | `highway:category:pl` = 1 national, 2 voivodeship, 3 county, 4 municipal (words also accepted) | OSM data in Poznań uses the numeric codes | verified (data) |
| Lane upgrade rule | Z or L with ≥ 2 lanes in each direction → G (not ramps, not official class tag, not D) | § 15: Z/L standard street cross-section is one lane each way; 2 + 2 is a main-road profile | draft |
| Route continuity | connected same-name ways form a route; its Z/L stretches take the class covering most of the route's length (never lowers) | functional class belongs to the route; fixes G–Z–G patchwork on e.g. Grunwaldzka | draft |
| Road surface colours (light / dark) | asphalt #9C9890 / #55534E, kerb #5F5B54 / #A39F96; same in every preset, editable in Settings | `npm test`: asphalt ≥ 2:1 vs background and ≥ 1.3:1 on water/forest/green, kerb ≥ 2:1 vs asphalt and ≥ 2.5:1 vs background | draft |
| Base map colours (light / dark) | water #B7DDF1 / #103949, forest #B4CEA9 / #313F2C, green #DDE3C8 / #272C1F; same in every preset | `npm test`: ΔE ≥ 7 between each other and ≥ 5 vs background under every vision type | draft |
| Base map detail | areas smaller than water 200 m², forest 1 000 m², green 2 500 m² are left out; outlines simplified (water 2 m, forest and green 5 m), then corners of 18° or more rounded (water 25 m, forest 25 m, green 20 m, rivers 40 m; curves to 0.5 m); coordinates to 6 decimals; Poznań: ~14 MB GeoJSON, parsed in ~80 ms | draft |
| Water line widths | river 12 m, canal 8 m, stream 2.5 m (real width from zoom 13 on; at least 1 / 0.8 / 0.4 px) | typical widths of water too narrow to be mapped as an area (`ui/src/map/baseMapStyle.ts`) | draft |
