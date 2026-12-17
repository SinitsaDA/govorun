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
        case "be": return "Беларуская (Белорусский)"
        case "bg": return "Български (Болгарский)"
        case "sr": return "Српски (Сербский, кириллица)"
        case "sr_latn": return "Srpski (Сербский, латиница)"
        case "hr": return "Hrvatski (Хорватский)"
        case "bs": return "Bosanski (Боснийский)"
        case "sl": return "Slovenščina (Словенский)"
        case "mk": return "Македонски (Македонский)"
        case "es": return "Español"
        case "it": return "Italiano"
        case "pt": return "Português"
        case "fr": return "Français"
        case "de": return "Deutsch"
        case "nl": return "Nederlands (Нидерландский)"
        case "sv": return "Svenska (Шведский)"
        case "no-bokmål": return "Norsk Bokmål (Норвежский)"
        case "no-nynorsk": return "Norsk Nynorsk (Новонорвежский)"
        case "da": return "Dansk (Датский)"
        case "is": return "Íslenska (Исландский)"
        case "af": return "Afrikaans (Африкаанс)"
        case "pl": return "Polski"
        case "cs": return "Čeština"
        case "sk": return "Slovenčina"
        case "hu": return "Magyar (Венгерский)"
        case "fi": return "Suomi (Финский)"
        case "et": return "Eesti (Эстонский)"
        case "lt": return "Lietuvių (Литовский)"
        case "lv": return "Latviešu (Латышский)"
        case "ro": return "Română (Румынский)"
        case "sq": return "Shqip (Албанский)"
        case "el": return "Ελληνικά (Греческий)"
        case "tr": return "Türkçe"
        case "az": return "Azərbaycanca"
        case "ka": return "ქართული (Грузинский)"
        case "hy": return "Հայերեն (Армянский)"
        case "kk": return "Қазақша (Казахский)"
        case "ky": return "Кыргызча (Киргизский)"
        case "tg": return "Тоҷикӣ (Таджикский)"
        case "tk": return "Türkmençe (Туркменский)"
        case "tt": return "Татарча (Татарский)"
        case "ba": return "Башҡортса (Башкирский)"
        case "mn": return "Монгол (Монгольский)"
        case "uz", "uz_latin", "uz-latn": return "Oʻzbekcha (Узбекский, латиница)"
        case "uz-latin-russian": return "Узбекский (смешанный)"
        case "uz_cyrillic", "uz-cyrl": return "Ўзбекча (Узбекский, кириллица)"
        case "zh", "zh-hans": return "Китайский упрощённый (简体中文)"
        case "zh-hant": return "Китайский традиционный (繁體中文)"
        case "yue": return "Кантонский (粵語)"
        case "ja": return "Японский (日本語: кандзи + кана)"
        case "ja-hira": return "Японский (хирагана)"
        case "ja-kana": return "Японский (катакана)"
        case "ko": return "Корейский (한국어)"
        case "vi": return "Tiếng Việt (Вьетнамский)"
        case "th": return "Тайский (ไทย)"
        case "lo": return "Лаосский (ລາວ)"
        case "km": return "Кхмерский (ខ្មែរ)"
        case "my": return "Бирманский (မြန်မာ)"
        case "id": return "Bahasa Indonesia (Индонезийский)"
        case "ms": return "Bahasa Melayu (Малайский)"
        case "he": return "עברית (Иврит)"
        case "ar": return "Арабский (Стандартный)"
        case "ar-eg": return "Арабский (Египет)"
        case "ar-levantine": return "Арабский (Левант)"
        case "ar-gulf": return "Арабский (Залив)"
        case "ar-iq": return "Арабский (Ирак)"
        case "ar-ma": return "Арабский (Марокко)"
        case "ar-dz": return "Арабский (Алжир)"
        case "ar-tn": return "Арабский (Тунис)"
        case "ar-ly": return "Арабский (Ливия)"
        case "ar-sd": return "Арабский (Судан)"
        case "ar-ye": return "Арабский (Йемен)"
        case "ar-mr": return "Арабский (Мавритания)"
        case "fa": return "Персидский (فارسی)"
        case "ku-kurmanji": return "Курдский (Курманджи)"
        case "ku-sorani": return "Курдский (Сорани)"
        case "am": return "Амхарский (አማርኛ)"
        case "hi", "hi-deva": return "Хинди (\(code))"
        case "mr", "mr-deva": return "Маратхи (\(code))"
        case "ur": return "Урду"
        case "bn": return "Бенгальский (বাংলা)"
        case "gu": return "Гуджарати (ગુજરાતી)"
        case "pa": return "Пенджаби (ਪੰਜਾਬੀ)"
        case "si": return "Сингальский (සිංහල)"
        case "or": return "Ория (ଓଡ଼ିଆ)"
        case "as": return "Ассамский (অসমীয়া)"
        case "ta": return "Тамильский (தமிழ்)"
        case "te": return "Телугу (తెలుగు)"
        case "kn": return "Каннада (ಕನ್ನಡ)"
        case "ml": return "Малаялам (മലയാളം)"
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
    case dotScope
    case flow
    case aurora
    case spectrum
    case pulse
    case dots

    var id: String { rawValue }

    var title: String {
        switch self {
        case .dotScope: return "Осциллограф (Dictator)"
        case .flow: return "Поток"
        case .aurora: return "Аврора"
        case .spectrum: return "Спектр"
        case .pulse: return "Пульс"
        case .dots: return "Волна"
        }
    }

    var subtitle: String {
        switch self {
        case .dotScope: return "Точки 43×9 с послесвечением"
        case .flow: return "Шёлковая волна (как Siri)"
        case .aurora: return "Сияние по краю (Apple AI)"
        case .spectrum: return "Тонкий эквалайзер iOS"
        case .pulse: return "Светящийся пульс"
        case .dots: return "Скользящий световой луч"
        }
    }
}

