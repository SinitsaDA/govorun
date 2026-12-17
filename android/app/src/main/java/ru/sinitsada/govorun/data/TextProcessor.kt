package ru.sinitsada.govorun.data

import ru.sinitsada.govorun.model.AppSettings
import ru.sinitsada.govorun.model.ReplacementRule
import ru.sinitsada.govorun.model.VoiceSnippet

object TextProcessor {
    private val safeFillers = listOf(
        "эээ", "ээ", "ммм", "мм", "ааа", "эм", "эмм", "хм", "хмм", "uh", "um", "umm", "erm"
    )
    private val commaFillers = listOf("ну", "типа", "короче", "как бы")
    private val voiceCommands = listOf(
        "новый абзац" to "\n\n",
        "новая строка" to "\n",
        "следующий пункт" to "\n• ",
        "новый пункт" to "\n• "
    )

    private fun replaceWholeWord(
        text: String,
        pattern: String,
        replacement: String,
        caseInsensitive: Boolean
    ): String {
        val trimmed = pattern.trim()
        if (trimmed.isEmpty()) return text
        val escaped = Regex.escape(trimmed)
        val options = if (caseInsensitive) setOf(RegexOption.IGNORE_CASE) else emptySet()
        val regex = runCatching {
            Regex("(?<![\\p{L}\\p{N}])$escaped(?![\\p{L}\\p{N}])", options)
        }.getOrNull() ?: return text
        val escapedRepl = Regex.escapeReplacement(replacement)
        return regex.replace(text, escapedRepl)
    }

    fun applyReplacements(rawText: String, replacements: List<ReplacementRule>): String {
        var result = rawText
        for (rule in replacements) {
            if (!rule.enabled || rule.from.isBlank()) continue
            result = replaceWholeWord(result, rule.from, rule.to, rule.caseInsensitive)
        }
        return result
    }

    fun applySnippets(rawText: String, snippets: List<VoiceSnippet>): String {
        var result = rawText
        for (sn in snippets) {
            if (!sn.enabled || sn.trigger.isBlank()) continue
            result = replaceWholeWord(result, sn.trigger, sn.expansion, sn.caseInsensitive)
        }
        return result
    }

    fun removeFillers(text: String): String {
        var out = text
        for (filler in safeFillers) {
            val escaped = Regex.escape(filler)
            val re = Regex("(^|[^\\p{L}\\p{N}])$escaped(?:[,\\s]+|$)", RegexOption.IGNORE_CASE)
            out = re.replace(out, "$1")
        }
        for (phrase in commaFillers) {
            val escaped = Regex.escape(phrase)
            val re = Regex("(^|[.!?]\\s+|,\\s*)$escaped,\\s*", RegexOption.IGNORE_CASE)
            out = re.replace(out, "$1")
        }
        return normalizeSpacing(out)
    }

    fun applyVoiceCommands(text: String): String {
        var out = text
        for ((cmd, repl) in voiceCommands) {
            val escaped = Regex.escape(cmd)
            val re = Regex(
                "[ \\t,]*(?<![\\p{L}\\p{N}])$escaped(?![\\p{L}\\p{N}])[.,!? \\t]*",
                RegexOption.IGNORE_CASE
            )
            out = re.replace(out, Regex.escapeReplacement(repl))
        }
        while (out.contains("\n\n\n")) {
            out = out.replace("\n\n\n", "\n\n")
        }
        return capitalizeAfterBreaks(out)
    }

    private fun capitalizeAfterBreaks(text: String): String {
        val sb = StringBuilder(text.length)
        var capNext = true
        for (ch in text) {
            when {
                ch == '\n' -> {
                    sb.append(ch)
                    capNext = true
                }
                capNext && (ch == ' ' || ch == '•') -> sb.append(ch)
                capNext && ch.isLetter() -> {
                    sb.append(ch.uppercaseChar())
                    capNext = false
                }
                else -> {
                    sb.append(ch)
                    if (!ch.isWhitespace()) capNext = false
                }
            }
        }
        return sb.toString()
    }

    private fun normalizeSpacing(text: String): String {
        val sb = StringBuilder(text.length)
        var prevSpace = false
        for (ch in text) {
            if (ch == ' ' || ch == '\t') {
                if (!prevSpace) {
                    sb.append(' ')
                    prevSpace = true
                }
            } else {
                if (ch in setOf(',', '.', '!', '?', ':', ';') && sb.isNotEmpty() && sb[sb.length - 1] == ' ') {
                    sb.deleteCharAt(sb.length - 1)
                }
                sb.append(ch)
                prevSpace = (ch == '\n')
            }
        }
        val trimmed = sb.toString().trim()
        if (trimmed.isEmpty()) return ""
        val first = trimmed[0]
        return if (first.isLowerCase()) first.uppercaseChar() + trimmed.substring(1) else trimmed
    }

    fun stripSingleTrailingPeriod(text: String): String {
        val trimmed = text.trimEnd()
        return if (trimmed.endsWith(".") && !trimmed.endsWith("..")) {
            trimmed.dropLast(1)
        } else {
            trimmed
        }
    }

    /** Full smart post-processing pipeline (shared behavior with Windows & macOS). */
    fun process(rawText: String, settings: AppSettings): String {
        var result = rawText.trim()
        if (result.isEmpty()) return ""
        if (settings.removeFillerWords) {
            result = removeFillers(result)
        }
        if (settings.voiceCommandsEnabled) {
            result = applyVoiceCommands(result)
        }
        result = applySnippets(result, settings.voiceSnippets)
        result = applyReplacements(result, settings.replacements)
        if (settings.stripTrailingPeriod) {
            result = stripSingleTrailingPeriod(result)
        }
        val trimmed = result.trim()
        if (trimmed.isEmpty()) return ""
        return if (settings.appendTrailingSpace && !trimmed.endsWith("\n")) "$trimmed " else trimmed
    }

    /** Backward-compatible helper using word-boundary replacements. */
    fun apply(
        rawText: String,
        replacements: List<ReplacementRule>,
        appendTrailingSpace: Boolean
    ): String {
        val trimmed = rawText.trim()
        if (trimmed.isEmpty()) return ""
        val replaced = applyReplacements(trimmed, replacements)
        return if (appendTrailingSpace) "$replaced " else replaced
    }
}
