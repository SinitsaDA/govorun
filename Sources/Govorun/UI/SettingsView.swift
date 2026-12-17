import AppKit
import Carbon.HIToolbox
import SwiftUI
import UniformTypeIdentifiers

@MainActor
final class HotkeyRecorderState: ObservableObject {
    var localMonitor: Any?
    var pendingModifierKeyCode: UInt16?
    var pendingModifierFlag: CGEventFlags?
}

@MainActor
final class SettingsUIState: ObservableObject {
    @Published var selectedTab = 0
    @Published var testText = ""
    @Published var newRuleFrom = ""
    @Published var newRuleTo = ""
    @Published var newSnippetTrigger = ""
    @Published var newSnippetExpansion = ""
    @Published var dictFeedback: String? = nil
    @Published var dictFeedbackIsError = false
    @Published var historyQuery = ""
    @Published var clearedHistoryBackup: [DictationRecord]? = nil
    @Published var copiedUpdateCommand = false
    // v2.0.0: inline history edit + learning dictionary suggestion
    @Published var editingRecordID: UUID? = nil
    @Published var editingRecordOriginalText: String = ""
    @Published var editingRecordDraft: String = ""
    @Published var learningSuggestionFrom: String? = nil
    @Published var learningSuggestionTo: String? = nil
    // v2.0.0: collapsible Local AI section & file drop hover
    @Published var showLocalAISection: Bool = false
    @Published var isFileDropTargeted: Bool = false
    let hotkeyRecorderState = HotkeyRecorderState()
}

struct HotkeyRecorderButton: View {
    @Binding var spec: HotkeySpec
    @Binding var isRecording: Bool
    @ObservedObject var recorderState: HotkeyRecorderState

    var body: some View {
        Button {
            if isRecording {
                stopCapture()
            } else {
                startCapture()
            }
        } label: {
            HStack(spacing: 8) {
                Image(systemName: isRecording ? "record.circle" : "keyboard")
                    .foregroundStyle(isRecording ? Color.red : Color.accentColor)
                Text(isRecording ? "Нажмите клавишу или сочетание… (Esc — отмена)" : spec.displayName)
                    .font(.system(size: 13, weight: .medium))
            }
            .frame(minWidth: 230)
            .padding(.horizontal, 12)
            .padding(.vertical, 7)
            .background(
                RoundedRectangle(cornerRadius: 8)
                    .fill(isRecording ? Color.red.opacity(0.12) : Color(nsColor: .controlBackgroundColor))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 8)
                    .strokeBorder(isRecording ? Color.red.opacity(0.7) : Color.secondary.opacity(0.35), lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .onDisappear {
            stopCapture()
        }
    }

    private func startCapture() {
        stopCapture()
        isRecording = true
        recorderState.pendingModifierKeyCode = nil
        recorderState.pendingModifierFlag = nil

        recorderState.localMonitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged]) { event in
            if event.type == .keyDown {
                if event.keyCode == UInt16(kVK_Escape) {
                    stopCapture()
                    return nil
                }
                let mods = HotkeySpec.relevantModifiers(from: event.modifierFlags)
                let newSpec = HotkeySpec(kind: .keyCombo, keyCode: event.keyCode, modifiersRaw: mods.rawValue)
                spec = newSpec
                stopCapture()
                return nil
            }

            if event.type == .flagsChanged {
                let code = event.keyCode
                guard let flag = HotkeySpec.modifierFlag(forKeyCode: code) else {
                    return nil
                }
                let pressed = isFlagSet(flag, in: event.modifierFlags)
                if pressed {
                    recorderState.pendingModifierKeyCode = code
                    recorderState.pendingModifierFlag = flag
                } else if recorderState.pendingModifierKeyCode == code, let savedFlag = recorderState.pendingModifierFlag {
                    spec = HotkeySpec(kind: .modifierOnly, keyCode: code, modifiersRaw: savedFlag.rawValue)
                    stopCapture()
                }
                return nil
            }

            return event
        }
    }

    private func stopCapture() {
        if let monitor = recorderState.localMonitor {
            NSEvent.removeMonitor(monitor)
            recorderState.localMonitor = nil
        }
        recorderState.pendingModifierKeyCode = nil
        recorderState.pendingModifierFlag = nil
        isRecording = false
    }

    private func isFlagSet(_ flag: CGEventFlags, in nsFlags: NSEvent.ModifierFlags) -> Bool {
        switch flag {
        case .maskSecondaryFn: return nsFlags.contains(.function)
        case .maskAlternate: return nsFlags.contains(.option)
        case .maskCommand: return nsFlags.contains(.command)
        case .maskControl: return nsFlags.contains(.control)
        case .maskShift: return nsFlags.contains(.shift)
        default: return false
        }
    }
}

struct SettingsView: View {
    @ObservedObject var controller: AppController
    @ObservedObject var store: SettingsStore
    @ObservedObject var modelManager: ModelManager
    @ObservedObject var uiState: SettingsUIState

    var body: some View {
        VStack(spacing: 0) {
            headerBar
            Divider()
            TabView(selection: $uiState.selectedTab) {
                generalTab
                    .tabItem { Label("Основные", systemImage: "slider.horizontal.3") }
                    .tag(0)

                audioAndPasteTab
                    .tabItem { Label("Вид и звук", systemImage: "waveform") }
                    .tag(1)

                audioFilesTab
                    .tabItem { Label("Аудиофайлы", systemImage: "doc.badge.gearshape") }
                    .tag(5)

                modelsTab
                    .tabItem {
                        Label(
                            modelManager.hasAnyUpdate ? "Модели ●" : "Модели",
                            systemImage: "arrow.down.circle"
                        )
                    }
                    .tag(2)

                dictionaryTab
                    .tabItem { Label("Словарь", systemImage: "text.book.closed") }
                    .tag(3)

                historyTab
                    .tabItem { Label("История", systemImage: "clock.arrow.circlepath") }
                    .tag(4)
            }
            .padding(16)
        }
        .frame(width: 700, height: 620)
        .onAppear {
            controller.refreshPermissions()
            controller.refreshDevices()
        }
    }

