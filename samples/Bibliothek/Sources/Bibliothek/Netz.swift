import Foundation

/// One request with `URLSession` and `async/await`. The preview shows the
/// title of the JSON answer, or "Keine Verbindung".
enum Netz {
    struct Post: Decodable {
        let title: String
    }

    static func lade(_ adresse: String) async -> String {
        guard let url = URL(string: adresse) else { return "Keine Verbindung" }
        do {
            let (data, response) = try await URLSession.shared.data(from: url)
            guard let status = (response as? HTTPURLResponse)?.statusCode, status < 400 else {
                return "Keine Verbindung"
            }
            let post = try JSONDecoder().decode(Post.self, from: data)
            return post.title
        } catch {
            return "Keine Verbindung"
        }
    }
}
