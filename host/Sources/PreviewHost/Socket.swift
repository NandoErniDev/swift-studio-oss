import Foundation
import SwiftUI

// MARK: - Unix socket client

final class SocketClient {
    private let path: String
    private var fd: Int32 = -1
    private var buffer = Data()
    private var closed = false
    var onMessage: ((Envelope) -> Void)?
    var onClose: (() -> Void)?

    init(path: String) {
        self.path = path
    }

    func start() -> Bool {
        fd = socket(AF_UNIX, SOCK_STREAM, 0)
        if fd < 0 { return false }
        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let bytes = Array(path.utf8)
        if bytes.count >= 104 { return false }
        withUnsafeMutablePointer(to: &addr.sun_path) { ptr in
            ptr.withMemoryRebound(to: CChar.self, capacity: 104) { dst in
                for (i, b) in bytes.enumerated() { dst[i] = CChar(bitPattern: b) }
                dst[bytes.count] = 0
            }
        }
        let size = socklen_t(MemoryLayout<sockaddr_un>.size)
        let ok = withUnsafePointer(to: &addr) { p -> Bool in
            p.withMemoryRebound(to: sockaddr.self, capacity: 1) { sp in
                connect(fd, sp, size) == 0
            }
        }
        if !ok {
            close(fd)
            fd = -1
            return false
        }
        DispatchQueue.global(qos: .userInteractive).async { [weak self] in
            self?.readLoop()
        }
        return true
    }

    private func readLoop() {
        var chunk = [UInt8](repeating: 0, count: 1 << 16)
        while !closed {
            let n = read(fd, &chunk, chunk.count)
            if n <= 0 { break }
            buffer.append(contentsOf: chunk[0..<n])
            while let idx = buffer.firstIndex(of: 0x0A) {
                let line = buffer[buffer.startIndex..<idx]
                buffer.removeSubrange(buffer.startIndex...idx)
                guard !line.isEmpty else { continue }
                do {
                    let env = try JSONDecoder().decode(Envelope.self, from: Data(line))
                    DispatchQueue.main.async { [weak self] in self?.onMessage?(env) }
                } catch {
                    let msg = String(data: Data(line), encoding: .utf8) ?? ""
                    log("bad message: \(error.localizedDescription) \(msg.prefix(200))")
                }
            }
        }
        closed = true
        DispatchQueue.main.async { [weak self] in self?.onClose?() }
    }

    func send(_ obj: [String: Any]) {
        guard fd >= 0 else { return }
        let data = (try? JSONSerialization.data(withJSONObject: obj)) ?? Data()
        var payload = data
        payload.append(0x0A)
        payload.withUnsafeBytes { raw in
            guard let base = raw.baseAddress else { return }
            var total = 0
            while total < raw.count {
                let n = write(fd, base + total, raw.count - total)
                if n <= 0 { return }
                total += n
            }
        }
    }

    func stop() {
        closed = true
        if fd >= 0 { close(fd); fd = -1 }
    }
}

func log(_ s: String) {
    FileHandle.standardError.write(Data(("[host] " + s + "\n").utf8))
}
