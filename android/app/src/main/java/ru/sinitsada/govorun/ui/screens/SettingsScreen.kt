package ru.sinitsada.govorun.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import ru.sinitsada.govorun.ime.KeyboardThemeResolver
import ru.sinitsada.govorun.model.AnimationStyle
import ru.sinitsada.govorun.model.AppSettings
import ru.sinitsada.govorun.model.KeyboardStyle
import ru.sinitsada.govorun.model.KeyboardThemeMode
import ru.sinitsada.govorun.model.LanguageChoice
import ru.sinitsada.govorun.model.ReplacementRule
import ru.sinitsada.govorun.model.TriggerMode
import ru.sinitsada.govorun.ui.components.VoiceWaveCanvas

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(
    settings: AppSettings,
    availableLanguages: List<String>,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit
) {
    val langChoices = remember(availableLanguages) { LanguageChoice.choices(availableLanguages) }
    var newFrom by remember { mutableStateOf("") }
    var newTo by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // Language selection
        SettingsCard(title = "Язык распознавания") {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                for (choice in langChoices) {
                    FilterChip(
                        selected = settings.languageCode == choice.code,
                        onClick = { onUpdateSettings { it.copy(languageCode = choice.code) } },
                        label = { Text(choice.title) }
                    )
                }
            }
        }

        // Trigger mode
        SettingsCard(title = "Режим кнопки микрофона") {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (mode in TriggerMode.entries) {
                    FilterChip(
                        selected = settings.triggerMode == mode,
                        onClick = { onUpdateSettings { it.copy(triggerMode = mode) } },
                        label = { Text(mode.title) }
                    )
                }
            }
            Text(
                text = settings.triggerMode.subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }

        // Animation style with live preview
        SettingsCard(title = "Анимация записи") {
            VoiceWaveCanvas(
                style = settings.animationStyle,
                level = 0.65f,
                isActive = true,
                isProcessing = false,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(54.dp)
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                for (style in AnimationStyle.entries) {
                    FilterChip(
                        selected = settings.animationStyle == style,
                        onClick = { onUpdateSettings { it.copy(animationStyle = style) } },
                        label = { Text(style.title) }
                    )
                }
            }
            Text(
                text = settings.animationStyle.subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }

        // Adaptive keyboard appearance (OEM style + Light/Dark theme)
        SettingsCard(title = "Внешний вид клавиатуры") {
            val detected = remember { KeyboardThemeResolver.detectDeviceStyle() }
            Text(
                text = "Стиль клавиш (определено для этого телефона: ${detected.title}):",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                for (style in KeyboardStyle.entries) {
                    FilterChip(
                        selected = settings.keyboardStyle == style,
                        onClick = { onUpdateSettings { it.copy(keyboardStyle = style) } },
                        label = { Text(style.title) }
                    )
                }
            }

            Text(
                text = "Светлая / тёмная тема:",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                for (themeMode in KeyboardThemeMode.entries) {
                    FilterChip(
                        selected = settings.keyboardThemeMode == themeMode,
                        onClick = { onUpdateSettings { it.copy(keyboardThemeMode = themeMode) } },
                        label = { Text(themeMode.title) }
                    )
                }
            }
        }

        // Keyboard & live glass bar settings
        SettingsCard(title = "Клавиатура и живая расшифровка") {
            ToggleRow(
                title = "Верхний ряд цифр (1–0) на клавиатуре",
                subtitle = "Цифры всегда под рукой над буквами",
                checked = settings.showNumberRow,
                onCheckedChange = { v -> onUpdateSettings { it.copy(showNumberRow = v) } }
            )

            ToggleRow(
                title = "Сначала показать текст — вставлять по нажатию",
                subtitle = "После кнопки «Стоп» текст остаётся в стеклянной строке: нажмите на текст, чтобы вставить, или «Отмена»",
                checked = settings.tapTextToInsert,
                onCheckedChange = { v -> onUpdateSettings { it.copy(tapTextToInsert = v) } }
            )

            ToggleRow(
                title = "Плавающая кнопка: только с клавиатурой",
                subtitle = "Появляется, когда открыта клавиатура, и автоматически исчезает после её закрытия",
                checked = settings.floatingOnlyWithKeyboard,
                onCheckedChange = { v -> onUpdateSettings { it.copy(floatingOnlyWithKeyboard = v) } }
            )

            if (settings.floatingXFraction >= 0f) {
                OutlinedButton(
                    onClick = {
                        onUpdateSettings {
                            it.copy(floatingXFraction = -1f, floatingYFraction = 0.56f)
                        }
                    }
                ) {
                    Text("Сбросить позицию плавающей кнопки")
                }
            }
        }

        // Behavior & quality
        SettingsCard(title = "Поведение и точность") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                FilterChip(
                    selected = settings.beamWidth >= 4,
                    onClick = { onUpdateSettings { it.copy(beamWidth = 4) } },
                    label = { Text("Высокая точность (beam 4)") }
                )
                FilterChip(
                    selected = settings.beamWidth == 1,
                    onClick = { onUpdateSettings { it.copy(beamWidth = 1) } },
                    label = { Text("Макс. скорость (beam 1)") }
                )
            }

            ToggleRow(
                title = "Добавлять пробел после фразы",
                subtitle = "Удобно, если диктуете несколько предложений подряд",
                checked = settings.appendTrailingSpace,
                onCheckedChange = { v -> onUpdateSettings { it.copy(appendTrailingSpace = v) } }
            )

            ToggleRow(
                title = "Виброотклик",
                subtitle = "Короткая вибрация при старте, вставке и остановке записи",
                checked = settings.hapticFeedback,
                onCheckedChange = { v -> onUpdateSettings { it.copy(hapticFeedback = v) } }
            )

            ToggleRow(
                title = "Клавиатура IME: сразу слушать при открытии",
                subtitle = "В режиме отдельной клавиатуры запись начинается автоматически",
                checked = settings.imeAutoStart,
                onCheckedChange = { v -> onUpdateSettings { it.copy(imeAutoStart = v) } }
            )

            ToggleRow(
                title = "Клавиатура IME: возвращать обычную клавиатуру",
                subtitle = "После вставки текста автоматически переключиться обратно",
                checked = settings.imeAutoReturn,
                onCheckedChange = { v -> onUpdateSettings { it.copy(imeAutoReturn = v) } }
            )

            ToggleRow(
                title = "Автопроверка обновлений моделей",
                subtitle = "Раз в сутки проверять каталог dkaraush/tinyasr",
                checked = settings.autoCheckUpdates,
                onCheckedChange = { v -> onUpdateSettings { it.copy(autoCheckUpdates = v) } }
            )
        }

        // User replacement dictionary
        SettingsCard(title = "Словарь автозамен") {
            Text(
                text = "Исправляет специфические названия, бренды и термины сразу после распознавания.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = newFrom,
                    onValueChange = { newFrom = it },
                    placeholder = { Text("Услышано") },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                OutlinedTextField(
                    value = newTo,
                    onValueChange = { newTo = it },
                    placeholder = { Text("Заменить на") },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
            }

            Button(
                onClick = {
                    val from = newFrom.trim()
                    val to = newTo.trim()
                    if (from.isNotEmpty() && to.isNotEmpty()) {
                        onUpdateSettings { s ->
                            s.copy(replacements = listOf(ReplacementRule(from = from, to = to)) + s.replacements)
                        }
                        newFrom = ""
                        newTo = ""
                    }
                },
                enabled = newFrom.isNotBlank() && newTo.isNotBlank()
            ) {
                Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(modifier = Modifier.size(6.dp))
                Text("Добавить правило")
            }

            if (settings.replacements.isNotEmpty()) {
                HorizontalDivider(modifier = Modifier.padding(vertical = 4.dp))
                for (rule in settings.replacements) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Checkbox(
                            checked = rule.enabled,
                            onCheckedChange = { checked ->
                                onUpdateSettings { s ->
                                    s.copy(replacements = s.replacements.map {
                                        if (it.id == rule.id) it.copy(enabled = checked) else it
                                    })
                                }
                            }
                        )
                        Text(
                            text = "${rule.from} → ${rule.to}",
                            style = MaterialTheme.typography.bodyMedium,
                            modifier = Modifier.weight(1f)
                        )
                        IconButton(onClick = {
                            onUpdateSettings { s ->
                                s.copy(replacements = s.replacements.filterNot { it.id == rule.id })
                            }
                        }) {
                            Icon(
                                imageVector = Icons.Rounded.DeleteOutline,
                                contentDescription = "Удалить правило",
                                tint = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsCard(
    title: String,
    content: @Composable () -> Unit
) {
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
                text = title,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold
            )
            content()
        }
    }
}

@Composable
private fun ToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(text = title, style = MaterialTheme.typography.bodyMedium)
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
