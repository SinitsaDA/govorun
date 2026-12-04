package ru.sinitsada.govorun.ime

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Backspace
import androidx.compose.material.icons.automirrored.rounded.KeyboardReturn
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.SpaceBar
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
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
import ru.sinitsada.govorun.data.TextProcessor
import ru.sinitsada.govorun.model.DictationRecord
import ru.sinitsada.govorun.model.LanguageChoice
import ru.sinitsada.govorun.model.TriggerMode
import ru.sinitsada.govorun.ui.components.VoiceWaveCanvas
import ru.sinitsada.govorun.ui.theme.GovorunCoral
import ru.sinitsada.govorun.ui.theme.GovorunCyan
import ru.sinitsada.govorun.ui.theme.GovorunEmerald
import ru.sinitsada.govorun.ui.theme.GovorunIndigo
import ru.sinitsada.govorun.ui.theme.GovorunSlateBg
import ru.sinitsada.govorun.ui.theme.GovorunSurface
import ru.sinitsada.govorun.ui.theme.GovorunSurfaceHigh
import ru.sinitsada.govorun.ui.theme.GovorunTheme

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

    private val isProcessing = MutableStateFlow(false)
    private val statusText = MutableStateFlow("Нажмите на микрофон и говорите")
    private val hasMicPermission = MutableStateFlow(false)

    private var backspaceJob: Job? = null

    private val app: GovorunApp
        get() = application as GovorunApp

    override fun onCreate() {
        super.onCreate()
        savedStateRegistryController.performRestore(null)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_CREATE)
        refreshMicPermission()
        serviceScope.launch { app.ensureEngineReady() }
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
                GovorunTheme(darkTheme = true) {
                    ImeKeyboardContent()
                }
            }
        }
    }

    override fun onWindowShown() {
        super.onWindowShown()
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_START)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_RESUME)
        refreshMicPermission()
        serviceScope.launch {
            app.ensureEngineReady()
            if (app.settingsRepository.settings.value.imeAutoStart &&
                hasMicPermission.value &&
                !recorder.isRecording.value &&
                !isProcessing.value
            ) {
                startRecording()
            }
        }
    }

    override fun onWindowHidden() {
        super.onWindowHidden()
        stopBackspaceRepeat()
        if (recorder.isRecording.value) {
            serviceScope.launch {
                recorder.cancel()
                app.engine.cancelLiveSession()
            }
        }
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_PAUSE)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_STOP)
    }

    override fun onDestroy() {
        stopBackspaceRepeat()
        serviceScope.launch { app.engine.cancelLiveSession() }
        serviceScope.cancel()
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_DESTROY)
        store.clear()
        super.onDestroy()
    }

    private fun refreshMicPermission() {
        hasMicPermission.value = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED
    }

    private fun vibrateClick(heavy: Boolean = false) {
        if (!app.settingsRepository.settings.value.hapticFeedback) return
        runCatching {
            val vibrator = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                getSystemService(VibratorManager::class.java)?.defaultVibrator
            } else {
                @Suppress("DEPRECATION")
                getSystemService(VIBRATOR_SERVICE) as? Vibrator
            }
            val effect = VibrationEffect.createOneShot(
                if (heavy) 24L else 12L,
                VibrationEffect.DEFAULT_AMPLITUDE
            )
            vibrator?.vibrate(effect)
        }
    }

    private fun startRecording() {
        refreshMicPermission()
        if (!hasMicPermission.value) {
            openSettingsApp()
            return
        }
        if (isProcessing.value || recorder.isRecording.value) return
        if (app.engine.state.value !is EngineState.Ready) {
            statusText.value = "Загрузка модели…"
            serviceScope.launch { app.ensureEngineReady() }
            return
        }

        serviceScope.launch {
            runCatching {
                vibrateClick(heavy = true)
                statusText.value = "Слушаю…"
                val settings = app.settingsRepository.settings.value
                app.engine.startLiveSession(
                    languages = settings.languageCode,
                    beamWidth = settings.beamWidth,
                    lowCpu = false
                )
                recorder.start(
                    onChunk = { chunk -> app.engine.pushLiveChunk(chunk) },
                    onAutoStop = { serviceScope.launch { stopAndTranscribe() } }
                )
            }.onFailure { err ->
                statusText.value = err.message ?: "Ошибка микрофона"
            }
        }
    }

    private fun stopAndTranscribe() {
        if (!recorder.isRecording.value || isProcessing.value) return
        vibrateClick()
        isProcessing.value = true
        statusText.value = "Завершаю…"

        serviceScope.launch {
            try {
                val recording = recorder.stop()
                if (recording.durationSec < 0.15) {
                    app.engine.cancelLiveSession()
                    statusText.value = "Слишком короткая запись"
                    return@launch
                }

                val settings = app.settingsRepository.settings.value
                val result = app.engine.finishLiveSession()

                val processed = TextProcessor.apply(
                    rawText = result.text,
                    replacements = settings.replacements,
                    appendTrailingSpace = settings.appendTrailingSpace
                )

                if (processed.isBlank()) {
                    statusText.value = "Речь не обнаружена"
                } else {
                    currentInputConnection?.commitText(processed, 1)
                    app.settingsRepository.addRecord(
                        DictationRecord(
                            text = processed.trim(),
                            language = result.detectedLanguage,
                            audioDurationSec = recording.durationSec,
                            recognitionTimeMs = result.elapsedMs
                        )
                    )
                    statusText.value = "Вставлено · ${result.elapsedMs} мс"
                    if (settings.imeAutoReturn) {
                        switchKeyboard(showPickerDirectly = false)
                    }
                }
            } catch (t: Throwable) {
                statusText.value = t.message ?: "Ошибка распознавания"
            } finally {
                isProcessing.value = false
            }
        }
    }

    private fun cancelRecording() {
        if (!recorder.isRecording.value) return
        vibrateClick()
        serviceScope.launch {
            recorder.cancel()
            app.engine.cancelLiveSession()
            statusText.value = "Запись отменена"
        }
    }

    private fun cycleLanguage() {
        val ready = app.engine.state.value as? EngineState.Ready ?: return
        val choices = LanguageChoice.choices(ready.languages)
        if (choices.size <= 1) return
        val current = app.settingsRepository.settings.value.languageCode
        val idx = choices.indexOfFirst { it.code == current }.takeIf { it >= 0 } ?: 0
        val next = choices[(idx + 1) % choices.size]
        app.settingsRepository.updateSettings { it.copy(languageCode = next.code) }
        vibrateClick()
        statusText.value = "Язык: ${next.title}"
    }

    private fun switchKeyboard(showPickerDirectly: Boolean = false) {
        vibrateClick()
        if (!showPickerDirectly) {
            val switched = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                switchToPreviousInputMethod()
            } else {
                @Suppress("DEPRECATION")
                val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
                val token = window?.window?.attributes?.token
                token != null && imm?.switchToLastInputMethod(token) == true
            }
            if (switched) return
        }
        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
        imm?.showInputMethodPicker()
    }

    private fun commitSpace() {
        vibrateClick()
        currentInputConnection?.commitText(" ", 1)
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
        vibrateClick()
        deleteOneChar()
        backspaceJob = serviceScope.launch {
            delay(380)
            while (isActive) {
                deleteOneChar()
                delay(65)
            }
        }
    }

    private fun stopBackspaceRepeat() {
        backspaceJob?.cancel()
        backspaceJob = null
    }

    private fun performEnterOrAction() {
        vibrateClick()
        val ic = currentInputConnection ?: return
        val info = currentInputEditorInfo
        val action = info?.imeOptions?.and(EditorInfo.IME_MASK_ACTION) ?: EditorInfo.IME_ACTION_NONE
        val isMultiLine = (info?.inputType ?: 0) and EditorInfo.TYPE_TEXT_FLAG_MULTI_LINE != 0
        val hasNoEnterAction = (info?.imeOptions ?: 0) and EditorInfo.IME_FLAG_NO_ENTER_ACTION != 0

        if (!isMultiLine && !hasNoEnterAction && action != EditorInfo.IME_ACTION_NONE && action != EditorInfo.IME_ACTION_UNSPECIFIED) {
            ic.performEditorAction(action)
        } else {
            sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER)
        }
    }

    private fun openSettingsApp() {
        val intent = Intent(this, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        startActivity(intent)
    }

    @Composable
    private fun ImeKeyboardContent() {
        val settings by app.settingsRepository.settings.collectAsState()
        val engineState by app.engine.state.collectAsState()
        val live by app.engine.liveTranscript.collectAsState()
        val recording by recorder.isRecording.collectAsState()
        val level by recorder.level.collectAsState()
        val elapsedSec by recorder.elapsedSec.collectAsState()
        val processing by isProcessing.collectAsState()
        val status by statusText.collectAsState()
        val micOk by hasMicPermission.collectAsState()

        val readyLangs = (engineState as? EngineState.Ready)?.languages.orEmpty()
        val langChoices = LanguageChoice.choices(readyLangs)
        val currentChoice = langChoices.firstOrNull { it.code == settings.languageCode }
            ?: langChoices.first()

        val headerMessage = when {
            !micOk -> "Нужен доступ к микрофону"
            engineState is EngineState.Loading -> (engineState as EngineState.Loading).message
            engineState is EngineState.Error -> (engineState as EngineState.Error).message
            recording -> {
                val secs = elapsedSec.toInt()
                String.format("Слушаю · %d:%02d", secs / 60, secs % 60)
            }
            processing -> "Распознаю…"
            else -> status
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(GovorunSlateBg)
                .navigationBarsPadding()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            // Live glass preview bar while recording (tap to finish & insert!)
            if (recording && live.fullText.isNotBlank()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(18.dp))
                        .background(Color(0xFF101C33))
                        .border(
                            1.2.dp,
                            Brush.horizontalGradient(listOf(GovorunCyan, GovorunIndigo)),
                            RoundedCornerShape(18.dp)
                        )
                        .clickable { stopAndTranscribe() }
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = buildAnnotatedString {
                            if (live.committed.isNotBlank()) {
                                withStyle(SpanStyle(color = Color.White)) {
                                    append(live.committed.trim())
                                }
                            }
                            if (live.partial.isNotBlank()) {
                                if (live.committed.isNotBlank()) append(" ")
                                withStyle(SpanStyle(color = Color(0xFFBAE6FD))) {
                                    append(live.partial.trim())
                                }
                            }
                        },
                        fontSize = 15.sp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f)
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Surface(
                        shape = CircleShape,
                        color = GovorunEmerald,
                        modifier = Modifier.size(28.dp)
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = Icons.Rounded.Check,
                                contentDescription = "Вставить",
                                tint = Color.White,
                                modifier = Modifier.size(16.dp)
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(8.dp))
            }

            // Top bar: language selector + status + settings button
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Surface(
                    shape = RoundedCornerShape(50),
                    color = GovorunSurfaceHigh,
                    modifier = Modifier.clickable(enabled = !recording) { cycleLanguage() }
                ) {
                    Text(
                        text = currentChoice.shortTitle,
                        color = GovorunCyan,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp)
                    )
                }

                Text(
                    text = headerMessage,
                    color = if (recording) GovorunCoral else MaterialTheme.colorScheme.onSurfaceVariant,
                    fontSize = 13.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .weight(1f)
                        .padding(horizontal = 10.dp)
                )

                IconButton(
                    onClick = { openSettingsApp() },
                    modifier = Modifier.size(36.dp)
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Settings,
                        contentDescription = "Настройки Говоруна",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }

            Spacer(modifier = Modifier.height(8.dp))

            // Center hero: live wave visualizer + expressive mic button
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(100.dp),
                contentAlignment = Alignment.Center
            ) {
                VoiceWaveCanvas(
                    style = settings.animationStyle,
                    level = level,
                    isActive = recording,
                    isProcessing = processing,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(80.dp)
                )

                if (!micOk) {
                    Surface(
                        shape = RoundedCornerShape(50),
                        color = GovorunCyan,
                        modifier = Modifier.clickable { openSettingsApp() }
                    ) {
                        Text(
                            text = "Разрешить микрофон",
                            color = Color(0xFF042235),
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 20.dp, vertical = 12.dp)
                        )
                    }
                } else {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center
                    ) {
                        if (recording) {
                            Surface(
                                shape = CircleShape,
                                color = GovorunSurfaceHigh,
                                modifier = Modifier
                                    .size(46.dp)
                                    .clickable { cancelRecording() }
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    Icon(
                                        imageVector = Icons.Rounded.Close,
                                        contentDescription = "Отмена",
                                        tint = MaterialTheme.colorScheme.onSurface
                                    )
                                }
                            }
                            Spacer(modifier = Modifier.width(18.dp))
                        }

                        val micBg by animateColorAsState(
                            targetValue = when {
                                processing -> GovorunSurfaceHigh
                                recording -> GovorunCoral
                                else -> GovorunCyan
                            },
                            label = "micBg"
                        )

                        val micModifier = if (settings.triggerMode == TriggerMode.HOLD) {
                            Modifier.pointerInput(settings.triggerMode) {
                                detectTapGestures(
                                    onPress = {
                                        startRecording()
                                        tryAwaitRelease()
                                        stopAndTranscribe()
                                    }
                                )
                            }
                        } else {
                            Modifier.clickable(enabled = !processing) {
                                if (recording) stopAndTranscribe() else startRecording()
                            }
                        }

                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier
                                .size(74.dp)
                                .clip(CircleShape)
                                .background(micBg)
                                .then(micModifier)
                        ) {
                            when {
                                processing -> CircularProgressIndicator(
                                    color = GovorunCyan,
                                    strokeWidth = 3.dp,
                                    modifier = Modifier.size(30.dp)
                                )
                                recording -> Icon(
                                    imageVector = Icons.Rounded.Stop,
                                    contentDescription = "Остановить запись",
                                    tint = Color.White,
                                    modifier = Modifier.size(34.dp)
                                )
                                else -> Icon(
                                    imageVector = Icons.Rounded.Mic,
                                    contentDescription = "Начать диктовку",
                                    tint = Color(0xFF042235),
                                    modifier = Modifier.size(34.dp)
                                )
                            }
                        }

                        if (recording) {
                            Spacer(modifier = Modifier.width(64.dp))
                        }
                    }
                }
            }

            Spacer(modifier = Modifier.height(10.dp))

            // Bottom utility bar: Switch IME | Space | Backspace | Enter
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                ImeKeyButton(
                    modifier = Modifier.weight(1.1f),
                    onTap = { switchKeyboard(showPickerDirectly = false) },
                    onLongPress = { switchKeyboard(showPickerDirectly = true) }
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Language,
                        contentDescription = "Другая клавиатура",
                        tint = MaterialTheme.colorScheme.onSurface,
                        modifier = Modifier.size(22.dp)
                    )
                }

                ImeKeyButton(
                    modifier = Modifier.weight(2.6f),
                    onTap = { commitSpace() }
                ) {
                    Icon(
                        imageVector = Icons.Rounded.SpaceBar,
                        contentDescription = "Пробел",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(22.dp)
                    )
                }

                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = GovorunSurface,
                    modifier = Modifier
                        .weight(1.2f)
                        .height(46.dp)
                        .pointerInput(Unit) {
                            detectTapGestures(
                                onPress = {
                                    startBackspaceRepeat()
                                    tryAwaitRelease()
                                    stopBackspaceRepeat()
                                }
                            )
                        }
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.Backspace,
                            contentDescription = "Удалить",
                            tint = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.size(22.dp)
                        )
                    }
                }

                ImeKeyButton(
                    modifier = Modifier.weight(1.3f),
                    containerColor = GovorunCyan.copy(alpha = 0.2f),
                    onTap = { performEnterOrAction() }
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.KeyboardReturn,
                        contentDescription = "Ввод",
                        tint = GovorunCyan,
                        modifier = Modifier.size(22.dp)
                    )
                }
            }
        }
    }
}

@Composable
private fun ImeKeyButton(
    modifier: Modifier = Modifier,
    containerColor: Color = GovorunSurface,
    onTap: () -> Unit,
    onLongPress: (() -> Unit)? = null,
    content: @Composable () -> Unit
) {
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = containerColor,
        modifier = modifier
            .height(46.dp)
            .pointerInput(onTap, onLongPress) {
                detectTapGestures(
                    onTap = { onTap() },
                    onLongPress = { onLongPress?.invoke() }
                )
            }
    ) {
        Box(contentAlignment = Alignment.Center) {
            content()
        }
    }
}
