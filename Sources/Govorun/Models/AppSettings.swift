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

struct LanguageChoice: Identifiable, Hashable {
    let code: String   // e.g. "ru", "ru,en", "" (all model languages)
    let title: String
    let shortTitle: String

    var id: String { code }

    static func choices(for availableLangs: [String]) -> [LanguageChoice] {
        var result: [LanguageChoice] = []

        if availableLangs.count > 1 {
            result.append(LanguageChoice(
                code: "",
                title: "Авто (\(availableLangs.joined(separator: ", ")))",
                shortTitle: "Авто"
            ))
        }

        if availableLangs.contains("ru") && availableLangs.contains("en") && availableLangs.count > 2 {
            result.append(LanguageChoice(
                code: "ru,en",
                title: "Русский + English (автоопределение)",
                shortTitle: "RU + EN"
            ))
        }

        for lang in availableLangs {
            result.append(LanguageChoice(
                code: lang,
                title: displayName(for: lang),
                shortTitle: lang.uppercased()
            ))
        }

        if result.isEmpty {
            result.append(LanguageChoice(code: "ru", title: "Русский", shortTitle: "RU"))
        }
        return result
    }

    static func displayName(for code: String) -> String {
        switch code.lowercased() {
        case "ru": return "Русский (быстрее всего)"
        case "en": return "English"
        case "uk": return "Українська"
        case "es": return "Español"
        case "it": return "Italiano"
        case "pt": return "Português"
        case "fr": return "Français"
        case "de": return "Deutsch"
        case "pl": return "Polski"
        case "cs": return "Čeština"
        case "sk": return "Slovenčina"
        case "tr": return "Türkçe"
        case "az": return "Azərbaycanca"
        case "zh": return "Китайский (中文)"
        case "ar": return "Арабский (العربية)"
        case "fa": return "Персидский (فارسی)"
        case "uz", "uz_latin", "uz_cyrillic": return "Узбекский (\(code))"
        case "id": return "Индонезийский"
        case "ms": return "Малайский"
        case "hi": return "Хинди"
        case "mr": return "Маратхи"
        case "ur": return "Урду"
        case "km": return "Кхмерский"
        default: return code.uppercased()
        }
    }
}

enum HUDPosition: String, Codable, CaseIterable, Identifiable {
    case notch
    case top
    case bottom
    case off

    var id: String { rawValue }

    var title: String {
        switch self {
        case .notch: return "В чёлке"
        case .top: return "Сверху"
        case .bottom: return "Снизу"
        case .off: return "Выкл."
        }
    }
}

enum HUDAnimationStyle: String, Codable, CaseIterable, Identifiable {
    case flow
    case aurora
    case spectrum
    case pulse
    case dots

    var id: String { rawValue }

    var title: String {
        switch self {
        case .flow: return "Поток"
        case .aurora: return "Аврора"
        case .spectrum: return "Спектр"
        case .pulse: return "Пульс"
        case .dots: return "Волна"
        }
    }

    var subtitle: String {
        switch self {
        case .flow: return "Шёлковая волна (как Siri)"
        case .aurora: return "Сияние по краю (Apple AI)"
        case .spectrum: return "Тонкий эквалайзер iOS"
        case .pulse: return "Светящийся пульс"
        case .dots: return "Скользящий световой луч"
        }
    }
}

struct StoredSettings: Codable, Equatable {
    var hotkey: HotkeySpec = .rightOption
    var triggerMode: TriggerMode = .hold
    var activeModelID: String = "en-ru-uk"
    var languageCode: String = "ru" // "" = all languages of the active model
    var autoCheckUpdates: Bool = true
    var preferredMicUID: String = "" // "" = system default
    var avoidBluetoothMic: Bool = true
    var muteOtherAudio: Bool = false
    var playSounds: Bool = true
    var restoreClipboard: Bool = true
    var copyOnly: Bool = false
    var showHUD: Bool = true
    var hudPosition: HUDPosition = .notch
    var hudAnimation: HUDAnimationStyle = .flow
    var showHistoryInMenuBar: Bool = false
    var appendTrailingSpace: Bool = true
    var beamWidth: Int = 4
    var replacements: [ReplacementRule] = [
        ReplacementRule(from: "гитеа", to: "Gitea"),
        ReplacementRule(from: "юнифай", to: "UniFi"),
        ReplacementRule(from: "антигравити", to: "Antigravity"),
        ReplacementRule(from: "гитхаб", to: "GitHub")
    ]

