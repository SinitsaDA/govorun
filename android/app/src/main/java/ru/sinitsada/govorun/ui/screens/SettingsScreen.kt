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
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material3.AlertDialog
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
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import ru.sinitsada.govorun.data.TextProcessor
import ru.sinitsada.govorun.ime.KeyboardThemeResolver
import ru.sinitsada.govorun.model.AnimationStyle
import ru.sinitsada.govorun.model.AppSettings
import ru.sinitsada.govorun.model.DictationProfile
import ru.sinitsada.govorun.model.KeyboardStyle
import ru.sinitsada.govorun.model.KeyboardThemeMode
import ru.sinitsada.govorun.model.LanguageChoice
import ru.sinitsada.govorun.model.ReplacementRule
import ru.sinitsada.govorun.model.TriggerMode
import ru.sinitsada.govorun.model.VoiceSnippet
import ru.sinitsada.govorun.ui.components.VoiceWaveCanvas

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SettingsScreen(
    settings: AppSettings,
    availableLanguages: List<String>,
    isTestingLocalAi: Boolean,
    localAiTestStatus: String?,
    localAiTestOk: Boolean,
    onTestLocalAi: () -> Unit,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onExportDictionary: () -> Unit,
    onImportDictionary: () -> String
) {
    val langChoices = remember(availableLanguages) { LanguageChoice.choices(availableLanguages) }
    var newFrom by remember { mutableStateOf("") }
    var newTo by remember { mutableStateOf("") }
    var newSnippetTrigger by remember { mutableStateOf("") }
    var newSnippetExpansion by remember { mutableStateOf("") }
    var dictStatus by remember { mutableStateOf<String?>(null) }
    var showLocalAiConfig by remember { mutableStateOf(settings.localAi.enabled) }
    var editingRule by remember { mutableStateOf<ReplacementRule?>(null) }
    var editFrom by remember { mutableStateOf("") }
    var editTo by remember { mutableStateOf("") }
    var editCaseInsensitive by remember { mutableStateOf(true) }

    editingRule?.let { target ->
        AlertDialog(
            onDismissRequest = { editingRule = null },
            title = { Text("Изменить правило") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = editFrom,
                        onValueChange = { editFrom = it },
                        label = { Text("Услышано") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    OutlinedTextField(
                        value = editTo,
                        onValueChange = { editTo = it },
                        label = { Text("Заменить на") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(
                            checked = editCaseInsensitive,
                            onCheckedChange = { editCaseInsensitive = it }
                        )
                        Text("Не учитывать регистр букв", style = MaterialTheme.typography.bodyMedium)
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        val f = editFrom.trim()
                        val t = editTo.trim()
                        if (f.isNotEmpty() && t.isNotEmpty()) {
                            onUpdateSettings { s ->
                                s.copy(replacements = s.replacements.map {
                                    if (it.id == target.id) {
                                        it.copy(from = f, to = t, caseInsensitive = editCaseInsensitive)
                                    } else {
                                        it
                                    }
                                })
                            }
                            editingRule = null
                        }
                    }
                ) {
                    Text("Сохранить")
                }
            },
            dismissButton = {
                TextButton(onClick = { editingRule = null }) {
                    Text("Отмена")
                }
            }
        )
    }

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

        // Smart Text Processing + Profiles + Local AI Editor (v2.0.0)
        SettingsCard(title = "Профиль стиля и обработка текста") {
            Text(
                text = "Профиль диктовки (в режиме «Авто» сам подстраивается под Telegram/WhatsApp или письма):",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                for (prof in DictationProfile.entries) {
                    FilterChip(
                        selected = settings.activeProfile == prof,
                        onClick = { onUpdateSettings { it.copy(activeProfile = prof) } },
                        label = { Text(prof.title) }
                    )
                }
            }

            HorizontalDivider(modifier = Modifier.padding(vertical = 2.dp))

            ToggleRow(
                title = "Голосовые команды",
                subtitle = "«Новый абзац», «новая строка», «следующий пункт», «отменить последнее»",
                checked = settings.voiceCommandsEnabled,
                onCheckedChange = { v -> onUpdateSettings { it.copy(voiceCommandsEnabled = v) } }
            )
            ToggleRow(
                title = "Убирать слова-паразиты",
                subtitle = "Очищает «эээ», «ммм», лишние «ну,», «типа,», «короче,»",
                checked = settings.removeFillerWords,
                onCheckedChange = { v -> onUpdateSettings { it.copy(removeFillerWords = v) } }
            )
            ToggleRow(
                title = "Оформлять числа, суммы и даты",
                subtitle = "«Двадцать пять тысяч рублей» → 25 000 ₽, «пятнадцатого мая» → 15 мая",
                checked = settings.formatNumbersAndDates,
                onCheckedChange = { v -> onUpdateSettings { it.copy(formatNumbersAndDates = v) } }
            )
            ToggleRow(
                title = "Исправлять оговорки и списки",
                subtitle = "«В пятницу, нет, лучше в субботу» → «в субботу», «во-первых… во-вторых…» → список",
                checked = settings.smartSelfCorrection,
                onCheckedChange = { v -> onUpdateSettings { it.copy(smartSelfCorrection = v) } }
            )
            ToggleRow(
                title = "Не ставить точку в конце фразы",
                subtitle = "Удобно для коротких сообщений в мессенджерах",
                checked = settings.stripTrailingPeriod,
                onCheckedChange = { v -> onUpdateSettings { it.copy(stripTrailingPeriod = v) } }
            )
            ToggleRow(
                title = "Добавлять пробел после фразы",
                subtitle = "Удобно, если диктуете несколько предложений подряд",
                checked = settings.appendTrailingSpace,
                onCheckedChange = { v -> onUpdateSettings { it.copy(appendTrailingSpace = v) } }
            )

            val sampleRaw = "Эээ, давай в пятницу, нет, лучше пятнадцатого мая, бюджет двадцать пять тысяч рублей."
            val sampleOut = TextProcessor.process(sampleRaw, settings).trim()
            Surface(
                shape = RoundedCornerShape(12.dp),
                color = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.5f),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(
                    modifier = Modifier.padding(10.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(
                        text = "Пример: «$sampleRaw»",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Text(
                        text = "Результат:\n$sampleOut",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.primary
                    )
                }
            }

            HorizontalDivider(modifier = Modifier.padding(vertical = 2.dp))

            ToggleRow(
                title = "Живая интонация (эмоции голоса)",
                subtitle = "100% локально анализирует тон и громкость голоса для ?, ! и акцентов",
                checked = settings.prosody.enabled,
                onCheckedChange = { v ->
                    onUpdateSettings { it.copy(prosody = it.prosody.copy(enabled = v)) }
                }
            )
            if (settings.prosody.enabled) {
                ToggleRow(
                    title = "Вопросы по повышению тона (?)",
                    subtitle = "Если голос пошёл вверх к концу фразы — ставит «?»",
                    checked = settings.prosody.questions,
                    onCheckedChange = { v ->
                        onUpdateSettings { it.copy(prosody = it.prosody.copy(questions = v)) }
                    }
                )
                ToggleRow(
                    title = "Восклицания по громкости (!)",
                    subtitle = "Яркая эмоциональная фраза громче обычной речи получает «!»",
                    checked = settings.prosody.exclamations,
                    onCheckedChange = { v ->
                        onUpdateSettings { it.copy(prosody = it.prosody.copy(exclamations = v)) }
                    }
                )
                ToggleRow(
                    title = "Выделять ударение голосом (КАПС)",
                    subtitle = "Слово, сказанное заметно громче остальных в предложении, пишется КАПСОМ",
                    checked = settings.prosody.emphasisCaps,
                    onCheckedChange = { v ->
                        onUpdateSettings { it.copy(prosody = it.prosody.copy(emphasisCaps = v)) }
                    }
                )
            }

            HorizontalDivider(modifier = Modifier.padding(vertical = 2.dp))

            OutlinedButton(
                onClick = { showLocalAiConfig = !showLocalAiConfig },
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(
                    if (showLocalAiConfig) "Скрыть настройки локального ИИ-редактора"
                    else "Локальный ИИ-редактор (опционально, 127.0.0.1)"
                )
            }

            if (showLocalAiConfig) {
                ToggleRow(
                    title = "Включить локальный ИИ-редактор",
                    subtitle = "Только локальный адрес (127.0.0.1 / Termux Ollama / llama.cpp) — без облака",
                    checked = settings.localAi.enabled,
                    onCheckedChange = { v ->
                        onUpdateSettings { it.copy(localAi = it.localAi.copy(enabled = v)) }
                    }
                )
                OutlinedTextField(
                    value = settings.localAi.endpointUrl,
                    onValueChange = { url ->
                        onUpdateSettings { it.copy(localAi = it.localAi.copy(endpointUrl = url)) }
                    },
                    label = { Text("Локальный API (127.0.0.1)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = settings.localAi.model,
                    onValueChange = { model ->
                        onUpdateSettings { it.copy(localAi = it.localAi.copy(model = model)) }
                    },
                    label = { Text("Имя модели (напр. qwen2.5:3b)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                Button(
                    onClick = onTestLocalAi,
                    enabled = !isTestingLocalAi
                ) {
                    Text(if (isTestingLocalAi) "Проверка…" else "Проверить локальный ИИ")
                }
                if (!localAiTestStatus.isNullOrBlank()) {
                    Text(
                        text = localAiTestStatus,
                        style = MaterialTheme.typography.bodySmall,
                        color = if (localAiTestOk) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error
                    )
                }
            }
        }

        // Behavior, quality & privacy
        SettingsCard(title = "Качество, звук и приватность") {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                FilterChip(
                    selected = settings.beamWidth >= 4,
                    onClick = { onUpdateSettings { it.copy(beamWidth = 4) } },
                    label = { Text("Баланс (рекомендуется)") }
                )
                FilterChip(
                    selected = settings.beamWidth == 1,
                    onClick = { onUpdateSettings { it.copy(beamWidth = 1) } },
                    label = { Text("Максимальная скорость") }
                )
            }

            ToggleRow(
                title = "Приглушать музыку и видео во время записи",
                subtitle = "Чтобы звук с телефона не мешал микрофону",
                checked = settings.muteMediaWhileRecording,
                onCheckedChange = { v -> onUpdateSettings { it.copy(muteMediaWhileRecording = v) } }
            )

            ToggleRow(
                title = "Виброотклик",
                subtitle = "Короткая вибрация при старте, вставке и остановке записи",
                checked = settings.hapticFeedback,
                onCheckedChange = { v -> onUpdateSettings { it.copy(hapticFeedback = v) } }
            )

            ToggleRow(
                title = "Режим «Полностью офлайн»",
                subtitle = "Отключает даже автоматические проверки обновлений",
                checked = settings.offlineMode,
                onCheckedChange = { v -> onUpdateSettings { it.copy(offlineMode = v) } }
            )

            if (!settings.offlineMode) {
                ToggleRow(
                    title = "Автопроверка обновлений языков",
                    subtitle = "Раз в сутки проверять каталог языковых пакетов",
                    checked = settings.autoCheckUpdates,
                    onCheckedChange = { v -> onUpdateSettings { it.copy(autoCheckUpdates = v) } }
                )
            }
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

        // Keyboard & floating button
        SettingsCard(title = "Клавиатура Говоруна и плавающая кнопка") {
            val detected = remember { KeyboardThemeResolver.detectDeviceStyle() }
            Text(
                text = "Стиль клавиш (определено: ${detected.title}):",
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

            HorizontalDivider(modifier = Modifier.padding(vertical = 2.dp))

            ToggleRow(
                title = "Верхний ряд цифр (1–0)",
                subtitle = "Цифры всегда под рукой над буквами",
                checked = settings.showNumberRow,
                onCheckedChange = { v -> onUpdateSettings { it.copy(showNumberRow = v) } }
            )

            ToggleRow(
                title = "Печатать слова сразу в поле во время речи (как в Dictator)",
                subtitle = "Слова появляются прямо в строке чата по мере речи, а после «Стоп» фиксируются с пунктуацией",
                checked = settings.liveTypeIntoField,
                onCheckedChange = { v -> onUpdateSettings { it.copy(liveTypeIntoField = v) } }
            )

            ToggleRow(
                title = "Сначала показать текст — вставлять по нажатию",
                subtitle = "После кнопки «Стоп» можно проверить текст перед вставкой",
                checked = settings.tapTextToInsert,
                onCheckedChange = { v -> onUpdateSettings { it.copy(tapTextToInsert = v) } }
            )

            ToggleRow(
                title = "Плавающая кнопка: только с клавиатурой",
                subtitle = "Появляется при открытии клавиатуры и исчезает после её закрытия",
                checked = settings.floatingOnlyWithKeyboard,
                onCheckedChange = { v -> onUpdateSettings { it.copy(floatingOnlyWithKeyboard = v) } }
            )

            ToggleRow(
                title = "Сразу слушать при открытии клавиатуры",
                subtitle = "Запись начинается автоматически при переключении на Говорун",
                checked = settings.imeAutoStart,
                onCheckedChange = { v -> onUpdateSettings { it.copy(imeAutoStart = v) } }
            )

            ToggleRow(
                title = "Возвращать обычную клавиатуру после вставки",
                subtitle = "Автоматически переключаться обратно на прошлую клавиатуру",
                checked = settings.imeAutoReturn,
                onCheckedChange = { v -> onUpdateSettings { it.copy(imeAutoReturn = v) } }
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

        // User replacement dictionary + Export/Import
        SettingsCard(title = "Словарь автозамен") {
            Text(
                text = "Исправляет названия, бренды и термины только по целым словам (не ломает другие слова).",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                OutlinedButton(onClick = {
                    onExportDictionary()
                    dictStatus = "Словарь и шаблоны скопированы в буфер (совместимы с Windows и Mac)."
                }) {
                    Text("Экспорт в буфер")
                }
                OutlinedButton(onClick = {
                    dictStatus = onImportDictionary()
                }) {
                    Text("Импорт из буфера")
                }
            }

            dictStatus?.let { msg ->
                Text(
                    text = msg,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.primary
                )
            }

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
                            s.copy(replacements = s.replacements + ReplacementRule(from = from, to = to))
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
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "${rule.from} → ${rule.to}",
                                style = MaterialTheme.typography.bodyMedium
                            )
                            if (!rule.caseInsensitive) {
                                Text(
                                    text = "с учётом регистра",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                        IconButton(onClick = {
                            editingRule = rule
                            editFrom = rule.from
                            editTo = rule.to
                            editCaseInsensitive = rule.caseInsensitive
                        }) {
                            Icon(
                                imageVector = Icons.Rounded.Edit,
                                contentDescription = "Изменить правило",
                                tint = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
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

        // Voice Snippets
        SettingsCard(title = "Голосовые шаблоны (сниппеты)") {
            Text(
                text = "Произнесите короткую фразу (например «моя почта») — Говорун вставит готовый текст целиком.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )

            OutlinedTextField(
                value = newSnippetTrigger,
                onValueChange = { newSnippetTrigger = it },
                placeholder = { Text("Кодовая фраза (напр. моя почта)") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )
            OutlinedTextField(
                value = newSnippetExpansion,
                onValueChange = { newSnippetExpansion = it },
                placeholder = { Text("Готовый текст для вставки…") },
                minLines = 2,
                maxLines = 4,
                modifier = Modifier.fillMaxWidth()
            )
            Button(
                onClick = {
                    val trig = newSnippetTrigger.trim()
                    val exp = newSnippetExpansion.trim()
                    if (trig.isNotEmpty() && exp.isNotEmpty()) {
                        onUpdateSettings { s ->
                            s.copy(voiceSnippets = s.voiceSnippets + VoiceSnippet(trigger = trig, expansion = exp))
                        }
                        newSnippetTrigger = ""
                        newSnippetExpansion = ""
                    }
                },
                enabled = newSnippetTrigger.isNotBlank() && newSnippetExpansion.isNotBlank()
            ) {
                Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(modifier = Modifier.size(6.dp))
                Text("Добавить шаблон")
            }

            if (settings.voiceSnippets.isNotEmpty()) {
                HorizontalDivider(modifier = Modifier.padding(vertical = 4.dp))
                for (sn in settings.voiceSnippets) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Checkbox(
                            checked = sn.enabled,
                            onCheckedChange = { checked ->
                                onUpdateSettings { s ->
                                    s.copy(voiceSnippets = s.voiceSnippets.map {
                                        if (it.id == sn.id) it.copy(enabled = checked) else it
                                    })
                                }
                            }
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = sn.trigger,
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.Medium
                            )
                            Text(
                                text = sn.expansion,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 2
                            )
                        }
                        IconButton(onClick = {
                            onUpdateSettings { s ->
                                s.copy(voiceSnippets = s.voiceSnippets.filterNot { it.id == sn.id })
                            }
                        }) {
                            Icon(
                                imageVector = Icons.Rounded.DeleteOutline,
                                contentDescription = "Удалить шаблон",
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
