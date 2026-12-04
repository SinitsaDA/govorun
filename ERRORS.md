# Ошибки и решения

## 2026-12-04 — `SwiftUIMacros.StateMacro` не найден при сборке через CommandLineTools
- **Симптом:** `swift build` падал с ошибкой `external macro implementation type 'SwiftUIMacros.StateMacro' could not be found for macro 'State()'`.
- **Причина:** на Mac установлены только `CommandLineTools` (без полного `Xcode.app`), где в SDK macOS 27.2 отсутствует плагин макросов `SwiftUIMacros` для `@State`.
- **Решение:** заменили `@State` в `SettingsView.swift` на `ObservableObject` + `@ObservedObject` (`SettingsUIState`, `HotkeyRecorderState`), которые не требуют плагина макросов SwiftUI.
