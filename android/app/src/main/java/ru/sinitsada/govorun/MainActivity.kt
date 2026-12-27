package ru.sinitsada.govorun

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CloudDownload
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import ru.sinitsada.govorun.asr.EngineState
import ru.sinitsada.govorun.audio.AudioFileDecoder
import ru.sinitsada.govorun.audio.AudioRecorder
import ru.sinitsada.govorun.data.ProsodyAnalyzer
import ru.sinitsada.govorun.data.SpeakerBaseline
import ru.sinitsada.govorun.data.TextProcessor
import ru.sinitsada.govorun.model.DictationProfile
import ru.sinitsada.govorun.model.DictationRecord
import ru.sinitsada.govorun.model.ReplacementRule
import ru.sinitsada.govorun.model.SetupMode
import ru.sinitsada.govorun.overlay.GovorunAccessibilityService
import ru.sinitsada.govorun.ui.screens.HistoryScreen
import ru.sinitsada.govorun.ui.screens.HomeScreen
import ru.sinitsada.govorun.ui.screens.ModelsScreen
import ru.sinitsada.govorun.ui.screens.SettingsScreen
import ru.sinitsada.govorun.ui.theme.GovorunTheme

class MainActivity : ComponentActivity() {
    private val app: GovorunApp
        get() = application as GovorunApp

    private val testRecorder = AudioRecorder()
    private val hasMicPermission = MutableStateFlow(false)
    private val isFloatingEnabled = MutableStateFlow(false)
    private val isImeEnabled = MutableStateFlow(false)
    private val isImeSelected = MutableStateFlow(false)
    private val isProcessingTest = MutableStateFlow(false)
    private val testStatus = MutableStateFlow<String?>(null)

    // v2.0.0: Audio file transcription, self-check, local AI test
    private val isTranscribingFile = MutableStateFlow(false)
    private val fileTranscribeName = MutableStateFlow<String?>(null)
    private val fileTranscribeResult = MutableStateFlow("")
    private val fileTranscribeError = MutableStateFlow<String?>(null)
    private val selfCheckReport = MutableStateFlow<List<String>>(emptyList())
    private val isTestingLocalAi = MutableStateFlow(false)
    private val localAiTestStatus = MutableStateFlow<String?>(null)
    private val localAiTestOk = MutableStateFlow(false)

    private val audioFilePickerLauncher = registerForActivityResult(
        ActivityResultContracts.GetContent()
    ) { uri: Uri? ->
        if (uri != null) {
            transcribeSharedOrPickedAudio(uri)
        }
    }

