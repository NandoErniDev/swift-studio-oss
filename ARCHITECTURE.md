# Swift Studio — Architektur

Ziel: eine leichtgewichtige, schnelle SwiftUI-Entwicklungsumgebung für macOS.
Links ein echter Swift-Editor, rechts eine Live-Vorschau im iPhone-Rahmen.
Kein Simulator. Kein Build pro Tastendruck.

## Aufbau

```
┌────────────────────────── swiftstudio (Rust, GPUI) ──────────────────────────┐
│  Toolbar                                                                     │
│  ┌─────────────── Editor (eigener Code) ───────────────┬── iPhone-Canvas ──┐ │
│  │ Rope, Cursor, Syntaxfarben, Falten                   │ Gehäuse + Bild   │ │
│  └──────────────────────────────────────────────────────┴───────────────────┘ │
│  native.rs  ── dlopen ──►  libPreviewKit.dylib                               │
└───────────────────────────────────┬──────────────────────────────────────────┘
                                    │ C-API im selben Prozess
┌───────────────────────────────────┴──────────────────────────────────────────┐
│  PreviewKit (Swift, dynamische Bibliothek)                                   │
│    Lexer → Parser (SwiftUI-Teilmenge) → Renderer (echte SwiftUI-Views)        │
│    NSHostingView in einem randlosen Kindfenster über dem Geräte-Rechteck      │
└──────────────────────────────────────────────────────────────────────────────┘
```

Die Vorschau ist kein Bild mehr, sondern eine lebende SwiftUI-Ansicht im
App-Prozess. `crates/app/src/native.rs` lädt `libPreviewKit.dylib` per `dlopen`
und spricht über eine kleine C-API mit ihr: `preview_attach`, `preview_set_source`,
`preview_set_geometry`, `preview_status`, `preview_set_callback`,
`preview_set_quit_callback`, `preview_detach`.
Damit gibt es keinen Socket, keinen zweiten Prozess und keine Bildübertragung.

## Warum kein Kompilieren

`swiftc` pro Tastendruck würde Sekunden brauchen. Statt dessen liest die
Bibliothek den Quelltext, bildet die SwiftUI-Teilmenge auf einen eigenen Baum ab
und baut daraus **echte** SwiftUI-Views. Knöpfe, Textfelder und Navigation
verhalten sich wie im fertigen Programm, weil es dieselben SwiftUI-Typen sind.

Die Teilmenge ist dokumentiert (siehe `PROJECT_STATUS.md`). Alles ausserhalb der
Teilmenge wird als Platzhalter `<Name>` gezeichnet und erzeugt eine Diagnose.

## Fenster und Geometrie

- `KitSurface` legt eine `NSHostingView` in ein randloses `KitWindow` und hängt
  es als Kindfenster über das Rechteck, das `canvas.rs` für den Bildschirm
  gemeldet hat. `canBecomeKey` und `canBecomeMain` sind `true`, damit Klicks,
  Tasten und der Fokusring ankommen.
- `canvas.rs` zeichnet nur noch Gehäuse und ein leeres Bild-Rechteck; Statusleiste,
  Dynamic Island/Notch und Home-Indikator zeichnet SwiftUI, weil sie mit dem
  Zoom mitskalieren müssen.
- Nach jedem Layoutwechsel (Zoom, Gerät, Drehen, Trenner) meldet die App das
  neue Rechteck per `preview_set_geometry`; das Fenster wird per `setFrame`
  nachgezogen, der Inhalt bekommt den Zoom als Geometrie und skaliert mit.
- Das Kindfenster bleibt unsichtbar (`alphaValue = 0`), bis die erste
  Geometrie ankommt, und merkt sie sich. Bei `didMove`/`didResize` des
  Hauptfensters setzt `KitSurface` dasselbe Rechteck noch einmal, deshalb steht
  der Geräterahmen auch beim Start im Hintergrund sofort richtig.
- `preview_status` liefert JSON mit Knotenzahl, Fehlermeldung und den
  `@State`-Werten; die App zeigt daraus Knoten und Fehler und schreibt die
  Werte in die Statuszeile.

## Finden der Bibliothek

