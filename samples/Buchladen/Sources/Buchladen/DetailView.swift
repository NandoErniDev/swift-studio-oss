import SwiftUI

/// The detail page. It receives the title from the list, so it only works
/// when the preview reads both files.
struct DetailView: View {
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

                Text("Ein Eintrag aus dem Buchladen. Diese Seite liegt in einer eigenen Datei.")
                    .foregroundStyle(.secondary)

                Button("Zurück zur Liste") { dismiss() }
            }
            .padding(24)
        }
        .navigationTitle(title)
    }
}
