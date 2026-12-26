import Foundation

/// The network part of the preview: `.task` bodies of the form
/// `online = await Netz.lade("https://…")` fetch the address with
/// `URLSession`, decode the JSON and put the first text field into `online`.
/// A failed request shows "Keine Verbindung" instead of crashing.
public enum PreviewNetwork {
    public static func run(_ body: String, store: PreviewStore) async {
        guard let target = targetState(in: body), let address = address(in: body),
              let url = URL(string: address)
        else { return }
        do {
            var request = URLRequest(url: url)
            request.timeoutInterval = 8
            let (data, response) = try await URLSession.shared.data(for: request)
            if let status = (response as? HTTPURLResponse)?.statusCode, status >= 400 {
                throw URLError(.badServerResponse)
            }
            let text = try firstText(in: data)
            await MainActor.run { store.set(target, .string(text)) }
        } catch {
            await MainActor.run { store.set(target, .string("Keine Verbindung")) }
        }
    }

    /// `online = await …` -> `online`
    static func targetState(in body: String) -> String? {
        guard let equal = body.firstIndex(of: "=") else { return nil }
        let left = body[body.startIndex..<equal]
        return left.split(separator: ".").last.map { $0.trimmingCharacters(in: .whitespaces) }
    }

    /// The first `"https://…"` inside the closure.
    static func address(in body: String) -> String? {
        guard let start = body.range(of: "\"http") else { return nil }
        let rest = body[start.lowerBound...]
        guard let end = rest.dropFirst().firstIndex(of: "\"") else { return nil }
        return String(rest[rest.startIndex...end].dropFirst().dropLast())
    }

    /// `{"title": "…"}`, `[{"name": "…"}]` or `{"data": …}`.
    static func firstText(in data: Data) throws -> String {
        let object = try JSONSerialization.jsonObject(with: data)
        if let text = text(in: object) { return text }
        throw URLError(.cannotParseResponse)
    }

    private static func text(in object: Any) -> String? {
        if let dictionary = object as? [String: Any] {
            for key in ["title", "titel", "name", "text"] {
                if let value = dictionary[key] as? String { return value }
            }
            for value in dictionary.values {
                if let text = text(in: value) { return text }
            }
        }
        if let array = object as? [Any] {
            for value in array {
                if let text = text(in: value) { return text }
            }
        }
        return nil
    }
}
