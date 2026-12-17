package ru.sinitsada.govorun.data

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import ru.sinitsada.govorun.model.AppSettings
import ru.sinitsada.govorun.model.DictationRecord
import ru.sinitsada.govorun.model.DictionaryBundle
import ru.sinitsada.govorun.model.HISTORY_RETENTION_FOREVER
import ru.sinitsada.govorun.model.PortableReplacement
import ru.sinitsada.govorun.model.PortableSnippet
import ru.sinitsada.govorun.model.ReplacementRule
import ru.sinitsada.govorun.model.VoiceSnippet
import java.io.File

class SettingsRepository(context: Context) {
    private val json = Json {
        ignoreUnknownKeys = true
        prettyPrint = true
        encodeDefaults = true
    }

    private val settingsFile = File(context.filesDir, "settings.json")
    private val historyFile = File(context.filesDir, "history.json")
    private val maxHistoryCount = 200

    private val _settings = MutableStateFlow(loadSettings())
    val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    private val _history = MutableStateFlow(pruneList(loadHistory(), _settings.value.historyRetentionDays))
    val history: StateFlow<List<DictationRecord>> = _history.asStateFlow()

    fun updateSettings(transform: (AppSettings) -> AppSettings) {
        val updated = transform(_settings.value)
        _settings.value = updated
        writeAtomic(settingsFile, json.encodeToString(updated))
        val pruned = pruneList(_history.value, updated.historyRetentionDays)
        if (pruned.size != _history.value.size) {
            _history.value = pruned
            writeAtomic(historyFile, json.encodeToString(pruned))
        }
    }

    fun addRecord(record: DictationRecord) {
        val retention = _settings.value.historyRetentionDays
        if (retention == 0) return
        val next = pruneList(listOf(record) + _history.value, retention).take(maxHistoryCount)
        _history.value = next
        writeAtomic(historyFile, json.encodeToString(next))
    }

    fun deleteRecord(id: String) {
        val next = _history.value.filterNot { it.id == id }
        if (next.size != _history.value.size) {
            _history.value = next
            writeAtomic(historyFile, json.encodeToString(next))
        }
    }

    fun updateRecordText(id: String, newText: String) {
        val next = _history.value.map { if (it.id == id) it.copy(text = newText) else it }
        _history.value = next
        writeAtomic(historyFile, json.encodeToString(next))
    }

    fun restoreHistory(records: List<DictationRecord>) {
        val next = pruneList(records, _settings.value.historyRetentionDays).take(maxHistoryCount)
        _history.value = next
        writeAtomic(historyFile, json.encodeToString(next))
    }

    fun clearHistory() {
        _history.value = emptyList()
        writeAtomic(historyFile, json.encodeToString(emptyList<DictationRecord>()))
    }

    fun exportDictionaryJson(): String {
        val s = _settings.value
        val bundle = DictionaryBundle(
            version = 1,
            replacements = s.replacements.map {
                PortableReplacement(
                    from = it.from,
                    to = it.to,
                    case_insensitive = it.caseInsensitive,
                    enabled = it.enabled
                )
            },
            snippets = s.voiceSnippets.map {
                PortableSnippet(
                    trigger = it.trigger,
                    expansion = it.expansion,
                    case_insensitive = it.caseInsensitive,
                    enabled = it.enabled
                )
            }
        )
        return json.encodeToString(bundle)
    }

    fun mergeDictionaryJson(raw: String): Result<Pair<Int, Int>> = runCatching {
        val bundle = json.decodeFromString<DictionaryBundle>(raw.trim())
        var addedRules = 0
        var addedSnippets = 0
        updateSettings { s ->
            val rules = s.replacements.toMutableList()
            for (r in bundle.replacements) {
                val key = r.from.trim().lowercase()
                if (key.isEmpty() || r.to.trim().isEmpty()) continue
                if (rules.none { it.from.trim().lowercase() == key }) {
                    rules.add(
                        ReplacementRule(
                            from = r.from.trim(),
                            to = r.to.trim(),
                            caseInsensitive = r.case_insensitive ?: r.caseInsensitive ?: true,
                            enabled = r.enabled
                        )
                    )
                    addedRules++
                }
            }
            val snippets = s.voiceSnippets.toMutableList()
            for (sn in bundle.snippets) {
                val key = sn.trigger.trim().lowercase()
                if (key.isEmpty() || sn.expansion.trim().isEmpty()) continue
                if (snippets.none { it.trigger.trim().lowercase() == key }) {
                    snippets.add(
                        VoiceSnippet(
                            trigger = sn.trigger.trim(),
                            expansion = sn.expansion,
                            caseInsensitive = sn.case_insensitive ?: sn.caseInsensitive ?: true,
                            enabled = sn.enabled
                        )
                    )
                    addedSnippets++
                }
            }
            s.copy(replacements = rules, voiceSnippets = snippets)
        }
        addedRules to addedSnippets
    }

    private fun pruneList(list: List<DictationRecord>, retentionDays: Int): List<DictationRecord> {
        if (retentionDays == 0) return emptyList()
        if (retentionDays >= HISTORY_RETENTION_FOREVER) return list
        val cutoff = System.currentTimeMillis() - retentionDays.toLong() * 86_400_000L
        return list.filter { it.createdAtMs >= cutoff }
    }

    private fun loadSettings(): AppSettings {
        if (!settingsFile.exists()) return AppSettings()
        return runCatching {
            json.decodeFromString<AppSettings>(settingsFile.readText())
        }.getOrElse { AppSettings() }
    }

    private fun loadHistory(): List<DictationRecord> {
        if (!historyFile.exists()) return emptyList()
        return runCatching {
            json.decodeFromString<List<DictationRecord>>(historyFile.readText())
        }.getOrElse { emptyList() }
    }

    private fun writeAtomic(target: File, content: String) {
        runCatching {
            val tmp = File(target.parentFile, "${target.name}.tmp")
            tmp.writeText(content)
            if (!tmp.renameTo(target)) {
                target.writeText(content)
                tmp.delete()
            }
        }
    }
}
