package ru.sinitsada.govorun.ime

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.SystemClock
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.text.InputType
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Backspace
import androidx.compose.material.icons.automirrored.rounded.KeyboardReturn
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.EmojiEmotions
import androidx.compose.material.icons.rounded.Keyboard
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material.icons.rounded.KeyboardCapslock
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.lifecycle.setViewTreeViewModelStoreOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import ru.sinitsada.govorun.GovorunApp
import ru.sinitsada.govorun.MainActivity
import ru.sinitsada.govorun.asr.EngineState
import ru.sinitsada.govorun.audio.AudioRecorder
import ru.sinitsada.govorun.data.ProsodyAnalyzer
import ru.sinitsada.govorun.data.TextProcessor
import ru.sinitsada.govorun.model.DictationProfile
import ru.sinitsada.govorun.model.DictationRecord
import ru.sinitsada.govorun.model.KeyboardThemeMode
import ru.sinitsada.govorun.model.LanguageChoice
import ru.sinitsada.govorun.ui.components.VoiceWaveCanvas
import ru.sinitsada.govorun.ui.theme.GovorunCoral
import ru.sinitsada.govorun.ui.theme.GovorunEmerald
import ru.sinitsada.govorun.ui.theme.GovorunTheme

private enum class VoicePanelState {
    IDLE,
    RECORDING,
    FINALIZING,
    PREVIEW
}

