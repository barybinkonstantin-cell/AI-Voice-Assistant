# Development Notes

## 2026-06-02 - старт реализации

### Что сделано

- В рабочую папку перенесена база NanoWhisper.
- Сохранены документы проекта:
  - `docs/TECHNICAL_SPEC.md`
  - `docs/superpowers/plans/2026-06-02-voice-dictation-assistant.md`
- Создан локальный Git-репозиторий на ветке `feature/voice-dictation-assistant`.
- Установлены npm-зависимости.
- Базовая frontend-сборка выполнена успешно.
- Приложение переименовано в `Voice Dictation Assistant`.
- Updater отключён для MVP.
- Установлен Rust toolchain через `rustup`.
- Удалён остаточный `updater:default` permission из Tauri capabilities.

### Проверки

```bash
node --version
npm --version
npx tauri --version
npm run build
```

Результат:

- `Node.js`: `v20.20.1`
- `npm`: `10.8.2`
- `tauri-cli`: `2.10.1`
- `rustc`: `1.96.0`
- `cargo`: `1.96.0`
- `npm run build`: успешно
- `npm run build` после переименования: успешно
- `npm run build` после удаления updater: успешно
- `cargo test`: успешно, 4 теста пройдены
- `cargo build`: успешно

### Коммиты

- `22dd3a1 chore: import NanoWhisper base`
- `0288124 chore: rename app to Voice Dictation Assistant`
- `0d4ec9a chore: remove updater from MVP`
- `62c1434 docs: record phase 1 progress`

## 2026-06-02 - Phase 2.1 OpenAI-only backend settings

### Что сделано

- `AppSettings` в Rust упрощён под MVP:
  - один `api_key`;
  - модель по умолчанию `gpt-4o-transcribe`;
  - будущие поля `selected_microphone` и `processing_mode`;
  - без Gemini/custom provider/proxy/language настроек.
- Проверка API key теперь использует только OpenAI transcription endpoint.
- Основной поток записи и retry-транскрибации теперь идут только через OpenAI.
- HTTP-клиент упрощён: без пользовательских proxy-настроек.
- Удалён неиспользуемый Gemini-код из Rust backend.
- Добавлены Rust-тесты на дефолтные OpenAI-only настройки.

### Проверки

```bash
npm run build
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- `npm run build`: успешно
- `cargo test`: успешно, 6 тестов пройдены
- `cargo build`: успешно

## 2026-06-02 - Phase 2.2 OpenAI-only frontend settings

### Что сделано

- `src/types.ts` обновлён под MVP-настройки:
  - `api_key`;
  - `model`;
  - `selected_microphone`;
  - `shortcut`;
  - `processing_mode`;
  - `sound_enabled`;
  - позиция overlay.
- Из UI настроек удалены:
  - выбор provider;
  - Gemini API key;
  - custom OpenAI base URL;
  - proxy-настройки;
  - выбор языка.
- В форме подключения оставлены только OpenAI API key, модель `gpt-4o-transcribe` и кнопка проверки.
- Из списка истории убрана retry-кнопка, потому что целевой MVP не должен зависеть от постоянного хранения аудио.

### Проверки

```bash
npm run build
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- `npm run build`: успешно
- `cargo test`: успешно, 6 тестов пройдены
- `cargo build`: успешно

## 2026-06-02 - Phase 3.1 microphone listing backend

### Что сделано

- В backend добавлен тип `MicrophoneDevice`.
- Добавлена функция `list_input_devices()` для получения списка доступных input-микрофонов через `cpal`.
- Добавлена Tauri-команда `list_microphones`.
- Команда зарегистрирована в `invoke_handler`.

### Проверки

