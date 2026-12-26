import SwiftUI

/// The list. It uses data from `Model.swift`, opens `DetailView` from
/// `DetailView.swift` and the sheet from `EditSheet.swift`.
struct ContentView: View {
    @State private var query = ""
    @State private var title = ""
    @State private var notice = "Tippe auf ein Buch oder lege eines an."
    @State private var showForm = false
    @State private var showSaved = false

    var body: some View {
        NavigationStack {
            List {
                ForEach(books.filter { $0.contains(query) }, id: \.self) { book in
                    NavigationLink(book) {
                        DetailView(title: book)
                    }
                }

                Text(notice)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
            .searchable(text: $query)
            .navigationTitle("Buchladen")
            .toolbar {
                ToolbarItem {
                    Button("Neu") { showForm = true }
                }
            }
            .sheet(isPresented: $showForm) {
                EditSheet(title: $title, showSaved: $showSaved)
            }
            .alert("Gespeichert", isPresented: $showSaved) {
                Button("OK") { }
            } message: {
                Text("Der Titel steht jetzt im Formular.")
            }
            .animation(.easeInOut(duration: 0.2), value: showForm)
        }
    }
}