`native.rs::find_kit()` sucht in dieser Reihenfolge:
`$SWIFTSTUDIO_PREVIEW_KIT`, dann neben der Binärdatei (App-Bundle),
`../Resources/libPreviewKit.dylib`, dann
`swift/PreviewHost/.build/release/libPreviewKit.dylib` im Projekt.

## Editor

- **Puffer** (`buffer.rs`): `ropey::Rope`, Positionen sind Zeichenindizes (nicht
  Bytes). Auswahlen sind Anker/Kopf-Paare; mehrere davon ergeben Multi-Cursor.
  Undo/Redo speichert Rope und Auswahlen; Änderungen innerhalb von 600 ms
  gehören zu einem Schritt.
- **Syntaxfarben** (`highlight.rs`): eigener Byte-Scanner mit Zustand pro Zeile
  (Blockkommentar, mehrzeiliger String). Läuft über die ganze Datei, 1,5 ms für
  3 200 Zeilen — deshalb ohne inkrementellen Cache.
- **Geometrie**: Menlo ist Monospace, also `x = Spalte × Vorschub`. Der
  Vorschub wird beim Start einmal per `shape_line("M")` gemessen. Damit sind
  Cursor, Auswahl, Treffer und Maus-Hit-Test dieselbe Rechnung.
- **Zeichnen**: ein `canvas()`-Element. Prepaint formt nur die sichtbaren
  Zeilen (`shape_line` mit Farb-Runs), Paint malt Hintergrund, aktuelle Zeile,
  Suchtreffer, Auswahlen, Text, Faltdreiecke, Diagnosen und Cursor als Quads.
- **Falten**: `compute_fold_pairs` läuft einmal pro Änderung über den Rope und
  liefert alle `{ … }`-Bereiche; `visible_rows` überspringt eingeklappte Zeilen.
- **Zustand fürs Zeichnen**: `Editor::paint` ist ein `Arc<PaintDoc>` (Rope,
  Spans, Zeilen, Auswahlen, Scroll, Diagnosen). Die Canvas-Closures halten nur
  diesen Arc; deshalb braucht das Zeichnen keinen Zugriff auf die Entity.

## Projektordner, Einstellungen, Sitzung

- `workspace.rs` hält `Settings` (`folder`, `recent`) und `Tree` (den
  Dateibaum des Ordners, rekursiv, ohne Verstecke). `create_file` legt eine
  Datei an und weigert sich, eine bestehende zu überschreiben.
- Einstellungen liegen global in
  `~/Library/Application Support/SwiftStudio/settings.json` und gelten für alle
  Ordner; geschrieben wird nach jedem Ordnerwechsel.
- Das Layout (Trenner, Gerät, Ausrichtung, Zoom, Theme) gehört zum Ordner und
  liegt in `<projekt>/.swiftstudio/session.json`. Ist der Ordner nicht
  schreibbar, weicht die App auf dasselbe Verzeichnis im Library-Ordner aus.
- Die Sidebar ist 196 px breit: `Ordner…`, `Zuletzt`, der Baum, `+ Datei` und
  `Löschen`. Der Baum und die Tabs markieren ungespeicherte Puffer mit `•`.

## Ordnerdialog

`NSOpenPanel` mit `runModal` läuft nicht in einem GPUI-Callback: das Panel
öffnet eine eigene Ereignisschleife, während GPUI die App schon mutabel
ausgeliehen hat, und der Prozess bricht mit `RefCell already borrowed` ab.

Der echte Dialog geht trotzdem: `begin(completionHandler:)` zeigt das Panel
und kehrt sofort zurück, ohne verschachtelten Runloop. Der Aufruf steht in
`swift/PreviewHost/Sources/PreviewKit/FolderPanel.swift`
(`@_cdecl("preview_open_folder")`), die Rust-Seite erreicht ihn über
`native::open_folder_panel`. Die gewählte Adresse (oder `nil`) geht per
`async_channel` zurück; ein GPUI-Task nimmt sie an und ruft `set_folder` im
normalen UI-Durchlauf. AppKit hält das Panel über eine globale Referenz am
Leben, bis der Handler läuft.

