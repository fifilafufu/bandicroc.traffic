# Bandicroc Traffic

**[Polski](#polski) · [English](#english)**

## Polski

Spokojna, profesjonalna gra edukacyjna na Windows 10/11 (PL/EN): na prawdziwym mieście z OpenStreetMap albo na własnej mapie budujesz drogi i sprawdzasz, gdzie powstają korki i dlaczego, ucząc się przy tym hierarchii dróg i żargonu inżynierii ruchu. Jest dla uczniów i studentów zainteresowanych planowaniem miast i transportem oraz dla każdego, kogo ciekawi ruch w mieście.

<!-- Zrzut ekranu: tutaj wstaw obraz, np. ![Bandicroc Traffic](docs/images/screenshot.png) -->

### Stan projektu

- Wersja 0.1.0, wczesna faza budowy. Nie ma jeszcze gotowego instalatora do pobrania.
- Teraz w budowie: krok C3, Piaskownica. Podkrok C3.3 (łącznice, które włączają się do drogi i z niej zjeżdżają, wzdłuż dodatkowego pasa) jest zbudowany i czeka na sprawdzenie.
- Następne kroki: C3.4 łącznice na wiadukt, C3.5 gładkie łuki, C3.6 zestaw węzłów drogowych, C3.7 dolny pasek narzędzi, potem C4 drogi z OpenStreetMap w nowym modelu dróg.
- Cel MVP: początek czerwca 2027. Szczegóły: [`docs/plan.md`](docs/plan.md).

### Funkcje

**Gotowe**

- Pasek górny: przełącznik Miasto / Piaskownica, profil kraju, motyw (Auto, Jasny, Ciemny), język PL/EN bez ponownego uruchamiania, ustawienia.
- Ustawienia kolorów: zestawy Domyślny, Deuteranopia, Protanopia i Tritanopia, własne kolory dla każdego motywu, legenda poziomu swobody ruchu (PSR). Kolor nigdy nie jest jedyną wskazówką.
- Profil kraju Polska: klasy dróg A, S, GP, G, Z, L, D z parametrami i źródłami, przycisk „Wczytaj ponownie”.
- Karty pojęć: każde podkreślone słowo otwiera wyjaśnienie i powiązane pojęcia.
- Pasek postępu z anulowaniem i zrozumiałe komunikaty błędów po polsku i angielsku.

**W budowie**

- Mapa miasta: otwarcie pliku `.osm.pbf` lub `.osm`, przytulna mapa, kliknięcie drogi pokazuje kartę drogi (klasa i skąd się wzięła, pasy, prędkość, przepustowość). Ponowne otwarcie tego samego pliku jest szybkie dzięki pamięci podręcznej.
- Piaskownica: rysowanie dróg, łuków i rond, mosty i tunele, podział i usuwanie dróg, cofnij/ponów, przyłączanie do wybranych pasów, łącznice z klinem, przyciąganie, podgląd budowanej drogi.

**Planowane**

- Książka (słownik według tematów), wybór poziomu (Początkujący, Student, Profesjonalista), postać Drogowca z podpowiedziami.
- Tryb nauki z quizem z pojęć i rachunków, widok hierarchii dróg.
- Malowanie stref i obszaru opracowania, czterostopniowy model ruchu, wyniki V/C i PSR z suwakiem pory dnia, cząsteczki ruchu.
- Około 8 głównych zagadek, plik projektu z autozapisem, tryb amerykańskich klas dróg (USA), instalator.

### Wymagania

- Windows 10 lub Windows 11, 64-bitowy.
- Microsoft Edge WebView2 Runtime (w Windows 11 jest wbudowany, w aktualnym Windows 10 zwykle też).
- Do uruchomienia ze źródeł:
  - Git;
  - Node.js 24 z npm 11 (sprawdzone na Node 24.22.0 i npm 11.19.1; Vite i Vitest wymagają co najmniej Node 22.12);
  - Rust stable z narzędziami MSVC (sprawdzone na Rust 1.99.1; Tauri 2 wymaga co najmniej Rust 1.90);
  - Visual Studio Build Tools z obciążeniem „Programowanie aplikacji klasycznych w języku C++”.
- Najważniejsze biblioteki (instalują się same, zob. `package.json` i `Cargo.toml`): Tauri 2, React 19, MapLibre GL 6, deck.gl 9, i18next 26, Vite 8, Vitest 5, TypeScript 7.

### Instalacja

Gotowego instalatora jeszcze nie ma, więc aplikację uruchamia się ze źródeł. Polecenia wpisuj w PowerShell.

**1. Zainstaluj narzędzia** (raz na komputerze). Po instalacji otwórz nowe okno PowerShell.

```powershell
winget install --id Git.Git -e
```

```powershell
winget install --id OpenJS.NodeJS.LTS -e --version 24.22.0
```

```powershell
winget install --id Rustlang.Rustup -e
```

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Jeśli brakuje WebView2 (zwykle tylko na starszym Windows 10):

```powershell
winget install --id Microsoft.EdgeWebView2Runtime -e
```

Sprawdź wersje:

```powershell
git --version; node --version; npm --version; rustc --version
```

**2. Pobierz projekt i zależności.** `npm ci` pobiera pakiety JavaScript, w tym wiersz poleceń Tauri. Pakiety Rusta pobierają się same przy pierwszym uruchomieniu.

```powershell
git clone https://github.com/fifilafufu/bandicroc.traffic.git
```

```powershell
cd bandicroc.traffic
```

```powershell
npm ci
```

**3. Uruchom aplikację.** Pierwsze uruchomienie kompiluje część w Ruście i może potrwać kilka minut. Następne są szybkie.

```powershell
npm run tauri dev
```

Aplikację zamykasz, zamykając jej okno (albo Ctrl+C w PowerShell).

**Druga droga: zbuduj instalator.** Polecenie tworzy instalator NSIS z instalatorem offline WebView2: `target\release\bundle\nsis\bandicroc.traffic_0.1.0_x64-setup.exe` (około 210 MB). Pierwsze budowanie pobiera NSIS i instalator WebView2.

```powershell
npm run tauri build
```

**Testy (opcjonalnie):**

```powershell
npm test
```

```powershell
cargo test --workspace
```

### Użytkowanie

**Uruchomienie.** Wpisz `npm run tauri dev` w folderze projektu. Otworzy się okno „bandicroc.traffic”.

**Plik z miastem.** Pobierz wycinek OpenStreetMap jako plik `.osm.pbf`:

- wycinek jednego miasta z BBBike: https://download.bbbike.org/osm/
- całe regiony z Geofabrik: https://download.geofabrik.de/ (pliki są dużo większe).

**Tryb Miasto.**

1. Na pasku górnym wybierz „Miasto”.
2. Kliknij „Otwórz plik OSM…” i wybierz plik `.osm.pbf` (albo `.osm`).
3. Pasek stanu na dole pokazuje postęp. Wczytywanie można anulować.
4. Przeciągaj mapę myszą, przybliżaj kółkiem albo przyciskami + i − w prawym dolnym rogu. Mapy nie da się obracać.
5. Kliknij drogę, żeby zobaczyć kartę drogi: klasa i skąd się wzięła, liczba pasów, prędkość w ruchu swobodnym, przepustowość.
6. Przycisk „Plik: …” na pasku górnym otwiera inny plik. Przy następnym uruchomieniu aplikacja sama otwiera ostatni plik.

W budowie: wygląd dróg miasta. Drogi z OSM zostaną przeniesione do nowego modelu dróg w kroku C4.

**Tryb Piaskownica.** Na pasku górnym wybierz „Piaskownica”. Po lewej jest panel narzędzi:

- **Droga:** kliknij początek, potem koniec. Koniec na innej drodze tworzy skrzyżowanie typu T, przecięcie drogi na tym samym poziomie tworzy skrzyżowanie czterowlotowe.
- **Łuk:** kliknij początek, punkt załamania i koniec.
- **Rondo:** kliknij środek. Drogi na tym samym poziomie, które przecinają pierścień, łączą się z nim. Promień ustawiasz w panelu (8–60 m).
- **Wybierz:** kliknij drogę, żeby zmienić jej klasę, pasy i poziom albo ją usunąć.
- **Podziel:** kliknij drogę, żeby podzielić ją na dwie części.
- Dla nowej drogi ustawiasz klasę, liczbę pasów w każdym kierunku (do 6) i poziom: Teren, Wiadukt albo Tunel.
- Jednokierunkowa droga dochodząca pod małym kątem z prawej staje się łącznicą. Pole „Klin łącznicy (m)” ustawia długość klina.
- Przyciąganie: Końce, Pasy, 15°, Równolegle, Siatka (5 m). Każde można włączyć i wyłączyć.
- Cofnij, Ponów, Wyczyść wszystko. Gdy droga ma więcej pasów, niż pozwalają przepisy, pojawia się uwaga, ale nic nie jest blokowane.
- Podgląd pokazuje budowaną drogę. Na czerwono, z powodem, jeśli nie da się jej zbudować.

W budowie: łącznice na wiadukt, gładkie łuki, zestaw węzłów, dolny pasek narzędzi.

**Pasek górny.** Od lewej: przełącznik Miasto / Piaskownica, przycisk pliku (tylko w trybie Miasto, po otwarciu pliku), „Profil: Polska”, motyw (Auto, Jasny, Ciemny), język (PL, EN), ikona zębatki (ustawienia).

**Ustawienia.** Wybierz zestaw kolorów (Domyślny, Deuteranopia, Protanopia, Tritanopia) albo własne kolory: kolorem lub kodem `#RRGGBB`. Każdy motyw ma własne kolory. „Przywróć” wraca do koloru z zestawu.

**Profil kraju.** Przycisk „Profil: Polska” pokazuje klasy dróg z prędkościami, liczbą pasów, przepustowością i źródłami wartości oraz zasady, według których drogi z OSM dostają klasę. Kliknij kod klasy, żeby otworzyć jej kartę pojęcia. Dostępny jest tylko profil Polski. Profil USA jest planowany.

**Karty pojęć.** Kliknij podkreślone słowo (albo naciśnij na nim Enter lub spację). Karta pokazuje wyjaśnienie i powiązane pojęcia. Planowane: książka ze słownikiem według tematów i tryb nauki z quizem.

### Sterowanie i skróty klawiszowe

| Klawisz lub akcja | Gdzie | Co robi |
|---|---|---|
| Przeciągnij lewym przyciskiem | mapa | przesuwa mapę |
| Kółko myszy, przyciski + i − | mapa | przybliża i oddala |
| Kliknięcie drogi | Miasto, Piaskownica (Wybierz) | pokazuje drogę i jej ustawienia |
| Esc | Piaskownica | anuluje rysowaną drogę, potem odznacza drogę |
| Prawy przycisk myszy | Piaskownica | anuluje rysowaną drogę |
| Ctrl+Z | Piaskownica | cofnij |
| Ctrl+Y albo Ctrl+Shift+Z | Piaskownica | ponów |
| Delete | Piaskownica | usuwa wybraną drogę |
| Tab | Piaskownica, przy końcu drogi o innej liczbie pasów | zmienia wyrównanie: lewa krawędź, środek, prawa krawędź |
| Przytrzymaj Alt | Piaskownica | na chwilę wyłącza przyciąganie |
| Enter albo spacja | podkreślone pojęcie | otwiera kartę pojęcia |
| Esc | karta pojęcia, ustawienia, profil kraju, okno błędu | zamyka okno |

### Gdzie są dane

Wszystkie foldery aplikacji są w `%LOCALAPPDATA%\com.bandicroc.traffic\`.

- **Ustawienia i Piaskownica:** w pamięci przeglądarki aplikacji (WebView2) w `EBWebView\`. Są tam język, motyw, kolory, przełączniki przyciągania, klin łącznicy, ostatni plik OSM, tryb Miasto/Piaskownica i narysowane drogi z Piaskownicy. Usunięcie tego folderu kasuje ustawienia i rysunek z Piaskownicy. Plik projektu z autozapisem jest planowany.
- **Pamięć podręczna miast:** `networks\*.network`, sieć dróg zbudowana z pliku OSM. Można ją bezpiecznie usunąć. Odbuduje się przy następnym otwarciu pliku.
- **Dziennik błędów:** `logs\bandicroc.log`.
- **Dane stałe, tylko do odczytu, w folderze `data\` projektu:** profil kraju `data\profiles\pl.json`, słownik `data\glossary\terms.json`, tłumaczenia `data\i18n\pl.json` i `en.json` oraz schematy JSON do ich sprawdzania. Aplikacja ich nie zmienia.

### Struktura projektu

```text
bandicroc.traffic/
├── crates/              rdzeń w Ruście, bez zależności od Tauri
│   ├── tm-roads/        model dróg Piaskownicy i ich geometria
│   ├── tm-osm/          import OpenStreetMap (.osm.pbf, .osm)
│   ├── tm-network/      sieć dróg: węzły, odcinki, połączenia
│   ├── tm-roadgfx/      nawierzchnie dróg i kształty skrzyżowań dla mapy miasta
│   ├── tm-profile/      wczytywanie i sprawdzanie profili kraju
│   ├── tm-project/      pamięć podręczna miast (później plik projektu)
│   ├── tm-jobs/         zadania w tle z postępem i anulowaniem
│   ├── tm-msg/          komunikaty jako klucze do tłumaczenia
│   ├── tm-core/         wspólne wejście do rdzenia
│   └── tm-assign/ tm-demand/ tm-diag/ tm-transit/ tm-zones/   model ruchu (planowany)
├── src-tauri/           okno aplikacji Tauri 2 i polecenia dla interfejsu
├── ui/                  interfejs: React, TypeScript, MapLibre, deck.gl
├── data/
│   ├── profiles/        profil kraju (pl.json) i jego schemat
│   ├── glossary/        słownik pojęć PL/EN i jego schemat
│   └── i18n/            tłumaczenia interfejsu (pl.json, en.json)
├── docs/                plan, wymagania, architektura, parametry, decyzje
├── scripts/             skrót na pulpit, uruchamianie, mostek podglądu, kopie instrukcji
├── osm/                 lokalne pliki OSM do testów (nie w Git)
├── SPEC.md              żywa specyfikacja projektu
├── CLAUDE.md            zasady pracy (AGENTS.md i .github/ to jej kopie)
├── Cargo.toml           obszar roboczy Rusta
├── package.json         skrypty npm i zależności JavaScript
└── vite.config.ts       budowanie interfejsu (Vite)
```

### Ograniczenia

Poza MVP są m.in.: inne środki transportu niż samochód, ruch ciężarowy, opóźnienia na skrzyżowaniach i sygnalizacja, popyt z danych o ludności, pobieranie miast z internetu, mikrosymulacja, model bezpieczeństwa ruchu, edytor parametrów klas, bardzo duże miasta, presja czasu, inne kraje niż Polska i USA oraz systemy inne niż Windows. Pełna lista: [`SPEC.md`](SPEC.md), sekcja 4.

Dziś dodatkowo: działa tylko profil Polski, Piaskownica nie ma jeszcze pliku projektu, a modelu ruchu i wyników jeszcze nie ma.

### Dokumentacja

- [`SPEC.md`](SPEC.md): żywa specyfikacja, czyli co i dla kogo, ekrany, dane, definicja „gotowe”, czego nie robimy.
- [`docs/plan.md`](docs/plan.md): plan budowy krok po kroku z testem „You should see” dla każdego kroku.
- [`docs/requirements.md`](docs/requirements.md): wszystkie uzgodnione wymagania.
- [`docs/decisions.md`](docs/decisions.md): dziennik decyzji z uzasadnieniami.
- [`CLAUDE.md`](CLAUDE.md): zasady pracy nad projektem, uruchamianie i testy.

### Zgłaszanie błędów

Zgłoś błąd jako zgłoszenie (issue) na GitHubie: https://github.com/fifilafufu/bandicroc.traffic/issues. Repozytorium jest na razie prywatne; zgłoszenia będą możliwe, gdy stanie się publiczne. Opisz kroki, które prowadzą do błędu, i to, co się stało. Dodaj zrzut ekranu i plik `%LOCALAPPDATA%\com.bandicroc.traffic\logs\bandicroc.log`.

### Licencja

PolyForm Noncommercial 1.0.0, zob. [`LICENSE`](LICENSE).

## English

A relaxing, professional educational game for Windows 10/11 (PL/EN): on a real OpenStreetMap city or your own map you build roads and see where traffic jams form and why, learning the road hierarchy and traffic engineering jargon along the way. It is for school and university students interested in urban and transport planning, and for anyone curious about how city traffic works.

<!-- Screenshot: add the image here, e.g. ![Bandicroc Traffic](docs/images/screenshot.png) -->

### Current status

- Version 0.1.0, early development. There is no ready-made installer to download yet.
- In progress: step C3, the Sandbox. Sub-step C3.3 (ramps merging on and leaving along a road, with an added lane) is built and waiting for its check.
- Next: C3.4 climbing ramps, C3.5 smooth curves, C3.6 interchange set, C3.7 bottom toolbar, then C4 OpenStreetMap roads in the new road model.
- MVP target: the beginning of June 2027. Details: [`docs/plan.md`](docs/plan.md).

### Features

**Built**

- Top bar: City / Sandbox switch, country profile, theme (Auto, Light, Dark), PL/EN language without a restart, settings.
- Colour settings: Default, Deuteranopia, Protanopia and Tritanopia presets, custom colours per theme, level of service (LOS) legend. Colour is never the only cue.
- Poland country profile: road classes A, S, GP, G, Z, L, D with their values and sources, a "Reload" button.
- Term cards: every underlined word opens an explanation and related terms.
- Progress bar with cancel, and clear error messages in Polish and English.

**In progress**

- City map: open an `.osm.pbf` or `.osm` file, cosy map, click a road to see its road card (class and why, lanes, speed, capacity). Opening the same file again is fast thanks to the cache.
- Sandbox: draw roads, curves and roundabouts, bridges and tunnels, split and delete roads, undo/redo, attach to chosen lanes, ramps with a taper, snapping, a preview of the road being built.

**Planned features**

- Book (glossary by topic), level choice (Beginner, Student, Professional), the road guy who gives hints.
- Study mode with a quiz on terms and maths, a road hierarchy view.
- Painting zones and the study area, the four-step traffic model, V/C and LOS results with a time-of-day slider, flow particles.
- About 8 main puzzles, a project file with autosave, US road-class mode, an installer.

### Requirements

- Windows 10 or Windows 11, 64-bit.
- Microsoft Edge WebView2 Runtime (built into Windows 11, and usually present on an up-to-date Windows 10).
- To run from source:
  - Git;
  - Node.js 24 with npm 11 (tested with Node 24.22.0 and npm 11.19.1; Vite and Vitest need at least Node 22.12);
  - Rust stable with the MSVC toolchain (tested with Rust 1.99.1; Tauri 2 needs at least Rust 1.90);
  - Visual Studio Build Tools with the "Desktop development with C++" workload.
- Main libraries (installed automatically, see `package.json` and `Cargo.toml`): Tauri 2, React 19, MapLibre GL 6, deck.gl 9, i18next 26, Vite 8, Vitest 5, TypeScript 7.

### Installation

There is no ready-made installer yet, so you run the app from source. Type the commands in PowerShell.

**1. Install the tools** (once per computer). Open a new PowerShell window afterwards.

```powershell
winget install --id Git.Git -e
```

```powershell
winget install --id OpenJS.NodeJS.LTS -e --version 24.22.0
```

```powershell
winget install --id Rustlang.Rustup -e
```

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

If WebView2 is missing (usually only on an older Windows 10):

```powershell
winget install --id Microsoft.EdgeWebView2Runtime -e
```

Check the versions:

```powershell
git --version; node --version; npm --version; rustc --version
```

**2. Get the project and its dependencies.** `npm ci` downloads the JavaScript packages, including the Tauri command line tool. The Rust packages download by themselves on the first run.

```powershell
git clone https://github.com/fifilafufu/bandicroc.traffic.git
```

```powershell
cd bandicroc.traffic
```

```powershell
npm ci
```

**3. Start the app.** The first start compiles the Rust part and can take several minutes. Later starts are fast.

```powershell
npm run tauri dev
```

Close the app by closing its window (or Ctrl+C in PowerShell).

**Second route: build the installer.** This makes an NSIS installer with the WebView2 offline installer: `target\release\bundle\nsis\bandicroc.traffic_0.1.0_x64-setup.exe` (about 210 MB). The first build downloads NSIS and the WebView2 installer.

```powershell
npm run tauri build
```

**Tests (optional):**

```powershell
npm test
```

```powershell
cargo test --workspace
```

### Usage

**Starting.** Run `npm run tauri dev` in the project folder. A window called "bandicroc.traffic" opens.

**A city file.** Download an OpenStreetMap extract as an `.osm.pbf` file:

- one city from BBBike: https://download.bbbike.org/osm/
- whole regions from Geofabrik: https://download.geofabrik.de/ (much larger files).

**City mode.**

1. In the top bar, choose "City".
2. Click "Open OSM file…" and choose an `.osm.pbf` (or `.osm`) file.
3. The status bar at the bottom shows the progress. You can cancel the import.
4. Drag the map with the mouse, zoom with the wheel or with the + and − buttons in the bottom right corner. The map does not rotate.
5. Click a road to see its road card: class and why it has that class, lanes, free-flow speed, capacity.
6. The "File: …" button in the top bar opens another file. On the next start the app opens the last file by itself.

In progress: the look of city roads. OSM roads move to the new road model in step C4.

**Sandbox mode.** In the top bar, choose "Sandbox". The tools panel is on the left:

- **Road:** click the start, then the end. Ending on another road makes a T-junction; crossing a road on the same level makes a crossroads.
- **Curve:** click the start, the bend point, then the end.
- **Roundabout:** click the centre. Roads on the same level that cross the ring join it. Set the radius in the panel (8–60 m).
- **Select:** click a road to change its class, lanes and level, or to delete it.
- **Split:** click a road to cut it in two.
- For a new road you set the class, the lanes in each direction (up to 6) and the level: Ground, Bridge or Tunnel.
- A one-way road meeting a road at a shallow angle from the right becomes a ramp. "Ramp taper (m)" sets the taper length.
- Snapping: Ends, Lanes, 15°, Parallel, Grid (5 m). Each one can be turned on or off.
- Undo, Redo, Clear all. If a road has more lanes than the regulation allows, a note appears, but nothing is blocked.
- The preview shows the road being built. It turns red, with the reason, if the road cannot be built.

In progress: climbing ramps, smooth curves, an interchange set, a bottom toolbar.

**Top bar.** From the left: the City / Sandbox switch, the file button (City mode only, after a file is open), "Profile: Poland", the theme (Auto, Light, Dark), the language (PL, EN), the gear icon (settings).

**Settings.** Choose a colour preset (Default, Deuteranopia, Protanopia, Tritanopia) or your own colours, with the colour picker or a `#RRGGBB` code. Each theme has its own colours. "Reset" goes back to the preset colour.

**Country profile.** The "Profile: Poland" button shows the road classes with speeds, lanes, capacity and the sources of the values, and the rules that give OSM roads their class. Click a class code to open its term card. Only the Poland profile is available. The US profile is planned.

**Term cards.** Click an underlined word (or press Enter or Space on it). The card shows the explanation and related terms. Planned: the book with the glossary by topic, and study mode with a quiz.

### Controls and keyboard shortcuts

| Key or action | Where | What it does |
|---|---|---|
| Drag with the left button | map | moves the map |
| Mouse wheel, + and − buttons | map | zooms in and out |
| Click a road | City, Sandbox (Select) | shows the road and its settings |
| Esc | Sandbox | cancels the road being drawn, then clears the selection |
| Right-click | Sandbox | cancels the road being drawn |
| Ctrl+Z | Sandbox | undo |
| Ctrl+Y or Ctrl+Shift+Z | Sandbox | redo |
| Delete | Sandbox | deletes the selected road |
| Tab | Sandbox, at the end of a road with a different lane count | changes the alignment: left edge, centred, right edge |
| Hold Alt | Sandbox | turns snapping off for a moment |
| Enter or Space | underlined term | opens the term card |
| Esc | term card, settings, country profile, error dialog | closes the window |

### Where data is stored

All app folders are in `%LOCALAPPDATA%\com.bandicroc.traffic\`.

- **Settings and the Sandbox:** in the app's browser storage (WebView2) in `EBWebView\`. This holds the language, theme, colours, snapping switches, ramp taper, last OSM file, City/Sandbox mode and the roads drawn in the Sandbox. Deleting this folder deletes the settings and the Sandbox drawing. A project file with autosave is planned.
- **City cache:** `networks\*.network`, the road network built from the OSM file. It is safe to delete. It is rebuilt the next time you open the file.
- **Error log:** `logs\bandicroc.log`.
- **Fixed, read-only data in the project's `data\` folder:** the country profile `data\profiles\pl.json`, the glossary `data\glossary\terms.json`, the translations `data\i18n\pl.json` and `en.json`, and the JSON schemas that check them. The app does not change them.

### Project structure

```text
bandicroc.traffic/
├── crates/              Rust core, with no dependency on Tauri
│   ├── tm-roads/        the Sandbox road model and its geometry
│   ├── tm-osm/          OpenStreetMap import (.osm.pbf, .osm)
│   ├── tm-network/      road network: nodes, edges, links
│   ├── tm-roadgfx/      road surfaces and junction shapes for the city map
│   ├── tm-profile/      loading and checking country profiles
│   ├── tm-project/      city cache (later the project file)
│   ├── tm-jobs/         background jobs with progress and cancel
│   ├── tm-msg/          messages as keys for translation
│   ├── tm-core/         common entry point to the core
│   └── tm-assign/ tm-demand/ tm-diag/ tm-transit/ tm-zones/   traffic model (planned)
├── src-tauri/           Tauri 2 app window and commands for the UI
├── ui/                  user interface: React, TypeScript, MapLibre, deck.gl
├── data/
│   ├── profiles/        country profile (pl.json) and its schema
│   ├── glossary/        PL/EN glossary of terms and its schema
│   └── i18n/            UI translations (pl.json, en.json)
├── docs/                plan, requirements, architecture, parameters, decisions
├── scripts/             desktop shortcut, launcher, preview bridge, instruction copies
├── osm/                 local OSM files for tests (not in Git)
├── SPEC.md              living spec of the project
├── CLAUDE.md            working rules (AGENTS.md and .github/ are copies)
├── Cargo.toml           Rust workspace
├── package.json         npm scripts and JavaScript dependencies
└── vite.config.ts       UI build (Vite)
```

### Limitations

Outside the MVP are, among others: transport modes other than the car, freight, junction delays and traffic signals, demand from population data, downloading cities from the internet, microsimulation, a road safety model, a road class parameter editor, very large cities, time pressure, countries other than Poland and the USA, and systems other than Windows. Full list: [`SPEC.md`](SPEC.md), section 4.

Today also: only the Poland profile works, the Sandbox has no project file yet, and there is no traffic model or results yet.

### Documentation

- [`SPEC.md`](SPEC.md): the living spec: what and for whom, screens, data, definition of done, what we don't do.
- [`docs/plan.md`](docs/plan.md): the step-by-step build plan, with a "You should see" test for every step.
- [`docs/requirements.md`](docs/requirements.md): all agreed requirements.
- [`docs/decisions.md`](docs/decisions.md): the decision log with reasons.
- [`CLAUDE.md`](CLAUDE.md): working rules for the project, running and testing.

### How to report bugs

Report a bug as an issue on GitHub: https://github.com/fifilafufu/bandicroc.traffic/issues. The repository is private for now; issues will be open once it is public. Describe what you did and what happened, and attach a screenshot and the file `%LOCALAPPDATA%\com.bandicroc.traffic\logs\bandicroc.log`.

### License

PolyForm Noncommercial 1.0.0, see [`LICENSE`](LICENSE).

---

Map data: © OpenStreetMap contributors (ODbL).
