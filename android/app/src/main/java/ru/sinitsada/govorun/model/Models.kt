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
    FLOW("Поток", "Шёлковая волна (как Siri)"),
    AURORA("Аврора", "Сияние по краю"),
    SPECTRUM("Спектр", "Плавный эквалайзер"),
    PULSE("Пульс", "Светящийся пульс"),
    WAVE("Волна", "Скользящий световой луч")
}

@Serializable
data class ReplacementRule(
    val id: String = UUID.randomUUID().toString(),
    val from: String,
    val to: String,
    val caseInsensitive: Boolean = true,
    val enabled: Boolean = true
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
data class AppSettings(
    val activeModelId: String = "en-ru-uk",
    val languageCode: String = "ru",
    val triggerMode: TriggerMode = TriggerMode.TOGGLE,
    val animationStyle: AnimationStyle = AnimationStyle.FLOW,
    val keyboardStyle: KeyboardStyle = KeyboardStyle.AUTO,
    val keyboardThemeMode: KeyboardThemeMode = KeyboardThemeMode.SYSTEM,
    val appendTrailingSpace: Boolean = true,
    val hapticFeedback: Boolean = true,
    val autoCheckUpdates: Boolean = true,
    val beamWidth: Int = 4,
    val showNumberRow: Boolean = true,
    val floatingOnlyWithKeyboard: Boolean = true,
    val tapTextToInsert: Boolean = true,
    val imeAutoStart: Boolean = false,
    val imeAutoReturn: Boolean = false,
    val floatingYFraction: Float = 0.56f,
    val replacements: List<ReplacementRule> = defaultReplacements()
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
            "es" -> "Español"
            "it" -> "Italiano"
            "pt" -> "Português"
            "fr" -> "Français"
            "de" -> "Deutsch"
            "pl" -> "Polski"
            "cs" -> "Čeština"
            "sk" -> "Slovenčina"
            "tr" -> "Türkçe"
            "az" -> "Azərbaycanca"
            "zh" -> "Китайский (中文)"
            "ar" -> "Арабский (العربية)"
            "fa" -> "Персидский (فارسی)"
            "uz", "uz_latin", "uz_cyrillic" -> "Узбекский ($code)"
            "id" -> "Индонезийский"
            "ms" -> "Малайский"
            "hi" -> "Хинди"
            "mr" -> "Маратхи"
            "ur" -> "Урду"
            "km" -> "Кхмерский"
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
            "en-ru-uk" -> "Русский, English, Українська"
            "en-es-it-pt" -> "English, Español, Italiano, Português"
            "fr-de" -> "Français, Deutsch"
            "pl-cs-sk" -> "Polski, Čeština, Slovenčina"
            "tr-az" -> "Türkçe, Azərbaycanca"
            "zh" -> "Китайский (中文)"
            "ar" -> "Арабский (العربية)"
            "en-fa" -> "English, Персидский (فارسی)"
            "en-km" -> "English, Кхмерский"
            "hi-mr-ur" -> "Хинди, Маратхи, Урду"
            "id-ms" -> "Индонезийский, Малайский"
            "uz" -> "Узбекский (латиница и кириллица)"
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
    val lastCheckedAtMs: Long? = null
)
