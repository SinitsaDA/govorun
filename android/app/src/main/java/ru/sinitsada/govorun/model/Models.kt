package ru.sinitsada.govorun.model

import kotlinx.serialization.Serializable
import java.util.UUID

@Serializable
enum class TriggerMode(val title: String, val subtitle: String) {
    TOGGLE(
        title = "Нажатие (вкл/выкл)",
        subtitle = "Нажмите микрофон, говорите, нажмите ещё раз — текст вставится."
    ),
    HOLD(
        title = "Удержание",
        subtitle = "Держите кнопку микрофона, пока говорите. Отпустите — текст вставится."
    )
}

@Serializable
enum class AnimationStyle(val title: String, val subtitle: String) {
    DOT_SCOPE("Осциллограф (Dictator)", "Точки 43×9 с послесвечением"),
    FLOW("Поток", "Шёлковая волна (как Siri)"),
    AURORA("Аврора", "Сияние по краю"),
    SPECTRUM("Спектр", "Плавный эквалайзер"),
    PULSE("Пульс", "Светящийся пульс"),
    WAVE("Волна", "Скользящий световой луч")
}

const val HISTORY_RETENTION_FOREVER = 36500

@Serializable
data class ReplacementRule(
    val id: String = UUID.randomUUID().toString(),
    val from: String,
    val to: String,
    val caseInsensitive: Boolean = true,
    val enabled: Boolean = true
)

@Serializable
data class VoiceSnippet(
    val id: String = UUID.randomUUID().toString(),
    val trigger: String,
    val expansion: String,
    val caseInsensitive: Boolean = true,
    val enabled: Boolean = true
)

@Serializable
data class PortableReplacement(
    val from: String = "",
    val to: String = "",
    val case_insensitive: Boolean? = null,
    val caseInsensitive: Boolean? = null,
    val enabled: Boolean = true
)

@Serializable
data class PortableSnippet(
    val trigger: String = "",
    val expansion: String = "",
    val case_insensitive: Boolean? = null,
    val caseInsensitive: Boolean? = null,
    val enabled: Boolean = true
)

@Serializable
data class DictionaryBundle(
    val version: Int = 1,
    val replacements: List<PortableReplacement> = emptyList(),
    val snippets: List<PortableSnippet> = emptyList()
)

@Serializable
data class DictationRecord(
    val id: String = UUID.randomUUID().toString(),
    val createdAtMs: Long = System.currentTimeMillis(),
    val text: String,
    val language: String,
    val audioDurationSec: Double,
    val recognitionTimeMs: Long
)

@Serializable
enum class KeyboardStyle(val title: String) {
    AUTO("Авто (под телефон)"),
    SAMSUNG("Samsung One UI"),
    XIAOMI("Xiaomi HyperOS"),
    OPPO("Oppo / OnePlus"),
    MATERIAL_YOU("Google / Material You")
}

@Serializable
enum class KeyboardThemeMode(val title: String) {
    SYSTEM("Как в системе"),
    LIGHT("Светлая"),
    DARK("Тёмная")
}

@Serializable
enum class SetupMode {
    UNDECIDED,
    KEYBOARD,
    FLOATING
}

@Serializable
enum class DictationProfile(val title: String, val shortTitle: String) {
    AUTO("Авто (по приложению)", "Авто"),
    MESSENGER("Мессенджер (без точки)", "Мессенджер"),
    BUSINESS("Письма и документы", "Письма"),
    CODE("Код и заметки", "Код"),
    VERBATIM("Дословно", "Дословно");

    fun resolveForPackage(pkg: String?): DictationProfile {
        if (this != AUTO) return this
        val p = pkg?.lowercase().orEmpty()
        if (p.isBlank()) return BUSINESS
        if (p.contains("telegram") || p.contains("messenger") || p.contains("whatsapp")
            || p.contains("viber") || p.contains("discord") || p.contains("slack")
            || p.contains("signal") || p.contains("vkontakte") || p.contains("sms")
            || p.contains("messaging") || p.contains("teams") || p.contains("skype")
        ) {
            return MESSENGER
        }
        if (p.contains("termux") || p.contains("code") || p.contains("github")
            || p.contains("obsidian") || p.contains("notion") || p.contains("editor")
        ) {
            return CODE
        }
        return BUSINESS
    }
}

@Serializable
data class LocalAiConfig(
    val enabled: Boolean = false,
    val endpointUrl: String = "http://127.0.0.1:11434/v1/chat/completions",
    val model: String = "qwen2.5:3b",
    val timeoutSec: Int = 12,
    val systemPrompt: String = "Ты корректор диктовки. Исправь оговорки, пунктуацию и структуру текста, сохранив исходный смысл и язык. Верни только готовый текст без пояснений."
)

