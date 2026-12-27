import AppKit
import Combine
import Foundation

enum DictationPhase: Equatable {
    case loadingModel
    case modelError(String)
    case idle
    case recording
    case transcribing
}

@MainActor
final class AppController: ObservableObject {
    let settingsStore = SettingsStore()
    let modelManager = ModelManager()
    let engine = TinyASREngine()
    let recorder = AudioRecorder()
    let hotkeyMonitor = HotkeyMonitor()
    let soundPlayer = SoundPlayer()
    let hud = RecordingHUDPanel()
    let floatingButton = FloatingButtonPanel()

    @Published var phase: DictationPhase = .loadingModel
    @Published var hasMicPermission: Bool = PermissionsManager.hasMicrophoneAccess
    @Published var hasAccessibilityPermission: Bool = PermissionsManager.hasAccessibilityAccess
    @Published var launchAtLoginEnabled: Bool = LaunchAtLoginManager.isEnabled
    @Published var launchAtLoginError: String?
    @Published var inputDevices: [AudioInputDevice] = []
    @Published var availableLanguageChoices: [LanguageChoice] = LanguageChoice.choices(for: ["ru", "en", "uk"])
    @Published var isRecordingHotkey: Bool = false {
        didSet {
            hotkeyMonitor.setSuspended(isRecordingHotkey)
        }
    }
    @Published var statusMessage: String = "Загрузка модели tinyasr…"

    // v2.0.0: Audio file transcription state
    @Published var isTranscribingFile: Bool = false
    @Published var fileTranscribeProgress: Float = 0
    @Published var fileTranscribeFileName: String = ""
    @Published var fileTranscribeResult: String = ""
    @Published var fileTranscribeError: String? = nil

    // v2.0.0: Self-check & Local AI test state
    @Published var selfCheckReport: [String] = []
    @Published var isTestingLocalAI: Bool = false
    @Published var localAITestStatus: String? = nil
    @Published var localAITestOK: Bool = false

    private var cancellables: Set<AnyCancellable> = []
    private var recordingStartedAt: Date?
    private var durationTimer: Timer?
    private var previewTimer: Timer?
    private var currentLevel: Float = 0
    private var permissionPollTimer: Timer?
    private var liveStreamTask: Task<Void, Never>?
    private var liveSessionActive: Bool = false
    private var liveSampleCursor: Int = 0
    private var recordingFrontmostBundleID: String? = nil
    private var liveFieldEditor: LiveFieldEditor? = nil
    private var speakerBaseline = SpeakerBaseline()

