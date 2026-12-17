package ru.sinitsada.govorun.data

import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import ru.sinitsada.govorun.asr.TinyAsrEngine
import ru.sinitsada.govorun.model.InstalledModelInfo
import ru.sinitsada.govorun.model.LocalModelsManifest
import ru.sinitsada.govorun.model.RemoteEngineStatus
import ru.sinitsada.govorun.model.RemoteTinyAsrModel
import ru.sinitsada.govorun.model.TinyAsrBuildInfo
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.UUID

@Serializable
private data class GitHubContentItem(
    val name: String,
    val size: Long? = null,
    val sha: String,
    @SerialName("download_url") val downloadUrl: String? = null
)

@Serializable
private data class GitHubCommitItem(
    val sha: String,
    val commit: CommitDetail
) {
    @Serializable
    data class CommitDetail(
        val message: String,
        val committer: AuthorInfo
    ) {
        @Serializable
        data class AuthorInfo(val date: String)
    }
}

@Serializable
private data class GitHubReleaseItem(
    @SerialName("tag_name") val tagName: String,
    @SerialName("html_url") val htmlUrl: String,
    val draft: Boolean = false,
    val prerelease: Boolean = false,
    val assets: List<ReleaseAsset> = emptyList()
) {
    @Serializable
    data class ReleaseAsset(
        val name: String,
        @SerialName("browser_download_url") val browserDownloadUrl: String
    )
}

data class RemoteAppRelease(
    val tag: String,
    val version: String,
    val htmlUrl: String,
    val apkUrl: String?
)

fun isNewerSemver(remote: String, current: String): Boolean {
    fun parse(s: String): List<Int> = s.trim()
        .removePrefix("v")
        .split(".")
        .map { part -> part.takeWhile { it.isDigit() }.toIntOrNull() ?: 0 }
    val r = parse(remote)
    val c = parse(current)
    val len = maxOf(r.size, c.size)
    for (i in 0 until len) {
        val rv = r.getOrElse(i) { 0 }
        val cv = c.getOrElse(i) { 0 }
        if (rv != cv) return rv > cv
    }
    return false
}

data class ModelsUiState(
    val remoteModels: List<RemoteTinyAsrModel> = emptyList(),
    val remoteVad: RemoteTinyAsrModel? = null,
    val installedModels: Map<String, InstalledModelInfo> = emptyMap(),
    val installedVadSha: String? = null,
    val engineStatus: RemoteEngineStatus? = null,
    val latestAppRelease: RemoteAppRelease? = null,
    val currentAppVersion: String = "1.5.1",
    val buildInfo: TinyAsrBuildInfo? = null,
    val isChecking: Boolean = false,
    val downloadingModelId: String? = null,
    val downloadProgress: Float = 0f,
    val lastCheckError: String? = null,
    val infoBanner: String? = null,
    val lastCheckedAtMs: Long? = null
) {
    val hasAppUpdate: Boolean
        get() = latestAppRelease?.let { isNewerSemver(it.version, currentAppVersion) } == true

    fun hasUpdate(modelId: String): Boolean {
        val remote = remoteModels.firstOrNull { it.id == modelId } ?: return false
        val localSha = installedModels[modelId]?.sha.orEmpty()
        return localSha.isNotEmpty() && remote.sha != localSha
    }

    val hasVadUpdate: Boolean
        get() {
            val remote = remoteVad ?: return false
            val localSha = installedVadSha.orEmpty()
            return localSha.isNotEmpty() && remote.sha != localSha
        }

    val hasModelOrVadUpdate: Boolean
        get() = hasVadUpdate || installedModels.keys.any { hasUpdate(it) }

    val hasAnyUpdate: Boolean
        get() = hasAppUpdate || engineStatus?.hasEngineUpdate == true || hasModelOrVadUpdate
}

class ModelManager(private val context: Context) {
    private val json = Json {
        ignoreUnknownKeys = true
        prettyPrint = true
        encodeDefaults = true
    }

    val modelsDir: File = File(context.filesDir, "models").apply { mkdirs() }
    private val manifestFile = File(modelsDir, "manifest.json")

    private val _state = MutableStateFlow(ModelsUiState())
    val state: StateFlow<ModelsUiState> = _state.asStateFlow()

