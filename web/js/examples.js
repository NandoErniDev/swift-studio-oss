/* Swift Studio – example library. */
(function () {
  const SS = (window.SS = window.SS || {});

  const LOGIN = String.raw`import SwiftUI

struct ContentView: View {
    @State private var email = "du@example.com"
    @State private var password = ""
    @State private var remember = true
    @State private var signedIn = false

    var body: some View {
        VStack(spacing: 0) {
            Spacer()

            VStack(spacing: 10) {
                Image(systemName: "swift")
                    .font(.system(size: 46, weight: .semibold))
                    .foregroundStyle(.orange)

                Text("Swift Studio")
                    .font(.largeTitle)
                    .fontWeight(.bold)

                Text("Melde dich an, um weiterzumachen.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            .padding(.bottom, 30)

            VStack(spacing: 14) {
                TextField("E-Mail", text: $email)
                SecureField("Passwort", text: $password)

                Toggle("Angemeldet bleiben", isOn: $remember)

                Button("Anmelden") {
                    signedIn = true
                }
                .buttonStyle(.borderedProminent)
                .frame(maxWidth: .infinity)

                if signedIn {
                    Label("Willkommen zurück", systemImage: "checkmark.circle.fill")
                        .font(.footnote)
                        .foregroundStyle(.green)
                }
            }

            Spacer()

            Text("Noch kein Konto? Registrieren")
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .padding(24)
    }
}
`;

  const LIST = String.raw`import SwiftUI

struct ContentView: View {
    @State private var search = ""

    var body: some View {
        NavigationStack {
            List {
                Section("Heute") {
                    ForEach(0..<3) { i in
                        HStack(spacing: 12) {
                            Image(systemName: i == 0 ? "star.fill" : "circle")
                                .foregroundStyle(i == 0 ? .orange : .gray)

                            VStack(alignment: .leading, spacing: 2) {
                                Text(["Entwurf prüfen", "Team-Update", "Rechnung senden"][i])
                                    .fontWeight(.medium)
                                Text(["09:30", "11:00", "16:15"][i])
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }

                            Spacer()

                            Image(systemName: "chevron.right")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        .padding(.vertical, 6)
                    }
                }

                Section("Erledigt") {
                    HStack {
                        Image(systemName: "checkmark.circle.fill")
                            .foregroundStyle(.green)
                        Text("Release 1.4 veröffentlichen")
                        Spacer()
                    }
                    .padding(.vertical, 6)

                    HStack {
                        Image(systemName: "checkmark.circle.fill")
                            .foregroundStyle(.green)
                        Text("Design-Review mit Lea")
                        Spacer()
                    }
                    .padding(.vertical, 6)
                }
            }
            .navigationTitle("Aufgaben")
        }
    }
}
`;

  const CARDS = String.raw`import SwiftUI

struct StatCard: View {
    var title: String
    var value: String
    var icon: String
    var tint: Color

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Image(systemName: icon)
                .font(.system(size: 18, weight: .semibold))
                .foregroundStyle(tint)

            Text(value)
                .font(.title2)
                .fontWeight(.bold)

            Text(title)
                .font(.caption)
                .foregroundStyle(.secondary)
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(.gray.opacity(0.12))
        .cornerRadius(16)
    }
}

struct ContentView: View {
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                Text("Übersicht")
                    .font(.largeTitle)
                    .fontWeight(.bold)
                    .padding(.top, 12)

                LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 12) {
                    StatCard(title: "Aktive Projekte", value: "8", icon: "square.grid.2x2", tint: .blue)
                    StatCard(title: "Offene Tasks", value: "24", icon: "list.bullet", tint: .orange)
                    StatCard(title: "Stunden heute", value: "5,5", icon: "clock", tint: .green)
                    StatCard(title: "Umsatz", value: "12.480", icon: "chart.bar.fill", tint: .purple)
                }

                Text("Letzte Aktivität")
                    .font(.headline)
                    .padding(.top, 4)

                VStack(spacing: 0) {
                    ForEach(0..<3) { i in
                        HStack(spacing: 12) {
                            Circle()
                                .fill([Color.blue, Color.orange, Color.green][i])
                                .frame(width: 34, height: 34)

                            VStack(alignment: .leading, spacing: 2) {
                                Text(["Pull Request #41", "Neuer Kommentar", "Build grün"][i])
                                    .fontWeight(.medium)
                                Text(["vor 12 Minuten", "vor 1 Stunde", "vor 3 Stunden"][i])
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }

                            Spacer()
                        }
                        .padding(.vertical, 10)

                        if i < 2 {
                            Divider()
                        }
                    }
                }
                .padding(.horizontal, 14)
                .background(.gray.opacity(0.08))
                .cornerRadius(14)
            }
            .padding(20)
        }
    }
}
`;

  const PROFILE = String.raw`import SwiftUI

struct ContentView: View {
    @State private var notifications = true
    @State private var darkPreview = false

    var body: some View {
        ScrollView {
            VStack(spacing: 20) {
                VStack(spacing: 10) {
                    ZStack {
                        Circle()
                            .fill(Color.orange.opacity(0.18))
                            .frame(width: 92, height: 92)

                        Text("AL")
                            .font(.title)
                            .fontWeight(.bold)
                            .foregroundStyle(.orange)
                    }

                    Text("Alex Lee")
                        .font(.title2)
                        .fontWeight(.semibold)

                    Text("iOS-Entwickler · Zürich")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                .padding(.top, 16)

                HStack(spacing: 0) {
                    VStack(spacing: 2) {
                        Text("128")
                            .font(.headline)
                        Text("Projekte")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity)

                    Divider()
                        .frame(height: 30)

                    VStack(spacing: 2) {
                        Text("4,9")
                            .font(.headline)
                        Text("Bewertung")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity)

                    Divider()
                        .frame(height: 30)

                    VStack(spacing: 2) {
                        Text("6")
                            .font(.headline)
                        Text("Jahre")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity)
                }
                .padding(.vertical, 14)
                .background(.gray.opacity(0.1))
                .cornerRadius(14)

                VStack(spacing: 0) {
                    HStack {
                        Label("Mitteilungen", systemImage: "bell")
                        Spacer()
                        Toggle("", isOn: $notifications)
                    }
                    .padding(.vertical, 12)

                    Divider()

                    HStack {
                        Label("Dunkle Vorschau", systemImage: "moon.stars.fill")
                        Spacer()
                        Toggle("", isOn: $darkPreview)
                    }
                    .padding(.vertical, 12)

                    Divider()

                    HStack {
                        Label("Datenschutz", systemImage: "lock.fill")
                        Spacer()
                        Image(systemName: "chevron.right")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    .padding(.vertical, 12)
                }
                .padding(.horizontal, 14)
                .background(.gray.opacity(0.08))
                .cornerRadius(14)
            }
            .padding(20)
        }
    }
}
`;

  const CALCULATOR = String.raw`import SwiftUI

struct Key: View {
    var label: String
    var tint: Color
    var action: () -> Void

    var body: some View {
        Button(label) {
            action()
        }
        .font(.title2)
        .fontWeight(.semibold)
        .foregroundStyle(tint)
        .frame(maxWidth: .infinity, minHeight: 58)
        .background(.gray.opacity(0.12))
        .cornerRadius(16)
    }
}

struct ContentView: View {
    @State private var total = 0
    @State private var current = 0
    @State private var operations = 0

    var body: some View {
        VStack(spacing: 14) {
            Spacer()

            VStack(alignment: .trailing, spacing: 6) {
                Text("\(operations) Rechnungen")
                    .font(.caption)
                    .foregroundStyle(.secondary)

                Text("\(total + current)")
                    .font(.system(size: 58, weight: .light, design: .rounded))
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .trailing)
            .padding(.bottom, 8)

            LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible()), GridItem(.flexible()), GridItem(.flexible())], spacing: 10) {
                Key(label: "C", tint: .red) { total = 0; current = 0 }
                Key(label: "1", tint: .primary) { current = current * 10 + 1 }
                Key(label: "2", tint: .primary) { current = current * 10 + 2 }
                Key(label: "3", tint: .primary) { current = current * 10 + 3 }

                Key(label: "4", tint: .primary) { current = current * 10 + 4 }
                Key(label: "5", tint: .primary) { current = current * 10 + 5 }
                Key(label: "6", tint: .primary) { current = current * 10 + 6 }
                Key(label: "7", tint: .primary) { current = current * 10 + 7 }

                Key(label: "8", tint: .primary) { current = current * 10 + 8 }
                Key(label: "9", tint: .primary) { current = current * 10 + 9 }
                Key(label: "0", tint: .primary) { current = current * 10 }
                Key(label: "+", tint: .orange) {
                    total = total + current
                    current = 0
                }
            }

            Button("Ergebnis") {
                total = total + current
                current = 0
                operations += 1
            }
            .buttonStyle(.borderedProminent)
            .frame(maxWidth: .infinity)
            .padding(.top, 4)
        }
        .padding(20)
    }
}
`;

  const WEATHER = String.raw`import SwiftUI

struct ContentView: View {
    var body: some View {
        ZStack {
            LinearGradient(colors: [.blue, .indigo], startPoint: .top, endPoint: .bottom)
                .ignoresSafeArea()

            ScrollView {
                VStack(spacing: 22) {
                    VStack(spacing: 4) {
                        Text("Zürich")
                            .font(.title2)
                            .fontWeight(.semibold)
                        Text("14°")
                            .font(.system(size: 76, weight: .thin))
                        Text("Teilweise bewölkt")
                            .font(.subheadline)
                            .opacity(0.85)
                        Text("H: 17°  T: 9°")
                            .font(.footnote)
                            .opacity(0.7)
                    }
                    .padding(.top, 28)

                    HStack(spacing: 0) {
                        ForEach(0..<5) { i in
                            VStack(spacing: 8) {
                                Text(["Mo", "Di", "Mi", "Do", "Fr"][i])
                                    .font(.caption)
                                    .fontWeight(.medium)
                                Image(systemName: ["sun.max.fill", "cloud.sun.fill", "cloud.rain.fill", "sun.max.fill", "cloud.fill"][i])
                                    .font(.title3)
                                Text(["17°", "15°", "12°", "18°", "16°"][i])
                                    .font(.footnote)
                                    .fontWeight(.medium)
                            }
                            .frame(maxWidth: .infinity)
                        }
                    }
                    .padding(.vertical, 16)
                    .background(.white.opacity(0.14))
                    .cornerRadius(18)

                    VStack(spacing: 12) {
                        HStack {
                            Label("Luftfeuchte", systemImage: "cloud.rain.fill")
                            Spacer()
                            Text("68 %")
                                .foregroundStyle(.secondary)
                        }
                        Divider().opacity(0.35)
                        HStack {
                            Label("Wind", systemImage: "arrow.up.right")
                            Spacer()
                            Text("12 km/h")
                                .foregroundStyle(.secondary)
                        }
                        Divider().opacity(0.35)
                        HStack {
                            Label("Sonnenuntergang", systemImage: "sun.max")
                            Spacer()
                            Text("16:42")
                                .foregroundStyle(.secondary)
                        }
                    }
                    .font(.subheadline)
                    .padding(16)
                    .background(.white.opacity(0.12))
                    .cornerRadius(18)
                }
                .padding(20)
            }
        }
        .foregroundStyle(.white)
    }
}
`;

  const CHAT = String.raw`import SwiftUI

struct ContentView: View {
    @State private var draft = ""
    @State private var messages = ["Hallo! Wie geht das Projekt voran?", "Fast fertig. Der Parser läuft stabil.", "Super, dann testen wir morgen."]

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                ZStack {
                    Circle()
                        .fill(Color.blue.opacity(0.15))
                        .frame(width: 38, height: 38)
                    Text("L")
                        .fontWeight(.semibold)
                        .foregroundStyle(.blue)
                }

                VStack(alignment: .leading, spacing: 1) {
                    Text("Lea Brunner")
                        .fontWeight(.semibold)
                    Text("online")
                        .font(.caption)
                        .foregroundStyle(.green)
                }

                Spacer()

                Image(systemName: "phone.fill")
                    .foregroundStyle(.blue)
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 12)

            Divider()

            ScrollView {
                VStack(spacing: 10) {
                    ForEach(0..<messages.count) { i in
                        HStack {
                            if i % 2 == 0 {
                                Text(messages[i])
                                    .padding(.horizontal, 14)
                                    .padding(.vertical, 10)
                                    .background(.gray.opacity(0.15))
                                    .cornerRadius(16)
                                Spacer()
                            } else {
                                Spacer()
                                Text(messages[i])
                                    .padding(.horizontal, 14)
                                    .padding(.vertical, 10)
                                    .background(.blue)
                                    .foregroundStyle(.white)
                                    .cornerRadius(16)
                            }
                        }
                    }
                }
                .padding(18)
            }

            Divider()

            HStack(spacing: 10) {
                TextField("Nachricht", text: $draft)

                Button("Senden") {
                    if draft.count > 0 {
                        messages = messages + [draft]
                        draft = ""
                    }
                }
                .buttonStyle(.borderedProminent)
                .disabled(draft.count == 0)
            }
            .padding(14)
        }
    }
}
`;

  const FORM = String.raw`import SwiftUI

struct ContentView: View {
    @State private var name = ""
    @State private var email = ""
    @State private var plan = 1
    @State private var budget = 40.0
    @State private var newsletter = true
    @State private var sent = false

    var body: some View {
        NavigationStack {
            Form {
                Section("Kontakt") {
                    TextField("Name", text: $name)
                    TextField("E-Mail", text: $email)
                }

                Section(header: Text("Projekt")) {
                    HStack {
                        Text("Umfang")
                        Slider(value: $budget, in: 0...100, step: 5)
                        Text("\(budget)")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                            .frame(width: 34)
                    }

                    Toggle("Newsletter abonnieren", isOn: $newsletter)
                }

                Section {
                    Button("Anfrage senden") {
                        sent = true
                    }
                    .buttonStyle(.borderedProminent)
                    .frame(maxWidth: .infinity)

                    if sent {
                        Label("Anfrage gesendet", systemImage: "tray.fill")
                            .font(.footnote)
                            .foregroundStyle(.green)
                    }
                }
            }
            .navigationTitle("Projekt starten")
        }
    }
}
`;

  const TABS = String.raw`import SwiftUI

struct ContentView: View {
    @State private var liked = false

    var body: some View {
        TabView {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text("Entdecken")
                        .font(.largeTitle)
                        .fontWeight(.bold)

                    ForEach(0..<2) { i in
                        VStack(alignment: .leading, spacing: 8) {
                            Image(systemName: i == 0 ? "sparkles" : "flame.fill")
                                .font(.title2)
                                .foregroundStyle(i == 0 ? .purple : .orange)

                            Text(["SwiftUI ohne Xcode", "Ideen für morgen"][i])
                                .font(.headline)

                            Text(["Ein Parser, ein Renderer, kein Server.", "Drei Beispiele, die du sofort ändern kannst."][i])
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                        .padding(18)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(.gray.opacity(0.09))
                        .cornerRadius(16)
                    }
                }
                .padding(20)
            }
            .tabItem {
                Label("Start", systemImage: "house.fill")
            }

            VStack(spacing: 12) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 34, weight: .light))
                    .foregroundStyle(.secondary)
                Text("Suche")
                    .font(.title2)
                    .fontWeight(.semibold)
                Text("Tippe oben, um Beispiele zu finden.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            .padding(24)
            .tabItem {
                Label("Suche", systemImage: "magnifyingglass")
            }

            VStack(spacing: 12) {
                Image(systemName: liked ? "heart.fill" : "heart")
                    .font(.system(size: 38))
                    .foregroundStyle(.pink)

                Text(liked ? "Danke!" : "Favoriten")
                    .font(.title2)
                    .fontWeight(.semibold)

                Button(liked ? "Entfernen" : "Merken") {
                    liked = !liked
                }
                .buttonStyle(.bordered)
            }
            .padding(24)
            .tabItem {
                Label("Favoriten", systemImage: "heart.fill")
            }
        }
    }
}
`;

  const NAVIGATION = String.raw`import SwiftUI

struct Row: View {
    var title: String
    var icon: String
    var value: String

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: icon)
                .frame(width: 24)
                .foregroundStyle(.blue)

            Text(title)
            Spacer()
            Text(value)
                .foregroundStyle(.secondary)
        }
        .padding(.vertical, 10)
    }
}

struct DetailView: View {
    var title: String
    @State private var enabled = true

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(title)
                .font(.largeTitle)
                .fontWeight(.bold)

            Text("Diese Ansicht wurde über einen NavigationLink geöffnet. Der Zurück-Knopf oben führt zur Liste zurück.")
                .font(.subheadline)
                .foregroundStyle(.secondary)

            Toggle("Benachrichtigungen", isOn: $enabled)

            ProgressView(value: 0.65)

            Spacer()
        }
        .padding(20)
        .navigationTitle(title)
    }
}

struct ContentView: View {
    var body: some View {
        NavigationStack {
            List {
                Row(title: "Allgemein", icon: "gearshape", value: "12")
                Row(title: "Mitteilungen", icon: "bell", value: "3")

                NavigationLink("Profil") {
                    DetailView(title: "Profil")
                }
                .padding(.vertical, 4)

                NavigationLink("Datenschutz") {
                    DetailView(title: "Datenschutz")
                }
                .padding(.vertical, 4)

                NavigationLink("Über die App") {
                    DetailView(title: "Über die App")
                }
                .padding(.vertical, 4)
            }
            .navigationTitle("Einstellungen")
        }
    }
}
`;

  SS.examples = [
    { id: 'login', name: 'Login', subtitle: 'Formular, State, Button', code: LOGIN },
    { id: 'liste', name: 'Liste', subtitle: 'Navigation, Sections, ForEach', code: LIST },
    { id: 'karten', name: 'Karten', subtitle: 'Grid, eigene View, Tints', code: CARDS },
    { id: 'profil', name: 'Profil', subtitle: 'ZStack, Toggles, Statistik', code: PROFILE },
    { id: 'taschenrechner', name: 'Taschenrechner', subtitle: 'Grid, Aktionen, Zahlen', code: CALCULATOR },
    { id: 'wetter', name: 'Wetter', subtitle: 'Verlauf, Symbole, Icons', code: WEATHER },
    { id: 'chat', name: 'Chat', subtitle: 'Liste, Bubbles, Eingabe', code: CHAT },
    { id: 'formular', name: 'Formular', subtitle: 'Form, Slider, Sections', code: FORM },
    { id: 'tabs', name: 'Tabs', subtitle: 'TabView, ScrollView, State', code: TABS },
    { id: 'navigation', name: 'Navigation', subtitle: 'NavigationStack, Links, Detail', code: NAVIGATION }
  ];

  SS.defaultCode = LOGIN;
})();