class GovorunImeService :
    InputMethodService(),
    LifecycleOwner,
    ViewModelStoreOwner,
    SavedStateRegistryOwner {

    private val lifecycleRegistry = LifecycleRegistry(this)
    private val savedStateRegistryController = SavedStateRegistryController.create(this)
    private val store = ViewModelStore()

    override val lifecycle: Lifecycle get() = lifecycleRegistry
    override val savedStateRegistry: SavedStateRegistry get() = savedStateRegistryController.savedStateRegistry
    override val viewModelStore: ViewModelStore get() = store

    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val recorder = AudioRecorder()

    private val isSystemDark = MutableStateFlow(true)
    private val keyboardLang = MutableStateFlow(KeyboardLang.RU)
    private val keyboardMode = MutableStateFlow(KeyboardMode.LETTERS)
    private val shiftState = MutableStateFlow(ShiftState.SHIFTED)
    private val enterAction = MutableStateFlow(EditorInfo.IME_ACTION_UNSPECIFIED)
    private val isMultiLineField = MutableStateFlow(false)

    private val voiceState = MutableStateFlow(VoicePanelState.IDLE)
    private val previewText = MutableStateFlow("")
    private val previewLang = MutableStateFlow("")
    private val previewDurationSec = MutableStateFlow(0.0)
    private val previewElapsedMs = MutableStateFlow(0L)
    private val voiceBanner = MutableStateFlow<String?>(null)
    private val hasMicPermission = MutableStateFlow(false)

    private var backspaceJob: Job? = null
    private var liveComposingJob: Job? = null
    private var hasLiveComposingText: Boolean = false
    private var lastShiftTapMs: Long = 0L

    private val app: GovorunApp
        get() = application as GovorunApp

    override fun onCreate() {
        super.onCreate()
        savedStateRegistryController.performRestore(null)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_CREATE)
        refreshSystemNightMode(resources.configuration)
        refreshMicPermission()
        serviceScope.launch { app.ensureEngineReady() }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        refreshSystemNightMode(newConfig)
    }

    override fun onCreateInputView(): View {
        val decorView = window?.window?.decorView
        decorView?.setViewTreeLifecycleOwner(this)
        decorView?.setViewTreeViewModelStoreOwner(this)
        decorView?.setViewTreeSavedStateRegistryOwner(this)

        return ComposeView(this).apply {
            setViewTreeLifecycleOwner(this@GovorunImeService)
            setViewTreeViewModelStoreOwner(this@GovorunImeService)
            setViewTreeSavedStateRegistryOwner(this@GovorunImeService)
            setViewCompositionStrategy(ViewCompositionStrategy.DisposeOnViewTreeLifecycleDestroyed)
            setContent {
                val settings by app.settingsRepository.settings.collectAsState()
                val sysDark by isSystemDark.collectAsState()
                val effectiveDark = when (settings.keyboardThemeMode) {
                    KeyboardThemeMode.SYSTEM -> sysDark
                    KeyboardThemeMode.LIGHT -> false
                    KeyboardThemeMode.DARK -> true
                }
                GovorunTheme(darkTheme = effectiveDark) {
                    FullGovorunKeyboard(effectiveDark = effectiveDark)
                }
            }
        }
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        refreshSystemNightMode(resources.configuration)
        refreshMicPermission()

        val inputType = info?.inputType ?: 0
        val inputClass = inputType and InputType.TYPE_MASK_CLASS
        val variation = inputType and InputType.TYPE_MASK_VARIATION

        val isPassword = inputClass == InputType.TYPE_CLASS_TEXT && (
            variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            )

        isMultiLineField.value = (inputType and InputType.TYPE_TEXT_FLAG_MULTI_LINE) != 0
        enterAction.value = info?.imeOptions?.and(EditorInfo.IME_MASK_ACTION) ?: EditorInfo.IME_ACTION_NONE

        when {
            inputClass == InputType.TYPE_CLASS_NUMBER || inputClass == InputType.TYPE_CLASS_PHONE -> {
                keyboardMode.value = KeyboardMode.SYMBOLS_1
            }
            isPassword -> {
                keyboardLang.value = KeyboardLang.EN
                keyboardMode.value = KeyboardMode.LETTERS
                shiftState.value = ShiftState.LOWER
            }
            else -> {
                keyboardMode.value = KeyboardMode.LETTERS
                updateAutoShift(info)
            }
        }

        serviceScope.launch {
            app.ensureEngineReady()
            if (!isPassword &&
                app.settingsRepository.settings.value.imeAutoStart &&
                hasMicPermission.value &&
                voiceState.value == VoicePanelState.IDLE
            ) {
                startVoiceDictation()
            }
        }
    }

    override fun onWindowShown() {
        super.onWindowShown()
        runCatching { lifecycleRegistry.currentState = Lifecycle.State.RESUMED }
        refreshSystemNightMode(resources.configuration)
        refreshMicPermission()
    }

    override fun onWindowHidden() {
        super.onWindowHidden()
        stopBackspaceRepeat()
        if (voiceState.value == VoicePanelState.RECORDING) {
            cancelVoiceDictation()
        }
        runCatching { lifecycleRegistry.currentState = Lifecycle.State.CREATED }
    }

    override fun onUpdateSelection(
        oldSelStart: Int,
        oldSelEnd: Int,
        newSelStart: Int,
        newSelEnd: Int,
        candidatesStart: Int,
        candidatesEnd: Int
    ) {
        super.onUpdateSelection(oldSelStart, oldSelEnd, newSelStart, newSelEnd, candidatesStart, candidatesEnd)
        updateAutoShift(currentInputEditorInfo)
    }

    override fun onDestroy() {
        stopBackspaceRepeat()
        serviceScope.launch { app.engine.cancelLiveSession() }
        serviceScope.cancel()
        runCatching { lifecycleRegistry.currentState = Lifecycle.State.DESTROYED }
        store.clear()
        super.onDestroy()
    }

    private fun refreshSystemNightMode(config: Configuration) {
        val nightFlags = config.uiMode and Configuration.UI_MODE_NIGHT_MASK
        isSystemDark.value = (nightFlags == Configuration.UI_MODE_NIGHT_YES)
    }

    private fun syncNavBarColor(bgColor: Color, isDark: Boolean) {
        val win = window?.window ?: return
        runCatching {
            @Suppress("DEPRECATION")
            win.navigationBarColor = bgColor.toArgb()
            WindowInsetsControllerCompat(win, win.decorView).isAppearanceLightNavigationBars = !isDark
        }
    }

    private fun refreshMicPermission() {
        hasMicPermission.value = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED
    }

    private fun updateAutoShift(info: EditorInfo?) {
        if (shiftState.value == ShiftState.CAPS_LOCK) return
        val inputType = info?.inputType ?: 0
        if ((inputType and InputType.TYPE_MASK_CLASS) != InputType.TYPE_CLASS_TEXT) return
        val variation = inputType and InputType.TYPE_MASK_VARIATION
        if (variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD ||
            variation == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS ||
            variation == InputType.TYPE_TEXT_VARIATION_URI
        ) {
            shiftState.value = ShiftState.LOWER
            return
        }
        val caps = currentInputConnection?.getCursorCapsMode(inputType) ?: 0
        shiftState.value = if (caps != 0) ShiftState.SHIFTED else ShiftState.LOWER
    }

    private fun vibrateTick(heavy: Boolean = false) {
        if (!app.settingsRepository.settings.value.hapticFeedback) return
        runCatching {
            val vibrator = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                getSystemService(VibratorManager::class.java)?.defaultVibrator
            } else {
                @Suppress("DEPRECATION")
                getSystemService(VIBRATOR_SERVICE) as? Vibrator
            }
            val effect = VibrationEffect.createOneShot(
                if (heavy) 20L else 8L,
                if (heavy) VibrationEffect.DEFAULT_AMPLITUDE else 80
            )
            vibrator?.vibrate(effect)
        }
    }

    private fun commitTextFromKey(raw: String, isLetter: Boolean = false) {
        vibrateTick()
        val out = if (isLetter && shiftState.value != ShiftState.LOWER) {
            raw.uppercase()
        } else {
            raw
        }
        currentInputConnection?.commitText(out, 1)
        if (isLetter && shiftState.value == ShiftState.SHIFTED) {
            shiftState.value = ShiftState.LOWER
        } else if (raw == " " || raw == "." || raw == "!" || raw == "?") {
            updateAutoShift(currentInputEditorInfo)
        }
    }

    private fun onShiftPressed() {
        vibrateTick()
        val now = SystemClock.elapsedRealtime()
        val isDoubleTap = (now - lastShiftTapMs) < 320L
        lastShiftTapMs = now

        shiftState.value = when {
            isDoubleTap -> ShiftState.CAPS_LOCK
            shiftState.value == ShiftState.LOWER -> ShiftState.SHIFTED
            else -> ShiftState.LOWER
        }
    }

    private fun toggleKeyboardLanguage() {
        vibrateTick()
        keyboardLang.value = if (keyboardLang.value == KeyboardLang.RU) KeyboardLang.EN else KeyboardLang.RU
        keyboardMode.value = KeyboardMode.LETTERS
        updateAutoShift(currentInputEditorInfo)
    }

    private fun showSystemKeyboardPicker() {
        vibrateTick(heavy = true)
        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
        imm?.showInputMethodPicker()
    }

    private fun deleteOneChar() {
        val ic = currentInputConnection ?: return
        val selected = ic.getSelectedText(0)
        if (!selected.isNullOrEmpty()) {
            ic.commitText("", 1)
        } else {
            ic.deleteSurroundingText(1, 0)
        }
    }

    private fun startBackspaceRepeat() {
        stopBackspaceRepeat()
        vibrateTick()
        deleteOneChar()
        backspaceJob = serviceScope.launch {
            delay(360)
            while (isActive) {
                deleteOneChar()
                delay(55)
            }
        }
    }

    private fun stopBackspaceRepeat() {
        backspaceJob?.cancel()
        backspaceJob = null
    }

    private fun performEnterOrAction() {
        vibrateTick()
        val ic = currentInputConnection ?: return
        val info = currentInputEditorInfo
        val action = enterAction.value
        val hasNoEnterAction = (info?.imeOptions ?: 0) and EditorInfo.IME_FLAG_NO_ENTER_ACTION != 0

        if (!isMultiLineField.value &&
            !hasNoEnterAction &&
            action != EditorInfo.IME_ACTION_NONE &&
            action != EditorInfo.IME_ACTION_UNSPECIFIED
        ) {
            ic.performEditorAction(action)
        } else {
            sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER)
            updateAutoShift(info)
        }
    }

    private fun openSettingsApp() {
        startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    // MARK: - Built-in Voice Dictation

    private fun cycleVoiceLanguage() {
        val ready = app.engine.state.value as? EngineState.Ready ?: return
        val choices = LanguageChoice.choices(ready.languages)
        if (choices.size <= 1) return
        val cur = app.settingsRepository.settings.value.languageCode
        val idx = choices.indexOfFirst { it.code == cur }.takeIf { it >= 0 } ?: 0
        val next = choices[(idx + 1) % choices.size]
        app.settingsRepository.updateSettings { it.copy(languageCode = next.code) }
        vibrateTick()
    }

    private fun startVoiceDictation() {
        refreshMicPermission()
        if (!hasMicPermission.value) {
            openSettingsApp()
            return
        }
        if (voiceState.value == VoicePanelState.RECORDING || voiceState.value == VoicePanelState.FINALIZING) {
            return
        }

        vibrateTick(heavy = true)
        voiceBanner.value = null
        previewText.value = ""
        voiceState.value = VoicePanelState.RECORDING

        serviceScope.launch {
            try {
                app.ensureEngineReady()
                if (app.engine.state.value !is EngineState.Ready) {
                    voiceBanner.value = "Загрузка нейросети…"
                    delay(1200)
                    voiceState.value = VoicePanelState.IDLE
                    return@launch
                }
                val settings = app.settingsRepository.settings.value
                app.engine.startLiveSession(
                    languages = settings.languageCode,
                    beamWidth = settings.beamWidth,
                    lowCpu = false
                )
                liveComposingJob?.cancel()
                hasLiveComposingText = false
                if (settings.liveTypeIntoField) {
                    liveComposingJob = serviceScope.launch {
                        app.engine.liveTranscript.collect { tr ->
                            val liveText = tr.fullText
                            if (voiceState.value == VoicePanelState.RECORDING && liveText.isNotBlank()) {
                                currentInputConnection?.setComposingText(liveText, 1)
                                hasLiveComposingText = true
                            }
                        }
                    }
                }
                recorder.start(
                    context = applicationContext,
                    duckMedia = settings.muteMediaWhileRecording,
                    onChunk = { chunk -> app.engine.pushLiveChunk(chunk) },
                    onAutoStop = {
                        serviceScope.launch {
                            finishVoiceDictation(insertImmediately = !settings.tapTextToInsert)
                        }
                    }
                )
            } catch (t: Throwable) {
                voiceBanner.value = t.message ?: "Ошибка микрофона"
                delay(1400)
                voiceState.value = VoicePanelState.IDLE
            }
        }
    }

    private fun finishVoiceDictation(insertImmediately: Boolean) {
        if (voiceState.value != VoicePanelState.RECORDING) return
        vibrateTick()
        liveComposingJob?.cancel()
        liveComposingJob = null
        voiceState.value = VoicePanelState.FINALIZING

        serviceScope.launch {
            try {
                val rec = recorder.stop()
                if (rec.durationSec < 0.15) {
                    app.engine.cancelLiveSession()
                    clearLiveComposing()
                    voiceBanner.value = "Слишком коротко"
                    delay(800)
                    voiceBanner.value = null
                    voiceState.value = VoicePanelState.IDLE
                    return@launch
                }

                val res = app.engine.finishLiveSession()
                val settings = app.settingsRepository.settings.value
                if (settings.voiceCommandsEnabled && TextProcessor.isStandaloneUndoCommand(res.text)) {
                    clearLiveComposing()
                    currentInputConnection?.sendKeyEvent(
                        KeyEvent(0, 0, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_Z, 0, KeyEvent.META_CTRL_ON)
                    )
                    currentInputConnection?.sendKeyEvent(
                        KeyEvent(0, 0, KeyEvent.ACTION_UP, KeyEvent.KEYCODE_Z, 0, KeyEvent.META_CTRL_ON)
                    )
                    voiceBanner.value = "Отменено последнее действие"
                    delay(900)
                    voiceBanner.value = null
                    voiceState.value = VoicePanelState.IDLE
                    return@launch
                }

                val targetPkg = currentInputEditorInfo?.packageName
                val resolvedProfile = settings.activeProfile.resolveForPackage(targetPkg)
                val prosodyText = if (resolvedProfile != DictationProfile.VERBATIM && res.words.isNotEmpty() && rec.samples.isNotEmpty()) {
                    ProsodyAnalyzer.apply(res.words, rec.samples, settings.prosody, app.speakerBaseline)
                } else {
                    res.text
                }
                var processed = TextProcessor.process(
                    rawText = prosodyText,
                    settings = settings,
                    profile = resolvedProfile
                )
                if (settings.localAi.enabled && processed.isNotBlank()) {
                    val refined = TextProcessor.refineWithLocalAi(processed.trim(), settings.localAi)
                    if (refined.isNotBlank()) {
                        processed = if (settings.appendTrailingSpace && !refined.endsWith("\n")) "$refined " else refined
                    }
                }

                if (processed.isBlank()) {
                    clearLiveComposing()
                    voiceBanner.value = "Речь не обнаружена"
                    delay(900)
                    voiceBanner.value = null
                    voiceState.value = VoicePanelState.IDLE
                    return@launch
                }

                previewText.value = processed
                previewLang.value = res.detectedLanguage
                previewDurationSec.value = rec.durationSec
                previewElapsedMs.value = res.elapsedMs

                if (insertImmediately || hasLiveComposingText) {
                    insertPreviewText()
                } else {
                    voiceState.value = VoicePanelState.PREVIEW
                }
            } catch (t: Throwable) {
                clearLiveComposing()
                voiceBanner.value = t.message ?: "Ошибка распознавания"
                delay(1200)
                voiceBanner.value = null
                voiceState.value = VoicePanelState.IDLE
            }
        }
    }

    private fun clearLiveComposing() {
        if (hasLiveComposingText) {
            currentInputConnection?.setComposingText("", 1)
            currentInputConnection?.finishComposingText()
            hasLiveComposingText = false
        }
    }

    private fun insertPreviewText() {
        val text = previewText.value
        if (text.isNotBlank()) {
            vibrateTick(heavy = true)
            currentInputConnection?.commitText(text, 1)
            hasLiveComposingText = false
            app.settingsRepository.addRecord(
                DictationRecord(
                    text = text.trim(),
                    language = previewLang.value.ifBlank { app.settingsRepository.settings.value.languageCode },
                    audioDurationSec = previewDurationSec.value,
                    recognitionTimeMs = previewElapsedMs.value
                )
            )
            updateAutoShift(currentInputEditorInfo)
        } else {
            clearLiveComposing()
        }
        previewText.value = ""
        voiceBanner.value = null
        voiceState.value = VoicePanelState.IDLE
    }

    private fun cancelVoiceDictation() {
        vibrateTick()
        liveComposingJob?.cancel()
        liveComposingJob = null
        clearLiveComposing()
        serviceScope.launch {
            if (recorder.isRecording.value) recorder.cancel()
            app.engine.cancelLiveSession()
            previewText.value = ""
            voiceBanner.value = null
            voiceState.value = VoicePanelState.IDLE
        }
    }

    // MARK: - Adaptive OEM Compose Keyboard UI

    @Composable
    private fun FullGovorunKeyboard(effectiveDark: Boolean) {
        val context = LocalContext.current
        val settings by app.settingsRepository.settings.collectAsState()
        val palette = remember(settings.keyboardStyle, effectiveDark) {
            KeyboardThemeResolver.resolve(context, settings.keyboardStyle, effectiveDark)
        }

        LaunchedEffect(palette.background, palette.isDark) {
            syncNavBarColor(palette.background, palette.isDark)
        }

        val engineState by app.engine.state.collectAsState()
        val live by app.engine.liveTranscript.collectAsState()
        val lang by keyboardLang.collectAsState()
        val mode by keyboardMode.collectAsState()
        val shift by shiftState.collectAsState()
        val action by enterAction.collectAsState()
        val multiLine by isMultiLineField.collectAsState()
        val vState by voiceState.collectAsState()
        val readyPreview by previewText.collectAsState()
        val readyMs by previewElapsedMs.collectAsState()
        val banner by voiceBanner.collectAsState()
        val level by recorder.level.collectAsState()
        val elapsed by recorder.elapsedSec.collectAsState()

        val readyLangs = (engineState as? EngineState.Ready)?.languages.orEmpty()
        val voiceChoices = LanguageChoice.choices(readyLangs)
        val voiceLangShort = voiceChoices.firstOrNull { it.code == settings.languageCode }?.shortTitle ?: "RU"

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(palette.background)
                .navigationBarsPadding()
                .padding(horizontal = 4.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(palette.rowGapVertical)
        ) {
            // Native-blended top Govorun toolbar (expands into live glass bar on record!)
            if (vState == VoicePanelState.IDLE) {
                IdleToolbar(
                    palette = palette,
                    voiceLangShort = voiceLangShort,
                    isEmojiOpen = mode == KeyboardMode.EMOJI,
                    engineReady = engineState is EngineState.Ready,
                    banner = banner,
                    onCycleVoiceLang = { cycleVoiceLanguage() },
                    onToggleEmoji = {
                        vibrateTick()
                        keyboardMode.value = if (mode == KeyboardMode.EMOJI) KeyboardMode.LETTERS else KeyboardMode.EMOJI
                    },
                    onOpenSettings = { openSettingsApp() },
                    onStartVoice = { startVoiceDictation() }
                )
            } else {
                LiveVoiceGlassStrip(
                    palette = palette,
                    voiceState = vState,
                    committed = live.committed,
                    partial = live.partial,
                    previewText = readyPreview,
                    banner = banner,
                    elapsedSec = elapsed,
                    readyElapsedMs = readyMs,
                    level = level,
                    animationStyle = settings.animationStyle,
                    voiceLangShort = voiceLangShort,
                    onTapText = {
                        when (vState) {
                            VoicePanelState.RECORDING -> finishVoiceDictation(insertImmediately = true)
                            VoicePanelState.PREVIEW -> insertPreviewText()
                            else -> Unit
                        }
                    },
                    onTapPrimaryAction = {
                        when (vState) {
                            VoicePanelState.RECORDING -> finishVoiceDictation(insertImmediately = !settings.tapTextToInsert)
                            VoicePanelState.PREVIEW -> insertPreviewText()
                            else -> Unit
                        }
                    },
                    onCancel = { cancelVoiceDictation() },
                    onCycleVoiceLang = { cycleVoiceLanguage() }
                )
            }

            HorizontalDivider(
                thickness = 0.5.dp,
                color = palette.toolbarDivider
            )

            // KEYBOARD BODY
            if (mode == KeyboardMode.EMOJI) {
                EmojiPanel(
                    palette = palette,
                    onEmoji = { emoji -> commitTextFromKey(emoji, isLetter = false) },
                    onBackToLetters = {
                        vibrateTick()
                        keyboardMode.value = KeyboardMode.LETTERS
                    },
                    onStartBackspace = { startBackspaceRepeat() },
                    onStopBackspace = { stopBackspaceRepeat() }
                )
            } else {
                if (mode == KeyboardMode.LETTERS && settings.showNumberRow) {
                    KeyRow(
                        palette = palette,
                        keys = KeyboardLayouts.numberRow,
                        isUpper = false,
                        isLetters = false,
                        keyHeight = 38.dp,
                        fontSizeSp = 17f,
                        onPrimary = { commitTextFromKey(it, isLetter = false) },
                        onSecondary = {}
                    )
                }

                when (mode) {
                    KeyboardMode.LETTERS -> {
                        val rows = if (lang == KeyboardLang.RU) KeyboardLayouts.ruRows else KeyboardLayouts.enRows
                        val isUpper = shift != ShiftState.LOWER

                        KeyRow(
                            palette = palette,
                            keys = rows[0],
                            isUpper = isUpper,
                            isLetters = true,
                            keyHeight = 47.dp,
                            fontSizeSp = if (lang == KeyboardLang.RU) 20f else 22f,
                            onPrimary = { commitTextFromKey(it, isLetter = true) },
                            onSecondary = { commitTextFromKey(it, isLetter = true) }
                        )

                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = if (lang == KeyboardLang.EN) 14.dp else 0.dp),
                            horizontalArrangement = Arrangement.spacedBy(palette.keyGapHorizontal)
                        ) {
                            for (k in rows[1]) {
                                CharKey(
                                    palette = palette,
                                    spec = k,
                                    isUpper = isUpper,
                                    height = 47.dp,
                                    fontSizeSp = if (lang == KeyboardLang.RU) 20f else 22f,
                                    modifier = Modifier.weight(k.weight),
                                    onPrimary = { commitTextFromKey(it, isLetter = true) },
                                    onSecondary = { commitTextFromKey(it, isLetter = true) }
                                )
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(palette.keyGapHorizontal)
                        ) {
                            val shiftBg = when (shift) {
                                ShiftState.CAPS_LOCK -> palette.accent
                                ShiftState.SHIFTED -> palette.shiftActiveBg
                                ShiftState.LOWER -> palette.specialKeyBg
                            }
                            val shiftTint = if (shift == ShiftState.CAPS_LOCK) palette.onAccent else palette.specialIconTint

                            SpecialKey(
                                palette = palette,
                                modifier = Modifier.weight(if (lang == KeyboardLang.RU) 1.35f else 1.5f),
                                height = 47.dp,
                                cornerRadius = palette.specialCornerRadius,
                                bg = shiftBg,
                                onTap = { onShiftPressed() }
                            ) {
                                Icon(
                                    imageVector = if (shift == ShiftState.CAPS_LOCK) {
                                        Icons.Rounded.KeyboardCapslock
                                    } else {
                                        Icons.Rounded.KeyboardArrowUp
                                    },
                                    contentDescription = "Регистр",
                                    tint = shiftTint,
                                    modifier = Modifier.size(24.dp)
                                )
                            }

                            for (k in rows[2]) {
                                CharKey(
                                    palette = palette,
                                    spec = k,
                                    isUpper = isUpper,
                                    height = 47.dp,
                                    fontSizeSp = if (lang == KeyboardLang.RU) 20f else 22f,
                                    modifier = Modifier.weight(k.weight),
                                    onPrimary = { commitTextFromKey(it, isLetter = true) },
                                    onSecondary = { commitTextFromKey(it, isLetter = true) }
                                )
                            }

                            BackspaceKey(
                                palette = palette,
                                modifier = Modifier.weight(if (lang == KeyboardLang.RU) 1.35f else 1.5f),
                                height = 47.dp,
                                onStart = { startBackspaceRepeat() },
                                onStop = { stopBackspaceRepeat() }
                            )
                        }
                    }

                    KeyboardMode.SYMBOLS_1, KeyboardMode.SYMBOLS_2 -> {
                        val rows = if (mode == KeyboardMode.SYMBOLS_1) {
                            KeyboardLayouts.symbolsPage1
                        } else {
                            KeyboardLayouts.symbolsPage2
                        }

                        KeyRow(
                            palette = palette,
                            keys = rows[0],
                            isUpper = false,
                            isLetters = false,
                            keyHeight = 47.dp,
                            fontSizeSp = 20f,
                            onPrimary = { commitTextFromKey(it) },
                            onSecondary = {}
                        )
                        KeyRow(
                            palette = palette,
                            keys = rows[1],
                            isUpper = false,
                            isLetters = false,
                            keyHeight = 47.dp,
                            fontSizeSp = 20f,
                            onPrimary = { commitTextFromKey(it) },
                            onSecondary = {}
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(palette.keyGapHorizontal)
                        ) {
                            SpecialKey(
                                palette = palette,
                                modifier = Modifier.weight(1.45f),
                                height = 47.dp,
                                cornerRadius = palette.specialCornerRadius,
                                onTap = {
                                    vibrateTick()
                                    keyboardMode.value = if (mode == KeyboardMode.SYMBOLS_1) {
                                        KeyboardMode.SYMBOLS_2
                                    } else {
                                        KeyboardMode.SYMBOLS_1
                                    }
                                }
                            ) {
                                Text(
                                    text = if (mode == KeyboardMode.SYMBOLS_1) "#+=" else "123",
                                    color = palette.specialIconTint,
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Medium
                                )
                            }

                            for (k in rows[2]) {
                                CharKey(
                                    palette = palette,
                                    spec = k,
                                    isUpper = false,
                                    height = 47.dp,
                                    fontSizeSp = 20f,
                                    modifier = Modifier.weight(1f),
                                    onPrimary = { commitTextFromKey(it) },
                                    onSecondary = {}
                                )
                            }

                            BackspaceKey(
                                palette = palette,
                                modifier = Modifier.weight(1.45f),
                                height = 47.dp,
                                onStart = { startBackspaceRepeat() },
                                onStop = { stopBackspaceRepeat() }
                            )
                        }
                    }

                    KeyboardMode.EMOJI -> Unit
                }

                // BOTTOM UTILITY ROW
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(palette.keyGapHorizontal)
                ) {
                    SpecialKey(
                        palette = palette,
                        modifier = Modifier.weight(1.45f),
                        height = 46.dp,
                        cornerRadius = palette.specialCornerRadius,
                        onTap = {
                            vibrateTick()
                            keyboardMode.value = if (mode == KeyboardMode.LETTERS) {
                                KeyboardMode.SYMBOLS_1
                            } else {
                                KeyboardMode.LETTERS
                            }
                        }
                    ) {
                        Text(
                            text = if (mode == KeyboardMode.LETTERS) "!#1" else if (lang == KeyboardLang.RU) "АБВ" else "ABC",
                            color = palette.specialIconTint,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium
                        )
                    }

                    CharKey(
                        palette = palette,
                        spec = KeySpec(","),
                        isUpper = false,
                        height = 46.dp,
                        fontSizeSp = 20f,
                        modifier = Modifier.weight(0.95f),
                        onPrimary = { commitTextFromKey(",") },
                        onSecondary = {}
                    )

                    SpecialKey(
                        palette = palette,
                        modifier = Modifier.weight(1.1f),
                        height = 46.dp,
                        cornerRadius = palette.specialCornerRadius,
                        onTap = { toggleKeyboardLanguage() },
                        onLongPress = { showSystemKeyboardPicker() }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Language,
                            contentDescription = "Сменить язык (удержание — другая клавиатура)",
                            tint = palette.specialIconTint,
                            modifier = Modifier.size(21.dp)
                        )
                    }

                    // Spacebar
                    SpecialKey(
                        palette = palette,
                        modifier = Modifier.weight(3.85f),
                        height = 46.dp,
                        cornerRadius = palette.spaceCornerRadius,
                        bg = palette.keyBg,
                        pressedBg = palette.keyPressedBg,
                        onTap = { commitTextFromKey(" ") },
                        onLongPress = { showSystemKeyboardPicker() }
                    ) {
                        Text(
                            text = lang.spaceLabel,
                            color = palette.secondaryText,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Normal
                        )
                    }

                    CharKey(
                        palette = palette,
                        spec = KeySpec(".", "?"),
                        isUpper = false,
                        height = 46.dp,
                        fontSizeSp = 20f,
                        modifier = Modifier.weight(0.95f),
                        onPrimary = { commitTextFromKey(".") },
                        onSecondary = { commitTextFromKey("?") }
                    )

                    val enterIcon: ImageVector = when {
                        multiLine -> Icons.AutoMirrored.Rounded.KeyboardReturn
                        action == EditorInfo.IME_ACTION_SEND -> Icons.AutoMirrored.Rounded.Send
                        action == EditorInfo.IME_ACTION_SEARCH -> Icons.Rounded.Search
                        action == EditorInfo.IME_ACTION_DONE -> Icons.Rounded.Check
                        else -> Icons.AutoMirrored.Rounded.KeyboardReturn
                    }
                    SpecialKey(
                        palette = palette,
                        modifier = Modifier.weight(1.55f),
                        height = 46.dp,
                        cornerRadius = palette.enterCornerRadius,
                        bg = palette.accent,
                        pressedBg = palette.accentPressed,
                        onTap = { performEnterOrAction() }
                    ) {
                        Icon(
                            imageVector = enterIcon,
                            contentDescription = "Ввод",
                            tint = palette.onAccent,
                            modifier = Modifier.size(22.dp)
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun IdleToolbar(
    palette: KeyboardPalette,
    voiceLangShort: String,
    isEmojiOpen: Boolean,
    engineReady: Boolean,
    banner: String?,
    onCycleVoiceLang: () -> Unit,
    onToggleEmoji: () -> Unit,
    onOpenSettings: () -> Unit,
    onStartVoice: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Surface(
            shape = RoundedCornerShape(10.dp),
            color = palette.specialKeyBg,
            modifier = Modifier.clickable { onCycleVoiceLang() }
        ) {
            Text(
                text = voiceLangShort,
                color = palette.keyText,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.padding(horizontal = 10.dp, vertical = 7.dp)
            )
        }

        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(if (isEmojiOpen) palette.shiftActiveBg else Color.Transparent)
                .clickable { onToggleEmoji() }
        ) {
            Icon(
                imageVector = if (isEmojiOpen) Icons.Rounded.Keyboard else Icons.Rounded.EmojiEmotions,
                contentDescription = "Эмодзи",
                tint = palette.toolbarIconTint,
                modifier = Modifier.size(21.dp)
            )
        }

        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(10.dp))
                .clickable { onOpenSettings() }
        ) {
            Icon(
                imageVector = Icons.Rounded.Settings,
                contentDescription = "Настройки Говоруна",
                tint = palette.toolbarIconTint,
                modifier = Modifier.size(20.dp)
            )
        }

        Text(
            text = banner ?: if (engineReady) "" else "Загрузка модели…",
            color = palette.statusText,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier
                .weight(1f)
                .padding(horizontal = 4.dp)
        )

        // Prominent Govorun Voice button seamlessly integrated into the native toolbar
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier
                .clip(RoundedCornerShape(50))
                .background(palette.micPillBg)
                .clickable { onStartVoice() }
                .padding(horizontal = 13.dp, vertical = 7.dp)
        ) {
            Icon(
                imageVector = Icons.Rounded.Mic,
                contentDescription = "Говорун — голосовой ввод",
                tint = palette.micPillText,
                modifier = Modifier.size(17.dp)
            )
            Spacer(modifier = Modifier.width(5.dp))
            Text(
                text = "Говорун",
                color = palette.micPillText,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold
            )
        }
    }
}

