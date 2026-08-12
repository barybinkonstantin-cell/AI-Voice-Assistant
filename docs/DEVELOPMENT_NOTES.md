# Development Notes

## 2026-08-07 — Vulkan-ускорение локального Whisper на Windows

### Причина

- На Intel Core i5-3450 полная модель Small F16 оставалась на этапе «Распознаю локально…» более 20 минут даже после перехода на Greedy.
- На Mac те же модели работают быстро благодаря Metal GPU; Windows-сборка 1.30.2 использовала только CPU.
- Тестовый Windows-компьютер оснащён NVIDIA GeForce GT 650M. Современная CUDA не поддерживает её Compute Capability 3.0, но драйверы этой Kepler-карты поддерживают Vulkan.

### Решение

- Windows-сборка включает Vulkan backend `whisper.cpp` и автоматически выбирает первый доступный GPU.
- При отсутствии Vulkan-устройства сохраняется переносимый CPU-режим без AVX2/BMI2.
- Файлы Small и Medium не заменяются и не квантуются, поэтому качество модели не снижается.
- Small — первый сценарий ручной проверки. Medium может не поместиться в видеопамять старой GT 650M.

### Что осталось проверить

- Сборку Vulkan backend на Windows в GitHub Actions.
- Запуск Small на NVIDIA GeForce GT 650M и фактическое время короткой диктовки.

## 2026-08-06 — ускорение локального Whisper на Windows CPU

### Причина

- На Intel Core i5-3450 версия 1.30.1 не падала, но короткая диктовка оставалась на стадии «Распознаю локально…» более 20 минут.
- Диспетчер задач подтвердил, что процесс не завис: он использовал 69,5% CPU и 669 МБ памяти.
- Причина — `BeamSearch` с глубиной 5, который многократно увеличивает CPU-вычисления на компьютере без AVX2.

### Исправление

- Локальный Whisper переведён на быстрый `Greedy` с `best_of: 1`.
- Добавлен Rust-тест, закрепляющий быструю стратегию для портативной CPU-сборки.

## 2026-08-06 — падение Windows Whisper на процессоре без AVX2

### Причина

- При первой ручной проверке Windows 10 приложение аварийно завершалось при запуске локального распознавания Small.
- Windows зафиксировала `APPCRASH` с кодом исключения `c000001d` (`Illegal Instruction`).
- Тестовый Intel Core i5-3450 поддерживает AVX, но не AVX2. `whisper.cpp` собрался с оптимизацией под более новый CPU GitHub Actions, поэтому падение начиналось только при первых вычислениях Whisper.

### Исправление

- Windows workflow закрепляет `GGML_NATIVE=OFF`, `GGML_AVX=ON`, `GGML_AVX2=OFF` и `GGML_BMI2=OFF`.
- Перед тестами и релизной сборкой кэш `whisper-rs-sys` очищается, чтобы старая AVX2-библиотека не попала в новый установщик.
- `scripts/verify-windows-bundle.mjs` автоматически проверяет эти флаги и шаг очистки.

### Что осталось проверить

- Собрать новый Windows-установщик в GitHub Actions.
- Повторить локальную диктовку Small на Intel Core i5-3450.

## 2026-08-02 — universal macOS-установщик 1.29.0

### Что сделано

- Добавлена настройка сборки для macOS 13+: она синхронизирует Rust-линковку с Tauri и подключает системную библиотеку Apple `compiler-rt`, нужную Metal-ускорению Whisper.
- Собран универсальный установщик для Apple Silicon и Intel: `release/Голосовая клавиатура_1.29.0_universal.dmg`.
- Локальный Whisper официально требует Apple Silicon и macOS 13 или новее. API-режим по-прежнему доступен на Intel Mac.

### Проверки

- `cargo fmt -- --check`: успешно.
- `cargo build --release --target aarch64-apple-darwin`: успешно.
- `npm run tauri build -- --target universal-apple-darwin --bundles dmg,app`: успешно.
- `hdiutil verify`: образ DMG корректен.
- `codesign --verify --deep --strict`: приложение имеет корректную ad-hoc подпись.
- `lipo -archs`: внутри установщика есть `x86_64` и `arm64`.
- SHA-256: `9f23ca1e7f0411a1685cae1f7104e8dac5cc694bf95b33a33781fb36cdf261e5`.

## 2026-08-02 — версия 1.29 и подпись разработчика