    private var headerBar: some View {
        HStack(spacing: 12) {
            Image(nsImage: NSApp.applicationIconImage)
                .resizable()
                .interpolation(.high)
                .frame(width: 42, height: 42)

            VStack(alignment: .leading, spacing: 2) {
                Text("Govorun")
                    .font(.system(size: 15, weight: .semibold))
                Text(controller.statusMessage)
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer()

            statusPill
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 12)
        .background(Color(nsColor: .windowBackgroundColor))
    }

    @ViewBuilder
    private var statusPill: some View {
        switch controller.phase {
        case .loadingModel:
            Label("Загрузка…", systemImage: "hourglass")
                .font(.caption)
                .foregroundStyle(.secondary)
        case .modelError:
            Button("Повторить") {
                Task { await controller.loadEngine() }
            }
            .controlSize(.small)
        case .idle:
            Label("Готов", systemImage: "checkmark.circle.fill")
                .font(.caption.weight(.medium))
                .foregroundStyle(.green)
        case .recording:
            Label("Запись", systemImage: "record.circle.fill")
                .font(.caption.weight(.medium))
                .foregroundStyle(.red)
        case .transcribing:
            Label("Распознаю", systemImage: "sparkles")
                .font(.caption.weight(.medium))
                .foregroundStyle(.blue)
        }
    }

    // MARK: - Tab 1: General

    private var generalTab: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                permissionsCard

                GroupBox("Клавиша диктовки") {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack {
                            Text("Горячая клавиша:")
                                .frame(width: 140, alignment: .leading)
                            HotkeyRecorderButton(
                                spec: $store.settings.hotkey,
                                isRecording: $controller.isRecordingHotkey,
                                recorderState: uiState.hotkeyRecorderState
                            )
                            Spacer()
                        }

                        HStack(spacing: 6) {
                            Text("Быстрый выбор:")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            ForEach(HotkeySpec.presets, id: \.title) { preset in
                                Button(preset.spec.shortBadge) {
                                    store.settings.hotkey = preset.spec
                                }
                                .controlSize(.small)
                                .buttonStyle(.bordered)
                                .tint(store.settings.hotkey == preset.spec ? .accentColor : nil)
                            }
                        }

                        Divider()

                        HStack(alignment: .top) {
                            Text("Режим работы:")
                                .frame(width: 140, alignment: .leading)
                            VStack(alignment: .leading, spacing: 4) {
                                Picker("", selection: $store.settings.triggerMode) {
                                    ForEach(TriggerMode.allCases) { mode in
                                        Text(mode.title).tag(mode)
                                    }
                                }
                                .labelsHidden()
                                .pickerStyle(.segmented)
                                .frame(maxWidth: 320)

                                Text(store.settings.triggerMode.description)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                        }
                    }
                    .padding(8)
                }

                GroupBox("Язык и система") {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack {
                            Text("Язык речи:")
                                .frame(width: 140, alignment: .leading)
                            Picker("", selection: $store.settings.languageCode) {
                                ForEach(controller.availableLanguageChoices) { choice in
                                    Text(choice.title).tag(choice.code)
                                }
                            }
                            .labelsHidden()
                            .frame(maxWidth: 320)
                            Spacer()
                        }

                        HStack {
                            Text("Профиль стиля:")
                                .frame(width: 140, alignment: .leading)
                            Picker("", selection: $store.settings.activeProfile) {
                                ForEach(DictationProfile.allCases) { prof in
                                    Text(prof.title).tag(prof)
                                }
                            }
                            .labelsHidden()
                            .frame(maxWidth: 360)
                            Spacer()
                        }

                        Toggle(isOn: Binding(
                            get: { controller.launchAtLoginEnabled },
                            set: { controller.setLaunchAtLogin($0) }
                        )) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Запускать при входе в macOS")
                                Text(controller.launchAtLoginError ?? LaunchAtLoginManager.statusDescription)
                                    .font(.caption)
                                    .foregroundStyle(controller.launchAtLoginError == nil ? Color.secondary : Color.orange)
                            }
                        }

                        Toggle("Режим «Полностью офлайн» (отключить сетевые проверки обновлений)", isOn: $store.settings.offlineMode)

                        Divider()

