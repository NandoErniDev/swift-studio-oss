import SwiftUI

/// The optional network part: opened from the list, it loads one JSON answer
/// with `URLSession` in `.task` and shows the title.
struct OnlineView: View {
    @State private var online = "Lädt…"

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Aus dem Internet")
                .font(.headline)
            Text(online)
                .font(.footnote)
                .foregroundStyle(.secondary)
        }
        .padding(20)
        .navigationTitle("Online")
        .task {
            online = await Netz.lade("https://jsonplaceholder.typicode.com/todos/1")
        }
    }
}
