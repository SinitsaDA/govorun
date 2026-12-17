# Ошибки и решения

## 2026-12-17 — Windows v1.1.2: горячие клавиши не срабатывают при удалённом вводе (Aspia), 100% CPU в трее и потеря текста при фокусе на окне Говоруна/Администратора
- **Симптом:** после установки `Govorun v1.1.2` на Windows в `govorun.log` не появлялось ни одного `Hotkey event:`, при диктовке кнопкой текст распознавался, но не появлялся в Блокноте и пропадал из буфера обмена, а после закрытия окна крестиком в трей главный поток `Govorun.exe` (`eframe`/`winit`) стабильно грузил 100% одного ядра CPU.
- **Причина:**
  1. `windows/src/hotkey.rs` отбрасывал все клавиши с флагом `LLKHF_INJECTED` (`0x10`) вместо проверки собственной метки `dwExtraInfo`, из-за чего все нажатия через Aspia/RDP/программные клавиатуры игнорировались.
  2. `windows/src/app.rs` скрывал окно через Win32 `ShowWindow(SW_HIDE)` в обход `eframe`/`winit` (`ViewportCommand::Visible(false)`), что на Windows без VSync приводило к бесконечному циклу перерисовки на 100% одного ядра CPU.
  3. `windows/src/clipboard.rs` открывал буфер с `OpenClipboard(NULL)`, не проверял результат `SetClipboardData`, и при фокусе на окне Говоруна или окне Администратора (UIPI) отправлял `Ctrl+V` в пустоту, а затем стирал текст возвратом буфера.
- **Решение (Windows v1.1.3):** перевели фильтрацию собственных клавиш на `dwExtraInfo == GOVORUN_KEY_EXTRA_INFO` + нормализацию `VK_CONTROL`/`VK_MENU` по `LLKHF_EXTENDED`; перевели скрытие окна на `ViewportCommand::Visible(false)` + проверку `IsWindowVisible` с защитной паузой; привязали `OpenClipboard` к `HWND`, добавили проверку `SetClipboardData`, `VK_LCONTROL` и сохранение текста в буфере при фокусе на окне Говоруна или Администратора.

## 2026-12-04 — `SwiftUIMacros.StateMacro` не найден при сборке через CommandLineTools
- **Симптом:** `swift build` падал с ошибкой `external macro implementation type 'SwiftUIMacros.StateMacro' could not be found for macro 'State()'`.
- **Причина:** на Mac установлены только `CommandLineTools` (без полного `Xcode.app`), где в SDK macOS 27.2 отсутствует плагин макросов `SwiftUIMacros` для `@State`.
- **Решение:** заменили `@State` в `SettingsView.swift` на `ObservableObject` + `@ObservedObject` (`SettingsUIState`, `HotkeyRecorderState`), которые не требуют плагина макросов SwiftUI.
