package ru.sinitsada.govorun.asr

import android.os.SystemClock
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import java.io.File
import java.util.concurrent.Executors

data class TranscriptionResult(
    val text: String,
    val detectedLanguage: String,
    val elapsedMs: Long
)

sealed class EngineState {
    data object Idle : EngineState()
    data class Loading(val message: String = "Загрузка нейросети…") : EngineState()
    data class Ready(
        val modelId: String,
        val languages: List<String>,
        val bigCores: Int
    ) : EngineState()
    data class Error(val message: String) : EngineState()
}

class TinyAsrEngine {
    // Dedicated single thread so big-core CPU affinity pinned inside nativeLoad
    // stays active for every subsequent transcription call and tinyasr worker pool.
    private val executor = Executors.newSingleThreadExecutor { runnable ->
        Thread(runnable, "govorun-asr").apply {
            priority = Thread.NORM_PRIORITY + 1
        }
    }
    private val dispatcher = executor.asCoroutineDispatcher()

    @Volatile
    private var handle: Long = 0L

    private val _state = MutableStateFlow<EngineState>(EngineState.Idle)
    val state: StateFlow<EngineState> = _state.asStateFlow()

    val libraryVersion: Int
        get() = runCatching { TinyAsrNative.nativeVersion() }.getOrDefault(0)

    suspend fun loadModels(modelId: String, asrFile: File, vadFile: File) {
        _state.value = EngineState.Loading("Загрузка модели «$modelId»…")
        try {
            val ready = withContext(dispatcher) {
                val newHandle = TinyAsrNative.nativeLoad(asrFile.absolutePath, vadFile.absolutePath)
                if (newHandle == 0L) {
                    throw IllegalStateException("Не удалось загрузить модель tinyasr")
                }
                val oldHandle = handle
                handle = newHandle
                if (oldHandle != 0L) {
                    TinyAsrNative.nativeFree(oldHandle)
                }
                val langs = TinyAsrNative.nativeLanguages(newHandle)?.toList().orEmpty()
                val bigCores = TinyAsrNative.nativeBigCores(newHandle).coerceAtLeast(1)
                EngineState.Ready(
                    modelId = modelId,
                    languages = langs,
                    bigCores = bigCores
                )
            }
            _state.value = ready
        } catch (t: Throwable) {
            _state.value = EngineState.Error(t.message ?: "Ошибка загрузки модели")
            throw t
        }
    }

    suspend fun validatePair(asrFile: File, vadFile: File) {
        withContext(dispatcher) {
            val error = TinyAsrNative.nativeValidatePair(asrFile.absolutePath, vadFile.absolutePath)
            if (error != null) {
                throw IllegalStateException(error)
            }
        }
    }

    suspend fun transcribe(
        samples: FloatArray,
        languages: String,
        beamWidth: Int = 4
    ): TranscriptionResult = withContext(dispatcher) {
        val current = handle
        if (current == 0L) {
            throw IllegalStateException("Движок tinyasr ещё не загружен")
        }
        if (samples.isEmpty()) {
            return@withContext TranscriptionResult("", languages, 0L)
        }
        val start = SystemClock.elapsedRealtime()
        val pair = TinyAsrNative.nativeTranscribe(current, samples, languages, beamWidth)
            ?: return@withContext TranscriptionResult("", languages, SystemClock.elapsedRealtime() - start)
        val elapsed = SystemClock.elapsedRealtime() - start
        val text = pair.getOrNull(0)?.trim().orEmpty()
        val detected = pair.getOrNull(1)?.ifBlank { languages } ?: languages
        TranscriptionResult(
            text = text,
            detectedLanguage = detected,
            elapsedMs = elapsed
        )
    }

    fun close() {
        executor.execute {
            val current = handle
            handle = 0L
            if (current != 0L) {
                TinyAsrNative.nativeFree(current)
            }
        }
        executor.shutdown()
    }
}