Das Panel hängt als Sheet am Hauptfenster: `FolderPanel.swift` ruft
`beginSheetModal(for: window)` statt `begin`, damit es modal über der App liegt
und nicht als eigenes Fenster daneben. Den früheren Picker im Fenster gibt es
nicht mehr; fehlt `libPreviewKit.dylib` (Debug-Lauf ohne Swift-Build), meldet
`open_folder_panel` `false` und die Statuszeile sagt, dass der Dialog die
Bibliothek braucht.

## Externe Änderungen

`fsevents.rs` öffnet einen FSEvents-Stream auf den Projektordner
(`FSEventStreamCreate` mit `FileEvents | NoDefer`, Latenz 0,15 s,
`SetDispatchQueue`, eigener Thread). Der Callback sammelt die geänderten Pfade
und schickt sie über einen Kanal; die App liest sie in einem GPUI-Task und ruft
`check_disk`. Es gibt keinen Timer und kein Polling mehr.

Betrifft ein Pfad eine `.swift`-Datei, ruft `check_disk` zusätzlich
`request_preview`. Damit baut sich die Vorschau auch neu, wenn die geänderte
Datei in keinem Tab offen ist — sie ist Teil des Projekts, nicht nur des
Puffers.

`check_disk` vergleicht für jeden offenen Puffer die `mtime`:

- sauberer Puffer: lädt still neu;
- geänderter Puffer: `conflict = Some(pfad)`, die Leiste bietet „Neu laden"
  (`⌘R`), „Überschreiben" (`⌘S`) und „Später".

Den Stream hält `Studio::watcher`; bei einem Ordnerwechsel wird er ersetzt.

## Tabs, Dateibaum, Suchen im Ordner

- `Editor` hält `buffers: Vec<Buffer>` und `active`. Jeder Puffer behält Rope,
  Auswahl und Undo. `Studio` merkt sich zusätzlich die Scrollposition je Pfad
  (`scrolls`), weil der Editor nur eine hat.
- `⌘W` prüft `dirty`. Sauber: `close_tab`. Sonst `Prompt::Close` mit
  „Speichern" (`Enter`), „Verwerfen" (`⌘D`), „Esc".
- Der Baum (`workspace::Tree`) hält nur den Satz aufgeklappter Ordner und liest
  die Platte bei jedem `rows()`. `expand_to` öffnet den Pfad zur aktiven Datei.
- `⌘⇧F` sucht mit `workspace::search_folder` (höchstens 400 Treffer,
  20 pro Datei, Gross/Klein egal) und zeigt Gruppen aus Datei, Anzahl und vier
  Kontextzeilen in der Editorspalte. `Enter` geht Treffer für Treffer.
- Die Leisten für Dateisuche und Ordnersuche liegen in der Editorspalte, nicht
  über der ganzen Breite, damit die Sidebar sichtbar bleibt.

## Projektweite Vorschau

`workspace::preview_project` liest **alle** `.swift`-Dateien des Ordners
(Lesezugriff, keine Tabs nötig) und hängt sie zu einem Text zusammen. Vor jeder
Datei steht eine Markerzeile `// Datei: <relativer Pfad>`; `spans` merkt sich
Datei, erste und letzte Zeile. Die aktive Datei kommt aus dem Puffer, also
auch ungespeichert, und ersetzt ihre Fassung von der Platte.

Der Parser sieht damit einen Namensraum: eigene View-Structs, Modelle und
Helfer aus anderen Dateien werden gefunden, nicht mehr als Platzhalter
gezeichnet. `app_root_view` bestimmt den Einstieg (`: App` / `@main`, dann
`WindowGroup { … }`); fehlt er, gewinnt `ContentView`.

Diagnosen rechnet `Studio::map_preview_issues` über `spans` auf Datei und Zeile
zurück; angezeigt werden nur die der aktiven Datei.

Grenzen: `PREVIEW_LIMIT` 600 KB und `PREVIEW_FILE_LIMIT` 300 Dateien. Eine Datei,
die nicht ganz hineinpasst, wird an der letzten vollständigen Zeile
abgeschnitten (`missing_lines` zählt den Rest); die Dateien danach kommen
weiterhin an. Jede Datei lässt für die folgenden 4 KB Platz, höchstens die
Hälfte des Budgets, damit eine erzeugte Riesendatei die Views daneben nicht
verdrängt. Die Statuszeile sagt „91 905 Zeilen fehlen (Grenze 585 KB, Rest
läuft)“.