### Что сделано

- Версия приложения обновлена с `0.1.29` до технической `1.29.0`; в интерфейсе показывается `v1.29`.
- Внизу настроек добавлена строка: версия слева, «Разработчик: Константин Барыбин · Telegram» справа.
- Telegram открывает канал `https://t.me/BKAStudio` во внешнем браузере.
- После нажатия «Выбрать» у локальной модели метка «Выбрана» обновляется сразу, без закрытия настроек.

### Проверки

- `npm run build`: успешно.
- `cargo fmt -- --check`, `cargo test`, `cargo build`: успешно, 71 Rust-тест пройден.
- Ручная проверка: показ `v1.29`, открытие Telegram и немедленное обновление статуса выбранной модели — успешно.

## 2026-08-02 — исправление продолжения загрузки модели Whisper

### Что исправлено

- При отмене первой загрузки модель теперь сохраняется в постоянном файле `.partial`.
- Повторное нажатие «Продолжить загрузку» отправляет запрос с сохранённого места, а не начинает скачивание заново.

### Проверки

- `cargo fmt -- --check`: успешно.
- `cargo test`: успешно, 71 тест пройден.
- `cargo build`: успешно.
- `npm run build`: успешно.
- Ручная проверка Small: начать загрузку, отменить, продолжить; первый показанный процент после продолжения был больше `0%`.

### Известные замечания

- Сборка выводит четыре предупреждения Rust о неиспользуемом коде; они не мешают запуску и не относятся к исправлению загрузки.

## 2026-08-02 - локальный Whisper: автоматическая проверка и документация

### Что сделано

- Документация обновлена для двух способов распознавания: локальный Whisper и OpenAI API.
- Зафиксированы локальные модели: `Small` около 466 МБ и `Medium` около 1,5 ГБ; модели скачиваются в интерфейсе приложения без Terminal.
- Описаны один повтор временной ошибки API, локальная подстраховка и безопасный срок хранения неудачного аудио — до 7 дней с возможностью повторить распознавание.
- Локальный Whisper в этой версии официально ограничен macOS на Apple Silicon.

### Автоматические проверки

- `rg -n "api_key.*(info|debug|error)|Transcription:" src-tauri/src`: совпадений нет; в проверяемом Rust-коде не найдено логирования API key или сырого текста транскрипции по этому шаблону.
- `rg -n "pending_audio_path" src src-tauri/src`: успешно; поле используется в backend для хранения, повтора и очистки только неудачного аудио.
- `rg -n "ggml-(small|medium)\\.bin" src-tauri/src/whisper_models.rs`: успешно; в каталоге моделей зафиксированы `ggml-small.bin` и `ggml-medium.bin`.
- `npm run build`: успешно.
- `cd src-tauri && cargo fmt --check`: успешно.
- `cd src-tauri && cargo test --lib`: успешно, 70 тестов пройдены.
- `cd src-tauri && cargo build --locked`: успешно. Есть 4 предупреждения Rust о неиспользуемых элементах (`dead_code`), ошибок сборки нет.
- `git diff --check`: успешно.

### Ручные проверки

- Small: скачана, отменена и продолжена; после исправления продолжение идёт не с нуля.
- Small: выбрана и успешно использована для локальной диктовки; текст вставлен в активное поле.
- API fallback: при отключённом Wi-Fi текст успешно распознан локальной моделью после попытки API.
- Не повторялись вручную: Medium, повтор полностью неудачной записи из истории и сборка/установка `.dmg`. Сценарий неудачной записи покрыт автоматическими Rust-тестами; ручная проверка потребовала бы удалить уже скачанную Small или временно менять API key.
- Обнаружено не блокирующее UX-замечание: после нажатия «Выбрать» метка «Выбрана» появляется после «Готово» и повторного открытия настроек, а не сразу.

## 2026-06-03 - подготовка unsigned Windows MVP

### Что сделано

- Зафиксирован подход для первого Windows MVP: собрать установщик без code signing certificate.
- Из Windows bundle config удалён `signCommand`, который требовал `nanowhisper-sign.cmd` и мог блокировать локальную unsigned-сборку.
- В README добавлена инструкция для сборки в Windows VM.
- В техническом задании зафиксировано, что unsigned Windows build подходит для ручной проверки, но перед широкой публикацией желательно добавить code signing certificate.

### Что нужно проверить на Windows

