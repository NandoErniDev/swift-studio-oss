import SwiftUI

/// The app starts as a small tab app: a catalogue with search and detail
/// pages, and a settings page with the iOS form controls.
struct ContentView: View {
    var body: some View {
        TabView {
            Katalog()
                .tabItem {
                    Label("Katalog", systemImage: "books.vertical")
                }
            Sammlung()
                .tabItem {
                    Label("Sammlung", systemImage: "slider.horizontal.3")
                }
        }
    }
}

/// The list: `Buch.alle` from `Buch.swift`, filtered by the search field.
/// `Neu` opens the sheet from `NeuesBuch`.
struct Katalog: View {
    @State private var suche = ""
    @State private var formular = false
    @AppStorage("lieblingsbuch") private var lieblingsbuch = ""

    private var buecher: [Buch] {
        Buch.alle.filter { $0.titel.localizedStandardContains(suche) }
    }

    var body: some View {
        NavigationStack {
            List {
                Section("\(buecher.count) Bücher") {
                    ForEach(buecher.sorted { $0.preis < $1.preis }) { buch in
                        NavigationLink(destination: BuchDetail(buch: buch)) {
                            HStack(spacing: 12) {
                                Text(buch.titel == lieblingsbuch ? "★" : "☆")
                                    .font(.title3)
                                    .foregroundStyle(buch.titel == lieblingsbuch ? .orange : .secondary)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(buch.titel)
                                        .font(.headline)
                                    Text("\(buch.autor.name) · \(buch.jahr) · \(buch.preisText)")
                                        .font(.footnote)
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }
                Section {
                    NavigationLink(destination: OnlineView()) {
                        Label("Im Internet suchen", systemImage: "globe")
                            .font(.footnote)
                    }
                }
            }
            .navigationTitle("Bibliothek")
            .searchable(text: $suche)
            .toolbar {
                ToolbarItem {
                    Button("Neu") { formular = true }
                }
            }
            .sheet(isPresented: $formular) {
                NeuesBuch()
            }
        }
    }
}

/// The second tab: a form with the iOS controls.
struct Sammlung: View {
    @State private var nurFavoriten = true
    @State private var sortierung = "Preis"
    @State private var ziel = 0.6
    @State private var exemplare = 2

    var body: some View {
        NavigationStack {
            Form {
                Section("Filtern") {
                    Toggle("Nur Favoriten", isOn: $nurFavoriten)
                    Picker("Sortierung", selection: $sortierung) {
                        Text("Preis").tag("Preis")
                        Text("Titel").tag("Titel")
                    }
                    .pickerStyle(.segmented)
                }
                Section("Leseziel") {
                    Slider(value: $ziel)
                    Stepper("Exemplare: \(exemplare)", value: $exemplare)
                    Text("\(Int(ziel * 100)) Prozent geschafft")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                Section {
                    Text(nurFavoriten ? "Nur Favoriten werden gezeigt." : "Alle Bücher werden gezeigt.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
            .navigationTitle("Sammlung")
        }
    }
}

/// The form in the sheet, opened from the catalogue.
struct NeuesBuch: View {
    @State private var titel = ""
    @State private var gelesen = false
    @State private var art = "Roman"
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Neues Buch")
                .font(.title2)
                .bold()
            TextField("Titel", text: $titel)
            Toggle("Schon gelesen", isOn: $gelesen)
            Picker("Art", selection: $art) {
                Text("Roman").tag("Roman")
                Text("Novelle").tag("Novelle")
            }
            .pickerStyle(.segmented)
            Text(gelesen ? "Gelesen" : "Noch nicht gelesen")
                .font(.footnote)
                .foregroundStyle(.secondary)
            Button("Sichern") { dismiss() }
        }
    }
}
