package ru.sinitsada.govorun.overlay

import android.Manifest
import android.accessibilityservice.AccessibilityService
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.os.PersistableBundle
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.view.Gravity
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import android.widget.FrameLayout
import android.widget.Toast
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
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
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import ru.sinitsada.govorun.GovorunApp
import ru.sinitsada.govorun.MainActivity
import ru.sinitsada.govorun.asr.EngineState
import ru.sinitsada.govorun.audio.AudioRecorder
import ru.sinitsada.govorun.data.ProsodyAnalyzer
import ru.sinitsada.govorun.data.TextProcessor
import ru.sinitsada.govorun.model.DictationProfile
import ru.sinitsada.govorun.model.DictationRecord
import ru.sinitsada.govorun.model.LanguageChoice
import ru.sinitsada.govorun.ui.components.VoiceWaveCanvas
import ru.sinitsada.govorun.ui.theme.GovorunCoral
import ru.sinitsada.govorun.ui.theme.GovorunCyan
import ru.sinitsada.govorun.ui.theme.GovorunEmerald
import ru.sinitsada.govorun.ui.theme.GovorunIndigo
import ru.sinitsada.govorun.ui.theme.GovorunTheme

private enum class OverlayMode {
    HIDDEN,
    BUTTON,
    RECORDING,
    FINALIZING,
    PREVIEW
}

private val TelegramBlue = Color(0xFF2B8DFF)
private val GlassBg = Color(0xEB0E1729)
private val ControlBarBg = Color(0xE60B1220)

