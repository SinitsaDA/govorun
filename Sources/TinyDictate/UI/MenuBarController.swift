import AppKit
import Combine
import Foundation

@MainActor
final class MenuBarController: NSObject, NSMenuDelegate {
    private let controller: AppController
    private let onOpenSettings: () -> Void
    private let statusItem: NSStatusItem
    private let menu = NSMenu()
    private var cancellables: Set<AnyCancellable> = []

    init(controller: AppController, onOpenSettings: @escaping () -> Void) {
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
    }

    private func updateIcon(for phase: DictationPhase) {
        guard let button = statusItem.button else { return }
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
            symbolName = "waveform"
            tint = nil
        case .recording:
            symbolName = "record.circle.fill"
            tint = .systemRed
        case .transcribing:
            symbolName = "sparkles"
            tint = .systemBlue
        }

        if let img = NSImage(systemSymbolName: symbolName, accessibilityDescription: "TinyDictate") {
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
        let statusTitle = "TinyDictate — \(controller.statusMessage)"
        let statusItemEntry = NSMenuItem(title: statusTitle, action: nil, keyEquivalent: "")
        statusItemEntry.isEnabled = false
        menu.addItem(statusItemEntry)

        let hintTitle = cfg.triggerMode == .hold
            ? "Удерживайте \(cfg.hotkey.displayName) для диктовки"
            : "Нажмите \(cfg.hotkey.displayName) для старта/стопа"
        let hintItem = NSMenuItem(title: hintTitle, action: nil, keyEquivalent: "")
        hintItem.isEnabled = false
        menu.addItem(hintItem)

        menu.addItem(.separator())

        let toggleTitle = controller.phase == .recording ? "Остановить запись" : "Начать диктовку"
        let toggleItem = NSMenuItem(title: toggleTitle, action: #selector(toggleDictation), keyEquivalent: "")
        toggleItem.target = self
        toggleItem.isEnabled = (controller.phase == .idle || controller.phase == .recording)
        menu.addItem(toggleItem)

        // Language submenu
        let langParent = NSMenuItem(title: "Язык: \(cfg.language.shortTitle)", action: nil, keyEquivalent: "")
        let langMenu = NSMenu()
        for option in LanguageOption.allCases {
            let item = NSMenuItem(title: option.title, action: #selector(selectLanguage(_:)), keyEquivalent: "")
            item.target = self
            item.representedObject = option.rawValue
            item.state = (option == cfg.language) ? .on : .off
            langMenu.addItem(item)
        }
        langParent.submenu = langMenu
        menu.addItem(langParent)

        // Recent history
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

        menu.addItem(.separator())

        let settingsItem = NSMenuItem(title: "Настройки…", action: #selector(openSettings), keyEquivalent: ",")
        settingsItem.target = self
        menu.addItem(settingsItem)

        let quitItem = NSMenuItem(title: "Выйти из TinyDictate", action: #selector(quitApp), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)
    }

    @objc private func toggleDictation() {
        controller.toggleRecordingManually()
    }

    @objc private func selectLanguage(_ sender: NSMenuItem) {
        guard let raw = sender.representedObject as? String,
              let option = LanguageOption(rawValue: raw) else { return }
        controller.settingsStore.settings.language = option
    }

    @objc private func copyHistoryItem(_ sender: NSMenuItem) {
        guard let text = sender.representedObject as? String else { return }
        TextInserter.copyToClipboard(text)
    }

    @objc private func openSettings() {
        onOpenSettings()
    }

    @objc private func quitApp() {
        NSApp.terminate(nil)
    }
}