@Composable
private fun LiveVoiceGlassStrip(
    palette: KeyboardPalette,
    voiceState: VoicePanelState,
    committed: String,
    partial: String,
    previewText: String,
    banner: String?,
    elapsedSec: Float,
    readyElapsedMs: Long,
    level: Float,
    animationStyle: ru.sinitsada.govorun.model.AnimationStyle,
    voiceLangShort: String,
    onTapText: () -> Unit,
    onTapPrimaryAction: () -> Unit,
    onCancel: () -> Unit,
    onCycleVoiceLang: () -> Unit
) {
    val isRecording = voiceState == VoicePanelState.RECORDING
    val isFinalizing = voiceState == VoicePanelState.FINALIZING
    val isPreview = voiceState == VoicePanelState.PREVIEW

    val pulse = rememberInfiniteTransition(label = "imeRecDot")
    val dotAlpha by pulse.animateFloat(
        initialValue = 0.3f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(550), RepeatMode.Reverse),
        label = "imeDotAlpha"
    )

    val liveCombined = when {
        !banner.isNullOrBlank() -> banner
        isPreview -> previewText.trim()
        committed.isBlank() -> partial.trim()
        partial.isBlank() -> committed.trim()
        else -> "${committed.trim()} ${partial.trim()}"
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 4.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        // Frosted-glass live transcription bar (adapts cleanly to Light & Dark theme!)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .shadow(4.dp, RoundedCornerShape(18.dp))
                .clip(RoundedCornerShape(18.dp))
                .background(palette.glassBg)
                .border(
                    width = 1.4.dp,
                    brush = Brush.horizontalGradient(
                        if (isPreview) {
                            listOf(GovorunEmerald, palette.glassBorderStart)
                        } else {
                            listOf(palette.glassBorderStart, palette.glassBorderEnd)
                        }
                    ),
                    shape = RoundedCornerShape(18.dp)
                )
                .clickable(enabled = !isFinalizing) { onTapText() }
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Column(modifier = Modifier.weight(1f)) {
                if (liveCombined.isEmpty()) {
                    Text(
                        text = if (isFinalizing) "Дописываю знаки препинания…" else "Слушаю… говорите",
                        color = palette.glassHintText,
                        fontSize = 15.sp,
                        maxLines = 1
                    )
                } else {
                    Text(
                        text = buildAnnotatedString {
                            if (isPreview || !banner.isNullOrBlank()) {
                                withStyle(SpanStyle(color = palette.glassTextCommitted, fontWeight = FontWeight.Medium)) {
                                    append(liveCombined)
                                }
                            } else {
                                if (committed.isNotBlank()) {
                                    withStyle(SpanStyle(color = palette.glassTextCommitted)) {
                                        append(committed.trim())
                                    }
                                }
                                if (partial.isNotBlank()) {
                                    if (committed.isNotBlank()) append(" ")
                                    withStyle(SpanStyle(color = palette.glassTextPartial)) {
                                        append(partial.trim())
                                    }
                                }
                            }
                        },
                        fontSize = 15.sp,
                        lineHeight = 20.sp,
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis
                    )
                }

                if (isPreview) {
                    Text(
                        text = "Нажмите на текст, чтобы вставить",
                        color = palette.accent,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium
                    )
                }
            }

            Surface(
                shape = CircleShape,
                color = if (isPreview) GovorunEmerald else palette.accent,
                modifier = Modifier.size(32.dp)
            ) {
                Box(contentAlignment = Alignment.Center) {
                    if (isFinalizing) {
                        CircularProgressIndicator(
                            color = palette.onAccent,
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(16.dp)
                        )
                    } else {
                        Icon(
                            imageVector = Icons.Rounded.Check,
                            contentDescription = "Вставить",
                            tint = Color.White,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                }
            }
        }

        // Control bar: ● timer + wave | Отмена | RU | Stop/Check button
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(14.dp))
                .background(palette.specialKeyBg)
                .padding(start = 12.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.weight(1f)
            ) {
                if (isRecording) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .alpha(dotAlpha)
                            .clip(CircleShape)
                            .background(GovorunCoral)
                    )
                    Spacer(modifier = Modifier.width(7.dp))
                    val mins = elapsedSec.toInt() / 60
                    val secs = elapsedSec.toInt() % 60
                    val tenths = ((elapsedSec * 10).toInt()) % 10
                    Text(
                        text = String.format("%d:%02d,%d", mins, secs, tenths),
                        color = palette.keyText,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    VoiceWaveCanvas(
                        style = animationStyle,
                        level = level,
                        isActive = true,
                        isProcessing = false,
                        modifier = Modifier
                            .width(44.dp)
                            .height(20.dp)
                    )
                } else {
                    Text(
                        text = if (isPreview) "Готово · ${readyElapsedMs} мс" else "Обработка…",
                        color = GovorunEmerald,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium
                    )
                }
            }

            Text(
                text = "Отмена",
                color = palette.accent,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier
                    .clip(RoundedCornerShape(10.dp))
                    .clickable { onCancel() }
                    .padding(horizontal = 10.dp, vertical = 6.dp)
            )

            Surface(
                shape = RoundedCornerShape(8.dp),
                color = palette.keyBg,
                modifier = Modifier.clickable(enabled = !isRecording) { onCycleVoiceLang() }
            ) {
                Text(
                    text = voiceLangShort,
                    color = palette.keyText,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 7.dp, vertical = 4.dp)
                )
            }

            Spacer(modifier = Modifier.width(6.dp))

            val btnColor by animateColorAsState(
                targetValue = if (isPreview) GovorunEmerald else palette.accent,
                label = "imeVoiceAction"
            )
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(36.dp)
                    .clip(CircleShape)
                    .background(btnColor)
                    .clickable(enabled = !isFinalizing) { onTapPrimaryAction() }
            ) {
                when {
                    isFinalizing -> CircularProgressIndicator(
                        color = Color.White,
                        strokeWidth = 2.dp,
                        modifier = Modifier.size(16.dp)
                    )
                    isPreview -> Icon(
                        imageVector = Icons.Rounded.Check,
                        contentDescription = "Вставить",
                        tint = Color.White,
                        modifier = Modifier.size(20.dp)
                    )
                    else -> Icon(
                        imageVector = Icons.Rounded.Stop,
                        contentDescription = "Стоп",
                        tint = Color.White,
                        modifier = Modifier.size(19.dp)
                    )
                }
            }
        }
    }
}