@Serializable
data class ProsodyConfig(
    val enabled: Boolean = true,
    val questions: Boolean = true,
    val exclamations: Boolean = true,
    val emphasisCaps: Boolean = true
)

@Serializable
data class AppSettings(
    val activeModelId: String = "en-ru-uk",
    val languageCode: String = "ru",
    val triggerMode: TriggerMode = TriggerMode.TOGGLE,
    val animationStyle: AnimationStyle = AnimationStyle.DOT_SCOPE,
    val liveTypeIntoField: Boolean = true,
    val keyboardStyle: KeyboardStyle = KeyboardStyle.AUTO,
    val keyboardThemeMode: KeyboardThemeMode = KeyboardThemeMode.SYSTEM,
    val appendTrailingSpace: Boolean = true,
    val stripTrailingPeriod: Boolean = false,
    val voiceCommandsEnabled: Boolean = true,
    val removeFillerWords: Boolean = false,
    val formatNumbersAndDates: Boolean = true,
    val smartSelfCorrection: Boolean = true,
    val prosody: ProsodyConfig = ProsodyConfig(),
    val activeProfile: DictationProfile = DictationProfile.AUTO,
    val localAi: LocalAiConfig = LocalAiConfig(),
    val offlineMode: Boolean = false,
    val muteMediaWhileRecording: Boolean = true,
    val historyRetentionDays: Int = HISTORY_RETENTION_FOREVER,
    val hapticFeedback: Boolean = true,
    val autoCheckUpdates: Boolean = true,
    val beamWidth: Int = 4,
    val showNumberRow: Boolean = true,
    val floatingOnlyWithKeyboard: Boolean = true,
    val tapTextToInsert: Boolean = true,
    val imeAutoStart: Boolean = false,
    val imeAutoReturn: Boolean = false,
    val floatingXFraction: Float = -1f,
    val floatingYFraction: Float = 0.56f,
    val onboardingCompleted: Boolean = false,
    val preferredSetupMode: SetupMode = SetupMode.UNDECIDED,
    val replacements: List<ReplacementRule> = defaultReplacements(),
    val voiceSnippets: List<VoiceSnippet> = emptyList()
) {
    companion object {
        fun defaultReplacements(): List<ReplacementRule> = listOf(
            ReplacementRule(id = "rep-gitea", from = "гитеа", to = "Gitea"),
            ReplacementRule(id = "rep-unifi", from = "юнифай", to = "UniFi"),
            ReplacementRule(id = "rep-antigravity", from = "антигравити", to = "Antigravity"),
            ReplacementRule(id = "rep-github", from = "гитхаб", to = "GitHub")
        )
    }
}

