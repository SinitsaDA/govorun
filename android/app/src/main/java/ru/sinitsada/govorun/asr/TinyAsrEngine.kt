package ru.sinitsada.govorun.asr

import android.os.SystemClock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import java.io.File
import java.util.concurrent.Executors

data class TimedWord(
    val text: String,
    val start: Float,
    val end: Float,
    val join: Boolean = false
)

data class TranscriptionResult(
    val text: String,
    val detectedLanguage: String,
    val elapsedMs: Long,
    val words: List<TimedWord> = emptyList()
)

data class LiveTranscript(
    val committed: String = "",
    val partial: String = "",
    val language: String = ""
) {
    val fullText: String
        get() = when {
            committed.isBlank() -> partial.trim()
            partial.isBlank() -> committed.trim()
            else -> "${committed.trim()} ${partial.trim()}"
        }
}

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
    private val engineScope = CoroutineScope(SupervisorJob() + dispatcher)

    @Volatile
    private var handle: Long = 0L

    @Volatile
    private var activeSessionHandle: Long = 0L

    private var chunkChannel: Channel<FloatArray>? = null
    private var pumpJob: Job? = null
    private var liveStartTimeMs: Long = 0L

    private val _state = MutableStateFlow<EngineState>(EngineState.Idle)
    val state: StateFlow<EngineState> = _state.asStateFlow()

    private val _liveTranscript = MutableStateFlow(LiveTranscript())
    val liveTranscript: StateFlow<LiveTranscript> = _liveTranscript.asStateFlow()

    val libraryVersion: Int
        get() = runCatching { TinyAsrNative.nativeVersion() }.getOrDefault(0)

    suspend fun loadModels(modelId: String, asrFile: File, vadFile: File) {
        cancelLiveSession()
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

    suspend fun startLiveSession(
        languages: String,
        beamWidth: Int = 4,
        lowCpu: Boolean = false
    ) {
        cancelLiveSession()
        withContext(dispatcher) {
            val current = handle
            if (current == 0L) {
                throw IllegalStateException("Движок tinyasr ещё не загружен")
            }
            val session = TinyAsrNative.nativeSessionStart(current, languages, beamWidth, lowCpu)
            if (session == 0L) {
                throw IllegalStateException("Не удалось запустить потоковую сессию распознавания")
            }
            activeSessionHandle = session
            liveStartTimeMs = SystemClock.elapsedRealtime()
            _liveTranscript.value = LiveTranscript(language = languages)

            val ch = Channel<FloatArray>(capacity = Channel.UNLIMITED)
            chunkChannel = ch
            pumpJob = engineScope.launch {
                for (chunk in ch) {
                    val s = activeSessionHandle
                    if (s == 0L) break
                    val triple = TinyAsrNative.nativeSessionPush(s, chunk)
                    if (triple != null && triple.size >= 3) {
                        _liveTranscript.value = LiveTranscript(
                            committed = triple[0].orEmpty(),
                            partial = triple[1].orEmpty(),
                            language = triple[2].orEmpty()
                        )
                    }
                }
            }
        }
    }

    fun pushLiveChunk(chunk: FloatArray) {
        if (chunk.isEmpty()) return
        chunkChannel?.trySend(chunk)
    }

    suspend fun finishLiveSession(): TranscriptionResult {
        val ch = chunkChannel
        val job = pumpJob
        chunkChannel = null
        pumpJob = null
        ch?.close()
        job?.join()

        return withContext(dispatcher) {
            val s = activeSessionHandle
            activeSessionHandle = 0L
            if (s == 0L) {
                return@withContext TranscriptionResult("", "", 0L)
            }
            val finishStart = SystemClock.elapsedRealtime()
            val pair = TinyAsrNative.nativeSessionFinish(s)
            val elapsed = SystemClock.elapsedRealtime() - finishStart
            val text = pair?.getOrNull(0)?.trim().orEmpty()
            val lang = pair?.getOrNull(1)?.trim().orEmpty()
            val words = parseWordsJson(pair?.getOrNull(2))
            _liveTranscript.value = LiveTranscript(committed = text, partial = "", language = lang)
            TranscriptionResult(
                text = text,
                detectedLanguage = lang,
                elapsedMs = elapsed,
                words = words
            )
        }
    }

    suspend fun cancelLiveSession() {
        val ch = chunkChannel
        val job = pumpJob
        chunkChannel = null
        pumpJob = null
        ch?.close()
        job?.cancel()
        runCatching { job?.join() }

        withContext(dispatcher) {
            val s = activeSessionHandle
            activeSessionHandle = 0L
            if (s != 0L) {
                TinyAsrNative.nativeSessionCancel(s)
            }
            _liveTranscript.value = LiveTranscript()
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
        val words = parseWordsJson(pair.getOrNull(2))
        TranscriptionResult(
            text = text,
            detectedLanguage = detected,
            elapsedMs = elapsed,
            words = words
        )
    }

    private fun parseWordsJson(raw: String?): List<TimedWord> {
        if (raw.isNullOrBlank() || raw == "[]") return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            val out = ArrayList<TimedWord>(arr.length())
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val t = obj.optString("t", "")
                if (t.isEmpty()) continue
                out.add(
                    TimedWord(
                        text = t,
                        start = obj.optDouble("s", 0.0).toFloat(),
                        end = obj.optDouble("e", 0.0).toFloat(),
                        join = obj.optBoolean("j", false)
                    )
                )
            }
            out
        }.getOrDefault(emptyList())
    }

    fun close() {
        executor.execute {
            val s = activeSessionHandle
            activeSessionHandle = 0L
            if (s != 0L) {
                TinyAsrNative.nativeSessionCancel(s)
            }
            val current = handle
            handle = 0L
            if (current != 0L) {
                TinyAsrNative.nativeFree(current)
            }
        }
        executor.shutdown()
    }
}