@Composable
private fun KeyRow(
    palette: KeyboardPalette,
    keys: List<KeySpec>,
    isUpper: Boolean,
    isLetters: Boolean,
    keyHeight: Dp,
    fontSizeSp: Float,
    onPrimary: (String) -> Unit,
    onSecondary: (String) -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(palette.keyGapHorizontal)
    ) {
        for (k in keys) {
            CharKey(
                palette = palette,
                spec = k,
                isUpper = isUpper && isLetters,
                height = keyHeight,
                fontSizeSp = fontSizeSp,
                modifier = Modifier.weight(k.weight),
                onPrimary = onPrimary,
                onSecondary = onSecondary
            )
        }
    }
}

@Composable
private fun CharKey(
    palette: KeyboardPalette,
    spec: KeySpec,
    isUpper: Boolean,
    height: Dp,
    fontSizeSp: Float,
    modifier: Modifier = Modifier,
    onPrimary: (String) -> Unit,
    onSecondary: (String) -> Unit
) {
    var pressed by remember { mutableStateOf(false) }
    val label = if (isUpper) spec.primary.uppercase() else spec.primary
    val secondaryLabel = spec.secondary?.let { if (isUpper) it.uppercase() else it }
    val shape = RoundedCornerShape(palette.keyCornerRadius)

    Box(
        modifier = modifier
            .height(height)
            .shadow(if (pressed) 0.dp else palette.keyElevation, shape)
            .clip(shape)
            .background(if (pressed) palette.keyPressedBg else palette.keyBg)
            .pointerInput(spec.primary, spec.secondary) {
                detectTapGestures(
                    onPress = {
                        pressed = true
                        tryAwaitRelease()
                        pressed = false
                    },
                    onTap = { onPrimary(spec.primary) },
                    onLongPress = if (spec.secondary != null) {
                        { onSecondary(spec.secondary) }
                    } else {
                        null
                    }
                )
            }
    ) {
        if (secondaryLabel != null) {
            Text(
                text = secondaryLabel,
                color = palette.secondaryText,
                fontSize = 10.sp,
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(end = 3.dp, top = 1.dp)
            )
        }
        Text(
            text = label,
            color = palette.keyText,
            fontSize = fontSizeSp.sp,
            fontWeight = palette.keyFontWeight,
            modifier = Modifier.align(Alignment.Center)
        )
    }
}

