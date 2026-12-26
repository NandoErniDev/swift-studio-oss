import SwiftUI

struct DeviceDef: Identifiable, Hashable {
    var id: String { name }
    var name: String
    var width: Double
    var height: Double
    var cornerRadius: Double
    var topInset: Double
    var bottomInset: Double
    var island: Bool
    var scale: Double
}

enum Devices {
    static let all: [DeviceDef] = [
        DeviceDef(name: "iPhone 15 Pro", width: 393, height: 852, cornerRadius: 55, topInset: 59, bottomInset: 34, island: true, scale: 3),
        DeviceDef(name: "iPhone 15 Pro Max", width: 430, height: 932, cornerRadius: 62, topInset: 59, bottomInset: 34, island: true, scale: 3),
        DeviceDef(name: "iPhone SE", width: 375, height: 667, cornerRadius: 2, topInset: 20, bottomInset: 0, island: false, scale: 2),
        DeviceDef(name: "iPhone 13 mini", width: 375, height: 812, cornerRadius: 50, topInset: 50, bottomInset: 34, island: false, scale: 3),
        DeviceDef(name: "iPad mini", width: 744, height: 1133, cornerRadius: 18, topInset: 24, bottomInset: 20, island: false, scale: 2)
    ]

    static func named(_ name: String) -> DeviceDef {
        all.first { $0.name == name } ?? all[0]
    }
}

// MARK: - Phone chrome drawn by the host (status bar, island, home indicator)

struct PhoneChrome: View {
    var device: DeviceDef
    var dark: Bool

    private var fg: Color { dark ? .white : .black }

    var body: some View {
        ZStack {
            VStack {
                HStack {
                    Text("9:41")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(fg)
                        .padding(.leading, 30)
                    Spacer()
                    HStack(spacing: 5) {
                        Image(systemName: "cellularbars")
                        Image(systemName: "wifi")
                        Image(systemName: "battery.100")
                    }
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(fg)
                    .padding(.trailing, 26)
                }
                .frame(height: device.topInset > 30 ? 54 : 20)
                Spacer()
                if device.bottomInset > 0 {
                    Capsule()
                        .fill(fg.opacity(0.85))
                        .frame(width: 140, height: 5)
                        .padding(.bottom, 9)
                }
            }
            if device.island {
                Capsule()
                    .fill(.black)
                    .frame(width: 124, height: 36)
                    .frame(maxHeight: .infinity, alignment: .top)
                    .padding(.top, 11)
            }
        }
        .allowsHitTesting(false)
    }
}

struct PhoneScreen: View {
    @ObservedObject var model: PreviewModel
    @ObservedObject var settings: HostSettings

    var body: some View {
        let device = settings.device
        ZStack {
            Group {
                if let program = model.program {
                    Renderer.view(program.root, model: model, env: Env(values: model.state))
                        .safeAreaInset(edge: .top, spacing: 0) {
                            Color.clear.frame(height: device.topInset)
                        }
                        .safeAreaInset(edge: .bottom, spacing: 0) {
                            Color.clear.frame(height: device.bottomInset)
                        }
                } else {
                    Color.clear
                }
            }
                .frame(width: device.width, height: device.height)
                .background(Color(.sRGB, white: settings.dark ? 0 : 1, opacity: 1))
                .preferredColorScheme(settings.dark ? .dark : .light)
            PhoneChrome(device: device, dark: settings.dark)
        }
        .frame(width: device.width, height: device.height)
        .clipShape(RoundedRectangle(cornerRadius: device.island || device.cornerRadius > 20 ? device.cornerRadius : 2, style: .continuous))
    }
}

@MainActor
final class HostSettings: ObservableObject {
    @Published var device = Devices.all[0]
    @Published var dark = false
}
