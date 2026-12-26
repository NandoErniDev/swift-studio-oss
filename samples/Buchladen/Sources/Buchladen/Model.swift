import SwiftUI

/// The data of the example. The preview reads top-level arrays, so `books`
/// is visible from every file.
let books = [
    "Der Process",
    "Siddhartha",
    "Homo Faber",
    "Die Verwandlung",
    "Maria Stuart",
    "Wilhelm Tell"
]

/// A plain model. The parser does not need it for the preview, but a real
/// project has types like this.
struct Book: Identifiable {
    let id: Int
    let title: String
    let kind: String
}
