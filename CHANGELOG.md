# Änderungen

## 2026-12-15 — 1.2.0 (Phase M, feste iPhone-Masse, Tastatur, Scrollen)

### Neu

- **Masse an einer Stelle.** `DeviceMetrics.swift` hält alles für das iPhone
  15 Pro: 393 × 852 pt, 55 pt Ecken, 59/34 pt Safe Area, Statusleiste, Insel
  126 × 37 pt, Leisten, Listen, Schalter, Slider, Sheet, Alert, Tastatur
  (291 pt) und die Schriftgrade mit Laufweite. `IOSStyle.swift` und
  `Kit.swift` lesen nur noch `Device`; `canvas.rs` nutzt denselben Eckenradius.
- **Tastatur im Bild.** Ein aktives Textfeld zeigt unten die iOS-Tastatur
  (Buchstaben, 123, Leertaste, Return), darunter der Home-Indikator.
- **Menüs über allem.** Ein Menü-Picker öffnet eine Karte über der ganzen
  Seite, nicht abgeschnitten in einer Listenkarte; ein Klick daneben schliesst
  sie.
- **Beispiel `samples/Einstellungen`.** Einstellungen-App mit zwei Tabs:
  Allgemein (Profil, Toggles, Segmented Control, Slider, Seiten mit Textfeld,
  Speicher, Datenschutz), Fotos (horizontale Karten, Suche, Album-Seiten),
  Profil-Blatt mit Textfeld, Toggle und Button.
- **Scrollen wie iOS.** Trackpad und Magic Mouse folgen dem Finger, auch wenn
  „Natürliches Scrollen" in macOS aus ist; das Mausrad scrollt in Radrichtung.
  Phasen, Schwung und Ort bleiben erhalten.
- **⌘Q beendet zuverlässig.** Auch aus der Vorschau und bei offenem Prompt:
  alle geänderten Dateien und das Layout werden gespeichert, dann beendet sich
  die App. Zusätzlich sichert `cx.on_app_quit` das Speichern ab.

### Geprüft (Bundle 1.2.0, Bildschirmfotos)

- Scrollen in der Vorschau: +40 px scrollt die Einstellungen-Liste nach unten,
  −40 px zurück nach oben; auch Mausrad-Zeilen-Events bewegen die Liste.
- ⌘Q nach Klick in die Vorschau: Prozess endet mit Code 0, geänderte Datei ist
  gespeichert (Debug-App, `SWIFTSTUDIO_DEMO=type`).
- `samples/Einstellungen`: Allgemein dunkel mit grossem Titel, Karten,
  Toggeln, Segmented Control, Slider und Tab-Bar; gescrollter Zustand mit
  kleinem Titel.
- Bundle: 13 MB, 16–26 MB RSS, 0,0 % CPU im Leerlauf, 1,02 s bis zum ersten
  Bild, 3,9 ms Parsen, kein Hilfsprozess.

### Grenzen

- Echte Trackpad- und Maus-Events liessen sich nicht automatisiert prüfen;
  getestet wurden synthetische Events und die Feldlogik.
- Ein echtes iPhone-Foto zum 1:1-Vergleich fehlt.

## 2026-12-14 — 1.1.0 (Phase L, die Vorschau sieht aus wie iOS)

### Neu

- **iPhone-Optik statt macOS-Optik.** Die Vorschau zeichnet die Bedienelemente
  mit Apples iOS-Massen (`IOSStyle.swift`): Schrift 34/28/22/20/17/16/15/13/12/
  11 pt, Zeilen mindestens 44 pt, Karten mit 10 pt Ecken, Trennlinien mit 16 pt
  Einzug, Gruppen-Grund `#F2F2F7` hell und `#000000` dunkel.
- **Statusleiste, Dynamic Island, Home-Indikator** in Gerätegrösse: Uhr 17 pt,
  Insel 126 × 37 pt, Indikator 134 × 5 pt, Statusleiste 59 pt hoch.
- **Navigation**: grosser Titel 34 pt fett, der beim Scrollen zum 17-pt-Titel
  in der Leiste wird; Zurück-Pfeil mit dem Titel der vorigen Seite; Toolbar
  rechts.
- **Formulare**: Toggle im iOS-Grün (51 × 31), Slider mit 28-pt-Knopf,
  Segmented Control mit weissem Segment, Picker als Menü oder Rad, Stepper,
  Textfeld 36 pt hoch mit 10-pt-Ecken und iOS-Füllung.