struct VoiceSnippet: Codable, Identifiable, Equatable {
    var id: UUID = UUID()
    var trigger: String
    var expansion: String
    var caseInsensitive: Bool = true
    var enabled: Bool = true

    enum CodingKeys: String, CodingKey {
        case id, trigger, expansion, caseInsensitive, case_insensitive, enabled
    }

    init(id: UUID = UUID(), trigger: String, expansion: String, caseInsensitive: Bool = true, enabled: Bool = true) {
        self.id = id
        self.trigger = trigger
        self.expansion = expansion
        self.caseInsensitive = caseInsensitive
        self.enabled = enabled
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = (try? c.decodeIfPresent(UUID.self, forKey: .id)) ?? UUID()
        trigger = try c.decodeIfPresent(String.self, forKey: .trigger) ?? ""
        expansion = try c.decodeIfPresent(String.self, forKey: .expansion) ?? ""
        if let ci = try c.decodeIfPresent(Bool.self, forKey: .caseInsensitive) {
            caseInsensitive = ci
        } else if let ci = try c.decodeIfPresent(Bool.self, forKey: .case_insensitive) {
            caseInsensitive = ci
        } else {
            caseInsensitive = true
        }
        enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(trigger, forKey: .trigger)
        try c.encode(expansion, forKey: .expansion)
        try c.encode(caseInsensitive, forKey: .case_insensitive)
        try c.encode(enabled, forKey: .enabled)
    }
}

struct PortableReplacementRule: Codable {
    var from: String
    var to: String
    var caseInsensitive: Bool
    var enabled: Bool

    enum CodingKeys: String, CodingKey {
        case from, to, caseInsensitive, case_insensitive, enabled
    }

    init(from: String, to: String, caseInsensitive: Bool = true, enabled: Bool = true) {
        self.from = from
        self.to = to
        self.caseInsensitive = caseInsensitive
        self.enabled = enabled
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        from = try c.decodeIfPresent(String.self, forKey: .from) ?? ""
        to = try c.decodeIfPresent(String.self, forKey: .to) ?? ""
        if let ci = try c.decodeIfPresent(Bool.self, forKey: .caseInsensitive) {
            caseInsensitive = ci
        } else if let ci = try c.decodeIfPresent(Bool.self, forKey: .case_insensitive) {
            caseInsensitive = ci
        } else {
            caseInsensitive = true
        }
        enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(from, forKey: .from)
        try c.encode(to, forKey: .to)
        try c.encode(caseInsensitive, forKey: .case_insensitive)
        try c.encode(enabled, forKey: .enabled)
    }
}

struct DictionaryBundle: Codable {
    var version: Int = 1
    var replacements: [PortableReplacementRule] = []
    var snippets: [VoiceSnippet] = []
}

enum DictationProfile: String, Codable, CaseIterable, Identifiable {
    case auto
    case messenger
    case business
    case code
    case verbatim

    var id: String { rawValue }

    var title: String {
        switch self {
        case .auto: return "Авто (по активному окну)"
        case .messenger: return "Мессенджер (живой стиль, без точки)"
        case .business: return "Письма и документы (деловой стиль)"
        case .code: return "Код и заметки (минимум правок)"
        case .verbatim: return "Дословно (как сказано)"
        }
    }

