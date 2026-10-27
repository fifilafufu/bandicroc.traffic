# Open items and assumptions

Moved from CLAUDE.md §8.

- Source documents for Polish values: WT (Dz.U. 2022 poz. 1518) ✅ read and applied in 1.1 (with the 2025 amendment). Still needed: the Polish capacity method ("Metody oceny warunków ruchu i obliczania przepustowości", 2019, Tom I/II, and MOP for junctions) to verify lane capacities, and KBR Poznań (trip rates, modal split, ToD) for step 3.3. If the user can provide these PDFs, values can move from draft to verified.
- ~~OSM ramps take the class of their own rule~~ ✅ resolved in 1.2 (ramps inherit the class of the road they serve).
- The urban/rural split is a heuristic (zone codes, then speed limits). Later (3.1) the boundary of built-up areas from OSM landuse could refine it.
- Free-flow speed is the posted limit × factor; it ignores curvature, junction density and parking. Fine for the MVP; junction delay (E1) addresses part of this.
- Minimum supported hardware to test on (exact school laptop model, if available).
- Whether the vocabulary trainer progress is per Windows user or per named student profile (default: per Windows user).
- Terminology list (for 5.4), first entries: flow unit PL "E/h" (pojazdy umowne) ↔ EN "pcu/h"; LOS ↔ PSR (poziom swobody ruchu); V/C ↔ stopień obciążenia (X = Q/C); TAZ ↔ rejon komunikacyjny (RK). To verify against Polish capacity guidelines and textbooks in 5.4.
- Dark-mode start-up flash: the Tauri window is created with the off-white background (`tauri.conf.json`), so dark-mode users may see a brief light flash before the page paints. Fix later by setting the window background from the saved theme on the Rust side before the window is shown.
- Road drawing values to verify (C2): taper ratios (MUTCD formula applied to Polish design speeds; check the Polish rules for lane additions and drops), Polish marking dimensions (dash 4 m / gap 8 m, 0.12 m width, double-line spacing; Dz.U. 2019 poz. 2311 zał. 2) and which classes get edge lines. Drawing only; no effect on the model.