- **Blätter und Alerts**: Sheet mit Greifer, 10-pt-Ecken und abgedunkeltem
  Hintergrund; Alert 270 pt breit mit gestapelten Knöpfen und Haarlinien.
- **Tab-Bar** unten (49 pt, Symbol 22 pt, Text 10 pt, gewählt in iOS-Blau).
- **Beispiel `samples/Bibliothek`** startet als kleine App: Tab „Katalog“
  (Liste, Suche, Detailseite, Blatt „Neu“ mit Formular) und Tab „Sammlung“
  (Toggle, Segmented Control, Slider, Stepper). Das Bundle bringt dieses
  Beispiel als ersten Ordner mit.
- Kleine Ausdrücke mehr: `Int(ziel * 100)`, `Int(x.rounded())`,
  `VStack(alignment: .leading)` und `HStack(alignment: .top)` wirken jetzt.

### Geprüft (in der App, Bildschirmfotos)

- Katalog dunkel und hell, Suche „Homo“ filtert auf „Homo Faber“, die
  Überschrift zählt mit, Detailseite mit Karten, Zurück-Pfeil „Bibliothek“.
- Blatt „Neues Buch“ mit Greifer, Textfeld, Toggle und Segmented Control; ein
  Klick daneben schliesst es.
- Tab „Sammlung“: grüner Toggle, Segmented Control, Slider, Stepper,
  „60 Prozent geschafft“.
- Debug-App: 100 MB Speicher, Leerlauf 0,0 % CPU, keine Hilfsprozesse.

### Grenzen

- Die Tab-Bar bleibt auf einer Detailseite stehen; iOS blendet sie je nach
  Einstellung aus.
- Der grosse Titel scrollt nicht mit dem Inhalt weg, er blendet an Ort aus.
- Eine Seite, die ohne `NavigationStack` beginnt, hat keinen Statusleisten-
  Grund; die Statusleiste selbst ist immer da.

## 2026-12-14 — 1.0.0 (Phase K, Modelle, Speicher und Netzwerk)

### Neu

- **Verschachtelte Modelle.** Ein Feld mit eigenem Typ wird zu einem Kind:
  `buch.autor.name` liest den Autor, `buch.kapitel.count` zählt das Array.
  JSON mit Objekten und Arrays wird entsprechend gelesen.
- **Rechnen in der Ansicht.** `buch.preis * 2`, `+ - * / %`, Klammern,
  `.count`, `first`; `ForEach` kann `.filter { $0.preis > 10 }`,
  `.sorted { $0.preis < $1.preis }` und `.map { $0.titel }`.
- **Berechnete Eigenschaften und Methoden.** `var preisText: String { … }` und
  `func beschreibung() -> String` werden mit ihrem Rumpf ausgewertet, auch mit
  `\(…)`-Interpolation und Feldern des Modells.
- **Formatierer.** `.formatted(.currency(code: "CHF"))`, `.number`,
  `.percent`, `.dateTime…` und `formatted(date:time:)`; Deutsch und `de_CH`
  (z. B. `CHF 12.90`, `1. März 2024`).
- **`@AppStorage` mit echtem Speicher.** Jedes Projekt hat eine eigene
  `UserDefaults`-Suite (`ch.naerdev.swiftstudio.preview.<hash>`). Werte
  überleben den Neustart, sind mit `defaults read` sichtbar und vermischen sich
  nicht zwischen Beispielen.
- **Netzwerk.** `.task { online = await Netz.lade("https://…") }` holt die
  Adresse mit `URLSession`, dekodiert JSON und setzt das erste Textfeld. Ohne
  Verbindung oder bei kaputtem JSON steht „Keine Verbindung“ statt eines
  Absturzes.
- **Beispiel `samples/Bibliothek`** mit allem: JSON-Liste, Suche, Detailseite,
  Favorit über `@AppStorage`, Währung und Datum, „Im Internet suchen“.

### Geprüft (in der App, Bildschirmfotos)

- Liste sortiert nach Preis (`CHF 7.50` … `CHF 14.00`), Suche „Homo“ filtert
  auf Homo Faber.
- Detailseite: `Der Process von Franz Kafka` (Methode), `Franz Kafka aus AT`
  (verschachtelt), `Erschienen: 1. März 2024`, `CHF 12.90 · für zwei: 25.8`,
  `3 Kapitel`.
- „Als Favorit merken“ setzt den Stern in der Liste; `defaults read` zeigt
  `lieblingsbuch = "Der Process"`; nach einem Neustart ist der Stern noch da.
