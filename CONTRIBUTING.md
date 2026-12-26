# Contributing to Swift Studio

Thank you for helping improve a small, independent development tool.

## Start here

1. Read the [README](README.md) and [roadmap](ROADMAP.md).
2. Reproduce the issue against the current branch using the smallest possible SwiftUI example.
3. For a substantial architecture or scope change, open an issue before investing in implementation.
4. Fork the repository, create a focused branch, and include a test or a reproducible verification procedure with your change.
5. Run the tests relevant to the edition you changed. Describe any tests you could not run.

## Web edition

The web app intentionally has no npm runtime dependencies or build step. Run `python3 -m http.server 3000 --directory web` from the root, and `node --test web/tests/smoke.test.cjs` with Node 22+. Keep the parser, renderer, and DOM patching separate. Add a minimal test for each new supported language feature. If you change cached files, update the service worker cache version.

## Native edition

Use macOS 14+ with Swift 6/Xcode and current stable Rust. Run `cargo test --locked --workspace` and `swift build --package-path swift/PreviewHost -c release`. Test editor changes separately from preview behavior. If you change the app bundle, validate a clean source build on the intended macOS/CPU architecture.

## Pull requests

Include the problem, your approach, expected behavior, test results and limitations. Screenshots are helpful for UI changes; avoid including personal files, names or private code. Do not submit copyrighted third-party assets or secrets. By contributing, you confirm that you have the right to submit your changes under the repository's MIT license. Keep third-party notices and licenses intact.

Please be respectful, constructive, and specific. Report security issues privately using [SECURITY.md](SECURITY.md).
