package ru.sinitsada.govorun.ui.screens

import android.os.Build
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AudioFile
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Keyboard
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material.icons.rounded.Stop
import androidx.compose.material.icons.rounded.VerifiedUser
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import ru.sinitsada.govorun.asr.EngineState
import ru.sinitsada.govorun.model.AnimationStyle
import ru.sinitsada.govorun.model.SetupMode
import ru.sinitsada.govorun.ui.components.VoiceWaveCanvas
import ru.sinitsada.govorun.ui.theme.GovorunCoral
import ru.sinitsada.govorun.ui.theme.GovorunCyan
import ru.sinitsada.govorun.ui.theme.GovorunEmerald

@Composable
fun HomeScreen(
    engineState: EngineState,
    libraryVersion: Int,
    hasMicPermission: Boolean,
    isFloatingEnabled: Boolean,
    isImeEnabled: Boolean,
    isImeSelected: Boolean,
    onboardingCompleted: Boolean,
    preferredSetupMode: SetupMode,
    animationStyle: AnimationStyle,
    testText: String,
    onTestTextChange: (String) -> Unit,
    isRecordingTest: Boolean,
    isProcessingTest: Boolean,
    testLevel: Float,
    testStatus: String?,
    isTranscribingFile: Boolean,
    fileTranscribeName: String?,
    fileTranscribeResult: String,
    fileTranscribeError: String?,
    selfCheckReport: List<String>,
    onSelectSetupMode: (SetupMode) -> Unit,
    onCompleteOnboarding: () -> Unit,
    onReopenOnboarding: () -> Unit,
    onPickAudioFile: () -> Unit,
    onCopyFileResult: (String) -> Unit,
    onRunSelfCheck: () -> Unit,
    onRequestMicPermission: () -> Unit,
    onOpenAppInfo: () -> Unit,
    onOpenAccessibilitySettings: () -> Unit,
    onOpenImeSettings: () -> Unit,
    onShowImePicker: () -> Unit,
    onToggleTestRecording: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Engine status card
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(modifier = Modifier.padding(16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = "Говорун",
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Bold
                    )
                    Spacer(modifier = Modifier.weight(1f))
                    val badgeText = when (engineState) {
                        is EngineState.Ready -> "Готов · ${engineState.bigCores} ядер"
                        is EngineState.Loading -> "Загрузка…"
                        is EngineState.Error -> "Ошибка"
                        EngineState.Idle -> "Инициализация"
                    }
                    Surface(
                        shape = RoundedCornerShape(50),
                        color = when (engineState) {
                            is EngineState.Ready -> GovorunEmerald.copy(alpha = 0.16f)
                            is EngineState.Error -> GovorunCoral.copy(alpha = 0.16f)
                            else -> MaterialTheme.colorScheme.primaryContainer
                        }
                    ) {
                        Text(
                            text = badgeText,
                            color = when (engineState) {
                                is EngineState.Ready -> GovorunEmerald
                                is EngineState.Error -> GovorunCoral
                                else -> MaterialTheme.colorScheme.onPrimaryContainer
                            },
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                        )
                    }
                }
                Spacer(modifier = Modifier.height(6.dp))
                val detail = when (engineState) {
                    is EngineState.Ready ->
                        "Локальный движок tinyasr v$libraryVersion · модель «${engineState.modelId}» (${engineState.languages.joinToString(", ")})"
                    is EngineState.Loading -> engineState.message
                    is EngineState.Error -> engineState.message
                    EngineState.Idle -> "Подготовка локальной нейросети распознавания речи…"
                }
                Text(
                    text = detail,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }

        val showWizard = !onboardingCompleted && !(hasMicPermission && (isImeSelected || isFloatingEnabled))

        if (showWizard) {
            OnboardingWizardCard(
                preferredSetupMode = preferredSetupMode,
                hasMicPermission = hasMicPermission,
                isImeEnabled = isImeEnabled,
                isImeSelected = isImeSelected,
                isFloatingEnabled = isFloatingEnabled,
                onSelectMode = onSelectSetupMode,
                onRequestMicPermission = onRequestMicPermission,
                onOpenImeSettings = onOpenImeSettings,
                onShowImePicker = onShowImePicker,
                onOpenAppInfo = onOpenAppInfo,
                onOpenAccessibilitySettings = onOpenAccessibilitySettings,
                onComplete = onCompleteOnboarding
            )
        } else {
            // Compact active-mode summary card with quick access to switch mode
            val activeKeyboardReady = hasMicPermission && isImeEnabled && isImeSelected
            val activeFloatingReady = hasMicPermission && isFloatingEnabled
            val prefersFloating = preferredSetupMode == SetupMode.FLOATING || (!activeKeyboardReady && activeFloatingReady)

            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                shape = RoundedCornerShape(20.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            imageVector = if (prefersFloating) Icons.Rounded.AutoAwesome else Icons.Rounded.Keyboard,
                            contentDescription = null,
                            tint = GovorunCyan,
                            modifier = Modifier.size(22.dp)
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = if (prefersFloating) "Плавающая кнопка Говорун" else "Клавиатура Говорун",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.weight(1f)
                        )
                        val isReady = if (prefersFloating) activeFloatingReady else activeKeyboardReady
                        Surface(
                            shape = RoundedCornerShape(50),
                            color = if (isReady) GovorunEmerald.copy(alpha = 0.16f) else MaterialTheme.colorScheme.primaryContainer
                        ) {
                            Text(
                                text = if (isReady) "Готова" else "Нужна настройка",
                                color = if (isReady) GovorunEmerald else MaterialTheme.colorScheme.onPrimaryContainer,
                                style = MaterialTheme.typography.labelSmall,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
                            )
                        }
                    }

                    if (!hasMicPermission) {
                        SetupStepRow(
                            done = false,
                            title = "Доступ к микрофону",
                            subtitle = "Голос распознаётся только локально на телефоне.",
                            actionLabel = "Разрешить",
                            onAction = onRequestMicPermission
                        )
                    }

                    if (prefersFloating) {
                        SetupStepRow(
                            done = isFloatingEnabled,
                            title = "Плавающая кнопка поверх клавиатуры",
                            subtitle = "Установленные приложения → «Говорун — кнопка поверх клавиатуры»",
                            actionLabel = if (isFloatingEnabled) "Включена" else "Настроить",
                            onAction = onOpenAccessibilitySettings
                        )
                        if (!isFloatingEnabled && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            OutlinedButton(onClick = onOpenAppInfo) {
                                Text("Если заблокировано: открыть «О приложении» (⋮)")
                            }
                        }
                    } else {
                        if (!isImeEnabled) {
                            SetupStepRow(
                                done = false,
                                title = "Включить «Клавиатура Говорун»",
                                subtitle = "Поставьте переключатель напротив «Клавиатура Говорун».",
                                actionLabel = "Включить",
                                onAction = onOpenImeSettings
                            )
                        }
                        if (!isImeSelected) {
                            SetupStepRow(
                                done = false,
                                title = "Выбрать основной клавиатурой",
                                subtitle = "Выберите «Клавиатура Говорун» в списке клавиатур.",
                                actionLabel = "Выбрать",
                                onAction = onShowImePicker
                            )
                        }
                        if (activeKeyboardReady) {
                            Text(
                                text = "Полноценная русская и английская клавиатура с живой голосовой печатью активна. Просто нажмите на любое поле ввода.",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End
                    ) {
                        TextButton(onClick = onReopenOnboarding) {
                            Text("Сменить способ ввода (Мастер)")
                        }
                    }
                }
            }
        }

        // Built-in test field
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    text = "Проверить клавиатуру и голос",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    text = "Нажмите на поле ниже, чтобы открыть Клавиатуру Говорун: попробуйте набирать буквы, цифры и нажать синюю кнопку «Голос» в правом верхнем углу клавиатуры.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                OutlinedTextField(
                    value = testText,
                    onValueChange = onTestTextChange,
                    placeholder = { Text("Нажмите сюда — откроется клавиатура…") },
                    minLines = 3,
                    maxLines = 6,
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth()
                )

                VoiceWaveCanvas(
                    style = animationStyle,
                    level = testLevel,
                    isActive = isRecordingTest,
                    isProcessing = isProcessingTest,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(40.dp)
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Button(
                        onClick = onToggleTestRecording,
                        enabled = !isProcessingTest && engineState is EngineState.Ready,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = if (isRecordingTest) GovorunCoral else MaterialTheme.colorScheme.primary
                        ),
                        modifier = Modifier.weight(1f)
                    ) {
                        if (isProcessingTest) {
                            CircularProgressIndicator(
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(18.dp),
                                color = MaterialTheme.colorScheme.onPrimary
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Text("Распознаю…")
                        } else if (isRecordingTest) {
                            Icon(Icons.Rounded.Stop, contentDescription = null)
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Стоп")
                        } else {
                            Icon(Icons.Rounded.Mic, contentDescription = null)
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Тест микрофона")
                        }
                    }

                    FilledTonalButton(onClick = onShowImePicker) {
                        Icon(Icons.Rounded.Keyboard, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Клавиатуры")
                    }
                }

                if (!testStatus.isNullOrBlank()) {
                    Text(
                        text = testStatus,
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.primary
                    )
                }

                HorizontalDivider()

                OutlinedButton(
                    onClick = onRunSelfCheck,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Icon(Icons.Rounded.VerifiedUser, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Проверить, всё ли работает")
                }

                if (selfCheckReport.isNotEmpty()) {
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.5f),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(10.dp),
                            verticalArrangement = Arrangement.spacedBy(3.dp)
                        ) {
                            for (line in selfCheckReport) {
                                Text(
                                    text = line,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = when {
                                        line.startsWith("✗") -> GovorunCoral
                                        line.startsWith("!") -> MaterialTheme.colorScheme.tertiary
                                        else -> GovorunEmerald
                                    }
                                )
                            }
                        }
                    }
                }
            }
        }

        // Audio File / Telegram Voice Note local transcription (v2.0.0)
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(
                        imageVector = Icons.Rounded.AudioFile,
                        contentDescription = null,
                        tint = GovorunCyan,
                        modifier = Modifier.size(20.dp)
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = "Расшифровка аудиофайлов и голосовых",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold
                    )
                }
                Text(
                    text = "Выберите файл (MP3, OGG, M4A, WAV) или нажмите «Поделиться» на голосовом сообщении в Telegram/WhatsApp → Говорун. Расшифровка идёт 100% локально.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                Button(
                    onClick = onPickAudioFile,
                    enabled = !isTranscribingFile && engineState is EngineState.Ready,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    if (isTranscribingFile) {
                        CircularProgressIndicator(
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(18.dp),
                            color = MaterialTheme.colorScheme.onPrimary
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text("Расшифровываю ${fileTranscribeName.orEmpty()}…")
                    } else {
                        Icon(Icons.Rounded.AudioFile, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Выбрать аудиофайл")
                    }
                }

                if (!fileTranscribeError.isNullOrBlank()) {
                    Text(
                        text = fileTranscribeError,
                        style = MaterialTheme.typography.bodySmall,
                        color = GovorunCoral
                    )
                }

                if (fileTranscribeResult.isNotBlank()) {
                    Surface(
                        shape = RoundedCornerShape(12.dp),
                        color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.55f),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    text = fileTranscribeName ?: "Результат",
                                    style = MaterialTheme.typography.labelMedium,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.weight(1f)
                                )
                                FilledTonalButton(onClick = { onCopyFileResult(fileTranscribeResult) }) {
                                    Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
                                    Spacer(modifier = Modifier.width(4.dp))
                                    Text("Копировать")
                                }
                            }
                            Text(
                                text = fileTranscribeResult,
                                style = MaterialTheme.typography.bodyMedium
                            )
                        }
                    }
                }
            }
        }

    }
}