- „Im Internet suchen“ zeigt `delectus aut autem` von jsonplaceholder; mit
  `http://127.0.0.1:9/` steht „Keine Verbindung“.

### Grenzen

- Nur der `.task`-Aufruf oben wird ausgeführt, nicht beliebiger asynchroner
  Code. Netzwerk braucht die Adresse als Zeichenkette im `.task`.

## 2026-12-14 — 0.9.0 (Phase J, echte Daten und ganze grosse Dateien)

### Neu

- **Modelle mit echten Daten.** `struct` mit Feldern und Anfangswerten, Arrays
  von Modellen, `@Observable`-Klassen und `ObservableObject` mit `@Published`
  werden gelesen. `static let beispiel = [Buch(titel: "…")]` liefert die Zeilen,
  `Buch.alle.count` zählt sie, `book.titel` zeigt ein Feld.
- **Codable-Daten aus JSON.** Steht in der Beispieldaten-Deklaration ein
  Dateiname (`static let alle: [Buch] = Buch.laden("buecher.json")`), liest die
  Vorschau die Datei aus dem Projektordner, füllt die Felder des Typs und zeigt
  die Liste. Unbekannte Schlüssel bleiben erhalten.
- **Bindings in Modelle.** `@Bindable var buch: Buch` mit
  `Toggle(…, isOn: $buch.favorit)` ändert das Objekt; Liste und Detailseite
  teilen es, deshalb folgt die Liste sofort. `@StateObject` und
  `@ObservedObject` gelten ebenfalls als Parameter.
- **`NavigationLink(destination:)`** zeigt jetzt die Beschriftung aus der
  Closure und schiebt die Ansicht aus dem Argument – vorher stand dort der
  Typname.
- **Bedingte Werte** (`buch.favorit ? "★" : "☆"`, auch als Farbe) werden
  ausgewertet; berechnete Listen (`var buecher: [Buch] { … .filter { … } }`)
  füllen `ForEach(buecher)`.
- **Grosse Dateien laufen weiter.** Statt eine zu grosse Datei ganz zu
  überspringen, wird sie an einer Zeilengrenze abgeschnitten; die Statuszeile
  sagt „91 905 Zeilen fehlen (Grenze 585 KB, Rest läuft)“, und die Dateien
  danach erreichen die Vorschau. Jede Datei lässt Platz für die folgenden.
- **Geräterahmen sitzt beim ersten Bild.** Das Vorschaufenster bleibt
  unsichtbar, bis die Geometrie da ist, und folgt dem Hauptfenster bei
  Verschieben und Grössenänderung. Ein Start im Hintergrund verschiebt den
  Rahmen nicht mehr.
- **JSON-Änderungen bauen die Vorschau neu**, ohne den Zustand (`suche`,
  `favorit`) zu verlieren; Dateien in `.build` lösen keinen Umbau mehr aus.
- **Beispiel `samples/Bibliothek`**: `@Observable`-Klasse `Buch`, JSON-Datei
  `buecher.json`, Liste mit Suche, Detailseite, Favorit per Toggle.

### Geprüft (in der App, Bildschirmfotos)

- Liste zeigt fünf Bücher aus `buecher.json` (Der Process, Siddhartha, Homo
  Faber, Die Verwandlung, Wilhelm Tell) mit Autor, Jahr und Stern.
- Klick auf „Homo Faber“ öffnet die Detailseite mit Titel, Autor, Jahr,
  Toggle und Hinweistext; Toggle an → „Steht auf der Merkliste“; zurück → der
  Stern der Zeile ist gefüllt.
- Suche: „Homo“ filtert auf eine Zeile.
- `buecher.json` ergänzt (6. Buch, Titel und Jahr geändert): Liste wächst, der
  Text ändert sich, ohne Neustart.
- Codeänderung an der Abschnittsüberschrift ändert das Bild sofort.
- Grosses Projekt (2,6 MB): Vorschau zeigt `ContentView`, Statuszeile nennt
  die fehlenden Zeilen.
- `cargo test`: 20 Tests grün; `cargo build` und `swift build` ohne Warnungen.

### Offen

- Die Vorschau liest JSON, ruft aber kein Netzwerk, keine Datenbank und kein
  `UserDefaults` auf.
- Beziehungen zwischen Modellen (`buch.autor.name`) und `@Query` fehlen.

## 2026-12-14 — 0.8.0 (Phase I, Vorschau über das ganze Projekt)

### Neu

