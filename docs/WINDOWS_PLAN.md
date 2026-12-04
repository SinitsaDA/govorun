# План разработки: Govorun для Windows (32-бит и 64-бит)

## Цель
Собрать лёгкое нативное приложение **Govorun** для Windows (**x64** и **x86 / 32-бит**) в подпапке `windows/` репозитория `SinitsaDA/govorun` с автоматической сборкой через **GitHub Actions** и публикацией в **GitHub Releases**:
- **Универсальный установщик `.exe`** (`Govorun-Setup.exe`, Inno Setup): сам определяет разрядность Windows (64-бит или 32-бит), устанавливает соответствующий бинарник (`x64` или `x86`) в нужную папку (`Program Files\Govorun`) и содержит один общий комплект моделей.
- **Установщики `.msi`** (WiX Toolset): `Govorun-x64.msi` (64-бит, `Program Files\Govorun`) и `Govorun-x86.msi` (32-бит, `Program Files\Govorun` на 32-бит или `Program Files (x86)\Govorun` на 64-бит) — формат MSI по спецификации Microsoft требует отдельного пакета на каждую разрядность.
- **Портативные архивы `.zip`**: `Govorun-windows-x64.zip` и `Govorun-windows-x86.zip`.

## Стек
- **Язык:** чистый **Rust** (напрямую подключает `dkaraush/tinyasr` — AVX-512/AVX2/SSE2 на x64 и переносимые ядра на 32-бит x86; без WebView, Electron и лишних рантаймов).
- **Системный трей и иконка:** `tray-icon` + `muda` + иконка птицы Говоруна (`Resources/AppIcon.png` → `windows/assets/Govorun.ico`).
- **Окно настроек:** `eframe` / `egui` (компактное нативное окно, сворачивается в трей при закрытии).
- **Плавающий индикатор записи (HUD):** нативное прозрачное Win32 layered-окно (`WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT`), 60fps, 5 анимаций (Поток, Аврора, Спектр, Пульс, Волна) — не перехватывает фокус.
- **Запись микрофона:** `cpal` (WASAPI, автоматический ресемплинг в 16 кГц mono float32, выбор микрофона).
- **Глобальная горячая клавиша:** низкоуровневый Win32 hook `WH_KEYBOARD_LL` (одиночные модификаторы `Правый Alt`, `Правый Ctrl` и любые сочетания; режимы удержания и переключения; отмена по `Esc`).
- **Вставка текста и буфер обмена:** Win32 Clipboard + `SendInput` (`Ctrl+V`) с возвратом прежнего буфера и защитой от попадания в историю буфера Windows (`ExcludeClipboardContentFromMonitorProcessing`).
- **Автозапуск:** `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` с флагом `--minimized`.
- **Обновление моделей:** порт `ModelManager` (белый список HTTPS-хостов GitHub, проверка Git blob SHA-1, лимиты 150/220 МБ против gzip-бомб, проверка совместимости и горячая перезагрузка).

## Этапы
1. Подготовить структуру `windows/`, иконку `.ico` и базовые модули (настройки, история, словарь, движок `tinyasr`, менеджер моделей).
2. Реализовать захват аудио (`cpal` → 16 kHz f32), Win32 глобальную горячую клавишу, вставку `Ctrl+V` с возвратом буфера, звуки, трей и автозапуск.
3. Реализовать окно настроек (`eframe`/`egui`) и нативный прозрачный Win32 HUD с 5 анимациями.
4. Настроить установщики: универсальный `govorun.iss` (Inno Setup, 32/64-бит) и `govorun.wxs` (WiX `.msi` для x64 и x86).
5. Настроить `.github/workflows/release-windows.yml` на `windows-latest` → сборка `x86_64` и `i686`, генерация `.exe`, `.msi` и `.zip`, публикация в GitHub Releases.
