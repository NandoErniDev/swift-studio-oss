# Swift Studio 1.2.0 — source preview

This release includes the macOS editor and its SwiftUI-backed renderer, the standalone browser playground, ten interactive examples, and build instructions. The two editions implement different subsets of SwiftUI. See the [README](../README.md) for limitations and setup.

## Source checks

- [x] Apply MIT to original project files. Dependencies keep their own licenses.
- [x] Align the Rust workspace, lockfile and macOS bundle version. Set the minimum system version to macOS 14 to match the Swift package.
- [x] Check JavaScript syntax and run all 16 Node tests covering examples, state changes, diagnostics, assets and simulated offline behavior.
- [x] Check the deployed web calculator with 12 + 3 = 15 and capture real browser screenshots.

## Before distributing binaries or updating the hosted demo

- [ ] Run native CI, launch on a supported Mac and check editor integration, preview and samples.
- [ ] Test sharing, mobile controls and offline reload in real browsers with the new service worker.
- [ ] Check dependency notices, signing, notarization and integrity for any binaries.

This source preview includes no prebuilt macOS app.
