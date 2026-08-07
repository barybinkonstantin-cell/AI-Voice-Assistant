# Windows Vulkan Whisper Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Собрать экспериментальную Windows-версию, которая распознаёт существующими полными Small/Medium через Vulkan на NVIDIA GeForce GT 650M без снижения качества модели.

**Architecture:** macOS продолжает использовать Metal, а Windows-сборка получает Vulkan backend через целевую зависимость `whisper-rs`. Перед загрузкой модели Windows проверяет, видит ли Vulkan видеокарту: при наличии выбирает первый дискретный GPU, при отсутствии сохраняет CPU-резерв и выдаёт понятное предупреждение о низкой скорости. GitHub Actions устанавливает Vulkan SDK только для сборки; на компьютере пользователя Vulkan runtime предоставляет драйвер видеокарты.

**Tech Stack:** Rust, whisper-rs/whisper.cpp, Vulkan, Tauri 2, GitHub Actions, Vitest.

---

### Task 1: Закрепить требования Windows GPU тестами

**Files:**
- Modify: `scripts/verify-windows-bundle.mjs`
- Modify: `src-tauri/src/local_whisper.rs`

- [ ] **Step 1: Добавить проверку workflow и Cargo-конфигурации**

Проверить, что Windows-зависимость включает `vulkan`, workflow устанавливает Vulkan SDK, а старые переносимые CPU-флаги сохранены как резервный backend.

- [ ] **Step 2: Запустить `npm run test:windows-bundle` и увидеть ожидаемое падение**

Ожидается FAIL из-за отсутствующих Vulkan-настроек.

- [ ] **Step 3: Добавить Rust-тест выбора GPU**

Тест должен подтверждать: пустой список устройств выбирает CPU-резерв с предупреждением, а первое доступное устройство выбирается для GPU.

- [ ] **Step 4: Запустить точечный Rust-тест и увидеть ожидаемое падение**

Ожидается FAIL, потому что функция выбора Vulkan-устройства ещё не существует.

### Task 2: Включить Vulkan только в Windows-сборке

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/Cargo.lock`
- Modify: `.github/workflows/windows-release.yml`
- Modify: `src-tauri/src/local_whisper.rs`

- [ ] **Step 1: Добавить Windows feature `vulkan` и `log_backend` для `whisper-rs`**

macOS-зависимость с Metal оставить без изменений.

- [ ] **Step 2: Добавить установку LunarG Vulkan SDK в Windows workflow**

Закрепить `windows-2022`, установить SDK до Rust-сборки и проверить наличие `VULKAN_SDK`.

- [ ] **Step 3: Реализовать автоматический выбор Vulkan GPU на Windows**

Получить устройства через `whisper_rs::vulkan::list_devices()`, выбрать первое дискретное устройство и передать его id в `WhisperContextParameters`. При отсутствии устройства оставить CPU backend и записать понятное предупреждение о драйвере и низкой скорости.

- [ ] **Step 4: Сохранить исходную ошибку локального backend**

Не заменять диагностическое сообщение общим текстом в `transcription_pipeline.rs`.

- [ ] **Step 5: Запустить точечные тесты до зелёного результата**

Команды: `npm run test:windows-bundle` и `cargo test --manifest-path src-tauri/Cargo.toml local_whisper --locked`.

### Task 3: Версия, документация и полная проверка

**Files:**
- Modify: `package.json`
- Modify: `package-lock.json`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/Cargo.lock`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `README.md`
- Modify: `docs/DEVELOPMENT_NOTES.md`
- Modify: `docs/TECHNICAL_SPEC.md`
- Create: `docs/releases/v1.30.3.md`

- [ ] **Step 1: Поднять версию до 1.30.3 и описать экспериментальный Vulkan build**

Указать, что модель не меняется, CUDA для GT 650M недоступна, Small является первым тестом, а Medium может не поместиться в видеопамять.

- [ ] **Step 2: Запустить локальные проверки**

Выполнить frontend-тесты и сборку, Rust formatting/tests/build, проверку Windows metadata, синхронизацию версии и `git diff --check`.

- [ ] **Step 3: Просмотреть итоговый diff и зафиксировать только целевые файлы**

- [ ] **Step 4: Отправить ветку и тег `windows-v1.30.3`**

### Дополнение после первого запуска CI

Первый запуск по тегу `windows-v1.30.3` выявил, что вложенный CMake-проект
`vulkan-shaders-gen` не видит `cl.exe`, хотя основной проект компилируется.
Исправление выпускается как v1.30.4: workflow явно активирует 64-битное
окружение MSVC перед сборкой Vulkan.

Запуск v1.30.4 подтвердил, что одного окружения MSVC недостаточно: внешний
проект с генератором Visual Studio всё ещё не находил компилятор. В v1.30.5
основной и вложенный CMake-проекты переводятся на единый генератор Ninja, при
этом компиляция остаётся через 64-битный MSVC.

Запуск v1.30.5 подтвердил работу Ninja и MSVC, но обнаружил ограничение длины
пути Windows: временный путь вложенного CMake достиг 283 символов при лимите
250. В v1.30.6 `CARGO_TARGET_DIR` сокращён до `D:\t`.

- [ ] **Step 5: Дождаться Windows CI и проверить созданный draft installer**

Релиз не публиковать до ручного теста на GT 650M.
