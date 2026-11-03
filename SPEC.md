# Bandicroc Traffic: living spec

One page that holds the whole project. Come back to it with every bigger prompt and update it when the project changes. Details: plan in [`docs/plan.md`](docs/plan.md), requirements in [`docs/requirements.md`](docs/requirements.md), decisions in [`docs/decisions.md`](docs/decisions.md), working rules in [`CLAUDE.md`](CLAUDE.md).

Status: step C3 (Sandbox) in progress; ramps (C3.3) built, waiting for the check; next climbing ramps, smooth curves and interchanges · MVP by the beginning of June 2027.

## 1. What and for whom

**Product:** a relaxing, professional educational game for Windows 10/11 (PL/EN) where, on a real OpenStreetMap city or your own map, you paint zones, build and change roads, and a four-step traffic model shows with colours and numbers where and at what time of day jams form (morning and afternoon rush hours, a quiet night), whether your fix helped and **why**, teaching the road hierarchy and traffic engineering jargon along the way.

**User:** school and university students interested in urban and transport planning (in class and self-study) and anyone curious about how city traffic works; they pick Beginner, Student or Professional and play on an ordinary school laptop.

## 2. Screens and data

**Screens** (✅ built · 🟨 in progress · ⬜ planned)

| Screen | What is on it | Status |
|---|---|---|
| Main screen | first screen after start: choose City, Sandbox or Glossary (coming soon); the "Main screen" button in the top bar leads back to it | ✅ |
| Top bar | City / Sandbox switch, country profile, theme, PL/EN language, settings | ✅ |
| City map | open an `.osm.pbf` file, cosy map, click a road → road card (class, lanes, speed, capacity) | 🟨 |
| Sandbox | draw roads, curves, roundabouts, bridges; split, undo/redo; attach to chosen lanes; snapping; preview of the road being built | 🟨 |
| Settings | colours and colour-blind presets, level of service (LOS) legend | ✅ |
| Country profile | road classes with their values and sources | ✅ |
| Term card | explanation and related terms; opens from every underlined word | ✅ |
| Book (glossary) | glossary by topic, search, formulas with clickable symbols, pictures | ⬜ |
| Level choice | at first start; changeable in settings | ⬜ |
| Road guy | a character in the corner who gives hints only when clicked | ⬜ |
| Study mode | quiz: terms and maths (V/C, BPR, LOS, travel time, PCU) with worked solutions | ⬜ |
| Hierarchy view | a map of road classes only, class cards, map quizzes | ⬜ |
| Zones and area | zone brush (residential, commercial, industrial, office), drawing the study area | ⬜ |
| Results | V/C and LOS by colour, width and numbers, time-of-day slider (night, morning rush, midday, afternoon rush, evening) and a whole-day view, "Why here?", flow particles | ⬜ |
| Puzzles | about 8 main puzzles, each ending with a quiz | ⬜ |
| Progress and errors | progress bar with cancel, clear error messages | ✅ |

**Data we store**

- **Project** (project file with autosave, ⬜; today the Sandbox is saved in the app's browser storage):
  - nodes: id, position;
  - roads: path (straight pieces and arcs), class, lanes per direction, level (tunnel, ground, bridge), attachment to another road's lanes (road, end, first lane, lane count);
  - zones: cells and zone type;
  - study area;
  - chosen country profile and edit history (undo/redo).
- **Settings:** language, theme, colours (per theme), player level, snapping switches, last OSM file.
- **Learning progress** (⬜): result of each question and its next review date (spaced repetition), finished puzzles.
- **City cache:** the road network built from the OSM file (safe to delete; it is rebuilt).
- **Fixed, read-only data:**
  - country profile (`data/profiles/pl.json`): classes, speeds, capacities, cross-sections, markings, LOS bounds, share of trips in each period of the day (per trip purpose and direction);
  - glossary (`data/glossary/terms.json`): term, short and long definition in PL/EN, level, related terms;
  - translations (`data/i18n/`).

## 3. Definition of done

1. On a clean Windows 10 machine without internet, the installer sets up an app that runs the whole loop smoothly on a weak laptop: import `.osm.pbf` → paint zones → calculate each period of the day → see the rush-hour jam → fix it → see why the fix helped, with a recalculation in seconds.
2. About 8 main puzzles can be played from start to their final quiz in Polish and English, in Polish and US road-class mode, and progress survives a restart.
3. Every term in the app is clickable and has a PL/EN glossary entry (about 80), study mode mixes term and maths questions with worked solutions, and no screen has missing text or text in the wrong language.

## 4. What we don't do

Deliberately outside the MVP (some come back as extras after the MVP, see "Extras" in the plan):

- **Other transport modes:** walking, cycling, public transport; instead of mode choice there is a fixed car share.
- **Freight:** no trucks or truck restrictions.
- **Junction delays:** no traffic signals or junction-type editing.
- **Demand from data:** no population from buildings or GUS/Census data; demand comes from painted zones.
- **Downloading cities from the internet:** only your own `.osm.pbf` file, no city search or tile servers.
- **Microsimulation:** particles only visualise flows, they are not vehicles.
- **Road safety model:** safety is taught only through the glossary and the quiz.
- **Road class parameter editor in the app.**
- **Very large cities:** no zone aggregation.
- **Time pressure:** no timers and no game over.
- **Countries other than Poland and the USA.**
- **Systems other than Windows:** macOS, Linux, browser, phone.

If the deadline is at risk, we cut in this order:
1. trees and building shadows;
2. particle detail;
3. puzzles 7–8, which move to the Sandbox as challenges.

The learning layer, the quiz and the core game loop are never cut.

---

Map data: © OpenStreetMap contributors (ODbL).