    enum CodingKeys: String, CodingKey {
        case hotkey, triggerMode, activeModelID, languageCode, language, autoCheckUpdates
        case preferredMicUID, avoidBluetoothMic, muteOtherAudio, playSounds
        case restoreClipboard, copyOnly, showHUD, hudPosition, hudAnimation, showHistoryInMenuBar, appendTrailingSpace, beamWidth, replacements
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = StoredSettings()
        hotkey = try c.decodeIfPresent(HotkeySpec.self, forKey: .hotkey) ?? d.hotkey
        triggerMode = try c.decodeIfPresent(TriggerMode.self, forKey: .triggerMode) ?? d.triggerMode
        activeModelID = try c.decodeIfPresent(String.self, forKey: .activeModelID) ?? d.activeModelID
        if let code = try c.decodeIfPresent(String.self, forKey: .languageCode) {
            languageCode = code
        } else if let legacyLang = try c.decodeIfPresent(String.self, forKey: .language) {
            languageCode = legacyLang
        } else {
            languageCode = d.languageCode
        }
        autoCheckUpdates = try c.decodeIfPresent(Bool.self, forKey: .autoCheckUpdates) ?? d.autoCheckUpdates
        preferredMicUID = try c.decodeIfPresent(String.self, forKey: .preferredMicUID) ?? d.preferredMicUID
        avoidBluetoothMic = try c.decodeIfPresent(Bool.self, forKey: .avoidBluetoothMic) ?? d.avoidBluetoothMic
        muteOtherAudio = try c.decodeIfPresent(Bool.self, forKey: .muteOtherAudio) ?? d.muteOtherAudio
        playSounds = try c.decodeIfPresent(Bool.self, forKey: .playSounds) ?? d.playSounds
        restoreClipboard = try c.decodeIfPresent(Bool.self, forKey: .restoreClipboard) ?? d.restoreClipboard
        copyOnly = try c.decodeIfPresent(Bool.self, forKey: .copyOnly) ?? d.copyOnly
        showHUD = try c.decodeIfPresent(Bool.self, forKey: .showHUD) ?? d.showHUD
        if let pos = try c.decodeIfPresent(HUDPosition.self, forKey: .hudPosition) {
            hudPosition = pos
        } else {
            hudPosition = showHUD ? d.hudPosition : .off
        }
        hudAnimation = try c.decodeIfPresent(HUDAnimationStyle.self, forKey: .hudAnimation) ?? d.hudAnimation
        showHistoryInMenuBar = try c.decodeIfPresent(Bool.self, forKey: .showHistoryInMenuBar) ?? d.showHistoryInMenuBar
        appendTrailingSpace = try c.decodeIfPresent(Bool.self, forKey: .appendTrailingSpace) ?? d.appendTrailingSpace
        beamWidth = try c.decodeIfPresent(Int.self, forKey: .beamWidth) ?? d.beamWidth
        replacements = try c.decodeIfPresent([ReplacementRule].self, forKey: .replacements) ?? d.replacements
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(hotkey, forKey: .hotkey)
        try c.encode(triggerMode, forKey: .triggerMode)
        try c.encode(activeModelID, forKey: .activeModelID)
        try c.encode(languageCode, forKey: .languageCode)
        try c.encode(autoCheckUpdates, forKey: .autoCheckUpdates)
        try c.encode(preferredMicUID, forKey: .preferredMicUID)
        try c.encode(avoidBluetoothMic, forKey: .avoidBluetoothMic)
        try c.encode(muteOtherAudio, forKey: .muteOtherAudio)
        try c.encode(playSounds, forKey: .playSounds)
        try c.encode(restoreClipboard, forKey: .restoreClipboard)
        try c.encode(copyOnly, forKey: .copyOnly)
        try c.encode(hudPosition != .off, forKey: .showHUD)
        try c.encode(hudPosition, forKey: .hudPosition)
        try c.encode(hudAnimation, forKey: .hudAnimation)
        try c.encode(showHistoryInMenuBar, forKey: .showHistoryInMenuBar)
        try c.encode(appendTrailingSpace, forKey: .appendTrailingSpace)
        try c.encode(beamWidth, forKey: .beamWidth)
        try c.encode(replacements, forKey: .replacements)
    }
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
        let fm = FileManager.default
        let base = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
        self.appSupportDir = base.appendingPathComponent("Govorun", isDirectory: true)
        self.settingsURL = appSupportDir.appendingPathComponent("settings.json")
        self.historyURL = appSupportDir.appendingPathComponent("history.json")

        try? fm.createDirectory(at: appSupportDir, withIntermediateDirectories: true)
        try? fm.setAttributes([.posixPermissions: 0o700], ofItemAtPath: appSupportDir.path)

        // One-time migration from earlier TinyDictate directory if present
        let legacyDir = base.appendingPathComponent("TinyDictate", isDirectory: true)
        if !fm.fileExists(atPath: settingsURL.path),
           fm.fileExists(atPath: legacyDir.appendingPathComponent("settings.json").path) {
            try? fm.copyItem(at: legacyDir.appendingPathComponent("settings.json"), to: settingsURL)
        }
        if !fm.fileExists(atPath: historyURL.path),
           fm.fileExists(atPath: legacyDir.appendingPathComponent("history.json").path) {
            try? fm.copyItem(at: legacyDir.appendingPathComponent("history.json"), to: historyURL)
        }
        try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: settingsURL.path)
        try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: historyURL.path)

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
            try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: settingsURL.path)
        }
    }

    private func saveHistory() {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted]
        if let data = try? encoder.encode(history) {
            try? data.write(to: historyURL, options: .atomic)
            try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: historyURL.path)
        }
    }
}
