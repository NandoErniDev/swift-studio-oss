import SwiftUI

/// The detail page: nested author, price, date, computed values and a method
/// from `Buch.swift`. The favourite is a `@AppStorage` value.
struct BuchDetail: View {
    @Bindable var buch: Buch
    @AppStorage("lieblingsbuch") private var lieblingsbuch = ""

    var body: some View {
        List {
            Section {
                HStack(spacing: 14) {
                    Image(systemName: "book.closed")
                        .font(.title)
                        .foregroundStyle(.orange)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(buch.titel)
                            .font(.title3)
                            .bold()
                        Text(buch.beschreibung())
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                }
                Label("\(buch.autor.name) aus \(buch.autor.land)", systemImage: "person")
                    .font(.subheadline)
                Label("Erschienen: \(buch.erschienenText)", systemImage: "calendar")
                    .font(.subheadline)
                Label("Preis: \(buch.preisText)", systemImage: "tag")
                    .font(.subheadline)
            }
            Section("Kapitel") {
                Text("\(buch.kapitel.count) Kapitel")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                Text(buch.titel == lieblingsbuch ? "Dein Lieblingsbuch" : "Kein Favorit")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            Section {
                Button("Als Favorit merken") {
                    lieblingsbuch = buch.titel
                }
                Button("Favorit entfernen") {
                    lieblingsbuch = ""
                }
            }
        }
        .navigationTitle(buch.titel)
    }
}
