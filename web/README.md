# Swift Studio

Eine SwiftUI-Spielwiese im Browser: Swift-Code schreiben, daneben eine echte
iPhone-Vorschau. Alles läuft lokal im Browser, ohne Server, ohne Xcode, ohne Build.

- Ziel-Domain: `swift.naerdev.ch`
- Reines statisches Paket (HTML, CSS, JS, Icons, Service Worker)
- Keine Abhängigkeiten, keine CDNs, kein Build-Schritt
- Offline installierbar (PWA)

## Starten

Lokal mit einem beliebigen statischen Server, damit der Service Worker läuft:

```bash
python3 -m http.server 3000
# http://127.0.0.1:3000
```

Ohne Server (`file://`) funktioniert der Editor auch, aber der Service Worker
und damit der Offline-Start brauchen `http://` oder `https://`.

## Deployment

Den Inhalt des Ordners unverändert hochladen. Keine Umgebungsvariablen, keine
Rewrite-Regeln nötig. Für `swift.naerdev.ch` z. B. Cloudflare Pages: Build
Command leer, Output-Verzeichnis der entpackte Ordner. HTTPS ist Pflicht für
den Service Worker.

Nach Änderungen an Dateien: `CACHE`-Namen in `sw.js` erhöhen (z. B. auf
`swiftstudio-v4`), sonst liefern installierte Clients die alte Version aus dem
Cache.

## Dateien

```
index.html              App-Gerüst, Geräte-Rahmen, Modals
manifest.webmanifest    PWA-Manifest (standalone, Icons, Theme)
sw.js                   Offline-Cache (Precache + Navigation-Fallback)
css/app.css             Oberfläche, Editor, iPhone-Rahmen, Vorschau-Styles
js/lexer.js             Tokenizer für die Swift-Teilmenge
js/parser.js            Recursive-Descent-Parser (keine Regex)
js/vdom.js              Kleiner virtueller DOM, Patch-Funktion, Vektor-Icons
js/runtime.js           Auswertung, Layout und Rendering der Views
js/examples.js          Zehn Beispiele (Login, Liste, Karten, …)
js/complete.js          Vervollständigung mit Beschreibungen
js/editor.js            Editor: Highlighting, Einrücken, Autocomplete, Formatieren
js/app.js               Verdrahtung: Render-Loop, Geräte, Teilen, Offline
icons/                  App-Icons (192, 512, maskable, Apple Touch)
```

## Wie es funktioniert

1. `lexer.js` zerlegt den Code in Tokens (Strings mit Interpolation, Kommentare,
   Zahlen, Operatoren, Zeilenumbrüche).
2. `parser.js` baut daraus einen Baum: `struct`-Deklarationen, `var body`,
   Statements (`if`, `let`/`var`, Zuweisungen, `ForEach`) und Ausdrücke
   (Aufrufe, Modifier-Ketten, Closures, Ternär, Operatoren).
3. `runtime.js` wertet den Baum aus. Views werden zu virtuellen Knoten mit
   Flex-/Grid-Styles; Modifier ändern diese Knoten. Zustand (`@State`,
   `@Binding`) liegt in einem Runtime-Speicher, damit er beim Tippen erhalten
   bleibt.
4. `vdom.js` patcht die Änderungen in das DOM. Deshalb bleiben Scrollposition,
   Toggle-Animationen und Eingabefelder stabil.

Kein Canvas, keine Bitmap-Vorschau: Text ist echtes DOM, Icons sind eingebaute
SVG-Vektoren.

## Unterstützte Sprache

Layout: `VStack`, `HStack`, `ZStack`, `Spacer`, `Divider`, `ScrollView`,
`LazyVStack`, `LazyHStack`, `LazyVGrid` (mit `GridItem(.adaptive/.fixed/.flexible)`),
`Group`, `List`, `Form`, `Section`.

Inhalt: `Text` (mit `\(…)`), `Image(systemName:)` und `Image("Name")` als
Platzhalter, `Label`, `ProgressView`, `Rectangle`, `RoundedRectangle`,
`Circle`, `Capsule`, `Ellipse`, `LinearGradient`.