data class LanguageChoice(
    val code: String,
    val title: String,
    val shortTitle: String
) {
    companion object {
        fun choices(availableLangs: List<String>): List<LanguageChoice> {
            val result = mutableListOf<LanguageChoice>()
            if (availableLangs.size > 1) {
                result += LanguageChoice(
                    code = "",
                    title = "Авто (${availableLangs.joinToString(", ")})",
                    shortTitle = "Авто"
                )
            }
            if (availableLangs.contains("ru") && availableLangs.contains("en") && availableLangs.size > 2) {
                result += LanguageChoice(
                    code = "ru,en",
                    title = "Русский + English (автоопределение)",
                    shortTitle = "RU+EN"
                )
            }
            for (lang in availableLangs) {
                result += LanguageChoice(
                    code = lang,
                    title = displayName(lang),
                    shortTitle = lang.uppercase()
                )
            }
            if (result.isEmpty()) {
                result += LanguageChoice("ru", "Русский", "RU")
            }
            return result
        }

        fun displayName(code: String): String = when (code.lowercase()) {
            "ru" -> "Русский (быстрее всего)"
            "en" -> "English"
            "uk" -> "Українська"
            "be" -> "Беларуская (Белорусский)"
            "bg" -> "Български (Болгарский)"
            "sr" -> "Српски (Сербский, кириллица)"
            "sr_latn" -> "Srpski (Сербский, латиница)"
            "hr" -> "Hrvatski (Хорватский)"
            "bs" -> "Bosanski (Боснийский)"
            "sl" -> "Slovenščina (Словенский)"
            "mk" -> "Македонски (Македонский)"
            "es" -> "Español"
            "it" -> "Italiano"
            "pt" -> "Português"
            "fr" -> "Français"
            "de" -> "Deutsch"
            "nl" -> "Nederlands (Нидерландский)"
            "sv" -> "Svenska (Шведский)"
            "no-bokmål" -> "Norsk Bokmål (Норвежский)"
            "no-nynorsk" -> "Norsk Nynorsk (Новонорвежский)"
            "da" -> "Dansk (Датский)"
            "is" -> "Íslenska (Исландский)"
            "af" -> "Afrikaans (Африкаанс)"
            "pl" -> "Polski"
            "cs" -> "Čeština"
            "sk" -> "Slovenčina"
            "hu" -> "Magyar (Венгерский)"
            "fi" -> "Suomi (Финский)"
            "et" -> "Eesti (Эстонский)"
            "lt" -> "Lietuvių (Литовский)"
            "lv" -> "Latviešu (Латышский)"
            "ro" -> "Română (Румынский)"
            "sq" -> "Shqip (Албанский)"
            "el" -> "Ελληνικά (Греческий)"
            "tr" -> "Türkçe"
            "az" -> "Azərbaycanca"
            "ka" -> "ქართული (Грузинский)"
            "hy" -> "Հայերեն (Армянский)"
            "kk" -> "Қазақша (Казахский)"
            "ky" -> "Кыргызча (Киргизский)"
            "tg" -> "Тоҷикӣ (Таджикский)"
            "tk" -> "Türkmençe (Туркменский)"
            "tt" -> "Татарча (Татарский)"
            "ba" -> "Башҡортса (Башкирский)"
            "mn" -> "Монгол (Монгольский)"
            "uz", "uz_latin", "uz-latn" -> "Oʻzbekcha (Узбекский, латиница)"
            "uz-latin-russian" -> "Узбекский (смешанный)"
            "uz_cyrillic", "uz-cyrl" -> "Ўзбекча (Узбекский, кириллица)"
            "zh", "zh-hans" -> "Китайский упрощённый (简体中文)"
            "zh-hant" -> "Китайский традиционный (繁體中文)"
            "yue" -> "Кантонский (粵語)"
            "ja" -> "Японский (日本語: кандзи + кана)"
            "ja-hira" -> "Японский (хирагана)"
            "ja-kana" -> "Японский (катакана)"
            "ko" -> "Корейский (한국어)"
            "vi" -> "Tiếng Việt (Вьетнамский)"
            "th" -> "Тайский (ไทย)"
            "lo" -> "Лаосский (ລາວ)"
            "km" -> "Кхмерский (ខ្មែរ)"
            "my" -> "Бирманский (မြန်မာ)"
            "id" -> "Bahasa Indonesia (Индонезийский)"
            "ms" -> "Bahasa Melayu (Малайский)"
            "he" -> "עברית (Иврит)"
            "ar" -> "Арабский (Стандартный)"
            "ar-eg" -> "Арабский (Египет)"
            "ar-levantine" -> "Арабский (Левант)"
            "ar-gulf" -> "Арабский (Залив)"
            "ar-iq" -> "Арабский (Ирак)"
            "ar-ma" -> "Арабский (Марокко)"
            "ar-dz" -> "Арабский (Алжир)"
            "ar-tn" -> "Арабский (Тунис)"
            "ar-ly" -> "Арабский (Ливия)"
            "ar-sd" -> "Арабский (Судан)"
            "ar-ye" -> "Арабский (Йемен)"
            "ar-mr" -> "Арабский (Мавритания)"
            "fa" -> "Персидский (فارسی)"
            "ku-kurmanji" -> "Курдский (Курманджи)"
            "ku-sorani" -> "Курдский (Сорани)"
            "am" -> "Амхарский (አማርኛ)"
            "hi", "hi-deva" -> "Хинди ($code)"
            "mr", "mr-deva" -> "Маратхи ($code)"
            "ur" -> "Урду"
            "bn" -> "Бенгальский (বাংলা)"
            "gu" -> "Гуджарати (ગુજરાતી)"
            "pa" -> "Пенджаби (ਪੰਜਾਬੀ)"
            "si" -> "Сингальский (සිංහල)"
            "or" -> "Ория (ଓଡ଼ିଆ)"
            "as" -> "Ассамский (অসমীয়া)"
            "ta" -> "Тамильский (தமிழ்)"
            "te" -> "Телугу (తెలుగు)"
            "kn" -> "Каннада (ಕನ್ನಡ)"
            "ml" -> "Малаялам (മലയാളം)"
            else -> code.uppercase()
        }
    }
}

