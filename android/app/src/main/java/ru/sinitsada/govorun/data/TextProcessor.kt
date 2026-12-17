package ru.sinitsada.govorun.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import ru.sinitsada.govorun.model.AppSettings
import ru.sinitsada.govorun.model.DictationProfile
import ru.sinitsada.govorun.model.LocalAiConfig
import ru.sinitsada.govorun.model.ReplacementRule
import ru.sinitsada.govorun.model.VoiceSnippet
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL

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

    private val ruOnes = mapOf(
        "ноль" to 0, "нуль" to 0,
        "один" to 1, "одна" to 1, "одно" to 1, "одного" to 1, "одну" to 1,
        "два" to 2, "две" to 2, "двух" to 2,
        "три" to 3, "трёх" to 3, "трех" to 3,
        "четыре" to 4, "четырёх" to 4, "четырех" to 4,
        "пять" to 5, "пяти" to 5,
        "шесть" to 6, "шести" to 6,
        "семь" to 7, "семи" to 7,
        "восемь" to 8, "восьми" to 8,
        "девять" to 9, "девяти" to 9,
        "десять" to 10, "десяти" to 10,
        "одиннадцать" to 11, "двенадцать" to 12, "тринадцать" to 13,
        "четырнадцать" to 14, "пятнадцать" to 15, "шестнадцать" to 16,
        "семнадцать" to 17, "восемнадцать" to 18, "девятнадцать" to 19
    )

    private val ruTens = mapOf(
        "двадцать" to 20, "двадцати" to 20,
        "тридцать" to 30, "тридцати" to 30,
        "сорок" to 40, "сорока" to 40,
        "пятьдесят" to 50, "пятидесяти" to 50,
        "шестьдесят" to 60, "шестидесяти" to 60,
        "семьдесят" to 70, "семидесяти" to 70,
        "восемьдесят" to 80, "восьмидесяти" to 80,
        "девяносто" to 90, "девяноста" to 90
    )

    private val ruHundreds = mapOf(
        "сто" to 100, "ста" to 100,
        "двести" to 200, "двухсот" to 200,
        "триста" to 300, "трёхсот" to 300, "трехсот" to 300,
        "четыреста" to 400, "четырёхсот" to 400, "четырехсот" to 400,
        "пятьсот" to 500, "пятисот" to 500,
        "шестьсот" to 600, "шестисот" to 600,
        "семьсот" to 700, "семисот" to 700,
        "восемьсот" to 800, "восьмисот" to 800,
        "девятьсот" to 900, "девятисот" to 900
    )

    private val ruMultipliers = mapOf(
        "тысяча" to 1_000, "тысячи" to 1_000, "тысяч" to 1_000, "тысячу" to 1_000,
        "миллион" to 1_000_000, "миллиона" to 1_000_000, "миллионов" to 1_000_000,
        "миллиард" to 1_000_000_000, "миллиарда" to 1_000_000_000, "миллиардов" to 1_000_000_000
    )

    private val ruOrdinalDays = mapOf(
        "первое" to 1, "первого" to 1, "второе" to 2, "второго" to 2,
        "третье" to 3, "третьего" to 3, "четвёртое" to 4, "четвертое" to 4, "четвёртого" to 4, "четвертого" to 4,
        "пятое" to 5, "пятого" to 5, "шестое" to 6, "шестого" to 6,
        "седьмое" to 7, "седьмого" to 7, "восьмое" to 8, "восьмого" to 8,
        "девятое" to 9, "девятого" to 9, "десятое" to 10, "десятого" to 10,
        "одиннадцатое" to 11, "одиннадцатого" to 11, "двенадцатое" to 12, "двенадцатого" to 12,
        "тринадцатое" to 13, "тринадцатого" to 13, "четырнадцатое" to 14, "четырнадцатого" to 14,
        "пятнадцатое" to 15, "пятнадцатого" to 15, "шестнадцатое" to 16, "шестнадцатого" to 16,
        "семнадцатое" to 17, "семнадцатого" to 17, "восемнадцатое" to 18, "восемнадцатого" to 18,
        "девятнадцатое" to 19, "девятнадцатого" to 19, "двадцатое" to 20, "двадцатого" to 20,
        "тридцатое" to 30, "тридцатого" to 30
    )

    private val ruMonths = mapOf(
        "январь" to (1 to "января"), "января" to (1 to "января"), "январе" to (1 to "января"),
        "февраль" to (2 to "февраля"), "февраля" to (2 to "февраля"), "феврале" to (2 to "февраля"),
        "март" to (3 to "марта"), "марта" to (3 to "марта"), "марте" to (3 to "марта"),
        "апрель" to (4 to "апреля"), "апреля" to (4 to "апреля"), "апреле" to (4 to "апреля"),
        "май" to (5 to "мая"), "мая" to (5 to "мая"), "мае" to (5 to "мая"),
        "июнь" to (6 to "июня"), "июня" to (6 to "июня"), "июне" to (6 to "июня"),
        "июль" to (7 to "июля"), "июля" to (7 to "июля"), "июле" to (7 to "июля"),
        "август" to (8 to "августа"), "августа" to (8 to "августа"), "августе" to (8 to "августа"),
        "сентябрь" to (9 to "сентября"), "сентября" to (9 to "сентября"), "сентябре" to (9 to "сентября"),
        "октябрь" to (10 to "октября"), "октября" to (10 to "октября"), "октябре" to (10 to "октября"),
        "ноябрь" to (11 to "ноября"), "ноября" to (11 to "ноября"), "ноябре" to (11 to "ноября"),
        "декабрь" to (12 to "декабря"), "декабря" to (12 to "декабря"), "декабре" to (12 to "декабря")
    )

    private val ruCurrencies = mapOf(
        "рубль" to "₽", "рубля" to "₽", "рублей" to "₽", "руб" to "₽",
        "доллар" to "$", "доллара" to "$", "долларов" to "$",
        "евро" to "€",
        "процент" to "%", "процента" to "%", "процентов" to "%"
    )

    private val ruOrdinalYearOnes = mapOf(
        "первого" to 1, "первый" to 1, "второго" to 2, "второй" to 2,
        "третьего" to 3, "третий" to 3, "четвёртого" to 4, "четвертого" to 4, "четвёртый" to 4, "четвертый" to 4,
        "пятого" to 5, "пятый" to 5, "шестого" to 6, "шестой" to 6,
        "седьмого" to 7, "седьмой" to 7, "восьмого" to 8, "восьмой" to 8,
        "девятого" to 9, "девятый" to 9
    )

    private fun formatGroupedInt(value: Int): String {
        val s = value.toString()
        if (value < 10_000) return s
        val sb = StringBuilder()
        for (idx in s.indices) {
            val rem = s.length - idx
            if (idx > 0 && rem % 3 == 0) sb.append(' ')
            sb.append(s[idx])
        }
        return sb.toString()
    }

    private fun splitPunct(token: String): Triple<String, String, String> {
        var start = 0
        while (start < token.length && !token[start].isLetterOrDigit()) start++
        var end = token.length
        while (end > start && !token[end - 1].isLetterOrDigit()) end--
        return Triple(token.substring(0, start), token.substring(start, end), token.substring(end))
    }

    private data class ParsedRuNum(val value: Int, val consumed: Int, val trailingPunct: String)

    private fun parseRuNumber(tokens: List<String>, start: Int, allowOrdinalTail: Boolean): ParsedRuNum? {
        var i = start
        var total = 0
        var current = 0
        var count = 0
        var lastPunct = ""
        while (i < tokens.size) {
            val (pre, core, suf) = splitPunct(tokens[i])
            if (pre.isNotEmpty() && count > 0) break
            val low = core.lowercase()
            val h = ruHundreds[low]
            val t = ruTens[low]
            val o = ruOnes[low]
            val oy = if (allowOrdinalTail) ruOrdinalYearOnes[low] else null
            val m = ruMultipliers[low]
            when {
                h != null -> {
                    current += h; count++; lastPunct = suf; i++
                    if (suf.isNotEmpty()) break
                }
                t != null -> {
                    current += t; count++; lastPunct = suf; i++
                    if (suf.isNotEmpty()) break
                }
                o != null -> {
                    current += o; count++; lastPunct = suf; i++
                    if (suf.isNotEmpty()) break
                }
                oy != null -> {
                    current += oy; count++; lastPunct = suf; i++
                    break
                }
                m != null -> {
                    val factor = if (current == 0) 1 else current
                    total += factor * m
                    current = 0; count++; lastPunct = suf; i++
                    if (suf.isNotEmpty()) break
                }
                else -> break
            }
        }
        if (count == 0) return null
        return ParsedRuNum(total + current, count, lastPunct)
    }

    fun formatRussianNumbersAndDates(text: String): String {
        return text.split("\n").joinToString("\n") { line ->
            val rawTokens = line.split(" ")
            val out = mutableListOf<String>()
            var i = 0
            while (i < rawTokens.size) {
                val tok = rawTokens[i]
                if (tok.isEmpty()) {
                    out += tok
                    i++
                    continue
                }
                val (pre, core, suf) = splitPunct(tok)
                val low = core.lowercase()

                // 1) Date: ordinal day + month (+ optional year)
                var dayVal = ruOrdinalDays[low]
                var dayConsumed = 1
                if (dayVal == null && suf.isEmpty() && (low == "двадцать" || low == "тридцать") && i + 1 < rawTokens.size) {
                    val nextCore = splitPunct(rawTokens[i + 1]).second.lowercase()
                    val ord = ruOrdinalDays[nextCore]
                    if (ord != null && ord in 1..9) {
                        val base = if (low == "двадцать") 20 else 30
                        if (base + ord <= 31) {
                            dayVal = base + ord
                            dayConsumed = 2
                        }
                    }
                }
                if (dayVal != null && i + dayConsumed < rawTokens.size) {
                    val (mPre, mCore, mSuf) = splitPunct(rawTokens[i + dayConsumed])
                    val monthInfo = if (mPre.isEmpty()) ruMonths[mCore.lowercase()] else null
                    if (monthInfo != null) {
                        var nextIdx = i + dayConsumed + 1
                        var endPunct = mSuf
                        val yr = if (endPunct.isEmpty() && nextIdx < rawTokens.size) {
                            parseRuNumber(rawTokens, nextIdx, allowOrdinalTail = true)
                        } else null
                        if (yr != null && yr.value in 1900..2100) {
                            nextIdx += yr.consumed
                            endPunct = yr.trailingPunct
                            if (endPunct.isEmpty() && nextIdx < rawTokens.size) {
                                val (_, gCore, gSuf) = splitPunct(rawTokens[nextIdx])
                                if (gCore.lowercase() in setOf("год", "года", "году")) {
                                    nextIdx++
                                    endPunct = gSuf
                                }
                            }
                            out += "$pre${String.format("%02d.%02d.%04d", dayVal, monthInfo.first, yr.value)}$endPunct"
                            i = nextIdx
                            continue
                        } else {
                            out += "$pre$dayVal ${monthInfo.second}$endPunct"
                            i = nextIdx
                            continue
                        }
                    }
                }

                // 2) Spoken cardinal numbers + optional currency/percent
                val num = parseRuNumber(rawTokens, i, allowOrdinalTail = false)
                if (num != null) {
                    var currencySym: String? = null
                    var endPunct = num.trailingPunct
                    var consumed = num.consumed
                    if (endPunct.isEmpty() && i + consumed < rawTokens.size) {
                        val (cPre, cCore, cSuf) = splitPunct(rawTokens[i + consumed])
                        val sym = if (cPre.isEmpty()) ruCurrencies[cCore.lowercase()] else null
                        if (sym != null) {
                            currencySym = sym
                            endPunct = cSuf
                            consumed++
                        }
                    }
                    if (currencySym != null || num.consumed >= 2 || num.value >= 1000) {
                        val formatted = formatGroupedInt(num.value)
                        val body = when (currencySym) {
                            null -> formatted
                            "%" -> "$formatted%"
                            else -> "$formatted $currencySym"
                        }
                        out += "$pre$body$endPunct"
                        i += consumed
                        continue
                    }
                }

                out += tok
                i++
            }
            out.joinToString(" ")
        }
    }

    fun applySmartSelfCorrection(text: String): String {
        var out = text
        val patterns = listOf(
            Regex("(?:[\\p{L}\\p{N}]+\\s+){1,3},?\\s*(?:ой,?\\s+)?(?:нет|точнее|вернее),\\s*(?:лучше\\s+|давай\\s+)?", RegexOption.IGNORE_CASE),
            Regex("(?:[\\p{L}\\p{N}]+\\s+){1,2},\\s*нет,\\s*", RegexOption.IGNORE_CASE)
        )
        for (re in patterns) {
            out = re.replace(out, "")
        }
        val low = out.lowercase()
        if (low.contains("во-первых") && low.contains("во-вторых")) {
            val markers = listOf("во-первых", "во-вторых", "в-третьих", "в-четвёртых", "в-четвертых", "в-пятых")
            for (m in markers) {
                val esc = Regex.escape(m)
                val re = Regex("[ \\t,;.]*(?<![\\p{L}\\p{N}])$esc(?![\\p{L}\\p{N}])[ \\t,:-]*", RegexOption.IGNORE_CASE)
                out = re.replace(out, "\n• ")
            }
            out = capitalizeAfterBreaks(out)
        }
        return normalizeSpacing(out)
    }

    fun isStandaloneUndoCommand(raw: String): Boolean {
        val cleaned = raw.lowercase().trim { it.isWhitespace() || !it.isLetterOrDigit() }
        return cleaned in setOf(
            "отменить последнее",
            "отмени последнее",
            "удали последнее",
            "удалить последнее",
            "отмена последнего"
        )
    }

    fun applyInlineUndo(text: String): String {
        val re = Regex(
            "(?<![\\p{L}\\p{N}])(?:отменить последнее|отмени последнее|удали последнее|удалить последнее)(?![\\p{L}\\p{N}])[.,!? \\t]*",
            RegexOption.IGNORE_CASE
        )
        var current = text
        while (true) {
            val match = re.find(current) ?: break
            val before = current.substring(0, match.range.first).trim()
            val after = current.substring(match.range.last + 1).trim()
            val lastBoundary = before.lastIndexOfAny(charArrayOf('.', '!', '?', '\n'))
            val trimmedBefore = if (lastBoundary >= 0) before.substring(0, lastBoundary + 1).trim() else ""
            current = when {
                trimmedBefore.isEmpty() -> after
                after.isEmpty() -> trimmedBefore
                else -> "$trimmedBefore $after"
            }
        }
        return current
    }

    fun suggestReplacementFromEdit(old: String, new: String): Pair<String, String>? {
        val oldWords = old.split(Regex("\\s+")).map { it.trim { ch -> !ch.isLetterOrDigit() } }.filter { it.isNotEmpty() }
        val newWords = new.split(Regex("\\s+")).map { it.trim { ch -> !ch.isLetterOrDigit() } }.filter { it.isNotEmpty() }
        if (oldWords.size != newWords.size || oldWords.isEmpty()) return null
        var diff: Pair<String, String>? = null
        for (i in oldWords.indices) {
            if (oldWords[i] != newWords[i]) {
                if (diff != null) return null
                diff = oldWords[i] to newWords[i]
            }
        }
        val d = diff ?: return null
        return if (d.first.length >= 2 && d.second.length >= 2) d else null
    }

    /** Full smart post-processing pipeline (shared behavior with Windows & macOS). */
    fun process(rawText: String, settings: AppSettings, profile: DictationProfile? = null): String {
        var result = rawText.trim()
        if (result.isEmpty()) return ""
        val effProfile = profile ?: settings.activeProfile
        if (effProfile == DictationProfile.VERBATIM) {
            result = applySnippets(result, settings.voiceSnippets)
            result = applyReplacements(result, settings.replacements)
            val trimmed = result.trim()
            if (trimmed.isEmpty()) return ""
            return if (settings.appendTrailingSpace && !trimmed.endsWith("\n")) "$trimmed " else trimmed
        }

        if (settings.voiceCommandsEnabled) {
            result = applyInlineUndo(result)
        }
        if (settings.removeFillerWords && effProfile != DictationProfile.CODE) {
            result = removeFillers(result)
        }
        if (settings.smartSelfCorrection && effProfile != DictationProfile.CODE) {
            result = applySmartSelfCorrection(result)
        }
        if (settings.voiceCommandsEnabled) {
            result = applyVoiceCommands(result)
        }
        if (settings.formatNumbersAndDates && effProfile != DictationProfile.CODE) {
            result = formatRussianNumbersAndDates(result)
        }
        result = applySnippets(result, settings.voiceSnippets)
        result = applyReplacements(result, settings.replacements)

        val shouldStripPeriod = settings.stripTrailingPeriod ||
            effProfile == DictationProfile.MESSENGER ||
            effProfile == DictationProfile.CODE
        if (shouldStripPeriod) {
            result = stripSingleTrailingPeriod(result)
        }
        val trimmed = result.trim()
        if (trimmed.isEmpty()) return ""
        return if (settings.appendTrailingSpace && !trimmed.endsWith("\n")) "$trimmed " else trimmed
    }

    fun isLocalhostUrl(urlStr: String): Boolean = runCatching {
        val uri = URI(urlStr.trim())
        val scheme = uri.scheme?.lowercase()
        val host = uri.host?.lowercase()
        (scheme == "http" || scheme == "https") && (host == "127.0.0.1" || host == "localhost" || host == "::1")
    }.getOrDefault(false)

    suspend fun refineWithLocalAi(text: String, config: LocalAiConfig): String = withContext(Dispatchers.IO) {
        if (!config.enabled || text.isBlank() || !isLocalhostUrl(config.endpointUrl)) {
            return@withContext text
        }
        runCatching {
            val conn = (URL(config.endpointUrl.trim()).openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                val timeoutMs = config.timeoutSec.coerceIn(3, 60) * 1000
                connectTimeout = timeoutMs
                readTimeout = timeoutMs
                doOutput = true
                setRequestProperty("Content-Type", "application/json; charset=utf-8")
            }
            val payload = JSONObject().apply {
                put("model", config.model)
                put("temperature", 0.1)
                put("messages", JSONArray().apply {
                    put(JSONObject().put("role", "system").put("content", config.systemPrompt))
                    put(JSONObject().put("role", "user").put("content", text))
                })
            }
            conn.outputStream.use { it.write(payload.toString().toByteArray(Charsets.UTF_8)) }
            if (conn.responseCode in 200..299) {
                val respStr = conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
                val root = JSONObject(respStr)
                val choices = root.optJSONArray("choices")
                val content = choices?.optJSONObject(0)?.optJSONObject("message")?.optString("content")?.trim()
                if (!content.isNullOrBlank()) content else text
            } else {
                text
            }
        }.getOrDefault(text)
    }

    suspend fun testLocalAiConnection(config: LocalAiConfig): Pair<Boolean, String> = withContext(Dispatchers.IO) {
        if (!isLocalhostUrl(config.endpointUrl)) {
            return@withContext false to "Разрешены только локальные адреса (127.0.0.1 / localhost) для полной приватности."
        }
        runCatching {
            val conn = (URL(config.endpointUrl.trim()).openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                val timeoutMs = config.timeoutSec.coerceIn(3, 30) * 1000
                connectTimeout = timeoutMs
                readTimeout = timeoutMs
                doOutput = true
                setRequestProperty("Content-Type", "application/json; charset=utf-8")
            }
            val payload = JSONObject().apply {
                put("model", config.model)
                put("temperature", 0.1)
                put("messages", JSONArray().apply {
                    put(JSONObject().put("role", "system").put("content", config.systemPrompt))
                    put(JSONObject().put("role", "user").put("content", "Привет давай встретимся в пятницу нет лучше в субботу"))
                })
            }
            conn.outputStream.use { it.write(payload.toString().toByteArray(Charsets.UTF_8)) }
            val code = conn.responseCode
            if (code !in 200..299) {
                return@withContext false to "Сервер вернул HTTP $code. Проверьте имя модели (${config.model})."
            }
            val respStr = conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
            val content = JSONObject(respStr)
                .optJSONArray("choices")
                ?.optJSONObject(0)
                ?.optJSONObject("message")
                ?.optString("content")
                ?.trim()
                .orEmpty()
            if (content.isNotBlank()) {
                true to "Работает! Пример: «$content»"
            } else {
                false to "Пустой ответ от локального ИИ-сервера"
            }
        }.getOrElse { err ->
            false to "Нет связи с ${config.endpointUrl}: ${err.message ?: "сервер не запущен"}"
        }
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
