import SwiftUI

/// The sheet: a text field, a picker and a button that opens the alert in
/// `ContentView`. The bindings come from the parent view.
struct EditSheet: View {
    @Binding var title: String
    @Binding var showSaved: Bool
    @State private var kind = "Roman"
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 14) {
            Text("Neues Buch")
                .font(.title2)
                .bold()

            TextField("Titel", text: $title)

            Picker("Art", selection: $kind) {
                Text("Roman").tag("Roman")
                Text("Novelle").tag("Novelle")
            }
            .pickerStyle(.segmented)

            Text("Art: \(kind)")
                .foregroundStyle(.secondary)

            Button("Speichern") { showSaved = true }

            Button("Fertig") { dismiss() }
        }
        .padding(20)
        .transition(.move(edge: .bottom))
    }
}