    var shortTitle: String {
        switch self {
        case .auto: return "Авто"
        case .messenger: return "Мессенджер"
        case .business: return "Письма"
        case .code: return "Код"
        case .verbatim: return "Дословно"
        }
    }

    func resolve(forBundleID bundleID: String?) -> DictationProfile {
        if self != .auto { return self }
        let b = (bundleID ?? "").lowercased()
        if b.isEmpty { return .business }
        if b.contains("telegram") || b.contains("whatsapp") || b.contains("slack")
            || b.contains("discord") || b.contains("mobilesms") || b.contains("signal")
            || b.contains("viber") || b.contains("skype") || b.contains("teams")
            || b.contains("vk") || b.contains("mattermost") {
            return .messenger
        }
        if b.contains("xcode") || b.contains("vscode") || b.contains("cursor")
            || b.contains("jetbrains") || b.contains("intellij") || b.contains("pycharm")
            || b.contains("terminal") || b.contains("iterm") || b.contains("warp")
            || b.contains("zed") || b.contains("sublime") || b.contains("windsurf")
            || b.contains("antigravity") {
            return .code
        }
        return .business
    }
}

struct ProsodyConfig: Codable, Equatable {
    var enabled: Bool = true
    var questions: Bool = true
    var exclamations: Bool = true
    var emphasisCaps: Bool = true

    enum CodingKeys: String, CodingKey {
        case enabled, questions, exclamations, emphasisCaps
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = ProsodyConfig()
        enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? d.enabled
        questions = try c.decodeIfPresent(Bool.self, forKey: .questions) ?? d.questions
        exclamations = try c.decodeIfPresent(Bool.self, forKey: .exclamations) ?? d.exclamations
        emphasisCaps = try c.decodeIfPresent(Bool.self, forKey: .emphasisCaps) ?? d.emphasisCaps
    }
}

struct LocalAIConfig: Codable, Equatable {
    var enabled: Bool = false
    var endpointURL: String = "http://127.0.0.1:11434/v1/chat/completions"
    var model: String = "qwen2.5:3b"
    var timeoutSec: Int = 12
    var systemPrompt: String = "Ты корректор диктовки. Исправь оговорки, пунктуацию и структуру текста, сохранив исходный смысл и язык. Верни только готовый текст без пояснений."

    enum CodingKeys: String, CodingKey {
        case enabled, endpointURL, model, timeoutSec, systemPrompt
    }

    init() {}

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let d = LocalAIConfig()
        enabled = try c.decodeIfPresent(Bool.self, forKey: .enabled) ?? d.enabled
        endpointURL = try c.decodeIfPresent(String.self, forKey: .endpointURL) ?? d.endpointURL
        model = try c.decodeIfPresent(String.self, forKey: .model) ?? d.model
        timeoutSec = try c.decodeIfPresent(Int.self, forKey: .timeoutSec) ?? d.timeoutSec
        systemPrompt = try c.decodeIfPresent(String.self, forKey: .systemPrompt) ?? d.systemPrompt
    }
}

let kHistoryRetentionForever = 36500

struct StoredSettings: Codable, Equatable {
    var hotkey: HotkeySpec = .rightOption
    var triggerMode: TriggerMode = .hold
    var activeModelID: String = "en-ru-uk"
    var languageCode: String = "ru" // "" = all languages of the active model
    var autoCheckUpdates: Bool = true
    var offlineMode: Bool = false
    var preferredMicUID: String = "" // "" = system default
    var avoidBluetoothMic: Bool = true
    var muteOtherAudio: Bool = false
    var playSounds: Bool = true
    var restoreClipboard: Bool = true
    var copyOnly: Bool = false
    var showHUD: Bool = true
    var hudPosition: HUDPosition = .notch
    var hudAnimation: HUDAnimationStyle = .dotScope
    var streamingLivePreview: Bool = true
    var liveTypeIntoField: Bool = true
    var floatingButtonEnabled: Bool = false
    var floatingButtonX: Double? = nil
    var floatingButtonY: Double? = nil
    var showHistoryInMenuBar: Bool = false
    var appendTrailingSpace: Bool = true
    var stripTrailingPeriod: Bool = false
    var voiceCommandsEnabled: Bool = true
    var removeFillerWords: Bool = false
    var formatNumbersAndDates: Bool = true
    var smartSelfCorrection: Bool = true
    var activeProfile: DictationProfile = .auto
    var prosody: ProsodyConfig = ProsodyConfig()
    var localAI: LocalAIConfig = LocalAIConfig()
    var historyRetentionDays: Int = kHistoryRetentionForever
    var beamWidth: Int = 4
    var replacements: [ReplacementRule] = [
        ReplacementRule(from: "гитеа", to: "Gitea"),
        ReplacementRule(from: "юнифай", to: "UniFi"),
        ReplacementRule(from: "антигравити", to: "Antigravity"),
        ReplacementRule(from: "гитхаб", to: "GitHub")
    ]
    var voiceSnippets: [VoiceSnippet] = []