- запуск приложения;
- system tray icon;
- открытие основного окна из tray;
- ввод и проверка OpenAI API key;
- загрузка списка микрофонов;
- запись через микрофон по умолчанию;
- старт записи через Right Ctrl;
- остановка записи через Right Ctrl;
- overlay-индикатор во время записи;
- завершение транскрибации;
- копирование текста в буфер обмена;
- авто-вставка текста в Notepad;
- ручная вставка, если авто-вставка не сработала;
- запись появляется в истории;
- выход из приложения через tray menu.

### Проверки

- `node -e "JSON.parse(require('fs').readFileSync('src-tauri/tauri.conf.json','utf8')); console.log('tauri.conf.json ok')"`: успешно.
- `npm run build`: успешно.
- `cd src-tauri && cargo fmt -- --check`: успешно.
- `cd src-tauri && cargo test`: успешно, 15 тестов пройдены.
- `cd src-tauri && cargo build`: успешно.

## 2026-06-03 - GitHub release опубликован

### Что сделано

- Код опубликован в публичном GitHub repository:
  - `https://github.com/barybinkonstantin-cell/AI-Voice-Assistant`
- Создан GitHub Release `v0.1.29`.
- К релизу прикреплён `.dmg`:
  - `AI-Voice-Assistant_0.1.29.dmg`
- Прямая ссылка на скачивание:
  - `https://github.com/barybinkonstantin-cell/AI-Voice-Assistant/releases/download/v0.1.29/AI-Voice-Assistant_0.1.29.dmg`
- Проверено, что API key не найден в локальном `.dmg`, смонтированном `.app` и исходниках.
- Объяснено, что API key отображался на компьютере пользователя из локального файла `~/.nanowhisper/settings.json`, а не из GitHub Release.

### Проверки

- `git ls-remote --heads --tags origin main v0.1.29`
- HTTP-проверка GitHub Release: `200`
- HTTP-проверка прямой ссылки `.dmg`: redirect на GitHub release asset и `200`
- Скан локального `.dmg` на OpenAI-key-like строки: `0`
- Скан смонтированного `.app` на OpenAI-key-like строки: `0`

## 2026-06-03 - подготовка публичного GitHub repo

### Что сделано

- README расширен для публичной GitHub-страницы:
  - описание продукта;
  - инструкция установки;
  - инструкция подключения OpenAI API key;
  - модели и ориентировочная стоимость;
  - локальный запуск и сборка;
  - публикация `.dmg` через GitHub Releases.
- Добавлен текст релиза `docs/releases/v0.1.29.md`, который можно использовать для GitHub Release.
- Удалены старые GitHub Actions workflows из исходной базы, потому что они требовали чужие Apple/Azure signing secrets и могли путать публичный MVP.
- Проверено, что `release/` исключён из git и `.dmg` должен публиковаться как GitHub Release asset.

### Проверки

- Скан на реальные OpenAI API keys и токены в публикуемых файлах.
- `git status --short`

## 2026-06-03 - пересборка macOS release и имя файла

### Что сделано

- Пересобран unsigned universal `.dmg`, чтобы установщик включал свежие изменения интерфейса.
- Готовый файл для отправки переименован в `release/AI-Voice-Assistant_0.1.29.dmg`.
- Старый файл `release/Голосовая клавиатура_0.1.29_universal.dmg` удалён из `release/`, чтобы не было путаницы.

### Проверки

- `npm run tauri build -- --target universal-apple-darwin --bundles dmg,app`
- `hdiutil verify release/AI-Voice-Assistant_0.1.29.dmg`

## 2026-06-03 - добавление mini-модели транскрибации

### Что сделано

- В UI выбора модели добавлена `gpt-4o-mini-transcribe`.
- В названия моделей добавлены ориентировочные цены OpenAI за минуту транскрибации:
  - `gpt-4o-transcribe` - `$0.006 / minute`;
  - `gpt-4o-mini-transcribe` - `$0.003 / minute`.
- Цены проверены по официальной странице OpenAI API Pricing.

### Проверки

- `npm run build`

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

## 2026-06-02 - Phase 5 and Phase 6 history without persistent audio

### Что сделано

- История backend переведена на целевую схему без постоянного хранения аудиофайлов:
  - `text`;
  - `transcription_model`;
  - `processing_mode`;
  - `timestamp`;
  - `duration_ms`.
