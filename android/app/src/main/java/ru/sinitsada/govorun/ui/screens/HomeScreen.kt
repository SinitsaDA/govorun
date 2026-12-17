package ru.sinitsada.govorun.ui.screens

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
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import ru.sinitsada.govorun.asr.EngineState
import ru.sinitsada.govorun.model.AnimationStyle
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

        // PRIMARY HERO CARD: Full standalone keyboard (letters + numbers + symbols + emoji + built-in live voice bar!)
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
                        imageVector = Icons.Rounded.Keyboard,
                        contentDescription = null,
                        tint = GovorunCyan,
                        modifier = Modifier.size(22.dp)
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = "Клавиатура Говорун",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold
                    )
                    Spacer(modifier = Modifier.weight(1f))
                    Surface(
                        shape = RoundedCornerShape(50),
                        color = if (hasMicPermission && isImeEnabled && isImeSelected) {
                            GovorunEmerald.copy(alpha = 0.16f)
                        } else {
                            MaterialTheme.colorScheme.primaryContainer
                        }
                    ) {
                        Text(
                            text = if (hasMicPermission && isImeEnabled && isImeSelected) "Готова" else "3 простых шага",
                            color = if (hasMicPermission && isImeEnabled && isImeSelected) {
                                GovorunEmerald
                            } else {
                                MaterialTheme.colorScheme.onPrimaryContainer
                            },
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
                        )
                    }
                }

                Text(
                    text = "Полноценная русская и английская клавиатура с цифрами, символами, эмодзи и встроенной кнопкой «Голос» с живой расшифровкой — без сложных разрешений и переключений.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                SetupStepRow(
                    done = hasMicPermission,
                    title = "1. Доступ к микрофону",
                    subtitle = "Голос распознаётся только локально на телефоне.",
                    actionLabel = if (hasMicPermission) "Разрешено" else "Разрешить",
                    onAction = onRequestMicPermission
                )

                SetupStepRow(
                    done = isImeEnabled,
                    title = "2. Включить «Клавиатура Говорун»",
                    subtitle = "Откроются клавиатуры Android — поставьте переключатель напротив «Клавиатура Говорун».",
                    actionLabel = if (isImeEnabled) "Включена" else "Включить",
                    onAction = onOpenImeSettings
                )

                SetupStepRow(
                    done = isImeSelected,
                    title = "3. Выбрать основной клавиатурой",
                    subtitle = "Выберите «Клавиатура Говорун» в списке — и можно сразу печатать и диктовать в любом чате.",
                    actionLabel = if (isImeSelected) "Выбрана" else "Выбрать",
                    onAction = onShowImePicker
                )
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

        // OPTIONAL SECONDARY MODE: Floating button above Samsung Keyboard / Gboard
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
                        imageVector = Icons.Rounded.AutoAwesome,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(18.dp)
                    )
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(
                        text = "Дополнительно: кнопка поверх другой клавиатуры",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold
                    )
                }
                Text(
                    text = "Если хотите остаться на Клавиатуре Samsung или Gboard, можно включить плавающую кнопку Говорун через «Специальные возможности».",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                HorizontalDivider()
                SetupStepRow(
                    done = isFloatingEnabled,
                    title = "Плавающая кнопка Говорун",
                    subtitle = "Установленные приложения → «Говорун — кнопка поверх клавиатуры»",
                    actionLabel = if (isFloatingEnabled) "Включена" else "Настроить",
                    onAction = onOpenAccessibilitySettings
                )
                if (!isFloatingEnabled) {
                    OutlinedButton(onClick = onOpenAppInfo) {
                        Text("Если заблокировано: открыть «О приложении» (⋮)")
                    }
                }
            }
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
