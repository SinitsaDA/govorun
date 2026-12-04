package ru.sinitsada.govorun.asr

object TinyAsrNative {
    init {
        System.loadLibrary("tinyasr")
    }

    @JvmStatic
    external fun nativeVersion(): Int

    @JvmStatic
    external fun nativeLoad(asrPath: String, vadPath: String): Long

    @JvmStatic
    external fun nativeValidatePair(asrPath: String, vadPath: String): String?

    @JvmStatic
    external fun nativeFree(handle: Long)

    @JvmStatic
    external fun nativeBigCores(handle: Long): Int

    @JvmStatic
    external fun nativeLanguages(handle: Long): Array<String>?

    @JvmStatic
    external fun nativeTranscribe(
        handle: Long,
        samples: FloatArray,
        languages: String,
        beamWidth: Int
    ): Array<String>?

    @JvmStatic
    external fun nativeSessionStart(
        engineHandle: Long,
        languages: String,
        beamWidth: Int,
        lowCpu: Boolean
    ): Long

    @JvmStatic
    external fun nativeSessionPush(
        sessionHandle: Long,
        samples: FloatArray
    ): Array<String>?

    @JvmStatic
    external fun nativeSessionFinish(
        sessionHandle: Long
    ): Array<String>?

    @JvmStatic
    external fun nativeSessionCancel(
        sessionHandle: Long
    )
}