- Поле `audio_path` удалено из рабочей структуры `HistoryEntry`.
- Команда `retry_transcription` удалена из Tauri-команд и `invoke_handler`.
- `stop_and_transcribe` больше не сохраняет WAV-файл в `~/.nanowhisper/audio/`.
- WAV-данные остаются только в памяти и используются для одного запроса к OpenAI.
- Добавлена безопасная миграция старой истории: данные из старых колонок `model` и `audio_path` переносятся в новую таблицу без потери текста.
- Добавлен тест, который проверяет перенос старой истории в новую схему.

### Проверки

```bash
npm run build
cd src-tauri && cargo test history::tests --lib
cd src-tauri && cargo test
cd src-tauri && cargo build
rustfmt --edition 2021 --check src/history.rs src/commands.rs src/lib.rs
```

Результат:

- `npm run build`: успешно
- `cargo test history::tests --lib`: успешно, 2 теста пройдены
- `cargo test`: успешно, 11 тестов пройдены
- `cargo build`: успешно
- `rustfmt --edition 2021 --check src/history.rs src/commands.rs src/lib.rs`: успешно

### Важная заметка

- В рабочем коде больше нет `retry_transcription`, `audio_dir`, `audio_filename`, `get_entry_by_id`, `update_entry` и обращений к `.audio_path`.
- Строка `audio_path` осталась только в legacy-миграции и тесте миграции, чтобы старые локальные базы корректно обновлялись.

## 2026-06-02 - Phase 7 paste fallback notification

### Что сделано

- Backend теперь отправляет событие `paste-failed`, если автоподстановка через `simulate_paste` не сработала.
- Frontend слушает событие `paste-failed`.
- В окне истории показывается подсказка: `Текст скопирован в буфер обмена. Вставьте его вручную.`
- Подсказка скрывается автоматически через 5 секунд.
- Проверено, что код не симулирует Enter после вставки.

### Проверки

```bash
cd src-tauri && cargo test exposes_paste_failed_event_name --lib
npm run build
cd src-tauri && cargo test
cd src-tauri && cargo build
rustfmt --edition 2021 --check src/lib.rs src/history.rs src/commands.rs
rg -n "Enter|Return|Key::Return|Key::Enter" src-tauri/src src
```

Результат:

- `cargo test exposes_paste_failed_event_name --lib`: успешно, 1 тест пройден
- `npm run build`: успешно
- `cargo test`: успешно, 12 тестов пройдены
- `cargo build`: успешно
- `rustfmt --edition 2021 --check src/lib.rs src/history.rs src/commands.rs`: успешно
- Поиск Enter/Return нашёл только комментарии и отображение названия клавиши в UI, не симуляцию нажатия.

## 2026-06-02 - Phase 8 MVP UI simplification

### Что сделано

- Onboarding приведён к MVP-структуре:
  - OpenAI API key;
  - Microphone;
  - Accessibility permission, только на macOS;
  - Microphone selection;
  - Shortcut;
  - Text mode.
- Settings приведены к MVP-структуре:
  - OpenAI API key и модель;
  - Microphone;
  - Shortcut;
  - Text mode;
  - Sound effects;
  - Permissions.
- Выбор микрофона вынесен в общий UI-компонент `MicrophoneSelect`, чтобы не дублировать dropdown в onboarding и settings.
- Из app-кода убраны старые provider-формулировки `Speech Provider`, `Text Processing`, `Gemini`, `OpenAI-compatible`, `Proxy`, `whisper-1`.
- Дополнительно убраны оставшиеся пользовательские подписи `NanoWhisper` из title основного окна, пункта menu bar/tray, overlay title и macOS permission-текстов.
- `src/App.css` не менялся, потому что существующих стилей хватило для нового порядка блоков.

### Проверки

```bash
npm run build
rg -n "Speech Provider|Text Processing|Gemini|OpenAI-compatible|Proxy|whisper-1" src src-tauri/src
cd src-tauri && cargo test
cd src-tauri && cargo build
rustfmt --edition 2021 --check src/lib.rs src/history.rs src/commands.rs src/recorder.rs src/transcribe.rs
```

Результат:

- `npm run build`: успешно
- Поиск старых provider-слов в `src` и `src-tauri/src`: совпадений нет
- `cargo test`: успешно, 12 тестов пройдены
- `cargo build`: успешно
- `rustfmt --edition 2021 --check src/lib.rs src/history.rs src/commands.rs src/recorder.rs src/transcribe.rs`: успешно