Steuerung: `Button`, `TextField`, `SecureField`, `Toggle`, `Slider`,
`NavigationStack`, `NavigationLink`, `TabView` + `.tabItem`, `disabled`.

Zustand: `@State`, `@Binding`, `$name`-Bindings, Aktionen mit Zuweisungen
(`=`, `+=`, `-=`, `*=`, `/=`), `if`/`else`, `ForEach` über Bereiche und Arrays,
eigene Views als `struct` mit Eigenschaften.

Modifier: `padding`, `frame`, `background`, `foregroundStyle`, `font`,
`fontWeight`, `bold`, `italic`, `cornerRadius`, `clipShape`, `overlay`,
`opacity`, `shadow`, `offset`, `scaleEffect`, `rotationEffect`, `lineLimit`,
`multilineTextAlignment`, `tint`, `buttonStyle`, `textFieldStyle`, `listStyle`,
`navigationTitle`, `tabItem`, `fill`, `stroke`, `animation`, `blur`, `border`.

## Grenzen (ehrlich)

- Das ist **kein Swift-Compiler**. Ein eigener Parser liest eine dokumentierte
  Teilmenge. Andere Swift-Features werden nicht verstanden.
- Nicht unterstützt: `func`, `init()`, `extension`, Protokolle, Generics,
  `Picker`, `Stepper`, `DatePicker`, `Menu`, `Grid`, `GeometryReader`,
  `.sheet`, `.alert`, echte Animations-APIs, `async`, `@Environment`,
  `@Observable`, mehrere Dateien, UIKit, Bilder aus Dateien.
- SF-Symbole: etwa 90 Namen sind als Vektoren eingebaut. Unbekannte Namen zeigen
  ein Platzhalter-Symbol mit Anfangsbuchstaben.
- Layout ist eine Nachbildung mit CSS Flex/Grid, nicht die SwiftUI-Engine.
  Abstände und Schriftgrössen orientieren sich an iOS, sind aber nicht
  pixelidentisch.
- Ein Screen pro View. Der Zustand bleibt beim Tippen und beim Gerätewechsel
  erhalten; beim Laden eines Beispiels wird er zurückgesetzt.
- Fehler zerstören die Vorschau nicht: Die letzte gültige Version bleibt stehen,
  die Meldung erscheint unter der Vorschau und im Probleme-Panel.

## Editor

- Syntax-Highlighting, Zeilennummern nur auf dem Desktop
- Autocomplete nach `.` (Modifier) und beim Tippen (Views, Modifier, Snippets)
  mit Signatur und Kurzbeschreibung
- Klammern und Anführungszeichen schliessen automatisch
- Einrücken mit Tab/Shift-Tab, `Enter` rückt nach `{` ein
- `Formatieren` rückt den ganzen Code neu ein
- Diagnosen mit Zeile; Klick springt zur Zeile

Tastenkürzel: `⌘/Ctrl+Enter` neu rendern, `⌘/Ctrl+S` Link kopieren,
`⌘/Ctrl+/` kommentieren, `⌘/Ctrl+K` Beispiele, `Esc` schliesst Dialoge.

## Teilen

Der Code steckt im URL-Fragment (`#c=<base64url>`). Der Link enthält keinen
Server-State; er funktioniert auf jeder Kopie der App. Beim Öffnen gewinnt der
Link über den lokal gespeicherten Code.

## Offline

`sw.js` legt alle Dateien beim Install in den Cache. Navigationen fallen offline
auf `index.html` zurück. Der letzte Code und die Einstellungen liegen in
`localStorage`. Getestet: Offline-Reload zeigt die App inklusive letztem Code.

## Getestet

- Desktop 1440 × 900 und Mobil 390 × 844
- Alle zehn Beispiele laden und rendern ohne Konsolenfehler
- Tippen aktualisiert die Vorschau; Fehler werden abgefangen, Vorschau bleibt
- Buttons, Toggles, Slider, Textfelder, Tabs, Navigation (push/zurück)
- @Binding zwischen Views
- Teilen-Link mit Code-Roundtrip
- Offline-Start über den Service Worker
- Geräte: iPhone 16, 16 Pro Max, SE; hell und dunkel
