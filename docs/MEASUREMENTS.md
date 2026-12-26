# Messungen

Alle Zahlen auf dem Zielgerät gemessen: MacBook Air M1, 8 GB RAM,
macOS 27.2.1, Swift 6.4.2, Rust 1.100.1. Rust-App als Debug-Build
(`debug = 0`, `incremental = false`), Swift-Host als `-c release`.

Werkzeuge: `tools/bench_preview.py`, `tools/measure.sh`, `cargo test`,
Logzeilen der App (`SWIFTSTUDIO_DEMO`, `SWIFTSTUDIO_SMOKE_MS`).

## Phase M — iPhone-15-Pro-Masse, Einstellungen-Beispiel, Scrollen und ⌘Q (2026-12-15)

Bundle 1.2.0, MacBook Air M1, 8 GB, Beispiel `samples/Einstellungen`
(4 Dateien, zwei Tabs, Profil-Blatt, Seiten).

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Speicher (RSS), Bundle 1.2.0 | 16–26 MB | `ps -o rss=`, 4–7 s nach Start, LSP fertig |
| Leerlauf-CPU | 0,0 % | `ps -o time=` über 5 s: 0,89 s → 0,89 s |
| Start bis Fenster | 643 ms | Log `[smoke] window opened after 643ms` |
| Start bis erstes Bild (Bundle) | 1,02 s | Log `[ready] first preview after 1.020s` |
| Vorschau parsen (`Einstellungen`, 4 Dateien) | 3,9 ms, 3 Knoten | Log `[preview] nodes=3 parse=3.9ms` |
| Fenster der Vorschau | 307 × 664 pt | Zoom 78 % von 393 × 852 pt |
| Bundle | 13 MB | `du -sh "dist/Swift Studio.app"` |
| Hilfsprozesse für die Vorschau | 0 | `ps aux` ohne `PreviewHost` |

Beobachtungen:

- Scrollen, Trackpad-Zweig: synthetische Präzisions-Events mit +40 px scrollen
  die Einstellungen-Liste nach unten, mit −40 px wieder ganz nach oben
  (Bildschirmfotos vorher/nachher). Die Richtung hängt nicht von „Natürliches
  Scrollen" ab; mit eingeschalteter Option folgt das echte Trackpad dem Finger.
- Mausrad: Zeilen-Events bewegen die Liste ebenfalls; die Feldlogik dreht
  `FixedPtDeltaAxis` und `DeltaAxis` nur, wenn das System die Richtung
  umgekehrt hat.
- ⌘Q: Prozess endet mit Code 0, ohne Debug-Option und nach einem Klick in die
  Vorschau. Eine geänderte Datei war danach gespeichert (Zeile 7, `// neu getippt`).
- Die Masse stehen zentral in `DeviceMetrics.swift`; die Gerätekrone in
  `canvas.rs` nutzt denselben Eckenradius (55 pt).

Grenzen: Echte Trackpad- und Maus-Hardware stand nicht zur Verfügung; geprüft
wurden synthetische Events und die Feldlogik. Ein echtes iPhone-Foto zum
1:1-Vergleich fehlt.

## Phase L — iOS-Optik (2026-12-14)

Debug-App, MacBook Air M1, 8 GB, Beispiel `samples/Bibliothek` (zwei Tabs,
Liste mit Suche, Detailseite, Blatt mit Formular).

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Speicher (RSS), Debug | 100 MB | `ps -o rss= -p $(pgrep -x swiftstudio)` |
| Speicher (RSS), Bundle 1.1.0 | 27–41 MB | dasselbe, nach dem Start |
| Leerlauf-CPU | 0,0 % | `ps -o pcpu=` über 5 s |
| Start bis erstes Bild (Bundle) | 843 ms | Log `[ready] first preview after 843ms` |
| Hilfsprozesse für die Vorschau | 0 | `ps aux \| grep PreviewKit` |
| Vorschau parsen (6 Dateien, JSON, Modelle) | 2,1 ms | Log `[preview] nodes=13 parse=2.1ms` |
| Fenster der Vorschau | 307 × 664 pt | Zoom 78 % von 393 × 852 pt |
| Erster Bildwechsel nach Klick | unter 200 ms | Bildschirmfoto 0,6 s nach dem Klick |

Beobachtungen:

- Die Optik kostet keinen zusätzlichen Prozess und keinen sichtbaren CPU-Anteil:
  alle Formen zeichnet SwiftUI im App-Prozess.
- Die Statusleiste, die Insel und der Indikator gehören zum Gerät und liegen
  immer über dem Inhalt; die Seite malt nur den Streifen dahinter.
- Hell und dunkel folgen den iOS-Systemfarben; ein Bildschirmfoto in beiden
  Themes sieht wie ein iPhone aus.

## Phase K — Modelle, Speicher und Netzwerk (2026-12-14)

Debug-App, MacBook Air M1, 8 GB, Beispiel `samples/Bibliothek` (5 Bücher,
verschachtelter Autor, Kapitel-Array).

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Vorschau parsen (5 Dateien, JSON, Modelle) | 1,6 ms | Log `[preview] nodes=13 parse=1.6ms` |
| Knoten der Startansicht | 13 | Statuszeile |
| Rendern beim Tippen | 2–3 ms | Log-Leiste `Tippen → Bild` |
| Netzwerk bis Text sichtbar | unter 1 s | Klick, Bildschirmfoto nach 6 s („delectus aut autem“) |
| Fehlerfall ohne Server | sofort „Keine Verbindung“ | `PreviewNetwork.run` gegen `127.0.0.1:9` |
| Favorit nach Neustart | vorhanden | `defaults read` + Bildschirmfoto mit gefülltem Stern |

Beobachtungen:

- Der Zustand `online` startet mit „Lädt…“ und wird nach der Antwort ersetzt;
  ein zweiter Besuch der Seite lädt nicht neu (`.task` läuft einmal pro Pfad).
- `@AppStorage` schreibt sofort in die Suite; `defaults read` zeigt den Wert
  noch während die Vorschau läuft.

## Phase J — echte Daten, grosse Dateien, Geräterahmen (2026-12-14)

Debug-App, MacBook Air M1, 8 GB.

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Parse `samples/Bibliothek` (4 Dateien + JSON) | 1,6–2 ms | `[preview] parse=…` |
| JSON-Daten in der Vorschau | 5 Bücher, 1 Listenseite | Bildschirmfoto |
| Änderung an `buecher.json` bis neues Bild | unter 3 s (120 ms Debounce + Parse) | Bildschirmfoto, `[preview]` |
| Grosses Projekt (`/tmp/big`, 2,6 MB) | 91 905 Zeilen fehlen, `ContentView` läuft | Statuszeile, Bildschirmfoto |
| Tests | 20 grün | `cargo test` |
| Grösse `dist/Swift Studio.app` | 12 MB | `du -sh` |

### In der App geprüft (echte Klicks und Tasten, Bildschirmfotos)

- Liste: fünf Bücher aus `buecher.json` mit Autor, Jahr, Stern.
- Detailseite über den Zeilenklick; Toggle an → „Steht auf der Merkliste“;
  zurück → der Stern der Zeile ist gefüllt (dasselbe `Record`).
- Suche „Homo“ filtert auf eine Zeile.
- `buecher.json` ergänzt (6. Buch, Titel/Jahr geändert): Liste wächst ohne
  Neustart, die Suche bleibt.
- Abschnittsüberschrift im Code geändert: „REGAL · 6 BÜCHER“ sofort im Bild.
- Geräterahmen sass beim ersten Bild; Klicks trafen Zeile, Toggle und Zurück.
- 2,6-MB-Projekt: Vorschau zeigt `ContentView`, Statuszeile nennt die
  fehlenden Zeilen („Grenze 585 KB, Rest läuft“).

### Offen

- Kein Netzwerk, keine Datenbank, keine `UserDefaults`; verschachtelte
  Modelle fehlen.

## Phase I — projektweite Vorschau, Sheet, Beispiel (2026-12-14)

Debug-App, MacBook Air M1, 8 GB.

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Dateien in `samples/Buchladen` | 5 | `preview_project`, Statuszeile „5 Dateien“ |
| Knoten der Buchladen-Vorschau | 6 | Kopfzeile (`live · 6 Nodes`) |
| Grenze | 600 KB, 300 Dateien | `PREVIEW_LIMIT`, `PREVIEW_FILE_LIMIT` |
| Grosses Projekt (`/tmp/big`, 587 KB) | übersprungene Datei gemeldet, Vorschau zeigt die View | Bildschirmfoto, Statuszeile |
| Tests | 19 grün | `cargo test` |

