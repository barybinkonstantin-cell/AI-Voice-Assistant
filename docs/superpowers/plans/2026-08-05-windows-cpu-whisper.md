# Windows CPU Whisper Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Выпустить актуальную Windows 10/11 x64 версию «Голосовой клавиатуры» с локальным CPU Whisper, моделями Small/Medium, фирменной иконкой, версией и сведениями о разработчике.

**Architecture:** Существующий общий движок `whisper-rs` сохраняется: Windows x64 использует CPU-сборку без Metal, а macOS Apple Silicon продолжает подключать Metal отдельной target-зависимостью. Модельный каталог, загрузка, настройки, история и React-интерфейс остаются общими; платформа влияет только на флаг доступности и параметры выполнения. Windows NSIS-сборка проверяется в GitHub Actions до создания чернового prerelease.

**Tech Stack:** Tauri 2, Rust, `whisper-rs`/whisper.cpp, React, TypeScript, Vite, NSIS, GitHub Actions.

---

## Карта файлов

- `src-tauri/src/whisper_models.rs` — определяет поддерживаемые платформы и управляет Small/Medium.
- `src-tauri/src/local_whisper.rs` — запускает Whisper и выбирает безопасное число CPU-потоков.
- `src/components/WhisperModelSettings.tsx` — показывает рекомендации Small/Medium и управляет моделями.
- `src/components/whisperModelCopy.ts` — хранит тестируемые пользовательские тексты Small/Medium.
- `src/components/whisperModelCopy.test.ts` — проверяет CPU-рекомендацию и предупреждение Medium.
- `src-tauri/tauri.conf.json` — задаёт publisher и иконку NSIS-установщика.
- `scripts/verify-windows-bundle.mjs` — автоматически проверяет Windows bundle-конфигурацию и `.ico`.
- `.github/workflows/windows-release.yml` — тестирует и собирает Windows x64 NSIS installer.
- `package.json`, `package-lock.json`, `src-tauri/Cargo.toml` — синхронная версия `1.30.0`.
- `README.md`, `docs/TECHNICAL_SPEC.md`, `docs/releases/v1.30.0.md` — пользовательская и релизная документация.

### Task 1: Сохранить текущие принятые изменения и создать изолированную рабочую папку

**Files:**
- Preserve: `docs/TECHNICAL_SPEC.md`
- Preserve: `src/App.css`
- Preserve: `src/App.tsx`
- Preserve: `src/components/WhisperModelSettings.tsx`

- [ ] **Step 1: Проверить, что `.worktrees` игнорируется Git**

Run:

```bash
git check-ignore -q .worktrees
```

Expected: exit code `0`.

- [ ] **Step 2: Зафиксировать только уже принятые правки удаления модели и macOS-разрешения**

Run:

```bash
git add docs/TECHNICAL_SPEC.md src/App.css src/App.tsx src/components/WhisperModelSettings.tsx
git commit -m "fix: clarify model removal and macOS permissions"
```

Expected: commit содержит ровно четыре перечисленных файла; существующие `docs/reports/*` не добавлены автоматически.

- [ ] **Step 3: Создать отдельную ветку и worktree**

Run:

```bash
git worktree add .worktrees/windows-cpu-whisper -b feature/windows-cpu-whisper
cd .worktrees/windows-cpu-whisper
npm ci
```

Expected: создана чистая ветка `feature/windows-cpu-whisper`, зависимости установлены без изменения lock-файла.

- [ ] **Step 4: Проверить исходное состояние**

Run:

```bash
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: frontend build и существующие Rust-тесты проходят. При исходном падении реализацию остановить и сначала зафиксировать точную ошибку.

### Task 2: Разрешить локальный Whisper на Windows x64 через TDD

**Files:**
- Modify: `src-tauri/src/whisper_models.rs:271`
- Test: `src-tauri/src/whisper_models.rs:823`

- [ ] **Step 1: Добавить падающий unit-тест матрицы платформ**

В `mod tests` добавить:

```rust
#[test]
fn local_whisper_supports_apple_silicon_and_windows_x64() {
    assert!(local_whisper_supported_for("macos", "aarch64"));
    assert!(local_whisper_supported_for("windows", "x86_64"));
    assert!(!local_whisper_supported_for("macos", "x86_64"));
    assert!(!local_whisper_supported_for("windows", "aarch64"));
    assert!(!local_whisper_supported_for("linux", "x86_64"));
}
```

- [ ] **Step 2: Запустить тест и убедиться, что он падает по правильной причине**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml local_whisper_supports_apple_silicon_and_windows_x64
```

Expected: FAIL, потому что `local_whisper_supported_for` ещё не определена.

- [ ] **Step 3: Добавить минимальную реализацию и обновить сообщение об ошибке**

Заменить платформенную проверку на:

```rust
fn local_whisper_supported_for(target_os: &str, target_arch: &str) -> bool {
    matches!(
        (target_os, target_arch),
        ("macos", "aarch64") | ("windows", "x86_64")
    )
}

pub fn local_whisper_supported() -> bool {
    local_whisper_supported_for(std::env::consts::OS, std::env::consts::ARCH)
}
```

В `ensure_local_whisper_supported` использовать понятный текст:

```rust
"Локальный Whisper поддерживается на Mac с Apple Silicon и Windows 10/11 x64"
```

- [ ] **Step 4: Запустить целевые и модульные тесты**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml local_whisper_supports_apple_silicon_and_windows_x64
cargo test --manifest-path src-tauri/Cargo.toml whisper_models::tests
```

Expected: PASS.

- [ ] **Step 5: Зафиксировать изменение**

```bash
git add src-tauri/src/whisper_models.rs
git commit -m "feat: enable CPU Whisper on Windows x64"
```

### Task 3: Настроить предсказуемое использование процессора через TDD

**Files:**
- Modify: `src-tauri/src/local_whisper.rs:4`
- Test: `src-tauri/src/local_whisper.rs:59`

- [ ] **Step 1: Добавить падающий тест выбора числа потоков**

```rust
#[test]
fn cpu_thread_count_keeps_one_core_free_and_caps_heavy_work() {
    assert_eq!(cpu_thread_count(1), 1);
    assert_eq!(cpu_thread_count(4), 3);
    assert_eq!(cpu_thread_count(32), 8);
}
```

- [ ] **Step 2: Подтвердить RED-состояние**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml cpu_thread_count_keeps_one_core_free_and_caps_heavy_work
```

Expected: FAIL, потому что `cpu_thread_count` отсутствует.

- [ ] **Step 3: Добавить минимальную функцию и передать число потоков Whisper**

```rust
fn cpu_thread_count(available: usize) -> i32 {
    available.saturating_sub(1).clamp(1, 8) as i32
}
```

После создания `FullParams` добавить:

```rust
let available_threads = std::thread::available_parallelism()
    .map(std::num::NonZeroUsize::get)
    .unwrap_or(1);
params.set_n_threads(cpu_thread_count(available_threads));
```

- [ ] **Step 4: Проверить GREEN-состояние и весь локальный движок**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml local_whisper::tests
```

Expected: PASS.

- [ ] **Step 5: Зафиксировать изменение**

```bash
git add src-tauri/src/local_whisper.rs
git commit -m "perf: configure CPU threads for local Whisper"
```

### Task 4: Сделать Small рекомендуемой CPU-моделью

**Files:**
- Create: `src/components/whisperModelCopy.ts`
- Create: `src/components/whisperModelCopy.test.ts`
- Modify: `src/components/WhisperModelSettings.tsx:6`
- Modify: `package.json`
- Modify: `package-lock.json`

- [ ] **Step 1: Подключить минимальный test runner и написать падающий тест текстов**

Run:

```bash
npm install --save-dev vitest
```

В `package.json` добавить:

```json
"test:frontend": "vitest run"
```

Создать `src/components/whisperModelCopy.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { MODEL_COPY } from "./whisperModelCopy";

describe("MODEL_COPY", () => {
  it("recommends Small and warns that Medium is slower on CPU", () => {
    expect(MODEL_COPY.small.title).toContain("рекомендуется");
    expect(MODEL_COPY.medium.title).toBe("Medium");
    expect(MODEL_COPY.medium.description).toContain("медленнее");
  });
});
```

Run:

```bash
npm run test:frontend
```

Expected: FAIL, потому что `whisperModelCopy.ts` ещё не существует.

- [ ] **Step 2: Создать модуль пользовательских текстов**

Создать `src/components/whisperModelCopy.ts`:

```ts
import type { LocalModelId } from "../types";