@Composable
private fun OnboardingWizardCard(
    preferredSetupMode: SetupMode,
    hasMicPermission: Boolean,
    isImeEnabled: Boolean,
    isImeSelected: Boolean,
    isFloatingEnabled: Boolean,
    onSelectMode: (SetupMode) -> Unit,
    onRequestMicPermission: () -> Unit,
    onOpenImeSettings: () -> Unit,
    onShowImePicker: () -> Unit,
    onOpenAppInfo: () -> Unit,
    onOpenAccessibilitySettings: () -> Unit,
    onComplete: () -> Unit
) {
    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        shape = RoundedCornerShape(20.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    imageVector = Icons.Rounded.AutoAwesome,
                    contentDescription = null,
                    tint = GovorunCyan,
                    modifier = Modifier.size(22.dp)
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(
                    text = "Быстрая настройка",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
            }

            when (preferredSetupMode) {
                SetupMode.UNDECIDED -> {
                    Text(
                        text = "Выберите удобный способ диктовки — покажем только нужные шаги без лишних разрешений:",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )

                    ModeChoiceCard(
                        icon = Icons.Rounded.Keyboard,
                        title = "Клавиатура Говорун",
                        badge = "Рекомендуется · 2 шага",
                        description = "Русская и английская клавиатура + живая голосовая печать прямо в чате. Не требует «Ограниченных настроек» и Спецвозможностей.",
                        highlighted = true,
                        onClick = { onSelectMode(SetupMode.KEYBOARD) }
                    )

                    ModeChoiceCard(
                        icon = Icons.Rounded.AutoAwesome,
                        title = "Плавающая кнопка поверх моей клавиатуры",
                        badge = "Samsung / Gboard",
                        description = "Оставляете свою привычную клавиатуру, а сверху появляется кнопка микрофона. На Android 13+ нужно 1 раз разрешить «Ограниченные настройки».",
                        highlighted = false,
                        onClick = { onSelectMode(SetupMode.FLOATING) }
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.End
                    ) {
                        TextButton(onClick = onComplete) {
                            Text("Пропустить (настрою позже)")
                        }
                    }
                }

                SetupMode.KEYBOARD -> {
                    Text(
                        text = "Клавиатура Говорун — без сложных разрешений и «Ограниченных настроек»:",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )

                    SetupStepRow(
                        done = hasMicPermission,
                        title = "1. Доступ к микрофону",
                        subtitle = "Речь распознаётся только локально на телефоне.",
                        actionLabel = if (hasMicPermission) "Готово" else "Разрешить",
                        onAction = onRequestMicPermission
                    )

                    SetupStepRow(
                        done = isImeEnabled,
                        title = "2. Включить «Клавиатура Говорун»",
                        subtitle = "Поставьте переключатель напротив «Клавиатура Говорун».",
                        actionLabel = if (isImeEnabled) "Включена" else "Включить",
                        onAction = onOpenImeSettings
                    )

                    SetupStepRow(
                        done = isImeSelected,
                        title = "3. Выбрать клавиатурой",
                        subtitle = "Нажмите и выберите «Клавиатура Говорун» в списке.",
                        actionLabel = if (isImeSelected) "Выбрана" else "Выбрать",
                        onAction = onShowImePicker
                    )

                    val allDone = hasMicPermission && isImeEnabled && isImeSelected
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        TextButton(onClick = { onSelectMode(SetupMode.UNDECIDED) }) {
                            Text("Назад")
                        }
                        Spacer(modifier = Modifier.weight(1f))
                        Button(
                            onClick = onComplete,
                            colors = if (allDone) ButtonDefaults.buttonColors(containerColor = GovorunEmerald) else ButtonDefaults.buttonColors()
                        ) {
                            Text(if (allDone) "Готово — начать работу" else "Перейти к Говоруну")
                        }
                    }
                }

                SetupMode.FLOATING -> {
                    Text(
                        text = "Плавающая кнопка поверх вашей клавиатуры (Samsung / Gboard):",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )

                    SetupStepRow(
                        done = hasMicPermission,
                        title = "1. Доступ к микрофону",
                        subtitle = "Речь распознаётся только локально на телефоне.",
                        actionLabel = if (hasMicPermission) "Готово" else "Разрешить",
                        onAction = onRequestMicPermission
                    )

                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && !isFloatingEnabled) {
                        SetupStepRow(
                            done = false,
                            title = "2. Снять блок Android 13+",
                            subtitle = "Нажмите «Открыть», затем три точки (⋮) в правом верхнем углу → «Разрешить ограниченные настройки».",
                            actionLabel = "Открыть",
                            onAction = onOpenAppInfo
                        )
                    }

                    val stepNum = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && !isFloatingEnabled) "3." else "2."
                    SetupStepRow(
                        done = isFloatingEnabled,
                        title = "$stepNum Включить плавающую кнопку",
                        subtitle = "Установленные приложения → «Говорун — кнопка поверх клавиатуры» → Вкл.",
                        actionLabel = if (isFloatingEnabled) "Включена" else "Включить",
                        onAction = onOpenAccessibilitySettings
                    )

                    val allDone = hasMicPermission && isFloatingEnabled
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        TextButton(onClick = { onSelectMode(SetupMode.UNDECIDED) }) {
                            Text("Назад")
                        }
                        Spacer(modifier = Modifier.weight(1f))
                        Button(
                            onClick = onComplete,
                            colors = if (allDone) ButtonDefaults.buttonColors(containerColor = GovorunEmerald) else ButtonDefaults.buttonColors()
                        ) {
                            Text(if (allDone) "Готово — начать работу" else "Перейти к Говоруну")
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ModeChoiceCard(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    title: String,
    badge: String,
    description: String,
    highlighted: Boolean,
    onClick: () -> Unit
) {
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = if (highlighted) {
            MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.35f)
        } else {
            MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.45f)
        },
        border = BorderStroke(
            width = if (highlighted) 1.5.dp else 1.dp,
            color = if (highlighted) GovorunCyan else MaterialTheme.colorScheme.outlineVariant
        ),
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = if (highlighted) GovorunCyan else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(20.dp)
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f)
                )
            }
            Surface(
                shape = RoundedCornerShape(50),
                color = if (highlighted) GovorunEmerald.copy(alpha = 0.18f) else MaterialTheme.colorScheme.surface
            ) {
                Text(
                    text = badge,
                    color = if (highlighted) GovorunEmerald else MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
                )
            }
            Text(
                text = description,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}

@Composable
private fun SetupStepRow(
    done: Boolean,
    title: String,
    subtitle: String,
    actionLabel: String,
    onAction: () -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Icon(
            imageVector = if (done) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked,
            contentDescription = null,
            tint = if (done) GovorunEmerald else MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(22.dp)
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = FontWeight.Medium
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        FilledTonalButton(onClick = onAction) {
            Text(actionLabel)
        }
    }
}
