import SwiftUI

/// The pages behind the settings rows.
struct ProfilSeite: View {
    @State private var name = "Alex"
    @State private var mail = "alex@example.org"
    @State private var oeffentlich = false

    var body: some View {
        List {
            Section("Name") {
                TextField("Name", text: $name)
                TextField("E-Mail", text: $mail)
            }
            Section("Sichtbarkeit") {
                Toggle("Profil öffentlich", isOn: $oeffentlich)
            }
            Section {
                Text("Diese Angaben sieht nur du.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        }
        .navigationTitle("Profil")
    }
}

struct UeberSeite: View {
    var body: some View {
        List {
            Section {
                VStack(spacing: 6) {
                    Image(systemName: "gear")
                        .font(.largeTitle)
                        .foregroundStyle(.blue)
                    Text("Einstellungen")
                        .font(.title3)
                        .bold()
                    Text("Version 1.1")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity)
            }
            Section("Angaben") {
                HStack {
                    Text("Hersteller")
                    Spacer()
                    Text("Alex")
                        .foregroundStyle(.secondary)
                }
                HStack {
                    Text("Bau")
                    Spacer()
                    Text("42")
                        .foregroundStyle(.secondary)
                }
            }
            Section {
                Text("Diese App zeigt, wie eine Vorschau aussehen soll.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        }
        .navigationTitle("Über")
    }
}

struct SpeicherSeite: View {
    var body: some View {
        List {
            Section("Belegt") {
                HStack {
                    Text("Fotos")
                    Spacer()
                    Text("2,4 GB")
                        .foregroundStyle(.secondary)
                }
                HStack {
                    Text("Dokumente")
                    Spacer()
                    Text("480 MB")
                        .foregroundStyle(.secondary)
                }
            }
            Section {
                ProgressView(value: 0.6)
                Text("60 Prozent des Speichers sind belegt.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        }
        .navigationTitle("Speicher")
    }
}

struct DatenschutzSeite: View {
    var body: some View {
        List {
            Section {
                Text("Diese App sammelt keine Daten. Alles bleibt auf dem Gerät.")
            }
            Section("Berechtigungen") {
                Text("Fotos: nicht erlaubt")
                    .foregroundStyle(.secondary)
                Text("Mitteilungen: erlaubt")
                    .foregroundStyle(.secondary)
            }
        }
        .navigationTitle("Datenschutz")
    }
}

struct AlbumSeite: View {
    let name: String

    var body: some View {
        List {
            Section {
                RoundedRectangle(cornerRadius: 12)
                    .fill(.orange)
                    .frame(height: 180)
            }
            Section("Fotos") {
                Text("12 Fotos")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                Text("Geteilt mit zwei Personen")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        }
        .navigationTitle(name)
    }
}

/// The sheet from the settings list.
struct ProfilBlatt: View {
    @State private var titel = ""
    @State private var wichtig = true
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Neues Profil")
                .font(.title2)
                .bold()
            TextField("Name", text: $titel)
            Toggle("Wichtig", isOn: $wichtig)
            Text(wichtig ? "Wird oben angezeigt." : "Wird unten einsortiert.")
                .font(.footnote)
                .foregroundStyle(.secondary)
            Button("Sichern") { dismiss() }
        }
    }
}
