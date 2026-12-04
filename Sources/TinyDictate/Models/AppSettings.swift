import Combine
import Foundation

enum TriggerMode: String, Codable, CaseIterable, Identifiable {
    case hold
    case toggle

    var id: String { rawValue }

    var title: String {
        switch self {
        case .hold: return "Удержание"
        case .toggle: return "Нажатие (вкл/выкл)"
        }
    }

    var description: String {
        switch self {
        case .hold: return "Держите клавишу, пока говорите. Отпустите — текст вставится."
        case .toggle: return "Нажмите один раз, чтобы начать, и ещё раз — чтобы остановить."
        }
    }
}

enum LanguageOption: String, Codable, CaseIterable, Identifiable {
    case ru = "ru"
    case ruEn = "ru,en"
    case en = "en"
    case uk = "uk"
    case auto = "ru,en,uk"

    var id: String { rawValue }

    var title: String {
        switch self {
        case .ru: return "Русский (быстрее всего)"
        case .ruEn: return "Русский + English (автоопределение)"
        case .en: return "English"
        case .uk: return "Українська"
        case .auto: return "Все языки модели (ru, en, uk)"
        }
    }

    var shortTitle: String {
        switch self {
        case .ru: return "RU"
        case .ruEn: return "RU + EN"
        case .en: return "EN"
        case .uk: return "UK"
        case .auto: return "Авто"
        }
    }
}

struct StoredSettings: Codable, Equatable {
    var hotkey: HotkeySpec = .rightOption
    var triggerMode: TriggerMode = .hold
    var language: LanguageOption = .ru
    var preferredMicUID: String = "" // "" = system default
    var avoidBluetoothMic: Bool = true
    var muteOtherAudio: Bool = false
    var playSounds: Bool = true
    var restoreClipboard: Bool = true
    var copyOnly: Bool = false
    var showHUD: Bool = true
    var appendTrailingSpace: Bool = false
    var beamWidth: Int = 4
    var replacements: [ReplacementRule] = [
        ReplacementRule(from: "гитеа", to: "Gitea"),
        ReplacementRule(from: "юнифай", to: "UniFi"),
        ReplacementRule(from: "антигравити", to: "Antigravity"),
        ReplacementRule(from: "гитхаб", to: "GitHub")
    ]
}

@MainActor
final class SettingsStore: ObservableObject {
    @Published var settings: StoredSettings {
        didSet { saveSettings() }
    }
    @Published var history: [DictationRecord] = [] {
        didSet { saveHistory() }
    }

    private let appSupportDir: URL
    private let settingsURL: URL
    private let historyURL: URL
    private let maxHistoryCount = 100

    init() {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        self.appSupportDir = base.appendingPathComponent("TinyDictate", isDirectory: true)
        self.settingsURL = appSupportDir.appendingPathComponent("settings.json")
        self.historyURL = appSupportDir.appendingPathComponent("history.json")

        try? FileManager.default.createDirectory(at: appSupportDir, withIntermediateDirectories: true)

        if let data = try? Data(contentsOf: settingsURL),
           let decoded = try? JSONDecoder().decode(StoredSettings.self, from: data) {
            self.settings = decoded
        } else {
            self.settings = StoredSettings()
        }

        if let data = try? Data(contentsOf: historyURL),
           let decoded = try? JSONDecoder().decode([DictationRecord].self, from: data) {
            self.history = decoded
        }
    }

    func addRecord(_ record: DictationRecord) {
        history.insert(record, at: 0)
        if history.count > maxHistoryCount {
            history = Array(history.prefix(maxHistoryCount))
        }
    }

    func clearHistory() {
        history.removeAll()
    }

    private func saveSettings() {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let data = try? encoder.encode(settings) {
            try? data.write(to: settingsURL, options: .atomic)
        }
    }

    private func saveHistory() {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted]
        if let data = try? encoder.encode(history) {
            try? data.write(to: historyURL, options: .atomic)
        }
    }
}
