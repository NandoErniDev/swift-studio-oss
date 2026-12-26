/* Swift Studio – completions for SwiftUI views and modifiers. */
(function () {
  const SS = (window.SS = window.SS || {});

  const VIEWS = [
    { name: 'Text', sig: 'Text(_ text: String)', desc: 'Zeigt Text an. Interpolation mit \\(…).', insert: 'Text("|")' },
    { name: 'VStack', sig: 'VStack(alignment:spacing:)', desc: 'Stapelt Views von oben nach unten.', insert: 'VStack(spacing: 8) {\n    |\n}' },
    { name: 'HStack', sig: 'HStack(alignment:spacing:)', desc: 'Stapelt Views von links nach rechts.', insert: 'HStack(spacing: 8) {\n    |\n}' },
    { name: 'ZStack', sig: 'ZStack(alignment:)', desc: 'Legt Views übereinander.', insert: 'ZStack {\n    |\n}' },
    { name: 'Spacer', sig: 'Spacer(minLength:)', desc: 'Dehnbarer Abstand.', insert: 'Spacer()' },
    { name: 'Divider', sig: 'Divider()', desc: 'Dünne Trennlinie.', insert: 'Divider()' },
    { name: 'ScrollView', sig: 'ScrollView(_ axes:showsIndicators:)', desc: 'Scrollbarer Bereich, z. B. .vertical.', insert: 'ScrollView {\n    |\n}' },
    { name: 'LazyVStack', sig: 'LazyVStack(alignment:spacing:)', desc: 'VStack, der erst beim Scrollen rendert.', insert: 'LazyVStack(spacing: 8) {\n    |\n}' },
    { name: 'LazyHStack', sig: 'LazyHStack(spacing:)', desc: 'HStack, der erst beim Scrollen rendert.', insert: 'LazyHStack(spacing: 8) {\n    |\n}' },
    { name: 'LazyVGrid', sig: 'LazyVGrid(columns:spacing:)', desc: 'Raster mit Spalten aus GridItem.', insert: 'LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 12) {\n    |\n}' },
    { name: 'List', sig: 'List { … }', desc: 'Scrollbare Liste mit Trennlinien.', insert: 'List {\n    |\n}' },
    { name: 'Form', sig: 'Form { … }', desc: 'Formular mit gruppierten Bereichen.', insert: 'Form {\n    |\n}' },
    { name: 'Section', sig: 'Section(header:) { … }', desc: 'Abschnitt in List oder Form.', insert: 'Section("Titel") {\n    |\n}' },
    { name: 'Group', sig: 'Group { … }', desc: 'Gruppiert Views ohne eigene Box.', insert: 'Group {\n    |\n}' },
    { name: 'Button', sig: 'Button(_ title:) { action }', desc: 'Knopf mit Aktion.', insert: 'Button("Titel") {\n    |\n}' },
    { name: 'Label', sig: 'Label(_ title:systemImage:)', desc: 'Symbol und Text zusammen.', insert: 'Label("Titel", systemImage: "star.fill")' },
    { name: 'TextField', sig: 'TextField(_ title:text:)', desc: 'Einzeiliges Eingabefeld.', insert: 'TextField("Platzhalter", text: $name)' },
    { name: 'SecureField', sig: 'SecureField(_ title:text:)', desc: 'Passwortfeld.', insert: 'SecureField("Passwort", text: $passwort)' },
    { name: 'Toggle', sig: 'Toggle(_ title:isOn:)', desc: 'Schalter mit Beschriftung.', insert: 'Toggle("Titel", isOn: $wert)' },
    { name: 'Slider', sig: 'Slider(value:in:step:)', desc: 'Schieberegler für Zahlen.', insert: 'Slider(value: $wert, in: 0...100)' },
    { name: 'ProgressView', sig: 'ProgressView(value:total:)', desc: 'Fortschrittsbalken oder Ladekreis.', insert: 'ProgressView(value: 0.5)' },
    { name: 'Image', sig: 'Image(systemName:)', desc: 'SF-Symbol als Vektor-Icon.', insert: 'Image(systemName: "star.fill")' },
    { name: 'NavigationStack', sig: 'NavigationStack { … }', desc: 'Navigationsstapel mit Titelleiste.', insert: 'NavigationStack {\n    |\n}' },
    { name: 'NavigationLink', sig: 'NavigationLink(_ title:) { Ziel }', desc: 'Öffnet eine Detailansicht.', insert: 'NavigationLink("Titel") {\n    |\n}' },
    { name: 'TabView', sig: 'TabView { … }', desc: 'Tabs mit Leiste unten.', insert: 'TabView {\n    |\n}' },
    { name: 'ForEach', sig: 'ForEach(_ data:) { item in … }', desc: 'Wiederholt Views für Daten.', insert: 'ForEach(0..<3) { i in\n    |\n}' },
    { name: 'Rectangle', sig: 'Rectangle()', desc: 'Gefüllte Fläche, Farbe mit .fill(…).', insert: 'Rectangle()' },
    { name: 'RoundedRectangle', sig: 'RoundedRectangle(cornerRadius:)', desc: 'Fläche mit runden Ecken.', insert: 'RoundedRectangle(cornerRadius: 12)' },
    { name: 'Circle', sig: 'Circle()', desc: 'Kreis, Farbe mit .fill(…).', insert: 'Circle()' },
    { name: 'Capsule', sig: 'Capsule()', desc: 'Kapselform.', insert: 'Capsule()' },
    { name: 'LinearGradient', sig: 'LinearGradient(colors:startPoint:endPoint:)', desc: 'Farbverlauf als Hintergrund.', insert: 'LinearGradient(colors: [.blue, .purple], startPoint: .top, endPoint: .bottom)' }
  ];

  const MODIFIERS = [
    { name: 'padding', sig: 'padding(_ length: CGFloat)', desc: 'Innenabstand rundum oder an einer Kante.', insert: 'padding(16)' },
    { name: 'frame', sig: 'frame(width:height:alignment:)', desc: 'Feste Größe oder maxWidth: .infinity.', insert: 'frame(maxWidth: .infinity)' },
    { name: 'background', sig: 'background(_ style:alignment:)', desc: 'Hintergrund aus Farbe oder View.', insert: 'background(.gray.opacity(0.15))' },
    { name: 'foregroundStyle', sig: 'foregroundStyle(_ color: ShapeStyle)', desc: 'Text- und Symbolfarbe.', insert: 'foregroundStyle(.secondary)' },
    { name: 'font', sig: 'font(_ font: Font)', desc: 'Schriftgröße und Stil, z. B. .title2.', insert: 'font(.headline)' },
    { name: 'fontWeight', sig: 'fontWeight(_ weight: Font.Weight)', desc: 'Schriftstärke wie .semibold.', insert: 'fontWeight(.semibold)' },
    { name: 'cornerRadius', sig: 'cornerRadius(_ radius: CGFloat)', desc: 'Runde Ecken, schneidet Inhalt ab.', insert: 'cornerRadius(14)' },
    { name: 'clipShape', sig: 'clipShape(_ shape: Shape)', desc: 'Beschneidet auf eine Form.', insert: 'clipShape(RoundedRectangle(cornerRadius: 14))' },
    { name: 'overlay', sig: 'overlay(alignment:) { … }', desc: 'Legt Inhalt über die View.', insert: 'overlay {\n    |\n}' },
    { name: 'opacity', sig: 'opacity(_ value: Double)', desc: 'Deckkraft von 0 bis 1.', insert: 'opacity(0.6)' },
    { name: 'shadow', sig: 'shadow(color:radius:x:y:)', desc: 'Weicher Schatten.', insert: 'shadow(color: .black.opacity(0.15), radius: 8, y: 3)' },
    { name: 'offset', sig: 'offset(x:y:)', desc: 'Verschiebt die View.', insert: 'offset(x: 0, y: 0)' },
    { name: 'scaleEffect', sig: 'scaleEffect(_ scale: CGFloat)', desc: 'Skaliert die View.', insert: 'scaleEffect(1.0)' },
    { name: 'rotationEffect', sig: 'rotationEffect(_ angle: Angle)', desc: 'Dreht die View, z. B. .degrees(45).', insert: 'rotationEffect(.degrees(0))' },
    { name: 'lineLimit', sig: 'lineLimit(_ number: Int)', desc: 'Begrenzt die Zeilenzahl von Text.', insert: 'lineLimit(2)' },
    { name: 'multilineTextAlignment', sig: 'multilineTextAlignment(_ alignment:)', desc: 'Ausrichtung mehrzeiligen Texts.', insert: 'multilineTextAlignment(.center)' },
    { name: 'buttonStyle', sig: 'buttonStyle(_ style:)', desc: 'z. B. .borderedProminent oder .plain.', insert: 'buttonStyle(.borderedProminent)' },
    { name: 'textFieldStyle', sig: 'textFieldStyle(_ style:)', desc: 'z. B. .roundedBorder.', insert: 'textFieldStyle(.roundedBorder)' },
    { name: 'tint', sig: 'tint(_ color: Color)', desc: 'Akzentfarbe für Knöpfe und Schalter.', insert: 'tint(.orange)' },
    { name: 'navigationTitle', sig: 'navigationTitle(_ title: String)', desc: 'Titel der Navigationsleiste.', insert: 'navigationTitle("Titel")' },
    { name: 'tabItem', sig: 'tabItem { Label(…) }', desc: 'Beschriftung eines Tabs.', insert: 'tabItem {\n    Label("Titel", systemImage: "star.fill")\n}' },
    { name: 'listStyle', sig: 'listStyle(_ style:)', desc: 'Listenstil, z. B. .insetGrouped.', insert: 'listStyle(.insetGrouped)' },
    { name: 'ignoresSafeArea', sig: 'ignoresSafeArea()', desc: 'Lässt Inhalt bis an den Rand.', insert: 'ignoresSafeArea()' },
    { name: 'disabled', sig: 'disabled(_ isDisabled: Bool)', desc: 'Sperrt Interaktion und dimmt.', insert: 'disabled(false)' }
  ];

  const SNIPPETS = [
    { name: 'struct', sig: 'struct Name: View', desc: 'Neue View-Deklaration.', insert: 'struct Name: View {\n    var body: some View {\n        |\n    }\n}' },
    { name: '@State', sig: '@State private var name = value', desc: 'Lokaler Zustand, löst Neuzeichnen aus.', insert: '@State private var name = 0' },
    { name: '@Binding', sig: '@Binding var value: Type', desc: 'Zustand von aussen gebunden.', insert: '@Binding var value: Bool' },
    { name: 'if', sig: 'if condition { … } else { … }', desc: 'Bedingte Views.', insert: 'if condition {\n    Text("Ja")\n} else {\n    Text("Nein")\n}' },
    { name: 'var', sig: 'var name = value', desc: 'Variable in der View.', insert: 'var name = 0' },
    { name: 'let', sig: 'let name = value', desc: 'Konstante.', insert: 'let name = "Wert"' },
    { name: 'ForEach', sig: 'ForEach(0..<3) { i in … }', desc: 'Wiederholte Views.', insert: 'ForEach(0..<3) { i in\n    |\n}' }
  ];

  const DOTS = [
    'primary', 'secondary', 'tertiary', 'blue', 'red', 'green', 'orange', 'yellow', 'pink', 'purple',
    'gray', 'mint', 'teal', 'indigo', 'brown', 'cyan', 'black', 'white', 'clear',
    'largeTitle', 'title', 'title2', 'title3', 'headline', 'body', 'callout', 'subheadline', 'footnote', 'caption',
    'bold', 'semibold', 'medium', 'regular', 'light', 'ultraLight',
    'leading', 'center', 'trailing', 'top', 'bottom', 'topLeading', 'bottomTrailing',
    'horizontal', 'vertical', 'infinity', 'vertical', 'center',
    'borderedProminent', 'bordered', 'plain', 'roundedBorder', 'insetGrouped', 'easeInOut',
    'system', 'degrees', 'count', 'isEmpty'
  ];

  function score(item, prefix) {
    const n = item.name.toLowerCase();
    const p = prefix.toLowerCase();
    if (!p) return 1;
    if (n === p) return 100;
    if (n.indexOf(p) === 0) return 80;
    if (n.indexOf(p) > 0) return 30;
    return 0;
  }

  SS.completions = function (prefix, mode) {
    const p = prefix || '';
    let pool;
    if (mode === 'modifier') pool = MODIFIERS;
    else if (mode === 'dot') {
      pool = DOTS.map(function (d) { return { name: d, sig: '.' + d, desc: enumHint(d), insert: d }; });
    } else {
      pool = VIEWS.concat(SNIPPETS).concat(MODIFIERS.map(function (m) {
        return { name: m.name, sig: m.sig, desc: m.desc, insert: m.insert, noDot: true };
      }));
    }
    return pool
      .map(function (item) { return { item: item, s: score(item, p) }; })
      .filter(function (x) { return x.s > 0; })
      .sort(function (a, b) { return b.s - a.s; })
      .slice(0, 9)
      .map(function (x) { return x.item; });
  };

  function enumHint(name) {
    const map = {
      primary: 'Standardfarbe für Text', secondary: 'Gedämpfte Textfarbe',
      largeTitle: '34 pt, fett', title: '28 pt, fett', headline: '17 pt, halbfett',
      body: '17 pt, normal', footnote: '13 pt', caption: '12 pt',
      bold: 'Schriftstärke 700', semibold: 'Schriftstärke 600', medium: 'Schriftstärke 500',
      center: 'Zentriert', leading: 'Linksbündig', trailing: 'Rechtsbündig',
      horizontal: 'Waagerecht', vertical: 'Senkrecht', infinity: 'Füllt den Platz',
      borderedProminent: 'Gefüllter Knopf', bordered: 'Knopf mit Fläche', plain: 'Nur Text',
      roundedBorder: 'Eingabefeld mit Rahmen', insetGrouped: 'Gruppierte Liste'
    };
    return map[name] || 'Wert für SwiftUI';
  }

  SS.completionTables = { views: VIEWS, modifiers: MODIFIERS, snippets: SNIPPETS };
})();