@Composable
private fun SpecialKey(
    palette: KeyboardPalette,
    modifier: Modifier = Modifier,
    height: Dp,
    cornerRadius: Dp = palette.specialCornerRadius,
    bg: Color = palette.specialKeyBg,
    pressedBg: Color = palette.specialKeyPressedBg,
    onTap: () -> Unit,
    onLongPress: (() -> Unit)? = null,
    content: @Composable () -> Unit
) {
    var pressed by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(cornerRadius)
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .height(height)
            .shadow(if (pressed) 0.dp else palette.keyElevation, shape)
            .clip(shape)
            .background(if (pressed) pressedBg else bg)
            .pointerInput(onTap, onLongPress) {
                detectTapGestures(
                    onPress = {
                        pressed = true
                        tryAwaitRelease()
                        pressed = false
                    },
                    onTap = { onTap() },
                    onLongPress = if (onLongPress != null) {
                        { onLongPress() }
                    } else {
                        null
                    }
                )
            }
    ) {
        content()
    }
}

@Composable
private fun BackspaceKey(
    palette: KeyboardPalette,
    modifier: Modifier = Modifier,
    height: Dp,
    onStart: () -> Unit,
    onStop: () -> Unit
) {
    var pressed by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(palette.specialCornerRadius)
    Box(
        contentAlignment = Alignment.Center,
        modifier = modifier
            .height(height)
            .shadow(if (pressed) 0.dp else palette.keyElevation, shape)
            .clip(shape)
            .background(if (pressed) palette.specialKeyPressedBg else palette.specialKeyBg)
            .pointerInput(Unit) {
                detectTapGestures(
                    onPress = {
                        pressed = true
                        onStart()
                        tryAwaitRelease()
                        pressed = false
                        onStop()
                    }
                )
            }
    ) {
        Icon(
            imageVector = Icons.AutoMirrored.Rounded.Backspace,
            contentDescription = "Удалить",
            tint = palette.specialIconTint,
            modifier = Modifier.size(22.dp)
        )
    }
}

@Composable
private fun EmojiPanel(
    palette: KeyboardPalette,
    onEmoji: (String) -> Unit,
    onBackToLetters: () -> Unit,
    onStartBackspace: () -> Unit,
    onStopBackspace: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .height(238.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        LazyVerticalGrid(
            columns = GridCells.Fixed(8),
            contentPadding = PaddingValues(4.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
        ) {
            items(KeyboardLayouts.quickEmojis) { emoji ->
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .height(40.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .clickable { onEmoji(emoji) }
                ) {
                    Text(text = emoji, fontSize = 22.sp)
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            SpecialKey(
                palette = palette,
                modifier = Modifier.weight(1.6f),
                height = 44.dp,
                onTap = onBackToLetters
            ) {
                Text("АБВ", color = palette.specialIconTint, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            }
            Spacer(modifier = Modifier.weight(3.5f))
            BackspaceKey(
                palette = palette,
                modifier = Modifier.weight(1.5f),
                height = 44.dp,
                onStart = onStartBackspace,
                onStop = onStopBackspace
            )
        }
    }
}
