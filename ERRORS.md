# Ошибки и решения

## 2026-12-17 — Windows v1.3.0: проверка обновлений и скачивание языков падали с ошибкой `no TLS backend is configured`
- **Симптом:** при нажатии «Проверить обновления» на вкладке «Языки» на Windows появлялась ошибка `Unknown Scheme: cannot make HTTPS request because no TLS backend is configured`.
- **Причина:** в `windows/Cargo.toml` использовался `ureq 2` с `default-features = false, features = ["native-tls", "json"]`. В `ureq 2.x` фича `native-tls` лишь включает метод `.tls_connector(...)`, но не создаёт TLS-коннектор по умолчанию — без явной передачи `native_tls::TlsConnector::new()` все HTTPS-запросы отклонялись.
- **Решение (Windows v1.3.1):** добавлен `native-tls = "0.2"` и хелпер `ModelManager::build_https_agent()` с `TlsConnector::new()` (системный Windows SChannel) для проверки обновлений и скачивания языковых моделей, плюс unit-тест инициализации TLS.

## 2026-12-17 — Windows v1.2.0: клик мышкой по плавающей кнопке не запускал диктовку и не сохранял перетаскивание
- **Симптом:** плавающая кнопка на Windows `v1.2.0` отображалась и загоралась красным при нажатии горячей клавиши, но при клике мышкой по самой кнопке диктовка не запускалась (в `govorun.log` не было ни одной записи `Floating button clicked`), а позиция перетаскивания не сохранялась (`floating_button_x/y: null`).
- **Причина (найдена совместно с Codex и подтверждена на Windows 11 тестом `CaptureProbe`):** в `windows/src/floating_button.rs` обработчик `WM_LBUTTONUP` вызывал `ReleaseCapture()` *до* чтения флага `d.pressed`. В Win32 `ReleaseCapture()` синхронно (прямо внутри вызова) отправляет окну `WM_CAPTURECHANGED`, который сбрасывал `d.pressed = false` и `d.dragged = false`. После возврата из `ReleaseCapture()` проверка `if d.pressed` всегда оказывалась ложной — 100% кликов и завершений перетаскивания молча отбрасывались.
- **Решение (Windows v1.2.1):** вынесена тестируемая машина жестов `DragGestureState`, в `WM_LBUTTONUP` результат клика/перетаскивания считывается и сбрасывается *до* вызова `ReleaseCapture()` (при этом сам `ReleaseCapture()` вызывается вне `DRAG.with(...)`, чтобы синхронный `WM_CAPTURECHANGED` не вызвал повторный захват `RefCell`), порог перетаскивания увеличен до 7 px, добавлен фолбэк слежения за быстрым перетаскиванием вне окна при `WS_EX_NOACTIVATE`, логирование и unit-тесты.

## 2026-12-17 — Windows v1.1.4: глобальный `WH_KEYBOARD_LL` молчал в режиме записи в окне настроек, а `ShowWindow(SW_HIDE)` без `Visible(false)` снова вызывал 100% CPU
- **Симптом:** в `v1.1.4` при клике «Записать клавишу» в `govorun.log` фиксировался вход в режим записи (`Hotkey capture mode: true`), но за 14 секунд в окне настроек `WH_KEYBOARD_LL` не получил ни одного нажатия (хотя в Antigravity `Правый Ctrl` сработал мгновенно); кроме того, без `ViewportCommand::Visible(false)` главный поток `eframe 0.31.1` снова уходил в 100% CPU.
- **Причина (подтверждена совместно с Codex):**
  1. Запись клавиш в окне настроек опиралась исключительно на глобальный `WH_KEYBOARD_LL` (плюс `diag::log` держал `HOOK_STATE.lock()`).
  2. В `eframe 0.31.1` / `winit 0.30.13` (`run.rs:158-179`, баг `emilk/egui#7776`, исправлен в PR `#7905`) скрытие окна напрямую через `ShowWindow(SW_HIDE)` оставляет `winit` в `ControlFlow::Poll` вне `App::update()`, поэтому `thread::sleep()` внутри `update()` не помогает.
- **Решение (Windows v1.1.5):** добавили тройной захват при записи (`egui::Event::Key` + прямой опрос `GetAsyncKeyState` + `WH_KEYBOARD_LL` с `WaitingForRelease`), ручной конструктор сочетания (`Ctrl/Alt/Shift/Win` + выбор клавиши + «Применить»), проверку сохранения `settings.json`, и вернули `ViewportCommand::Visible(false)` с отложенным `--minimized` на 2-м кадре.

## 2026-12-17 — Windows v1.1.3: не записываются сочетания (`Alt + A`) и не нажимаются кнопки настроек после сворачивания в трей
- **Симптом:** после установки `Govorun v1.1.3` диктовка по `Правый Ctrl` и 0% CPU заработали, но назначить сочетание вроде `Alt + A` или переназначить кнопки в окне настроек не получалось.
- **Причина:**
  1. Вызов `ViewportCommand::Visible(false)` на Windows в `eframe 0.31` (баг `emilk/egui#5229`) после сворачивания окна в трей ломал обработку кликов при возврате окна.
  2. В `windows/src/hotkey.rs` при записи сочетания модификаторы проглатывались (`swallow = true`), поэтому `GetAsyncKeyState` возвращал `false` и сочетание не видело `Alt`/`Ctrl`/`Shift`, а отмена по `Esc` не уведомляла UI.
- **Решение (Windows v1.1.4):** убрали `ViewportCommand::Visible(false)` (оставив Win32 `ShowWindow` + защитный `sleep` в скрытом состоянии), перевели `hotkey.rs` на собственный трекинг модификаторов `TrackedMods` + `CaptureCancelled` и покрыли сценарии unit-тестами.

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