## 2026-06-02 - Phase 9 macOS manual test, partial

### Что проверено

- `npm run tauri dev` успешно запустил Vite на `http://localhost:1420/`.
- Tauri dev-сборка успешно запустила binary `target/debug/voice-dictation-assistant`.
- За несколько секунд после запуска ошибок в консоли не появилось.
- Dev-процессы после проверки остановлены вручную.

### Что ещё нужно проверить руками

- Ввод и проверку OpenAI API key.
- Запрос разрешений Microphone и Accessibility.
- Появление списка микрофонов.
- Настройку shortcut.
- Выбор Text mode.
- Диктовку в Notes/TextEdit.
- Диктовку в browser input.
- Что приложение не нажимает Enter и не отправляет сообщения автоматически.
- Paste fallback без Accessibility permission: текст должен остаться в clipboard, а UI должен показать подсказку.

### Результат

- macOS startup check: успешно.
- API key check: не проверено.
- Microphone selection: не проверено.
- Hotkey: не проверено.
- Notes paste: не проверено.
- Browser paste: не проверено.
- Paste fallback: не проверено.
- Known issues: полная ручная диктовка ещё не выполнена.

## 2026-06-02 - Phase 10.1 static verification

### Что проверено

- Запрещённые старые provider/model строки:
  - `whisper-1`;
  - `Gemini`;
  - `OpenAI-compatible`.
- Использование OpenAI API key.
- Отсутствие постоянного хранения аудио в рабочем коде.
- Отсутствие симуляции `Enter` после вставки.
- Frontend production build.
- Rust tests.
- Rust build.

### Команды

```bash
rg "whisper-1|Gemini|OpenAI-compatible" src src-tauri
rg "api_key|active_key|bearer|Authorization" src-tauri/src
rg "audio_path|audio_dir|\\.wav" src-tauri/src
rg "Key::Return|Key::Enter|Enter|Return" src-tauri/src/paste.rs src-tauri/src/lib.rs
npm run build
cd src-tauri && cargo test
cd src-tauri && cargo build
```

### Результат

- Старые provider/model строки в `src` и `src-tauri`: совпадений нет.
- API key используется в settings/request-коде и `.bearer_auth(...)`; значение ключа в логи не выводится.
- В логах есть только безопасная строка `API key configured: true/false`.
- `audio_path` остался только в legacy-миграции и тесте миграции старой истории.
- `.wav` встречается только в legacy test data и multipart file name для OpenAI upload.
- Поиск `Enter/Return` нашёл только `Returns` в комментариях, не симуляцию клавиши.
- `npm run build`: успешно.
- `cargo test`: успешно, 12 тестов пройдены.
- `cargo build`: успешно.

### Что остаётся открытым

- Полная ручная Phase 9: OpenAI API key, microphone permission, Accessibility permission, hotkey, диктовка в Notes/TextEdit/browser input и paste fallback.

## 2026-06-02 - Auto-paste fix on macOS

### Симптом

- Диктовка успешно записывалась.
- Текст успешно отправлялся в OpenAI.
- Текст сохранялся в истории.
- Текст попадал в clipboard.
- Ручной `Cmd+V` вставлял текст.
- Автоматическая вставка после диктовки не срабатывала.

### Причина

- На macOS код симулировал paste как `Cmd + Key::Other(9)`.
- В `enigo 0.6.1` официальный пример paste использует `Key::Unicode('v')`.
- `Key::Other(9)` зависит от сырого macOS keycode и может не срабатывать надёжно.

### Исправление

- В `src-tauri/src/paste.rs` добавлен helper `paste_shortcut_keys()`.
- На macOS paste теперь использует `Cmd + Key::Unicode('v')`.
- Добавлен тест `macos_paste_uses_command_v_unicode_key`, который фиксирует это поведение.

### Проверки

