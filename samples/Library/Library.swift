import SwiftUI

/// A small library app: search, a detail page, a sheet with a form and an
/// alert. It uses the parts of SwiftUI that the preview understands.
struct LibraryView: View {
    @State private var query = ""
    @State private var genre = "Alle"
    @State private var books = [
        "Der Process — Kafka",
        "Siddhartha — Hesse",
        "Homo Faber — Frisch",
        "Die Verwandlung — Kafka",
        "Steppenwolf — Hesse",
        "Stiller — Frisch"
    ]
    @State private var title = ""
    @State private var notice = "Suche ein Buch oder lege eines an."
    @State private var showForm = false
    @State private var showSaved = false

    var body: some View {
        NavigationStack {
            List {
                TextField("Buch suchen", text: $query)

                Picker("Genre", selection: $genre) {
                    Text("Alle").tag("Alle")
                    Text("Roman").tag("Roman")
                    Text("Novelle").tag("Novelle")
                }
                .pickerStyle(.segmented)

                ForEach(books.filter { $0.contains(query) }, id: \.self) { book in
                    NavigationLink(book) {
                        BookDetail(title: book)
                    }
                }

                Text(notice)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            .listStyle(.insetGrouped)
            .navigationTitle("Bibliothek")
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Neu") { showForm = true }
                }
            }
            .sheet(isPresented: $showForm) {
                BookForm(title: $title, notice: $notice, showSaved: $showSaved)
            }
            .alert("Gespeichert", isPresented: $showSaved) {
                Button("OK") { }
            } message: {
                Text("Der Titel steht jetzt in der Liste.")
            }
        }
    }
}

struct BookDetail: View {
    let title: String
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        ScrollView {
            VStack(spacing: 16) {
                Image(systemName: "book.closed")
                    .font(.largeTitle)

                Text(title)
                    .font(.title2)
                    .bold()

                Divider()

                Text("Ein Eintrag aus der Beispielbibliothek. Tippe auf Zurück, um die Liste wieder zu sehen.")
                    .foregroundStyle(.secondary)

                Button("Zurück zur Liste") { dismiss() }
            }
            .padding(24)
        }
        .navigationTitle("Buch")
    }
}

struct BookForm: View {
    @Binding var title: String
    @Binding var notice: String
    @Binding var showSaved: Bool
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                TextField("Titel", text: $title)

                Button("Speichern") {
                    notice = title
                    showSaved = true
                    dismiss()
                }
            }
            .navigationTitle("Neues Buch")
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fertig") { dismiss() }
                }
            }
        }
    }
}