    enum CodingKeys: String, CodingKey {
        case hotkey, triggerMode, activeModelID, languageCode, language, autoCheckUpdates, offlineMode
        case preferredMicUID, avoidBluetoothMic, muteOtherAudio, playSounds
        case restoreClipboard, copyOnly, showHUD, hudPosition, hudAnimation, streamingLivePreview, liveTypeIntoField
        case floatingButtonEnabled, floatingButtonX, floatingButtonY, showHistoryInMenuBar
        case appendTrailingSpace, stripTrailingPeriod, voiceCommandsEnabled, removeFillerWords
        case formatNumbersAndDates, smartSelfCorrection, activeProfile, prosody, localAI, historyRetentionDays
        case beamWidth, replacements, voiceSnippets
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
        offlineMode = try c.decodeIfPresent(Bool.self, forKey: .offlineMode) ?? d.offlineMode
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
        streamingLivePreview = try c.decodeIfPresent(Bool.self, forKey: .streamingLivePreview) ?? d.streamingLivePreview
        liveTypeIntoField = try c.decodeIfPresent(Bool.self, forKey: .liveTypeIntoField) ?? d.liveTypeIntoField
        floatingButtonEnabled = try c.decodeIfPresent(Bool.self, forKey: .floatingButtonEnabled) ?? d.floatingButtonEnabled
        floatingButtonX = try c.decodeIfPresent(Double.self, forKey: .floatingButtonX)
        floatingButtonY = try c.decodeIfPresent(Double.self, forKey: .floatingButtonY)
        showHistoryInMenuBar = try c.decodeIfPresent(Bool.self, forKey: .showHistoryInMenuBar) ?? d.showHistoryInMenuBar
        appendTrailingSpace = try c.decodeIfPresent(Bool.self, forKey: .appendTrailingSpace) ?? d.appendTrailingSpace
        stripTrailingPeriod = try c.decodeIfPresent(Bool.self, forKey: .stripTrailingPeriod) ?? d.stripTrailingPeriod
        voiceCommandsEnabled = try c.decodeIfPresent(Bool.self, forKey: .voiceCommandsEnabled) ?? d.voiceCommandsEnabled
        removeFillerWords = try c.decodeIfPresent(Bool.self, forKey: .removeFillerWords) ?? d.removeFillerWords
        formatNumbersAndDates = try c.decodeIfPresent(Bool.self, forKey: .formatNumbersAndDates) ?? d.formatNumbersAndDates
        smartSelfCorrection = try c.decodeIfPresent(Bool.self, forKey: .smartSelfCorrection) ?? d.smartSelfCorrection
        activeProfile = try c.decodeIfPresent(DictationProfile.self, forKey: .activeProfile) ?? d.activeProfile
        prosody = try c.decodeIfPresent(ProsodyConfig.self, forKey: .prosody) ?? d.prosody
        localAI = try c.decodeIfPresent(LocalAIConfig.self, forKey: .localAI) ?? d.localAI
        historyRetentionDays = try c.decodeIfPresent(Int.self, forKey: .historyRetentionDays) ?? d.historyRetentionDays
        beamWidth = try c.decodeIfPresent(Int.self, forKey: .beamWidth) ?? d.beamWidth
        replacements = try c.decodeIfPresent([ReplacementRule].self, forKey: .replacements) ?? d.replacements
        voiceSnippets = try c.decodeIfPresent([VoiceSnippet].self, forKey: .voiceSnippets) ?? d.voiceSnippets
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(hotkey, forKey: .hotkey)
        try c.encode(triggerMode, forKey: .triggerMode)
        try c.encode(activeModelID, forKey: .activeModelID)
        try c.encode(languageCode, forKey: .languageCode)
        try c.encode(autoCheckUpdates, forKey: .autoCheckUpdates)
        try c.encode(offlineMode, forKey: .offlineMode)
        try c.encode(preferredMicUID, forKey: .preferredMicUID)
        try c.encode(avoidBluetoothMic, forKey: .avoidBluetoothMic)
        try c.encode(muteOtherAudio, forKey: .muteOtherAudio)
        try c.encode(playSounds, forKey: .playSounds)
        try c.encode(restoreClipboard, forKey: .restoreClipboard)
        try c.encode(copyOnly, forKey: .copyOnly)
        try c.encode(hudPosition != .off, forKey: .showHUD)
        try c.encode(hudPosition, forKey: .hudPosition)
        try c.encode(hudAnimation, forKey: .hudAnimation)
        try c.encode(streamingLivePreview, forKey: .streamingLivePreview)
        try c.encode(liveTypeIntoField, forKey: .liveTypeIntoField)
        try c.encode(floatingButtonEnabled, forKey: .floatingButtonEnabled)
        try c.encodeIfPresent(floatingButtonX, forKey: .floatingButtonX)
        try c.encodeIfPresent(floatingButtonY, forKey: .floatingButtonY)
        try c.encode(showHistoryInMenuBar, forKey: .showHistoryInMenuBar)
        try c.encode(appendTrailingSpace, forKey: .appendTrailingSpace)
        try c.encode(stripTrailingPeriod, forKey: .stripTrailingPeriod)
        try c.encode(voiceCommandsEnabled, forKey: .voiceCommandsEnabled)
        try c.encode(removeFillerWords, forKey: .removeFillerWords)
        try c.encode(formatNumbersAndDates, forKey: .formatNumbersAndDates)
        try c.encode(smartSelfCorrection, forKey: .smartSelfCorrection)
        try c.encode(activeProfile, forKey: .activeProfile)
        try c.encode(prosody, forKey: .prosody)
        try c.encode(localAI, forKey: .localAI)
        try c.encode(historyRetentionDays, forKey: .historyRetentionDays)
        try c.encode(beamWidth, forKey: .beamWidth)
        try c.encode(replacements, forKey: .replacements)
        try c.encode(voiceSnippets, forKey: .voiceSnippets)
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
        pruneExpiredHistory()
    }

