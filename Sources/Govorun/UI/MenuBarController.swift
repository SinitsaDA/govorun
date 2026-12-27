import AppKit
import Combine
import Foundation

@MainActor
final class MenuBarController: NSObject, NSMenuDelegate {
    private let controller: AppController
    private let onOpenSettings: (Int?) -> Void
    private let statusItem: NSStatusItem
    private let menu = NSMenu()
    private var cancellables: Set<AnyCancellable> = []

    init(controller: AppController, onOpenSettings: @escaping (Int?) -> Void) {
        self.controller = controller
        self.onOpenSettings = onOpenSettings
        self.statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        super.init()

        menu.delegate = self
        statusItem.menu = menu
        updateIcon(for: controller.phase)

        controller.$phase
            .receive(on: DispatchQueue.main)
            .sink { [weak self] phase in
                self?.updateIcon(for: phase)
            }
            .store(in: &cancellables)

        controller.settingsStore.$settings
            .map(\.hudPosition)
            .removeDuplicates()
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in
                guard let self else { return }
                self.updateIcon(for: self.controller.phase)
            }
            .store(in: &cancellables)
    }

    private func updateIcon(for phase: DictationPhase) {
        guard let button = statusItem.button else { return }
        let hudHidden = (controller.settingsStore.settings.hudPosition == .off)
        let symbolName: String
        let tint: NSColor?

        switch phase {
        case .loadingModel:
            symbolName = "ellipsis.circle"
            tint = nil
        case .modelError:
            symbolName = "exclamationmark.triangle"
            tint = .systemOrange
        case .idle:
            symbolName = "bird.fill"
            tint = nil
        case .recording:
            // Do not duplicate recording indicator in menu bar when notch/floating HUD is visible
            symbolName = hudHidden ? "record.circle.fill" : "bird.fill"
            tint = hudHidden ? .systemRed : nil
        case .transcribing:
            symbolName = hudHidden ? "sparkles" : "bird.fill"
            tint = hudHidden ? .systemBlue : nil
        }

        if let img = NSImage(systemSymbolName: symbolName, accessibilityDescription: "Govorun") {
            if let tint {
                let config = NSImage.SymbolConfiguration(paletteColors: [tint])
                let colored = img.withSymbolConfiguration(config) ?? img
                colored.isTemplate = false
                button.image = colored
            } else {
                img.isTemplate = true
                button.image = img
            }
        }
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()

        let cfg = controller.settingsStore.settings
        let statusTitle = "Govorun — \(controller.statusMessage)"
        let statusItemEntry = NSMenuItem(title: statusTitle, action: nil, keyEquivalent: "")
        statusItemEntry.isEnabled = false
        menu.addItem(statusItemEntry)

        let hintTitle = cfg.triggerMode == .hold
            ? "Удерживайте \(cfg.hotkey.displayName) для диктовки"
            : "Нажмите \(cfg.hotkey.displayName) для старта/стопа"
        let hintItem = NSMenuItem(title: hintTitle, action: nil, keyEquivalent: "")
        hintItem.isEnabled = false
        menu.addItem(hintItem)

        if controller.modelManager.hasAnyUpdate {
            menu.addItem(.separator())
            let updTitle: String
            if let rel = controller.modelManager.latestAppRelease, rel.isUpdateAvailable {
                updTitle = "Доступно обновление Govorun v\(rel.version)…"
            } else {
                updTitle = "Доступны обновления моделей tinyasr…"
            }
            let upd = NSMenuItem(title: updTitle, action: #selector(openModelsTab), keyEquivalent: "")
            upd.target = self
            menu.addItem(upd)
        }

        menu.addItem(.separator())

        let toggleTitle = controller.phase == .recording ? "Остановить запись" : "Начать диктовку"
        let toggleItem = NSMenuItem(title: toggleTitle, action: #selector(toggleDictation), keyEquivalent: "")
        toggleItem.target = self
        toggleItem.isEnabled = (controller.phase == .idle || controller.phase == .recording)
        menu.addItem(toggleItem)

        let pasteLastItem = NSMenuItem(title: "Вставить последнюю диктовку ещё раз", action: #selector(pasteLast), keyEquivalent: "")
        pasteLastItem.target = self
        pasteLastItem.isEnabled = !controller.settingsStore.history.isEmpty
        menu.addItem(pasteLastItem)

        let floatingItem = NSMenuItem(title: "Плавающая кнопка диктовки", action: #selector(toggleFloatingButton), keyEquivalent: "")
        floatingItem.target = self
        floatingItem.state = cfg.floatingButtonEnabled ? .on : .off
        menu.addItem(floatingItem)

        // Language submenu
        let currentChoice = controller.availableLanguageChoices.first { $0.code == cfg.languageCode }
        let langLabel = currentChoice?.shortTitle ?? (cfg.languageCode.isEmpty ? "Авто" : cfg.languageCode.uppercased())
        let langParent = NSMenuItem(title: "Язык: \(langLabel)", action: nil, keyEquivalent: "")
        let langMenu = NSMenu()
        for option in controller.availableLanguageChoices {
            let item = NSMenuItem(title: option.title, action: #selector(selectLanguage(_:)), keyEquivalent: "")
            item.target = self
            item.representedObject = option.code
            item.state = (option.code == cfg.languageCode) ? .on : .off
            langMenu.addItem(item)
        }
        langParent.submenu = langMenu
        menu.addItem(langParent)

        // Recent history (optional)
        if cfg.showHistoryInMenuBar {
            let recent = Array(controller.settingsStore.history.prefix(8))
            if !recent.isEmpty {
                menu.addItem(.separator())
                let header = NSMenuItem(title: "Последние диктовки (нажмите, чтобы скопировать)", action: nil, keyEquivalent: "")
                header.isEnabled = false
                menu.addItem(header)

                for record in recent {
                    let singleLine = record.text.replacingOccurrences(of: "\n", with: " ")
                    let clipped = singleLine.count > 56 ? String(singleLine.prefix(56)) + "…" : singleLine
                    let item = NSMenuItem(title: clipped, action: #selector(copyHistoryItem(_:)), keyEquivalent: "")
                    item.target = self
                    item.representedObject = record.text
                    menu.addItem(item)
                }
            }
        }

        menu.addItem(.separator())

        let modelsItem = NSMenuItem(title: "Модели и обновления…", action: #selector(openModelsTab), keyEquivalent: "")
        modelsItem.target = self
        menu.addItem(modelsItem)

        let settingsItem = NSMenuItem(title: "Настройки…", action: #selector(openSettings), keyEquivalent: ",")
        settingsItem.target = self
        menu.addItem(settingsItem)

        let quitItem = NSMenuItem(title: "Выйти из Govorun", action: #selector(quitApp), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)
    }

    @objc private func toggleDictation() {
        controller.toggleRecordingManually()
    }

    @objc private func pasteLast() {
        controller.pasteLastDictation()
    }

    @objc private func toggleFloatingButton() {
        controller.settingsStore.settings.floatingButtonEnabled.toggle()
    }

    @objc private func selectLanguage(_ sender: NSMenuItem) {
        guard let code = sender.representedObject as? String else { return }
        controller.settingsStore.settings.languageCode = code
    }

    @objc private func copyHistoryItem(_ sender: NSMenuItem) {
        guard let text = sender.representedObject as? String else { return }
        TextInserter.copyToClipboard(text)
    }

    @objc private func openModelsTab() {
        onOpenSettings(2)
    }

    @objc private func openSettings() {
        onOpenSettings(nil)
    }

    @objc private func quitApp() {
        NSApp.terminate(nil)
    }
}