- **Die Vorschau liest alle `.swift`-Dateien des Ordners.** `workspace::preview_project`
  hängt sie mit einer Kommentarzeile `// Datei: …` aneinander; der Parser baut
  daraus einen Namensraum. Damit funktionieren eigene View-Structs, Modelle und
  Helfer aus anderen Dateien, statt als Platzhalter zu erscheinen. Die aktive
  Datei kommt aus dem Puffer, also auch ungespeichert.
- **Grenze mit Meldung.** Über 600 KB oder mehr als 300 Dateien wird eine Datei
  übersprungen statt des ganzen Rests; die Statuszeile sagt zum Beispiel
  „Projekt zu gross, 1 Datei übersprungen (0 KB gelesen)“.
- **Diagnosen bleiben bei der richtigen Datei.** Die Zeilen des zusammengefügten
  Textes werden über die Dateigrenzen zurückgerechnet; nur Meldungen der aktiven
  Datei erscheinen als Unterstreichung.
- **Zustand bleibt beim Umbau.** `render_now` schickt nur neuen Text, wenn sich
  Quelltext oder Theme wirklich geändert haben; der `PreviewStore` behält seine
  Werte, `PreviewModel.appeared` verhindert doppelte `.task`-Läufe.
- **Änderungen an nicht geöffneten Dateien bauen die Vorschau neu.** FSEvents
  liefert die Pfade; die App prüft offene Puffer und baut bei `.swift`-Pfaden
  die Vorschau neu, auch wenn die Datei in keinem Tab liegt.
- **Ordnerdialog als Sheet.** `NSOpenPanel` hängt jetzt per
  `beginSheetModal(for:)` am Hauptfenster (vorher ein eigenes Fenster). Den
  Picker im Fenster gibt es nicht mehr; ohne `libPreviewKit.dylib` sagt die
  Statuszeile, dass der Dialog die Bibliothek braucht.
- **Alert über Sheet.** Ein Alert liegt jetzt über einem offenen Sheet und
  wird höher gesetzt, damit seine Buttons sichtbar bleiben.
- **Beispiel `samples/Buchladen`** als SwiftPM-Paket mit fünf Dateien:
  `App.swift` (`@main`), `Model.swift` (Daten + Modell), `ContentView.swift`
  (Liste, Suche, Toolbar, Sheet, Alert), `DetailView.swift` (Detailseite) und
  `EditSheet.swift` (Textfeld, Picker, Buttons).

### Geprüft (in der App, Bildschirmfotos)

- Liste zeigt die Bücher aus `Model.swift`, Detailseite öffnet mit dem Titel
  aus der Liste, „Zurück zur Liste“ geht zurück.
- „Neu“ öffnet das Sheet aus `EditSheet.swift`; Textfeld nimmt „Weit“ an,
  Picker schaltet auf „Novelle“, „Speichern“ öffnet den Alert aus
  `ContentView.swift`, „OK“ schliesst ihn.
- Externe Änderung an `Model.swift` (nicht offen): die Liste wächst auf sechs
  Bücher, Sheet-Werte (`Weit`, `Novelle`) bleiben erhalten.
- Hell und dunkel: Editor und Vorschau wechseln zusammen (⌘⇧T).
- `⌘O` zeigt das Panel als Sheet am Hauptfenster (Recents, iCloud, Orte,
  Suche, „Öffnen“).
- Grosses Projekt (1,6 MB Datei): Vorschau zeigt die View trotzdem, Statuszeile
  meldet die übersprungene Datei.
- `cargo test`: 19 Tests grün; `cargo build` ohne Warnungen; `swift build`
  ohne Warnungen.

### Offen

- Modelle werden nicht ausgewertet; die Vorschau kennt Arrays und einfache
  View-Parameter, keine echten Datenquellen.
- Eine sehr grosse Datei wird ganz übersprungen, nicht teilweise gelesen.

## 2026-12-14 — 0.7.0 (Phase H, mehrere Dateien und echter Dialog)

### Neu

- **Echter macOS-Ordnerdialog.** `⌘O` zeigt `NSOpenPanel` mit Laufwerken,
  Recents und Suche. Der Weg: `begin(completionHandler:)` statt `runModal` —
  kein verschachtelter Runloop, also kein zweiter Borrow der GPUI-App. Die
  Wahl kommt über einen Kanal in die App zurück und `set_folder` läuft danach
  im normalen UI-Durchlauf. Fällt die Bibliothek aus, bleibt der Picker im
  Fenster als Ersatz.