    init {
        val buildInfo = loadBuildInfo()
        val manifest = loadManifest()
        val appVer = runCatching {
            context.packageManager.getPackageInfo(context.packageName, 0).versionName
        }.getOrNull().orEmpty().ifBlank { "1.5.1" }
        _state.value = _state.value.copy(
            buildInfo = buildInfo,
            currentAppVersion = appVer,
            installedModels = manifest.models.filterKeys { ModelSecurity.isValidModelId(it) },
            installedVadSha = manifest.vadSha ?: buildInfo?.bundledVadSha,
            lastCheckedAtMs = manifest.lastCheckedAtMs
        )
        scanInstalledFiles()
    }

    suspend fun ensureBundledModelsExtracted() = withContext(Dispatchers.IO) {
        val buildInfo = _state.value.buildInfo
        val bundledFiles = listOf("en-ru-uk.tzf", "silero_vad.onnx")
        for (targetName in bundledFiles) {
            val target = ModelSecurity.safeFileInsideDir(modelsDir, targetName) ?: continue
            if (target.exists() && target.length() > 1024) continue

            val tmp = File(modelsDir, "$targetName.tmp-${UUID.randomUUID()}")
            try {
                // Copy directly from uncompressed APK asset (preferred), or fall back to .gz if present
                val extracted = runCatching {
                    context.assets.open("models/$targetName").use { input ->
                        copyWithLimit(input, tmp, ModelSecurity.MAX_UNPACKED_BYTES)
                    }
                    true
                }.getOrElse {
                    runCatching {
                        context.assets.open("models/$targetName.gz").use { gzInput ->
                            ModelSecurity.gunzipWithLimit(gzInput, tmp, ModelSecurity.MAX_UNPACKED_BYTES)
                        }
                        true
                    }.getOrDefault(false)
                }

                if (extracted && tmp.exists() && tmp.length() > 1024) {
                    if (target.exists()) target.delete()
                    if (!tmp.renameTo(target)) {
                        tmp.copyTo(target, overwrite = true)
                        tmp.delete()
                    }
                }
            } finally {
                if (tmp.exists()) tmp.delete()
            }
        }
        scanInstalledFiles(buildInfo)
        saveManifest()
    }

