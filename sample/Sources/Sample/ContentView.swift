import SwiftUI

struct ContentView: View {
    @State private var taps = 0
    @State private var name = "Buffy"
    @State private var volume = 0.4
    @State private var loud = true

    var body: some View {
        TabView {
            NavigationStack {
                List {
                    Text("Swift Studio")
                        .font(.largeTitle)
                        .bold()

                    Text("Edit on the left. Use the preview on the right.")
                        .foregroundStyle(.secondary)

                    TextField("Name", text: $name)

                    Text("Hello, \(name)")
                        .foregroundStyle(.secondary)

                    NavigationLink("Details") {
                        VStack(spacing: 14) {
                            Text("Details")
                                .font(.title)
                                .bold()
                            Text("Clicks and keys go to the preview.")
                                .foregroundStyle(.secondary)
                        }
                        .padding(24)
                    }

                    Toggle("Loud", isOn: $loud)

                    Slider(value: $volume)

                    Text("Volume: \(volume)")
                        .foregroundStyle(.secondary)

                    Text("Row 1")
                        .foregroundStyle(.secondary)

                    Text("Row 2")
                        .foregroundStyle(.secondary)

                    Text("Row 3")
                        .foregroundStyle(.secondary)

                    Text("Row 4")
                        .foregroundStyle(.secondary)

                    Text("Row 5")
                        .foregroundStyle(.secondary)

                    Text("Row 6")
                        .foregroundStyle(.secondary)

                    Text("Row 7")
                        .foregroundStyle(.secondary)

                    Text("Row 8")
                        .foregroundStyle(.secondary)

                    Text("Row 9")
                        .foregroundStyle(.secondary)

                    Text("Row 10")
                        .foregroundStyle(.secondary)

                    Text("Row 11")
                        .foregroundStyle(.secondary)

                    Text("Row 12")
                        .foregroundStyle(.secondary)
                }
            }
            .navigationTitle("Home")
            .tabItem { Label("Home", systemImage: "house") }

            VStack(spacing: 14) {
                Text("Settings")
                    .font(.title)
                    .bold()
                Toggle("Loud", isOn: $loud)
                Slider(value: $volume)
                Text("Volume: \(volume)")
                    .foregroundStyle(.secondary)
                Button("Tap me") { taps += 1 }
                Text("Taps: \(taps)")
                    .foregroundStyle(.secondary)
            }
            .padding(24)
            .tabItem { Label("Settings", systemImage: "gear") }
        }
    }
}
