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
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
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
import ru.sinitsada.govorun.ui.theme.GovorunEmerald

@Composable
fun HomeScreen(
    engineState: EngineState,
    libraryVersion: Int,
    hasMicPermission: Boolean,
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

        // Setup checklist
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Text(
                    text = "Подключение клавиатуры",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )

                SetupStepRow(
                    done = hasMicPermission,
                    title = "1. Доступ к микрофону",
                    subtitle = "Нужен для записи голоса. Звук распознаётся только на телефоне.",
                    actionLabel = if (hasMicPermission) "Разрешено" else "Разрешить",
                    onAction = onRequestMicPermission
                )

                SetupStepRow(
                    done = isImeEnabled,
                    title = "2. Включить клавиатуру «Говорун»",
                    subtitle = "Откройте настройки клавиатур Android и активируйте «Говорун (голос)».",
                    actionLabel = if (isImeEnabled) "Включена" else "Открыть",
                    onAction = onOpenImeSettings
                )

                SetupStepRow(
                    done = isImeSelected,
                    title = "3. Выбрать клавиатуру для ввода",
                    subtitle = "Нажмите на значок глобуса в любой программе или выберите прямо сейчас.",
                    actionLabel = if (isImeSelected) "Активна" else "Выбрать",
                    onAction = onShowImePicker
                )
            }
        }

        // Built-in test dictation area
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
                    text = "Проверка диктовки",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                Text(
                    text = "Нажмите на поле ниже, чтобы проверить голосовую клавиатуру, или протестируйте распознавание кнопкой «Диктовать».",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                OutlinedTextField(
                    value = testText,
                    onValueChange = onTestTextChange,
                    placeholder = { Text("Здесь появится распознанный текст со знаками препинания…") },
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
                        .height(48.dp)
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
                            Text("Диктовать")
                        }
                    }

                    FilledTonalButton(onClick = onShowImePicker) {
                        Icon(Icons.Rounded.Keyboard, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Клавиатура")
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
