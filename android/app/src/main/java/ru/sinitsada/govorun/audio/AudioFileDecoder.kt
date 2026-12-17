package ru.sinitsada.govorun.audio

import android.content.Context
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.net.Uri
import android.provider.OpenableColumns
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.nio.ByteOrder
import kotlin.math.min

data class DecodedAudioFile(
    val displayName: String,
    val samples: FloatArray,
    val durationSec: Double
)

/**
 * Decodes local audio files (MP3, M4A, OGG/Opus Telegram voice notes, WAV, AAC, FLAC)
 * into 16 kHz mono Float32 PCM using Android's built-in MediaExtractor + MediaCodec.
 */
object AudioFileDecoder {
    private const val TARGET_SAMPLE_RATE = 16_000
    private const val MAX_SAMPLES = TARGET_SAMPLE_RATE * 60 * 45 // 45-minute safety cap

    fun resolveDisplayName(context: Context, uri: Uri): String {
        runCatching {
            context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) {
                        val name = cursor.getString(idx)
                        if (!name.isNullOrBlank()) return name
                    }
                }
            }
        }
        return uri.lastPathSegment?.substringAfterLast('/')?.ifBlank { "audio" } ?: "audio"
    }

    suspend fun decodeTo16kMono(context: Context, uri: Uri): DecodedAudioFile = withContext(Dispatchers.IO) {
        val displayName = resolveDisplayName(context, uri)
        val extractor = MediaExtractor()
        var codec: MediaCodec? = null
        try {
            extractor.setDataSource(context, uri, null)
            var audioTrackIndex = -1
            var inputFormat: MediaFormat? = null
            for (i in 0 until extractor.trackCount) {
                val fmt = extractor.getTrackFormat(i)
                val mime = fmt.getString(MediaFormat.KEY_MIME).orEmpty()
                if (mime.startsWith("audio/")) {
                    audioTrackIndex = i
                    inputFormat = fmt
                    break
                }
            }
            if (audioTrackIndex < 0 || inputFormat == null) {
                throw IllegalArgumentException("В файле не найдена аудиодорожка.")
            }

            extractor.selectTrack(audioTrackIndex)
            val mime = inputFormat.getString(MediaFormat.KEY_MIME)
                ?: throw IllegalArgumentException("Неизвестный формат аудио.")
            var srcRate = runCatching { inputFormat.getInteger(MediaFormat.KEY_SAMPLE_RATE) }.getOrDefault(44100)
            var srcChannels = runCatching { inputFormat.getInteger(MediaFormat.KEY_CHANNEL_COUNT) }.getOrDefault(1)

            val activeCodec = MediaCodec.createDecoderByType(mime)
            codec = activeCodec
            activeCodec.configure(inputFormat, null, null, 0)
            activeCodec.start()

            val monoChunks = ArrayList<FloatArray>()
            var totalSrcSamples = 0
            val info = MediaCodec.BufferInfo()
            var inputDone = false
            var outputDone = false
            val maxSrcSamples = ((MAX_SAMPLES.toLong() * srcRate.coerceAtLeast(8000)) / TARGET_SAMPLE_RATE).toInt()

            while (!outputDone) {
                if (!inputDone) {
                    val inIndex = activeCodec.dequeueInputBuffer(10_000L)
                    if (inIndex >= 0) {
                        val inBuf = activeCodec.getInputBuffer(inIndex)
                        if (inBuf != null) {
                            val sampleSize = extractor.readSampleData(inBuf, 0)
                            if (sampleSize < 0) {
                                activeCodec.queueInputBuffer(
                                    inIndex, 0, 0, 0L, MediaCodec.BUFFER_FLAG_END_OF_STREAM
                                )
                                inputDone = true
                            } else {
                                activeCodec.queueInputBuffer(
                                    inIndex, 0, sampleSize, extractor.sampleTime, 0
                                )
                                extractor.advance()
                            }
                        }
                    }
                }

                val outIndex = activeCodec.dequeueOutputBuffer(info, 10_000L)
                when {
                    outIndex == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                        val outFmt = activeCodec.outputFormat
                        srcRate = runCatching { outFmt.getInteger(MediaFormat.KEY_SAMPLE_RATE) }.getOrDefault(srcRate)
                        srcChannels = runCatching { outFmt.getInteger(MediaFormat.KEY_CHANNEL_COUNT) }.getOrDefault(srcChannels)
                    }
                    outIndex >= 0 -> {
                        val outBuf = activeCodec.getOutputBuffer(outIndex)
                        if (outBuf != null && info.size > 0) {
                            outBuf.position(info.offset)
                            outBuf.limit(info.offset + info.size)
                            val shortBuf = outBuf.slice().order(ByteOrder.LITTLE_ENDIAN).asShortBuffer()
                            val shortCount = shortBuf.remaining()
                            val channels = srcChannels.coerceAtLeast(1)
                            val frames = shortCount / channels
                            if (frames > 0) {
                                val chunk = FloatArray(frames)
                                val temp = ShortArray(shortCount)
                                shortBuf.get(temp)
                                for (f in 0 until frames) {
                                    var sum = 0f
                                    val base = f * channels
                                    for (c in 0 until channels) {
                                        sum += temp[base + c] / 32768f
                                    }
                                    chunk[f] = sum / channels
                                }
                                monoChunks.add(chunk)
                                totalSrcSamples += frames
                            }
                        }
                        activeCodec.releaseOutputBuffer(outIndex, false)
                        if ((info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0 || totalSrcSamples >= maxSrcSamples) {
                            outputDone = true
                        }
                    }
                }
            }

            if (totalSrcSamples == 0) {
                throw IllegalArgumentException("Аудиофайл не содержит звуковых данных.")
            }

            // Combine mono chunks
            val merged = FloatArray(totalSrcSamples)
            var offset = 0
            for (chunk in monoChunks) {
                System.arraycopy(chunk, 0, merged, offset, chunk.size)
                offset += chunk.size
            }

            val resampled = if (srcRate == TARGET_SAMPLE_RATE) {
                if (merged.size > MAX_SAMPLES) merged.copyOf(MAX_SAMPLES) else merged
            } else {
                resampleLinear(merged, srcRate.coerceAtLeast(8000), TARGET_SAMPLE_RATE)
            }

            DecodedAudioFile(
                displayName = displayName,
                samples = resampled,
                durationSec = resampled.size.toDouble() / TARGET_SAMPLE_RATE.toDouble()
            )
        } finally {
            runCatching { codec?.stop() }
            runCatching { codec?.release() }
            runCatching { extractor.release() }
        }
    }

    private fun resampleLinear(input: FloatArray, srcRate: Int, dstRate: Int): FloatArray {
        if (input.isEmpty() || srcRate == dstRate) return input
        val ratio = srcRate.toDouble() / dstRate.toDouble()
        val outLen = min(MAX_SAMPLES, ((input.size.toDouble() / ratio).toInt()).coerceAtLeast(1))
        val out = FloatArray(outLen)
        val lastIdx = input.size - 1
        for (i in 0 until outLen) {
            val pos = i * ratio
            val idx = pos.toInt()
            if (idx >= lastIdx) {
                out[i] = input[lastIdx]
            } else {
                val frac = (pos - idx).toFloat()
                out[i] = input[idx] * (1f - frac) + input[idx + 1] * frac
            }
        }
        return out
    }
}
