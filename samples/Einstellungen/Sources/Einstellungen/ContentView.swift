import SwiftUI

/// A small app in the shape of an iPhone app: settings with groups and
/// switches, and a photo list with sections and images.
struct ContentView: View {
    var body: some View {
        TabView {
            Allgemein()
                .tabItem {
                    Label("Allgemein", systemImage: "gear")
                }
            Fotos()
                .tabItem {
                    Label("Fotos", systemImage: "photo.on.rectangle")
                }
        }
    }
}

struct Allgemein: View {
    @AppStorage("mitteilungen") private var mitteilungen = true
    @State private var ton = false
    @State private var ansicht = "Liste"
    @State private var groesse = 0.7
    @State private var bearbeiten = false

    var body: some View {
        NavigationStack {
            List {
                Section("Profil") {
                    HStack(spacing: 12) {
                        Image(systemName: "person.crop.circle.fill")
                            .font(.largeTitle)
                            .foregroundStyle(.blue)
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Alex")
                                .font(.headline)
                            Text("alex@example.org")
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                        }
                    }
                    NavigationLink(destination: ProfilSeite()) {
                        Label("Profil bearbeiten", systemImage: "person")
                    }
                }
                Section("Mitteilungen") {
                    Toggle("Mitteilungen", isOn: $mitteilungen)
                    Toggle("Ton", isOn: $ton)
                }
                Section("Anzeige") {
                    Picker("Ansicht", selection: $ansicht) {
                        Text("Liste").tag("Liste")
                        Text("Raster").tag("Raster")
                    }
                    .pickerStyle(.segmented)
                    Slider(value: $groesse)
                    Text("Schriftgrösse: \(Int(groesse * 100)) Prozent")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                Section("Info") {
                    NavigationLink(destination: UeberSeite()) {
                        Label("Über diese App", systemImage: "info.circle")
                    }
                    NavigationLink(destination: SpeicherSeite()) {
                        Label("Speicher", systemImage: "internaldrive")
                    }
                    NavigationLink(destination: DatenschutzSeite()) {
                        Label("Datenschutz", systemImage: "lock.shield")
                    }
                    NavigationLink(destination: DatenschutzSeite()) {
                        Label("Lizenzen", systemImage: "doc.text")
                    }
                }
            }
            .navigationTitle("Einstellungen")
            .toolbar {
                ToolbarItem {
                    Button("Neu") { bearbeiten = true }
                }
            }
            .sheet(isPresented: $bearbeiten) {
                ProfilBlatt()
            }
        }
    }
}

struct Fotos: View {
    @State private var suche = ""

    var body: some View {
        NavigationStack {
            List {
                Section("Für dich") {
                    ScrollView(.horizontal) {
                        HStack(spacing: 12) {
                            VStack(alignment: .leading, spacing: 6) {
                                ZStack {
                                    RoundedRectangle(cornerRadius: 12)
                                        .fill(.blue)
                                        .frame(width: 132, height: 88)
                                    Image(systemName: "airplane")
                                        .font(.title)
                                        .foregroundStyle(.white)
                                }
                                Text("Reisen")
                                    .font(.footnote)
                            }
                            VStack(alignment: .leading, spacing: 6) {
                                ZStack {
                                    RoundedRectangle(cornerRadius: 12)
                                        .fill(.green)
                                        .frame(width: 132, height: 88)
                                    Image(systemName: "person.2.fill")
                                        .font(.title)
                                        .foregroundStyle(.white)
                                }
                                Text("Familie")
                                    .font(.footnote)
                            }
                            VStack(alignment: .leading, spacing: 6) {
                                ZStack {
                                    RoundedRectangle(cornerRadius: 12)
                                        .fill(.orange)
                                        .frame(width: 132, height: 88)
                                    Image(systemName: "briefcase.fill")
                                        .font(.title)
                                        .foregroundStyle(.white)
                                }
                                Text("Arbeit")
                                    .font(.footnote)
                            }
                            VStack(alignment: .leading, spacing: 6) {
                                ZStack {
                                    RoundedRectangle(cornerRadius: 12)
                                        .fill(.teal)
                                        .frame(width: 132, height: 88)
                                    Image(systemName: "pawprint.fill")
                                        .font(.title)
                                        .foregroundStyle(.white)
                                }
                                Text("Tiere")
                                    .font(.footnote)
                            }
                            VStack(alignment: .leading, spacing: 6) {
                                ZStack {
                                    RoundedRectangle(cornerRadius: 12)
                                        .fill(.pink)
                                        .frame(width: 132, height: 88)
                                    Image(systemName: "fork.knife")
                                        .font(.title)
                                        .foregroundStyle(.white)
                                }
                                Text("Essen")
                                    .font(.footnote)
                            }
                            VStack(alignment: .leading, spacing: 6) {
                                ZStack {
                                    RoundedRectangle(cornerRadius: 12)
                                        .fill(.purple)
                                        .frame(width: 132, height: 88)
                                    Image(systemName: "leaf.fill")
                                        .font(.title)
                                        .foregroundStyle(.white)
                                }
                                Text("Natur")
                                    .font(.footnote)
                            }
                        }
                    }
                }
                Section("Alben") {
                    ForEach(alben.filter { $0.contains(suche) }, id: \.self) { name in
                        NavigationLink(destination: AlbumSeite(name: name)) {
                            HStack(spacing: 12) {
                                ZStack {
                                    RoundedRectangle(cornerRadius: 8)
                                        .fill(.orange)
                                        .frame(width: 44, height: 44)
                                    Image(systemName: "photo.fill")
                                        .foregroundStyle(.white)
                                }
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(name)
                                        .font(.headline)
                                    Text("12 Fotos · zuletzt gestern")
                                        .font(.footnote)
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }
                Section {
                    Text("Alben werden mit iCloud synchronisiert.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
            .navigationTitle("Fotos")
            .searchable(text: $suche)
        }
    }
}
