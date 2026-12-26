# Swift Studio

**Edit SwiftUI. See the result as you type.**

Swift Studio is an independent, lightweight experiment in SwiftUI development tooling. The native macOS app pairs a code editor and project tree with an interactive device preview. The browser edition is a dependency-free SwiftUI playground that can be used without installing Xcode or a simulator.

[Try the browser playground](https://swift.naerdev.ch) · [Architecture](ARCHITECTURE.md) · [Contribution guide](CONTRIBUTING.md) · [Roadmap](ROADMAP.md)

## Browser playground in action

The screenshots below are actual captures of the deployed web edition on 26 December 2026. All values are bundled example data, not usage or adoption statistics.

![Swift Studio web editor and live dashboard preview](docs/screenshots/web-preview.jpg)

![Dark theme and interactive calculator preview showing 12 + 3 = 15](docs/screenshots/web-calculator.jpg)

## Two editions, one idea

| | Native macOS | Browser playground |
| --- | --- | --- |
| Editor | Rust / GPUI | HTML, CSS, JavaScript |
| Preview | SwiftUI-backed renderer in the app process | Interpreted SwiftUI subset rendered into the DOM |
| Projects | Multiple local Swift files and selected JSON data | Single-file playground, examples, URL sharing |
| Setup | macOS, Xcode, Rust | Modern browser; no build step |
| Status | Experimental, source build | Experimental, web demo |

### Highlights

- Instant feedback for supported SwiftUI syntax, with interactive state and controls.
- Familiar editor features: syntax highlighting, tabs, search, undo, keyboard shortcuts, and completion.
- On macOS, SourceKit-LSP diagnostics, multi-file projects, and device previews in one workspace.
- On the web, ten built-in examples, selectable device sizes, themes, shareable code links, and offline support after installation.

## Quick start: web

Open the [live playground](https://swift.naerdev.ch), or serve the checked-out web folder locally:

```sh
python3 -m http.server 3000 --bind 127.0.0.1 --directory web
```

Open <http://127.0.0.1:3000>. Choose an example or paste a small SwiftUI view:

```swift
import SwiftUI

struct ContentView: View {
    @State private var count = 0

    var body: some View {
        VStack(spacing: 16) {
            Text("Count: \(count)")
                .font(.largeTitle)
            Button("Add") { count += 1 }
                .buttonStyle(.borderedProminent)
        }
        .padding(24)
    }
}
```

The web app stores the current code and interface preferences locally in the browser. Shared links contain the code itself in the URL fragment; do not share links containing secrets or private source. A service worker provides offline reloads on supported browsers after a successful initial load. See [web documentation](web/README.md) for the supported language subset and limitations.

## Build the native macOS edition

Requirements: macOS 14 or newer, Xcode with Swift 6, and a current Rust stable toolchain. The build uses platform tools including `swift`, `cargo`, `codesign`, `sips`, `iconutil`, and `rsync`. The native app is currently a source-build project; no signed/notarized download is promised here.

```sh
# From the root of your Swift Studio checkout
./tools/bundle.sh
open "dist/Swift Studio.app"
```

The generated bundle is ad-hoc signed, not notarized. Only build source you have reviewed and trust. Use Xcode and Apple's documented developer signing and notarization process for distributable binaries.

For development:

```sh
# Select a compatible Xcode installation if necessary.
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
swift build --package-path swift/PreviewHost -c release
cargo build --locked
./target/debug/swiftstudio
```

## Tests

```sh
# Dependency-free web tests (Node.js 22+)
node --test web/tests/smoke.test.cjs

# Native editor tests (macOS with Xcode and Rust)
cargo test --locked --workspace
swift build --package-path swift/PreviewHost -c release
```

The native tests cover editor and buffer behavior; the web tests exercise all bundled examples, state mutation, diagnostics and the offline asset list. Native GUI/device accuracy and notarization require separate validation. See [release readiness](docs/RELEASE_CHECKLIST.md) for the outstanding gates.

## Design and limitations

Swift Studio is **not Xcode, a Swift compiler, or an iOS simulator**. It supports a documented subset of SwiftUI and cannot be used to establish whether arbitrary Swift compiles or behaves correctly on a physical iPhone. The native renderer interprets source and renders supported views with SwiftUI; the web renderer uses its own parser and CSS/DOM layout. Unsupported syntax, platform APIs, and visual differences are expected. For production apps, compile and test with the official Apple toolchain and real devices.

The native edition may perform network requests for explicitly supported preview expressions. Treat unfamiliar project folders and links as untrusted; do not include sensitive data. The source-built native UI and web playground currently include German interface text.

## Project structure

```text
crates/app/           Active Rust/GPUI desktop application
swift/PreviewHost/   Swift preview core and integration library
samples/             Example Swift projects
web/                 Standalone browser edition
web/tests/           Browser-engine regression tests
tools/               Bundling and measurement scripts
docs/                Architecture and release notes
```

Earlier prototypes and design history remain in the repository. See [architecture](ARCHITECTURE.md), [project status](PROJECT_STATUS.md), [changelog](CHANGELOG.md), and [measurements](docs/MEASUREMENTS.md).

## Contributing

Bug reports, reproducible examples, parser tests, documentation improvements and narrowly scoped pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a change. See [SECURITY.md](SECURITY.md) for private vulnerability reporting.

## License

MIT — see [LICENSE](LICENSE). Third-party dependencies retain their respective licenses. Swift Studio is independent and is not affiliated with or endorsed by Apple Inc. Swift, SwiftUI, Xcode, and iPhone are Apple trademarks used descriptively.
