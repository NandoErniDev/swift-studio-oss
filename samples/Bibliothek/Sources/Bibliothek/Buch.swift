import Foundation
import Observation

/// A nested model: one book has one author.
struct Autor: Codable {
    let name: String
    let land: String
}

/// A book. An `@Observable` class, so the list and the detail page share it.
@Observable
final class Buch: Identifiable {
    let id: Int
    let titel: String
    let autor: Autor
    let jahr: Int
    let preis: Double
    let erschienen: Date
    var kapitel: [String]
    var favorit: Bool

    init(id: Int, titel: String, autor: Autor, jahr: Int, preis: Double, erschienen: Date, kapitel: [String], favorit: Bool) {
        self.id = id
        self.titel = titel
        self.autor = autor
        self.jahr = jahr
        self.preis = preis
        self.erschienen = erschienen
        self.kapitel = kapitel
        self.favorit = favorit
    }

    /// Computed properties and a small method, used by the views.
    var preisProPaar: Double { preis * 2 }
    var preisText: String { preis.formatted(.currency(code: "CHF")) }
    var erschienenText: String { erschienen.formatted(date: .abbreviated, time: .omitted) }

    func beschreibung() -> String { "\(titel) von \(autor.name)" }

    /// The rows the app shows, decoded from `buecher.json`.
    static let alle: [Buch] = Buch.laden("buecher.json")

    static func laden(_ name: String) -> [Buch] {
        struct Daten: Decodable {
            struct Person: Decodable {
                let name: String
                let land: String
            }
            let id: Int
            let titel: String
            let autor: Person
            let jahr: Int
            let preis: Double
            let erschienen: Date
            let kapitel: [String]
            let favorit: Bool
        }
        guard let url = Bundle.main.url(forResource: name, withExtension: nil),
              let data = try? Data(contentsOf: url)
        else { return [] }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        guard let daten = try? decoder.decode([Daten].self, from: data) else { return [] }
        return daten.map {
            Buch(
                id: $0.id,
                titel: $0.titel,
                autor: Autor(name: $0.autor.name, land: $0.autor.land),
                jahr: $0.jahr,
                preis: $0.preis,
                erschienen: $0.erschienen,
                kapitel: $0.kapitel,
                favorit: $0.favorit
            )
        }
    }
}
