import SwiftUI

struct ContentView: View {
    @State private var count = 0
    @State private var name = "Alex"
    @State private var isOn = true
    @State private var level = 0.4

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text("Swift Studio")
                        .font(.largeTitle)
                        .bold()

                    Text("Hello, \(name)")
                        .font(.body)
                        .foregroundStyle(.secondary)

                    HStack(spacing: 12) {
                        Button("Tap me") {
                            count += 1
                        }
                        .padding(10)
                        .background(.blue)
                        .foregroundStyle(.white)
                        .cornerRadius(8)

                        Button {
                            count = 0
                        } label: {
                            Text("Reset")
                        }
                    }

                    if count > 0 {
                        Text("Tapped \(count) times")
                    } else {
                        Text("Not tapped yet")
                    }

                    TextField("Your name", text: $name)
                        .padding(8)
                        .background(.gray.opacity(0.15))
                        .cornerRadius(6)

                    Toggle("Enabled", isOn: $isOn)

                    Slider(value: $level, in: 0.0...1.0)

                    ProgressView(value: level)

                    FeatureCard(title: "Live preview", detail: isOn ? "On" : "Off")

                    NavigationLink("Open details") {
                        DetailView(count: count)
                    }
                }
                .padding(20)
            }
            .navigationTitle("Home")
        }
    }
}

struct FeatureCard: View {
    let title: String
    let detail: String

    var body: some View {
        HStack {
            Image(systemName: "bolt.fill")
                .foregroundStyle(.yellow)
            VStack(alignment: .leading) {
                Text(title).bold()
                Text(detail).font(.caption)
            }
            Spacer()
        }
        .padding(12)
        .background(.gray.opacity(0.12))
        .cornerRadius(10)
    }
}

struct DetailView: View {
    let count: Int

    var body: some View {
        VStack(spacing: 10) {
            Text("Details").font(.title)
            Text("Count was \(count)")
            Image(systemName: "checkmark.circle.fill")
                .foregroundStyle(.green)
        }
        .padding()
    }
}
