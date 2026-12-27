package ru.sinitsada.govorun

import android.app.Application
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import ru.sinitsada.govorun.asr.EngineState
import ru.sinitsada.govorun.asr.TinyAsrEngine
import ru.sinitsada.govorun.data.ModelManager
import ru.sinitsada.govorun.data.SettingsRepository
import ru.sinitsada.govorun.data.SpeakerBaseline

class GovorunApp : Application() {
    val appScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    val speakerBaseline = SpeakerBaseline()

    lateinit var settingsRepository: SettingsRepository
        private set
    lateinit var modelManager: ModelManager
        private set
    lateinit var engine: TinyAsrEngine
        private set

    private val loadMutex = Mutex()

    override fun onCreate() {
        super.onCreate()
        settingsRepository = SettingsRepository(this)
        modelManager = ModelManager(this)
        engine = TinyAsrEngine()

        appScope.launch {
            ensureEngineReady()
            val s = settingsRepository.settings.value
            if (!s.offlineMode && s.autoCheckUpdates && modelManager.shouldAutoCheck()) {
                modelManager.checkForUpdates(offlineMode = s.offlineMode)
            }
        }
    }

    suspend fun ensureEngineReady(forceModelId: String? = null) {
        loadMutex.withLock {
            modelManager.ensureBundledModelsExtracted()
            val targetId = forceModelId ?: settingsRepository.settings.value.activeModelId
            val current = engine.state.value
            if (forceModelId == null && current is EngineState.Ready && current.modelId == targetId) {
                return
            }

            val asr = modelManager.resolveModelFile(targetId)
                ?: modelManager.resolveModelFile("en-ru-uk")
            val vad = modelManager.resolveVadFile()

            if (asr == null || vad == null) {
                return
            }

            val resolvedId = asr.name.removeSuffix(".tzf")
            runCatching {
                engine.loadModels(resolvedId, asr, vad)
                val ready = engine.state.value
                if (ready is EngineState.Ready && ready.languages.isNotEmpty()) {
                    val curLang = settingsRepository.settings.value.languageCode
                    val validSingle = curLang.isEmpty() ||
                        curLang.split(",").all { code ->
                            ready.languages.any { it.equals(code.trim(), ignoreCase = true) }
                        }
                    if (!validSingle) {
                        settingsRepository.updateSettings {
                            it.copy(
                                activeModelId = resolvedId,
                                languageCode = ready.languages.first()
                            )
                        }
                    } else if (settingsRepository.settings.value.activeModelId != resolvedId) {
                        settingsRepository.updateSettings { it.copy(activeModelId = resolvedId) }
                    }
                }
            }
        }
    }
}
