package ru.sinitsada.govorun.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import ru.sinitsada.govorun.BuildConfig
import ru.sinitsada.govorun.asr.TinyAsrEngine
import ru.sinitsada.govorun.model.InstalledModelInfo
import ru.sinitsada.govorun.model.LocalModelsManifest
import ru.sinitsada.govorun.model.RemoteTinyAsrModel
import ru.sinitsada.govorun.model.TinyAsrBuildInfo
import java.io.ByteArrayOutputStream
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
    val apkUrl: String?,
    val apkName: String? = null,
    val shaSumsUrl: String? = null
)

fun isNewerSemver(remote: String, current: String): Boolean {
    fun parseParts(s: String): Pair<List<Int>, String?>? {
        val clean = s.trim().removePrefix("v").removePrefix("V")
        if (clean.isEmpty()) return null
        val dashIdx = clean.indexOf('-')
        val core = if (dashIdx >= 0) clean.substring(0, dashIdx) else clean
        val pre = if (dashIdx >= 0) clean.substring(dashIdx + 1).ifBlank { null } else null
        val segments = core.split(".")
        val nums = ArrayList<Int>(segments.size)
        for (seg in segments) {
            val n = seg.toIntOrNull() ?: return null
            nums.add(n)
        }
        return nums to pre
    }
    val rParsed = parseParts(remote) ?: return false
    val cParsed = parseParts(current) ?: return false
    val (r, rPre) = rParsed
    val (c, cPre) = cParsed
    val len = maxOf(r.size, c.size)
    for (i in 0 until len) {
        val rv = r.getOrElse(i) { 0 }
        val cv = c.getOrElse(i) { 0 }
        if (rv != cv) return rv > cv
    }
    if (rPre == null && cPre != null) return true
    return false
}

data class ModelsUiState(
    val remoteModels: List<RemoteTinyAsrModel> = emptyList(),
    val remoteVad: RemoteTinyAsrModel? = null,
    val installedModels: Map<String, InstalledModelInfo> = emptyMap(),
    val installedVadSha: String? = null,
    val installedVadIsBundled: Boolean = true,
    val latestAppRelease: RemoteAppRelease? = null,
    val currentAppVersion: String = BuildConfig.VERSION_NAME,
    val buildInfo: TinyAsrBuildInfo? = null,
    val isChecking: Boolean = false,
    val downloadingModelId: String? = null,
    val downloadProgress: Float = 0f,
    val isDownloadingAppUpdate: Boolean = false,
    val appUpdateProgress: Float = 0f,
    val appUpdateStatus: String? = null,
    val appUpdateError: String? = null,
    val lastCheckError: String? = null,
    val infoBanner: String? = null,
    val lastCheckedAtMs: Long? = null
) {
    val hasAppUpdate: Boolean
        get() = latestAppRelease?.let { isNewerSemver(it.version, currentAppVersion) } == true

    fun hasUpdate(modelId: String): Boolean {
        val remote = remoteModels.firstOrNull { it.id == modelId } ?: return false
        val localSha = installedModels[modelId]?.sha.orEmpty()
        return localSha.isNotEmpty() && !remote.sha.equals(localSha, ignoreCase = true)
    }

    val hasVadUpdate: Boolean
        get() {
            val remote = remoteVad ?: return false
            val localSha = installedVadSha.orEmpty()
            return localSha.isNotEmpty() && !remote.sha.equals(localSha, ignoreCase = true)
        }

    val hasModelOrVadUpdate: Boolean
        get() = hasVadUpdate || installedModels.keys.any { hasUpdate(it) }

    val hasAnyUpdate: Boolean
        get() = hasAppUpdate || hasModelOrVadUpdate
}

class ModelManager(private val context: Context) {
    private val json = Json {
        ignoreUnknownKeys = true
        prettyPrint = true
        encodeDefaults = true
    }

    private val manifestLock = Any()
    val modelsDir: File = File(context.filesDir, "models").apply { mkdirs() }
    private val manifestFile = File(modelsDir, "manifest.json")

    private val _state = MutableStateFlow(ModelsUiState())
    val state: StateFlow<ModelsUiState> = _state.asStateFlow()

