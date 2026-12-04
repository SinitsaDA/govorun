package ru.sinitsada.govorun.data

import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.InputStream
import java.net.URI
import java.security.MessageDigest
import java.util.zip.GZIPInputStream

class ModelSecurityException(message: String) : Exception(message)

object ModelSecurity {
    val ALLOWED_DOWNLOAD_HOSTS: Set<String> = setOf(
        "raw.githubusercontent.com",
        "github.com",
        "objects.githubusercontent.com"
    )

    const val MAX_DOWNLOAD_BYTES: Long = 150L * 1024L * 1024L // 150 MB cap for .gz download
    const val MAX_UNPACKED_BYTES: Long = 220L * 1024L * 1024L // 220 MB cap against gzip bombs

    private val MODEL_ID_REGEX = Regex("^[a-z0-9][a-z0-9_-]*$")
    private val SHA1_HEX_REGEX = Regex("^[0-9a-fA-F]{40}$")

    fun isAllowedDownloadUrl(rawUrl: String): Boolean {
        val uri = runCatching { URI(rawUrl) }.getOrNull() ?: return false
        val scheme = uri.scheme?.lowercase() ?: return false
        val host = uri.host?.lowercase() ?: return false
        return scheme == "https" && ALLOWED_DOWNLOAD_HOSTS.contains(host)
    }

    fun isValidModelId(id: String): Boolean {
        if (id.isEmpty() || id.length > 48) return false
        return MODEL_ID_REGEX.matches(id)
    }

    fun isValidShaHex(sha: String): Boolean {
        if (sha.length != 40) return false
        return SHA1_HEX_REGEX.matches(sha)
    }

    fun safeFileInsideDir(rootDir: File, fileName: String): File? {
        if (fileName.isEmpty() || fileName.contains('/') || fileName.contains('\\') || fileName.contains("..")) {
            return null
        }
        val rootCanonical = rootDir.canonicalFile
        val candidate = File(rootCanonical, fileName).canonicalFile
        val rootPath = rootCanonical.path.let { if (it.endsWith(File.separator)) it else it + File.separator }
        if (!candidate.path.startsWith(rootPath)) {
            return null
        }
        return candidate
    }

    fun computeGitBlobSha1(file: File): String {
        val digest = MessageDigest.getInstance("SHA-1")
        val header = "blob ${file.length()}\u0000".toByteArray(Charsets.UTF_8)
        digest.update(header)

        val buf = ByteArray(65_536)
        FileInputStream(file).use { input ->
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                digest.update(buf, 0, n)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    fun gunzipWithLimit(input: InputStream, destFile: File, maxBytes: Long = MAX_UNPACKED_BYTES) {
        val buf = ByteArray(65_536)
        var total = 0L
        GZIPInputStream(input).use { gzip ->
            FileOutputStream(destFile).use { out ->
                while (true) {
                    val n = gzip.read(buf)
                    if (n <= 0) break
                    total += n
                    if (total > maxBytes) {
                        throw ModelSecurityException(
                            "Размер распакованного файла превышает лимит безопасности (${maxBytes / (1024 * 1024)} МБ)."
                        )
                    }
                    out.write(buf, 0, n)
                }
            }
        }
    }
}