    init() {
        refreshPermissions()
        refreshDevices()

        hotkeyMonitor.isRecordingProvider = { [weak self] in
            self?.phase == .recording
        }
        hotkeyMonitor.onTriggerDown = { [weak self] in
            self?.handleHotkeyDown()
        }
        hotkeyMonitor.onTriggerUp = { [weak self] in
            self?.handleHotkeyUp()
        }
        hotkeyMonitor.onCancel = { [weak self] in
            self?.cancelRecording()
        }

        settingsStore.$settings
            .sink { [weak self] newSettings in
                guard let self else { return }
                self.hotkeyMonitor.configure(spec: newSettings.hotkey, mode: newSettings.triggerMode)
                self.hud.configure(position: newSettings.hudPosition, style: newSettings.hudAnimation)
                self.floatingButton.configure(
                    enabled: newSettings.floatingButtonEnabled,
                    x: newSettings.floatingButtonX,
                    y: newSettings.floatingButtonY
                )
            }
            .store(in: &cancellables)

        floatingButton.onToggleRecording = { [weak self] in
            self?.toggleRecordingManually()
        }
        floatingButton.onPositionChanged = { [weak self] x, y in
            guard let self else { return }
            self.settingsStore.settings.floatingButtonX = x
            self.settingsStore.settings.floatingButtonY = y
        }

        hotkeyMonitor.configure(spec: settingsStore.settings.hotkey, mode: settingsStore.settings.triggerMode)
        hud.configure(position: settingsStore.settings.hudPosition, style: settingsStore.settings.hudAnimation)
        floatingButton.configure(
            enabled: settingsStore.settings.floatingButtonEnabled,
            x: settingsStore.settings.floatingButtonX,
            y: settingsStore.settings.floatingButtonY
        )
        hotkeyMonitor.start()

        Task {
            await loadEngine()
            if !settingsStore.settings.offlineMode && settingsStore.settings.autoCheckUpdates && modelManager.shouldAutoCheck() {
                await modelManager.checkForUpdates(offlineMode: settingsStore.settings.offlineMode)
            }
        }

        permissionPollTimer = Timer.scheduledTimer(withTimeInterval: 2.0, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.pollPermissions()
            }
        }
    }

    func loadEngine() async {
        phase = .loadingModel
        floatingButton.setMode(.busy)
        let modelID = settingsStore.settings.activeModelID
        statusMessage = "Загрузка модели \(modelID)…"
        do {
            let asrURL = modelManager.resolveModelFile(modelID: modelID)
            let vadURL = modelManager.resolveVADFile()
            try await engine.loadModels(modelID: modelID, asrURL: asrURL, vadURL: vadURL)
            phase = .idle
            floatingButton.setMode(.idle)

            let choices = LanguageChoice.choices(for: engine.availableLanguages)
            availableLanguageChoices = choices
            if !choices.contains(where: { $0.code == settingsStore.settings.languageCode }) {
                settingsStore.settings.languageCode = choices.first?.code ?? ""
            }

            let langs = engine.availableLanguages.joined(separator: ", ")
            statusMessage = "Готов (\(modelID): \(langs), \(engine.performanceCores) P-ядер)"
        } catch {
            phase = .modelError(error.localizedDescription)
            floatingButton.setMode(.busy)
            statusMessage = "Ошибка модели: \(error.localizedDescription)"
        }
    }

    func switchModel(to modelID: String) async {
        guard phase == .idle || phase != .recording else { return }
        settingsStore.settings.activeModelID = modelID
        await loadEngine()
    }

    func downloadOrUpdateModel(_ remote: RemoteTinyASRModel, activateAfter: Bool = false) async {
        do {
            try await modelManager.downloadAndInstall(model: remote, validateWith: engine, offlineMode: settingsStore.settings.offlineMode)
            if remote.id == "silero_vad" {
                await loadEngine()
            } else if activateAfter || settingsStore.settings.activeModelID == remote.id {
                settingsStore.settings.activeModelID = remote.id
                await loadEngine()
            }
        } catch {
            modelManager.lastCheckError = error.localizedDescription
        }
    }

    func refreshPermissions() {
        hasMicPermission = PermissionsManager.hasMicrophoneAccess
        hasAccessibilityPermission = PermissionsManager.hasAccessibilityAccess
        launchAtLoginEnabled = LaunchAtLoginManager.isEnabled
    }

    private func pollPermissions() {
        let newMic = PermissionsManager.hasMicrophoneAccess
        let newAx = PermissionsManager.hasAccessibilityAccess
        if newMic != hasMicPermission {
            hasMicPermission = newMic
        }
        if newAx != hasAccessibilityPermission {
            hasAccessibilityPermission = newAx
            if newAx && !hotkeyMonitor.isUsingEventTap {
                hotkeyMonitor.start()
            }
        }
        let newLogin = LaunchAtLoginManager.isEnabled
        if newLogin != launchAtLoginEnabled {
            launchAtLoginEnabled = newLogin
        }
    }

    func refreshDevices() {
        inputDevices = AudioRecorder.listInputDevices()
    }

    func setLaunchAtLogin(_ enabled: Bool) {
        launchAtLoginError = nil
        if let err = LaunchAtLoginManager.setEnabled(enabled) {
            launchAtLoginError = err.localizedDescription
        }
        launchAtLoginEnabled = LaunchAtLoginManager.isEnabled
    }

    func resetFloatingButtonPosition() {
        settingsStore.settings.floatingButtonX = nil
        settingsStore.settings.floatingButtonY = nil
        floatingButton.resetPosition()
    }

    func runSelfCheck() {
        refreshPermissions()
        refreshDevices()
        var lines: [String] = []
        if hasMicPermission {
            let count = inputDevices.count
            lines.append("✓ Микрофон: доступ разрешён (устройств: \(count))")
        } else {
            lines.append("✗ Микрофон: нет доступа — нажмите «Разрешить» выше")
        }
        if hasAccessibilityPermission {
            lines.append("✓ Универсальный доступ: разрешён (авто-вставка ⌘V работает)")
        } else {
            lines.append("! Универсальный доступ: не выдан (текст будет копироваться в буфер)")
        }
        if case .idle = phase {
            let langs = engine.availableLanguages.joined(separator: ", ")
            lines.append("✓ Движок и модель: \(engine.loadedModelID) (\(langs)), \(engine.performanceCores) P-ядер")
        } else {
            lines.append("! Движок: \(statusMessage)")
        }
        let cfg = settingsStore.settings
        lines.append("✓ Клавиша: \(cfg.hotkey.displayName) · режим: \(cfg.triggerMode.title)")
        lines.append("✓ Живая расшифровка: \(cfg.streamingLivePreview ? "включена" : "выключена") · Профиль: \(cfg.activeProfile.shortTitle)")
        if cfg.localAI.enabled {
            let okHost = TextInserter.isLocalhostURL(cfg.localAI.endpointURL)
            lines.append(okHost ? "✓ Локальный ИИ-редактор: включён (\(cfg.localAI.model))" : "✗ Локальный ИИ-редактор: нелокальный адрес заблокирован")
        }
        selfCheckReport = lines
    }

    func testLocalAI() {
        guard !isTestingLocalAI else { return }
        isTestingLocalAI = true
        localAITestStatus = "Проверяю локальный ИИ-сервер…"
        localAITestOK = false
        let cfg = settingsStore.settings.localAI
        Task {
            let result = await TextInserter.testLocalAIConnection(config: cfg)
            isTestingLocalAI = false
            localAITestOK = result.ok
            localAITestStatus = result.message
        }
    }

    func transcribeAudioFile(url: URL) {
        guard !isTranscribingFile else { return }
        guard case .idle = phase else {
            fileTranscribeError = "Дождитесь завершения загрузки модели или текущей диктовки."
            return
        }
        isTranscribingFile = true
        fileTranscribeProgress = 0.02
        fileTranscribeFileName = url.lastPathComponent
        fileTranscribeResult = ""
        fileTranscribeError = nil

        let cfg = settingsStore.settings
        let langs = cfg.languageCode
        let beam = UInt32(max(1, min(8, cfg.beamWidth)))

        Task { [weak self] in
            guard let self else { return }
            let scoped = url.startAccessingSecurityScopedResource()
            defer {
                if scoped { url.stopAccessingSecurityScopedResource() }
            }
            do {
                let decoded = try await AudioFileDecoder.decodeTo16kMono(url: url)
                self.fileTranscribeProgress = 0.15
                let res = try await self.engine.transcribe(
                    samples: decoded.samples,
                    languages: langs,
                    beamWidth: beam
                ) { [weak self] progress in
                    let mapped = Float(0.15) + progress * Float(0.80)
                    Task { @MainActor [weak self] in
                        self?.fileTranscribeProgress = mapped
                    }
                }
                var finalText = TextInserter.processDictatedText(res.text, settings: cfg, profile: .business)
                    .trimmingCharacters(in: .whitespacesAndNewlines)
                if cfg.localAI.enabled && !finalText.isEmpty {
                    finalText = await TextInserter.refineWithLocalAI(finalText, config: cfg.localAI)
                }
                fileTranscribeProgress = 1.0
                fileTranscribeResult = finalText
                isTranscribingFile = false

                if !finalText.isEmpty {
                    let record = DictationRecord(
                        text: finalText,
                        language: res.detectedLanguage,
                        audioDurationSec: decoded.durationSec,
                        recognitionTimeMs: res.elapsedMs
                    )
                    settingsStore.addRecord(record)
                    statusMessage = "Файл расшифрован за \(res.elapsedMs) мс"
                } else {
                    fileTranscribeError = "В файле не обнаружена распознаваемая речь."
                }
            } catch {
                isTranscribingFile = false
                fileTranscribeProgress = 0
                fileTranscribeError = error.localizedDescription
            }
        }
    }

    func pasteLastDictation() {
        guard let last = settingsStore.history.first else { return }
        let cfg = settingsStore.settings
        var text = last.text
        if cfg.appendTrailingSpace && !text.hasSuffix("\n") {
            text.append(" ")
        }
        let hasAx = PermissionsManager.hasAccessibilityAccess
        hasAccessibilityPermission = hasAx
        let pasted = TextInserter.insert(
            text,
            copyOnly: cfg.copyOnly,
            restoreClipboard: cfg.restoreClipboard,
            hasAccessibility: hasAx
        )
        statusMessage = pasted ? "Последняя диктовка вставлена повторно" : "Последняя диктовка скопирована в буфер"
    }

    func toggleRecordingManually() {
        if phase == .recording {
            finishRecording()
        } else if phase == .idle {
            startRecording()
        }
    }

    private func handleHotkeyDown() {
        switch settingsStore.settings.triggerMode {
        case .hold:
            if phase == .idle {
                startRecording()
            }
        case .toggle:
            if phase == .idle {
                startRecording()
            } else if phase == .recording {
                finishRecording()
            }
        }
    }

    private func handleHotkeyUp() {
        if settingsStore.settings.triggerMode == .hold && phase == .recording {
            finishRecording()
        }
    }

    func previewHUD() {
        guard phase == .idle else { return }
        previewTimer?.invalidate()
        previewTimer = nil

        let cfg = settingsStore.settings
        guard cfg.hudPosition != .off else {
            hud.hideImmediately()
            return
        }

        hud.configure(position: cfg.hudPosition, style: cfg.hudAnimation)
        let started = Date()
        let hotkeyHint = cfg.hotkey.shortBadge
        hud.showRecording(level: 0.45, durationSec: 0, hotkeyHint: hotkeyHint)

        previewTimer = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.tickPreviewHUD(started: started, hotkeyHint: hotkeyHint)
            }
        }
    }

    private func tickPreviewHUD(started: Date, hotkeyHint: String) {
        if phase != .idle {
            previewTimer?.invalidate()
            previewTimer = nil
            return
        }
        let elapsed: Double = Date().timeIntervalSince(started)
        if elapsed >= 2.6 {
            previewTimer?.invalidate()
            previewTimer = nil
            hud.hideImmediately()
            return
        }
        let waveA: Double = abs(sin(elapsed * 4.4))
        let waveB: Double = 0.65 + 0.35 * sin(elapsed * 9.1)
        let simulated = Float(0.28 + 0.58 * waveA * waveB)
        hud.showRecording(level: simulated, durationSec: elapsed, hotkeyHint: hotkeyHint)
    }

    func startRecording() {
        guard phase == .idle else { return }
        previewTimer?.invalidate()
        previewTimer = nil

        if !PermissionsManager.hasMicrophoneAccess {
            if PermissionsManager.microphoneStatus == .notDetermined {
                PermissionsManager.requestMicrophoneAccess { [weak self] granted in
                    self?.hasMicPermission = granted
                    if granted {
                        self?.startRecording()
                    } else {
                        self?.hud.showError("Нет доступа к микрофону")
                    }
                }
            } else {
                hud.showError("Разрешите доступ к микрофону в Системных настройках")
                PermissionsManager.openMicrophoneSettings()
            }
            return
        }

        let cfg = settingsStore.settings
        if cfg.playSounds {
            soundPlayer.playStart()
        }
        if cfg.muteOtherAudio {
            soundPlayer.muteOutputIfNeeded()
        }

        do {
            recordingStartedAt = Date()
            currentLevel = 0
            liveSampleCursor = 0
            liveSessionActive = false
            recordingFrontmostBundleID = NSWorkspace.shared.frontmostApplication?.bundleIdentifier
            if cfg.streamingLivePreview && cfg.liveTypeIntoField && !cfg.copyOnly && PermissionsManager.hasAccessibilityAccess {
                liveFieldEditor = LiveFieldEditor.attachToFocusedField()
            } else {
                liveFieldEditor = nil
            }

            try recorder.start(
                preferredMicUID: cfg.preferredMicUID,
                avoidBluetooth: cfg.avoidBluetoothMic
            ) { [weak self] level in
                guard let self, self.phase == .recording else { return }
                self.currentLevel = level
                self.floatingButton.setMode(.recording(level: level))
                if self.settingsStore.settings.hudPosition != .off {
                    let dur = Date().timeIntervalSince(self.recordingStartedAt ?? Date())
                    self.hud.showRecording(level: level, durationSec: dur, hotkeyHint: self.settingsStore.settings.hotkey.shortBadge)
                }
            }
            phase = .recording
            floatingButton.setMode(.recording(level: 0.15))
            statusMessage = "Запись речи…"

            if cfg.hudPosition != .off {
                hud.showRecording(level: 0.15, durationSec: 0, hotkeyHint: cfg.hotkey.shortBadge)
            }

            if cfg.streamingLivePreview {
                startLiveStreamingLoop(languages: cfg.languageCode, beam: UInt32(max(1, min(8, cfg.beamWidth))))
            }

            durationTimer?.invalidate()
            durationTimer = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak self] _ in
                Task { @MainActor in
                    guard let self, self.phase == .recording, self.settingsStore.settings.hudPosition != .off else { return }
                    let dur = Date().timeIntervalSince(self.recordingStartedAt ?? Date())
                    self.hud.showRecording(level: self.currentLevel, durationSec: dur, hotkeyHint: self.settingsStore.settings.hotkey.shortBadge)
                }
            }
        } catch {
            soundPlayer.restoreOutputMuteIfNeeded()
            if cfg.playSounds { soundPlayer.playError() }
            phase = .idle
            floatingButton.setMode(.idle)
            hud.showError(error.localizedDescription)
        }
    }

    private func startLiveStreamingLoop(languages: String, beam: UInt32) {
        liveStreamTask?.cancel()
        liveStreamTask = Task { @MainActor [weak self] in
            guard let self else { return }
            do {
                try await self.engine.startLiveSession(languages: languages, beamWidth: beam)
                self.liveSessionActive = true
            } catch {
                self.liveSessionActive = false
                return
            }

            while !Task.isCancelled && self.phase == .recording {
                try? await Task.sleep(nanoseconds: 160_000_000)
                if Task.isCancelled || self.phase != .recording { break }
                var cursor = self.liveSampleCursor
                let chunk = self.recorder.takeNewSamples(from: &cursor)
                self.liveSampleCursor = cursor
                if !chunk.isEmpty {
                    let live = await self.engine.pushLiveChunk(chunk)
                    if !Task.isCancelled && self.phase == .recording && !live.isEmpty {
                        if let editor = self.liveFieldEditor, !editor.isHalted, editor.apply(live) {
                            self.hud.setLiveText("")
                        } else {
                            self.hud.setLiveText(live)
                        }
                    }
                }
            }
        }
    }

    func cancelRecording() {
        guard phase == .recording else { return }
        durationTimer?.invalidate()
        durationTimer = nil
        liveStreamTask?.cancel()
        liveStreamTask = nil
        if liveSessionActive {
            engine.cancelLiveSession()
            liveSessionActive = false
        }
        liveFieldEditor?.clearTypedDraft()
        liveFieldEditor = nil
        recorder.stopAndDiscard()
        soundPlayer.restoreOutputMuteIfNeeded()
        phase = .idle
        floatingButton.setMode(.idle)
        statusMessage = "Готов"
        if settingsStore.settings.playSounds {
            soundPlayer.playCancel()
        }
        hud.hideImmediately()
    }

    func finishRecording() {
        guard phase == .recording else { return }
        durationTimer?.invalidate()
        durationTimer = nil
        liveStreamTask?.cancel()
        liveStreamTask = nil

        let useLive = liveSessionActive
        let cursorSnapshot = liveSampleCursor
        let activeEditor = liveFieldEditor
        liveSessionActive = false
        liveFieldEditor = nil

        let samples = recorder.stopAndCollect()
        soundPlayer.restoreOutputMuteIfNeeded()

        let durationSec = Double(samples.count) / 16_000.0
        let cfg = settingsStore.settings
        let resolvedProfile = cfg.activeProfile.resolve(forBundleID: recordingFrontmostBundleID)

        if durationSec < 0.22 {
            if useLive { engine.cancelLiveSession() }
            activeEditor?.clearTypedDraft()
            phase = .idle
            floatingButton.setMode(.idle)
            statusMessage = "Готов"
            hud.hideImmediately()
            return
        }

        if cfg.playSounds {
            soundPlayer.playStop()
        }

        phase = .transcribing
        floatingButton.setMode(.transcribing)
        statusMessage = "Распознавание…"
        if cfg.hudPosition != .off {
            hud.showTranscribing()
        }

        let langs = cfg.languageCode
        let beam = UInt32(max(1, min(8, cfg.beamWidth)))
        let copyOnly = cfg.copyOnly
        let restoreClipboard = cfg.restoreClipboard

        Task {
            do {
                let res: TranscriptionResult
                if useLive {
                    let tail: [Float] = cursorSnapshot < samples.count ? Array(samples[cursorSnapshot...]) : []
                    res = try await engine.finishLiveSession(tailSamples: tail)
                } else {
                    res = try await engine.transcribe(samples: samples, languages: langs, beamWidth: beam)
                }

                if cfg.voiceCommandsEnabled && TextInserter.isStandaloneUndoCommand(res.text) {
                    activeEditor?.clearTypedDraft()
                    phase = .idle
                    floatingButton.setMode(.idle)
                    if PermissionsManager.hasAccessibilityAccess {
                        TextInserter.postCommandZ()
                        statusMessage = "Отменено последнее действие (⌘Z)"
                    } else {
                        statusMessage = "Для команды отмены нужен Универсальный доступ"
                    }
                    hud.hideImmediately()
                    return
                }

                var rawText = res.text
                if cfg.prosody.enabled && resolvedProfile != .verbatim && !res.words.isEmpty {
                    let prosodyRes = ProsodyAnalyzer.apply(
                        words: res.words,
                        samples: samples,
                        config: cfg.prosody,
                        baseline: &speakerBaseline
                    )
                    if !prosodyRes.text.isEmpty {
                        rawText = prosodyRes.text
                    }
                }

                var text = TextInserter.processDictatedText(rawText, settings: cfg, profile: resolvedProfile)
                if cfg.localAI.enabled && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    let refined = await TextInserter.refineWithLocalAI(
                        text.trimmingCharacters(in: .whitespacesAndNewlines),
                        config: cfg.localAI
                    )
                    if !refined.isEmpty {
                        text = (cfg.appendTrailingSpace && !refined.hasSuffix("\n")) ? (refined + " ") : refined
                    }
                }

                phase = .idle
                floatingButton.setMode(.idle)
                if text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    activeEditor?.clearTypedDraft()
                    statusMessage = "Речь не распознана"
                    hud.hideImmediately()
                    return
                }

                let record = DictationRecord(
                    text: text.trimmingCharacters(in: .whitespacesAndNewlines),
                    language: res.detectedLanguage,
                    audioDurationSec: durationSec,
                    recognitionTimeMs: res.elapsedMs
                )
                settingsStore.addRecord(record)

                let hasAx = PermissionsManager.hasAccessibilityAccess
                hasAccessibilityPermission = hasAx
                let appliedDirectly: Bool
                if let editor = activeEditor, !editor.isHalted, editor.hasTyped {
                    appliedDirectly = editor.apply(text)
                } else {
                    appliedDirectly = false
                }
                if !appliedDirectly {
                    _ = TextInserter.insert(
                        text,
                        copyOnly: copyOnly,
                        restoreClipboard: restoreClipboard,
                        hasAccessibility: hasAx
                    )
                }

                statusMessage = "Готово за \(res.elapsedMs) мс (\(res.detectedLanguage), \(resolvedProfile.shortTitle))"
                hud.hideImmediately()
            } catch {
                phase = .idle
                floatingButton.setMode(.idle)
                statusMessage = "Ошибка: \(error.localizedDescription)"
                if settingsStore.settings.playSounds {
                    soundPlayer.playError()
                }
                hud.showError(error.localizedDescription)
            }
        }
    }
}