`render_now` schickt nur neuen Text, wenn sich Quelltext **oder** Theme
geändert haben (`last_source`, `last_dark`). Gleicher Text heisst: kein
Neuaufbau, also bleibt `@State` beim Tabwechsel und beim Tippen in anderen
Dateien erhalten.

## iOS-Optik

Die Vorschau läuft auf macOS, aber sie soll wie ein iPhone aussehen. macOS
zeichnet List, Toggle, Picker und TextField mit eigenen Massen, darum baut
`IOSStyle.swift` (in `PreviewCore`) die iOS-Formen selbst:

- `DeviceMetrics.swift` (`Device`) hält alle Masse des iPhone 15 Pro an einer
  Stelle: 393 × 852 pt, 55 pt Ecken, 59/34 pt Safe Area, Statusleiste, Insel,
  Leisten, Listen, Schalter, Slider, Sheet, Alert, Tastatur und Schriftgrade
  mit Laufweite. `Kit.swift`, `IOSStyle.swift` und `canvas.rs` lesen dieselben
  Werte.
- `IOS` hält die Systemfarben (Blau `#007AFF`, Grün `#34C759`, Karten
  `#FFFFFF`/`#1C1C1E`, Gruppen-Grund `#F2F2F7`/`#000000`) und die
  iOS-Schriftgrade in Punkten. `Renderer.font` liest sie statt der
  macOS-Textstile (`.body` wären hier 13 pt statt 17 pt).
- `IOSSwitch`, `IOSSlider`, `IOSSegmented`, `IOSWheelPicker`, `IOSStepper`
  zeichnen die Bedienelemente; `IOSAlertButtonStyle` den Alert-Knopf.
- `IOSKeyboard` zeichnet die Tastatur unten, solange ein Textfeld Fokus hat.
  `IOSPopupCard` legt ein Menü über die ganze Seite; `KitRoot` zeigt es über
  allen Karten, damit nichts abgeschnitten wird.
- `IOSNavigation` ist die Navigationsleiste: 44 pt hoch, Zurück-Pfeil mit
  Titel, Inline-Titel, grosser Titel 34 pt. Der Inhalt meldet seine
  Scroll-Position über `ScrollOffsetKey` (Präferenz, gesetzt im Listen-)
  ScrollView); ab −20 pt blendet der grosse Titel aus und der kleine ein.
- `IOSTabContainer` legt die Tab-Bar (49 pt) über den Home-Indikator.
- Die Statusleiste, die Dynamic Island und der Home-Indikator stehen in
  `PreviewKit/KitRoot`, weil sie zum Gerät gehören, nicht zur Seite. Liegt am
  Anfang ein `NavigationStack` oder `TabView`, malt die Seite den Streifen
  hinter der Statusleiste selbst (`iosSafeTop`, `iosSafeBottom`); sonst setzt
  `KitRoot` einen Platzhalter.
- `Renderer.list` baut Sektionen als Karten: Zeilen ab 44 pt, Trennlinie mit
  16 pt Einzug, Kopfzeile 13 pt in Grossbuchstaben, 16 pt Rand. `Form` nutzt
  denselben Weg. Buttons in Zeilen füllen die Zeile und stehen in iOS-Blau.

## Modelle und Beispieldaten

`ModelParser` (in `PreviewCore`) liest die Datentypen des Projekts, getrennt
von den Views:

- `struct` und `class`, die nicht `: View` sind, mit Feldern in
  Deklarationsreihenfolge und Anfangswerten (`let titel: String`,
  `var favorit = false`). `@Observable`, `ObservableObject` und `@Published`
  ändern daran nichts: alle Felder werden gelesen.
- `static let alle: [Buch] = [Buch(titel: "…"), …]` füllt eine Beispielliste;
  der Schlüssel ist `Buch.alle` und zusätzlich `alle`.
- Steht in der Deklaration eine Zeichenkette mit `.json`, liest der Parser die
  Datei aus dem Projektordner (`preview_set_project` setzt den Pfad), nimmt
  das JSON-Array und füllt die Felder des Elementtyps. Unbekannte Schlüssel
  bleiben im Datensatz, damit ein Tippfehler sichtbar wird.
- `PreviewModel.shared.samples` hält die Zeilen als `Record`-Objekte (Klassen,
  damit Liste und Detailseite dasselbe Objekt teilen), `models` die Typen.

