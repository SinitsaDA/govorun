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
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Keyboard
import androidx.compose.material.icons.rounded.Mic
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material.icons.rounded.Stop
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

        // RECOMMENDED MODE: Floating mic button + live glass bar above standard keyboard!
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
                        modifier = Modifier.size(20.dp)
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = "Кнопка поверх клавиатуры",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold
                    )
                    Spacer(modifier = Modifier.weight(1f))
                    Surface(
                        shape = RoundedCornerShape(50),
                        color = if (isFloatingEnabled) {
                            GovorunEmerald.copy(alpha = 0.16f)
                        } else {
                            MaterialTheme.colorScheme.primaryContainer
                        }
                    ) {
                        Text(
                            text = if (isFloatingEnabled) "Включена" else "Удобнее всего",
                            color = if (isFloatingEnabled) GovorunEmerald else MaterialTheme.colorScheme.onPrimaryContainer,
                            style = MaterialTheme.typography.labelSmall,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp)
                        )
                    }
                }

                Text(
                    text = "Вы остаётесь на своей обычной клавиатуре (Samsung, Gboard и др.). Над ней появляется синяя кнопка микрофона и живая строка с расшифровкой — нажмите на текст, и он сразу вставится в чат.",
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
                    done = isFloatingEnabled,
                    title = "2. Включить кнопку Говорун",
                    subtitle = "Спец. возможности → Установленные приложения → «Говорун — кнопка поверх клавиатуры» → Вкл.",
                    actionLabel = if (isFloatingEnabled) "Активна" else "Включить",
                    onAction = onOpenAccessibilitySettings
                )

                if (!isFloatingEnabled) {
                    Surface(
                        color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.55f),
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Text(
                                text = "Если Android пишет «Ограниченная настройка» (для APK вне Google Play):",
                                style = MaterialTheme.typography.labelMedium,
                                fontWeight = FontWeight.SemiBold
                            )
                            Text(
                                text = "Нажмите кнопку ниже → в правом верхнем углу нажмите ⋮ → «Разрешить ограниченные настройки», затем вернитесь и включите шаг 2.",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            OutlinedButton(onClick = onOpenAppInfo) {
                                Text("Открыть «О приложении» (разрешить настройки)")
                            }
                        }
                    }
                }
            }
        }

        // Built-in test field (works directly with the floating button right above standard keyboard!)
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
                    text = "Поле для проверки",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    text = "Нажмите на поле ниже: откроется ваша обычная клавиатура, а над ней появится синяя кнопка микрофона «Говорун». Или проверьте микрофон кнопкой «Диктовать».",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                OutlinedTextField(
                    value = testText,
                    onValueChange = onTestTextChange,
                    placeholder = { Text("Нажмите сюда и продиктуйте фразу…") },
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
                        .height(44.dp)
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
            }
        }

        // Secondary mode: standalone Voice Keyboard (IME)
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
                    text = "Альтернатива: отдельная клавиатура «Говорун»",
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    text = "Не требует «Специальных возможностей». Переключается значком клавиатуры в нижнем углу экрана.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                HorizontalDivider()
                SetupStepRow(
                    done = isImeEnabled,
                    title = "Клавиатура «Говорун (голос)»",
                    subtitle = if (isImeSelected) "Сейчас выбрана активной." else "Включается в списке клавиатур Android.",
                    actionLabel = if (isImeEnabled) "Включена" else "Включить",
                    onAction = onOpenImeSettings
                )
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