- **Tabs für offene Dateien.** Ein Klick auf einen Tab oder `⌘1`…`⌘9`
  wechselt; Inhalt, Auswahl und Scrollposition der Datei bleiben erhalten.
  `⌘W` schliesst den aktiven Tab; bei ungespeicherten Änderungen fragt eine
  Karte: `Enter` speichert, `⌘D` verwirft, `Esc` bricht ab.
- **Suchen im Ordner** mit `⌘⇧F`: Treffer pro Datei mit Anzahl, vier Zeilen
  Kontext je Datei, Klick oder `Enter` springt zur Zeile, `⇧Enter` rückwärts.
  `⌘F` sucht weiter nur in der aktiven Datei.
- **Vorschau zeigt den Einstiegspunkt.** Die App sucht die Datei mit `: App`
  bzw. `@main`, liest den Namen in `WindowGroup { … }` und zeigt die Datei,
  die diese View definiert. Ist die aktive Datei nur eine View, bleibt die
  Vorschau beim Einstieg. Wechselt der Inhalt der Vorschau nicht, wird sie
  nicht neu gebaut — der Zustand (`@State`) bleibt beim Tabwechsel.
- **FSEvents statt Polling.** Der 900-ms-Timer ist weg. Ein FSEvents-Stream
  (eigener Thread, `CoreServices`) meldet Änderungen; die App prüft danach nur
  die geöffneten Dateien und zeigt bei einem schmutzigen Puffer die
  Konfliktleiste. Gemessen: Ereignis bis erledigt 0,3–1,5 ms.
- `dist/Swift Studio.app` neu gebaut (0.7.0).

### Geprüft (in der App, Bildschirmfotos)