    func addRecord(_ record: DictationRecord) {
        if settings.historyRetentionDays == 0 {
            return
        }
        history.insert(record, at: 0)
        pruneExpiredHistory()
        if history.count > maxHistoryCount {
            history = Array(history.prefix(maxHistoryCount))
        }
    }

    func deleteRecord(id: UUID) {
        history.removeAll { $0.id == id }
    }

    func updateRecordText(id: UUID, newText: String) {
        guard let idx = history.firstIndex(where: { $0.id == id }) else { return }
        history[idx].text = newText
    }

    func restoreHistory(_ records: [DictationRecord]) {
        history = records
        pruneExpiredHistory()
    }

    func pruneExpiredHistory() {
        let days = settings.historyRetentionDays
        if days == 0 {
            if !history.isEmpty { history.removeAll() }
            return
        }
        if days < kHistoryRetentionForever {
            let cutoff = Date().addingTimeInterval(-Double(days) * 86_400.0)
            let filtered = history.filter { $0.createdAt >= cutoff }
            if filtered.count != history.count {
                history = filtered
            }
        }
    }

    func exportDictionaryJSON() -> String? {
        let bundle = DictionaryBundle(
            version: 1,
            replacements: settings.replacements.map {
                PortableReplacementRule(
                    from: $0.from,
                    to: $0.to,
                    caseInsensitive: $0.caseInsensitive,
                    enabled: $0.enabled
                )
            },
            snippets: settings.voiceSnippets
        )
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted]
        guard let data = try? encoder.encode(bundle) else { return nil }
        return String(data: data, encoding: .utf8)
    }

    func mergeDictionaryJSON(_ raw: String) -> Result<(Int, Int), Error> {
        guard let data = raw.trimmingCharacters(in: .whitespacesAndNewlines).data(using: .utf8) else {
            return .failure(NSError(domain: "Govorun", code: 1, userInfo: [NSLocalizedDescriptionKey: "Пустой текст JSON"]))
        }
        do {
            let bundle = try JSONDecoder().decode(DictionaryBundle.self, from: data)
            var addedRules = 0
            for rule in bundle.replacements {
                let key = rule.from.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                guard !key.isEmpty, !rule.to.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { continue }
                if !settings.replacements.contains(where: { $0.from.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() == key }) {
                    settings.replacements.append(
                        ReplacementRule(from: rule.from, to: rule.to, caseInsensitive: rule.caseInsensitive, enabled: rule.enabled)
                    )
                    addedRules += 1
                }
            }
            var addedSnippets = 0
            for sn in bundle.snippets {
                let key = sn.trigger.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                guard !key.isEmpty, !sn.expansion.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { continue }
                if !settings.voiceSnippets.contains(where: { $0.trigger.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() == key }) {
                    settings.voiceSnippets.append(sn)
                    addedSnippets += 1
                }
            }
            return .success((addedRules, addedSnippets))
        } catch {
            return .failure(error)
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
