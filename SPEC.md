# Bandicroc Traffic: living spec

**[Polski](#polski) · [English](#english)**

## Polski

Jedna strona, która trzyma całość. Wracaj do niej przy każdym większym promptcie i aktualizuj ją, gdy projekt się zmienia. Szczegóły: plan w [`docs/plan.md`](docs/plan.md), wymagania w [`docs/requirements.md`](docs/requirements.md), decyzje w [`docs/decisions.md`](docs/decisions.md), zasady pracy w [`CLAUDE.md`](CLAUDE.md).

Stan: krok C3 (Piaskownica) w budowie; łącznice (C3.3) zbudowane, czekają na sprawdzenie; następnie łącznice na wiadukt, gładkie łuki i węzły drogowe · MVP na początek czerwca 2027.

### 1. Co i dla kogo

**Produkt:** spokojna, profesjonalna gra edukacyjna na Windows 10/11 (PL/EN), w której na prawdziwym mieście z OpenStreetMap albo na własnej mapie malujesz strefy, budujesz i zmieniasz drogi, a czterostopniowy model ruchu pokazuje kolorami i liczbami, gdzie i o której porze dnia powstają korki (szczyt poranny i popołudniowy, spokojna noc), czy Twoja poprawka pomogła i **dlaczego**, przy okazji ucząc hierarchii dróg i żargonu inżynierii ruchu.

**Użytkownik:** uczniowie i studenci zainteresowani planowaniem miast i transportem (na lekcjach i w samodzielnej nauce) oraz każdy ciekawy, jak działa ruch w mieście; wybiera poziom Początkujący, Student albo Profesjonalista i gra na zwykłym szkolnym laptopie.

### 2. Ekrany i dane

**Ekrany** (✅ jest · 🟨 w budowie · ⬜ planowane)

| Ekran | Co na nim jest | Stan |
|---|---|---|
| Pasek górny | przełącznik Miasto / Piaskownica, profil kraju, motyw, język PL/EN, ustawienia | ✅ |
| Mapa miasta | otwarcie pliku `.osm.pbf`, przytulna mapa, kliknięcie drogi → karta drogi (klasa, pasy, prędkość, przepustowość) | 🟨 |
| Piaskownica | rysowanie dróg, łuków, rond, mostów; podział, cofnij/ponów; przyłączanie do wybranych pasów; przyciąganie; podgląd budowanej drogi | 🟨 |
| Ustawienia | kolory i zestawy dla daltonistów, legenda poziomu swobody ruchu (PSR) | ✅ |
| Profil kraju | klasy dróg z parametrami i źródłami | ✅ |
| Karta pojęcia | wyjaśnienie, powiązane pojęcia; otwiera się z każdego podkreślonego słowa | ✅ |
| Książka (słownik) | słownik według tematów, wyszukiwanie, wzory z klikalnymi symbolami, obrazki | ⬜ |
| Wybór poziomu | przy pierwszym uruchomieniu; zmiana w ustawieniach | ⬜ |
| Drogowiec | postać w rogu, podpowiada tylko po kliknięciu | ⬜ |
| Tryb nauki | quiz: pojęcia i rachunki (V/C, BPR, PSR, czas przejazdu, PCU) z rozwiązaniem | ⬜ |
| Widok hierarchii | mapa samych klas dróg, karty klas, quizy na mapie | ⬜ |
| Strefy i obszar | pędzel stref (mieszkaniowa, handlowa, przemysłowa, biurowa), rysowanie obszaru opracowania | ⬜ |
| Wyniki | V/C i PSR kolorem, grubością i liczbami, suwak pory dnia (noc, szczyt poranny, południe, szczyt popołudniowy, wieczór) i widok całej doby, „Dlaczego tutaj?”, cząsteczki ruchu | ⬜ |
| Zagadki | ok. 8 głównych zagadek, każda kończy się quizem | ⬜ |
| Postęp i błędy | pasek postępu z anulowaniem, zrozumiałe komunikaty błędów | ✅ |

**Dane, które przechowujemy**

- **Projekt** (plik projektu z autozapisem, ⬜; dziś Piaskownica zapisuje się w pamięci przeglądarki aplikacji):
  - węzły: id, położenie;
  - drogi: przebieg (odcinki proste i łuki), klasa, pasy w każdym kierunku, poziom (tunel, teren, most), przyłączenie do pasów innej drogi (droga, koniec, pierwszy pas, liczba pasów);
  - strefy: komórki i typ strefy;
  - obszar opracowania;
  - wybrany profil kraju i historia zmian (cofnij/ponów).
- **Ustawienia:** język, motyw, kolory (na motyw), poziom gracza, przełączniki przyciągania, ostatni plik OSM, tryb Miasto/Piaskownica.
- **Postęp nauki** (⬜): wynik każdego pytania i termin powtórki (powtórki rozłożone w czasie), przebyte zagadki.
- **Pamięć podręczna miast:** sieć dróg zbudowana z pliku OSM (można usunąć, odbuduje się).
- **Dane stałe, tylko do odczytu:**
  - profil kraju (`data/profiles/pl.json`): klasy, prędkości, przepustowości, przekroje, oznakowanie, progi PSR, udział podróży w każdej porze dnia (na cel podróży i kierunek);
  - słownik (`data/glossary/terms.json`): pojęcie, krótka i długa definicja PL/EN, poziom, powiązania;
  - tłumaczenia (`data/i18n/`).

### 3. Definicja „gotowe”

1. Instalator na czystym Windows 10 bez internetu stawia aplikację, która na słabym laptopie płynnie przechodzi cały cykl: import `.osm.pbf` → malowanie stref → obliczenie dla każdej pory dnia → korek w szczycie → poprawka → wyjaśnienie, dlaczego pomogła, a ponowne obliczenie trwa sekundy.
2. Około 8 głównych zagadek da się przejść od początku do końcowego quizu po polsku i po angielsku, w trybie polskich i amerykańskich klas dróg, a postęp przetrwa restart.
3. Każde pojęcie w aplikacji jest klikalne i ma wpis PL/EN w słowniku (ok. 80 haseł), tryb nauki miesza pytania o pojęcia i rachunki z rozwiązaniem, a na żadnym ekranie nie brakuje tekstu ani nie ma tekstu w złym języku.

### 4. Czego nie robimy

Świadomie poza MVP (niektóre wrócą jako dodatki po MVP, zob. „Extras” w planie):

- **Inne środki transportu:** pieszo, rowerem, komunikacją publiczną; zamiast wyboru środka jest stały udział samochodów.
- **Ruch ciężarowy:** brak ciężarówek i zakazów dla nich.
- **Opóźnienia na skrzyżowaniach:** brak sygnalizacji i edycji typów skrzyżowań.
- **Popyt z danych:** brak ludności z budynków i danych GUS/Census; popyt pochodzi z namalowanych stref.
- **Pobieranie miast z internetu:** tylko własny plik `.osm.pbf`, bez wyszukiwarki miast i serwerów kafelków.
- **Mikrosymulacja:** cząsteczki są tylko wizualizacją przepływów, nie pojazdami.
- **Model bezpieczeństwa ruchu:** bezpieczeństwo uczymy wyłącznie przez słownik i quiz.
- **Edytor parametrów klas w aplikacji.**
- **Bardzo duże miasta:** brak agregacji stref.
- **Presja czasu:** żadnych timerów i przegranych.
- **Inne kraje niż Polska i USA.**
- **Inne systemy niż Windows:** macOS, Linux, przeglądarka, telefon.

Gdy termin jest zagrożony, tniemy w tej kolejności:
1. drzewa i cienie budynków;
2. szczegóły cząsteczek;
3. zagadki 7–8, które przechodzą do Piaskownicy jako wyzwania.

Nigdy nie tniemy warstwy nauki, quizu ani głównej pętli gry.

## English

One page that holds the whole project. Come back to it with every bigger prompt and update it when the project changes. Details: plan in [`docs/plan.md`](docs/plan.md), requirements in [`docs/requirements.md`](docs/requirements.md), decisions in [`docs/decisions.md`](docs/decisions.md), working rules in [`CLAUDE.md`](CLAUDE.md).

Status: step C3 (Sandbox) in progress; ramps (C3.3) built, waiting for the check; next climbing ramps, smooth curves and interchanges · MVP by the beginning of June 2027.

### 1. What and for whom

**Product:** a relaxing, professional educational game for Windows 10/11 (PL/EN) where, on a real OpenStreetMap city or your own map, you paint zones, build and change roads, and a four-step traffic model shows with colours and numbers where and at what time of day jams form (morning and afternoon rush hours, a quiet night), whether your fix helped and **why**, teaching the road hierarchy and traffic engineering jargon along the way.

**User:** school and university students interested in urban and transport planning (in class and self-study) and anyone curious about how city traffic works; they pick Beginner, Student or Professional and play on an ordinary school laptop.

### 2. Screens and data

**Screens** (✅ built · 🟨 in progress · ⬜ planned)

| Screen | What is on it | Status |
|---|---|---|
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
- **Settings:** language, theme, colours (per theme), player level, snapping switches, last OSM file, City/Sandbox mode.
- **Learning progress** (⬜): result of each question and its next review date (spaced repetition), finished puzzles.
- **City cache:** the road network built from the OSM file (safe to delete; it is rebuilt).
- **Fixed, read-only data:**
  - country profile (`data/profiles/pl.json`): classes, speeds, capacities, cross-sections, markings, LOS bounds, share of trips in each period of the day (per trip purpose and direction);
  - glossary (`data/glossary/terms.json`): term, short and long definition in PL/EN, level, related terms;
  - translations (`data/i18n/`).

### 3. Definition of done

1. On a clean Windows 10 machine without internet, the installer sets up an app that runs the whole loop smoothly on a weak laptop: import `.osm.pbf` → paint zones → calculate each period of the day → see the rush-hour jam → fix it → see why the fix helped, with a recalculation in seconds.
2. About 8 main puzzles can be played from start to their final quiz in Polish and English, in Polish and US road-class mode, and progress survives a restart.
3. Every term in the app is clickable and has a PL/EN glossary entry (about 80), study mode mixes term and maths questions with worked solutions, and no screen has missing text or text in the wrong language.

### 4. What we don't do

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