@Serializable
data class RemoteTinyAsrModel(
    val id: String,
    val fileName: String,
    val unpackedName: String,
    val sizeBytes: Long,
    val sha: String,
    val downloadUrl: String
) {
    val humanSize: String
        get() = String.format("%.1f МБ", sizeBytes.toDouble() / (1024.0 * 1024.0))

    val humanDescription: String
        get() = when (id) {
            "am" -> "Амхарский (አማርኛ)"
            "ar" -> "Арабский (العربية, 12 диалектов)"
            "be" -> "Белорусский (Беларуская)"
            "bg-sr-hr-bs-sl-mk" -> "Български, Српски, Hrvatski, Bosanski, Slovenščina, Македонски"
            "bn" -> "Бенгальский (বাংলা)"
            "el" -> "Греческий (Ελληνικά)"
            "en-es-it-pt" -> "English, Español, Italiano, Português"
            "en-fa" -> "English, Персидский (فارسی)"
            "en-km" -> "English, Кхмерский (ខ្មែរ)"
            "en-ru-uk" -> "Русский, English, Українська"
            "fa" -> "Персидский (فارسی)"
            "fr-de" -> "Français, Deutsch"
            "gu-bn-pa-si-or-as" -> "Гуджарати, Бенгальский, Пенджаби, Сингальский, Ория, Ассамский"
            "he" -> "Иврит (עברית)"
            "hi-mr-ur" -> "Хинди, Маратхи, Урду"
            "hu-fi-et" -> "Magyar, Suomi, Eesti"
            "id-ms" -> "Индонезийский, Малайский"
            "ja" -> "Японский (日本語: кандзи, хирагана, катакана)"
            "ka-hy" -> "Грузинский (ქართული), Армянский (Հայերեն)"
            "kk-ky" -> "Казахский (Қазақша), Киргизский (Кыргызча)"
            "ko" -> "Корейский (한국어)"
            "ku" -> "Курдский (Курманджи, Сорани)"
            "lt-lv" -> "Lietuvių, Latviešu"
            "mn" -> "Монгольский (Монгол)"
            "my" -> "Бирманский (မြန်မာ)"
            "nl-sv-no-da-is-af" -> "Nederlands, Svenska, Norsk, Dansk, Íslenska, Afrikaans"
            "pl-cs-sk" -> "Polski, Čeština, Slovenčina"
            "ro-sq" -> "Română, Shqip"
            "ta-te-kn-ml" -> "Тамильский, Телугу, Каннада, Малаялам"
            "tg" -> "Таджикский (Тоҷикӣ)"
            "th-lo" -> "Тайский (ไทย), Лаосский (ລາວ)"
            "tk" -> "Туркменский (Türkmençe)"
            "tr-az" -> "Türkçe, Azərbaycanca"
            "tt-ba" -> "Татарский (Татарча), Башкирский (Башҡортса)"
            "uz" -> "Узбекский (латиница и кириллица), English"
            "vi" -> "Вьетнамский (Tiếng Việt)"
            "yue" -> "Кантонский (粵語)"
            "zh" -> "Китайский (中文: упрощённый и традиционный)"
            else -> id
        }
}

@Serializable
data class InstalledModelInfo(
    val id: String,
    val unpackedName: String,
    val sha: String? = null,
    val updatedAtMs: Long = System.currentTimeMillis(),
    val isBundled: Boolean = false
)

@Serializable
data class TinyAsrBuildInfo(
    val tinyasrCommit: String = "unknown",
    val tinyasrDate: String = "",
    val bundledModelSha: String? = null,
    val bundledVadSha: String? = null
)

data class RemoteEngineStatus(
    val latestCommit: String,
    val latestDate: String,
    val latestMessage: String,
    val builtCommit: String?
) {
    val hasEngineUpdate: Boolean
        get() {
            val built = builtCommit?.trim().orEmpty()
            if (built.isEmpty() || built == "unknown") return false
            return !latestCommit.startsWith(built) && !built.startsWith(latestCommit)
        }
}

@Serializable
data class LocalModelsManifest(
    val models: Map<String, InstalledModelInfo> = emptyMap(),
    val vadSha: String? = null,
    val vadIsBundled: Boolean = true,
    val lastCheckedAtMs: Long? = null,
    val cachedRemoteModels: List<RemoteTinyAsrModel> = emptyList(),
    val cachedRemoteVad: RemoteTinyAsrModel? = null,
    val cachedAppReleaseTag: String? = null,
    val cachedAppReleaseVersion: String? = null,
    val cachedAppReleaseHtmlUrl: String? = null,
    val cachedAppReleaseApkUrl: String? = null,
    val cachedAppReleaseApkName: String? = null,
    val cachedAppReleaseShaSumsUrl: String? = null
)