    @Volatile
    private var pendingInstallApk: File? = null

    init {
        val buildInfo = loadBuildInfo()
        val manifest = loadManifest()
        val appVer = runCatching {
            context.packageManager.getPackageInfo(context.packageName, 0).versionName
        }.getOrNull().orEmpty().ifBlank { BuildConfig.VERSION_NAME }

        val cachedRelease = if (
            !manifest.cachedAppReleaseTag.isNullOrBlank() &&
            !manifest.cachedAppReleaseVersion.isNullOrBlank() &&
            !manifest.cachedAppReleaseHtmlUrl.isNullOrBlank() &&
            ModelSecurity.isValidVersionName(manifest.cachedAppReleaseVersion) &&
            isNewerSemver(manifest.cachedAppReleaseVersion, appVer)
        ) {
            RemoteAppRelease(
                tag = manifest.cachedAppReleaseTag,
                version = manifest.cachedAppReleaseVersion,
                htmlUrl = manifest.cachedAppReleaseHtmlUrl,
                apkUrl = manifest.cachedAppReleaseApkUrl,
                apkName = manifest.cachedAppReleaseApkName,
                shaSumsUrl = manifest.cachedAppReleaseShaSumsUrl
            )
        } else {
            null
        }

        _state.value = _state.value.copy(
            buildInfo = buildInfo,
            currentAppVersion = appVer,
            installedModels = manifest.models.filterKeys { ModelSecurity.isValidModelId(it) },
            installedVadSha = manifest.vadSha ?: buildInfo?.bundledVadSha,
            installedVadIsBundled = manifest.vadIsBundled,
            remoteModels = manifest.cachedRemoteModels,
            remoteVad = manifest.cachedRemoteVad,
            latestAppRelease = cachedRelease,
            lastCheckedAtMs = manifest.lastCheckedAtMs
        )
        scanInstalledFiles()
        cleanupOldUpdateApks()
    }

    private fun cleanupOldUpdateApks(keep: File? = null) {
        runCatching {
            val updatesDir = File(context.cacheDir, "updates")
            if (!updatesDir.exists()) return
            updatesDir.listFiles()?.forEach { f ->
                if (f.isFile && (keep == null || f.canonicalPath != keep.canonicalPath)) {
                    f.delete()
                }
            }
        }
    }

    suspend fun ensureBundledModelsExtracted() = withContext(Dispatchers.IO) {
        val buildInfo = _state.value.buildInfo
        val bundledSpecs = listOf(
            "en-ru-uk" to "en-ru-uk.tzf",
            "silero_vad" to "silero_vad.onnx"
        )
        for ((id, targetName) in bundledSpecs) {
            val target = ModelSecurity.safeFileInsideDir(modelsDir, targetName) ?: continue
            val bundledSha = if (id == "en-ru-uk") buildInfo?.bundledModelSha else buildInfo?.bundledVadSha
            val prevSha = if (id == "en-ru-uk") {
                val entry = _state.value.installedModels[id]
                if (entry?.isBundled == false) null else entry?.sha
            } else {
                _state.value.installedVadSha
            }
            val shouldExtract = !target.exists() || target.length() <= 1024L || (
                id == "en-ru-uk" &&
                    _state.value.installedModels[id]?.isBundled != false &&
                    !bundledSha.isNullOrBlank() &&
                    !bundledSha.equals(_state.value.installedModels[id]?.sha, ignoreCase = true)
                ) || (
                id == "silero_vad" &&
                    _state.value.installedVadIsBundled &&
                    !bundledSha.isNullOrBlank() &&
                    !bundledSha.equals(_state.value.installedVadSha, ignoreCase = true)
                )

            if (!shouldExtract) continue

            val tmp = File(modelsDir, "$targetName.tmp-${UUID.randomUUID()}")
            try {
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
                    if (!tmp.renameTo(target)) {
                        tmp.copyTo(target, overwrite = true)
                        tmp.delete()
                    }
                    synchronized(manifestLock) {
                        if (id == "en-ru-uk") {
                            val next = _state.value.installedModels.toMutableMap()
                            next[id] = InstalledModelInfo(
                                id = id,
                                unpackedName = targetName,
                                sha = bundledSha,
                                updatedAtMs = System.currentTimeMillis(),
                                isBundled = true
                            )
                            _state.value = _state.value.copy(installedModels = next)
                        } else if (!bundledSha.isNullOrBlank()) {
                            _state.value = _state.value.copy(
                                installedVadSha = bundledSha,
                                installedVadIsBundled = true
                            )
                        }
                    }
                }
            } finally {
                if (tmp.exists()) tmp.delete()
            }
        }
        scanInstalledFiles()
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