### In der App geprüft (echte Klicks und Tasten, Bildschirmfotos)

- Liste zeigt die Bücher aus `Model.swift` (Der Process, Siddhartha, Homo Faber,
  Die Verwandlung, Maria Stuart, Wilhelm Tell) — kein Platzhalter.
- Detailseite (`DetailView.swift`) öffnet mit dem gewählten Titel, „Zurück zur
  Liste“ geht zurück.
- „Neu“ öffnet das Sheet aus `EditSheet.swift`; Textfeld nimmt „Weit“ an,
  Picker schaltet auf „Novelle“, „Speichern“ zeigt den Alert aus
  `ContentView.swift`, „OK“ schliesst ihn.
- Externe Änderung an `Model.swift` (Datei nicht offen): Liste wächst auf sechs
  Bücher, Sheet-Werte bleiben (`Weit`, `Novelle`).
- Hell (`⌘⇧T`) und dunkel: Editor, Kopfzeile und Vorschau wechseln zusammen.
- `⌘O`: Panel als Sheet am Hauptfenster, Hauptfenster bleibt sichtbar.
- SourceKit nach dem Umzug ins SwiftPM-Paket: nur noch echte Meldungen
  (`.topBarTrailing` gab es nicht auf macOS, im Beispiel entfernt).

### Offen

- Modelle werden nicht ausgewertet; die Vorschau kennt Arrays und einfache
  View-Parameter, keine echten Datenquellen.
- Eine zu grosse Datei wird ganz übersprungen, nicht teilweise gelesen.

## Phase H — mehrere Dateien, echter Dialog, FSEvents (2026-12-14)

Debug-App, MacBook Air M1, 8 GB.

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| FSEvents bis `check_disk` erledigt | 0,3–1,5 ms | Logzeile `[watch] event handled after …`, drei Ereignisse |
| Tests | 19 grün | `cargo test` |
| Grösse `dist/Swift Studio.app` | 12 MB | `du -sh` |

### In der App geprüft (Bildschirmfotos)