```bash
cd src-tauri && cargo test macos_paste_uses_command_v_unicode_key --lib
npm run build
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- До исправления тест падал: было `(Meta, Other(9))`, ожидалось `(Meta, Unicode('v'))`.
- После исправления точечный тест прошёл.
- `npm run build`: успешно.
- `cargo test`: успешно, 13 тестов пройдены.
- `cargo build`: успешно.

## 2026-06-02 - Auto-paste focus restore on macOS

### Симптом

- После замены `Key::Other(9)` на `Key::Unicode('v')` авто-вставка всё ещё не сработала.
- Clipboard и история продолжили работать.

### Обновлённая гипотеза

- Симуляция `Cmd+V` может выполняться, но не в Notes/TextEdit/browser input.
- Вероятная причина: после overlay/окна Tauri фокус не возвращается в приложение, где пользователь поставил курсор.

### Исправление

- На macOS перед стартом записи приложение запоминает PID текущего frontmost application.
- Перед автоматической вставкой приложение закрывает overlay, возвращает фокус этому PID через `NSRunningApplication.activateWithOptions`, ждёт короткую паузу и только потом симулирует paste.
- Добавлен тест `ignores_invalid_or_current_process_paste_targets`, чтобы не пытаться активировать невалидный PID или сам процесс приложения.

### Проверки

```bash
cd src-tauri && cargo test ignores_invalid_or_current_process_paste_targets --lib
npm run build
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- Точечный тест прошёл.
- `npm run build`: успешно.
- `cargo test`: успешно, 14 тестов пройдены.
- `cargo build`: успешно.

### Что нужно проверить руками

- Повторить диктовку в Notes/TextEdit.
- Ожидаемый результат: текст вставляется автоматически без ручного `Cmd+V`.

## 2026-06-02 - Native CGEvent paste on macOS

### Что показала диагностика

- `auto-paste-debug.log` показал:
  - target PID был запомнен;
  - clipboard был записан;
  - paste thread стартовал;
  - target app был успешно активирован;
  - `frontmost_pid` совпал с target PID.
- После этого не было записи `simulate paste ok` или `simulate paste error`.

### Вывод

- Проблема не в OpenAI, не в clipboard, не в истории и не в возврате фокуса.
- Наиболее вероятное место сбоя: отправка клавиш через `enigo` на macOS.

### Исправление

- Для macOS `simulate_paste` теперь использует native `CGEvent`:
  - создаёт keydown/keyUp события для ANSI `V` keycode `9`;
  - ставит флаг `CGEventFlagCommand`;
  - отправляет события через `CGEventTapLocation::HID`.
- Для Windows/Linux старый путь через `enigo` сохранён.
- Добавлена прямая macOS-зависимость `core-graphics = "0.25"`.
- Тест `macos_native_paste_uses_v_keycode` фиксирует keycode `V`.

### Проверки

