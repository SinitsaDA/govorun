package ru.sinitsada.govorun.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import ru.sinitsada.govorun.model.ReplacementRule
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.zip.GZIPOutputStream

class ModelSecurityTest {
    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun allowsOnlyGitHubHttpsHosts() {
        assertTrue(ModelSecurity.isAllowedDownloadUrl("https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/en-ru-uk.tzf.gz"))
        assertTrue(ModelSecurity.isAllowedDownloadUrl("https://github.com/dkaraush/tinyasr/raw/main/models/en-ru-uk.tzf.gz"))
        assertTrue(ModelSecurity.isAllowedDownloadUrl("https://objects.githubusercontent.com/file"))
        assertTrue(ModelSecurity.isAllowedDownloadUrl("https://release-assets.githubusercontent.com/file"))

        assertFalse(ModelSecurity.isAllowedDownloadUrl("http://raw.githubusercontent.com/file"))
        assertFalse(ModelSecurity.isAllowedDownloadUrl("https://evil.example.com/en-ru-uk.tzf.gz"))
        assertFalse(ModelSecurity.isAllowedDownloadUrl("https://github.com.evil.org/file"))
        assertFalse(ModelSecurity.isAllowedDownloadUrl("file:///etc/passwd"))

        assertTrue(isNewerSemver("v2.2.4", "2.2.2"))
        assertTrue(isNewerSemver("V2.2.4", "2.2.4-beta"))
        assertFalse(isNewerSemver("2.2.4-beta", "2.2.4"))
        assertFalse(isNewerSemver("2.foo.4", "2.2.2"))
        assertTrue(ModelSecurity.isValidVersionName("2.2.4"))
        assertFalse(ModelSecurity.isValidVersionName("../2.2.4"))
        assertEquals(
            "b".repeat(64),
            ModelSecurity.parseExpectedSha256("${"b".repeat(64)}  Govorun-android-arm64.apk\n", "Govorun-android-arm64.apk")
        )
    }

    @Test
    fun validatesModelIdsStrictly() {
        assertTrue(ModelSecurity.isValidModelId("en-ru-uk"))
        assertTrue(ModelSecurity.isValidModelId("silero_vad"))
        assertTrue(ModelSecurity.isValidModelId("zh"))

        assertFalse(ModelSecurity.isValidModelId(""))
        assertFalse(ModelSecurity.isValidModelId("../evil"))
        assertFalse(ModelSecurity.isValidModelId("en/ru"))
        assertFalse(ModelSecurity.isValidModelId("EN-RU"))
        assertFalse(ModelSecurity.isValidModelId("-leading"))
    }

    @Test
    fun rejectsPathTraversalOutsideModelsDir() {
        val root = tempFolder.newFolder("models")
        assertNotNull(ModelSecurity.safeFileInsideDir(root, "en-ru-uk.tzf"))
        assertNull(ModelSecurity.safeFileInsideDir(root, "../settings.json"))
        assertNull(ModelSecurity.safeFileInsideDir(root, "sub/file.tzf"))
        assertNull(ModelSecurity.safeFileInsideDir(root, "..\\evil.tzf"))
    }

    @Test
    fun computesExactGitBlobSha1() {
        val file = tempFolder.newFile("hello.txt")
        file.writeText("hello\n", Charsets.UTF_8)
        // `printf "hello\n" | git hash-object --stdin` == ce013625030ba8dba906f756967f9e9ca394464a
        assertEquals("ce013625030ba8dba906f756967f9e9ca394464a", ModelSecurity.computeGitBlobSha1(file))
    }

    @Test(expected = ModelSecurityException::class)
    fun blocksGzipBombExceedingLimit() {
        val raw = ByteArray(1024 * 64) { 0x41 }
        val bos = ByteArrayOutputStream()
        GZIPOutputStream(bos).use { it.write(raw) }

        val dest = File(tempFolder.root, "out.bin")
        ModelSecurity.gunzipWithLimit(
            input = ByteArrayInputStream(bos.toByteArray()),
            destFile = dest,
            maxBytes = 1024L
        )
    }

    @Test
    fun textProcessorAppliesReplacementsAndSpace() {
        val rules = listOf(
            ReplacementRule(from = "гитеа", to = "Gitea", caseInsensitive = true, enabled = true),
            ReplacementRule(from = "юнифай", to = "UniFi", caseInsensitive = true, enabled = false)
        )
        val out = TextProcessor.apply("  Открой ГИТЕА и юнифай. ", rules, appendTrailingSpace = true)
        assertEquals("Открой Gitea и юнифай. ", out)

        val noSpace = TextProcessor.apply("Привет!", rules, appendTrailingSpace = false)
        assertEquals("Привет!", noSpace)
    }
}