Im Renderer:

- `ForEach(Buch.alle)` und `ForEach(buecher)` (berechnete Liste) liefern
  `Record`-Zeilen; der Schleifenname landet in `Context.objects`, deshalb
  liest `Text(buch.titel)` das Feld.
- `interpolate` kennt Feldzugriffe (`book.titel`), `.count` und bedingte Werte
  (`book.favorit ? "★" : "☆"`); `color(args, context)` wertet dieselbe Form für
  Farben aus.
- `Expression.swift` ist der gemeinsame Auswerter: Arithmetik, verschachtelte
  Pfade (`buch.autor.name`), berechnete Eigenschaften und Methoden des
  Modells, `filter`/`sorted`/`map` über Beispieldaten sowie Formatierer
  (`formatted(.currency(code:))`, `formatted(date:time:)` → `1. März 2024`).
- `PreviewDefaults` gibt jedem Projektordner eine eigene
  `UserDefaults`-Suite (`ch.naerdev.swiftstudio.preview.<hash>`).
  `@AppStorage` liest dort beim Aufbau und schreibt bei jeder Änderung; die
  Werte sind mit `defaults read` auch ausserhalb der Vorschau sichtbar.
- `PreviewNetwork` führt ein `.task` der Form
  `online = await Netz.lade("https://…")` mit `URLSession` aus, dekodiert die
  JSON-Antwort und setzt das erste Textfeld in den Zustand. Fehler und
  Nicht-JSON werden zu `"Keine Verbindung"`; die Vorschau bleibt stehen.
- `$buch.favorit` bindet an das Feld; die Änderung ruft `PreviewStore.touch()`,
  weil sie nicht über `values` läuft.
- `NavigationLink(destination: DetailView(buch: buch))` speichert die gepushte
  Ansicht in `ViewNode.destination`; der `NavigationStack` legt die Objekte in
  `PreviewUI.objectScopes` ab, damit die Detailseite dasselbe `Record` sieht.

## Language Server

- `lsp.rs` startet `sourcekit-lsp` im Projektordner (stdin/stdout, JSON-RPC mit
  `Content-Length`-Kopfzeilen). Ein eigener Thread liest Antworten und schickt
  sie als Events über einen Kanal; die UI wartet nie auf den Server.
- Beim Start: `initialize` → `initialized` → `didOpen`. Bei jeder Änderung
  `didChange` (volle Datei, Version hochgezählt).
- Anfragen tragen eine laufende Nummer; `Studio` merkt sich in
  `lsp_pending`, wofür die Antwort ist (Completion, Hover, Definition,
  Symbole) und zeigt das Ergebnis als Popup.
- Positionen gehen in UTF-16-Codeeinheiten raus, wie im LSP-Standard verlangt.
- Diagnosen kommen als `textDocument/publishDiagnostics` und landen als rote
  Unterstreichung plus Text in der Statuszeile.

## Rust-Seite

- `crates/app/src/main.rs` — Fenster, Layout, Tasten und Maus, Popups, Status,
  Sidebar, Tabs, Dialoge, Konfliktleiste.
- `crates/app/src/workspace.rs` — Einstellungen, Dateibaum, Datei anlegen,
  Ordnersuche, projektweite Vorschau (`preview_project`, Grenzen, fehlende
  Zeilen).
- `crates/app/src/fsevents.rs` — FSEvents-Stream (CoreServices).
- `crates/app/src/buffer.rs` — Rope-Puffer, Auswahlen, Undo, Einrücken,
  `disk_mtime`/`reload`.
- `crates/app/src/editor.rs` — Bewegungen, Falten, Suche, Zeichnen.
- `crates/app/src/highlight.rs` — Swift-Scanner.
- `crates/app/src/lsp.rs` — SourceKit-LSP-Client.
- `crates/app/src/theme.rs` — Farben hell/dunkel.
- `crates/app/src/native.rs` — `dlopen`-Brücke zu `PreviewKit`.
- `crates/app/src/canvas.rs` — Geräte, Gehäuse, Zoom, kleine Leiste.

Threads statt async, weil Lese-/Schreibschleifen blockierend sind; die
Kommunikation mit der UI läuft über `async-channel`. So bleibt der UI-Thread
frei von I/O.