```bash
npm run build
cd src-tauri && rustfmt --edition 2021 --check src/paste.rs src/lib.rs
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- `npm run build`: успешно.
- `rustfmt --edition 2021 --check src/paste.rs src/lib.rs`: успешно.
- `cargo test`: успешно, 14 тестов пройдены.
- `cargo build`: успешно.

### Что нужно проверить руками

- Повторить диктовку в Notes/TextEdit.
- Если текст всё ещё не вставится, прочитать `~/.nanowhisper/auto-paste-debug.log`.

## 2026-06-02 - macOS auto-paste confirmed

### Что проверено руками

- После перехода на native `CGEvent` пользователь повторил диктовку в Notes/TextEdit.
- Текст вставился автоматически.
- Diagnostic log перед удалением временной диагностики показывал:
  - target app PID запомнен;
  - clipboard записан;
  - target app активирован;
  - `simulate paste ok`.

### Итог

- macOS startup: успешно.
- Settings/API key/microphone/permissions: успешно по ручной проверке пользователя.
- Text mode: сохранён как `punctuation`.
- Notes/TextEdit dictation: успешно.
- Auto-paste: успешно.
- History: успешно.

### Что ещё открыто

- Paste fallback manual test.
- Windows manual test.

## 2026-08-03 — автоматическая Windows-сборка через GitHub Actions

### Что сделано

- Убран старый Windows `signCommand`, требовавший отсутствующий скрипт подписи; теперь unsigned-сборка не блокируется.
- Добавлен ручной workflow `Build Windows installer` на GitHub Windows runner.
- Workflow создаёт черновик GitHub Release с unsigned NSIS `.exe`.
- MSI не собирается: в GitHub Windows runner отсутствует компонент WiX, а NSIS `.exe` уже успешно собирается и подходит для установки.
- В Windows не требуется среда разработки: пользователь скачивает файл из опубликованного релиза.

### Что проверить после первой сборки

- GitHub Actions завершился зелёным статусом.
- В черновике релиза есть `-setup.exe`.
- `-setup.exe` устанавливается на Windows.
- Приложение запускается, виден значок в system tray.
- Right Ctrl начинает и останавливает запись.
- Текст после транскрибации вставляется в Notepad или остаётся в буфере обмена для ручной вставки.

### Ограничение

- Установщик не подписан: SmartScreen-предупреждение ожидаемо до покупки и настройки Windows code-signing certificate.

### Cleanup

- Временный runtime debug helper `debug_auto_paste_event` удалён из кода после подтверждения исправления.
- Файл `~/.nanowhisper/auto-paste-debug.log` можно удалить вручную; приложение больше не должно его обновлять.

### Примечания по окружению

Если в новом терминале `cargo` не найден, нужно подключить Rust окружение:

```bash
. "$HOME/.cargo/env"
```

## 2026-06-02 - macOS browser input confirmed

### Что проверено руками

- Пользователь проверил диктовку в browser input на macOS.
- Текст вставился автоматически в поле браузера.
- Автоматической отправки формы/сообщения не произошло.

### Итог

- Browser input manual test: успешно.
- macOS manual dictation path теперь подтверждён для Notes/TextEdit и browser input.

### Что ещё открыто

- Paste fallback manual test на macOS.
- Windows manual test.

## 2026-06-02 - UI Russian localization

### Что сделано

- Пользовательское название приложения изменено на `Голосовая клавиатура`.
- Основные строки интерфейса переведены на русский язык.
- Пункты menu bar/tray и macOS permission-тексты переведены на русский.
- Кнопка настроек увеличена до удобной области клика.

### Проверки

```bash
npm run build
cd src-tauri && cargo fmt -- --check
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- `npm run build`: успешно.
- `cargo fmt -- --check`: успешно.
- `cargo test`: успешно, 14 тестов пройдены.
- `cargo build`: успешно.
- `npm run tauri dev`: успешно, Vite поднялся на `http://localhost:1420/`, Tauri binary запустился.

### Что ещё открыто

- Paste fallback manual test на macOS.
- Windows manual test.

### Ручной визуальный просмотр

- Пользователь открыл приложение после русификации интерфейса.
- Визуально интерфейс принят: `все нормально`.

## 2026-06-03 - macOS paste fallback confirmed

### Что сделано

- Попытка проверить fallback через отключение `Универсальный доступ` не дала чистый результат в dev-режиме: macOS всё равно разрешала авто-вставку через цепочку запуска из VS Code/Node.
- Добавлен dev/test-only переключатель `VOICE_KEYBOARD_FORCE_PASTE_FAILURE=1`, который принудительно отключает авто-вставку и запускает fallback-путь.
- Добавлен тест `can_force_paste_failure_for_manual_fallback_testing`.

### Что проверено руками

- Приложение запущено так:

```bash
VOICE_KEYBOARD_FORCE_PASTE_FAILURE=1 npm run tauri dev
```

- Пользователь подтвердил:
  - текст не вставился автоматически;
  - ручной `Cmd+V` вставил текст из буфера обмена.

### Проверки

```bash
npm run build
cd src-tauri && cargo fmt -- --check
cd src-tauri && cargo test
cd src-tauri && cargo build
```

Результат:

- `npm run build`: успешно.
- `cargo fmt -- --check`: успешно.
- `cargo test`: успешно, 15 тестов пройдены.
- `cargo build`: успешно.

### Что ещё открыто

- Windows manual test.

## 2026-06-03 - unsigned macOS installer build

### Что сделано

- Пользователь решил делать установщик без Apple Developer ID.
- Исправлен macOS bundle identifier с `com.voice-dictation-assistant.app` на `com.voicekeyboard.desktop`, чтобы убрать предупреждение Tauri про окончание `.app`.
- Установлен Rust target `x86_64-apple-darwin`.
- Собран universal `.dmg` для Apple Silicon и Intel Mac.

### Готовый файл

```text
release/Голосовая клавиатура_0.1.29_universal.dmg
```

Исходный Tauri artifact также находится здесь:

```text
src-tauri/target/universal-apple-darwin/release/bundle/dmg/Голосовая клавиатура_0.1.29_universal.dmg
```

### Проверки

