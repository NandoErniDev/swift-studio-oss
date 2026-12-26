# Swift Studio — Projektstatus

Stand: 2026-12-15, Version 1.2.0, Ende Phase M.

## Was jetzt läuft

- GPUI-Fenster: Toolbar mit Tabs, Editor links, iPhone-Canvas rechts,
  Statuszeile unten.
- Editor auf einem Rope (ropey): Zeichen einfügen, löschen, Auswahl mit Maus und
  Shift, Kopieren/Ausschneiden/Einfügen, Undo/Redo (in Gruppen), Tabs,
  Speichern, Multi-Cursor (⌘D nächster Treffer, ⌘⌥↑/↓ Cursor darüber/darunter),
  Klammern und Anführungszeichen schliessen automatisch, Einrücken und
  Ausrücken, Zeilen ein-/ausklappen (Falten) mit Klick auf das Dreieeck oder
  ⌘⌥[ , Suchen und Ersetzen (⌘F, ⌘⌥F), Scrollen mit Trackpad und Tastatur.
- Syntaxfarben für Swift: Schlüsselwörter, Typen, Strings (auch mehrzeilig),
  Kommentare (auch Block), Zahlen, Attribute, Funktions- und Eigenschaftsnamen.
- Alles hell und dunkel (⌘⇧T).
- SourceKit-LSP: Vervollständigung (Ctrl+Leerzeichen), Hover (⌘⇧H oder Ctrl+H),
  Definition (⌘J oder ⌘-Klick), Symbole (Ctrl+Shift+O), Diagnosen mit roter
  Unterstreichung, Zähler und Meldung in der Statuszeile.
- Canvas: echte Geräte vom iPhone SE bis iPad Pro 11, Dynamic Island bzw.
  Notch, Statusleiste (9:41, Signal, Batterie), Home-Indikator, Gehäuserahmen.
  Zoom über Fit oder feste Stufen, Drehen mit ⌘⇧R, Gerätewechsel mit ⌘⌥←/→
  oder über die kleine Leiste über der Vorschau.
- Die Vorschau sieht aus wie iOS, nicht wie macOS: Schrift 17 pt als
  Grundgrösse (34 pt grosser Titel), Zeilen ab 44 pt in Karten mit 10 pt Ecken,
  Trennlinien mit Einzug, Navigation mit grossem Titel, Zurück-Pfeil mit
  Titel, Toggle im iOS-Grün, Slider, Segmented Control, Picker, Textfeld,
  Tastatur, Sheet mit Greifer, Alert und Tab-Bar unten. Siehe `IOSStyle.swift`.
- Alle Masse des iPhone 15 Pro stehen zentral in `DeviceMetrics.swift`:
  393 × 852 pt, 55 pt Ecken, 59/34 pt Safe Area, Statusleiste, Insel, Leisten,
  Listen, Schalter, Slider, Sheet, Alert, Tastatur und Schriftgrade. Ein aktives
  Textfeld zeigt unten die iOS-Tastatur; ein Menü-Picker öffnet seine Karte
  über der ganzen Seite.
- Das Beispiel `samples/Bibliothek` startet als kleine App mit zwei Tabs:
  Liste mit Suche und Detailseite, Formular im Blatt „Neu“, Formularseite mit
  Toggle, Segmented Control, Slider und Stepper. `samples/Einstellungen` ist
  eine Einstellungen-App mit Allgemein/Fotos, Profil-Blatt und Seiten.
- Die Vorschau scrollt wie ein iPhone: Trackpad und Magic Mouse folgen dem
  Finger unabhängig von „Natürliches Scrollen“; das Mausrad scrollt in
  Radrichtung. Phasen, Schwung und Ort bleiben erhalten.
- `⌘Q` speichert alle geänderten Dateien und das Layout und beendet die App,
  auch aus der Vorschau und bei offenem Prompt.
- Ziehbarer Trenner zwischen Editor und Vorschau; das Layout (Trenner, Gerät,
  Ausrichtung, Zoom, Theme) wird in `.swiftstudio/session.json` gemerkt.
- Die Vorschau ist eine echte SwiftUI-Ansicht im App-Prozess (`PreviewKit` als
  dynamische Bibliothek, Kindfenster über dem Geräte-Rechteck). Klicks, Ziehen,
  Tippen, Scrollen, Tabs und Navigation wirken direkt: Knopf zählt hoch, Toggle
  schaltet, Slider zieht, Textfeld nimmt Zeichen an und „Hello, …" folgt,
  „Details" schiebt die Navigation, „Zurück" geht zurück.
- Klick→Bild 65–75 ms, Tippen→Bild 54–56 ms, Start bis erstes Bild 176–215 ms,
  Leerlauf 0,0 % CPU bei 100 MB. Kein Zusatzprozess, keine Simulator-Last.
- Die Teilmenge versteht `ForEach` (Bereiche und Arrays, auch mit
  `.filter { $0.contains(query) }`), `List` mit `.listStyle`, `Form`, `Section`,
  `Picker`, `.toolbar`, `sheet`, `alert`, `@Binding`, eigene View-Structs,
  `ScrollView`-Achsen, `.task`/`.onAppear`, `.animation`/`.transition`.
- Was die Vorschau nicht kennt, meldet sie mit Zeilennummer: rote
  Unterstreichung im Editor, Text in der Statuszeile, Platzhalter im Bild.
- Der Cursor im Textfeld blinkt; die Vorschau zeichnet ihn selbst, weil macOS
  hier das Blinken systemweit abgeschaltet hat.
- Erststart: `samples/Library/Library.swift` ist offen und die Vorschau steht.
- Echte Projektordner: `Ordner…` (`⌘O`) öffnet einen Dialog im Fenster,
  `⌘⇧O` listet die zuletzt geöffneten Ordner. Links steht ein Dateibaum; ein
  Klick lädt die Datei in einen Tab, `⌘P` sucht eine Datei im Ordner.
- Dateien: `⌘N` neu (Name eintippen), `⌘⌫` löschen (mit Rückfrage), `⌘S`
  schreibt, `⌘R` lädt neu. Ungespeicherte Änderungen markiert `•` im Tab und im
  Baum.
- Ändert sich eine offene Datei von aussen, erscheint eine Leiste mit
  „Neu laden" / „Überschreiben" / „Später". Ein sauberer Puffer lädt still neu.
- Diagnosen: rote Unterstreichung, Punkt im Rand und eine klickbare Zahl in der
  Statuszeile; `⌘E` öffnet die Liste, `Enter` springt zur Zeile.
- Einstellungen liegen global in
  `~/Library/Application Support/SwiftStudio/settings.json`, das Layout pro
  Ordner in `.swiftstudio/session.json` (Fallback ins Library-Verzeichnis, wenn
  der Ordner nicht schreibbar ist).
- `dist/Swift Studio.app` mit Icon, gebaut von `tools/bundle.sh`.
- Ordner öffnen zeigt das echte macOS-Panel (`NSOpenPanel` mit Laufwerken und
  Suche). Es läuft mit `begin` statt `runModal`, damit GPUI nicht doppelt
  ausgeliehen wird; die Wahl kommt über einen Kanal zurück.
- Mehrere Dateien: Tabs oben, Wechsel per Klick oder `⌘1`…`⌘9` ohne Verlust
  von Inhalt, Auswahl und Scrollposition. `⌘W` schliesst; ungespeicherte
  Änderungen fragen nach (Speichern / Verwerfen / Abbrechen).
- `⌘⇧F` sucht im ganzen Ordner: Treffer pro Datei mit Anzahl und Kontext,
  Klick oder `Enter` springt zur Zeile. `⌘F` bleibt die Suche in der Datei.
- Die Vorschau liest **alle** `.swift`-Dateien des Ordners (bis 600 KB,
  300 Dateien) und baut daraus einen Namensraum. Eigene Views, Modelle und
  Helfer aus anderen Dateien funktionieren; der Einstieg ist `ContentView`
  oder die View aus `WindowGroup { … }`.
- Eine zu grosse Datei wird an einer Zeilengrenze abgeschnitten, nicht
  übersprungen; die Statuszeile nennt die fehlenden Zeilen, die Dateien danach
  laufen weiter.
- Modelle werden gelesen: Felder mit Anfangswerten, Arrays von Modellen,
  `@Observable`/`ObservableObject` mit `@Published`, `static let`-Beispieldaten
  und `Codable`-Daten aus einer JSON-Datei im Ordner. Feldzugriffe,
  `Buch.alle.count`, Bindings in Felder und bedingte Werte funktionieren.
- Das Beispiel `samples/Bibliothek` zeigt eine Liste aus `buecher.json`, eine
  Detailseite und einen Favorit-Toggle.
- Verschachtelte Modelle (`Buch.autor.name`), Arrays in Modellen
  (`kapitel.count`), berechnete Eigenschaften (`preisText`, `preisProPaar`),
  Methoden (`beschreibung()`) und Formatierer für Währung und Datum laufen in
  der Vorschau. `sorted`, `filter` und `map` arbeiten auf den Beispieldaten.
- `@AppStorage("lieblingsbuch")` schreibt in echte `UserDefaults` mit einer
  Suite pro Projekt. Der Wert überlebt den Neustart und ist mit
  `defaults read` aussen sichtbar.
- Ein `.task` mit `online = await Netz.lade("https://…")` holt JSON mit
  `URLSession`; die Vorschau zeigt den Titel, bei Fehler „Keine Verbindung“.
- Das Beispiel hat „Im Internet suchen“ als optionalen Knopf in der Liste.
- Preview-Meldungen werden auf die aktive Datei zurückgerechnet.
- Ein Umbau (Tippen, externer Speichervorgang) behält den Zustand: die
  Vorschau bekommt nur bei geändertem Text oder Theme neuen Quelltext.
- Dateiänderungen kommen über FSEvents (kein Polling), auch für Dateien, die
  nicht offen sind; die Vorschau wird dann neu gebaut.
- Der Ordnerdialog ist ein Sheet am Hauptfenster; einen Picker im Fenster gibt
  es nicht mehr.
- Beispiel `samples/Buchladen`: App, Model, Liste, Detailseite und Sheet in
  fünf Dateien, als SwiftPM-Paket.

## Nächste Schritte

- **Offen aus L:** Der grosse Titel blendet an Ort aus statt mitzuscrollen;
  die Tab-Bar bleibt auf Detailseiten stehen; Seiten ohne `NavigationStack`
  haben keinen Statusleisten-Grund. Mehrere Tabs teilen sich einen
  Navigationsstapel.
- **Offen aus H:** Signatur und Notarisierung, Release-Build messen.
- **Offen aus F:** `@StateObject`/`@Observable`, `onChange`,
  `navigationDestination`.
- **Nächstes:** Sitzung mit offenen Tabs merken, Dateien umbenennen,
  Git-Status in der Seitenleiste.

## Bekannte Lücken (bewusst, Phase C)

- Der Editor ist auf Monospace ausgelegt (Menlo). Breite Zeichen (CJK, Emoji)
  verschieben die Cursorposition, weil die Spaltenbreite fest angenommen wird.
- Kein Zeilenumbruch, kein horizontales Scrollen mit der Maus, keine Minimap.
- Falten erkennt nur `{ }`-Blöcke, keine `#if`- oder Kommentarblöcke.
- Undo fasst Änderungen innerhalb von 600 ms zusammen; Auswahländerungen sind
  nicht Teil der Historie.
- Hover zeigt nur Text, kein Markdown-Layout. Die Position ist fix, nicht am
  Zeiger.
- SourceKit startet nur einmal beim App-Start; ein Absturz des Servers wird
  angezeigt, aber nicht neu gestartet.
- Vorschau-Teilmenge: VStack/HStack/ZStack/Group/ScrollView/List/Form/Section,
  Text, Image, Spacer, Divider, Button, TextField, Toggle, Slider, Stepper,
  Picker, TabView, NavigationStack, NavigationLink, Label, ForEach, sheet,
  alert; keine Gesten, kein `@StateObject`, kein `navigationDestination`.
- Die Vorschau wertet keine echten Datenquellen aus (`@Query`, `URLSession`);
  sie kennt Arrays und einfache Parameter.
- Ohne `libPreviewKit.dylib` (Debug-Lauf ohne Swift-Build) meldet `⌘O`, dass
  der Dialog die Bibliothek braucht.
- `xcodebuild` fehlt (nur CommandLineTools aktiv); GPUI nutzt `runtime_shaders`,
  weil das Metal-Toolchain-Addon für Xcode nicht installiert ist.

## Arbeitsweise für den nächsten Chat

```bash
cd /path/to/swift-studio
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
(cd swift/PreviewHost && swift build -c release)
cargo build
./target/debug/swiftstudio
```

- Tests: `cargo test` (20 Tests: Puffer, Editor, Highlighter, Tipp-Latenz).
- Ordnerdialog und FSEvents brauchen das App-Bundle bzw. die gebaute
  `libPreviewKit.dylib`.
- App bauen: `./tools/bundle.sh`, Ergebnis in `dist/Swift Studio.app`.
- Vorschau ohne Fenster: `python3 tools/bench_preview.py`
- App-Messung: `./tools/measure.sh target/debug/swiftstudio 10`
- Skriptete Aktionen für Screenshots: `SWIFTSTUDIO_DEMO=type|find|complete|break`
  zusammen mit `SWIFTSTUDIO_SMOKE_MS`.
- Nach grösseren Builds aufräumen (`cargo clean`, `.build`). Bei wenig freiem Speicher können Build-Artefakte gross werden. `sample/.build` (515 MB) entsteht durch sourcekit-lsp und ist
  löschbar.