- `⌘O` zeigt das echte `NSOpenPanel` (Fenster „Open", 880×448) mit Recents,
  iCloud, Orten und Suche; „Sources" gewählt, „Öffnen" übernimmt den Ordner.
- Tabs: `CApp.swift` geöffnet, Vorschau blieb bei `ContentView` mit „Zähler: 2".
- `⌘W` mit Änderung zeigt die Rückfrage; „Verwerfen" schliesst, die Datei
  bleibt auf der Platte unverändert.
- `⌘⇧F` + „Text": „2 Treffer in 1 Datei", Treffer bei Zeile 8 und 9.
- Externe Änderung: Konfliktleiste sofort, saubere Datei lädt still neu.

### Offen

- (in Phase I behoben: Panel als Sheet, projektweite Vorschau)

## Phase G — echte Projekte (2026-12-14)

Debug-App, MacBook Air M1, 8 GB.

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Start bis Fenster sichtbar | 93–160 ms | `[smoke]`-Log, mehrere Starts |
| Start bis erstes Vorschaubild | 164–250 ms | `[ready]`-Log |
| Tests | 19 grün | `cargo test` |
| Grösse `dist/Swift Studio.app` | 12 MB | `du -sh` |

### In der App geprüft (echte Klicks und Tasten, Bildschirmfotos)

- Sheet: öffnen, auf den Hintergrund klicken → `showSheet` `true` → `false`.
- Alert: Feld zeigt „Alt", tippen ergänzt „Neu", „OK" schliesst, dahinter steht
  „Name: AltNeu".
- Ordnerwechsel über den Dialog, Datei anklicken, tippen (`•` im Tab),
  `⌘S` schreibt, `⌘N` legt an, `⌘⌫` löscht.
- Externe Änderung: Leiste, `⌘S` überschreibt, `⌘R` lädt neu.
- SourceKit-Fehler: Unterstreichung, Randpunkt, „1 Probleme", `⌘E` + `Enter`
  springt auf Zeile 6.

### Offen

- Der Ordnerdialog ist ein eigener Picker, kein macOS-Panel (siehe
  `ARCHITECTURE.md`).
- Der Disk-Watcher prüft alle 900 ms.

## Phase F — mehr SwiftUI, Cursor, Beispiel (2026-12-14)

Debug-App, MacBook Air M1, 8 GB. Gemessen am 2026-12-14 zwischen 05:30 und 06:40.

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Start bis Fenster sichtbar | 105–124 ms | `[smoke]`-Log, zwei warme Starts |
| Start bis erstes Vorschaubild | 176–215 ms, Median 196 ms | `[ready]`-Log, ohne Klick |
| Klick→Bild (Zeile → Detail → zurück, 10 Läufe) | 65–75 ms | Bildschirmfotos des Kindfensters bis zum ersten geänderten Pixel |
| Tippen→Bild (Suche filtert die Liste, 3 Läufe) | 54–56 ms | dito, ein Zeichen per `CGEvent` |
| Leerlauf | 0,0 % CPU | `ps` |

- Das erste Vorschaubild erscheint jetzt von selbst, ohne Klick: die App öffnet
  `samples/Library/Library.swift` und rendert sofort (176–215 ms ab Prozessstart).
- Klick und Tippen sind schneller als in Phase E (dort 63–99 ms bzw. 51–64 ms),
  weil die Vorschau jetzt eine echte Ansicht ist und keine Bilder mehr entstehen.

### Cursor im Textfeld

Der Cursor blinkt jetzt, mit 0,5 s an und 0,5 s aus. Belegt mit Bildfolgen des
Vorschaufensters: 12 Aufnahmen im Abstand von 0,22 s zeigen abwechselnd zwei
verschiedene Bilder (Cursor sichtbar / unsichtbar).

Ursache der früheren Lücke: Auf diesem Mac ist
`defaults read com.apple.Accessibility PrefersNonBlinkingCursorIndicator` gleich
`1`, also der System-Cursor blinkt in **allen** Apps nicht. Ein eigener Test mit
einem nackten `NSTextField` in einer normalen App blieb über 2 s ebenfalls
stehen. Deshalb zeichnet die Vorschau ihren Cursor selbst: `KitTextField` ist
ein `NSTextField` mit eigenem Timer und eigener Einfügemarke, der System-Cursor
wird darunter ausgeblendet.

### Von Hand geprüft (echte Klicks und Tasten, Beispiel `samples/Library/Library.swift`)

- Tippen in „Buch suchen" filtert die Liste über
  `ForEach(books.filter { $0.contains(query) }, id: \.self)` live.
- Klick auf eine Zeile öffnet `BookDetail` (eigener View mit Parameter), Titel
  „Buch", Buch-Symbol, „Zurück zur Liste" und der Chevron gehen zurück.
- „Neu" in der Toolbar öffnet das Sheet „Neues Buch"; Tippen in „Titel" schreibt
  über `@Binding` in den Parent; „Speichern" setzt den Hinweistext, schließt das
  Sheet und zeigt den Alert; „OK" führt die Aktion aus und schließt; „Fertig"
  schließt ebenfalls (`@Environment(\.dismiss)`).
- Segment-Picker „Alle / Roman / Novelle" schreibt seine Auswahl in `@State`.
- Fehlerzeilen: eine Datei mit `TimelineView` (Zeile 10) und `.onTapGesture`
  (Zeile 15) zeigt beide Meldungen als rote Unterstreichung an der richtigen
  Zeile, „2 Probleme" in der Statuszeile, und in der Vorschau den Platzhalter
  `<TimelineView>` statt eines stillen Verschwindens.

### Offen

- (in Phase G behoben: Sheet-Hintergrund und `TextField` im Alert)

## Phase E — Echte Eingaben in der Vorschau (2026-12-14)

Debug-App, MacBook Air M1, 8 GB. Gemessen am 2026-12-14 zwischen 04:00 und 05:30.

Die Vorschau läuft jetzt im App-Prozess: `PreviewKit` als dynamische Bibliothek,
`dlopen` in der App, eine echte `NSHostingView` in einem randlosen Kindfenster
über dem Geräte-Rechteck. Klicks und Tasten gehen an die echte SwiftUI-Ansicht,
nichts wird nachgebaut.

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Klick→Bild (Navigation, 10 Läufe) | 63–99 ms, Median 92 ms | Bildschirmfotos der Vorschau bis zum ersten geänderten Pixel |
| Tippen→Bild (6 Läufe, je 2 s Pause) | 51–64 ms | dito, Zeichen per `CGEvent` an das fokussierte Textfeld |
| Klick bis Zustand im Store | 1 ms | Kopfzeile der App (`Tippen→Bild`) |
| Rendern der Vorschau | 0,6 ms | Kopfzeile der App (`Render`) |
| App im Leerlauf | 118,8 MB, 0,0 % CPU | `ps -o rss=,%cpu=`, 10 s ohne Eingabe |
| Animation (Navigation) | Zwischenbilder sichtbar | 8 Aufnahmen in 0,4 s, Frame 2 zeigt die Überblendung |

- Die Messung nimmt das Kindfenster per `CGWindowListCreateImage` auf (rund 15 ms
  pro Aufnahme). Bei Läufen ohne Pause lieferte die Aufnahme manchmal noch das
  alte Frame; daher Ausreisser von 1,1–1,7 s. Mit 2 s Pause: 51–64 ms in allen
  sechs Läufen.
- Leerlauf bleibt bei 0,0 % CPU: kein Timer, kein Polling, die SwiftUI-Ansicht
  zeichnet nur bei Änderungen.
- Die Animationen laufen über `withAnimation` in der echten Ansicht; die
  Aufnahmen zeigen Zwischenzustände, nicht nur Start und Ende.

### Von Hand geprüft (echte Klicks und Tasten)

- Zoom in der Leiste: „−" 1,0 → 0,75 → 0,5, „Fit" → 0,0; ⌘−, ⌘=, ⌘0 dasselbe.
  Das Kindfenster folgt der Bildgrösse.
- Gerätemenü: Klick auf „iPhone 15" öffnet die Liste, Klick auf „iPhone 16 Pro"
  wechselt (`session.json` → `"device": "16pro"`), die Vorschau zeichnet neu.
- Trenner: Ziehen von 0,686 auf 0,56, danach in `session.json` gespeichert.
- Vorschau: „Tap me" zählt hoch (1, 2), „Details" schiebt die Navigation,
  „Zurück" geht zurück, Tabs Home/Settings wechseln.
- Toggle „Loud" springt auf aus, Slider zieht auf 0,98, die Liste scrollt mit
  dem Mausrad.
- Textfeld: Klick setzt den Fokus (blauer Ring), getippte Zeichen kommen an
  („BuffyZ"), „Hello, …" aktualisiert sich.
- Cursor: nach dem letzten Zeichen sichtbar, **blinkt aber nicht**.

### Offen

- Der Cursor im Textfeld steht still. Das Kindfenster ist key und main (geprüft),
  Run-Loop-Timer feuern (mit einem Test-Timer geprüft), AppKit startet den
  Blink-Timer des Feld-Editors in diesem Gastgeber-Prozess trotzdem nicht.
  Nächster Versuch: eigenes `NSTextField`-Subview statt SwiftUI-`TextField`,
  oder ein eigener Blink-Timer, der die Einfügemarke zeichnet.

## Phase D — Canvas und Eingaben (2026-12-14)

Debug-Build (wie Phase C), MacBook Air M1, 8 GB. Gemessen am 2026-12-14
zwischen 02:30 und 03:10 Uhr.

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Start bis Fenster sichtbar | 110 ms warm, 325 ms kalt | `[smoke]`-Log |
| Start bis erstes Vorschaubild | 365 ms warm, 1,58 s kalt | `[ready]`-Log |
| Tippen bis Bild (iPhone 15) | 177 ms gesamt | Frame-Log: 120 ms Debounce + 57 ms |
| Rendern im Host, Folge-Frames | 53–60 ms | Frame-Log, `render=` |
| Rendern im Host, erster Frame | 203 ms | Frame-Log, `render=` |
| Click bis neues Bild | 55–65 ms | Status-JSON der Pointer-Antwort |
| App im Leerlauf | 56 MB, 0,0 % CPU | `ps -o rss=,%cpu=` |
| Preview-Host im Leerlauf | 33 MB, 0,0 % CPU | `ps -o rss=,%cpu=` |
| Framegrösse iPhone 15 | 786×1704 = 5,1 MB | Status-JSON |
| Framegrösse iPhone 16 Pro Max | 880×1912 = 6,4 MB | Status-JSON |
| Grosse Datei im Editor | 186 000 Zeilen, Scrollen flüssig | SwiftUI.swiftinterface per ⌘J |

- Der Unterschied warm/kalt kommt von macOS (erster Start liest die Binaries von
  Platte). Der zweite Start derselben Binärdatei ist der realistische Wert.
- Ein Klick gegen ein SwiftUI-`Button` braucht 55–65 ms, davon rund 45 ms
  Wartezeit im Host (Ereignis verarbeiten, `settle`, rastern).
- Die Vorschau reagiert langsamer auf Klicks als der Editor auf Tasten, weil
  jeder Klick ein volles SwiftUI-Update plus Rasterung auslöst.

### Was am Klick-Weg nicht wie erwartet lief

Synthetische `NSEvent`s (`postEvent`, `sendEvent`) zeigen den gedrückten Zustand
eines Buttons, lösen aber die Aktion nicht aus: das Fenster des Hosts ist nie
key (die App ist `prohibited`), und SwiftUI schliesst eine Geste nur in einem
key window ab. Deshalb hält der Host die Rechtecke der klickbaren Views in einer
`HitMap` (über `PreferenceKey` aus der SwiftUI-Geometrie), sucht beim Klick das
Rechteck unter dem Punkt und führt die Aktion direkt aus. Das ist ohne Fokus-
wechsel möglich und ohne Bedienungshilfen-Rechte getestet.

## Phase C — Editor (2026-12-14)

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Tastendruck in 3 200-Zeilen-Datei | Median 5,05 ms, p90 5,33 ms | `cargo test typing_latency_in_a_large_file` |
| davon Syntax-Highlighting (ganze Datei) | 1,50 ms | `cargo test profile_edit_path` |
| davon `refresh` gesamt (Highlight, Faltungen, Zeilenliste) | 4,2 ms | dito |
| Tippen → neues Vorschaubild | 154 ms (120 ms Debounce + 34 ms) | Log `[frame] total` |
| Socket + Parsen + SwiftUI-Rasterung | 33 ms | Log `[frame] socket` |
| Start bis Fenster sichtbar | 89 ms | `measure.sh` |
| Start bis erstes Vorschaubild | 292 ms | `measure.sh` |
| App RAM / CPU im Leerlauf | 106 MB / 0,0 % | `measure.sh`, 12 s |
| Preview-Host RAM / CPU im Leerlauf | 64 MB / 0,0 % | `measure.sh`, 12 s |
| sourcekit-lsp RAM / CPU im Leerlauf | 81 MB / 1,3 % | `ps` |
| Tests | 16 grün | `cargo test` |

Beobachtungen:

- Der erste Start von sourcekit-lsp baut das SwiftPM-Beispielpaket
  (`sample/.build`, ca. 515 MB, 10–20 s). Danach antwortet die Vervollständigung
  in unter einer Sekunde. Die Bildvorschau läuft in dieser Zeit weiter
  (292 ms Start, unabhängig vom Language Server).
- Der Byte-Scanner für Syntaxfarben war der Flaschenhals: 4,5 ms vor der
  Optimierung, 1,5 ms danach. Faltungen wurden vorher pro Zeile neu gesucht
  (quadratisch, 97 ms pro Tastendruck) und laufen jetzt in einem Durchgang
  über den Rope.
- Frame-Log beim Tippen: Debounce 120 ms, Rest 30–70 ms. Der grössere Teil der
  Verzögerung ist Absicht (Debounce), nicht Rechenzeit.

## Phase B — Grundgerüst (2026-12-14)

| Was | Wert | Wie gemessen |
|-----|------|--------------|
| Start bis Fenster sichtbar | 104–166 ms | Log |
| Start bis erstes Vorschaubild | 344 ms | Log |
| Socket + Parsen + Rasterung | Median 41 ms, p90 43 ms | `bench_preview.py`, 20 Frames |
| Framegrösse | 786×1704 RGBA = 5,1 MB | Status-JSON |
| Host RAM beim Rendern | 167 MB | `bench_preview.py` |

## Noch nicht gemessen

- Tastatur und Maus: seit Phase D echt gemessen (CGEvent über die
  Bedienungshilfen-Rechte des Terminals). Die Zahlen stehen in der Tabelle oben
  und im Abschnitt „Echte Eingaben".
- Latenz der Vervollständigung nach dem Warmlauf.
- Lange Sitzungen, Speicherwachstum über Stunden.
- Release-Build (Phase H).