                        HStack {
                            Button {
                                controller.runSelfCheck()
                            } label: {
                                Label("Проверить, всё ли работает", systemImage: "checkmark.shield")
                            }
                            .controlSize(.small)
                            Spacer()
                        }
                        if !controller.selfCheckReport.isEmpty {
                            VStack(alignment: .leading, spacing: 3) {
                                ForEach(controller.selfCheckReport, id: \.self) { line in
                                    Text(line)
                                        .font(.caption)
                                        .foregroundStyle(line.hasPrefix("✗") ? Color.red : (line.hasPrefix("!") ? Color.orange : Color.green))
                                }
                            }
                            .padding(8)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(Color(nsColor: .textBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 6))
                        }
                    }
                    .padding(8)
                }

                GroupBox("Проверка диктовки") {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Кликните в поле ниже, нажмите \(store.settings.hotkey.displayName) и скажите фразу:")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        TextEditor(text: $uiState.testText)
                            .font(.system(size: 13))
                            .frame(height: 62)
                            .padding(4)
                            .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
                            .overlay(
                                RoundedRectangle(cornerRadius: 6)
                                    .strokeBorder(Color.secondary.opacity(0.25), lineWidth: 1)
                            )
                    }
                    .padding(8)
                }
            }
            .padding(.trailing, 4)
        }
    }

    private var permissionsCard: some View {
        GroupBox("Разрешения macOS") {
            VStack(spacing: 10) {
                HStack {
                    Image(systemName: controller.hasMicPermission ? "checkmark.circle.fill" : "exclamationmark.circle.fill")
                        .foregroundStyle(controller.hasMicPermission ? Color.green : Color.orange)
                    VStack(alignment: .leading, spacing: 1) {
                        Text("Микрофон")
                            .font(.system(size: 13, weight: .medium))
                        Text(controller.hasMicPermission ? "Доступ разрешён" : "Нужен для записи речи на вашем Mac")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    if !controller.hasMicPermission {
                        Button("Разрешить") {
                            if PermissionsManager.microphoneStatus == .notDetermined {
                                PermissionsManager.requestMicrophoneAccess { _ in
                                    controller.refreshPermissions()
                                }
                            } else {
                                PermissionsManager.openMicrophoneSettings()
                            }
                        }
                        .controlSize(.small)
                    }
                }

                Divider()

                HStack {
                    Image(systemName: controller.hasAccessibilityPermission ? "checkmark.circle.fill" : "exclamationmark.circle.fill")
                        .foregroundStyle(controller.hasAccessibilityPermission ? Color.green : Color.orange)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Универсальный доступ (Accessibility)")
                            .font(.system(size: 13, weight: .medium))
                        Text(controller.hasAccessibilityPermission ? "Доступ разрешён — горячая клавиша и авто-вставка работают" : "Нужен для авто-вставки текста (иначе текст только копируется в буфер). Если тумблер в настройках уже включён после обновления, удалите запись кнопкой «−» и добавьте Govorun снова.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    if !controller.hasAccessibilityPermission {
                        HStack(spacing: 6) {
                            Button("Запросить") {
                                PermissionsManager.requestAccessibilityPrompt()
                            }
                            .controlSize(.small)
                            Button("Настройки") {
                                PermissionsManager.openAccessibilitySettings()
                            }
                            .controlSize(.small)
                            Button("Сбросить") {
                                PermissionsManager.resetAccessibilityAndOpenSettings()
                            }
                            .controlSize(.small)
                            .help("Сбросить залипшую запись Универсального доступа после обновления и открыть настройки")
                        }
                    }
                }
            }
            .padding(8)
        }
    }

    // MARK: - Tab 2: Audio & Paste

    private var audioAndPasteTab: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                GroupBox("Индикатор и анимация записи") {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack {
                            Text("Расположение:")
                                .frame(width: 110, alignment: .leading)
                            Picker("", selection: $store.settings.hudPosition) {
                                ForEach(HUDPosition.allCases) { pos in
                                    Text(pos.title).tag(pos)
                                }
                            }
                            .labelsHidden()
                            .pickerStyle(.segmented)

                            Button("Показать на экране") {
                                controller.previewHUD()
                            }
                            .controlSize(.small)
                            .disabled(store.settings.hudPosition == .off || controller.phase != .idle)
                        }

                        if store.settings.hudPosition != .off {
                            Text("Стиль анимации (живой предпросмотр — нажмите, чтобы выбрать):")
                                .font(.caption)
                                .foregroundStyle(.secondary)

                            LazyVGrid(columns: [
                                GridItem(.flexible(), spacing: 10),
                                GridItem(.flexible(), spacing: 10),
                                GridItem(.flexible(), spacing: 10)
                            ], spacing: 10) {
                                ForEach(HUDAnimationStyle.allCases) { anim in
                                    let selected = store.settings.hudAnimation == anim
                                    Button {
                                        store.settings.hudAnimation = anim
                                        controller.previewHUD()
                                    } label: {
                                        VStack(spacing: 6) {
                                            VoiceAnimationView(
                                                style: anim,
                                                level: 0.65,
                                                bars: [],
                                                isTranscribing: false,
                                                isDemo: true
                                            )
                                            .frame(height: 28)
                                            .padding(.horizontal, 8)
                                            .padding(.vertical, 6)
                                            .frame(maxWidth: .infinity)
                                            .background(Color.black, in: RoundedRectangle(cornerRadius: 8))

                                            VStack(spacing: 1) {
                                                Text(anim.title)
                                                    .font(.system(size: 12, weight: selected ? .semibold : .medium))
                                                    .foregroundStyle(.primary)
                                                Text(anim.subtitle)
                                                    .font(.system(size: 10))
                                                    .foregroundStyle(.secondary)
                                                    .lineLimit(1)
                                            }
                                        }
                                        .padding(7)
                                        .background(
                                            RoundedRectangle(cornerRadius: 10)
                                                .fill(selected ? Color.accentColor.opacity(0.14) : Color(nsColor: .controlBackgroundColor))
                                        )
                                        .overlay(
                                            RoundedRectangle(cornerRadius: 10)
                                                .strokeBorder(selected ? Color.accentColor : Color.secondary.opacity(0.25), lineWidth: selected ? 1.8 : 1)
                                        )
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }
                    }
                    .padding(8)
                }

                GroupBox("Плавающая кнопка диктовки") {
                    VStack(alignment: .leading, spacing: 8) {
                        Toggle(
                            "Показывать плавающую кнопку микрофона поверх всех окон",
                            isOn: $store.settings.floatingButtonEnabled
                        )
                        Text("Нажмите и отпустите кнопку, чтобы начать диктовку; нажмите ещё раз — чтобы остановить и вставить текст. Кнопку можно перетаскивать мышкой, она не забирает фокус у активного окна.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        if store.settings.floatingButtonEnabled {
                            Button("Сбросить позицию кнопки") {
                                controller.resetFloatingButtonPosition()
                            }
                            .controlSize(.small)
                        }
                    }
                    .padding(8)
                }

                GroupBox("Микрофон и звук") {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack {
                            Text("Микрофон:")
                                .frame(width: 110, alignment: .leading)
                            Picker("", selection: $store.settings.preferredMicUID) {
                                Text("Системный по умолчанию").tag("")
                                ForEach(controller.inputDevices) { dev in
                                    Text(dev.isBluetooth ? "\(dev.name) (Bluetooth)" : dev.name)
                                        .tag(dev.uid)
                                }
                            }
                            .labelsHidden()

                            Button {
                                controller.refreshDevices()
                            } label: {
                                Image(systemName: "arrow.clockwise")
                            }
                            .help("Обновить список микрофонов")
                        }

                        Toggle("Не использовать микрофон Bluetooth-наушников (если выбран системный)", isOn: $store.settings.avoidBluetoothMic)
                        Text("Сохраняет высокое качество музыки в AirPods/наушниках, переключая запись на микрофон MacBook.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .padding(.leading, 20)

                        Toggle("Приглушать звук на Mac во время записи", isOn: $store.settings.muteOtherAudio)
                        Toggle("Тихие звуковые сигналы старта и окончания", isOn: $store.settings.playSounds)
                    }
                    .padding(8)
                }

                GroupBox("Обработка текста и живая расшифровка") {
                    VStack(alignment: .leading, spacing: 10) {
                        Toggle("Живая расшифровка прямо во время речи", isOn: $store.settings.streamingLivePreview)
                        Toggle("Печатать слова сразу в активное поле во время речи (как в Dictator)", isOn: $store.settings.liveTypeIntoField)
                            .disabled(!store.settings.streamingLivePreview || store.settings.copyOnly)
                        Toggle("Голосовые команды: «новый абзац», «новая строка», «следующий пункт», «отменить последнее»", isOn: $store.settings.voiceCommandsEnabled)
                        Toggle("Убирать слова-паразиты («эээ», «ммм», лишние «ну,», «типа,», «короче,»)", isOn: $store.settings.removeFillerWords)
                        Toggle("Оформлять числа, суммы и даты («двадцать пять тысяч рублей» → 25 000 ₽)", isOn: $store.settings.formatNumbersAndDates)
                        Toggle("Исправлять оговорки («в пятницу, нет, лучше в субботу» → «в субботу») и списки", isOn: $store.settings.smartSelfCorrection)
                        Toggle("Не ставить точку в конце фразы (удобно для мессенджеров)", isOn: $store.settings.stripTrailingPeriod)
                        Toggle("Добавлять пробел в конце вставленного текста", isOn: $store.settings.appendTrailingSpace)

                        let sampleRaw = "Эээ, давай в пятницу, нет, лучше пятнадцатого мая, бюджет двадцать пять тысяч рублей."
                        let sampleOut = TextInserter.processDictatedText(sampleRaw, settings: store.settings).trimmingCharacters(in: .whitespacesAndNewlines)
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Пример фразы: «\(sampleRaw)»")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            Text("Результат:\n\(sampleOut)")
                                .font(.caption)
                                .foregroundStyle(Color.accentColor)
                        }
                        .padding(8)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(Color(nsColor: .textBackgroundColor).opacity(0.6), in: RoundedRectangle(cornerRadius: 6))

                        Divider()

                        VStack(alignment: .leading, spacing: 6) {
                            Toggle("Живая интонация (акустический анализ тона и громкости голоса)", isOn: $store.settings.prosody.enabled)
                            Toggle("Ставить «?» при повышении тона в конце фразы", isOn: $store.settings.prosody.questions)
                                .padding(.leading, 18)
                                .disabled(!store.settings.prosody.enabled)
                            Toggle("Ставить «!» при эмоциональной или громкой речи", isOn: $store.settings.prosody.exclamations)
                                .padding(.leading, 18)
                                .disabled(!store.settings.prosody.enabled)
                            Toggle("Выделять КАПСОМ резко акцентированные голосом слова", isOn: $store.settings.prosody.emphasisCaps)
                                .padding(.leading, 18)
                                .disabled(!store.settings.prosody.enabled)
                            Text("Автоматически калибруется под ваш голос и микрофон (~1 мс, без доп. нейросетей).")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .padding(.leading, 18)
                        }

                        Divider()

                        DisclosureGroup("Локальный ИИ-редактор (опционально — Ollama / LM Studio, только 127.0.0.1)", isExpanded: $uiState.showLocalAISection) {
                            VStack(alignment: .leading, spacing: 8) {
                                Toggle("Включить постобработку через локальную нейросеть", isOn: $store.settings.localAI.enabled)
                                Text("Работает только по локальному адресу (127.0.0.1 / localhost) — речь никогда не покидает ваш Mac.")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)

                                HStack {
                                    Text("Адрес API:")
                                        .frame(width: 90, alignment: .leading)
                                    TextField("http://127.0.0.1:11434/v1/chat/completions", text: $store.settings.localAI.endpointURL)
                                        .textFieldStyle(.roundedBorder)
                                }
                                HStack {
                                    Text("Модель:")
                                        .frame(width: 90, alignment: .leading)
                                    TextField("qwen2.5:3b", text: $store.settings.localAI.model)
                                        .textFieldStyle(.roundedBorder)
                                    Button(controller.isTestingLocalAI ? "Проверка…" : "Проверить связь") {
                                        controller.testLocalAI()
                                    }
                                    .controlSize(.small)
                                    .disabled(controller.isTestingLocalAI)
                                }
                                if let msg = controller.localAITestStatus {
                                    Text(msg)
                                        .font(.caption)
                                        .foregroundStyle(controller.localAITestOK ? Color.green : Color.orange)
                                        .fixedSize(horizontal: false, vertical: true)
                                }
                            }
                            .padding(.top, 6)
                        }
                    }
                    .padding(8)
                }

                GroupBox("Вставка текста и меню") {
                    VStack(alignment: .leading, spacing: 10) {
                        Toggle("Только копировать в буфер обмена (не нажимать ⌘V автоматически)", isOn: $store.settings.copyOnly)
                        Toggle("Возвращать прежнее содержимое буфера обмена после вставки", isOn: $store.settings.restoreClipboard)
                            .disabled(store.settings.copyOnly)
                        Toggle("Показывать последние диктовки в выпадающем меню строки состояния", isOn: $store.settings.showHistoryInMenuBar)
                    }
                    .padding(8)
                }

                GroupBox("Качество распознавания") {
                    VStack(alignment: .leading, spacing: 8) {
                        HStack {
                            Text("Режим:")
                            Picker("", selection: $store.settings.beamWidth) {
                                Text("Максимальная скорость").tag(1)
                                Text("Баланс (рекомендуется)").tag(4)
                                Text("Повышенная точность").tag(8)
                            }
                            .labelsHidden()
                            .frame(maxWidth: 260)
                            Spacer()
                        }
                        Text("Распознавание и детектор речи работают на 100% локально и автоматически расставляют знаки препинания и заглавные буквы.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                    .padding(8)
                }
            }
            .padding(.trailing, 4)
        }
    }

    // MARK: - Tab 2b: Audio Files (v2.0.0)

    private var audioFilesTab: some View {
        VStack(alignment: .leading, spacing: 14) {
            GroupBox("Локальная расшифровка аудио- и видеофайлов") {
                VStack(spacing: 12) {
                    VStack(spacing: 8) {
                        Image(systemName: "waveform.and.magnifyingglass")
                            .font(.system(size: 30))
                            .foregroundStyle(uiState.isFileDropTargeted ? Color.accentColor : Color.secondary)
                        Text("Перетащите сюда аудиофайл или выберите с диска")
                            .font(.system(size: 13, weight: .medium))
                        Text("Поддерживаются MP3, M4A, WAV, AAC, FLAC, CAF, MP4, MOV (записи созвонов, диктофона и голосовые). Всё расшифровывается 100% локально на вашем Mac.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.center)
                            .frame(maxWidth: 480)

                        Button {
                            pickAudioFile()
                        } label: {
                            Label("Выбрать аудиофайл…", systemImage: "folder")
                        }
                        .buttonStyle(.borderedProminent)
                        .disabled(controller.isTranscribingFile || controller.phase != .idle)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 22)
                    .background(
                        RoundedRectangle(cornerRadius: 10)
                            .strokeBorder(
                                style: StrokeStyle(lineWidth: 1.5, dash: [6, 4])
                            )
                            .foregroundStyle(uiState.isFileDropTargeted ? Color.accentColor : Color.secondary.opacity(0.4))
                    )
                    .onDrop(of: [.fileURL], isTargeted: $uiState.isFileDropTargeted) { providers in
                        handleDroppedAudioProviders(providers)
                    }

                    if controller.isTranscribingFile {
                        VStack(alignment: .leading, spacing: 6) {
                            ProgressView(value: Double(controller.fileTranscribeProgress))
                                .progressViewStyle(.linear)
                            Text("Расшифровываю «\(controller.fileTranscribeFileName)»… \(Int(controller.fileTranscribeProgress * 100))%")
                                .font(.caption)
                                .monospacedDigit()
                                .foregroundStyle(.secondary)
                        }
                    }

                    if let err = controller.fileTranscribeError {
                        Text(err)
                            .font(.caption)
                            .foregroundStyle(.red)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .padding(8)
            }

            if !controller.fileTranscribeResult.isEmpty {
                GroupBox("Результат: \(controller.fileTranscribeFileName)") {
                    VStack(alignment: .leading, spacing: 8) {
                        HStack {
                            Button {
                                TextInserter.copyToClipboard(controller.fileTranscribeResult)
                            } label: {
                                Label("Копировать текст", systemImage: "doc.on.doc")
                            }
                            .controlSize(.small)

                            Button {
                                saveTranscriptionToTxt(
                                    text: controller.fileTranscribeResult,
                                    suggestedName: controller.fileTranscribeFileName
                                )
                            } label: {
                                Label("Сохранить .txt…", systemImage: "square.and.arrow.down")
                            }
                            .controlSize(.small)

                            Spacer()
                            Text("\(controller.fileTranscribeResult.count) симв.")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }

                        ScrollView {
                            Text(controller.fileTranscribeResult)
                                .font(.system(size: 13))
                                .textSelection(.enabled)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(6)
                        }
                        .frame(maxHeight: 200)
                        .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 6))
                    }
                    .padding(8)
                }
            }

            Spacer()
        }
    }

    private func pickAudioFile() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = true
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.allowedContentTypes = [.audio, .mpeg4Movie, .quickTimeMovie]
        panel.message = "Выберите аудио- или видеофайл для локальной расшифровки"
        if panel.runModal() == .OK, let url = panel.url {
            controller.transcribeAudioFile(url: url)
        }
    }

    private func handleDroppedAudioProviders(_ providers: [NSItemProvider]) -> Bool {
        guard let provider = providers.first(where: { $0.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) }) else {
            return false
        }
        provider.loadItem(forTypeIdentifier: UTType.fileURL.identifier, options: nil) { item, _ in
            var foundURL: URL? = nil
            if let data = item as? Data, let u = URL(dataRepresentation: data, relativeTo: nil) {
                foundURL = u
            } else if let u = item as? URL {
                foundURL = u
            }
            if let url = foundURL {
                Task { @MainActor in
                    controller.transcribeAudioFile(url: url)
                }
            }
        }
        return true
    }

    private func saveTranscriptionToTxt(text: String, suggestedName: String) {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.plainText]
        let base = (suggestedName as NSString).deletingPathExtension
        panel.nameFieldStringValue = "\(base.isEmpty ? "transcript" : base).txt"
        if panel.runModal() == .OK, let url = panel.url {
            try? text.write(to: url, atomically: true, encoding: .utf8)
        }
    }

    // MARK: - Tab 3: Models & Updates

    private var modelsTab: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let rel = modelManager.latestAppRelease, rel.isUpdateAvailable {
                HStack {
                    Image(systemName: "arrow.down.circle.fill")
                        .foregroundStyle(Color.accentColor)
                    Text("Доступна новая версия Govorun v\(rel.version)")
                        .font(.system(size: 13, weight: .semibold))
                    Spacer()
                    Button("Скачать DMG") {
                        if let u = URL(string: rel.dmgURL ?? rel.htmlURL) {
                            NSWorkspace.shared.open(u)
                        }
                    }
                    .controlSize(.small)
                    .buttonStyle(.borderedProminent)
                }
                .padding(10)
                .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 8))
            }

            GroupBox("Обновления языков и приложения") {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Toggle("Проверять обновления раз в день", isOn: $store.settings.autoCheckUpdates)
                            .disabled(store.settings.offlineMode)
                        Spacer()
                        Button {
                            Task { await modelManager.checkForUpdates() }
                        } label: {
                            if modelManager.isChecking {
                                HStack(spacing: 6) {
                                    ProgressView().controlSize(.small)
                                    Text("Проверка…")
                                }
                            } else {
                                Label("Проверить обновления", systemImage: "arrow.triangle.2.circlepath")
                            }
                        }
                        .disabled(modelManager.isChecking || modelManager.downloadingModelID != nil || store.settings.offlineMode)
                    }

                    HStack(spacing: 8) {
                        let builtShort = String((modelManager.buildInfo?.tinyasrCommit ?? "dev").prefix(7))
                        Text("Движок tinyasr ABI v\(TinyASREngine.libraryVersion) · сборка \(builtShort)")
                            .font(.caption)
                            .foregroundStyle(.secondary)

                        if let eng = modelManager.engineStatus {
                            if eng.hasEngineUpdate {
                                Label("Есть новый коммит (\(String(eng.latestCommit.prefix(7))))", systemImage: "arrow.up.circle.fill")
                                    .font(.caption.weight(.medium))
                                    .foregroundStyle(.orange)
                                if let projectDir = Self.findLocalProjectDirectory() {
                                    Button("Обновить и пересобрать") {
                                        Self.launchTerminalUpdate(in: projectDir)
                                    }
                                    .controlSize(.mini)
                                    .buttonStyle(.borderedProminent)
                                    Button(uiState.copiedUpdateCommand ? "Скопировано!" : "Копировать") {
                                        TextInserter.copyToClipboard("cd \"\(projectDir.path)\" && bash scripts/update-and-rebuild.sh")
                                        uiState.copiedUpdateCommand = true
                                        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) {
                                            uiState.copiedUpdateCommand = false
                                        }
                                    }
                                    .controlSize(.mini)
                                } else {
                                    Link("Скачать обновление", destination: URL(string: "https://github.com/SinitsaDA/govorun/releases/latest")!)
                                        .font(.caption)
                                }
                            } else {
                                Label("Движок актуален", systemImage: "checkmark.circle.fill")
                                    .font(.caption)
                                    .foregroundStyle(.green)
                            }
                        }
                        Spacer()
                    }

                    if let vad = modelManager.remoteVAD, modelManager.hasVADUpdate {
                        HStack {
                            Label("Доступно обновление детектора голоса Silero VAD (\(vad.humanSize))", systemImage: "sparkles")
                                .font(.caption.weight(.medium))
                                .foregroundStyle(.blue)
                            Spacer()
                            Button("Обновить VAD") {
                                Task { await controller.downloadOrUpdateModel(vad) }
                            }
                            .controlSize(.small)
                            .disabled(modelManager.downloadingModelID != nil)
                        }
                    }

                    if let banner = modelManager.infoBanner {
                        Text(banner)
                            .font(.caption)
                            .foregroundStyle(modelManager.hasModelOrVadUpdate ? .blue : (modelManager.engineStatus?.hasEngineUpdate == true ? .orange : .green))
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    if let err = modelManager.lastCheckError {
                        Text(err)
                            .font(.caption)
                            .foregroundStyle(.orange)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .padding(6)
            }

            if let activeDownload = modelManager.downloadingModelID {
                HStack(spacing: 10) {
                    ProgressView(value: modelManager.downloadProgress)
                        .progressViewStyle(.linear)
                    Text("Загрузка \(activeDownload)… \(Int(modelManager.downloadProgress * 100))%")
                        .font(.caption)
                        .monospacedDigit()
                }
            }

            HStack {
                Text("Языковые модели")
                    .font(.subheadline.weight(.medium))
                Spacer()
                Button("Открыть папку моделей") {
                    NSWorkspace.shared.open(modelManager.modelsDirectory)
                }
                .controlSize(.small)
            }

            if modelManager.remoteModels.isEmpty {
                List {
                    ForEach(Array(modelManager.installedModels.keys).sorted(), id: \.self) { id in
                        installedOnlyRow(modelID: id)
                    }
                }
                .listStyle(.bordered)
            } else {
                List(modelManager.remoteModels) { remote in
                    remoteModelRow(remote)
                }
                .listStyle(.bordered)
            }
        }
        .onAppear {
            if modelManager.remoteModels.isEmpty && !modelManager.isChecking {
                Task { await modelManager.checkForUpdates() }
            }
        }
    }

    private func installedOnlyRow(modelID: String) -> some View {
        let isActive = store.settings.activeModelID == modelID
        return HStack {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(modelID)
                        .font(.system(size: 13, weight: .semibold))
                    if isActive {
                        Text("Активна")
                            .font(.caption2.weight(.medium))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2)
                            .background(Color.green.opacity(0.18), in: Capsule())
                            .foregroundStyle(.green)
                    }
                }
                Text(RemoteTinyASRModel.description(for: modelID))
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            if !isActive {
                Button("Выбрать") {
                    Task { await controller.switchModel(to: modelID) }
                }
                .controlSize(.small)
            }
        }
        .padding(.vertical, 3)
    }

    private static func findLocalProjectDirectory() -> URL? {
        let fm = FileManager.default
        let candidates = [
            fm.homeDirectoryForCurrentUser.appendingPathComponent("Developer/tiny-dictate", isDirectory: true),
            URL(fileURLWithPath: fm.currentDirectoryPath, isDirectory: true)
        ]
        return candidates.first { dir in
            fm.fileExists(atPath: dir.appendingPathComponent("scripts/update-and-rebuild.sh").path)
        }
    }

    private static func launchTerminalUpdate(in projectDir: URL) {
        let tmpDir = FileManager.default.temporaryDirectory
        let cmdURL = tmpDir.appendingPathComponent("govorun-update-\(UUID().uuidString).command")
        let escapedPath = projectDir.path.replacingOccurrences(of: "'", with: "'\\''")
        let script = """
        #!/usr/bin/env bash
        set -e
        cd '\(escapedPath)'
        bash scripts/update-and-rebuild.sh
        echo ""
        echo "Готово! Нажмите Enter, чтобы закрыть окно..."
        read -r
        """
        do {
            try script.write(to: cmdURL, atomically: true, encoding: .utf8)
            try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: cmdURL.path)
            NSWorkspace.shared.open(cmdURL)
        } catch {
            TextInserter.copyToClipboard("cd \"\(projectDir.path)\" && bash scripts/update-and-rebuild.sh")
        }
    }

    private func remoteModelRow(_ remote: RemoteTinyASRModel) -> some View {
        let isActive = store.settings.activeModelID == remote.id
        let installed = modelManager.installedModels[remote.id]
        let isInstalled = installed != nil
        let hasUpdate = modelManager.hasUpdate(for: remote.id)
        let busy = modelManager.downloadingModelID != nil

        return HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(remote.id)
                        .font(.system(size: 13, weight: .semibold))
                    Text(remote.humanSize)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    if isActive {
                        Text("Активна")
                            .font(.caption2.weight(.medium))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1)
                            .background(Color.green.opacity(0.18), in: Capsule())
                            .foregroundStyle(.green)
                    } else if isInstalled {
                        Text("Установлена")
                            .font(.caption2)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1)
                            .background(Color.secondary.opacity(0.15), in: Capsule())
                            .foregroundStyle(.secondary)
                    }
                    if hasUpdate {
                        Text("Есть обновление")
                            .font(.caption2.weight(.medium))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 1)
                            .background(Color.orange.opacity(0.2), in: Capsule())
                            .foregroundStyle(.orange)
                    }
                }
                Text(remote.humanDescription)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }

            Spacer()

            if isInstalled {
                if hasUpdate {
                    Button("Обновить") {
                        Task { await controller.downloadOrUpdateModel(remote, activateAfter: isActive) }
                    }
                    .controlSize(.small)
                    .buttonStyle(.borderedProminent)
                    .disabled(busy)
                }
                if !isActive {
                    Button("Выбрать") {
                        Task { await controller.switchModel(to: remote.id) }
                    }
                    .controlSize(.small)
                    .disabled(busy)

                    if installed?.isBundledOnly == false {
                        Button(role: .destructive) {
                            modelManager.removeDownloadedModel(modelID: remote.id)
                        } label: {
                            Image(systemName: "trash")
                        }
                        .buttonStyle(.plain)
                        .disabled(busy)
                    }
                }
            } else {
                Button("Скачать") {
                    Task { await controller.downloadOrUpdateModel(remote, activateAfter: false) }
                }
                .controlSize(.small)
                .disabled(busy)
            }
        }
        .padding(.vertical, 3)
    }

    // MARK: - Tab 4: Dictionary & Snippets

    private var dictionaryTab: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                HStack {
                    Text("Словарь автозамен и голосовые шаблоны")
                        .font(.headline)
                    Spacer()
                    Button("Экспорт в буфер") {
                        if let json = store.exportDictionaryJSON() {
                            TextInserter.copyToClipboard(json)
                            uiState.dictFeedback = "Словарь и шаблоны скопированы в буфер (совместимы с Windows и Android)."
                            uiState.dictFeedbackIsError = false
                        }
                    }
                    .controlSize(.small)
                    Button("Импорт из буфера") {
                        if let raw = TextInserter.readClipboardText() {
                            switch store.mergeDictionaryJSON(raw) {
                            case .success(let (r, s)):
                                uiState.dictFeedback = "Импортировано: +\(r) слов, +\(s) шаблонов."
                                uiState.dictFeedbackIsError = false
                            case .failure:
                                uiState.dictFeedback = "В буфере обмена некорректный JSON словаря."
                                uiState.dictFeedbackIsError = true
                            }
                        } else {
                            uiState.dictFeedback = "В буфере обмена нет текста словаря."
                            uiState.dictFeedbackIsError = true
                        }
                    }
                    .controlSize(.small)
                }

                if let msg = uiState.dictFeedback {
                    Text(msg)
                        .font(.caption)
                        .foregroundStyle(uiState.dictFeedbackIsError ? Color.red : Color.green)
                }

                GroupBox("Словарь автозамен") {
                    VStack(alignment: .leading, spacing: 10) {
                        HStack(spacing: 8) {
                            TextField("Услышано (напр. гитеа)", text: $uiState.newRuleFrom)
                                .textFieldStyle(.roundedBorder)
                            Image(systemName: "arrow.right")
                                .foregroundStyle(.secondary)
                            TextField("Заменить на (напр. Gitea)", text: $uiState.newRuleTo)
                                .textFieldStyle(.roundedBorder)
                            Button("Добавить") {
                                let from = uiState.newRuleFrom.trimmingCharacters(in: .whitespacesAndNewlines)
                                let to = uiState.newRuleTo.trimmingCharacters(in: .whitespacesAndNewlines)
                                guard !from.isEmpty, !to.isEmpty else { return }
                                store.settings.replacements.append(ReplacementRule(from: from, to: to))
                                uiState.newRuleFrom = ""
                                uiState.newRuleTo = ""
                            }
                            .disabled(uiState.newRuleFrom.trimmingCharacters(in: .whitespaces).isEmpty || uiState.newRuleTo.trimmingCharacters(in: .whitespaces).isEmpty)
                        }

                        ForEach($store.settings.replacements) { $rule in
                            HStack(spacing: 8) {
                                Toggle("", isOn: $rule.enabled)
                                    .labelsHidden()
                                TextField("Из", text: $rule.from)
                                    .textFieldStyle(.roundedBorder)
                                Image(systemName: "arrow.right")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                TextField("В", text: $rule.to)
                                    .textFieldStyle(.roundedBorder)
                                Toggle("без рег.", isOn: $rule.caseInsensitive)
                                    .font(.caption)
                                    .toggleStyle(.checkbox)
                                Button(role: .destructive) {
                                    store.settings.replacements.removeAll { $0.id == rule.id }
                                } label: {
                                    Image(systemName: "trash")
                                        .foregroundStyle(.secondary)
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                    .padding(8)
                }

                GroupBox("Голосовые шаблоны (сниппеты)") {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("Произнесите короткую кодовую фразу (напр. «моя почта») — Говорун вставит готовый текст целиком:")
                            .font(.caption)
                            .foregroundStyle(.secondary)

                        TextField("Кодовая фраза (напр. моя почта)", text: $uiState.newSnippetTrigger)
                            .textFieldStyle(.roundedBorder)
                        TextEditor(text: $uiState.newSnippetExpansion)
                            .font(.system(size: 12.5))
                            .frame(height: 54)
                            .overlay(
                                RoundedRectangle(cornerRadius: 6)
                                    .strokeBorder(Color.secondary.opacity(0.25), lineWidth: 1)
                            )
                        Button("Добавить шаблон") {
                            let trig = uiState.newSnippetTrigger.trimmingCharacters(in: .whitespacesAndNewlines)
                            let exp = uiState.newSnippetExpansion.trimmingCharacters(in: .whitespacesAndNewlines)
                            guard !trig.isEmpty, !exp.isEmpty else { return }
                            store.settings.voiceSnippets.append(VoiceSnippet(trigger: trig, expansion: exp))
                            uiState.newSnippetTrigger = ""
                            uiState.newSnippetExpansion = ""
                        }
                        .controlSize(.small)
                        .disabled(uiState.newSnippetTrigger.trimmingCharacters(in: .whitespaces).isEmpty || uiState.newSnippetExpansion.trimmingCharacters(in: .whitespaces).isEmpty)

                        ForEach($store.settings.voiceSnippets) { $sn in
                            VStack(alignment: .leading, spacing: 4) {
                                HStack(spacing: 8) {
                                    Toggle("", isOn: $sn.enabled)
                                        .labelsHidden()
                                    TextField("Кодовая фраза", text: $sn.trigger)
                                        .textFieldStyle(.roundedBorder)
                                    Toggle("без рег.", isOn: $sn.caseInsensitive)
                                        .font(.caption)
                                        .toggleStyle(.checkbox)
                                    Button(role: .destructive) {
                                        store.settings.voiceSnippets.removeAll { $0.id == sn.id }
                                    } label: {
                                        Image(systemName: "trash")
                                            .foregroundStyle(.secondary)
                                    }
                                    .buttonStyle(.plain)
                                }
                                TextEditor(text: $sn.expansion)
                                    .font(.system(size: 12))
                                    .frame(height: 44)
                                    .overlay(
                                        RoundedRectangle(cornerRadius: 6)
                                            .strokeBorder(Color.secondary.opacity(0.2), lineWidth: 1)
                                    )
                            }
                            .padding(.top, 4)
                        }
                    }
                    .padding(8)
                }
            }
            .padding(.trailing, 4)
        }
    }

    // MARK: - Tab 5: History

    private var historyTab: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                TextField("Поиск по истории…", text: $uiState.historyQuery)
                    .textFieldStyle(.roundedBorder)

                Picker("Хранить:", selection: Binding(
                    get: { store.settings.historyRetentionDays },
                    set: { newVal in
                        store.settings.historyRetentionDays = newVal
                        store.pruneExpiredHistory()
                    }
                )) {
                    Text("Не сохранять").tag(0)
                    Text("1 день").tag(1)
                    Text("7 дней").tag(7)
                    Text("30 дней").tag(30)
                    Text("Бессрочно").tag(kHistoryRetentionForever)
                }
                .frame(width: 170)

                Button("Очистить") {
                    uiState.clearedHistoryBackup = store.history
                    store.clearHistory()
                }
                .disabled(store.history.isEmpty)
            }

            if let backup = uiState.clearedHistoryBackup {
                HStack {
                    Text("История очищена.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    Button("Отменить") {
                        store.restoreHistory(backup)
                        uiState.clearedHistoryBackup = nil
                    }
                    .controlSize(.small)
                    Spacer()
                }
            }

            if let from = uiState.learningSuggestionFrom, let to = uiState.learningSuggestionTo {
                HStack(spacing: 10) {
                    Image(systemName: "sparkles")
                        .foregroundStyle(Color.accentColor)
                    Text("Запомнить замену «\(from)» → «\(to)» в словаре на будущее?")
                        .font(.caption.weight(.medium))
                    Spacer()
                    Button("Запомнить") {
                        let key = from.lowercased()
                        if !store.settings.replacements.contains(where: { $0.from.lowercased() == key }) {
                            store.settings.replacements.append(ReplacementRule(from: from, to: to))
                        }
                        uiState.learningSuggestionFrom = nil
                        uiState.learningSuggestionTo = nil
                    }
                    .controlSize(.small)
                    .buttonStyle(.borderedProminent)
                    Button("Нет") {
                        uiState.learningSuggestionFrom = nil
                        uiState.learningSuggestionTo = nil
                    }
                    .controlSize(.small)
                }
                .padding(8)
                .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 8))
            }

            if filteredHistory.isEmpty {
                VStack(spacing: 8) {
                    Spacer()
                    Image(systemName: "text.bubble")
                        .font(.system(size: 32))
                        .foregroundStyle(.secondary.opacity(0.6))
                    Text(store.history.isEmpty ? "История пока пуста" : "Ничего не найдено")
                        .foregroundStyle(.secondary)
                    Spacer()
                }
                .frame(maxWidth: .infinity)
            } else {
                List(filteredHistory) { item in
                    VStack(alignment: .leading, spacing: 6) {
                        if uiState.editingRecordID == item.id {
                            TextEditor(text: $uiState.editingRecordDraft)
                                .font(.system(size: 13))
                                .frame(height: 54)
                                .overlay(
                                    RoundedRectangle(cornerRadius: 6)
                                        .strokeBorder(Color.accentColor.opacity(0.5), lineWidth: 1)
                                )
                            HStack(spacing: 8) {
                                Button("Сохранить") {
                                    let edited = uiState.editingRecordDraft.trimmingCharacters(in: .whitespacesAndNewlines)
                                    if !edited.isEmpty && edited != uiState.editingRecordOriginalText {
                                        store.updateRecordText(id: item.id, newText: edited)
                                        if let suggestion = TextInserter.suggestReplacementFromEdit(
                                            old: uiState.editingRecordOriginalText,
                                            new: edited
                                        ) {
                                            uiState.learningSuggestionFrom = suggestion.from
                                            uiState.learningSuggestionTo = suggestion.to
                                        }
                                    }
                                    uiState.editingRecordID = nil
                                }
                                .buttonStyle(.borderedProminent)
                                .controlSize(.small)
                                Button("Отмена") {
                                    uiState.editingRecordID = nil
                                }
                                .controlSize(.small)
                                Spacer()
                            }
                        } else {
                            Text(item.text)
                                .font(.system(size: 13))
                                .textSelection(.enabled)
                        }

                        HStack(spacing: 8) {
                            Text(item.createdAt, format: .dateTime.day().month().hour().minute())
                            Text("·")
                            Text(item.language.uppercased())
                            Text("·")
                            Text(String(format: "%.1f с → %d мс", item.audioDurationSec, item.recognitionTimeMs))
                            Spacer()
                            Button("Исправить") {
                                uiState.editingRecordID = item.id
                                uiState.editingRecordOriginalText = item.text
                                uiState.editingRecordDraft = item.text
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)

                            Button {
                                TextInserter.copyToClipboard(item.text)
                            } label: {
                                Label("Копировать", systemImage: "doc.on.doc")
                                    .font(.caption)
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)

                            Button(role: .destructive) {
                                store.deleteRecord(id: item.id)
                            } label: {
                                Image(systemName: "trash")
                                    .font(.caption)
                            }
                            .buttonStyle(.plain)
                        }
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    }
                    .padding(.vertical, 4)
                }
                .listStyle(.bordered)
            }
        }
    }

    private var filteredHistory: [DictationRecord] {
        let q = uiState.historyQuery.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if q.isEmpty { return store.history }
        return store.history.filter { $0.text.lowercased().contains(q) }
    }
}
