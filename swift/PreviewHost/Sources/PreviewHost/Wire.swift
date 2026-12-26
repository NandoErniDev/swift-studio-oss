import Foundation

/// Length-prefixed framing over a Unix socket.
/// Rust -> host : u32 length, then UTF-8 JSON (RenderRequest)
/// host -> Rust : u32 length, then one message (see Wire.Message)
enum Wire {
    struct RenderRequest: Decodable {
        var source: String
        var width: Int
        var height: Int
        var scale: Double
        var dark: Bool
        var id: UInt64
        var safeTop: Double = 0
        var safeBottom: Double = 0
    }

    enum Kind: UInt8 {
        case frame = 1
        case status = 2
        case hello = 3
    }

    static func readExact(_ fd: Int32, _ count: Int) -> Data? {
        var data = Data(count: count)
        var got = 0
        let ok = data.withUnsafeMutableBytes { raw -> Bool in
            guard let base = raw.baseAddress else { return false }
            while got < count {
                let n = read(fd, base + got, count - got)
                if n <= 0 { return false }
                got += n
            }
            return true
        }
        return ok ? data : nil
    }

    static func readMessage(_ fd: Int32) -> Data? {
        guard let header = readExact(fd, 4) else { return nil }
        let length = Int(header.withUnsafeBytes { $0.load(as: UInt32.self) })
        guard length > 0, length < 64 << 20 else { return nil }
        return readExact(fd, length)
    }

    static func writeMessage(_ fd: Int32, _ payload: Data) {
        var out = Data(capacity: payload.count + 4)
        var length = UInt32(payload.count)
        withUnsafeBytes(of: &length) { out.append(contentsOf: $0) }
        out.append(payload)
        out.withUnsafeBytes { raw in
            guard let base = raw.baseAddress else { return }
            var sent = 0
            while sent < raw.count {
                let n = write(fd, base + sent, raw.count - sent)
                if n <= 0 { return }
                sent += n
            }
        }
    }

    static func encodeFrame(width: Int, height: Int, scale: Double, rgba: Data) -> Data {
        var out = Data(capacity: rgba.count + 32)
        out.append(Kind.frame.rawValue)
        var w = UInt32(width), h = UInt32(height)
        var s = Float(scale)
        var id: UInt64 = 0
        withUnsafeBytes(of: &w) { out.append(contentsOf: $0) }
        withUnsafeBytes(of: &h) { out.append(contentsOf: $0) }
        withUnsafeBytes(of: &s) { out.append(contentsOf: $0) }
        withUnsafeBytes(of: &id) { out.append(contentsOf: $0) }
        out.append(rgba)
        return out
    }

    static func encodeStatus(_ json: [String: Any]) -> Data {
        var out = Data()
        out.append(Kind.status.rawValue)
        let body = (try? JSONSerialization.data(withJSONObject: json)) ?? Data("{}".utf8)
        out.append(body)
        return out
    }
}

/// Connect to a Unix domain socket with a short retry window.
func connectUnix(path: String, retries: Int = 100) -> Int32? {
    for _ in 0..<retries {
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        if fd < 0 { return nil }
        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let pathBytes = Array(path.utf8)
        if pathBytes.count >= MemoryLayout.size(ofValue: addr.sun_path) {
            close(fd)
            return nil
        }
        withUnsafeMutablePointer(to: &addr.sun_path) { ptr in
            ptr.withMemoryRebound(to: CChar.self, capacity: pathBytes.count) { chars in
                for (i, b) in pathBytes.enumerated() { chars[i] = CChar(bitPattern: b) }
            }
        }
        let size = socklen_t(MemoryLayout<sockaddr_un>.size)
        let result = withUnsafePointer(to: &addr) { ptr in
            ptr.withMemoryRebound(to: sockaddr.self, capacity: 1) { sa in
                connect(fd, sa, size)
            }
        }
        if result == 0 { return fd }
        close(fd)
        usleep(20_000)
    }
    return nil
}