    private val micPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted ->
        hasMicPermission.value = granted
        if (!granted) {
            Toast.makeText(this, "Разрешите микрофон в настройках Android", Toast.LENGTH_LONG).show()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        refreshSystemStatus()
        handleIncomingAudioIntent(intent)

        setContent {
            GovorunTheme {
                val settings by app.settingsRepository.settings.collectAsState()
                val history by app.settingsRepository.history.collectAsState()
                val engineState by app.engine.state.collectAsState()
                val modelsState by app.modelManager.state.collectAsState()
                val micOk by hasMicPermission.collectAsState()
                val floatingOk by isFloatingEnabled.collectAsState()
                val imeEnabled by isImeEnabled.collectAsState()
                val imeSelected by isImeSelected.collectAsState()
                val isRecTest by testRecorder.isRecording.collectAsState()
                val testLevel by testRecorder.level.collectAsState()
                val procTest by isProcessingTest.collectAsState()
                val statusMsg by testStatus.collectAsState()
                val fileBusy by isTranscribingFile.collectAsState()
                val fileName by fileTranscribeName.collectAsState()
                val fileResult by fileTranscribeResult.collectAsState()
                val fileErr by fileTranscribeError.collectAsState()
                val selfCheck by selfCheckReport.collectAsState()
                val testingAi by isTestingLocalAi.collectAsState()
                val aiMsg by localAiTestStatus.collectAsState()
                val aiOk by localAiTestOk.collectAsState()

                var selectedTab by rememberSaveable { mutableIntStateOf(0) }
                var testText by rememberSaveable { mutableStateOf("") }

                val availableLangs = (engineState as? EngineState.Ready)?.languages.orEmpty()

                Scaffold(
                    modifier = Modifier.fillMaxSize(),
                    bottomBar = {
                        NavigationBar {
                            NavigationBarItem(
                                selected = selectedTab == 0,
                                onClick = { selectedTab = 0 },
                                icon = { Icon(Icons.Rounded.Mic, contentDescription = null) },
                                label = { Text("Старт") }
                            )
                            NavigationBarItem(
                                selected = selectedTab == 1,
                                onClick = { selectedTab = 1 },
                                icon = { Icon(Icons.Rounded.Tune, contentDescription = null) },
                                label = { Text("Настройки") }
                            )
                            NavigationBarItem(
                                selected = selectedTab == 2,
                                onClick = { selectedTab = 2 },
                                icon = {
                                    BadgedBox(
                                        badge = {
                                            if (modelsState.hasAnyUpdate) {
                                                Badge()
                                            }
                                        }
                                    ) {
                                        Icon(Icons.Rounded.CloudDownload, contentDescription = null)
                                    }
                                },
                                label = { Text("Модели") }
                            )
                            NavigationBarItem(
                                selected = selectedTab == 3,
                                onClick = { selectedTab = 3 },
                                icon = { Icon(Icons.Rounded.History, contentDescription = null) },
                                label = { Text("История") }
                            )
                        }
                    }
                ) { innerPadding ->
                    Box(modifier = Modifier.padding(innerPadding)) {
                        when (selectedTab) {
                            0 -> HomeScreen(
                                engineState = engineState,
                                libraryVersion = app.engine.libraryVersion,
                                hasMicPermission = micOk,
                                isFloatingEnabled = floatingOk,
                                isImeEnabled = imeEnabled,
                                isImeSelected = imeSelected,
                                onboardingCompleted = settings.onboardingCompleted,
                                preferredSetupMode = settings.preferredSetupMode,
                                animationStyle = settings.animationStyle,
                                testText = testText,
                                onTestTextChange = { testText = it },
                                isRecordingTest = isRecTest,
                                isProcessingTest = procTest,
                                testLevel = testLevel,
                                testStatus = statusMsg,
                                isTranscribingFile = fileBusy,
                                fileTranscribeName = fileName,
                                fileTranscribeResult = fileResult,
                                fileTranscribeError = fileErr,
                                selfCheckReport = selfCheck,
                                onSelectSetupMode = { mode ->
                                    app.settingsRepository.updateSettings { it.copy(preferredSetupMode = mode) }
                                },
                                onCompleteOnboarding = {
                                    app.settingsRepository.updateSettings { it.copy(onboardingCompleted = true) }
                                },
                                onReopenOnboarding = {
                                    app.settingsRepository.updateSettings {
                                        it.copy(onboardingCompleted = false, preferredSetupMode = SetupMode.UNDECIDED)
                                    }
                                },
                                onPickAudioFile = {
                                    audioFilePickerLauncher.launch("audio/*")
                                },
                                onCopyFileResult = { text ->
                                    val cm = getSystemService(CLIPBOARD_SERVICE) as? ClipboardManager
                                    cm?.setPrimaryClip(ClipData.newPlainText("Govorun Audio", text))
                                    Toast.makeText(this@MainActivity, "Расшифровка скопирована", Toast.LENGTH_SHORT).show()
                                },
                                onRunSelfCheck = { runSelfCheck() },
                                onRequestMicPermission = {
                                    micPermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
                                },
                                onOpenAppInfo = {
                                    startActivity(
                                        Intent(
                                            Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                            Uri.fromParts("package", packageName, null)
                                        )
                                    )
                                },
                                onOpenAccessibilitySettings = {
                                    startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))
                                },
                                onOpenImeSettings = {
                                    startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
                                },
                                onShowImePicker = {
                                    val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
                                    imm?.showInputMethodPicker()
                                },
                                onToggleTestRecording = {
                                    toggleTestDictation(
                                        onAppendText = { piece -> testText += piece }
                                    )
                                }
                            )

                            1 -> SettingsScreen(
                                settings = settings,
                                availableLanguages = availableLangs,
                                isTestingLocalAi = testingAi,
                                localAiTestStatus = aiMsg,
                                localAiTestOk = aiOk,
                                onTestLocalAi = { testLocalAi() },
                                onUpdateSettings = { transform ->
                                    app.settingsRepository.updateSettings(transform)
                                },
                                onExportDictionary = {
                                    val jsonText = app.settingsRepository.exportDictionaryJson()
                                    val cm = getSystemService(CLIPBOARD_SERVICE) as? ClipboardManager
                                    cm?.setPrimaryClip(ClipData.newPlainText("Govorun Dictionary", jsonText))
                                    Toast.makeText(this@MainActivity, "Словарь скопирован в буфер", Toast.LENGTH_SHORT).show()
                                },
                                onImportDictionary = {
                                    val cm = getSystemService(CLIPBOARD_SERVICE) as? ClipboardManager
                                    val clip = cm?.primaryClip
                                    val raw = if (clip != null && clip.itemCount > 0) {
                                        clip.getItemAt(0)?.coerceToText(this@MainActivity)?.toString().orEmpty()
                                    } else {
                                        ""
                                    }
                                    if (raw.isBlank()) {
                                        "В буфере обмена нет JSON словаря."
                                    } else {
                                        app.settingsRepository.mergeDictionaryJson(raw).fold(
                                            onSuccess = { (r, s) -> "Импортировано: +$r слов, +$s шаблонов." },
                                            onFailure = { "Некорректный формат словаря в буфере." }
                                        )
                                    }
                                }
                            )

                            2 -> ModelsScreen(
                                uiState = modelsState,
                                activeModelId = settings.activeModelId,
                                offlineMode = settings.offlineMode,
                                onCheckUpdates = {
                                    app.appScope.launch { app.modelManager.checkForUpdates(offlineMode = settings.offlineMode) }
                                },
                                onInstallAppUpdate = { release ->
                                    app.appScope.launch {
                                        app.modelManager.downloadAndInstallAppUpdate(release, offlineMode = settings.offlineMode)
                                    }
                                },
                                onOpenUrl = { url ->
                                    if (ru.sinitsada.govorun.data.ModelSecurity.isAllowedDownloadUrl(url)) {
                                        runCatching {
                                            startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse(url)))
                                        }
                                    }
                                },
                                onDownloadModel = { model ->
                                    app.appScope.launch {
                                        runCatching {
                                            app.modelManager.downloadAndInstall(model, app.engine, offlineMode = settings.offlineMode)
                                            if (model.id == settings.activeModelId || model.id == "silero_vad") {
                                                app.ensureEngineReady(forceModelId = settings.activeModelId)
                                            }
                                        }
                                    }
                                },
                                onSelectModel = { modelId ->
                                    lifecycleScope.launch {
                                        app.settingsRepository.updateSettings { it.copy(activeModelId = modelId) }
                                        app.ensureEngineReady(forceModelId = modelId)
                                    }
                                },
                                onDeleteModel = { modelId ->
                                    app.modelManager.removeModel(modelId)
                                }
                            )

                            3 -> HistoryScreen(
                                records = history,
                                retentionDays = settings.historyRetentionDays,
                                onRetentionChange = { days ->
                                    app.settingsRepository.updateSettings { it.copy(historyRetentionDays = days) }
                                },
                                onCopyText = { text ->
                                    val cm = getSystemService(CLIPBOARD_SERVICE) as? ClipboardManager
                                    cm?.setPrimaryClip(ClipData.newPlainText("Govorun", text))
                                    Toast.makeText(this@MainActivity, "Скопировано", Toast.LENGTH_SHORT).show()
                                },
                                onDeleteRecord = { id ->
                                    app.settingsRepository.deleteRecord(id)
                                },
                                onUpdateRecordText = { id, newText ->
                                    app.settingsRepository.updateRecordText(id, newText)
                                },
                                onAddReplacementPair = { from, to ->
                                    app.settingsRepository.updateSettings { s ->
                                        if (s.replacements.any { it.from.equals(from, ignoreCase = true) }) {
                                            s
                                        } else {
                                            s.copy(replacements = s.replacements + ReplacementRule(from = from, to = to))
                                        }
                                    }
                                    Toast.makeText(this@MainActivity, "Запомнено: $from → $to", Toast.LENGTH_SHORT).show()
                                },
                                onAddWordToDictionary = { word ->
                                    app.settingsRepository.updateSettings { s ->
                                        if (s.replacements.any { it.from.equals(word, ignoreCase = true) }) {
                                            s
                                        } else {
                                            s.copy(
                                                replacements = s.replacements + ru.sinitsada.govorun.model.ReplacementRule(
                                                    from = word,
                                                    to = word
                                                )
                                            )
                                        }
                                    }
                                    Toast.makeText(this@MainActivity, "Добавлено в словарь: $word", Toast.LENGTH_SHORT).show()
                                },
                                onClearHistory = {
                                    app.settingsRepository.clearHistory()
                                },
                                onRestoreHistory = { backup ->
                                    app.settingsRepository.restoreHistory(backup)
                                }
                            )
                        }
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingAudioIntent(intent)
    }