```bash
npm run tauri build -- --target universal-apple-darwin --bundles dmg,app
lipo -info "src-tauri/target/universal-apple-darwin/release/bundle/macos/Голосовая клавиатура.app/Contents/MacOS/voice-dictation-assistant"
codesign --verify --deep --strict --verbose=2 "src-tauri/target/universal-apple-darwin/release/bundle/macos/Голосовая клавиатура.app"
hdiutil verify "src-tauri/target/universal-apple-darwin/release/bundle/dmg/Голосовая клавиатура_0.1.29_universal.dmg"
shasum -a 256 "src-tauri/target/universal-apple-darwin/release/bundle/dmg/Голосовая клавиатура_0.1.29_universal.dmg"
spctl --assess --type execute --verbose=4 "src-tauri/target/universal-apple-darwin/release/bundle/macos/Голосовая клавиатура.app"
```

Результат:

- Universal binary: `x86_64 arm64`.
- `.app` ad-hoc подпись валидна.
- `.dmg` checksum валиден.
- SHA-256: `df692c0e0c34f4aef915d16ece94b5f15c5069e57ec38db285b2a065ee05d2f5`.
- `spctl`: `rejected`, ожидаемо для сборки без Developer ID/notarization.

### Инструкция для пользователя Mac

1. Открыть `.dmg`.
2. Перетащить `Голосовая клавиатура.app` в `Applications`.
3. В `Applications` нажать по приложению правой кнопкой.
4. Выбрать `Открыть`.
5. Подтвердить запуск.

### Что ещё открыто

- Реальная проверка установки `.dmg` на другом Mac.
- Windows manual test.

## 2026-08-12 — единый публичный релиз v1.30.6

### Что опубликовано

- Создан общий публичный GitHub Release `Voice Assistant v1.30.6`:
  `https://github.com/barybinkonstantin-cell/AI-Voice-Assistant/releases/tag/v1.30.6`.
- В релизе два установщика с понятными именами:
  - `Voice-Assistant_1.30.6_Windows_x64-Setup.exe`;
  - `Voice-Assistant_1.30.6_macOS_Universal.dmg`.
- Windows EXE — тот же проверенный вручную файл v1.30.6; он переименован
  только для публикации, его содержимое не менялось.
- macOS DMG собран заново из общего исходного коммита `355df53438e603237875d1fae1546c44b443700a`.
- README обновлён как публичная стартовая страница, добавлено подробное
  `docs/USER_GUIDE.md` с установкой, локальным режимом, OpenAI API и
  устранением распространённых проблем.

### Проверки

- `npm run test:frontend` — 1 тест пройден.
- `cargo test --manifest-path src-tauri/Cargo.toml` — 77 Rust-тестов пройдено.
- `npm run build` — успешно.
- `hdiutil verify` — новый macOS DMG корректен.
- `codesign --verify --deep --strict` — ad-hoc подпись приложения корректна.
- `lipo -archs` — `x86_64 arm64`.
- Версия внутри macOS-приложения — `1.30.6`.
- SHA-256 Windows: `b1fc03f08411b20a8d255a94b9fe54f5d94eed50a04171ce36e00ddabf5cb3e1`.
- SHA-256 macOS: `16d2e35e6a01be688183625ebc908358bd63802499a37ffca7663be66ac2ab41`.
- Прямые публичные ссылки на EXE и DMG проверены: обе возвращают HTTP 200
  без авторизации GitHub.

### Решение по старому черновику

- После проверки нового общего релиза удалён старый скрытый черновик
  `windows-v1.30.6` с файлом `_1.30.6_x64-setup.exe`.
- Старый Git tag намеренно не удалялся: удаление тегов не было нужно для
  понятной страницы Releases и требует отдельного решения.

### Известное ограничение

- Установщики пока не имеют коммерческой цифровой подписи. Windows может
  показывать SmartScreen, а macOS — Gatekeeper. В публичном руководстве есть
  безопасные инструкции, как действовать в этих окнах.

### Исправление ссылки в описании релиза

- Относительная ссылка `../USER_GUIDE.md` на странице GitHub Release давала
  404, потому что GitHub раскрывает такие ссылки от корня репозитория, а файл
  находится в `docs/` ветки/тега релиза.
- Ссылка заменена на постоянный адрес файла в теге `v1.30.6`:
  `https://github.com/barybinkonstantin-cell/AI-Voice-Assistant/blob/v1.30.6/docs/USER_GUIDE.md`.