- `⌘O` öffnete das echte Panel (Fenster „Open", 880×448) mit Seitenleiste
  (Recents, iCloud, Orte), „Sources" gewählt, „Öffnen": der Baum zeigt
  danach `Sources` mit beiden Dateien. Kein Absturz.
- Tabwechsel: `CApp.swift` geöffnet, Vorschau zeigte weiter `ContentView`
  mit „Zähler: 2", das vor dem Wechsel zweimal geklickt wurde.
- `⌘W` auf einer geänderten Datei: Karte „… hat ungespeicherte Änderungen",
  „Verwerfen" schloss den Tab, die Datei blieb auf der Platte unverändert.
- `⌘⇧F` + „Text": „2 Treffer in 1 Datei", Treffer bei Zeile 8 und 9,
  Klick springt hin.
- Externe Änderung an einer geänderten Datei: Konfliktleiste erschien,
  `[watch] event handled after 0.3 ms` im Log; „Neu laden"/„Überschreiben"
  wirken, eine saubere Datei lädt still neu.
- Baum auf- und zuklappen per Klick auf das Dreieck.
- `cargo test`: 19 Tests grün; `cargo build` ohne Warnungen.

### Offen

- Der Ordnerdialog ist nur über das Bundle echt; ein Debug-Lauf ohne
  `libPreviewKit.dylib` nutzt weiter den Picker im Fenster.
- Das Panel ist nicht als Sheet am Fenster, sondern ein eigenes Fenster
  (`begin`). Das ist der Preis für den Weg ohne `runModal`.

## 2026-12-14 — 0.6.0 (Phase G, echte Projekte)

### Neu

- Sheet: ein Klick auf den abgedunkelten Hintergrund schliesst es, ein Klick auf
  die Karte nicht.
- `TextField` in einem Alert wird gerendert: das Feld steht über den Buttons,
  nimmt Zeichen an und schreibt über die Bindung in `@State`.
- Ordner öffnen mit einem Dialog im Fenster (`Picker`). Das AppKit-Panel
  (`NSOpenPanel`, `runModal`) geht nicht: im GPUI-Callback leiht es die App
  zweimal aus und der Prozess bricht ab (`RefCell already borrowed`). `⌘O`
  öffnet den Dialog, `⌘⇧O` listet die zuletzt geöffneten Ordner.
- Sidebar links (196 px): Ordner, Zuletzt, Dateibaum, `+ Datei`, `Löschen`. Ein
  Klick auf eine Datei lädt sie in einen Tab; ungespeicherte Änderungen zeigt
  der Tab und der Baum mit `•`.
- `⌘N` legt eine Datei an (Name eintippen, `Enter`), `⌘⌫` löscht die gewählte
  Datei nach Rückfrage, `⌘P` sucht eine Datei im Ordner.
- `⌘S` schreibt auf die Platte. Ändert sich eine offene Datei von aussen, zeigt
  eine Leiste über dem Editor „Neu laden" / „Überschreiben" / „Später"; `⌘R`
  lädt neu, `⌘S` überschreibt. Ein sauberer Puffer lädt still neu.
- Der Disk-Watcher läuft in einem eigenen Thread und stempelt nur Pfade; die App
  wird erst bei einer echten Änderung angefasst. Vorher brach ein Timer im
  UI-Thread mit `AppCell::borrow_mut` ab.
- Diagnosen: rote Unterstreichung, Punkt im Rand, die Zahl in der Statuszeile ist
  klickbar; `⌘E` öffnet die Liste, `Enter` springt zur Zeile (`Ln 6, Sp 18`).
- Einstellungen global in `~/Library/Application Support/SwiftStudio/settings.json`
  (`folder`, `recent`), das Layout pro Ordner in `.swiftstudio/session.json`.
- `tools/bundle.sh` und `tools/make_icon.swift` bauen `dist/Swift Studio.app`:
  Icon, `libPreviewKit.dylib` neben der Binärdatei, ad-hoc signiert,
  `ch.naerdev.swiftstudio`.
- README neu: Start, Tastentabelle, was die Vorschau kann und nicht kann.

### Geprüft (in der App, Bildschirmfotos)

- Sheet öffnen, Hintergrund anklicken: zu (`showSheet` `true` → `false`); Klick
  auf „Schliessen" schliesst ebenso, ein Klick auf die Karte nicht.
- Alert öffnen: das Feld zeigt „Alt"; tippen ergänzt „Neu", „OK" schliesst und
  der Text dahinter lautet „Name: AltNeu".
- Ordner über den Dialog wechseln (`/tmp/ws` → `A`): Baum zeigt
  `A > Sources > Main.swift`, Vorschau „Projekt A", der Knopf zählt auf
  „Zähler: 2".
- Tippen markiert den Tab mit `•`; `⌘S` schreibt (die Datei enthält den Text);
  `⌘N` + „Extra" legt `Extra.swift` an; `⌘⌫` + `Enter` löscht sie und schliesst
  den Tab.
- Externe Änderung: die Leiste erscheint; `⌘S` überschreibt (externer Text weg),
  `⌘R` lädt neu (externer Text da).
- SourceKit-Fehler `Cannot find 'unbekannterName' in scope`: Unterstreichung,
  Randpunkt, „1 Probleme"; `⌘E` + `Enter` springt auf Zeile 6.
- Hell und dunkel sauber; Fenster von 1180×780 auf 1016×680 gezogen, Layout
  hält, die Vorschau skaliert mit.
- `dist/Swift Studio.app` per `open` gestartet: Menü heisst „Swift Studio",
  Fenster und Vorschau laufen.
- `cargo test`: 19 Tests grün.

### Offen

- Der Ordnerdialog ist ein eigener Picker, kein macOS-Standarddialog: keine
  Laufwerke, keine Suche, keine Pfadeingabe.
- Die Vorschau zeigt weiter nur die aktive Datei.

## 2026-12-14 — 0.5.0 (Phase F, mehr SwiftUI)

### Neu

- Der Cursor im Vorschau-Textfeld blinkt (0,5 s an/aus). Auf diesem Mac schaltet
  die Systemeinstellung `PrefersNonBlinkingCursorIndicator` den Cursor in allen
  Apps ab; die Vorschau zeichnet ihre Einfügemarke deshalb selbst
  (`KitTextField.swift`, eigenes `NSTextField` mit Timer).
- Teilmenge erweitert: `ForEach` über Bereiche und Arrays (auch
  `items.filter { $0.contains(query) }`), `List` mit `.listStyle`, `Form`,
  `Section`, `Picker` (Menü und `.segmented`), `.toolbar` mit `ToolbarItem`,
  `sheet`, `alert`, `confirmationDialog`, `@State`/`@Binding`,
  `@Environment(\.dismiss)`, eigene `struct … : View` mit Parametern,
  `ScrollView(.horizontal)`, `Image(systemName:)`, `.task`/`.onAppear`,
  `.animation`/`.transition`, `.searchable`.
- Unbekannte Views und Modifier werden nicht mehr still verschluckt: der Parser
  sammelt Meldungen mit Zeilennummer, die App zeigt sie als rote
  Unterstreichung im Editor und als Text in der Statuszeile.
- Erststart: die App öffnet `samples/Library/Library.swift` und zeigt die
  Vorschau von selbst (176–215 ms bis zum ersten Bild).
- Neues Beispiel `samples/Library/Library.swift`: Liste mit Suche, Detailseite,
  Sheet mit Formular und Alert.

### Geprüft (von Hand)

- Suchen filtert live, Zeile öffnet die Detailseite, Zurück geht zurück,
  Sheet öffnet/speichert/schliesst, Alert zeigt sich und „OK" führt aus,
  Picker schaltet um.
- Klick→Bild 65–75 ms, Tippen→Bild 54–56 ms, Start bis Bild 176–215 ms.
- Fehlerzeilen stimmen (`TimelineView` → Zeile 10, `.onTapGesture` → Zeile 15).

### Offen

- Klick auf den Sheet-Hintergrund schliesst nicht.
- `TextField` in einem Alert wird nicht gerendert.

## 2026-12-14 — 0.4.0 (Phase E, echte Eingaben)

### Neu

- Die Vorschau läuft im App-Prozess: `PreviewKit` wird als dynamische
  Bibliothek gebaut und per `dlopen` geladen (`crates/app/src/native.rs`). Die
  SwiftUI-Ansicht sitzt in einem randlosen Kindfenster genau über dem
  Bild-Rechteck des Geräts und folgt Zoom, Gerät, Drehen und Trenner.
- Echte Eingaben statt Nachbau: Klicks, Ziehen, Tippen, Scrollen, Tabs,
  Navigation und Toggle gehen direkt an die SwiftUI-Ansicht. `PointerRequest`,
  der Socket-Host in der App und die `HitMap` sind gelöscht.
- Renderer: `List`, `TabView` mit `.tabItem`, `NavigationStack` mit
  `.navigationTitle` und Zurück-Knopf, `NavigationLink`, `Label`. Der Parser
  liest Modifier-Closures als Kinder.
- Statusleiste, Dynamic Island/Notch und Home-Indikator zeichnet SwiftUI, weil
  sie mit dem Zoom mitskalieren; `canvas.rs` zeichnet nur noch Gehäuse und
  Bild-Rechteck.
- Binding-Fehler behoben: `$name` wird als Schlüssel `name` gelesen. Vorher
  schrieben Textfeld und Slider in einen eigenen `$`-Schlüssel, sichtbar blieb
  der alte Wert.
- Zahlen in Texten werden auf zwei Stellen gekürzt („0,4" statt
  „0,40000000000000002").
- Beispiel (`sample/`) zeigt Tabs Home/Settings, Navigation mit Details,
  Liste mit zwölf Zeilen, Textfeld, Toggle, Slider und einen Knopf.

### Geprüft (von Hand, echte Klicks und Tasten)

- Zoom „−"/„Fit" und ⌘−/⌘=/⌘0; Gerätemenü per Klick (iPhone 16 Pro); Trenner
  ziehen bis 0,56; „Tap me" zählt; „Details"/„Zurück"; Tab-Wechsel;
  Toggle aus; Slider auf 0,98; Liste scrollt; Text tippen („BuffyZ") und
  „Hello, …" aktualisiert sich.
- Klick→Bild 63–99 ms (Median 92), Tippen→Bild 51–64 ms, Leerlauf 0,0 % CPU,
  118,8 MB. Zahlen in `docs/MEASUREMENTS.md`.

### Offen

- Der Cursor im Textfeld blinkt nicht (steht still); Fokus, Zeichen und
  Fokusring stimmen.

## 2026-12-14 — 0.3.0 (Phase D, Canvas und Eingaben)

### Neu

- `canvas.rs`: Geräteliste (iPhone SE, 13 mini, 15, 16 Pro, 16 Pro Max,
  iPad mini, iPad Pro 11), Dynamic Island, Notch, Statusleiste, Home-Indikator,
  Gehäuserahmen, Zoom (Fit oder feste Stufen), Drehen zwischen Hoch- und
  Querformat, kleine Leiste mit Gerätename, Zoom und Drehen.
- Layout wird gemerkt: Trennlinie, Gerät, Ausrichtung, Zoom und Theme liegen in
  `<projekt>/.swiftstudio/session.json` und werden beim Start geladen.
- Ziehbarer Trenner zwischen Editor und Vorschau (9 px Griff, 1 px Linie).
- Vorschau meldet ihre Grösse in Gerätepunkten an den Host; der Host rendert
  die passende Pixelgrösse (2×) und bekommt die Safe-Area-Ränder.
- Klick in die Vorschau: `Button` mit `@State` reagiert, die Vorschau kommt
  zurück (55–65 ms). Der Host kennt die Rechtecke der klickbaren Views
  (`HitMap` über `PreferenceKey`) und führt die Aktion direkt aus.
- Host läuft auf einer echten `NSApp`-Ereignisschleife; Rendern weiter auf dem
  Hauptthread, Lesen des Sockets im Hintergrund.

### Behoben

- `@State` sah in SourceKit-LSP wie ein Fehler aus, weil die Command Line Tools
  kein SwiftUIMacros-Plugin mitbringen. Der Host startet sourcekit-lsp jetzt mit
  `DEVELOPER_DIR` von Xcode, wenn der Aufrufer keins setzt.
- Pointer-Antworten setzten den Node-Zähler in der Statuszeile auf 0.
- `Button`-Closures wurden als Kind-Views geparst statt als Aktion.
- Klick-Position wurde bei runden Geräteecken nicht beschnitten.

### Werkzeuge

- `tools/test_click.py`: schickt ein Dokument an den Host, klickt ein Raster ab
  und meldet, wo sich das Bild ändert.

## 2026-12-14 — 0.2.0 (Phase C, Editor)

### Neu

- `buffer.rs`: Textpuffer auf einem Rope (ropey), Auswahlen als Anker/Kopf,
  Undo/Redo in Zeitgruppen, Ein-/Ausrücken ganzer Zeilenblocke,
  Wortnavigation, Faltberechnung in einem Durchgang.
- `highlight.rs`: eigener Swift-Scanner (Bytes, Zustand pro Zeile) für
  Schlüsselwörter, Typen, Strings, Kommentare, Zahlen, Attribute.
- `editor.rs`: Editor mit echter Textmessung (Monospace-Vorschub), Canvas-Paint
  für Selektionen, aktuelle Zeile, Suchtreffer, Cursor, Faltdreiecke,
  Diagnose-Unterstreichung. Maus-Hit-Test, Scrollen, Sichtbarkeit des Cursors.
- `theme.rs`: ruhige helle und dunkle Farbsätze.
- `lsp.rs`: SourceKit-LSP-Client (JSON-RPC über stdio, eigener Lesethread):
  Initialize, didOpen/didChange/didSave, Diagnosen, Completion, Hover,
  Definition, Symbole.
- Tabs, Speichern (⌘S), Suchen/Ersetzen (⌘F, ⌘⌥F, Ersetzen mit ⌘↩,
  alles ersetzen mit ⌘⌥↩), Multipel-Cursor (⌘D, ⌘⌥↑/↓), Falten (⌘⌥[,
  Klick aufs Dreieck), Theme-Wechsel (⌘⇧T, Start hell mit `SWIFTSTUDIO_LIGHT`).
- Aktiver Tab mit feiner Akzentlinie, Canvas-Bild an den Ecken beschnitten.
- Popups für Vervollständigung, Hover, Symbole und Dateiliste.
- `tests.rs`: 16 Tests für Puffer, Editor, Highlighter und ein Wächter für die
  Tipp-Latenz in einer 3 200-Zeilen-Datei.
- `sample/` als echtes SwiftPM-Paket, damit sourcekit-lsp indexieren kann.

### Messwerte (M1)

- Tastendruck in 3 200 Zeilen: Median 5,05 ms (vorher 97 ms).
- Highlighting: 4,5 ms → 1,5 ms.
- Tippen→Bild: 154 ms (120 ms Debounce + 34 ms), Start 292 ms.
- App 106 MB / 0,0 % CPU, Host 64 MB / 0,0 % CPU im Leerlauf.

### Behoben

- Pfadsuche relativ zur Binärdatei ging eine Ebene zu weit
  (`../../../` statt `../../`); Start aus einem anderen Ordner fand Host und
  Beispielprojekt nicht.
- Cursor sprang nach dem Ersetzen einer Auswahl an die falsche Stelle.
- Zeilennummern und Faltungsdreiecke lagen über der ersten Textspalte.

## 2026-12-14 — 0.1.0 (Phase A und B)

- Projekt angelegt (Cargo-Workspace + Swift-Paket).
- GPUI-Fenster mit Toolbar, Editor links, iPhone-Canvas rechts.
- `preview.rs`: Unix-Socket-Client, startet und steuert den Swift-Host.
- `swift/PreviewHost`: langlebiger SwiftUI-Prozess mit Lexer, Parser,
  Renderer, Offscreen-Rasterung und Socket-Server; `--snapshot <png>` zum
  Prüfen ohne App.
- Messwerkzeuge und erste Messwerte.