    suspend fun checkForUpdates(offlineMode: Boolean = false) = withContext(Dispatchers.IO) {
        if (offlineMode) {
            _state.value = _state.value.copy(
                infoBanner = "Режим «Полностью офлайн» включён — проверка отключена.",
                lastCheckError = null
            )
            return@withContext
        }
        if (_state.value.isChecking) return@withContext
        _state.value = _state.value.copy(
            isChecking = true,
            lastCheckError = null,
            infoBanner = null
        )
        try {
            // Pin model catalog to the ABI v9 commit compiled into this APK (never poll ABI v10 HEAD)
            val pinnedCommit = _state.value.buildInfo?.tinyasrCommit
                ?.takeIf { it.length >= 7 && it != "unknown" }
                ?: ModelSecurity.PINNED_TINYASR_COMMIT
            val modelsBody = fetchHttpsText(
                "https://api.github.com/repos/dkaraush/tinyasr/contents/models?ref=$pinnedCommit"
            )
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

            // Support BOTH android-v* and unified v* release tags across up to 50 releases
            val appRelease = runCatching {
                val relBody = fetchHttpsText("https://api.github.com/repos/SinitsaDA/govorun/releases?per_page=50")
                val releases = json.decodeFromString<List<GitHubReleaseItem>>(relBody)
                releases
                    .filter { !it.draft && !it.prerelease }
                    .mapNotNull { r ->
                        val ver = when {
                            r.tagName.startsWith("android-v") -> r.tagName.removePrefix("android-v")
                            r.tagName.startsWith("v") -> r.tagName.removePrefix("v")
                            else -> return@mapNotNull null
                        }
                        if (!ModelSecurity.isValidVersionName(ver)) return@mapNotNull null
                        if (!ModelSecurity.isAllowedDownloadUrl(r.htmlUrl)) return@mapNotNull null
                        val apk = r.assets
                            .firstOrNull { it.name.endsWith("-arm64.apk") }
                            ?: r.assets.firstOrNull { it.name.endsWith(".apk") }
                            ?: return@mapNotNull null
                        val apkUrl = apk.browserDownloadUrl.takeIf { ModelSecurity.isAllowedDownloadUrl(it) }
                            ?: return@mapNotNull null
                        val shaUrl = r.assets
                            .firstOrNull { it.name.equals("SHA256SUMS.txt", ignoreCase = true) }
                            ?.browserDownloadUrl
                            ?.takeIf { ModelSecurity.isAllowedDownloadUrl(it) }
                        RemoteAppRelease(
                            tag = r.tagName,
                            version = ver,
                            htmlUrl = r.htmlUrl,
                            apkUrl = apkUrl,
                            apkName = apk.name,
                            shaSumsUrl = shaUrl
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
                latestAppRelease = appRelease ?: _state.value.latestAppRelease,
                isChecking = false,
                lastCheckedAtMs = System.currentTimeMillis()
            )
            val banner = when {
                next.hasAppUpdate -> "Доступна новая версия Говоруна v${next.latestAppRelease?.version}!"
                next.hasModelOrVadUpdate -> "Найдены обновления языков!"
                else -> "Установлены актуальные версии приложения и языков (${parsedModels.size} в каталоге, ABI v9)."
            }
            _state.value = next.copy(infoBanner = banner)
            saveManifest()
        } catch (t: Throwable) {
            if (t is CancellationException) throw t
            _state.value = _state.value.copy(
                isChecking = false,
                lastCheckError = t.message ?: "Не удалось проверить каталог моделей на GitHub."
            )
        }
    }

    suspend fun downloadAndInstallAppUpdate(
        release: RemoteAppRelease,
        offlineMode: Boolean
    ): Result<Unit> = withContext(Dispatchers.IO) {
        if (offlineMode) {
            return@withContext Result.failure(IllegalStateException("Отключите режим «Полностью офлайн»."))
        }
        if (_state.value.isDownloadingAppUpdate) {
            return@withContext Result.failure(IllegalStateException("Загрузка обновления уже идёт."))
        }
        val apkUrl = release.apkUrl?.takeIf { ModelSecurity.isAllowedDownloadUrl(it) }
            ?: return@withContext Result.failure(ModelSecurityException("Недоверенный или отсутствующий адрес APK."))
        val apkName = release.apkName
            ?: return@withContext Result.failure(ModelSecurityException("Не указано имя файла APK."))
        if (!ModelSecurity.isValidVersionName(release.version)) {
            return@withContext Result.failure(ModelSecurityException("Некорректный номер версии обновления."))
        }
        val shaUrl = release.shaSumsUrl?.takeIf { ModelSecurity.isAllowedDownloadUrl(it) }
            ?: return@withContext Result.failure(
                ModelSecurityException("В релизе отсутствует SHA256SUMS.txt — установка отменена из соображений безопасности.")
            )

        _state.value = _state.value.copy(
            isDownloadingAppUpdate = true,
            appUpdateProgress = 0f,
            appUpdateStatus = "Скачивание Говорун v${release.version}…",
            appUpdateError = null
        )

        val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
        val apkFile = File(updatesDir, "govorun-${release.version}.apk")
        val tmpFile = File(updatesDir, "govorun-${release.version}.apk.part")

        try {
            val sumsText = fetchHttpsText(shaUrl)
            val expectedSha = ModelSecurity.parseExpectedSha256(sumsText, apkName)
                ?: throw ModelSecurityException("Не найдена контрольная сумма SHA-256 для $apkName.")

            downloadWithAllowlistAndCap(
                initialUrl = apkUrl,
                destFile = tmpFile,
                expectedSize = 0L,
                maxBytes = ModelSecurity.MAX_APK_BYTES,
                progressScale = 1.0f
            ) { progress ->
                _state.value = _state.value.copy(appUpdateProgress = progress)
            }

            _state.value = _state.value.copy(appUpdateStatus = "Проверка подписи файла (SHA-256)…")
            val actualSha = ModelSecurity.sha256Hex(tmpFile)
            if (!actualSha.equals(expectedSha, ignoreCase = true)) {
                throw ModelSecurityException("Контрольная сумма APK не совпала. Установка отменена.")
            }

            if (!tmpFile.renameTo(apkFile)) {
                if (apkFile.exists()) apkFile.delete()
                tmpFile.copyTo(apkFile, overwrite = true)
                tmpFile.delete()
            }
            cleanupOldUpdateApks(keep = apkFile)

            val openedSettings = withContext(Dispatchers.Main) {
                launchApkInstaller(apkFile)
            }

            _state.value = _state.value.copy(
                isDownloadingAppUpdate = false,
                appUpdateProgress = 1f,
                appUpdateStatus = if (openedSettings) {
                    "Разрешите «Установка неизвестных приложений» и вернитесь в Говорун — установщик откроется сам."
                } else {
                    "Открыт установщик v${release.version}"
                }
            )
            Result.success(Unit)
        } catch (t: Throwable) {
            if (t is CancellationException) throw t
            if (tmpFile.exists()) tmpFile.delete()
            _state.value = _state.value.copy(
                isDownloadingAppUpdate = false,
                appUpdateProgress = 0f,
                appUpdateError = t.message ?: "Ошибка скачивания обновления"
            )
            Result.failure(t)
        }
    }

    fun retryPendingInstallIfPermitted() {
        val apk = pendingInstallApk ?: return
        if (!apk.exists()) {
            pendingInstallApk = null
            return
        }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O ||
            context.packageManager.canRequestPackageInstalls()
        ) {
            pendingInstallApk = null
            launchApkInstaller(apk)
            _state.value = _state.value.copy(appUpdateStatus = "Открыт установщик обновления.")
        }
    }

    private fun launchApkInstaller(apkFile: File): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            !context.packageManager.canRequestPackageInstalls()
        ) {
            pendingInstallApk = apkFile
            val settingsIntent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${context.packageName}")
            ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(settingsIntent)
            return true
        }
        pendingInstallApk = null
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            apkFile
        )
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
        return false
    }

    suspend fun downloadAndInstall(
        model: RemoteTinyAsrModel,
        engine: TinyAsrEngine,
        offlineMode: Boolean = false
    ) = withContext(Dispatchers.IO) {
        if (offlineMode) {
            throw IllegalStateException("Отключите режим «Полностью офлайн».")
        }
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
        val stageTarget = File(modelsDir, "${model.unpackedName}.stage-${UUID.randomUUID()}")
        try {
            val gzFile = File(tmpDir, model.fileName)
            val unpackedFile = File(tmpDir, model.unpackedName)

            downloadWithAllowlistAndCap(
                initialUrl = model.downloadUrl,
                destFile = gzFile,
                expectedSize = model.sizeBytes,
                maxBytes = ModelSecurity.MAX_DOWNLOAD_BYTES,
                progressScale = 0.78f
            ) { progress ->
                _state.value = _state.value.copy(downloadProgress = progress.coerceAtLeast(0.05f))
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

            unpackedFile.copyTo(stageTarget, overwrite = true)
            if (!stageTarget.renameTo(finalFile)) {
                if (finalFile.exists()) finalFile.delete()
                stageTarget.copyTo(finalFile, overwrite = true)
                stageTarget.delete()
            }

            synchronized(manifestLock) {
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
                val nextVadBundled = if (model.id == "silero_vad") false else _state.value.installedVadIsBundled

                _state.value = _state.value.copy(
                    installedModels = nextInstalled,
                    installedVadSha = nextVadSha,
                    installedVadIsBundled = nextVadBundled,
                    downloadingModelId = null,
                    downloadProgress = 1f,
                    infoBanner = "Модель «${model.id}» проверена (SHA OK) и установлена."
                )
            }
            saveManifest()
        } catch (t: Throwable) {
            if (t is CancellationException) throw t
            _state.value = _state.value.copy(
                downloadingModelId = null,
                downloadProgress = 0f,
                lastCheckError = t.message ?: "Ошибка установки модели"
            )
            throw t
        } finally {
            if (stageTarget.exists()) stageTarget.delete()
            tmpDir.deleteRecursively()
        }
    }

    fun removeModel(modelId: String) {
        if (!ModelSecurity.isValidModelId(modelId)) return
        val file = ModelSecurity.safeFileInsideDir(modelsDir, "$modelId.tzf") ?: return
        file.delete()
        synchronized(manifestLock) {
            val next = _state.value.installedModels.toMutableMap()
            next.remove(modelId)
            _state.value = _state.value.copy(installedModels = next)
        }
        saveManifest()
    }

    private fun downloadWithAllowlistAndCap(
        initialUrl: String,
        destFile: File,
        expectedSize: Long,
        maxBytes: Long,
        progressScale: Float,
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
                setRequestProperty("User-Agent", "Govorun-Android/${BuildConfig.VERSION_NAME}")
            }
            try {
                val code = conn.responseCode
                if (code in listOf(301, 302, 303, 307, 308)) {
                    val loc = conn.getHeaderField("Location")
                        ?: throw ModelSecurityException("Пустой адрес редиректа")
                    redirects++
                    if (redirects > 6) {
                        throw ModelSecurityException("Слишком много перенаправлений при загрузке")
                    }
                    currentUrl = URL(URL(currentUrl), loc).toString()
                    continue
                }
                if (code !in 200..299) {
                    throw ModelSecurityException("GitHub вернул код $code при загрузке файла")
                }

                val contentLength = conn.contentLengthLong
                if (contentLength > maxBytes) {
                    throw ModelSecurityException("Размер файла превышает лимит безопасности.")
                }
                val total = if (contentLength > 0) contentLength else expectedSize
                if (total <= 0L) onProgress(-1f)
                val buf = ByteArray(65_536)
                var received = 0L
                var lastReported = 0f

                conn.inputStream.use { input ->
                    FileOutputStream(destFile).use { out ->
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            received += n
                            if (received > maxBytes) {
                                throw ModelSecurityException("Размер скачанного файла превысил лимит безопасности.")
                            }
                            out.write(buf, 0, n)
                            if (total > 0L) {
                                val p = (received.toFloat() / total.toFloat() * progressScale).coerceIn(0f, progressScale)
                                if (p - lastReported >= 0.02f || received == total) {
                                    lastReported = p
                                    onProgress(p)
                                }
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

    private fun fetchHttpsText(rawUrl: String): String {
        var currentUrl = rawUrl
        var redirects = 0
        while (redirects < 6) {
            if (!ModelSecurity.isAllowedDownloadUrl(currentUrl)) {
                throw ModelSecurityException("Заблокирован переход на недоверенный адрес: $currentUrl")
            }
            val conn = (URL(currentUrl).openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = false
                connectTimeout = 15_000
                readTimeout = 20_000
                setRequestProperty("User-Agent", "Govorun-Android/${BuildConfig.VERSION_NAME}")
                setRequestProperty("Accept", "application/vnd.github+json")
            }
            try {
                val code = conn.responseCode
                if (code in listOf(301, 302, 303, 307, 308)) {
                    val loc = conn.getHeaderField("Location")
                        ?: throw ModelSecurityException("Пустой адрес редиректа")
                    currentUrl = URL(URL(currentUrl), loc).toString()
                    redirects++
                    continue
                }
                if (code !in 200..299) {
                    throw IllegalStateException("GitHub API вернул код $code")
                }
                val out = ByteArrayOutputStream()
                val buf = ByteArray(8192)
                var total = 0
                conn.inputStream.use { input ->
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        total += n
                        if (total > ModelSecurity.MAX_TEXT_BYTES) {
                            throw ModelSecurityException("Ответ GitHub превышает лимит безопасности.")
                        }
                        out.write(buf, 0, n)
                    }
                }
                return out.toString(Charsets.UTF_8.name())
            } finally {
                conn.disconnect()
            }
        }
        throw IllegalStateException("Слишком много перенаправлений при запросе GitHub")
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
        synchronized(manifestLock) {
            runCatching {
                val s = _state.value
                val rel = s.latestAppRelease
                val manifest = LocalModelsManifest(
                    models = s.installedModels,
                    vadSha = s.installedVadSha,
                    vadIsBundled = s.installedVadIsBundled,
                    lastCheckedAtMs = s.lastCheckedAtMs,
                    cachedRemoteModels = s.remoteModels,
                    cachedRemoteVad = s.remoteVad,
                    cachedAppReleaseTag = rel?.tag,
                    cachedAppReleaseVersion = rel?.version,
                    cachedAppReleaseHtmlUrl = rel?.htmlUrl,
                    cachedAppReleaseApkUrl = rel?.apkUrl,
                    cachedAppReleaseApkName = rel?.apkName,
                    cachedAppReleaseShaSumsUrl = rel?.shaSumsUrl
                )
                val tmp = File(modelsDir, "manifest.json.tmp")
                tmp.writeText(json.encodeToString(manifest))
                if (!tmp.renameTo(manifestFile)) {
                    manifestFile.writeText(json.encodeToString(manifest))
                    tmp.delete()
                }
            }
        }
    }

    private fun scanInstalledFiles() {
        synchronized(manifestLock) {
            val map = _state.value.installedModels.toMutableMap()
            val files = modelsDir.listFiles().orEmpty()
            val existingIds = mutableSetOf<String>()
            for (f in files) {
                if (!f.isFile || !f.name.endsWith(".tzf")) continue
                val id = f.name.removeSuffix(".tzf")
                if (!ModelSecurity.isValidModelId(id)) continue
                existingIds += id
                if (map[id] == null) {
                    map[id] = InstalledModelInfo(
                        id = id,
                        unpackedName = f.name,
                        sha = null,
                        updatedAtMs = f.lastModified(),
                        isBundled = id == "en-ru-uk"
                    )
                }
            }
            map.keys.retainAll(existingIds)
            _state.value = _state.value.copy(installedModels = map)
        }
    }
}