    override fun onResume() {
        super.onResume()
        refreshSystemStatus()
        app.modelManager.retryPendingInstallIfPermitted()
        lifecycleScope.launch { app.ensureEngineReady() }
    }

    private fun handleIncomingAudioIntent(intent: Intent?) {
        if (intent?.action != Intent.ACTION_SEND) return
        val mime = intent.type.orEmpty()
        if (!mime.startsWith("audio/") && mime != "application/ogg") return
        val uri: Uri? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(Intent.EXTRA_STREAM)
        }
        if (uri != null) {
            transcribeSharedOrPickedAudio(uri)
        }
    }

    private fun transcribeSharedOrPickedAudio(uri: Uri) {
        if (isTranscribingFile.value) return
        isTranscribingFile.value = true
        fileTranscribeName.value = AudioFileDecoder.resolveDisplayName(this, uri)
        fileTranscribeResult.value = ""
        fileTranscribeError.value = null

        lifecycleScope.launch {
            try {
                app.ensureEngineReady()
                if (app.engine.state.value !is EngineState.Ready) {
                    fileTranscribeError.value = "Модель ещё загружается — попробуйте через пару секунд."
                    return@launch
                }
                val decoded = AudioFileDecoder.decodeTo16kMono(applicationContext, uri)
                fileTranscribeName.value = decoded.displayName
                val s = app.settingsRepository.settings.value
                val res = app.engine.transcribe(decoded.samples, s.languageCode, s.beamWidth)
                val fileRaw = if (res.words.isNotEmpty() && decoded.samples.isNotEmpty()) {
                    ProsodyAnalyzer.apply(res.words, decoded.samples, s.prosody, SpeakerBaseline())
                } else {
                    res.text
                }
                var text = TextProcessor.process(fileRaw, s, DictationProfile.BUSINESS).trim()
                if (s.localAi.enabled && text.isNotBlank()) {
                    text = TextProcessor.refineWithLocalAi(text, s.localAi)
                }
                if (text.isBlank()) {
                    fileTranscribeError.value = "В аудиофайле не обнаружена распознаваемая речь."
                } else {
                    fileTranscribeResult.value = text
                    app.settingsRepository.addRecord(
                        DictationRecord(
                            text = text,
                            language = res.detectedLanguage.ifBlank { s.languageCode },
                            audioDurationSec = decoded.durationSec,
                            recognitionTimeMs = res.elapsedMs
                        )
                    )
                }
            } catch (t: Throwable) {
                fileTranscribeError.value = t.message ?: "Не удалось расшифровать аудиофайл."
            } finally {
                isTranscribingFile.value = false
            }
        }
    }

    private fun runSelfCheck() {
        refreshSystemStatus()
        val lines = mutableListOf<String>()
        lines += if (hasMicPermission.value) {
            "✓ Микрофон: доступ разрешён"
        } else {
            "✗ Микрофон: нет доступа — нажмите «Разрешить» выше"
        }
        val st = app.engine.state.value
        lines += when (st) {
            is EngineState.Ready -> "✓ Движок и модель: ${st.modelId} (${st.languages.joinToString(", ")}), ${st.bigCores} ядер"
            is EngineState.Loading -> "! Движок: ${st.message}"
            is EngineState.Error -> "✗ Ошибка модели: ${st.message}"
            EngineState.Idle -> "! Движок ещё не запущен"
        }
        lines += if (isImeEnabled.value && isImeSelected.value) {
            "✓ Клавиатура Говорун включена и выбрана основной"
        } else if (isFloatingEnabled.value) {
            "✓ Плавающая кнопка Говорун активна поверх другой клавиатуры"
        } else {
            "! Включите Клавиатуру Говорун или плавающую кнопку"
        }
        val s = app.settingsRepository.settings.value
        lines += "✓ Профиль: ${s.activeProfile.shortTitle} · числа/даты: ${if (s.formatNumbersAndDates) "вкл" else "выкл"}"
        if (s.localAi.enabled) {
            val okUrl = TextProcessor.isLocalhostUrl(s.localAi.endpointUrl)
            lines += if (okUrl) "✓ Локальный ИИ-редактор: включён (${s.localAi.model})" else "✗ Локальный ИИ: нелокальный адрес заблокирован"
        }
        selfCheckReport.value = lines
    }

    private fun testLocalAi() {
        if (isTestingLocalAi.value) return
        isTestingLocalAi.value = true
        localAiTestStatus.value = "Проверяю локальный ИИ-сервер…"
        localAiTestOk.value = false
        val cfg = app.settingsRepository.settings.value.localAi
        lifecycleScope.launch {
            val (ok, msg) = TextProcessor.testLocalAiConnection(cfg)
            localAiTestOk.value = ok
            localAiTestStatus.value = msg
            isTestingLocalAi.value = false
        }
    }

    override fun onStop() {
        super.onStop()
        if (testRecorder.isRecording.value) {
            lifecycleScope.launch { testRecorder.cancel() }
        }
    }

    private fun refreshSystemStatus() {
        hasMicPermission.value = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED

        val expectedComponent = ComponentName(this, GovorunAccessibilityService::class.java)
        val enabledA11y = Settings.Secure.getString(
            contentResolver,
            Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES
        ).orEmpty()
        isFloatingEnabled.value = GovorunAccessibilityService.isServiceRunning ||
            enabledA11y.contains(expectedComponent.flattenToShortString(), ignoreCase = true) ||
            enabledA11y.contains(expectedComponent.flattenToString(), ignoreCase = true)

        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
        val enabledList = imm?.enabledInputMethodList.orEmpty()
        isImeEnabled.value = enabledList.any { it.packageName == packageName }

        val defaultIme = Settings.Secure.getString(contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD).orEmpty()
        isImeSelected.value = defaultIme.startsWith("$packageName/")
    }

    private fun toggleTestDictation(onAppendText: (String) -> Unit) {
        if (!hasMicPermission.value) {
            micPermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
            return
        }
        if (isProcessingTest.value) return

        if (testRecorder.isRecording.value) {
            isProcessingTest.value = true
            testStatus.value = "Распознаю…"
            lifecycleScope.launch {
                try {
                    val rec = testRecorder.stop()
                    val s = app.settingsRepository.settings.value
                    val res = app.engine.transcribe(rec.samples, s.languageCode, s.beamWidth)
                    val prosodyText = if (s.activeProfile != DictationProfile.VERBATIM && res.words.isNotEmpty() && rec.samples.isNotEmpty()) {
                        ProsodyAnalyzer.apply(res.words, rec.samples, s.prosody, app.speakerBaseline)
                    } else {
                        res.text
                    }
                    val out = TextProcessor.process(prosodyText, s)
                    if (out.isBlank()) {
                        testStatus.value = "Речь не обнаружена"
                    } else {
                        onAppendText(out)
                        app.settingsRepository.addRecord(
                            DictationRecord(
                                text = out.trim(),
                                language = res.detectedLanguage,
                                audioDurationSec = rec.durationSec,
                                recognitionTimeMs = res.elapsedMs
                            )
                        )
                        testStatus.value = "Распознано за ${res.elapsedMs} мс (${res.detectedLanguage.uppercase()})"
                    }
                } catch (t: Throwable) {
                    testStatus.value = t.message ?: "Ошибка распознавания"
                } finally {
                    isProcessingTest.value = false
                }
            }
        } else {
            runCatching {
                testStatus.value = "Слушаю… Нажмите «Стоп», когда закончите фразу."
                val s = app.settingsRepository.settings.value
                testRecorder.start(
                    context = applicationContext,
                    duckMedia = s.muteMediaWhileRecording
                )
            }.onFailure {
                testStatus.value = it.message ?: "Ошибка микрофона"
            }
        }
    }
}