## Entscheidungen und Fallstricke

- **GPUI 0.3.0** von crates.io, Feature `runtime_shaders`. Der Mac hat kein
  Metal-Toolchain-Addon für Xcode, deshalb werden die Shader beim Start
  kompiliert. `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` wird
  für den Build gesetzt (aktives Toolchain ist sonst nur CommandLineTools).
- **GPUI-`px()`** ist logisch, Bilder werden aber über `w(px(..))`/`h(px(..))`
  und `object_fit(Fill)` skaliert. `size_full()` auf einem `Img` löst nicht auf
  die Elternbreite auf — deshalb explizite Masse.
- Der Swift-Host braucht `swiftLanguageMode(.v5)`, weil Top-Level-Code in
  Swift 6 strikt nebenläufig geprüft wird und `MainActor.assumeIsolated` sonst
  überall nötig wäre.
- Der Preview-Inhalt muss mit `.frame(maxWidth: .infinity, maxHeight: .infinity)`
  vor dem Hintergrund versehen werden, sonst bleibt der Frame transparent.

## Bauen und Starten

```bash
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
(cd swift/PreviewHost && swift build -c release)
cargo build
./target/debug/swiftstudio
```

Messwerkzeuge: `tools/bench_preview.py` (Socket-Runde), `tools/measure.sh`
(Start, RAM, Leerlauf-CPU). Zahlen stehen in `docs/MEASUREMENTS.md`.

Umgebungsvariablen:

| Name | Wirkung |
|------|---------|
| `SWIFTSTUDIO_PREVIEW_KIT` | Pfad zu `libPreviewKit.dylib` überschreiben |
| `SWIFTSTUDIO_PROJECT` | Projektordner statt `sample/` verwenden |
| `SWIFTSTUDIO_LIGHT` | Hell starten |
| `SWIFTSTUDIO_SMOKE_MS` | App nach N ms beenden (Messungen) |
| `SWIFTSTUDIO_DEMO` | Beispielcode beim Start laden (Messungen) |
| `SWIFTSTUDIO_KIT_DEBUG` | Zustand der Vorschau in die Konsole schreiben |


## Canvas und Geräte

`crates/app/src/canvas.rs` hält die Geräteliste (`DEVICES`) und reine Geometrie:

- `Device` beschreibt Punkte, Radius, Safe-Area, Art der Aussparung (Dynamic
  Island, Notch, keine) und ob es einen Home-Indikator gibt.
- `CanvasState` kennt Gerät, Ausrichtung, Zoom (`Fit` oder fester Faktor) und
  die zuletzt gemessene Fläche. `screen_size()` und `zoom_factor()` rechnen in
  Punkten. Ein `canvas()`-Kind merkt sich das Rechteck des Bildschirms; die App
  gibt es an `PreviewKit` weiter, dort sitzt das Kindfenster.
- `device_frame()` baut nur noch Gehäuse und ein leeres Bild-Rechteck. Alles im
  Bild (Statusleiste, Dynamic Island/Notch, Home-Indikator) zeichnet SwiftUI,
  damit es mit dem Zoom korrekt mitskaliert.
- `toolbar()` ist die kleine Leiste über der Vorschau: Gerätename, Zoom,
  Drehen. Sie ist absichtlich leise: 10,5 pt Text, keine Flächen.

Der Trenner zwischen Editor und Vorschau ist ein 9 px breiter Griff mit einer
1 px Linie. Der Griff selbst nimmt Mausereignisse an (`on_mouse_down`,
`on_mouse_move`, `on_mouse_up`), weil GPUI Bewegungen nicht zu den Eltern
weiterreicht. Nach dem Loslassen schreibt `Studio::save_layout` die Sitzung nach
`<projekt>/.swiftstudio/session.json`; `Studio::new` liest sie beim Start.


## Textfeld und Cursor

SwiftUI-`TextField` zeichnet den Cursor mit dem AppKit-Feld-Editor, und AppKit
lässt ihn stehen, wenn `PrefersNonBlinkingCursorIndicator` gesetzt ist (auf
diesem Mac der Fall). Die Vorschau braucht einen blinkenden Cursor, deshalb gibt
es `KitTextField` (`PreviewCore/KitTextField.swift`): ein eigenes `NSTextField`
mit eigenem Timer, eigener Einfügemarke als `CALayer` und ausgeblendetem
System-Cursor. `PreviewTextField` legt darum den Rahmen (Füllung, Linie,
Akzentring bei Fokus).

