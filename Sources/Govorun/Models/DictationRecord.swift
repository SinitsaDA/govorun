import Foundation

struct DictationRecord: Identifiable, Codable, Equatable {
    var id: UUID = UUID()
    var createdAt: Date = Date()
    var text: String
    var language: String
    var audioDurationSec: Double
    var recognitionTimeMs: Int
}

struct ReplacementRule: Identifiable, Codable, Equatable {
    var id: UUID = UUID()
    var from: String
    var to: String
    var caseInsensitive: Bool = true
    var enabled: Bool = true
}
