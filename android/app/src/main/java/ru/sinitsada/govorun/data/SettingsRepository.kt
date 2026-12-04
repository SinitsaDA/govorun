package ru.sinitsada.govorun.data

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import ru.sinitsada.govorun.model.AppSettings
import ru.sinitsada.govorun.model.DictationRecord
import java.io.File

class SettingsRepository(context: Context) {
    private val json = Json {
        ignoreUnknownKeys = true
        prettyPrint = true
        encodeDefaults = true
    }

    private val settingsFile = File(context.filesDir, "settings.json")
    private val historyFile = File(context.filesDir, "history.json")
    private val maxHistoryCount = 100

    private val _settings = MutableStateFlow(loadSettings())
    val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    private val _history = MutableStateFlow(loadHistory())
    val history: StateFlow<List<DictationRecord>> = _history.asStateFlow()

    fun updateSettings(transform: (AppSettings) -> AppSettings) {
        val updated = transform(_settings.value)
        _settings.value = updated
        writeAtomic(settingsFile, json.encodeToString(updated))
    }

    fun addRecord(record: DictationRecord) {
        val next = (listOf(record) + _history.value).take(maxHistoryCount)
        _history.value = next
        writeAtomic(historyFile, json.encodeToString(next))
    }

    fun clearHistory() {
        _history.value = emptyList()
        writeAtomic(historyFile, json.encodeToString(emptyList<DictationRecord>()))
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