class GovorunAccessibilityService :
    AccessibilityService(),
    LifecycleOwner,
    ViewModelStoreOwner,
    SavedStateRegistryOwner {

    companion object {
        @Volatile
        var isServiceRunning: Boolean = false
            private set
    }

    private val lifecycleRegistry = LifecycleRegistry(this)
    private val savedStateRegistryController = SavedStateRegistryController.create(this)
    private val store = ViewModelStore()

    override val lifecycle: Lifecycle get() = lifecycleRegistry
    override val savedStateRegistry: SavedStateRegistry get() = savedStateRegistryController.savedStateRegistry
    override val viewModelStore: ViewModelStore get() = store

    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val recorder = AudioRecorder()

    private var windowManager: WindowManager? = null
    private var overlayContainer: FrameLayout? = null
    private var overlayView: ComposeView? = null
    private var overlayParams: WindowManager.LayoutParams? = null

    private val mode = MutableStateFlow(OverlayMode.HIDDEN)
    private val previewText = MutableStateFlow("")
    private val previewLang = MutableStateFlow("")
    private val previewDurationSec = MutableStateFlow(0.0)
    private val previewElapsedMs = MutableStateFlow(0L)
    private val errorMessage = MutableStateFlow<String?>(null)

    private var lastImeTopPx: Int = -1
    private var isImeVisible: Boolean = false
    private var isGovorunImeActive: Boolean = false
    private var isDraggingButton: Boolean = false
    private var customButtonX: Int? = null
    private var customButtonY: Int? = null

    private val app: GovorunApp
        get() = application as GovorunApp

    override fun onCreate() {
        super.onCreate()
        savedStateRegistryController.performRestore(null)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_CREATE)
    }

    override fun onServiceConnected() {
        super.onServiceConnected()
        isServiceRunning = true
        windowManager = getSystemService(WINDOW_SERVICE) as WindowManager
        runCatching {
            lifecycleRegistry.currentState = Lifecycle.State.RESUMED
        }

        serviceScope.launch {
            app.ensureEngineReady()
        }
        serviceScope.launch {
            app.settingsRepository.settings.collect { s ->
                if (!isDraggingButton) {
                    if (s.floatingXFraction < 0f) {
                        customButtonX = null
                        customButtonY = null
                    }
                    evaluateVisibilityAndPosition()
                }
            }
        }

        attachOverlay()
        inspectWindows()
        evaluateVisibilityAndPosition()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        inspectWindows()
        evaluateVisibilityAndPosition()
    }

    override fun onInterrupt() {
        cancelOverlayDictation()
    }

    override fun onDestroy() {
        isServiceRunning = false
        serviceScope.launch {
            if (recorder.isRecording.value) recorder.cancel()
            app.engine.cancelLiveSession()
        }
        detachOverlay()
        serviceScope.cancel()
        runCatching {
            lifecycleRegistry.currentState = Lifecycle.State.DESTROYED
        }
        store.clear()
        super.onDestroy()
    }

    private fun inspectWindows() {
        var foundIme = false
        var imeTop = -1
        var govorunIme = false

        val winList = runCatching { windows }.getOrNull().orEmpty()
        for (w in winList) {
            if (w.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD) {
                val rect = Rect()
                w.getBoundsInScreen(rect)
                if (rect.height() > dpToPx(80)) {
                    foundIme = true
                    imeTop = rect.top
                    val pkg = runCatching { w.root?.packageName?.toString() }.getOrNull()
                    if (pkg == packageName) {
                        govorunIme = true
                    }
                }
            }
        }

        isImeVisible = foundIme
        if (imeTop > 0) lastImeTopPx = imeTop
        isGovorunImeActive = govorunIme
    }

    private fun evaluateVisibilityAndPosition() {
        if (isDraggingButton) return
        val current = mode.value
        val settings = app.settingsRepository.settings.value

        // Never auto-hide while actively recording, finalizing, or holding a preview for the user
        if (current == OverlayMode.RECORDING || current == OverlayMode.FINALIZING || current == OverlayMode.PREVIEW) {
            updateWindowLayout(expanded = true)
            return
        }

        // Don't show floating button on top of our own Govorun voice keyboard
        if (isGovorunImeActive) {
            mode.value = OverlayMode.HIDDEN
            updateWindowLayout(expanded = false)
            return
        }

        // Show strictly when the keyboard is open (when floatingOnlyWithKeyboard is enabled),
        // and hide immediately once the user closes the keyboard.
        val shouldShowButton = if (settings.floatingOnlyWithKeyboard) {
            isImeVisible
        } else {
            true
        }

        val nextMode = if (shouldShowButton) OverlayMode.BUTTON else OverlayMode.HIDDEN
        mode.value = nextMode
        updateWindowLayout(expanded = false)
    }

    private inner class DraggableOverlayContainer : FrameLayout(this@GovorunAccessibilityService) {
        private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop
        private var downRawX = 0f
        private var downRawY = 0f
        private var startWinX = 0
        private var startWinY = 0
        private var movedBeyondSlop = false

        override fun onInterceptTouchEvent(ev: MotionEvent?): Boolean {
            return mode.value == OverlayMode.BUTTON
        }

        override fun onTouchEvent(ev: MotionEvent?): Boolean {
            if (ev == null || mode.value != OverlayMode.BUTTON) return false
            val wm = windowManager ?: return false
            val params = overlayParams ?: return false

            when (ev.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    downRawX = ev.rawX
                    downRawY = ev.rawY
                    startWinX = params.x
                    startWinY = params.y
                    movedBeyondSlop = false
                    isDraggingButton = true
                    return true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = ev.rawX - downRawX
                    val dy = ev.rawY - downRawY
                    if (!movedBeyondSlop && kotlin.math.hypot(dx.toDouble(), dy.toDouble()) > touchSlop) {
                        movedBeyondSlop = true
                    }
                    if (movedBeyondSlop) {
                        val (cx, cy) = clampButtonCoords(
                            (startWinX + dx).toInt(),
                            (startWinY + dy).toInt()
                        )
                        if (params.x != cx || params.y != cy) {
                            params.x = cx
                            params.y = cy
                            customButtonX = cx
                            customButtonY = cy
                            runCatching { wm.updateViewLayout(this, params) }
                        }
                    }
                    return true
                }
                MotionEvent.ACTION_UP -> {
                    isDraggingButton = false
                    if (movedBeyondSlop) {
                        persistButtonPosition(params.x, params.y)
                    } else {
                        performClick()
                        startOverlayDictation()
                    }
                    movedBeyondSlop = false
                    return true
                }
                MotionEvent.ACTION_CANCEL -> {
                    isDraggingButton = false
                    movedBeyondSlop = false
                    return true
                }
            }
            return super.onTouchEvent(ev)
        }

        override fun performClick(): Boolean {
            super.performClick()
            return true
        }
    }

    private fun attachOverlay() {
        if (overlayContainer != null) return
        val wm = windowManager ?: return

        val (initX, initY) = computeButtonCoords()
        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = initX
            y = initY
        }

        val composeView = ComposeView(this).apply {
            setViewTreeLifecycleOwner(this@GovorunAccessibilityService)
            setViewTreeViewModelStoreOwner(this@GovorunAccessibilityService)
            setViewTreeSavedStateRegistryOwner(this@GovorunAccessibilityService)
            setViewCompositionStrategy(ViewCompositionStrategy.DisposeOnViewTreeLifecycleDestroyed)
            setContent {
                GovorunTheme(darkTheme = true) {
                    FloatingOverlayContent()
                }
            }
        }

        val container = DraggableOverlayContainer().apply {
            setViewTreeLifecycleOwner(this@GovorunAccessibilityService)
            setViewTreeViewModelStoreOwner(this@GovorunAccessibilityService)
            setViewTreeSavedStateRegistryOwner(this@GovorunAccessibilityService)
            addView(
                composeView,
                FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT,
                    FrameLayout.LayoutParams.WRAP_CONTENT
                )
            )
        }

        overlayParams = params
        overlayView = composeView
        overlayContainer = container
        runCatching { wm.addView(container, params) }
    }

    private fun detachOverlay() {
        val container = overlayContainer ?: return
        overlayContainer = null
        overlayView = null
        overlayParams = null
        runCatching { windowManager?.removeView(container) }
    }

    private fun clampButtonCoords(rawX: Int, rawY: Int): Pair<Int, Int> {
        val screenW = resources.displayMetrics.widthPixels
        val screenH = resources.displayMetrics.heightPixels
        val btnSizePx = dpToPx(62)
        val marginX = dpToPx(4)
        val minY = dpToPx(36)
        val maxX = (screenW - btnSizePx - marginX).coerceAtLeast(marginX)
        val maxY = (screenH - btnSizePx - dpToPx(24)).coerceAtLeast(minY)
        return rawX.coerceIn(marginX, maxX) to rawY.coerceIn(minY, maxY)
    }

    private fun persistButtonPosition(x: Int, y: Int) {
        val screenW = resources.displayMetrics.widthPixels.coerceAtLeast(1)
        val screenH = resources.displayMetrics.heightPixels.coerceAtLeast(1)
        val btnSizePx = dpToPx(62)
        val usableW = (screenW - btnSizePx).coerceAtLeast(1)
        val usableH = (screenH - btnSizePx).coerceAtLeast(1)
        val fx = (x.toFloat() / usableW.toFloat()).coerceIn(0f, 1f)
        val fy = (y.toFloat() / usableH.toFloat()).coerceIn(0f, 1f)
        app.settingsRepository.updateSettings {
            it.copy(floatingXFraction = fx, floatingYFraction = fy)
        }
    }

    private fun computeButtonCoords(): Pair<Int, Int> {
        val screenW = resources.displayMetrics.widthPixels
        val screenH = resources.displayMetrics.heightPixels
        val btnSizePx = dpToPx(62)
        val settings = app.settingsRepository.settings.value

        val cx = customButtonX
        val cy = customButtonY
        if (cx != null && cy != null) {
            return clampButtonCoords(cx, cy)
        }

        if (settings.floatingXFraction >= 0f) {
            val usableW = (screenW - btnSizePx).coerceAtLeast(1)
            val usableH = (screenH - btnSizePx).coerceAtLeast(1)
            val sx = (settings.floatingXFraction * usableW).toInt()
            val sy = (settings.floatingYFraction * usableH).toInt()
            return clampButtonCoords(sx, sy)
        }

        // Default position: right side, just above the open keyboard
        val defaultX = screenW - btnSizePx - dpToPx(12)
        val defaultY = if (isImeVisible && lastImeTopPx > dpToPx(180)) {
            lastImeTopPx - btnSizePx - dpToPx(10)
        } else {
            (screenH * settings.floatingYFraction.coerceIn(0.15f, 0.80f)).toInt()
        }
        return clampButtonCoords(defaultX, defaultY)
    }

    private fun computeExpandedY(): Int {
        val screenH = resources.displayMetrics.heightPixels
        val barHeightPx = dpToPx(150)
        val base = if (isImeVisible && lastImeTopPx > dpToPx(180)) {
            (lastImeTopPx - barHeightPx - dpToPx(8))
        } else {
            val frac = app.settingsRepository.settings.value.floatingYFraction.coerceIn(0.15f, 0.75f)
            (screenH * frac).toInt()
        }
        return base.coerceIn(dpToPx(64), (screenH - barHeightPx - dpToPx(48)).coerceAtLeast(dpToPx(64)))
    }

    private fun updateWindowLayout(expanded: Boolean) {
        val wm = windowManager ?: return
        val container = overlayContainer ?: return
        val params = overlayParams ?: return

        if (mode.value == OverlayMode.HIDDEN) {
            if (container.visibility != android.view.View.GONE) {
                container.visibility = android.view.View.GONE
            }
            return
        }

        if (container.visibility != android.view.View.VISIBLE) {
            container.visibility = android.view.View.VISIBLE
        }

        val targetWidth = if (expanded) {
            WindowManager.LayoutParams.MATCH_PARENT
        } else {
            WindowManager.LayoutParams.WRAP_CONTENT
        }
        val targetGravity = Gravity.TOP or Gravity.START
        val (targetX, targetY) = if (expanded) {
            0 to computeExpandedY()
        } else {
            computeButtonCoords()
        }

        if (params.width != targetWidth ||
            params.gravity != targetGravity ||
            kotlin.math.abs(params.x - targetX) > dpToPx(2) ||
            kotlin.math.abs(params.y - targetY) > dpToPx(2)
        ) {
            params.width = targetWidth
            params.gravity = targetGravity
            params.x = targetX
            params.y = targetY
            runCatching { wm.updateViewLayout(container, params) }
        }
    }

    private fun startOverlayDictation() {
        val hasMic = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED

        if (!hasMic) {
            Toast.makeText(this, "Разрешите микрофон в приложении Говорун", Toast.LENGTH_LONG).show()
            startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return
        }

        if (mode.value == OverlayMode.RECORDING || mode.value == OverlayMode.FINALIZING) return

        vibrateClick(heavy = true)
        errorMessage.value = null
        previewText.value = ""
        mode.value = OverlayMode.RECORDING
        updateWindowLayout(expanded = true)

        serviceScope.launch {
            try {
                app.ensureEngineReady()
                if (app.engine.state.value !is EngineState.Ready) {
                    errorMessage.value = "Модель ещё загружается…"
                    delay(1200)
                    collapseToButton()
                    return@launch
                }

                val settings = app.settingsRepository.settings.value
                app.engine.startLiveSession(
                    languages = settings.languageCode,
                    beamWidth = settings.beamWidth,
                    lowCpu = false
                )
                recorder.start(
                    context = applicationContext,
                    duckMedia = settings.muteMediaWhileRecording,
                    onChunk = { chunk -> app.engine.pushLiveChunk(chunk) },
                    onAutoStop = {
                        serviceScope.launch { finishOverlayDictation(insertImmediately = !settings.tapTextToInsert) }
                    }
                )
            } catch (t: Throwable) {
                errorMessage.value = t.message ?: "Ошибка записи"
                delay(1500)
                collapseToButton()
            }
        }
    }

    private fun finishOverlayDictation(insertImmediately: Boolean) {
        if (mode.value != OverlayMode.RECORDING) return
        vibrateClick()
        mode.value = OverlayMode.FINALIZING
        updateWindowLayout(expanded = true)

        serviceScope.launch {
            try {
                val rec = recorder.stop()
                val res = app.engine.finishLiveSession()
                val settings = app.settingsRepository.settings.value
                val targetPkg = runCatching { rootInActiveWindow?.packageName?.toString() }.getOrNull()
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
                    errorMessage.value = "Речь не обнаружена"
                    delay(900)
                    collapseToButton()
                    return@launch
                }

                previewText.value = processed
                previewLang.value = res.detectedLanguage
                previewDurationSec.value = rec.durationSec
                previewElapsedMs.value = res.elapsedMs

                if (insertImmediately) {
                    insertAndFinish()
                } else {
                    mode.value = OverlayMode.PREVIEW
                    updateWindowLayout(expanded = true)
                }
            } catch (t: Throwable) {
                errorMessage.value = t.message ?: "Ошибка распознавания"
                delay(1200)
                collapseToButton()
            }
        }
    }

    private fun insertAndFinish() {
        val textToInsert = previewText.value
        if (textToInsert.isBlank()) {
            collapseToButton()
            return
        }
        vibrateClick(heavy = true)
        app.settingsRepository.addRecord(
            DictationRecord(
                text = textToInsert.trim(),
                language = previewLang.value.ifBlank { app.settingsRepository.settings.value.languageCode },
                audioDurationSec = previewDurationSec.value,
                recognitionTimeMs = previewElapsedMs.value
            )
        )
        serviceScope.launch {
            insertTextIntoFocusedField(textToInsert)
            collapseToButton()
        }
    }

    private fun cancelOverlayDictation() {
        vibrateClick()
        serviceScope.launch {
            if (recorder.isRecording.value) recorder.cancel()
            app.engine.cancelLiveSession()
            collapseToButton()
        }
    }

    private fun collapseToButton() {
        previewText.value = ""
        errorMessage.value = null
        mode.value = OverlayMode.BUTTON
        inspectWindows()
        evaluateVisibilityAndPosition()
    }

    private fun cycleLanguage() {
        val ready = app.engine.state.value as? EngineState.Ready ?: return
        val choices = LanguageChoice.choices(ready.languages)
        if (choices.size <= 1) return
        val cur = app.settingsRepository.settings.value.languageCode
        val idx = choices.indexOfFirst { it.code == cur }.takeIf { it >= 0 } ?: 0
        val next = choices[(idx + 1) % choices.size]
        app.settingsRepository.updateSettings { it.copy(languageCode = next.code) }
        vibrateClick()
    }

    private fun findFocusedEditableNode(): AccessibilityNodeInfo? {
        val winList = runCatching { windows }.getOrNull().orEmpty()
        for (w in winList) {
            if (w.type != AccessibilityWindowInfo.TYPE_APPLICATION) continue
            val root = runCatching { w.root }.getOrNull() ?: continue
            val focused = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
            if (focused != null && focused.isEditable) {
                return focused
            }
        }
        val activeRoot = runCatching { rootInActiveWindow }.getOrNull()
        val focused = activeRoot?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
        if (focused != null && focused.isEditable) {
            return focused
        }
        return null
    }

    private suspend fun insertTextIntoFocusedField(text: String) {
        val target = findFocusedEditableNode()
        val cm = getSystemService(CLIPBOARD_SERVICE) as? ClipboardManager

        if (target != null && cm != null) {
            val previousClip = runCatching { cm.primaryClip }.getOrNull()
            val newClip = ClipData.newPlainText("Govorun", text).apply {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    description.extras = PersistableBundle().apply {
                        putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true)
                    }
                }
            }
            cm.setPrimaryClip(newClip)

            val pasted = runCatching {
                target.performAction(AccessibilityNodeInfo.ACTION_PASTE)
            }.getOrDefault(false)

            if (pasted) {
                delay(220)
                runCatching {
                    if (previousClip != null) {
                        cm.setPrimaryClip(previousClip)
                    } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                        cm.clearPrimaryClip()
                    }
                }
                return
            }

            // Fallback to ACTION_SET_TEXT preserving existing draft
            val existing = target.text?.toString().orEmpty()
            val selStart = target.textSelectionStart.coerceIn(0, existing.length)
            val selEnd = target.textSelectionEnd.coerceIn(selStart, existing.length)
            val merged = if (existing.isEmpty()) {
                text
            } else {
                existing.substring(0, selStart) + text + existing.substring(selEnd)
            }
            val args = Bundle().apply {
                putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, merged)
            }
            val setOk = runCatching {
                target.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)
            }.getOrDefault(false)

            if (setOk) {
                runCatching {
                    if (previousClip != null) cm.setPrimaryClip(previousClip)
                }
                return
            }
        }

        // Last resort: keep in clipboard and inform user
        cm?.setPrimaryClip(ClipData.newPlainText("Govorun", text))
        Toast.makeText(this, "Скопировано — нажмите «Вставить»", Toast.LENGTH_SHORT).show()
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
            vibrator?.vibrate(
                VibrationEffect.createOneShot(if (heavy) 22L else 12L, VibrationEffect.DEFAULT_AMPLITUDE)
            )
        }
    }

    private fun dpToPx(dp: Int): Int = (dp * resources.displayMetrics.density).toInt()

    @Composable
    private fun FloatingOverlayContent() {
        val currentMode by mode.collectAsState()
        val settings by app.settingsRepository.settings.collectAsState()
        val engineState by app.engine.state.collectAsState()
        val live by app.engine.liveTranscript.collectAsState()
        val level by recorder.level.collectAsState()
        val elapsed by recorder.elapsedSec.collectAsState()
        val readyPreview by previewText.collectAsState()
        val readyElapsedMs by previewElapsedMs.collectAsState()
        val err by errorMessage.collectAsState()

        when (currentMode) {
            OverlayMode.HIDDEN -> Unit

            OverlayMode.BUTTON -> {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .padding(4.dp)
                        .size(54.dp)
                        .shadow(10.dp, CircleShape, ambientColor = TelegramBlue, spotColor = TelegramBlue)
                        .clip(CircleShape)
                        .background(
                            Brush.linearGradient(
                                colors = listOf(TelegramBlue, GovorunIndigo)
                            )
                        )
                        .border(1.5.dp, Color.White.copy(alpha = 0.28f), CircleShape)
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Mic,
                        contentDescription = "Говорун — диктовка",
                        tint = Color.White,
                        modifier = Modifier.size(26.dp)
                    )
                }
            }

            OverlayMode.RECORDING,
            OverlayMode.FINALIZING,
            OverlayMode.PREVIEW -> {
                val isRecording = currentMode == OverlayMode.RECORDING
                val isFinalizing = currentMode == OverlayMode.FINALIZING
                val isPreview = currentMode == OverlayMode.PREVIEW

                val readyLangs = (engineState as? EngineState.Ready)?.languages.orEmpty()
                val langChoices = LanguageChoice.choices(readyLangs)
                val langLabel = langChoices.firstOrNull { it.code == settings.languageCode }?.shortTitle ?: "RU"

                val pulseTransition = rememberInfiniteTransition(label = "recDot")
                val dotAlpha by pulseTransition.animateFloat(
                    initialValue = 0.35f,
                    targetValue = 1f,
                    animationSpec = infiniteRepeatable(
                        animation = tween(600),
                        repeatMode = RepeatMode.Reverse
                    ),
                    label = "dotAlpha"
                )

                val displayText = when {
                    !err.isNullOrBlank() -> err!!
                    isPreview -> readyPreview.trim()
                    else -> live.fullText
                }

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 10.dp, vertical = 4.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    // Top Telegram-style frosted glass live-transcription bar
                    // Tap anywhere on the text bar to insert directly into the chat!
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .shadow(14.dp, RoundedCornerShape(24.dp), ambientColor = GovorunCyan, spotColor = TelegramBlue)
                            .clip(RoundedCornerShape(24.dp))
                            .background(GlassBg)
                            .border(
                                width = 1.5.dp,
                                brush = Brush.horizontalGradient(
                                    colors = if (isPreview) {
                                        listOf(GovorunEmerald, GovorunCyan, TelegramBlue)
                                    } else {
                                        listOf(
                                            GovorunCyan.copy(alpha = 0.85f),
                                            TelegramBlue.copy(alpha = 0.9f),
                                            GovorunIndigo.copy(alpha = 0.85f)
                                        )
                                    }
                                ),
                                shape = RoundedCornerShape(24.dp)
                            )
                            .clickable(enabled = !isFinalizing) {
                                if (isRecording) {
                                    // Direct 1-tap on live text = finish & insert immediately!
                                    finishOverlayDictation(insertImmediately = true)
                                } else if (isPreview) {
                                    insertAndFinish()
                                }
                            }
                            .padding(horizontal = 16.dp, vertical = 12.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                if (displayText.isEmpty()) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Text(
                                            text = if (isFinalizing) "Дописываю знаки препинания…" else "Слушаю… говорите",
                                            color = Color(0xFF94A3B8),
                                            fontSize = 15.sp,
                                            maxLines = 1
                                        )
                                    }
                                } else {
                                    Text(
                                        text = buildAnnotatedString {
                                            if (isPreview || !err.isNullOrBlank()) {
                                                withStyle(SpanStyle(color = Color.White, fontWeight = FontWeight.Medium)) {
                                                    append(displayText)
                                                }
                                            } else {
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
                                            }
                                        },
                                        fontSize = 16.sp,
                                        lineHeight = 21.sp,
                                        maxLines = 3,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }

                                if (isPreview) {
                                    Spacer(modifier = Modifier.height(2.dp))
                                    Text(
                                        text = "Нажмите на текст, чтобы вставить",
                                        color = GovorunCyan,
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.Medium
                                    )
                                }
                            }

                            // Pill action badge on right of glass bar
                            Surface(
                                shape = CircleShape,
                                color = if (isPreview) GovorunEmerald else TelegramBlue,
                                modifier = Modifier.size(34.dp)
                            ) {
                                Box(contentAlignment = Alignment.Center) {
                                    if (isFinalizing) {
                                        CircularProgressIndicator(
                                            color = Color.White,
                                            strokeWidth = 2.dp,
                                            modifier = Modifier.size(16.dp)
                                        )
                                    } else {
                                        Icon(
                                            imageVector = Icons.Rounded.Check,
                                            contentDescription = "Вставить текст",
                                            tint = Color.White,
                                            modifier = Modifier.size(20.dp)
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // Bottom compact control bar (● timer | Отмена | RU | big blue action button)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(22.dp))
                            .background(ControlBarBg)
                            .border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(22.dp))
                            .padding(start = 14.dp, end = 6.dp, top = 5.dp, bottom = 5.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        // Left: red pulsing dot + timer or mini wave
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.weight(1f)
                        ) {
                            if (isRecording) {
                                Box(
                                    modifier = Modifier
                                        .size(9.dp)
                                        .alpha(dotAlpha)
                                        .clip(CircleShape)
                                        .background(GovorunCoral)
                                )
                                Spacer(modifier = Modifier.width(8.dp))
                                val mins = elapsed.toInt() / 60
                                val secs = elapsed.toInt() % 60
                                val tenths = ((elapsed * 10).toInt()) % 10
                                Text(
                                    text = String.format("%d:%02d,%d", mins, secs, tenths),
                                    color = Color.White,
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Medium
                                )
                                Spacer(modifier = Modifier.width(8.dp))
                                VoiceWaveCanvas(
                                    style = settings.animationStyle,
                                    level = level,
                                    isActive = true,
                                    isProcessing = false,
                                    modifier = Modifier
                                        .width(46.dp)
                                        .height(22.dp)
                                )
                            } else {
                                Text(
                                    text = if (isPreview) "Готово · ${readyElapsedMs} мс" else "Обработка…",
                                    color = GovorunEmerald,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Medium
                                )
                            }
                        }

                        // Center: Отмена
                        Text(
                            text = "Отмена",
                            color = Color(0xFF60A5FA),
                            fontSize = 14.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier
                                .clip(RoundedCornerShape(12.dp))
                                .clickable { cancelOverlayDictation() }
                                .padding(horizontal = 12.dp, vertical = 8.dp)
                        )

                        Spacer(modifier = Modifier.width(4.dp))

                        // Language badge
                        Surface(
                            shape = RoundedCornerShape(10.dp),
                            color = Color.White.copy(alpha = 0.08f),
                            modifier = Modifier.clickable(enabled = !isRecording) { cycleLanguage() }
                        ) {
                            Text(
                                text = langLabel,
                                color = GovorunCyan,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 5.dp)
                            )
                        }

                        Spacer(modifier = Modifier.width(8.dp))

                        // Right: big circular Telegram-style primary button
                        val actionBg by animateColorAsState(
                            targetValue = when {
                                isPreview -> GovorunEmerald
                                isRecording -> TelegramBlue
                                else -> Color(0xFF334155)
                            },
                            label = "overlayActionBg"
                        )
                        Box(
                            contentAlignment = Alignment.Center,
                            modifier = Modifier
                                .size(46.dp)
                                .clip(CircleShape)
                                .background(actionBg)
                                .clickable(enabled = !isFinalizing) {
                                    when {
                                        isRecording -> finishOverlayDictation(
                                            insertImmediately = !settings.tapTextToInsert
                                        )
                                        isPreview -> insertAndFinish()
                                    }
                                }
                        ) {
                            when {
                                isFinalizing -> CircularProgressIndicator(
                                    color = Color.White,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(20.dp)
                                )
                                isPreview -> Icon(
                                    imageVector = Icons.Rounded.Check,
                                    contentDescription = "Вставить",
                                    tint = Color.White,
                                    modifier = Modifier.size(24.dp)
                                )
                                else -> Icon(
                                    imageVector = Icons.Rounded.Stop,
                                    contentDescription = "Остановить запись",
                                    tint = Color.White,
                                    modifier = Modifier.size(22.dp)
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
