# План разработки: Govorun для Android

## Цель
Собрать нативное Android-приложение **Govorun** (`arm64-v8a`) в подпапке `android/` репозитория `SinitsaDA/govorun` с автоматической сборкой `.apk` через **GitHub Actions** и публикацией в **GitHub Releases**.

## Рекомендуемая архитектура
- **Язык и UI:** **Kotlin + Jetpack Compose** (Material 3).
- **Движок речи:** `dkaraush/tinyasr`, скомпилированный в `libtinyasr.so` (`aarch64-linux-android`) через `cargo-ndk` + тонкий JNI-мост (`tinyasr_jni.rs` с привязкой к большим ядрам CPU по рекомендации `tinyasr.h`).
- **Два режима работы в одном приложении:**
  1. **Системная голосовая клавиатура (`InputMethodService` / IME):** в любом приложении (Telegram, WhatsApp, браузер, заметки) пользователь переключается на клавиатуру «Говорун», нажимает/удерживает кнопку микрофона, говорит — текст со знаками препинания вставляется через `currentInputConnection.commitText(...)`. Есть кнопка возврата к обычной клавиатуре, пробел, удаление и Enter.
  2. **Основное приложение (Настройки):** выбор/загрузка языковых моделей из `dkaraush/tinyasr` (с проверкой HTTPS-хостов, Git blob SHA-1 и лимитами распаковки), выбор языка, пользовательский словарь замен, история диктовок и поле для теста.
- **Запись звука:** `AudioRecord` (16 kHz, `CHANNEL_IN_MONO`, `ENCODING_PCM_FLOAT`).

## Этапы
1. Создать Rust-обёртку `android/tinyasr-jni/` (`cdylib` → `libtinyasr.so` под `aarch64-linux-android` + `armeabi-v7a`).
2. Создать Gradle/Kotlin проект в `android/` с `InputMethodService` (голосовая клавиатура с красивой анимацией записи) и экраном настроек на Compose.
3. Добавить менеджер моделей (скачивание с GitHub с проверкой SHA и лимитами) и встроенную базовую модель `en-ru-uk` + `silero_vad.onnx`.
4. Настроить `.github/workflows/release-android.yml` на `ubuntu-latest` (Android SDK + NDK + `cargo-ndk`) → сборка подписанного `Govorun-android-arm64.apk` и публикация в GitHub Releases.