    private fun copyWithLimit(input: java.io.InputStream, destFile: File, maxBytes: Long) {
        val buf = ByteArray(65_536)
        var total = 0L
        FileOutputStream(destFile).use { out ->
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                total += n
                if (total > maxBytes) {
                    throw ModelSecurityException("Размер встроенного файла модели превышает лимит безопасности.")
                }
                out.write(buf, 0, n)
            }
        }
    }

    fun resolveModelFile(modelId: String): File? {
        if (!ModelSecurity.isValidModelId(modelId)) return null
        val file = ModelSecurity.safeFileInsideDir(modelsDir, "$modelId.tzf") ?: return null
        return file.takeIf { it.exists() && it.length() > 0 }
    }

    fun resolveVadFile(): File? {
        val file = ModelSecurity.safeFileInsideDir(modelsDir, "silero_vad.onnx") ?: return null
        return file.takeIf { it.exists() && it.length() > 0 }
    }

    fun shouldAutoCheck(): Boolean {
        val last = _state.value.lastCheckedAtMs ?: return true
        return System.currentTimeMillis() - last > 24L * 60L * 60L * 1000L
    }

    suspend fun checkForUpdates() = withContext(Dispatchers.IO) {
        if (_state.value.isChecking) return@withContext
        _state.value = _state.value.copy(
            isChecking = true,
            lastCheckError = null,
            infoBanner = null
        )
        try {
            val modelsBody = fetchHttpsJson("https://api.github.com/repos/dkaraush/tinyasr/contents/models")
            val items = json.decodeFromString<List<GitHubContentItem>>(modelsBody)

            val parsedModels = mutableListOf<RemoteTinyAsrModel>()
            var foundVad: RemoteTinyAsrModel? = null

            for (item in items) {
                val url = item.downloadUrl ?: continue
                if (!ModelSecurity.isAllowedDownloadUrl(url)) continue
                if (!ModelSecurity.isValidShaHex(item.sha)) continue

                when {
                    item.name == "silero_vad.onnx.gz" -> {
                        foundVad = RemoteTinyAsrModel(
                            id = "silero_vad",
                            fileName = "silero_vad.onnx.gz",
                            unpackedName = "silero_vad.onnx",
                            sizeBytes = item.size ?: 0L,
                            sha = item.sha,
                            downloadUrl = url
                        )
                    }
                    item.name.endsWith(".tzf.gz") -> {
                        val id = item.name.removeSuffix(".tzf.gz")
                        if (!ModelSecurity.isValidModelId(id)) continue
                        parsedModels += RemoteTinyAsrModel(
                            id = id,
                            fileName = "$id.tzf.gz",
                            unpackedName = "$id.tzf",
                            sizeBytes = item.size ?: 0L,
                            sha = item.sha,
                            downloadUrl = url
                        )
                    }
                }
            }

            parsedModels.sortWith(
                compareBy<RemoteTinyAsrModel> { if (it.id == "en-ru-uk") 0 else 1 }
                    .thenBy { it.id }
            )

            val engineStatus = runCatching {
                val commitsBody = fetchHttpsJson("https://api.github.com/repos/dkaraush/tinyasr/commits?per_page=1")
                val commits = json.decodeFromString<List<GitHubCommitItem>>(commitsBody)
                commits.firstOrNull()?.let { latest ->
                    RemoteEngineStatus(
                        latestCommit = latest.sha,
                        latestDate = latest.commit.committer.date,
                        latestMessage = latest.commit.message.lineSequence().firstOrNull().orEmpty(),
                        builtCommit = _state.value.buildInfo?.tinyasrCommit
                    )
                }
            }.getOrNull()

            val appRelease = runCatching {
                val relBody = fetchHttpsJson("https://api.github.com/repos/SinitsaDA/govorun/releases?per_page=10")
                val releases = json.decodeFromString<List<GitHubReleaseItem>>(relBody)
                releases
                    .filter { !it.draft && !it.prerelease && it.tagName.startsWith("android-v") }
                    .mapNotNull { r ->
                        val ver = r.tagName.removePrefix("android-v")
                        if (!ModelSecurity.isAllowedDownloadUrl(r.htmlUrl)) return@mapNotNull null
                        val apk = r.assets
                            .firstOrNull { it.name.endsWith("-arm64.apk") }
                            ?: r.assets.firstOrNull { it.name.endsWith(".apk") }
                        val apkUrl = apk?.browserDownloadUrl?.takeIf { ModelSecurity.isAllowedDownloadUrl(it) }
                        RemoteAppRelease(
                            tag = r.tagName,
                            version = ver,
                            htmlUrl = r.htmlUrl,
                            apkUrl = apkUrl
                        )
                    }
                    .maxWithOrNull { a, b ->
                        when {
                            isNewerSemver(a.version, b.version) -> 1
                            isNewerSemver(b.version, a.version) -> -1
                            else -> 0
                        }
                    }
            }.getOrNull()

            val next = _state.value.copy(
                remoteModels = parsedModels,
                remoteVad = foundVad,
                engineStatus = engineStatus,
                latestAppRelease = appRelease ?: _state.value.latestAppRelease,
                isChecking = false,
                lastCheckedAtMs = System.currentTimeMillis()
            )
            val banner = when {
                next.hasAppUpdate -> "Доступна новая версия Говоруна v${next.latestAppRelease?.version}!"
                next.hasModelOrVadUpdate -> "Найдены обновления языков!"
                next.engineStatus?.hasEngineUpdate == true ->
                    "Доступно обновление распознавания (${next.engineStatus.latestCommit.take(7)}). Обновите APK в GitHub Releases."
                else -> "Установлены актуальные версии приложения и языков (${parsedModels.size} в каталоге)."
            }
            _state.value = next.copy(infoBanner = banner)
            saveManifest()
        } catch (t: Throwable) {
            _state.value = _state.value.copy(
                isChecking = false,
                lastCheckError = t.message ?: "Не удалось проверить каталог моделей на GitHub."
            )
        }
    }

    suspend fun downloadAndInstall(
        model: RemoteTinyAsrModel,
        engine: TinyAsrEngine
    ) = withContext(Dispatchers.IO) {
        if (_state.value.downloadingModelId != null) return@withContext

        if (!ModelSecurity.isValidModelId(model.id) || !ModelSecurity.isValidShaHex(model.sha)) {
            throw ModelSecurityException("Некорректный идентификатор или SHA-хэш модели.")
        }
        val finalFile = ModelSecurity.safeFileInsideDir(modelsDir, model.unpackedName)
            ?: throw ModelSecurityException("Небезопасное имя файла модели.")
        if (!ModelSecurity.isAllowedDownloadUrl(model.downloadUrl)) {
            throw ModelSecurityException("Загрузка заблокирована: разрешены только HTTPS-хосты GitHub.")
        }

        _state.value = _state.value.copy(
            downloadingModelId = model.id,
            downloadProgress = 0.05f,
            lastCheckError = null,
            infoBanner = null
        )

        val tmpDir = File(context.cacheDir, "govorun-dl-${UUID.randomUUID()}").apply { mkdirs() }
        try {
            val gzFile = File(tmpDir, model.fileName)
            val unpackedFile = File(tmpDir, model.unpackedName)

            downloadWithAllowlistAndCap(
                initialUrl = model.downloadUrl,
                destFile = gzFile,
                expectedSize = model.sizeBytes
            ) { progress ->
                _state.value = _state.value.copy(downloadProgress = progress)
            }

            _state.value = _state.value.copy(downloadProgress = 0.80f)
            val actualSha = ModelSecurity.computeGitBlobSha1(gzFile)
            if (!actualSha.equals(model.sha, ignoreCase = true)) {
                throw ModelSecurityException("Проверка целостности (Git SHA-1) не пройдена — файл отклонён.")
            }

            _state.value = _state.value.copy(downloadProgress = 0.86f)
            FileInputStream(gzFile).use { input ->
                ModelSecurity.gunzipWithLimit(input, unpackedFile, ModelSecurity.MAX_UNPACKED_BYTES)
            }

            _state.value = _state.value.copy(downloadProgress = 0.93f)
            if (model.id == "silero_vad") {
                val asr = resolveModelFile("en-ru-uk")
                    ?: _state.value.installedModels.keys.firstNotNullOfOrNull { resolveModelFile(it) }
                if (asr != null) {
                    engine.validatePair(asr, unpackedFile)
                }
            } else {
                val vad = resolveVadFile()
                if (vad != null) {
                    engine.validatePair(unpackedFile, vad)
                }
            }

            val stageTarget = File(modelsDir, "${model.unpackedName}.stage-${UUID.randomUUID()}")
            unpackedFile.copyTo(stageTarget, overwrite = true)
            if (finalFile.exists()) finalFile.delete()
            if (!stageTarget.renameTo(finalFile)) {
                stageTarget.copyTo(finalFile, overwrite = true)
                stageTarget.delete()
            }

            val nextInstalled = _state.value.installedModels.toMutableMap()
            val nextVadSha = if (model.id == "silero_vad") {
                model.sha
            } else {
                nextInstalled[model.id] = InstalledModelInfo(
                    id = model.id,
                    unpackedName = model.unpackedName,
                    sha = model.sha,
                    updatedAtMs = System.currentTimeMillis(),
                    isBundled = false
                )
                _state.value.installedVadSha
            }

            _state.value = _state.value.copy(
                installedModels = nextInstalled,
                installedVadSha = nextVadSha,
                downloadingModelId = null,
                downloadProgress = 1f,
                infoBanner = "Модель «${model.id}» проверена (SHA OK) и установлена."
            )
            saveManifest()
        } catch (t: Throwable) {
            _state.value = _state.value.copy(
                downloadingModelId = null,
                downloadProgress = 0f,
                lastCheckError = t.message ?: "Ошибка установки модели"
            )
            throw t
        } finally {
            tmpDir.deleteRecursively()
        }
    }

    fun removeModel(modelId: String) {
        if (!ModelSecurity.isValidModelId(modelId)) return
        val file = ModelSecurity.safeFileInsideDir(modelsDir, "$modelId.tzf") ?: return
        file.delete()
        val next = _state.value.installedModels.toMutableMap()
        next.remove(modelId)
        _state.value = _state.value.copy(installedModels = next)
        saveManifest()
    }

    private fun downloadWithAllowlistAndCap(
        initialUrl: String,
        destFile: File,
        expectedSize: Long,
        onProgress: (Float) -> Unit
    ) {
        var currentUrl = initialUrl
        var redirects = 0
        while (true) {
            if (!ModelSecurity.isAllowedDownloadUrl(currentUrl)) {
                throw ModelSecurityException("Заблокирован переход на недоверенный адрес: $currentUrl")
            }
            val conn = (URL(currentUrl).openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = false
                connectTimeout = 20_000
                readTimeout = 120_000
                setRequestProperty("User-Agent", "Govorun-Android/1.1")
            }
            try {
                val code = conn.responseCode
                if (code in listOf(301, 302, 303, 307, 308)) {
                    val loc = conn.getHeaderField("Location")
                        ?: throw ModelSecurityException("Пустой адрес редиректа")
                    redirects++
                    if (redirects > 5) {
                        throw ModelSecurityException("Слишком много перенаправлений при загрузке")
                    }
                    currentUrl = URL(URL(currentUrl), loc).toString()
                    continue
                }
                if (code !in 200..299) {
                    throw ModelSecurityException("GitHub вернул код $code при загрузке модели")
                }

                val contentLength = conn.contentLengthLong
                if (contentLength > ModelSecurity.MAX_DOWNLOAD_BYTES) {
                    throw ModelSecurityException("Размер файла превышает лимит 150 МБ")
                }
                val total = if (contentLength > 0) contentLength else maxOf(expectedSize, 1L)
                val buf = ByteArray(65_536)
                var received = 0L
                var lastReported = 0f

                conn.inputStream.use { input ->
                    FileOutputStream(destFile).use { out ->
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            received += n
                            if (received > ModelSecurity.MAX_DOWNLOAD_BYTES) {
                                throw ModelSecurityException("Размер скачанного файла превысил 150 МБ")
                            }
                            out.write(buf, 0, n)
                            val p = (received.toFloat() / total.toFloat() * 0.78f).coerceIn(0.05f, 0.78f)
                            if (p - lastReported >= 0.02f) {
                                lastReported = p
                                onProgress(p)
                            }
                        }
                    }
                }
                return
            } finally {
                conn.disconnect()
            }
        }
    }

    private fun fetchHttpsJson(rawUrl: String): String {
        val conn = (URL(rawUrl).openConnection() as HttpURLConnection).apply {
            connectTimeout = 15_000
            readTimeout = 15_000
            setRequestProperty("User-Agent", "Govorun-Android/1.1")
            setRequestProperty("Accept", "application/vnd.github+json")
        }
        return try {
            if (conn.responseCode !in 200..299) {
                throw IllegalStateException("GitHub API вернул код ${conn.responseCode}")
            }
            conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
        } finally {
            conn.disconnect()
        }
    }

    private fun loadBuildInfo(): TinyAsrBuildInfo? = runCatching {
        context.assets.open("TinyASRBuildInfo.json").bufferedReader(Charsets.UTF_8).use {
            json.decodeFromString<TinyAsrBuildInfo>(it.readText())
        }
    }.getOrNull()

    private fun loadManifest(): LocalModelsManifest {
        if (!manifestFile.exists()) return LocalModelsManifest()
        return runCatching {
            json.decodeFromString<LocalModelsManifest>(manifestFile.readText())
        }.getOrElse { LocalModelsManifest() }
    }

    private fun saveManifest() {
        runCatching {
            val s = _state.value
            val manifest = LocalModelsManifest(
                models = s.installedModels,
                vadSha = s.installedVadSha,
                lastCheckedAtMs = s.lastCheckedAtMs
            )
            val tmp = File(modelsDir, "manifest.json.tmp")
            tmp.writeText(json.encodeToString(manifest))
            if (!tmp.renameTo(manifestFile)) {
                manifestFile.writeText(json.encodeToString(manifest))
                tmp.delete()
            }
        }
    }

    private fun scanInstalledFiles(buildInfo: TinyAsrBuildInfo? = _state.value.buildInfo) {
        val map = _state.value.installedModels.toMutableMap()
        val files = modelsDir.listFiles().orEmpty()
        val existingIds = mutableSetOf<String>()
        for (f in files) {
            if (!f.isFile || !f.name.endsWith(".tzf")) continue
            val id = f.name.removeSuffix(".tzf")
            if (!ModelSecurity.isValidModelId(id)) continue
            existingIds += id
            val prev = map[id]
            if (prev == null) {
                map[id] = InstalledModelInfo(
                    id = id,
                    unpackedName = f.name,
                    sha = if (id == "en-ru-uk") buildInfo?.bundledModelSha else null,
                    updatedAtMs = f.lastModified(),
                    isBundled = id == "en-ru-uk"
                )
            } else if (id == "en-ru-uk" && prev.isBundled && buildInfo?.bundledModelSha != null && prev.sha != buildInfo.bundledModelSha) {
                map[id] = prev.copy(sha = buildInfo.bundledModelSha)
            }
        }
        map.keys.retainAll(existingIds)
        _state.value = _state.value.copy(installedModels = map)
    }
}