## Sheets, Alerts und Fehler

- `Renderer.build(_:_:path:)` hängt am Wurzelaufruf (`path.isEmpty`) die Ebenen
  für Sheet und Alert an (`withOverlays`). Sie liegen im selben View-Baum wie die
  Vorschau, deshalb nehmen sie echte Klicks an.
- Ein Sheet schliesst über seine Buttons, `@Environment(\.dismiss)` oder einen
  Klick auf den abgedunkelten Hintergrund (`backdrop(closes:)`); ein Klick auf
  die Karte selbst schluckt den Klick. Der Alert-Hintergrund schliesst nicht.
- Ein Alert teilt seine Kinder in Felder (über den Buttons) und Buttons; das
  Feld bindet an denselben `@State`-Wert wie die Ansicht dahinter.
- Ein Alert führt die Aktion seines Buttons aus und schliesst danach.
- Der Parser sammelt `PreviewIssue` mit Zeilennummer für alles, was er nicht
  kennt. `preview_status` liefert sie als `issues`; die App legt sie als
  `Diagnostic` an die Zeile (roter Strich, Statuszeile „n Probleme") und behält
  die SourceKit-Meldungen getrennt daneben.

## Erststart

`Studio::new` sucht die Startdatei in dieser Reihenfolge:
`samples/Library/Library.swift`, dann `sample/Sources/Sample/ContentView.swift`,
dann weitere. Die Vorschau wird sofort nach dem Anhängen gerendert, ohne Klick.

## Auslieferung

`tools/bundle.sh` baut die Swift-Bibliothek und die Rust-App im Release-Profil,
erzeugt das Icon (`tools/make_icon.swift`, SF-Symbol „swift" auf Verlauf) und
packt `dist/Swift Studio.app`: `Contents/MacOS/swiftstudio`,
`libPreviewKit.dylib` daneben (der Loader sucht zuerst neben der Binärdatei),
`Resources/Sample`, `Info.plist` mit `ch.naerdev.swiftstudio`, ad-hoc signiert
(`codesign --force --deep --sign -`). Start per Doppelklick im Finder.

## Eingaben in der Vorschau

Weil die Vorschau eine echte `NSHostingView` in einem eigenen Fenster ist,
gehen Klicks, Ziehen, Scrollen und Tasten direkt an SwiftUI. Es gibt keine
synthetischen Events und keine `HitMap` mehr.

Scrollen und `⌘Q` fängt `KitSurface` mit lokalen `NSEvent`-Monitoren ab, weil
AppKit Scroll-Events direkt an die View liefert. `KitWindow.previewScroll`
dreht nur die Achsen, nicht Phase, Schwung oder Ort: präzise Events (Trackpad,
Magic Mouse) folgen dem Finger, unabhängig von „Natürliches Scrollen“;
Zeilen-Events (Mausrad) laufen klassisch in Radrichtung. `⌘Q` meldet der
Swift-Teil über `preview_set_quit_callback` an Rust; `Studio::request_quit`
speichert alle geänderten Puffer und das Layout und ruft `cx.quit()`.
Zusätzlich sichert `cx.on_app_quit` das Speichern ab.

Der Weg eines Klicks: Kindfenster wird key → SwiftUI-`Button`-Aktion →
`PreviewStore.set` → `@Published` → `KitRoot` rendert neu → sichtbar. Ein
Callback meldet der App die neuen `@State`-Werte; die Statuszeile und der
Kopfzeilen-Takt (`Tippen→Bild`, `Render`) kommen von dort.

`@State`-Werte, Aktionen (`count += 1`, `name = "x"`), `Toggle`, `TextField` und
`Slider` sind an den Store gebunden; Textliterale interpolieren `\(name)`.
`$name` wird beim Binden als Schlüssel `name` gelesen.

Der Cursor im Textfeld blinkt: `KitTextField` zeichnet ihn selbst, weil macOS
das Blinken des Feld-Editors hier systemweit abgeschaltet hat.
