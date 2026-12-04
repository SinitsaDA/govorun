import AppKit
import SwiftUI

@main
@MainActor
final class TinyDictateMain: NSObject, NSApplicationDelegate {
    private var controller: AppController!
    private var menuBar: MenuBarController!
    private var settingsWindow: NSWindow?
    private var settingsUIState: SettingsUIState!

    static func main() {
        if let idx = CommandLine.arguments.firstIndex(of: "--self-test"), idx + 1 < CommandLine.arguments.count {
            runSelfTest(pcmPath: CommandLine.arguments[idx + 1])
            return
        }
        let app = NSApplication.shared
        let delegate = TinyDictateMain()
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        app.run()
    }

    private static func runSelfTest(pcmPath: String) {
        let sem = DispatchSemaphore(value: 0)
        var exitCode: Int32 = 0
        Task.detached {
            do {
                let engine = TinyASREngine()
                try await engine.loadModels()
                let data = try Data(contentsOf: URL(fileURLWithPath: pcmPath))
                let count = data.count / MemoryLayout<Float>.size
                let samples = data.withUnsafeBytes { raw -> [Float] in
                    let buf = raw.bindMemory(to: Float.self)
                    return Array(buf.prefix(count))
                }
                let result = try await engine.transcribe(samples: samples, languages: "ru", beamWidth: 4)
                let replaced = TextInserter.applyReplacements(to: result.text, rules: StoredSettings().replacements)
                print("LANG=\(result.detectedLanguage) TIME_MS=\(result.elapsedMs) PCORES=\(engine.performanceCores)")
                print("TEXT=\(replaced)")
            } catch {
                fputs("SELF_TEST_ERROR: \(error.localizedDescription)\n", stderr)
                exitCode = 1
            }
            sem.signal()
        }
        sem.wait()
        exit(exitCode)
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        controller = AppController()
        settingsUIState = SettingsUIState()
        menuBar = MenuBarController(controller: controller) { [weak self] tab in
            self?.showSettingsWindow(tab: tab)
        }

        let forceSettings = CommandLine.arguments.contains("--settings")
        if forceSettings || !PermissionsManager.hasMicrophoneAccess || !PermissionsManager.hasAccessibilityAccess {
            showSettingsWindow(tab: nil)
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        showSettingsWindow(tab: nil)
        return true
    }

    @MainActor
    func showSettingsWindow(tab: Int?) {
        if let tab {
            settingsUIState.selectedTab = tab
        }

        if let window = settingsWindow {
            window.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
            return
        }

        let rootView = SettingsView(
            controller: controller,
            store: controller.settingsStore,
            modelManager: controller.modelManager,
            uiState: settingsUIState
        )
        let hosting = NSHostingController(rootView: rootView)
        let window = NSWindow(contentViewController: hosting)
        window.title = "TinyDictate — Настройки"
        window.styleMask = [.titled, .closable, .miniaturizable]
        window.isReleasedWhenClosed = false
        window.center()
        window.makeKeyAndOrderFront(nil)

        self.settingsWindow = window
        NSApp.activate(ignoringOtherApps: true)
    }
}