```bash
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- `cargo test`: успешно, 6 тестов пройдены
- `cargo build`: успешно

## 2026-06-02 - Phase 3.2 record from selected microphone

### Что сделано

- `AudioRecorder::start` теперь принимает `selected_microphone`.
- Добавлен helper `select_input_device`.
- Если микрофон выбран, recorder ищет устройство по имени.
- Если микрофон не выбран, используется системный default input device.
- `start_recording` передаёт в recorder значение `saved.selected_microphone`.

### Проверки

```bash
cd src-tauri && cargo fmt
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- `cargo fmt`: успешно
- `cargo test`: успешно, 6 тестов пройдены
- `cargo build`: успешно

## 2026-06-02 - Phase 3.3 microphone selection UI

### Что сделано

- В frontend добавлено состояние списка микрофонов.
- Добавлена загрузка микрофонов через Tauri-команду `list_microphones`.
- На экране Settings добавлен dropdown выбора микрофона.
- Если микрофон не выбран, используется системный default microphone.
- Если список микрофонов не загрузился, UI показывает ошибку.

### Проверки

```bash
npm run build
cd src-tauri && cargo test
cd src-tauri && cargo build
npm run tauri dev
```

Результат:

- `npm run build`: успешно
- `cargo test`: успешно, 6 тестов пройдены
- `cargo build`: успешно
- `npm run tauri dev`: Vite поднялся на `http://localhost:1420/`, Tauri binary запустился, процесс остановлен вручную

## 2026-06-02 - Phase 4.1 text processing module

### Что сделано

- Создан `src-tauri/src/text_processing.rs`.
- Добавлены режимы обработки:
  - `as_spoken`;
  - `punctuation`;
  - `business`.
- Для `as_spoken` текст только очищается по краям от пробелов.
- Для `punctuation` и `business` подготовлены prompt-запросы к OpenAI Responses API.
- Добавлены Rust-тесты для маппинга режимов и поведения `as_spoken`.

### Проверки

```bash
cd src-tauri && cargo test text_processing --lib
cd src-tauri && cargo build
```

Результат:

- `cargo test text_processing --lib`: успешно, 3 теста пройдены
- `cargo build`: успешно

## 2026-06-02 - Phase 4.2 process text after transcription

### Что сделано

- После успешной транскрибации backend применяет выбранный `processing_mode`.
- Если режим `as_spoken`, текст только очищается от пробелов по краям.
- Если режим `punctuation` или `business`, текст отправляется в OpenAI Responses API для обработки.
- Если обработка текста не удалась, приложение использует исходную транскрипцию, чтобы не потерять результат.
- В историю добавлено поле `processing_mode`.
- Временное решение: `audio_path` пока сохранён до Phase 5, чтобы не ломать старую схему истории и retry-команду раньше отдельного шага удаления аудио.
- Добавлен Rust-тест, который проверяет сохранение `processing_mode` в истории.

### Проверки

```bash
cd src-tauri && cargo test history::tests --lib
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- `cargo test history::tests --lib`: успешно, 1 тест пройден
- `cargo test`: успешно, 10 тестов пройдены
- `cargo build`: успешно

## 2026-06-02 - Phase 4.3 processing mode UI

### Что сделано

- В frontend добавлены варианты режима обработки:
  - `Как сказано`;
  - `Исправить пунктуацию`;
  - `Деловой текст`.
- Select режима обработки добавлен в onboarding.
- Select режима обработки добавлен в Settings.
- Выбранное значение сохраняется в `settings.processing_mode`.

### Проверки

```bash
npm run build
```

Результат:

- `npm run build`: успешно

### Блокеры

- Блокер с отсутствующим Rust снят.
- После удаления updater первая Rust-сборка упала из-за старой строки `updater:default` в `src-tauri/capabilities/default.json`.
- Причина: updater-плагин был удалён из зависимостей и builder, но permission остался в capabilities.
- Исправление: `updater:default` удалён из capabilities, затем повторно выполнены:

```bash
cd src-tauri
cargo test
cargo build
```

### Примечания по окружению

Если в новом терминале `cargo` не найден, нужно подключить Rust окружение:

```bash
. "$HOME/.cargo/env"
```
