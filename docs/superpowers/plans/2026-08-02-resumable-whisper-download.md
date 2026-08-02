# Resumable Whisper Download Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Сохранять частично скачанную модель Whisper после отмены и продолжать загрузку с сохранённого места.

**Architecture:** Обычная загрузка и загрузка с HTTP Range используют один постоянный файл `.partial`. Отдельный `.restart` остаётся только для ответа сервера HTTP 200 при уже существующем частичном файле. Существующий интерфейс уже отображает сохранённый `.partial`, поэтому отдельная правка TypeScript не нужна.

**Tech Stack:** Rust, Tokio, reqwest, React, TypeScript, Tauri.

---

### Task 1: Сохранить файл первой отменённой загрузки

**Files:**
- Modify: `src-tauri/src/whisper_models.rs`

- [ ] **Step 1: Написать падающий тест выбора файла для обычной загрузки**

В модуле `tests` файла `src-tauri/src/whisper_models.rs` добавить:

```rust
#[test]
fn initial_download_uses_partial_target_so_cancellation_preserves_bytes() {
    let partial = std::path::Path::new("model.bin.partial");
    let restart = std::path::Path::new("model.bin.restart");

    assert_eq!(
        download_target_path(DownloadResponseMode::Restart, 0, partial, restart),
        partial
    );
}
```

- [ ] **Step 2: Запустить тест и подтвердить падение**

Run: `cd src-tauri && cargo test initial_download_uses_partial_target_so_cancellation_preserves_bytes --lib`

Expected: FAIL, потому что `download_target_path` ещё принимает три аргумента и возвращает `restart` для `DownloadResponseMode::Restart`.

- [ ] **Step 3: Минимально изменить выбор файла**

Изменить сигнатуру и реализацию в `src-tauri/src/whisper_models.rs`:

```rust
fn download_target_path<'a>(
    mode: DownloadResponseMode,
    offset: u64,
    partial_path: &'a std::path::Path,
    restart_path: &'a std::path::Path,
) -> &'a std::path::Path {
    match mode {
        DownloadResponseMode::Append => partial_path,
        DownloadResponseMode::Restart if offset == 0 => partial_path,
        DownloadResponseMode::Restart => restart_path,
    }
}
```

Передать `offset` в существующий вызов функции. Создавать `RestartFileCleanup` только когда выбран `restart_path`:

```rust
let target_path = download_target_path(response_mode, offset, &partial, &restart_path);
let mut restart_cleanup = (target_path == restart_path)
    .then(|| RestartFileCleanup::new(restart_path.clone()));
```

- [ ] **Step 4: Запустить тест и подтвердить прохождение**

Run: `cd src-tauri && cargo test initial_download_uses_partial_target_so_cancellation_preserves_bytes --lib`

Expected: PASS.

### Task 2: Полная проверка

**Files:**
- Modify: `docs/DEVELOPMENT_NOTES.md`

- [ ] **Step 1: Запустить Rust-тесты и сборки**

Run: `cd src-tauri && cargo fmt -- --check && cargo test && cargo build && cd .. && npm run build`

Expected: все команды завершены с exit code 0.

- [ ] **Step 2: Провести ручную проверку**

1. Запустить `npm run tauri dev`.
2. Нажать «Скачать» у Small.
3. Дождаться видимого прогресса и нажать «Отменить».
4. Убедиться, что карточка предлагает «Продолжить загрузку».
5. Нажать «Продолжить загрузку» и убедиться, что первый видимый процент больше нуля.

- [ ] **Step 3: Записать результат в документацию**

В `docs/DEVELOPMENT_NOTES.md` добавить дату, команды успешных проверок и итог ручного сценария отмены/продолжения.

- [ ] **Step 4: Закоммитить исправление**

```bash
git add src-tauri/src/whisper_models.rs docs/DEVELOPMENT_NOTES.md
git commit -m "fix: preserve cancelled whisper model downloads"
```