const MODEL_COPY: Record<LocalModelId, { title: string; description: string }> = {
  small: {
    title: "Small · рекомендуется",
    description: "Быстрее и легче. Основной вариант для локальной диктовки на Windows. Около 466 МБ.",
  },
  medium: {
    title: "Medium",
    description: "Точнее распознаёт русскую и сложную речь, но на слабом компьютере может работать заметно медленнее. Около 1,5 ГБ.",
  },
};
```

Экспортировать константу как `export const MODEL_COPY` и заменить локальную константу в `WhisperModelSettings.tsx` на импорт:

```ts
import { MODEL_COPY } from "./whisperModelCopy";
```

- [ ] **Step 3: Проверить тест и TypeScript-сборку**

Run:

```bash
npm run test:frontend
npm run build
```

Expected: PASS; тест подтверждает тексты, карточки Small и Medium компилируются без изменения логики загрузки и удаления.

- [ ] **Step 4: Зафиксировать изменение**

```bash
git add src/components/WhisperModelSettings.tsx src/components/whisperModelCopy.ts src/components/whisperModelCopy.test.ts package.json package-lock.json
git commit -m "copy: recommend Small for Windows CPU transcription"
```

### Task 5: Закрепить фирменную Windows-иконку автоматической проверкой

**Files:**
- Create: `scripts/verify-windows-bundle.mjs`
- Modify: `src-tauri/tauri.conf.json:37`
- Modify: `package.json:8`
- Modify: `package-lock.json`
- Verify: `src-tauri/icons/appicon.png`
- Verify: `src-tauri/icons/icon.ico`

- [ ] **Step 1: Создать проверочный скрипт, который сначала падает**

```js
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const config = JSON.parse(await readFile(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
const ico = await readFile(new URL("../src-tauri/icons/icon.ico", import.meta.url));

assert.equal(config.bundle.publisher, "Константин Барыбин");
assert.equal(config.bundle.windows.nsis.installerIcon, "icons/icon.ico");
assert.ok(config.bundle.icon.includes("icons/icon.ico"));
assert.deepEqual([...ico.subarray(0, 4)], [0, 0, 1, 0]);
assert.ok(ico.readUInt16LE(4) >= 6, "Windows icon must contain at least six sizes");
console.log("Windows bundle configuration is valid");
```

Run:

```bash
node scripts/verify-windows-bundle.mjs
```

Expected: FAIL, потому что `publisher` и `installerIcon` ещё не настроены.

- [ ] **Step 2: Подключить существующую иконку-завиток к NSIS**

В `bundle` добавить:

```json
"publisher": "Константин Барыбин"
```

Заменить `"windows": {}` на:

```json
"windows": {
  "nsis": {
    "installerIcon": "icons/icon.ico"
  }
}
```

Поле `installerIcon` соответствует официальной [конфигурации Tauri NSIS](https://v2.tauri.app/reference/config/#nsisconfig), а `icon.ico` является Windows-ресурсом, создаваемым Tauri из мастер-иконки.

- [ ] **Step 3: Добавить команду проверки**

В `scripts` файла `package.json` добавить:

```json
"test:windows-bundle": "node scripts/verify-windows-bundle.mjs"
```

Запустить `npm install --package-lock-only`, чтобы синхронизировать lock-файл без новой зависимости.

- [ ] **Step 4: Проверить конфигурацию**

Run:

```bash
npm run test:windows-bundle
npm run build
```

Expected: `Windows bundle configuration is valid`, затем успешная frontend-сборка.

- [ ] **Step 5: Зафиксировать изменение**

```bash
git add scripts/verify-windows-bundle.mjs src-tauri/tauri.conf.json package.json package-lock.json
git commit -m "build: apply branded icon to Windows installer"
```

### Task 6: Добавить Windows CI с тестами CPU Whisper

**Files:**
- Create: `.github/workflows/windows-release.yml`

- [ ] **Step 1: Взять существующий release workflow и усилить проверками**

Создать workflow со следующими ключевыми шагами после `npm ci` и до `tauri-action`:

```yaml
      - name: Verify Windows bundle metadata
        run: npm run test:windows-bundle

      - name: Test frontend build
        run: |
          npm run test:frontend
          npm run build

      - name: Verify Windows Whisper uses no Metal
        shell: pwsh
        run: |
          $features = cargo tree --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc -e features
          if ($features -match 'whisper-rs feature "metal"') {
            throw "Windows build unexpectedly enables Metal"
          }

      - name: Test Rust backend on Windows x64
        run: cargo test --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc
```

Финальный `tauri-action` должен использовать:

```yaml
          args: --target x86_64-pc-windows-msvc --bundles nsis
```

Оставить `workflow_dispatch`, `releaseDraft: true` и `prerelease: true`, чтобы непроверенный установщик не публиковался автоматически как стабильный.

- [ ] **Step 2: Проверить YAML и отсутствие Metal локальными средствами**

Run:

```bash
rg -n 'workflow_dispatch|test:windows-bundle|x86_64-pc-windows-msvc|whisper-rs feature|--bundles nsis' .github/workflows/windows-release.yml
cargo tree --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc -e features | rg 'whisper-rs feature "metal"' && exit 1 || true
```

Expected: все обязательные строки найдены; Metal для Windows target отсутствует. Если MSVC target не установлен на macOS, вторую команду выполняет GitHub Actions.

- [ ] **Step 3: Зафиксировать изменение**

```bash
git add .github/workflows/windows-release.yml
git commit -m "ci: test and build Windows CPU Whisper installer"
```

### Task 7: Поднять версию и обновить документацию

**Files:**
- Modify: `package.json`
- Modify: `package-lock.json`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/Cargo.lock`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `README.md`
- Modify: `docs/TECHNICAL_SPEC.md`
- Create: `docs/releases/v1.30.0.md`

- [ ] **Step 1: Установить новую minor-версию и синхронизировать три источника**

Run:

```bash
npm version 1.30.0 --no-git-tag-version
npm run sync-version
cargo check --manifest-path src-tauri/Cargo.toml
```

Expected: `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock` и `tauri.conf.json` содержат `1.30.0`.

- [ ] **Step 2: Обновить пользовательскую документацию**

В `README.md` и `docs/TECHNICAL_SPEC.md` явно записать:

- Windows 10/11 x64 поддерживает локальные Small и Medium через CPU;
- после загрузки модели интернет и API key не нужны;
- Small рекомендуется для CPU, Medium точнее, но медленнее;
- macOS Apple Silicon продолжает использовать Metal;
- Windows installer остаётся unsigned и может вызвать SmartScreen.

Создать `docs/releases/v1.30.0.md` с разделами «Что нового», «Как установить», «Как проверить локальный режим» и «Известные ограничения».

- [ ] **Step 3: Проверить совпадение версий**

Run:

```bash
node -e "const p=require('./package.json').version; const t=require('./src-tauri/tauri.conf.json').version; if(p!==t) process.exit(1); console.log(p)"
rg -n '^version = "1.30.0"' src-tauri/Cargo.toml
```

Expected: вывод `1.30.0`, затем строка Cargo version.

- [ ] **Step 4: Зафиксировать изменение**

```bash
git add package.json package-lock.json src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json README.md docs/TECHNICAL_SPEC.md docs/releases/v1.30.0.md
git commit -m "docs: prepare Windows CPU Whisper v1.30.0"
```

### Task 8: Полная локальная проверка и подготовка к слиянию с `main`

**Files:**
- Verify all modified files
- Merge: `origin/main`
- Resolve: `README.md`

- [ ] **Step 1: Запустить полный набор локальных проверок**

Run:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
npm run test:windows-bundle
npm run build
git diff --check
```

Expected: все команды завершаются успешно.

- [ ] **Step 2: Влить существующие CI-коммиты `origin/main`, сохранив актуальный код**

Run:

```bash
git fetch origin
git merge --no-commit origin/main
```

Ожидаемый конфликт — `README.md`. Разрешить его объединением двух полезных частей: оставить актуальное описание локального Windows CPU Whisper и добавить инструкцию получения установщика через GitHub Actions/Releases. Не возвращать старую версию `0.1.29` и не удалять файлы локального Whisper.

После разрешения:

```bash
git add README.md .github/workflows/windows-release.yml
git commit -m "merge: reconcile Windows release workflow with current app"
```

- [ ] **Step 3: Повторить проверки после merge**

Run:

```bash
cargo test --manifest-path src-tauri/Cargo.toml
npm run test:windows-bundle
npm run build
git status --short
```

Expected: тесты проходят, рабочая папка чистая.

- [ ] **Step 4: Проверить итоговый диапазон изменений перед внешней публикацией**

Run:

```bash
git log --oneline --decorate origin/main..HEAD
git diff --stat origin/main...HEAD
```

Expected: видны CPU Whisper, интерфейс, иконка, CI и документация. На этом шаге не выполнять `git push` и не запускать GitHub release без отдельного подтверждения пользователя, потому что это внешняя публикация.

### Task 9: Windows CI и ручная приёмка после разрешения на публикацию

**Files:**
- Verify artifact: `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/*-setup.exe`
- Update after test: `docs/releases/v1.30.0.md`

- [ ] **Step 1: После явного разрешения отправить feature-ветку и создать/обновить PR**

```bash
git push -u origin feature/windows-cpu-whisper
```

Expected: ветка доступна на GitHub; CI для PR проходит. Слияние в `main` выполняется только после проверки списка файлов.

- [ ] **Step 2: Запустить `Build Windows installer` на commit версии `1.30.0`**

Expected: GitHub Actions проходит frontend, Rust Windows tests, проверку отсутствия Metal и создаёт draft prerelease с `-setup.exe`.

- [ ] **Step 3: Выполнить ручной Windows-чеклист**

Проверить на Windows 10/11 x64:

1. Чистую установку и обновление при закрытом приложении.
2. Фирменную иконку у installer, `.exe`, окна и ярлыка.
3. Версию `1.30` и строку разработчика.
4. Скачивание/отмену/продолжение Small.
5. Диктовку Small без интернета и вставку в Notepad через Правый Ctrl.
6. Скачивание и диктовку Medium.
7. Переключение между локальным режимом и OpenAI API.
8. Историю и повтор неудачной записи.

- [ ] **Step 4: Записать фактический результат приёмки**

В `docs/releases/v1.30.0.md` отметить проверенные пункты и известную скорость Small/Medium на тестовом компьютере. Только после успешной приёмки перевести draft release в опубликованный prerelease или стабильный релиз.
